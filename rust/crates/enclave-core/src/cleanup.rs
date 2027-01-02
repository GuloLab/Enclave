//! Ménage assisté : analyse en lecture seule (raccourcis cassés/injoignables, doublons, fichiers oubliés 90 j).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, Prefix};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Local, NaiveDateTime};
use sha2::{Digest, Sha256};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_OFFLINE, GetFileAttributesW};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::core::PCWSTR;

use crate::model::{Item, Sort};
use crate::nls::compare_natural;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Flaw {
    Unreachable,
    Broken,
    Twin,
    Old,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub item: Item,
    pub flaw: Flaw,
    pub detail: String,
}

pub struct Cleanup;

impl Cleanup {
    pub const DAYS: i64 = 90;
    const ONLINE_ATTRS: u32 = FILE_ATTRIBUTE_OFFLINE.0 | 0x440000;

    fn is_shortcut(item: &Item) -> bool {
        Path::new(&item.key)
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .is_some_and(|e| e == "lnk" || e == "url")
    }

    /// Analyse `items` sans jamais rien modifier ni télécharger de fichier en ligne.
    pub fn scan(items: &[Item], now: NaiveDateTime, patience: Duration) -> Vec<Finding> {
        let mut found = Self::shortcuts(items, patience);
        let flagged_keys: HashSet<String> =
            found.iter().map(|f| f.item.key.to_lowercase()).collect();

        let files: Vec<&Item> = items
            .iter()
            .filter(|i| !i.folder && !i.is_virtual && !flagged_keys.contains(&i.key.to_lowercase()))
            .collect();

        // Doublons : taille > 0 -> empreinte 64 Ko -> empreinte complète si > 64 Ko.
        let mut by_size: BTreeMap<i64, Vec<&Item>> = BTreeMap::new();
        for &i in &files {
            if i.size > 0 {
                by_size.entry(i.size).or_default().push(i);
            }
        }
        for (size, group) in by_size {
            if group.len() < 2 {
                continue;
            }
            let mut by_head: HashMap<String, Vec<&Item>> = HashMap::new();
            for &i in &group {
                if !Self::readable(i) {
                    continue;
                }
                let h = Self::hash(&i.key, 65_536);
                if !h.is_empty() {
                    by_head.entry(h).or_default().push(i);
                }
            }
            for (_, head_group) in by_head {
                if head_group.len() < 2 {
                    continue;
                }
                let twin_groups: Vec<Vec<&Item>> = if size <= 65_536 {
                    vec![head_group]
                } else {
                    let mut by_full: HashMap<String, Vec<&Item>> = HashMap::new();
                    for &i in &head_group {
                        let h = Self::hash(&i.key, u64::MAX);
                        if !h.is_empty() {
                            by_full.entry(h).or_default().push(i);
                        }
                    }
                    by_full.into_values().filter(|g| g.len() > 1).collect()
                };
                for twins in twin_groups {
                    let keep = twins
                        .iter()
                        .copied()
                        .min_by(|a, b| {
                            a.name
                                .len()
                                .cmp(&b.name.len())
                                .then_with(|| compare_natural(&a.name, &b.name))
                                .then_with(|| a.key.cmp(&b.key))
                        })
                        .expect("twins non vide");
                    for t in twins {
                        if t.key != keep.key {
                            found.push(Finding {
                                item: t.clone(),
                                flaw: Flaw::Twin,
                                detail: keep.name.clone(),
                            });
                        }
                    }
                }
            }
        }

        // Fichiers oubliés > 90 jours (on prend le max entre création et modification).
        let already: HashSet<String> = found.iter().map(|f| f.item.key.to_lowercase()).collect();
        let mut olds: Vec<&Item> = files
            .into_iter()
            .filter(|i| {
                !Self::is_shortcut(i)
                    && !already.contains(&i.key.to_lowercase())
                    && i.modified.is_some()
                    && Self::newest(i).is_some_and(|d| {
                        (now - d).num_milliseconds() as f64 / 86_400_000.0 > (Self::DAYS as f64)
                    })
            })
            .collect();
        olds.sort_by_key(|a| a.modified);
        for o in olds {
            found.push(Finding {
                item: o.clone(),
                flaw: Flaw::Old,
                detail: String::new(),
            });
        }
        let _ = Sort::Auto;
        found
    }

