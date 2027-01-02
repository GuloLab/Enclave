//! Lecture et écriture sûres : écriture atomique, 10 sauvegardes, Brotli pour l'historique.

use std::fmt;
use std::fs::{self, File};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use brotli::enc::BrotliEncoderParams;
use chrono::{DateTime, Local, NaiveDateTime};
use serde_json::Value;
use windows::Win32::Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MoveFileExW};
use windows::core::PCWSTR;

use crate::history::Step;
use crate::model::Config;

/// Erreur métier du stockage.
#[derive(Debug)]
pub enum StoreError {
    InvalidJson(String),
    AllBroken(PathBuf),
    Io(std::io::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::InvalidJson(msg) => write!(f, "{msg}"),
            StoreError::AllBroken(dir) => write!(f, "{}", dir.display()),
            StoreError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<std::io::Error> for StoreError {
    fn from(value: std::io::Error) -> Self {
        StoreError::Io(value)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(value: serde_json::Error) -> Self {
        StoreError::InvalidJson(value.to_string())
    }
}

/// Instantané nommé ou sauvegarde automatique (`name` vide).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub file: PathBuf,
    pub name: String,
    pub date: NaiveDateTime,
}

pub struct Store {
    dir: PathBuf,
    file: PathBuf,
    backups_dir: PathBuf,
    snaps_dir: PathBuf,
    past_file: PathBuf,
    written_config: Option<String>,
    written_history: Option<Vec<Step>>,
}

impl Store {
    const KEEP: usize = 10;

    pub fn new(dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        let file = dir.join("config.json");
        let backups_dir = dir.join("sauvegardes");
        let snaps_dir = dir.join("instantanes");
        let past_file = dir.join("annulations.br");
        Self {
            dir,
            file,
            backups_dir,
            snaps_dir,
            past_file,
            written_config: None,
            written_history: None,
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn write(c: &Config) -> Result<String, StoreError> {
        Ok(serde_json::to_string_pretty(c)?)
    }

    /// Lit et valide strictement une configuration JSON (parité exacte avec `Store.cs:Read`).
    pub fn read(text: &str) -> Result<Config, StoreError> {
        let text = text.trim_start_matches('\u{FEFF}');
        let raw: Value = serde_json::from_str(text)?;
        if !raw.is_object() {
            return Err(StoreError::InvalidJson("vide".into()));
        }
        let c: Config = serde_json::from_value(raw)?;
        if c.version < 1 || c.version > Config::CURRENT_VERSION {
            return Err(StoreError::InvalidJson(format!(
                "version {} inconnue",
                c.version
            )));
        }
        let Some(ref settings) = c.settings else {
            return Err(StoreError::InvalidJson("réglages invalides".into()));
        };
        if settings.asked.is_none() {
            return Err(StoreError::InvalidJson(
                "règle, recherche ou contexte invalide".into(),
            ));
        }
        let Some(ref raw_zones) = c.zones else {
            return Err(StoreError::InvalidJson("zone invalide".into()));
        };
        let mut inbox_count = 0usize;
        for z_opt in raw_zones {
            let Some(z) = z_opt else {
                return Err(StoreError::InvalidJson("zone invalide".into()));
            };
            if z.items.is_none()
                || !(z.w > 0.0 && z.h > 0.0 && z.dx.is_finite() && z.dy.is_finite())
            {
                return Err(StoreError::InvalidJson("zone invalide".into()));
            }
            if z.is_inbox {
                inbox_count += 1;
            }
            if z.is_inbox && z.is_feed() {
                return Err(StoreError::InvalidJson(
                    "règle, recherche ou contexte invalide".into(),
                ));
            }
            if let Some(ref q) = z.query
                && (q.filter.is_none() || q.folder.is_none())
            {
                return Err(StoreError::InvalidJson(
                    "règle, recherche ou contexte invalide".into(),
                ));
            }
            if let Some(ref basket) = z.basket
                && basket
                    .iter()
                    .any(|p| p.as_deref().is_none_or(str::is_empty))
            {
                return Err(StoreError::InvalidJson(
                    "règle, recherche ou contexte invalide".into(),
                ));
            }
        }
        if !raw_zones.is_empty() && inbox_count != 1 {
            return Err(StoreError::InvalidJson(
                "il faut une zone « À trier » et une seule".into(),
            ));
        }
        let Some(ref raw_rules) = c.rules else {
            return Err(StoreError::InvalidJson(
                "règle, recherche ou contexte invalide".into(),
            ));
        };
        if raw_rules
            .iter()
            .any(|r| r.as_ref().is_none_or(|r| r.filter.is_none()))
        {
            return Err(StoreError::InvalidJson(
                "règle, recherche ou contexte invalide".into(),
            ));
        }
        let Some(ref raw_ctxs) = c.contexts else {
            return Err(StoreError::InvalidJson(
                "règle, recherche ou contexte invalide".into(),
            ));
        };
        if raw_ctxs.iter().any(|x| {
            x.as_ref()
                .is_none_or(|x| x.zones.is_none() || x.app.is_none() || x.screen.is_none())
        }) {
            return Err(StoreError::InvalidJson(
                "règle, recherche ou contexte invalide".into(),
            ));
        }
        Ok(c)
    }

    /// Charge `config.json`, ou restaure la dernière sauvegarde valide en cas d'erreur.
    pub fn load(&mut self) -> Result<(Option<Config>, Option<NaiveDateTime>), StoreError> {
        let backups = self.backups();
        if !self.file.exists() && backups.is_empty() {
            return Ok((None, None));
        }
        if self.file.exists() {
            if let Ok(text) = fs::read_to_string(&self.file)
                && let Ok(c) = Self::read(&text)
            {
                self.written_config = Some(Self::write(&c)?);
                return Ok((Some(c), None));
            }
            let stamp = Local::now().format("%Y%m%d-%H%M%S");
            let copy = self.dir.join(format!("config-illisible-{stamp}.json"));
            let _ = fs::copy(&self.file, copy);
        }
        for b in backups {
            if let Ok(text) = fs::read_to_string(&b)
                && let Ok(c) = Self::read(&text)
            {
                let dt = file_mtime_local(&b);
                return Ok((Some(c), Some(dt)));
            }
        }
        Err(StoreError::AllBroken(self.dir.clone()))
    }

    /// Enregistre `config.json` avec comparaison mémoire avant écriture et sauvegarde tournante (10 min).
    pub fn save(&mut self, c: &Config) -> Result<(), StoreError> {
        fs::create_dir_all(&self.backups_dir)?;
        let text = Self::write(c)?;
        if self.written_config.as_deref() == Some(text.as_str()) && self.file.exists() {
            return Ok(());
        }
        if self.file.exists() {
            if let Ok(existing) = fs::read_to_string(&self.file)
                && existing == text
            {
                self.written_config = Some(text);
                return Ok(());
            }
            let need_backup = match self.backups().first() {
                None => true,
                Some(last) => fs::metadata(last)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| SystemTime::now().duration_since(t).ok())
                    .is_none_or(|age| age > Duration::from_secs(600)),
            };
            if need_backup {
                self.backup()?;
            }
        }
        atomic_write(&self.file, text.as_bytes())?;
        self.written_config = Some(text);
        Ok(())
    }

    /// Sauvegarde la version courante de `config.json` si elle est valide (10 sauvegardes max).
    pub fn backup(&self) -> Result<(), StoreError> {
        fs::create_dir_all(&self.backups_dir)?;
        if !self.file.exists() {
            return Ok(());
        }
        let Ok(text) = fs::read_to_string(&self.file) else {
            return Ok(());
        };
        if Self::read(&text).is_err() {
            return Ok(());
        }
        let stamp = Local::now().format("%Y%m%d-%H%M%S-%3f");
        let to = self.backups_dir.join(format!("config-{stamp}.json"));
        fs::copy(&self.file, &to)?;
        for old in self.backups().into_iter().skip(Self::KEEP) {
            let _ = fs::remove_file(old);
        }
        Ok(())
    }

    fn backups(&self) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(&self.backups_dir) else {
            return Vec::new();
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.is_file()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("config-") && n.ends_with(".json"))
            })
            .collect();
        files.sort_by(|a, b| b.cmp(a));
        files
    }

