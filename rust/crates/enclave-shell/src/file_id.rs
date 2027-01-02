//! Identifiant persistant NTFS/ReFS (`FILE_ID_INFO`) pour suivre les fichiers d'un panier.

use std::ffi::c_void;
use std::fmt::Write;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ExtendedFileIdType, FILE_FLAGS_AND_ATTRIBUTES, FILE_ID_128, FILE_ID_DESCRIPTOR,
    FILE_ID_DESCRIPTOR_0, FILE_ID_INFO, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    FileIdInfo, GetFileInformationByHandleEx, GetFinalPathNameByHandleW,
    GetVolumeInformationByHandleW, OPEN_EXISTING, OpenFileById, VOLUME_NAME_DOS,
};
use windows::core::PCWSTR;

use crate::native::wide;

pub struct FileId;

impl FileId {
    const QUIET: FILE_FLAGS_AND_ATTRIBUTES = FILE_FLAGS_AND_ATTRIBUTES(0x0220_0000);
    const FILE_SUPPORTS_OPEN_BY_FILE_ID: u32 = 0x0100_0000;

    /// Retourne l'identifiant (disque 8 octets + fichier 16 octets = 48 hex).
    /// `None` pour un partage réseau ou un disque FAT/exFAT qui ne le gère pas.
    pub fn of(path: &str) -> Option<String> {
        if !is_drive_path(path) {
            return None;
        }
        let full = wide(&format!(r"\\?\{path}"));
        // SAFETY: ouverture metadata uniquement (Quiet : ni suivi reparse ni téléchargement cloud).
        unsafe {
            let h = CreateFileW(
                PCWSTR(full.as_ptr()),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                Self::QUIET,
                None,
            )
            .ok()?;
            let id = read_id(h);
            let _ = CloseHandle(h);
            id
        }
    }

    /// Retrouve le nouveau chemin d'un fichier déplacé ou renommé sur le même volume.
    /// Retourne `None` s'il n'existe plus, s'il est dans la Corbeille (`$Recycle.Bin`) ou a changé de volume.
    pub fn find(id: &str, was: &str) -> Option<String> {
        if id.len() != 48 || !is_drive_path(was) {
            return None;
        }
        let mut bytes = [0u8; 24];
        for i in 0..24 {
            bytes[i] = u8::from_str_radix(&id[i * 2..i * 2 + 2], 16).ok()?;
        }
        let root = &was[..3];
        let vol_w = wide(&format!(r"\\?\{root}"));
        // SAFETY: ouverture volume et OpenFileById.
        unsafe {
            let vol = CreateFileW(
                PCWSTR(vol_w.as_ptr()),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                Self::QUIET,
                None,
            )
            .ok()?;
            let vol_id = read_id(vol);
            if vol_id.as_deref().is_none_or(|v| v[..16] != id[..16]) {
                let _ = CloseHandle(vol);
                return None;
            }
            let mut file_id = [0u8; 16];
            file_id.copy_from_slice(&bytes[8..24]);
            let desc = FILE_ID_DESCRIPTOR {
                dwSize: std::mem::size_of::<FILE_ID_DESCRIPTOR>() as u32,
                Type: ExtendedFileIdType,
                Anonymous: FILE_ID_DESCRIPTOR_0 {
                    ExtendedFileId: FILE_ID_128 {
                        Identifier: file_id,
                    },
                },
            };
            let h = OpenFileById(
                vol,
                &desc,
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                Self::QUIET,
            );
            let _ = CloseHandle(vol);
            let h = h.ok()?;
            let mut buf = vec![0u16; 32_768];
            let n = GetFinalPathNameByHandleW(h, &mut buf, VOLUME_NAME_DOS);
            let _ = CloseHandle(h);
            if n == 0 {
                return None;
            }
            let path = String::from_utf16_lossy(&buf[..(n as usize).min(buf.len())]);
            let prefix = format!(r"\\?\{root}");
            if path.len() > 7
                && path[..prefix.len()].eq_ignore_ascii_case(&prefix)
                && !path[7..].starts_with('$')
            {
                Some(path[4..].to_string())
            } else {
                None
            }
        }
    }
}

fn is_drive_path(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() >= 3 && b[1] == b':' && b[2] == b'\\'
}

fn read_id(h: HANDLE) -> Option<String> {
    let mut flags = 0u32;
    // SAFETY: `h` est un handle valide ouvert avec `CreateFileW`.
    unsafe {
        GetVolumeInformationByHandleW(h, None, None, None, Some(&mut flags), None).ok()?;
        if (flags & FileId::FILE_SUPPORTS_OPEN_BY_FILE_ID) == 0 {
            return None;
        }
        let mut info = FILE_ID_INFO::default();
        GetFileInformationByHandleEx(
            h,
            FileIdInfo,
            &mut info as *mut _ as *mut c_void,
            std::mem::size_of::<FILE_ID_INFO>() as u32,
        )
        .ok()?;
        let mut bytes = [0u8; 24];
        bytes[..8].copy_from_slice(&info.VolumeSerialNumber.to_le_bytes());
        bytes[8..24].copy_from_slice(&info.FileId.Identifier);
        let mut hex = String::with_capacity(48);
        for b in bytes {
            let _ = write!(&mut hex, "{b:02X}");
        }
        Some(hex)
    }
}