    fn shortcuts(items: &[Item], patience: Duration) -> Vec<Finding> {
        let mut groups: HashMap<String, Vec<(Item, String)>> = HashMap::new();
        for i in items.iter().filter(|i| !i.is_virtual) {
            let expanded = expand_env(&i.target);
            if expanded.contains("://") || !is_fully_qualified(&expanded) {
                continue;
            }
            if let Some(root) = path_root(&expanded) {
                groups
                    .entry(root.to_lowercase())
                    .or_default()
                    .push((i.clone(), expanded));
            }
        }
        if groups.is_empty() {
            return Vec::new();
        }
        let deadline = std::time::Instant::now() + patience;
        let mut waiters = Vec::with_capacity(groups.len());
        for (_, links) in groups {
            let root = path_root(&links[0].1).unwrap_or_default();
            let check_paths: Vec<String> = links.iter().map(|(_, p)| p.clone()).collect();
            let (tx, rx) = mpsc::channel();
            thread::spawn(move || {
                let res = if Path::new(&root).is_dir() {
                    Some(
                        check_paths
                            .iter()
                            .map(|p| is_missing(p))
                            .collect::<Vec<bool>>(),
                    )
                } else {
                    None
                };
                let _ = tx.send(res);
            });
            waiters.push((links, rx));
        }

        let mut out = Vec::new();
        for (links, rx) in waiters {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            match rx.recv_timeout(remaining) {
                Ok(Some(missing)) => {
                    for ((item, target), is_miss) in links.into_iter().zip(missing) {
                        if is_miss {
                            out.push(Finding {
                                item,
                                flaw: Flaw::Broken,
                                detail: target,
                            });
                        }
                    }
                }
                _ => {
                    for (item, target) in links {
                        out.push(Finding {
                            item,
                            flaw: Flaw::Unreachable,
                            detail: target,
                        });
                    }
                }
            }
        }
        out.sort_by(|a, b| {
            a.flaw
                .cmp(&b.flaw)
                .then_with(|| compare_natural(&a.item.name, &b.item.name))
        });
        out
    }

    fn readable(item: &Item) -> bool {
        fs::metadata(&item.key)
            .map(|m| (m.file_attributes() & Self::ONLINE_ATTRS) == 0)
            .unwrap_or(false)
    }

    fn newest(item: &Item) -> Option<NaiveDateTime> {
        let modified = item.modified?;
        let created_sys = fs::metadata(&item.key).and_then(|m| m.created()).ok()?;
        let created: DateTime<Local> = created_sys.into();
        let created_naive = created.naive_local();
        let _ = SystemTime::UNIX_EPOCH;
        Some(if created_naive > modified {
            created_naive
        } else {
            modified
        })
    }

    fn hash(path: &str, max_bytes: u64) -> String {
        let Ok(mut f) = File::open(path) else {
            return String::new();
        };
        let mut hasher = Sha256::new();
        if max_bytes == u64::MAX {
            let mut buf = [0u8; 65_536];
            loop {
                match f.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => hasher.update(&buf[..n]),
                    Err(_) => return String::new(),
                }
            }
        } else {
            let mut remaining = max_bytes as usize;
            let mut buf = vec![0u8; remaining.min(65_536)];
            while remaining > 0 {
                let to_read = remaining.min(buf.len());
                match f.read(&mut buf[..to_read]) {
                    Ok(0) => break,
                    Ok(n) => {
                        hasher.update(&buf[..n]);
                        remaining -= n;
                    }
                    Err(_) => return String::new(),
                }
            }
        }
        let digest = hasher.finalize();
        let mut hex = String::with_capacity(digest.len() * 2);
        for b in digest {
            use std::fmt::Write;
            let _ = write!(&mut hex, "{b:02X}");
        }
        hex
    }
}

fn expand_env(input: &str) -> String {
    if !input.contains('%') {
        return input.to_string();
    }
    let wide: Vec<u16> = input.encode_utf16().chain([0]).collect();
    // SAFETY: appel initial pour déterminer la taille du tampon requis.
    let needed = unsafe { ExpandEnvironmentStringsW(PCWSTR(wide.as_ptr()), None) };
    if needed == 0 {
        return input.to_string();
    }
    let mut buf = vec![0u16; needed as usize];
    // SAFETY: `buf` a la taille retournée par l'appel précédent.
    let written = unsafe { ExpandEnvironmentStringsW(PCWSTR(wide.as_ptr()), Some(&mut buf)) };
    if written == 0 {
        return input.to_string();
    }
    let len = (written as usize).saturating_sub(1).min(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

fn is_fully_qualified(path: &str) -> bool {
    let mut comps = Path::new(path).components();
    matches!(
        (comps.next(), comps.next()),
        (Some(Component::Prefix(p)), Some(Component::RootDir))
            if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_) | Prefix::UNC(_, _) | Prefix::VerbatimUNC(_, _))
    )
}

fn path_root(path: &str) -> Option<String> {
    let mut comps = Path::new(path).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Prefix(p)), Some(Component::RootDir)) => {
            let mut s = p.as_os_str().to_string_lossy().to_string();
            s.push('\\');
            Some(s)
        }
        _ => None,
    }
}

fn is_missing(path: &str) -> bool {
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    // SAFETY: `wide` est terminée par NUL.
    let attrs = unsafe { GetFileAttributesW(PCWSTR(wide.as_ptr())) };
    if attrs != u32::MAX {
        return false;
    }
    let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
    err == ERROR_FILE_NOT_FOUND.0 || err == ERROR_PATH_NOT_FOUND.0
}
