//! Extension et helper : `chrono::NaiveDateTime` et sérialisation JSON compatible `.NET`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::{Deref, DerefMut};
use std::path::Path;

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, NaiveTime};
use serde::de::{self, Deserializer, MapAccess, Visitor};
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use crate::filter::{Filter, Shortcut, Sorting};
use crate::nls::eq_ignore_case;

/// Rectangle en pixels de l'écran virtuel.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl BoxRect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    #[inline]
    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    #[inline]
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    #[inline]
    pub fn overlaps(&self, other: BoxRect) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    #[inline]
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

/// Écran physique identifié de façon stable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Monitor {
    pub id: String,
    pub bounds: BoxRect,
    pub work: BoxRect,
    pub scale: f64,
    pub primary: bool,
}

macro_rules! pascal_enum_ci {
    ($name:ident { $($variant:ident),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub enum $name {
            #[default]
            $($variant,)+
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                let s = match self {
                    $(Self::$variant => stringify!($variant),)+
                };
                serializer.serialize_str(s)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct V;
                impl<'de> Visitor<'de> for V {
                    type Value = $name;
                    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                        f.write_str(concat!("a valid ", stringify!($name), " string"))
                    }
                    fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                        $(
                            if value.eq_ignore_ascii_case(stringify!($variant)) {
                                return Ok($name::$variant);
                            }
                        )+
                        Err(E::unknown_variant(value, &[$(stringify!($variant),)+]))
                    }
                }
                deserializer.deserialize_str(V)
            }
        }
    };
}

pascal_enum_ci!(Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight
});
pascal_enum_ci!(ThemeChoice { Auto, Dark, Light });
pascal_enum_ci!(TitleAlign {
    Left,
    Center,
    Right
});
pascal_enum_ci!(View {
    Icons,
    List,
    Details
});
pascal_enum_ci!(Sort {
    Auto,
    Name,
    Date,
    Size
});
pascal_enum_ci!(Act { Show, Hide, Roll });

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    ByHand,
    ByRule,
    Nowhere,
}

/// Dictionnaire `String -> NaiveDateTime` insensible à la casse (comme `StringComparer.OrdinalIgnoreCase`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlacedMap {
    inner: BTreeMap<String, NaiveDateTime>,
    /// Mappe `key.to_lowercase()` -> clé originale préservée.
    lower: HashMap<String, String>,
}

impl PlacedMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: String, val: NaiveDateTime) {
        let lk = key.to_lowercase();
        if let Some(prev) = self.lower.get(&lk) {
            if prev != &key {
                let prev_owned = prev.clone();
                self.inner.remove(&prev_owned);
                self.lower.insert(lk, key.clone());
            }
        } else {
            self.lower.insert(lk, key.clone());
        }
        self.inner.insert(key, val);
    }

    pub fn get(&self, key: &str) -> Option<&NaiveDateTime> {
        let lk = key.to_lowercase();
        self.lower.get(&lk).and_then(|orig| self.inner.get(orig))
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.lower.contains_key(&key.to_lowercase())
    }

    pub fn remove(&mut self, key: &str) -> Option<NaiveDateTime> {
        let lk = key.to_lowercase();
        if let Some(orig) = self.lower.remove(&lk) {
            self.inner.remove(&orig)
        } else {
            None
        }
    }

    pub fn try_add(&mut self, key: String, val: NaiveDateTime) {
        if !self.contains_key(&key) {
            self.insert(key, val);
        }
    }

    pub fn retain_keys<F: Fn(&str) -> bool>(&mut self, f: F) {
        let to_remove: Vec<String> = self
            .inner
            .keys()
            .filter(|k| !f(k.as_str()))
            .cloned()
            .collect();
        for k in to_remove {
            self.remove(&k);
        }
    }
}

impl Deref for PlacedMap {
    type Target = BTreeMap<String, NaiveDateTime>;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl DerefMut for PlacedMap {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl Serialize for PlacedMap {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.inner.len()))?;
        use serde::ser::SerializeMap;
        for (k, v) in &self.inner {
            map.serialize_entry(k, &v.format("%Y-%m-%dT%H:%M:%S%.f").to_string())?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for PlacedMap {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = PlacedMap;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a map of placed paths to ISO datetime strings")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut access: M) -> Result<Self::Value, M::Error> {
                let mut out = PlacedMap::new();
                while let Some((k, raw_v)) = access.next_entry::<String, String>()? {
                    let dt = parse_dotnet_datetime(&raw_v).map_err(de::Error::custom)?;
                    if !out.contains_key(&k) {
                        out.insert(k, dt);
                    }
                }
                Ok(out)
            }
        }
        deserializer.deserialize_map(V)
    }
}

