//! Filtres, recherche insensible aux accents, tri naturel et validation des raccourcis globaux.

use std::collections::HashMap;
use std::path::Path;

use chrono::NaiveDateTime;
use serde::de::{self, Deserializer, Visitor};
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};

use crate::model::{Item, Sort};
use crate::nls::{compare_natural, eq_ignore_case, find_nls};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Kind {
    #[default]
    Any,
    Programs,
    Documents,
    Media,
    Archives,
    Folders,
}

impl Serialize for Kind {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let s = match self {
            Kind::Any => "Any",
            Kind::Programs => "Programs",
            Kind::Documents => "Documents",
            Kind::Media => "Media",
            Kind::Archives => "Archives",
            Kind::Folders => "Folders",
        };
        serializer.serialize_str(s)
    }
}

impl<'de> Deserialize<'de> for Kind {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Kind;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a Kind string")
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                match value.to_ascii_lowercase().as_str() {
                    "any" => Ok(Kind::Any),
                    "programs" => Ok(Kind::Programs),
                    "documents" => Ok(Kind::Documents),
                    "media" => Ok(Kind::Media),
                    "archives" => Ok(Kind::Archives),
                    "folders" => Ok(Kind::Folders),
                    _ => Err(E::unknown_variant(
                        value,
                        &[
                            "Any",
                            "Programs",
                            "Documents",
                            "Media",
                            "Archives",
                            "Folders",
                        ],
                    )),
                }
            }
        }
        deserializer.deserialize_str(V)
    }
}

pub struct Kinds;

impl Kinds {
    pub fn of(item: &Item) -> Kind {
        if item.folder {
            return Kind::Folders;
        }
        let ext = Path::new(&item.key)
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy().to_ascii_lowercase()))
            .unwrap_or_default();
        match ext.as_str() {
            ".lnk" | ".exe" | ".url" | ".appref-ms" | ".bat" | ".cmd" | ".msi" => Kind::Programs,
            ".pdf" | ".doc" | ".docx" | ".odt" | ".rtf" | ".txt" | ".md" | ".xls" | ".xlsx"
            | ".ods" | ".csv" | ".ppt" | ".pptx" | ".odp" | ".html" => Kind::Documents,
            ".png" | ".jpg" | ".jpeg" | ".gif" | ".webp" | ".bmp" | ".svg" | ".heic" | ".psd"
            | ".mp3" | ".wav" | ".flac" | ".m4a" | ".mp4" | ".mkv" | ".mov" | ".avi" | ".webm" => {
                Kind::Media
            }
            ".zip" | ".7z" | ".rar" | ".tar" | ".gz" | ".iso" => Kind::Archives,
            _ => Kind::Any,
        }
    }
}

/// Critères d'une règle ou d'une recherche.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filter {
    #[serde(default)]
    pub kind: Kind,
    #[serde(default)]
    pub extensions: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub days: i32,
    #[serde(default)]
    pub megabytes: i32,
    #[serde(default)]
    pub target: String,
}

impl Filter {
    pub fn is_empty(&self) -> bool {
        self.kind == Kind::Any
            && self.days == 0
            && self.megabytes == 0
            && Self::words(Some(&self.extensions)).len()
                + Self::words(Some(&self.name)).len()
                + Self::words(Some(&self.target)).len()
                == 0
    }

    pub fn words(s: Option<&str>) -> Vec<String> {
        s.unwrap_or("")
            .split([',', ';'])
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .map(ToOwned::to_owned)
            .collect()
    }

    pub fn matches(&self, item: &Item, now: NaiveDateTime) -> bool {
        if self.kind != Kind::Any && Kinds::of(item) != self.kind {
            return false;
        }
        let exts = Self::words(Some(&self.extensions));
        if !exts.is_empty() {
            if item.folder || item.is_virtual {
                return false;
            }
            let item_ext = Path::new(&item.key)
                .extension()
                .map(|e| e.to_string_lossy().to_string())
                .unwrap_or_default();
            if !exts
                .iter()
                .any(|e| eq_ignore_case(e.trim_start_matches(['*', '.']), &item_ext))
            {
                return false;
            }
        }
        let names = Self::words(Some(&self.name));
        if !names.is_empty() && !names.iter().any(|n| Search::find(&item.name, n).is_some()) {
            return false;
        }
        let targets = Self::words(Some(&self.target));
        if !targets.is_empty() {
            let t_lower = item.target.to_lowercase();
            if !targets.iter().any(|t| t_lower.contains(&t.to_lowercase())) {
                return false;
            }
        }
        if self.days != 0 {
            let Some(modified) = item.modified else {
                return false;
            };
            let diff_days = (now - modified).num_milliseconds() as f64 / 86_400_000.0;
            let recent = diff_days < (self.days.unsigned_abs() as f64);
            if recent != (self.days > 0) {
                return false;
            }
        }
        if self.megabytes == 0 {
            true
        } else {
            !item.folder
                && !item.is_virtual
                && (item.size > (self.megabytes.unsigned_abs() as i64) * 1_048_576)
                    == (self.megabytes > 0)
        }
    }