    /// Sauvegarde l'historique d'annulation compressé en Brotli (`[[label, before], ...]`).
    pub fn save_history(&mut self, steps: &[Step]) -> Result<(), StoreError> {
        if let Some(ref prev) = self.written_history {
            if prev.as_slice() == steps {
                return Ok(());
            }
        } else if steps.is_empty() && !self.past_file.exists() {
            return Ok(());
        }
        fs::create_dir_all(&self.dir)?;
        let pairs: Vec<[&str; 2]> = steps
            .iter()
            .map(|s| [s.label.as_str(), s.before.as_str()])
            .collect();
        let json = serde_json::to_vec(&pairs)?;
        let mut compressed = Vec::new();
        let params = BrotliEncoderParams {
            quality: 9,
            ..Default::default()
        };
        brotli::BrotliCompress(&mut Cursor::new(&json), &mut compressed, &params)?;
        atomic_write(&self.past_file, &compressed)?;
        self.written_history = Some(steps.to_vec());
        Ok(())
    }

    /// Relit `annulations.br`. Retourne une liste vide si absent ou corrompu (ne bloque jamais le lancement).
    pub fn load_history(&mut self) -> Vec<Step> {
        if !self.file.exists() || !self.past_file.exists() {
            return Vec::new();
        }
        let result = (|| -> Result<Vec<Step>, StoreError> {
            let bytes = fs::read(&self.past_file)?;
            let mut decompressed = Vec::new();
            brotli::BrotliDecompress(&mut Cursor::new(&bytes), &mut decompressed)?;
            let raw: Vec<Value> = serde_json::from_slice(&decompressed)?;
            let mut out = Vec::with_capacity(raw.len());
            for item in raw {
                let arr = item
                    .as_array()
                    .ok_or_else(|| StoreError::InvalidJson("étape invalide".into()))?;
                if arr.len() != 2 {
                    return Err(StoreError::InvalidJson("étape invalide".into()));
                }
                let label = arr[0]
                    .as_str()
                    .ok_or_else(|| StoreError::InvalidJson("étape invalide".into()))?;
                let before = arr[1]
                    .as_str()
                    .ok_or_else(|| StoreError::InvalidJson("étape invalide".into()))?;
                Self::read(before)?;
                out.push(Step::new(label, before));
            }
            Ok(out)
        })();
        match result {
            Ok(steps) => {
                self.written_history = Some(steps.clone());
                steps
            }
            Err(_) => Vec::new(),
        }
    }