/// Parse une date ISO-8601 produite par System.Text.Json (avec ou sans offset, fractions variables).
pub fn parse_dotnet_datetime(s: &str) -> Result<NaiveDateTime, String> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Ok(dt.naive_local());
    }
    for fmt in [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S",
    ] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(s, fmt) {
            return Ok(dt);
        }
    }
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Ok(d.and_time(NaiveTime::MIN));
    }
    Err(format!("date invalide: {s}"))
}

/// Élément du bureau ou d'un dossier.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub key: String,
    pub name: String,
    pub folder: bool,
    pub is_virtual: bool,
    pub can_rename: bool,
    pub can_delete: bool,
    pub modified: Option<NaiveDateTime>,
    pub size: i64,
    pub target: String,
}

impl Item {
    pub fn new(key: impl Into<String>, name: impl Into<String>, folder: bool) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            folder,
            is_virtual: false,
            can_rename: true,
            can_delete: true,
            modified: None,
            size: 0,
            target: String::new(),
        }
    }
}

/// Contenu d'une zone intelligente.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Query {
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub deep: bool,
    #[serde(rename = "if", default)]
    pub filter: Option<Filter>,
}

/// Règle de rangement automatique.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    #[serde(default = "Uuid::new_v4")]
    pub id: Uuid,
    #[serde(default)]
    pub zone: Uuid,
    #[serde(rename = "if", default)]
    pub filter: Option<Filter>,
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4(),
            zone: Uuid::nil(),
            filter: Some(Filter::default()),
        }
    }
}

impl Rule {
    pub fn new(zone: Uuid, filter: Filter) -> Self {
        Self {
            id: Uuid::new_v4(),
            zone,
            filter: Some(filter),
        }
    }

    pub fn cond(&self) -> Option<&Filter> {
        self.filter.as_ref()
    }
}

fn default_w() -> f64 {
    380.0
}
fn default_h() -> f64 {
    260.0
}
fn default_true() -> bool {
    true
}
fn default_peek() -> Shortcut {
    Shortcut::new(Shortcut::WIN | Shortcut::SHIFT, 0x45)
}
fn default_version() -> i32 {
    Config::CURRENT_VERSION
}
fn default_items_opt() -> Option<Vec<String>> {
    Some(Vec::new())
}
fn default_rules_opt() -> Option<Vec<Option<Rule>>> {
    Some(Vec::new())
}
fn default_contexts_opt() -> Option<Vec<Option<Context>>> {
    Some(Vec::new())
}
fn default_zones_opt() -> Option<Vec<Option<Zone>>> {
    Some(Vec::new())
}
fn default_settings_opt() -> Option<Settings> {
    Some(Settings::default())
}
fn default_asked_opt() -> Option<Vec<String>> {
    Some(Vec::new())
}
fn default_ctx_zones_opt() -> Option<BTreeMap<Uuid, Act>> {
    Some(BTreeMap::new())
}
fn default_string_opt() -> Option<String> {
    Some(String::new())
}

/// Zone à l'écran (classique, « À trier », dossier, intelligente, ou panier).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Zone {
    #[serde(default = "Uuid::new_v4")]
    pub id: Uuid,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub is_inbox: bool,
    #[serde(default)]
    pub monitor_id: String,
    #[serde(default)]
    pub corner: Corner,
    #[serde(default)]
    pub dx: f64,
    #[serde(default)]
    pub dy: f64,
    #[serde(default = "default_w")]
    pub w: f64,
    #[serde(default = "default_h")]
    pub h: f64,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "default_items_opt")]
    pub items: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<Query>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basket: Option<Vec<Option<String>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<Uuid>,
    #[serde(default)]
    pub front: bool,
    #[serde(default)]
    pub view: View,
    #[serde(default)]
    pub sort: Sort,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
    #[serde(default)]
    pub tint_icons: bool,
    #[serde(default)]
    pub private: bool,
}

impl Default for Zone {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4(),
            title: String::new(),
            is_inbox: false,
            monitor_id: String::new(),
            corner: Corner::TopLeft,
            dx: 0.0,
            dy: 0.0,
            w: default_w(),
            h: default_h(),
            collapsed: false,
            locked: false,
            items: Some(Vec::new()),
            folder: None,
            query: None,
            basket: None,
            ids: None,
            group: None,
            front: false,
            view: View::Icons,
            sort: Sort::Auto,
            tint: None,
            opacity: None,
            tint_icons: false,
            private: false,
        }
    }
}

impl Zone {
    pub fn is_feed(&self) -> bool {
        self.folder.is_some() || self.query.is_some() || self.basket.is_some()
    }

    pub fn order(&self) -> Sort {
        if self.sort != Sort::Auto {
            self.sort
        } else if self.query.is_some() {
            Sort::Date
        } else if self.folder.is_some() {
            Sort::Name
        } else {
            Sort::Auto
        }
    }

