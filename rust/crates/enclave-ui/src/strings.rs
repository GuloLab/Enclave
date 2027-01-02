//! Chaînes localisées issues de `src/Enclave/UI/Strings.resx` et formatages français.

use chrono::NaiveDateTime;
use enclave_core::{Filter, Kind, Shortcut};

include!(concat!(env!("OUT_DIR"), "/strings_gen.rs"));

/// Retourne la chaîne associée à `key`, ou `key` si absente.
#[inline]
pub fn t(key: &str) -> &'static str {
    raw(key).unwrap_or("")
}

/// Retourne une chaîne avec repli sur `key` (pratique pour `Starter::propose`).
pub fn t_owned(key: &str) -> String {
    raw(key).unwrap_or(key).to_string()
}

/// Remplace `{0}`, `{1}`, `{2}` (et `{0:...}` sans panique).
pub fn fmt(key: &str, args: &[&str]) -> String {
    let tpl = raw(key).unwrap_or(key);
    format_template(tpl, args)
}

pub fn format_template(tpl: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(tpl.len() + 32);
    let mut rest = tpl;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        if let Some(close) = after.find('}') {
            let inside = &after[..close];
            let idx_str = inside.split(':').next().unwrap_or("");
            if let Ok(idx) = idx_str.parse::<usize>()
                && let Some(val) = args.get(idx)
            {
                out.push_str(val);
            } else {
                out.push('{');
                out.push_str(inside);
                out.push('}');
            }
            rest = &after[close + 1..];
        } else {
            out.push('{');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

pub fn month_fr(month: u32) -> &'static str {
    match month {
        1 => "janvier",
        2 => "février",
        3 => "mars",
        4 => "avril",
        5 => "mai",
        6 => "juin",
        7 => "juillet",
        8 => "août",
        9 => "septembre",
        10 => "octobre",
        11 => "novembre",
        12 => "décembre",
        _ => "",
    }
}

pub fn format_date_long(dt: NaiveDateTime) -> String {
    use chrono::Datelike;
    format!("{} {} {}", dt.day(), month_fr(dt.month()), dt.year())
}

pub fn format_date_time_short(dt: NaiveDateTime) -> String {
    use chrono::{Datelike, Timelike};
    format!(
        "{} {} à {:02}:{:02}",
        dt.day(),
        month_fr(dt.month()),
        dt.hour(),
        dt.minute()
    )
}

pub fn format_restored(dt: NaiveDateTime) -> String {
    let tpl = t("Restored");
    let day_month = {
        use chrono::Datelike;
        format!("{} {}", dt.day(), month_fr(dt.month()))
    };
    let hhmm = {
        use chrono::Timelike;
        format!("{:02}:{:02}", dt.hour(), dt.minute())
    };
    tpl.replace("{0:d MMMM}", &day_month)
        .replace("{0:HH:mm}", &hhmm)
}

pub fn format_why_hand(dt: NaiveDateTime) -> String {
    let tpl = t("WhyHand");
    tpl.replace("{0:d MMMM yyyy}", &format_date_long(dt))
}

/// Formate une taille en octets avec virgule française (`o`, `Ko`, `Mo`, `Go`, `To`).
pub fn format_size(bytes: i64) -> String {
    let bytes = bytes.max(0) as f64;
    if bytes < 1024.0 {
        return format!("{} o", bytes as i64);
    }
    const UNITS: [&str; 4] = ["Ko", "Mo", "Go", "To"];
    let mut val = bytes / 1024.0;
    let mut unit = 0usize;
    while val >= 1024.0 && unit + 1 < UNITS.len() {
        val /= 1024.0;
        unit += 1;
    }
    if val >= 100.0 {
        format!("{} {}", val.round_ties_even() as i64, UNITS[unit])
    } else {
        format!("{:.1} {}", val, UNITS[unit]).replace('.', ",")
    }
}

/// Formate un raccourci clavier lisible (`Win + Maj + E`, etc.).
pub fn format_keys(s: Shortcut) -> String {
    if s.key == 0 {
        return t("PeekNone").to_string();
    }
    let mut parts: Vec<String> = Vec::new();
    if (s.mods & Shortcut::WIN) != 0 {
        parts.push("Win".into());
    }
    if (s.mods & Shortcut::CTRL) != 0 {
        parts.push("Ctrl".into());
    }
    if (s.mods & Shortcut::ALT) != 0 {
        parts.push("Alt".into());
    }
    if (s.mods & Shortcut::SHIFT) != 0 {
        parts.push("Maj".into());
    }
    let key_name = match s.key {
        0x20 => "Espace".into(),
        0x70..=0x87 => format!("F{}", s.key - 0x6F),
        0x30..=0x39 | 0x41..=0x5A => (s.key as u8 as char).to_string(),
        other => format!("0x{other:X}"),
    };
    parts.push(key_name);
    parts.join(" + ")
}

pub fn format_kind(k: Kind) -> &'static str {
    match k {
        Kind::Any => t("AnyKind"),
        Kind::Programs => t("Programs"),
        Kind::Documents => t("Documents"),
        Kind::Media => t("Media"),
        Kind::Archives => t("Archives"),
        Kind::Folders => t("Folders"),
    }
}

/// Description humaine en français d'un `Filter` (pour « Pourquoi est-ce ici ? » et aperçus).
pub fn describe_filter(f: &Filter) -> String {
    if f.is_empty() {
        return t("SayAll").to_string();
    }
    let mut parts = Vec::new();
    if f.kind != Kind::Any {
        parts.push(fmt("SayKind", &[format_kind(f.kind)]));
    }
    if !Filter::words(Some(&f.extensions)).is_empty() {
        parts.push(fmt("SayExtension", &[f.extensions.trim()]));
    }
    if !Filter::words(Some(&f.name)).is_empty() {
        parts.push(fmt("SayName", &[f.name.trim()]));
    }
    if f.days > 0 {
        parts.push(fmt("SaySince", &[&f.days.to_string()]));
    } else if f.days < 0 {
        parts.push(fmt("SayBefore", &[&f.days.unsigned_abs().to_string()]));
    }
    if f.megabytes > 0 {
        parts.push(fmt("SayOver", &[&f.megabytes.to_string()]));
    } else if f.megabytes < 0 {
        parts.push(fmt("SayUnder", &[&f.megabytes.unsigned_abs().to_string()]));
    }
    if !Filter::words(Some(&f.target)).is_empty() {
        parts.push(fmt("SayTarget", &[f.target.trim()]));
    }
    parts.join(", ")
}
