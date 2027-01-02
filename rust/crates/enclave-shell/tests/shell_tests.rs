//! Tests de `enclave-shell` : port complet des tests `FileId`, plus `Lease` et `Screens`/`Wallpaper`.

use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::Duration;

use enclave_shell::{FileId, Lease, Screens, Wallpaper};
use uuid::Uuid;

fn temp_dir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("enclave-shell-{}", Uuid::new_v4().simple()));
    fs::create_dir_all(&d).unwrap();
    let canon = fs::canonicalize(&d).unwrap_or(d);
    let s = canon.to_string_lossy();
    PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string())
}

#[test]
fn file_id_tracks_rename_move_and_rejects_deleted() {
    let dir = temp_dir();
    let sub = dir.join("sous");
    fs::create_dir_all(&sub).unwrap();
    let a = dir.join("a é.txt");
    let b = dir.join("b.txt");
    let d = sub.join("b.txt");
    fs::write(&a, b"a").unwrap();

    let id = FileId::of(&a.to_string_lossy()).expect("identifiant lu");
    assert_eq!(id.len(), 48);
    let at = |found: Option<String>, path: &PathBuf| {
        found.is_some_and(|f| f.eq_ignore_ascii_case(&path.to_string_lossy()))
    };

    assert!(at(FileId::find(&id, &a.to_string_lossy()), &a));
    fs::rename(&a, &b).unwrap();
    assert!(at(FileId::find(&id, &b.to_string_lossy()), &b));

    let mut f = File::create(&a).unwrap();
    f.write_all(b"autre").unwrap();
    drop(f);
    assert_ne!(FileId::of(&a.to_string_lossy()).unwrap(), id);

    fs::rename(&b, &d).unwrap();
    assert!(at(FileId::find(&id, &d.to_string_lossy()), &d));

    let dir_id = FileId::of(&sub.to_string_lossy()).unwrap();
    let elsewhere = dir.join("ailleurs");
    fs::rename(&sub, &elsewhere).unwrap();
    let moved_file = elsewhere.join("b.txt");
    assert!(at(
        FileId::find(&id, &moved_file.to_string_lossy()),
        &moved_file
    ));
    assert!(at(FileId::find(&dir_id, &d.to_string_lossy()), &elsewhere));

    fs::remove_file(&moved_file).unwrap();
    assert!(FileId::find(&id, &moved_file.to_string_lossy()).is_none());
    assert!(FileId::find("zz", &a.to_string_lossy()).is_none());
    assert!(FileId::find(&"Z".repeat(48), &a.to_string_lossy()).is_none());
    assert!(FileId::find(&"0".repeat(48), &a.to_string_lossy()).is_none());
    assert!(FileId::of(r"\\serveur\x").is_none());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn lease_yields_on_parent_rename() {
    let dir = temp_dir();
    let parent = dir.join("parent");
    let child = parent.join("child");
    let parent2 = dir.join("parent_renamed");
    fs::create_dir_all(&child).unwrap();
    let yielded = Arc::new(AtomicBool::new(false));
    let y_flag = yielded.clone();
    let lease = Lease::acquire(&child.to_string_lossy(), move || {
        y_flag.store(true, Ordering::SeqCst);
    });
    thread::sleep(Duration::from_millis(80));
    let res = fs::rename(&parent, &parent2);
    drop(lease);
    assert!(res.is_ok(), "rename parent échoué: {res:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn screens_and_wallpaper_solid_grain() {
    let mons = Screens::read();
    assert!(!mons.is_empty());
    assert!(
        mons.iter()
            .all(|m| m.scale > 0.0 && m.bounds.w > 0.0 && m.bounds.h > 0.0)
    );
    let wall = Wallpaper::solid(32, 18, 20, 30, 50);
    assert_eq!(wall.bgra.len(), 32 * 18 * 4);
    // Vérifie que le grain 1,8 % varie légèrement les pixels.
    let first = wall.bgra[0];
    assert!(wall.bgra.as_chunks::<4>().0.iter().any(|p| p[0] != first));
}