    pub fn items_slice(&self) -> &[String] {
        self.items.as_deref().unwrap_or(&[])
    }

    pub fn items_mut(&mut self) -> &mut Vec<String> {
        self.items.get_or_insert_with(Vec::new)
    }

    pub fn basket_strings(&self) -> Option<Vec<String>> {
        self.basket
            .as_ref()
            .map(|b| b.iter().filter_map(|x| x.clone()).collect())
    }

    pub fn set_basket(&mut self, paths: Vec<String>) {
        self.basket = Some(paths.into_iter().map(Some).collect());
    }
}

/// État courant utilisé pour évaluer les contextes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Situation {
    pub app: String,
    pub desktop: Uuid,
    pub screens: Vec<String>,
}

/// Contexte d'affichage temporaire.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Context {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub on: bool,
    #[serde(default = "default_string_opt")]
    pub app: Option<String>,
    #[serde(default)]
    pub desktop: Uuid,
    #[serde(default = "default_string_opt")]
    pub screen: Option<String>,
    #[serde(default = "default_ctx_zones_opt")]
    pub zones: Option<BTreeMap<Uuid, Act>>,
}

impl Default for Context {
    fn default() -> Self {
        Self {
            title: String::new(),
            on: false,
            app: Some(String::new()),
            desktop: Uuid::nil(),
            screen: Some(String::new()),
            zones: Some(BTreeMap::new()),
        }
    }
}

impl Context {
    pub const ONE_SCREEN: &'static str = "1";
    pub const MANY_SCREENS: &'static str = "2+";

    pub fn app_str(&self) -> &str {
        self.app.as_deref().unwrap_or("")
    }

    pub fn screen_str(&self) -> &str {
        self.screen.as_deref().unwrap_or("")
    }

    pub fn zones_map(&self) -> &BTreeMap<Uuid, Act> {
        static EMPTY: BTreeMap<Uuid, Act> = BTreeMap::new();
        self.zones.as_ref().unwrap_or(&EMPTY)
    }

    pub fn zones_mut(&mut self) -> &mut BTreeMap<Uuid, Act> {
        self.zones.get_or_insert_with(BTreeMap::new)
    }

    pub fn is_empty(&self) -> bool {
        Filter::words(Some(self.app_str())).is_empty()
            && self.desktop.is_nil()
            && self.screen_str().is_empty()
    }

    pub fn matches(&self, s: &Situation) -> bool {
        if self.is_empty() {
            return false;
        }
        let apps = Filter::words(Some(self.app_str()));
        if !apps.is_empty() {
            let matched = apps.iter().any(|a| {
                let trimmed = if a.len() >= 4 && a[a.len() - 4..].eq_ignore_ascii_case(".exe") {
                    &a[..a.len() - 4]
                } else {
                    a.as_str()
                };
                eq_ignore_case(trimmed, &s.app)
            });
            if !matched {
                return false;
            }
        }
        if !self.desktop.is_nil() && self.desktop != s.desktop {
            return false;
        }
        match self.screen_str() {
            "" => true,
            Self::ONE_SCREEN => s.screens.len() == 1,
            Self::MANY_SCREENS => s.screens.len() > 1,
            target => s.screens.iter().any(|sc| sc == target),
        }
    }
}

/// Réglages utilisateur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub theme: ThemeChoice,
    #[serde(default)]
    pub title_align: TitleAlign,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_font: Option<String>,
    #[serde(default)]
    pub title_bold: bool,
    #[serde(default)]
    pub title_italic: bool,
    #[serde(default = "default_asked_opt")]
    pub asked: Option<Vec<String>>,
    #[serde(default = "default_true")]
    pub open_on_hover: bool,
    #[serde(default = "default_true")]
    pub snap: bool,
    #[serde(default = "default_true")]
    pub dialogs: bool,
    #[serde(default = "default_peek")]
    pub peek: Shortcut,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::Auto,
            title_align: TitleAlign::Left,
            title_font: None,
            title_bold: false,
            title_italic: false,
            asked: Some(Vec::new()),
            open_on_hover: true,
            snap: true,
            dialogs: true,
            peek: default_peek(),
        }
    }
}

impl Settings {
    pub fn asked_mut(&mut self) -> &mut Vec<String> {
        self.asked.get_or_insert_with(Vec::new)
    }

    pub fn asked_slice(&self) -> &[String] {
        self.asked.as_deref().unwrap_or(&[])
    }
}

