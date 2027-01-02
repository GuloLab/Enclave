//! Appels Windows NLS (comparaison naturelle et recherche insensible aux accents) — 0 Ko de tables ICU.

use std::cmp::Ordering;
use windows::Win32::Foundation::LPARAM;
use windows::Win32::Globalization::{
    CSTR_EQUAL, CSTR_GREATER_THAN, CSTR_LESS_THAN, CompareStringEx, FIND_FROMSTART,
    FindNLSStringEx, NORM_IGNORECASE, NORM_IGNORENONSPACE, SORT_DIGITSASNUMBERS,
};
use windows::core::PCWSTR;

/// Recherche `needle` dans `haystack` sans tenir compte de la casse ni des accents.
/// Retourne `(byte_start, byte_len)` en UTF-8 si trouvé.
pub fn find_nls(haystack: &str, needle: &str) -> Option<(usize, usize)> {
    if needle.is_empty() {
        return None;
    }
    let h16: Vec<u16> = haystack.encode_utf16().collect();
    let n16: Vec<u16> = needle.encode_utf16().collect();
    if h16.is_empty() || n16.is_empty() {
        return None;
    }
    let mut found_len: i32 = 0;
    // SAFETY: h16 et n16 sont des tranches UTF-16 valides et bornées par leurs longueurs respectives.
    // PCWSTR::null() désigne LOCALE_NAME_USER_DEFAULT dans WinNls.h.
    let idx = unsafe {
        FindNLSStringEx(
            PCWSTR::null(),
            FIND_FROMSTART | NORM_IGNORECASE.0 | NORM_IGNORENONSPACE.0,
            &h16,
            &n16,
            Some(&mut found_len),
            None,
            None,
            LPARAM(0),
        )
    };
    if idx < 0 || found_len <= 0 {
        return None;
    }
    let start_u16 = idx as usize;
    let end_u16 = start_u16.checked_add(found_len as usize)?;
    if end_u16 > h16.len() {
        return None;
    }
    let byte_start = utf16_offset_to_utf8(haystack, start_u16)?;
    let byte_end = utf16_offset_to_utf8(haystack, end_u16)?;
    Some((byte_start, byte_end.saturating_sub(byte_start)))
}

/// Compare deux chaînes dans l'ordre naturel de l'Explorateur (« Photo 2 » < « Photo 10 »).
pub fn compare_natural(a: &str, b: &str) -> Ordering {
    let a16: Vec<u16> = a.encode_utf16().collect();
    let b16: Vec<u16> = b.encode_utf16().collect();
    // SAFETY: a16 et b16 sont des tranches UTF-16 valides. PCWSTR::null() = LOCALE_NAME_USER_DEFAULT.
    let res = unsafe {
        CompareStringEx(
            PCWSTR::null(),
            NORM_IGNORECASE | SORT_DIGITSASNUMBERS,
            &a16,
            &b16,
            None,
            None,
            None,
        )
    };
    match res {
        CSTR_LESS_THAN => Ordering::Less,
        CSTR_GREATER_THAN => Ordering::Greater,
        CSTR_EQUAL => Ordering::Equal,
        _ => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

/// Égalité insensible à la casse (pour chemins et clés Shell).
pub fn eq_ignore_case(a: &str, b: &str) -> bool {
    if a.len() == b.len() && a.is_ascii() && b.is_ascii() {
        return a.eq_ignore_ascii_case(b);
    }
    let a16: Vec<u16> = a.encode_utf16().collect();
    let b16: Vec<u16> = b.encode_utf16().collect();
    // SAFETY: a16 et b16 sont des tranches UTF-16 valides.
    let res = unsafe {
        CompareStringEx(
            PCWSTR::null(),
            NORM_IGNORECASE,
            &a16,
            &b16,
            None,
            None,
            None,
        )
    };
    res == CSTR_EQUAL
}

/// Convertit un index en unités de code UTF-16 en index d'octet UTF-8.
fn utf16_offset_to_utf8(s: &str, target_u16: usize) -> Option<usize> {
    let mut u16_pos = 0;
    for (byte_idx, ch) in s.char_indices() {
        if u16_pos == target_u16 {
            return Some(byte_idx);
        }
        u16_pos += ch.len_utf16();
    }
    if u16_pos == target_u16 {
        Some(s.len())
    } else {
        None
    }
}