    /// Critère qui décrit le mieux un contenu existant (2/3 au moins).
    pub fn guess(items: &[Item]) -> Self {
        if items.is_empty() {
            return Self::default();
        }
        let mut ext_counts: HashMap<String, usize> = HashMap::new();
        for i in items {
            if !i.folder
                && let Some(ext) = Path::new(&i.key).extension()
            {
                let e = format!(".{}", ext.to_string_lossy().to_lowercase());
                *ext_counts.entry(e).or_insert(0) += 1;
            }
        }
        if let Some((ext, _)) = ext_counts
            .into_iter()
            .find(|(_, count)| count * 3 >= items.len() * 2)
            && ext != ".lnk"
        {
            return Self {
                extensions: ext[1..].to_string(),
                ..Default::default()
            };
        }
        let mut kind_counts: HashMap<Kind, usize> = HashMap::new();
        for i in items {
            *kind_counts.entry(Kinds::of(i)).or_insert(0) += 1;
        }
        let kind = kind_counts
            .into_iter()
            .find(|(k, count)| *k != Kind::Any && count * 3 >= items.len() * 2)
            .map(|(k, _)| k)
            .unwrap_or(Kind::Any);
        Self {
            kind,
            ..Default::default()
        }
    }
}

pub struct Search;

impl Search {
    pub fn find(name: &str, word: &str) -> Option<(usize, usize)> {
        find_nls(name, word)
    }

    fn words(text: &str) -> Vec<&str> {
        text.split(' ').filter(|w| !w.is_empty()).collect()
    }

    pub fn match_text(name: &str, text: &str) -> bool {
        Self::words(text)
            .iter()
            .all(|w| Self::find(name, w).is_some())
    }

    /// Passages à surligner (byte_start, byte_len) en UTF-8, triés et sans recouvrement.
    pub fn marks(name: &str, text: &str) -> Vec<(usize, usize)> {
        let mut hits: Vec<(usize, usize)> = Self::words(text)
            .iter()
            .filter_map(|w| Self::find(name, w))
            .collect();
        hits.sort_by_key(|m| m.0);
        let mut out: Vec<(usize, usize)> = Vec::new();
        for m in hits {
            if let Some(last) = out.last()
                && m.0 < last.0 + last.1
            {
                continue;
            }
            out.push(m);
        }
        out
    }

    /// 0 : début du nom ; 1 : début de mot ; 2 : ailleurs ; 3..5 : idem premier mot seulement ; 6 : absent.
    pub fn rank(name: &str, text: &str) -> i32 {
        let place = |w: &str| -> Option<i32> {
            let (at, _) = Self::find(name, w)?;
            if at == 0 {
                return Some(0);
            }
            let prev = name[..at].chars().next_back()?;
            Some(if prev.is_alphanumeric() { 2 } else { 1 })
        };
        if let Some(r) = place(text.trim()) {
            return r;
        }
        3 + Self::words(text)
            .first()
            .and_then(|w| place(w))
            .unwrap_or(3)
    }
}

pub struct Sorting;

impl Sorting {
    pub fn apply(items: &[Item], by: Sort) -> Vec<Item> {
        let mut out = items.to_vec();
        match by {
            Sort::Name => out.sort_by(|a, b| {
                (!a.folder)
                    .cmp(&(!b.folder))
                    .then_with(|| compare_natural(&a.name, &b.name))
            }),
            Sort::Date => out.sort_by(|a, b| {
                b.modified
                    .cmp(&a.modified)
                    .then_with(|| compare_natural(&a.name, &b.name))
            }),
            Sort::Size => out.sort_by(|a, b| {
                b.size
                    .cmp(&a.size)
                    .then_with(|| compare_natural(&a.name, &b.name))
            }),
            Sort::Auto => {}
        }
        out
    }
}

/// Raccourci clavier global (`RegisterHotKey`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shortcut {
    #[serde(default)]
    pub mods: i32,
    #[serde(default)]
    pub key: i32,
}

impl Shortcut {
    pub const ALT: i32 = 1;
    pub const CTRL: i32 = 2;
    pub const SHIFT: i32 = 4;
    pub const WIN: i32 = 8;

    pub const fn new(mods: i32, key: i32) -> Self {
        Self { mods, key }
    }

    /// Lettres, chiffres, espace et F1..F24. Jamais Ctrl+Alt (AltGr) ni Win+Espace.
    pub fn allowed(&self) -> bool {
        (self.mods & !15) == 0
            && (self.mods & (Self::CTRL | Self::ALT)) != (Self::CTRL | Self::ALT)
            && ((0x70..=0x87).contains(&self.key)
                || ((self.mods & (Self::ALT | Self::CTRL | Self::WIN)) != 0
                    && ((0x30..=0x39).contains(&self.key)
                        || (0x41..=0x5A).contains(&self.key)
                        || (self.key == 0x20 && (self.mods & Self::WIN) == 0))))
    }
}