/// Configuration racine persistée dans `config.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(default = "default_version")]
    pub version: i32,
    #[serde(default)]
    pub welcomed: bool,
    #[serde(default = "default_settings_opt")]
    pub settings: Option<Settings>,
    #[serde(default = "default_zones_opt")]
    pub zones: Option<Vec<Option<Zone>>>,
    #[serde(default = "default_rules_opt")]
    pub rules: Option<Vec<Option<Rule>>>,
    #[serde(default = "default_contexts_opt")]
    pub contexts: Option<Vec<Option<Context>>>,
    #[serde(default)]
    pub placed: PlacedMap,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: Self::CURRENT_VERSION,
            welcomed: false,
            settings: Some(Settings::default()),
            zones: Some(Vec::new()),
            rules: Some(Vec::new()),
            contexts: Some(Vec::new()),
            placed: PlacedMap::new(),
        }
    }
}

impl Config {
    pub const CURRENT_VERSION: i32 = 1;

    pub fn settings(&self) -> &Settings {
        self.settings.as_ref().expect("settings validé")
    }

    pub fn settings_mut(&mut self) -> &mut Settings {
        self.settings.get_or_insert_with(Settings::default)
    }

    pub fn zones_vec(&self) -> Vec<&Zone> {
        self.zones
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .filter_map(|z| z.as_ref())
            .collect()
    }

    pub fn zones_owned(&self) -> Vec<Zone> {
        self.zones
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .filter_map(|z| z.clone())
            .collect()
    }

    pub fn set_zones(&mut self, zones: Vec<Zone>) {
        self.zones = Some(zones.into_iter().map(Some).collect());
    }

    pub fn zones_slice_mut(&mut self) -> &mut Vec<Option<Zone>> {
        self.zones.get_or_insert_with(Vec::new)
    }

    pub fn zone_by_id(&self, id: Uuid) -> Option<&Zone> {
        self.zones_vec().into_iter().find(|z| z.id == id)
    }

    pub fn zone_by_id_mut(&mut self, id: Uuid) -> Option<&mut Zone> {
        self.zones_slice_mut()
            .iter_mut()
            .filter_map(|z| z.as_mut())
            .find(|z| z.id == id)
    }

    pub fn rules_vec(&self) -> Vec<&Rule> {
        self.rules
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .filter_map(|r| r.as_ref())
            .collect()
    }

    pub fn rules_owned(&self) -> Vec<Rule> {
        self.rules
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .filter_map(|r| r.clone())
            .collect()
    }

    pub fn set_rules(&mut self, rules: Vec<Rule>) {
        self.rules = Some(rules.into_iter().map(Some).collect());
    }

    pub fn rules_slice_mut(&mut self) -> &mut Vec<Option<Rule>> {
        self.rules.get_or_insert_with(Vec::new)
    }

    pub fn contexts_vec(&self) -> Vec<&Context> {
        self.contexts
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .filter_map(|c| c.as_ref())
            .collect()
    }

    pub fn contexts_slice_mut(&mut self) -> &mut Vec<Option<Context>> {
        self.contexts.get_or_insert_with(Vec::new)
    }

    pub fn set_contexts(&mut self, contexts: Vec<Context>) {
        self.contexts = Some(contexts.into_iter().map(Some).collect());
    }

    pub fn inbox(&self) -> &Zone {
        self.zones_vec()
            .into_iter()
            .find(|z| z.is_inbox)
            .expect("zone À trier requise")
    }

    pub fn zone_of(&self, key: &str) -> Option<&Zone> {
        self.zones_vec()
            .into_iter()
            .find(|z| z.items_slice().iter().any(|k| eq_ignore_case(k, key)))
    }

    /// Range des éléments dans une zone, à une position donnée ou à la fin.
    pub fn assign(
        &mut self,
        keys: &[String],
        target_id: Uuid,
        mut index: usize,
        now: Option<NaiveDateTime>,
    ) {
        let contains_ci = |k: &str| keys.iter().any(|x| eq_ignore_case(x, k));
        if let Some(target) = self.zone_by_id(target_id) {
            let items = target.items_slice();
            if index < items.len() {
                let before = items.iter().take(index).filter(|k| contains_ci(k)).count();
                index = index.saturating_sub(before);
            }
        }
        for z in self.zones_slice_mut().iter_mut().filter_map(|z| z.as_mut()) {
            z.items_mut().retain(|k| !contains_ci(k));
        }
        let mut dedup: Vec<String> = Vec::new();
        for k in keys {
            if !dedup.iter().any(|x| eq_ignore_case(x, k)) {
                dedup.push(k.clone());
            }
        }
        if let Some(target) = self.zone_by_id_mut(target_id) {
            let items = target.items_mut();
            let pos = index.min(items.len());
            items.splice(pos..pos, dedup);
        }
        let ts = now.unwrap_or_else(|| Local::now().naive_local());
        for k in keys {
            self.placed.insert(k.clone(), ts);
        }
        let held: HashSet<String> = self
            .zones_vec()
            .into_iter()
            .flat_map(|z| z.items_slice().iter().map(|s| s.to_lowercase()))
            .collect();
        self.placed
            .retain_keys(|k| held.contains(&k.to_lowercase()));
    }