    pub fn save_snapshot(&self, c: &Config, name: &str) -> Result<(), StoreError> {
        fs::create_dir_all(&self.snaps_dir)?;
        let safe: String = name
            .chars()
            .map(|ch| {
                if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch < ' ' {
                    '-'
                } else {
                    ch
                }
            })
            .collect();
        let trimmed = safe.trim_matches(|c| c == ' ' || c == '.');
        let final_name: String = if trimmed.is_empty() {
            "-".into()
        } else {
            trimmed.chars().take(60).collect()
        };
        let stamp = Local::now().format("%Y%m%d-%H%M%S-%3f");
        let path = self.snaps_dir.join(format!("{stamp} {final_name}.json"));
        atomic_write(&path, Self::write(c)?.as_bytes())
    }

    pub fn snapshots(&self) -> Vec<Snapshot> {
        let mut all = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.snaps_dir) {
            for e in entries.filter_map(|e| e.ok()) {
                let p = e.path();
                if p.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                let stem = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string();
                let name = if stem.chars().count() > 20 {
                    stem.chars().skip(20).collect()
                } else {
                    "-".into()
                };
                all.push(Snapshot {
                    date: file_mtime_local(&p),
                    file: p,
                    name,
                });
            }
        }
        for b in self.backups() {
            all.push(Snapshot {
                date: file_mtime_local(&b),
                file: b,
                name: String::new(),
            });
        }
        all.sort_by_key(|a| std::cmp::Reverse(a.date));
        all
    }

    pub fn load_snapshot(&self, s: &Snapshot) -> Result<Config, StoreError> {
        let text = fs::read_to_string(&s.file)?;
        Self::read(&text)
    }
}

fn file_mtime_local(path: &Path) -> NaiveDateTime {
    let sys = fs::metadata(path)
        .and_then(|m| m.modified())
        .unwrap_or_else(|_| SystemTime::now());
    let dt: DateTime<Local> = sys.into();
    dt.naive_local()
}

/// Écriture atomique : fichier `.tmp`, `sync_all`, puis remplacement atomique Windows.
pub fn atomic_write(file: &Path, data: &[u8]) -> Result<(), StoreError> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = PathBuf::from(format!("{}.tmp", file.display()));
    {
        let mut f = File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    let src: Vec<u16> = tmp
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain([0])
        .collect();
    let dst: Vec<u16> = file
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain([0])
        .collect();
    // SAFETY: `src` et `dst` sont des chaînes UTF-16 terminées par NUL et valides pendant l'appel.
    unsafe {
        MoveFileExW(
            PCWSTR(src.as_ptr()),
            PCWSTR(dst.as_ptr()),
            MOVEFILE_REPLACE_EXISTING,
        )
    }
    .map_err(|e| StoreError::Io(std::io::Error::from_raw_os_error(e.code().0)))?;
    let _ = fs::remove_file(&tmp); // inoffensif si déjà déplacé
    Ok(())
}

/// Utilisé par `LoadHistory` Tests ou lecture brute si nécessaire.
#[allow(dead_code)]
pub fn read_all_bytes(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut f = File::open(path)?;
    let mut b = Vec::new();
    f.read_to_end(&mut b)?;
    Ok(b)
}