    /// Reporte un renommage dans les zones et/ou les paniers. Retourne `true` si au moins un élément correspondait.
    pub fn rename(&mut self, old_key: &str, new_key: &str, baskets_only: bool) -> bool {
        let mut found = false;
        let same = eq_ignore_case(old_key, new_key);
        for z in self.zones_slice_mut().iter_mut().filter_map(|z| z.as_mut()) {
            if !baskets_only {
                let items = z.items_mut();
                if let Some(pos) = items.iter().position(|k| eq_ignore_case(k, old_key)) {
                    if !same {
                        items.retain(|k| !eq_ignore_case(k, new_key));
                    }
                    if let Some(new_pos) = items.iter().position(|k| eq_ignore_case(k, old_key)) {
                        items[new_pos] = new_key.to_string();
                    } else if pos <= items.len() {
                        items.insert(pos, new_key.to_string());
                    }
                    found = true;
                }
            }
            if let Some(ref mut basket) = z.basket
                && let Some(pos) = basket
                    .iter()
                    .position(|k| k.as_deref().is_some_and(|s| eq_ignore_case(s, old_key)))
            {
                if !same {
                    basket.retain(|k| !k.as_deref().is_some_and(|s| eq_ignore_case(s, new_key)));
                }
                if let Some(new_pos) = basket
                    .iter()
                    .position(|k| k.as_deref().is_some_and(|s| eq_ignore_case(s, old_key)))
                {
                    basket[new_pos] = Some(new_key.to_string());
                } else if pos <= basket.len() {
                    basket.insert(pos, Some(new_key.to_string()));
                }
                found = true;
            }
        }
        if !baskets_only && let Some(day) = self.placed.remove(old_key) {
            self.placed.insert(new_key.to_string(), day);
        }
        found
    }

    /// Met des chemins dans un panier, sans doublon. Ceux qui y sont déjà changent de place.
    pub fn collect(paths: &[String], basket: &mut Zone, mut index: usize) {
        let contains_ci = |k: &str| paths.iter().any(|x| eq_ignore_case(x, k));
        let mut list = basket.basket_strings().unwrap_or_default();
        if index < list.len() {
            let before = list.iter().take(index).filter(|k| contains_ci(k)).count();
            index = index.saturating_sub(before);
        }
        list.retain(|k| !contains_ci(k));
        let mut dedup: Vec<String> = Vec::new();
        for p in paths {
            if !dedup.iter().any(|x| eq_ignore_case(x.as_str(), p.as_str())) {
                dedup.push(p.clone());
            }
        }
        let pos = index.min(list.len());
        list.splice(pos..pos, dedup);
        basket.set_basket(list);
    }

    /// Retire des chemins d'un panier donné, ou de tous les paniers.
    pub fn release(&mut self, paths: &[String], basket_id: Option<Uuid>) {
        let contains_ci = |k: &str| paths.iter().any(|x| eq_ignore_case(x, k));
        for z in self.zones_slice_mut().iter_mut().filter_map(|z| z.as_mut()) {
            if basket_id.is_some_and(|id| z.id != id) {
                continue;
            }
            if let Some(ref mut b) = z.basket {
                b.retain(|k| !k.as_deref().is_some_and(contains_ci));
            }
        }
    }

    /// Première règle qui correspond à l'élément (et vise une zone classique existante).
    pub fn rule_for<'a>(
        &self,
        item: &Item,
        now: NaiveDateTime,
        rules: Option<&'a [Rule]>,
    ) -> Option<&'a Rule> {
        let slice_owned;
        let candidates: Vec<&Rule> = match rules {
            Some(r) => r.iter().collect(),
            None => {
                slice_owned = self.rules_vec();
                slice_owned
            }
        };
        let _ = candidates;
        if let Some(rs) = rules {
            rs.iter().find(|r| {
                r.cond()
                    .is_some_and(|f| !f.is_empty() && f.matches(item, now))
                    && self.zone_by_id(r.zone).is_some_and(|z| !z.is_feed())
            })
        } else {
            None
        }
    }

    pub fn rule_for_self(&self, item: &Item, now: NaiveDateTime) -> Option<&Rule> {
        self.rules_vec().into_iter().find(|r| {
            r.cond()
                .is_some_and(|f| !f.is_empty() && f.matches(item, now))
                && self.zone_by_id(r.zone).is_some_and(|z| !z.is_feed())
        })
    }

    /// Répartit les éléments du bureau : chacun apparaît une fois et une seule.
    pub fn distribute(
        &self,
        present: &[Item],
        now: NaiveDateTime,
        rules_override: Option<&[Rule]>,
    ) -> BTreeMap<Uuid, Vec<Item>> {
        let mut left_lower: HashMap<String, Item> = HashMap::new();
        for i in present {
            left_lower.insert(i.key.to_lowercase(), i.clone());
        }
        let mut result: BTreeMap<Uuid, Vec<Item>> = self
            .zones_vec()
            .into_iter()
            .map(|z| (z.id, Vec::new()))
            .collect();

        for z in self.zones_vec().into_iter().filter(|z| !z.is_feed()) {
            for k in z.items_slice() {
                if let Some(item) = left_lower.remove(&k.to_lowercase())
                    && let Some(vec) = result.get_mut(&z.id)
                {
                    vec.push(item);
                }
            }
        }

        let inbox_id = self.inbox().id;
        let remaining: Vec<Item> = left_lower.into_values().collect();
        for item in Sorting::apply(&remaining, Sort::Name) {
            let target = match rules_override {
                Some(rs) => self.rule_for(&item, now, Some(rs)).map(|r| r.zone),
                None => self.rule_for_self(&item, now).map(|r| r.zone),
            }
            .unwrap_or(inbox_id);
            if let Some(vec) = result.get_mut(&target) {
                vec.push(item);
            }
        }

        for z in self.zones_vec() {
            let ord = z.order();
            if ord != Sort::Auto
                && let Some(vec) = result.get_mut(&z.id)
            {
                *vec = Sorting::apply(vec, ord);
            }
        }
        result
    }

    /// Pourquoi un élément du bureau est dans sa zone.
    pub fn why(
        &self,
        item: &Item,
        now: NaiveDateTime,
    ) -> (Reason, Option<Rule>, Option<NaiveDateTime>) {
        if self.zone_of(&item.key).is_some() {
            let day = self.placed.get(&item.key).copied();
            (Reason::ByHand, None, day)
        } else if let Some(r) = self.rule_for_self(item, now) {
            (Reason::ByRule, Some(r.clone()), None)
        } else {
            (Reason::Nowhere, None, None)
        }
    }

    /// Éléments qui changeraient de zone avec d'autres règles.
    pub fn effect(
        &self,
        rules: &[Rule],
        present: &[Item],
        now: NaiveDateTime,
    ) -> Vec<(Item, Zone, Zone)> {
        let to_map = |rs: Option<&[Rule]>| -> HashMap<String, Uuid> {
            let mut m = HashMap::new();
            for (zid, items) in self.distribute(present, now, rs) {
                for it in items {
                    m.insert(it.key.to_lowercase(), zid);
                }
            }
            m
        };
        let was = to_map(None);
        let will = to_map(Some(rules));
        let mut out = Vec::new();
        for item in Sorting::apply(present, Sort::Name) {
            let lk = item.key.to_lowercase();
            let (Some(&from_id), Some(&to_id)) = (was.get(&lk), will.get(&lk)) else {
                continue;
            };
            if from_id != to_id
                && let (Some(f), Some(t)) = (self.zone_by_id(from_id), self.zone_by_id(to_id))
            {
                out.push((item, f.clone(), t.clone()));
            }
        }
        out
    }

    /// Règle à proposer après trois rangements manuels semblables (même extension, même zone).
    pub fn learn(&self, moved: &[Item], zone_id: Uuid, now: NaiveDateTime) -> Option<Rule> {
        let z = self.zone_by_id(zone_id)?;
        if z.is_inbox || z.is_feed() {
            return None;
        }
        let ext_of = |key: &str| -> String {
            Path::new(key)
                .extension()
                .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
                .unwrap_or_default()
        };
        let asked = self.settings().asked_slice();
        for item in moved {
            if item.folder || item.is_virtual {
                continue;
            }
            let ext = ext_of(&item.key);
            if ext.is_empty() || ext == ".lnk" || ext == ".url" {
                continue;
            }
            let asked_key = format!("{}{}", z.id.simple(), ext);
            if asked.iter().any(|a| a == &asked_key) {
                continue;
            }
            if self
                .rule_for_self(item, now)
                .is_some_and(|r| r.zone == z.id)
            {
                continue;
            }
            let count = z
                .items_slice()
                .iter()
                .filter(|k| self.placed.contains_key(k) && ext_of(k) == ext)
                .count();
            if count >= 3 {
                return Some(Rule::new(
                    z.id,
                    Filter {
                        extensions: ext[1..].to_string(),
                        ..Default::default()
                    },
                ));
            }
        }
        None
    }

    /// Retient qu'une règle a déjà été proposée (hors portée de Ctrl+Z).
    pub fn remember_asked(&mut self, rule: &Rule) {
        let ext = rule
            .cond()
            .map(|f| format!(".{}", f.extensions))
            .unwrap_or_else(|| ".".to_string());
        let key = format!("{}{}", rule.zone.simple(), ext);
        self.settings_mut().asked_mut().push(key);
    }

    /// Effet des contextes actifs sur une zone : `(away, rolled)`.
    pub fn shape(&self, z: &Zone, s: &Situation) -> (bool, bool) {
        let on: Vec<&Context> = self
            .contexts_vec()
            .into_iter()
            .filter(|c| c.on && c.zones_map().contains_key(&z.id))
            .collect();
        if let Some(matched) = on.iter().find(|c| c.matches(s)) {
            match matched.zones_map().get(&z.id).copied() {
                Some(Act::Roll) => (false, true),
                Some(Act::Show) => (false, false),
                Some(Act::Hide) => (!z.is_inbox, false),
                None => (false, false),
            }
        } else {
            let away = !z.is_inbox
                && on
                    .iter()
                    .any(|c| c.zones_map().get(&z.id) == Some(&Act::Show) && !c.is_empty());
            (away, false)
        }
    }

    // ---- Onglets ----

    pub fn tabs(&self, zone_id: Uuid) -> Vec<Zone> {
        let Some(z) = self.zone_by_id(zone_id) else {
            return Vec::new();
        };
        if let Some(g) = z.group {
            self.zones_vec()
                .into_iter()
                .filter(|o| o.group == Some(g))
                .cloned()
                .collect()
        } else {
            vec![z.clone()]
        }
    }

    /// Une zone par fenêtre : celle de l'onglet affiché.
    pub fn fronts(&self) -> Vec<Zone> {
        let all = self.zones_owned();
        let mut out = Vec::new();
        for z in &all {
            if let Some(g) = z.group {
                let first_front = all
                    .iter()
                    .filter(|o| o.group == Some(g))
                    .find(|t| t.front)
                    .or_else(|| all.iter().find(|o| o.group == Some(g)));
                if first_front.is_some_and(|f| f.id == z.id) {
                    out.push(z.clone());
                }
            } else {
                out.push(z.clone());
            }
        }
        out
    }

    pub fn show(&mut self, zone_id: Uuid) {
        let group = self.zone_by_id(zone_id).and_then(|z| z.group);
        for z in self.zones_slice_mut().iter_mut().filter_map(|z| z.as_mut()) {
            if (group.is_some() && z.group == group) || z.id == zone_id {
                z.front = z.id == zone_id;
            }
        }
    }

    pub fn share(&mut self, zone_id: Uuid) {
        let Some(src) = self.zone_by_id(zone_id).cloned() else {
            return;
        };
        let group = src.group;
        for t in self.zones_slice_mut().iter_mut().filter_map(|z| z.as_mut()) {
            if t.id == src.id || (group.is_some() && t.group == group) {
                t.monitor_id = src.monitor_id.clone();
                t.corner = src.corner;
                t.dx = src.dx;
                t.dy = src.dy;
                t.w = src.w;
                t.h = src.h;
                t.collapsed = src.collapsed;
                t.locked = src.locked;
            }
        }
    }

    pub fn merge(&mut self, from_id: Uuid, into_id: Uuid) {
        let moving = self.tabs(from_id);
        if moving.is_empty() || moving.iter().any(|z| z.id == into_id) {
            return;
        }
        let g = match self.zone_by_id_mut(into_id) {
            Some(into) => *into.group.get_or_insert_with(Uuid::new_v4),
            None => return,
        };
        let moving_ids: HashSet<Uuid> = moving.iter().map(|z| z.id).collect();
        let mut zones = self.zones_owned();
        zones.retain(|z| !moving_ids.contains(&z.id));
        let mut moved: Vec<Zone> = moving
            .into_iter()
            .map(|mut z| {
                z.group = Some(g);
                z
            })
            .collect();
        let insert_at = zones
            .iter()
            .rposition(|z| z.group == Some(g))
            .map(|i| i + 1)
            .unwrap_or(zones.len());
        zones.splice(insert_at..insert_at, moved.drain(..));
        self.set_zones(zones);
        self.share(into_id);
        self.show(from_id);
    }

    pub fn order(&mut self, zone_id: Uuid, before_id: Option<Uuid>) {
        if before_id == Some(zone_id) {
            return;
        }
        let mut zones = self.zones_owned();
        let Some(pos) = zones.iter().position(|z| z.id == zone_id) else {
            return;
        };
        let z = zones.remove(pos);
        let group = z.group;
        let insert_at = match before_id {
            None => zones
                .iter()
                .rposition(|t| t.group == group)
                .map(|i| i + 1)
                .unwrap_or(zones.len()),
            Some(bid) => zones
                .iter()
                .position(|t| t.id == bid)
                .unwrap_or(zones.len()),
        };
        zones.insert(insert_at, z);
        self.set_zones(zones);
    }

    pub fn split(&mut self, zone_id: Uuid) {
        let Some(group) = self.zone_by_id(zone_id).and_then(|z| z.group) else {
            return;
        };
        let rest_ids: Vec<Uuid> = self
            .zones_vec()
            .into_iter()
            .filter(|t| t.group == Some(group) && t.id != zone_id)
            .map(|t| t.id)
            .collect();
        if let Some(z) = self.zone_by_id_mut(zone_id) {
            z.group = None;
        }
        if rest_ids.len() == 1
            && let Some(last) = self.zone_by_id_mut(rest_ids[0])
        {
            last.group = None;
        }
    }

    pub fn remove(&mut self, zone_id: Uuid) {
        self.split(zone_id);
        self.zones_slice_mut()
            .retain(|z| z.as_ref().is_some_and(|z| z.id != zone_id));
        self.rules_slice_mut()
            .retain(|r| r.as_ref().is_some_and(|r| r.zone != zone_id));
        for c in self
            .contexts_slice_mut()
            .iter_mut()
            .filter_map(|c| c.as_mut())
        {
            c.zones_mut().remove(&zone_id);
        }
    }

    pub fn missing(&self, past: &Config) -> Vec<Zone> {
        let cur = self.zones_vec();
        past.zones_owned()
            .into_iter()
            .filter(|z| {
                !cur.iter()
                    .any(|o| o.id == z.id || (o.is_inbox && z.is_inbox))
            })
            .collect()
    }

    pub fn bring(&mut self, past: &Config) {
        let back = self.missing(past);
        if back.is_empty() {
            return;
        }
        let back_ids: HashSet<Uuid> = back.iter().map(|z| z.id).collect();
        let taken: HashSet<String> = self
            .zones_vec()
            .into_iter()
            .flat_map(|z| z.items_slice().iter().map(|s| s.to_lowercase()))
            .collect();
        let past_zones = past.zones_owned();
        let past_rules = past.rules_owned();

        for mut z in back {
            let past_idx = past_zones.iter().position(|p| p.id == z.id).unwrap_or(0);
            let before_id = past_zones[..past_idx]
                .iter()
                .rev()
                .find(|p| self.zone_by_id(p.id).is_some())
                .map(|p| p.id);
            let mut zones = self.zones_owned();
            let insert_at = match before_id {
                Some(bid) => zones
                    .iter()
                    .position(|o| o.id == bid)
                    .map(|i| i + 1)
                    .unwrap_or(0),
                None => 0,
            };
            z.items_mut().retain(|k| !taken.contains(&k.to_lowercase()));
            for k in z.items_slice() {
                if let Some(&day) = past.placed.get(k) {
                    self.placed.try_add(k.clone(), day);
                }
            }
            let group_opt = z.group;
            let zid = z.id;
            zones.insert(insert_at, z);
            self.set_zones(zones);

            if let Some(tab_id) = self
                .tabs(zid)
                .into_iter()
                .find(|t| !back_ids.contains(&t.id))
                .map(|t| t.id)
            {
                let mut cur = self.zones_owned();
                if let Some(tab) = cur.iter().find(|x| x.id == tab_id).cloned() {
                    if let Some(me) = cur.iter_mut().find(|x| x.id == zid) {
                        me.monitor_id = tab.monitor_id;
                        me.corner = tab.corner;
                        me.dx = tab.dx;
                        me.dy = tab.dy;
                        me.w = tab.w;
                        me.h = tab.h;
                        me.collapsed = tab.collapsed;
                        me.locked = tab.locked;
                    }
                    self.set_zones(cur);
                }
            } else if let Some(g) = group_opt {
                let count_in_back = past_zones
                    .iter()
                    .filter(|t| back_ids.contains(&t.id) && t.group == Some(g))
                    .count();
                if count_in_back < 2
                    && let Some(me) = self.zone_by_id_mut(zid)
                {
                    me.group = None;
                }
            }

            for r in past_rules.iter().filter(|r| r.zone == zid) {
                self.rules_slice_mut().push(Some(r.clone()));
            }
            for c in past.contexts_vec() {
                if let Some(&act) = c.zones_map().get(&zid)
                    && let Some(cur_ctx) = self
                        .contexts_slice_mut()
                        .iter_mut()
                        .filter_map(|x| x.as_mut())
                        .find(|o| o.title == c.title)
                {
                    cur_ctx.zones_mut().entry(zid).or_insert(act);
                }
            }
        }
    }
}
