//! Port complet des tests unitaires Core de `tests/Enclave.Tests/Program.cs`.

use std::fs::{self, File};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use brotli::enc::BrotliEncoderParams;
use chrono::{Duration as ChronoDuration, Local, NaiveDate};
use enclave_core::{
    Act, BoxRect, Cleanup, Config, Context, Filter, Flaw, History, Item, Kind, Layout, Monitor,
    Reason, Rule, Search, Settings, Shortcut, Situation, Sort, Sorting, Starter, Step, Store,
    ThemeChoice, TitleAlign, Zone,
};
use uuid::Uuid;

fn mon(id: &str, x: f64, y: f64, w: f64, h: f64, scale: f64, primary: bool) -> Monitor {
    Monitor {
        id: id.into(),
        bounds: BoxRect::new(x, y, w, h),
        work: BoxRect::new(x, y, w, h - 48.0 * scale),
        scale,
        primary,
    }
}

fn z_at(title: &str, px: BoxRect, m: &Monitor, inbox: bool) -> Zone {
    let mut z = Zone {
        title: title.into(),
        is_inbox: inbox,
        ..Default::default()
    };
    Layout::remember(&mut z, px, m);
    z
}

fn it(key: &str, folder: bool, days: i64, size: i64, target: &str) -> Item {
    let name = Path::new(key)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| key.to_string());
    Item {
        key: key.into(),
        name,
        folder,
        is_virtual: key.starts_with("::"),
        can_rename: true,
        can_delete: true,
        modified: Some(Local::now().naive_local() - ChronoDuration::days(days)),
        size,
        target: target.into(),
    }
}

fn temp_dir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("enclave-rs-{}", Uuid::new_v4().simple()));
    fs::create_dir_all(&d).unwrap();
    d
}

fn pack_brotli(json: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let params = BrotliEncoderParams {
        quality: 1,
        ..Default::default()
    };
    brotli::BrotliCompress(&mut Cursor::new(json.as_bytes()), &mut out, &params).unwrap();
    out
}

fn set_file_times(path: &Path, days_ago: u64) {
    use std::os::windows::fs::FileTimesExt;
    let t = SystemTime::now() - Duration::from_secs(days_ago * 86_400);
    let f = File::options().write(true).open(path).unwrap();
    let times = std::fs::FileTimes::new()
        .set_created(t)
        .set_modified(t)
        .set_accessed(t);
    f.set_times(times).unwrap();
}

#[test]
fn e1_roundtrip_resolution_and_scales() {
    let a = mon("A", 0.0, 0.0, 2560.0, 1440.0, 1.0, true);
    let mut seed: u64 = 7;
    let mut next_u = |lo: u64, hi: u64| -> f64 {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (lo + ((seed >> 33) % (hi - lo))) as f64
    };
    let mut zones = Vec::new();
    let mut want = Vec::new();
    for i in 0..200 {
        let b = BoxRect::new(
            next_u(0, 2100),
            next_u(0, 1100),
            next_u(140, 450),
            next_u(90, 290),
        );
        zones.push(z_at(&format!("z{i}"), b, &a, false));
        want.push(b);
    }
    let cfg = Config {
        zones: Some(zones.iter().cloned().map(Some).collect()),
        ..Default::default()
    };
    let before = Store::write(&cfg).unwrap();
    for _ in 0..20 {
        Layout::place(&zones, &[mon("A", 0.0, 0.0, 1280.0, 720.0, 1.5, true)]);
        Layout::place(&zones, &[mon("A", 0.0, 0.0, 1920.0, 1080.0, 1.0, true)]);
    }
    let back = Layout::place(&zones, &[a]);
    for (z, w) in zones.iter().zip(want.iter()) {
        assert_eq!(back[&z.id].rect, *w);
    }
    assert_eq!(Store::write(&cfg).unwrap(), before);
    for s in [1.25, 1.5, 1.75, 2.25] {
        let m = mon("A", -300.0, 40.0, 3840.0, 2160.0, s, true);
        let b = BoxRect::new(1111.0, 777.0, 433.0, 301.0);
        let z = z_at("x", b, &m, false);
        assert_eq!(Layout::wanted(&z, &m), b, "scale {s}");
    }
}

#[test]
fn e2_monitor_unplug_and_return() {
    let a = mon("A", 0.0, 0.0, 1920.0, 1080.0, 1.25, true);
    let b = mon("B", 1920.0, 0.0, 2560.0, 1440.0, 1.0, false);
    let mut za = z_at("a", BoxRect::new(20.0, 20.0, 500.0, 400.0), &a, false);
    let za2 = z_at("a2", BoxRect::new(1300.0, 500.0, 500.0, 400.0), &a, false);
    let zb = z_at("b", BoxRect::new(2000.0, 100.0, 600.0, 500.0), &b, false);
    let zb2 = z_at("b2", BoxRect::new(4000.0, 900.0, 400.0, 400.0), &b, false);
    let two = Layout::place(
        &[za.clone(), za2.clone(), zb.clone(), zb2.clone()],
        &[a.clone(), b.clone()],
    );
    Layout::remember(&mut za, BoxRect::new(700.0, 30.0, 500.0, 400.0), &a);
    let all = [za.clone(), za2.clone(), zb.clone(), zb2.clone()];
    let one = Layout::place(&all, std::slice::from_ref(&a));
    assert_eq!(one[&za.id].rect, BoxRect::new(700.0, 30.0, 500.0, 400.0));
    assert_eq!(one[&za2.id].rect, two[&za2.id].rect);
    let vis: Vec<BoxRect> = all
        .iter()
        .map(|z| {
            Layout::visible(
                z,
                one[&z.id].rect,
                a.scale,
                z.collapsed || one[&z.id].forced_collapsed,
            )
        })
        .collect();
    for i in 0..vis.len() {
        for j in (i + 1)..vis.len() {
            assert!(!vis[i].overlaps(vis[j]));
        }
        assert!(vis[i].x >= 0.0 && vis[i].right() <= 1920.0 && vis[i].bottom() <= 1080.0);
    }
    let again = Layout::place(&all, &[a.clone(), b]);
    assert_eq!(again[&zb.id].rect, two[&zb.id].rect);
    assert_eq!(again[&zb2.id].rect, two[&zb2.id].rect);
    let shifted = Layout::place(
        std::slice::from_ref(&zb),
        &[a, mon("B", -2560.0, 0.0, 2560.0, 1440.0, 1.0, false)],
    );
    assert_eq!(
        shifted[&zb.id].rect,
        BoxRect::new(-2480.0, 100.0, 600.0, 500.0)
    );
}

#[test]
fn overflow_collapse_and_snap() {
    let a = mon("A", 0.0, 0.0, 1280.0, 720.0, 1.0, true);
    let gone = mon("G", 1280.0, 0.0, 1280.0, 720.0, 1.0, false);
    let zones: Vec<Zone> = (0..12)
        .map(|i| {
            z_at(
                &format!("g{i}"),
                BoxRect::new(1300.0, 20.0, 600.0, 400.0),
                &gone,
                false,
            )
        })
        .collect();
    let p = Layout::place(&zones, &[a]);
    assert_eq!(p.len(), 12);
    assert!(p.values().any(|x| x.forced_collapsed));
    assert!(Layout::place(&zones, &[]).is_empty());

    let m = mon("A", 0.0, 0.0, 1920.0, 1080.0, 1.0, true);
    let low = z_at("bas", BoxRect::new(100.0, 700.0, 300.0, 300.0), &m, false);
    let o = Layout::wanted(&low, &m);
    assert_eq!(
        Layout::visible(&low, o, 1.0, true),
        BoxRect::new(100.0, 966.0, 300.0, 34.0)
    );

    let work = BoxRect::new(0.0, 0.0, 1920.0, 1032.0);
    let other = BoxRect::new(500.0, 100.0, 300.0, 300.0);
    assert_eq!(
        Layout::snap_move(
            BoxRect::new(805.0, 104.0, 200.0, 200.0),
            &[other],
            work,
            8.0,
            10.0
        ),
        BoxRect::new(808.0, 100.0, 200.0, 200.0)
    );
    assert_eq!(
        Layout::snap_move(
            BoxRect::new(850.0, 640.0, 200.0, 200.0),
            &[other],
            work,
            8.0,
            10.0
        ),
        BoxRect::new(850.0, 640.0, 200.0, 200.0)
    );
    assert_eq!(
        Layout::snap_move(
            BoxRect::new(3.0, 600.0, 200.0, 200.0),
            &[other],
            work,
            8.0,
            10.0
        )
        .x,
        8.0
    );
    assert_eq!(
        Layout::snap_size(
            BoxRect::new(900.0, 100.0, 200.0, 294.0),
            &[other],
            work,
            8.0,
            10.0
        )
        .h,
        300.0
    );
}

#[test]
fn distribute_assign_and_rename() {
    let inbox = Zone {
        is_inbox: true,
        ..Default::default()
    };
    let docs = Zone {
        items: Some(vec!["C:\\b\\A.pdf".into(), "C:\\b\\disparu.txt".into()]),
        ..Default::default()
    };
    let inbox_id = inbox.id;
    let docs_id = docs.id;
    let mut c = Config::default();
    c.set_zones(vec![docs, inbox]);
    let now = Local::now().naive_local();
    let here = vec![
        it("C:\\b\\a.pdf", false, 0, 0, ""),
        it("C:\\b\\z.txt", false, 0, 0, ""),
        it("C:\\b\\b.txt", false, 0, 0, ""),
        it("::{CORBEILLE}", false, 0, 0, ""),
    ];
    let d = c.distribute(&here, now, None);
    assert_eq!(d.values().map(|v| v.len()).sum::<usize>(), 4);
    assert_eq!(d[&docs_id].len(), 1);
    assert_eq!(d[&inbox_id].len(), 3);

    c.assign(
        &["C:\\b\\z.txt".into(), "C:\\b\\a.pdf".into()],
        inbox_id,
        usize::MAX,
        None,
    );
    assert_eq!(
        c.zone_by_id(docs_id).unwrap().items_slice(),
        &["C:\\b\\disparu.txt"]
    );
    assert_eq!(c.zone_by_id(inbox_id).unwrap().items_slice().len(), 2);

    let o = Zone {
        items: Some(vec!["1".into(), "2".into(), "3".into(), "4".into()]),
        ..Default::default()
    };
    let o_id = o.id;
    let mut oc = Config::default();
    oc.set_zones(vec![
        o,
        Zone {
            is_inbox: true,
            ..Default::default()
        },
    ]);
    oc.assign(&["1".into()], o_id, 3, None);
    assert_eq!(oc.zone_by_id(o_id).unwrap().items_slice().join(""), "2314");

    assert!(c.rename("c:\\B\\z.txt", "C:\\b\\y.txt", false));
    assert_eq!(
        c.zone_by_id(inbox_id).unwrap().items_slice()[0],
        "C:\\b\\y.txt"
    );
}

#[test]
fn store_safety_backups_and_validation() {
    let dir = temp_dir();
    let mut s = Store::new(&dir);
    assert!(s.load().unwrap() == (None, None));
    let mut c = Config::default();
    c.set_zones(vec![Zone {
        title: "Été \"n°1\"".into(),
        is_inbox: true,
        ..Default::default()
    }]);
    s.save(&c).unwrap();
    let (loaded, msg) = s.load().unwrap();
    assert_eq!(
        Store::write(&loaded.unwrap()).unwrap(),
        Store::write(&c).unwrap()
    );
    assert!(msg.is_none());

    s.backup().unwrap();
    fs::write(dir.join("config.json"), "{ \"version\": 1, \"zones\": [ {").unwrap();
    let (r, msg) = s.load().unwrap();
    assert_eq!(r.unwrap().zones_vec()[0].title, "Été \"n°1\"");
    assert!(msg.is_some());
    assert_eq!(
        fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e
                .file_name()
                .to_string_lossy()
                .starts_with("config-illisible-"))
            .count(),
        1
    );

    s.backup().unwrap();
    assert_eq!(fs::read_dir(dir.join("sauvegardes")).unwrap().count(), 1);

    for i in 0..15 {
        let mut ci = Config::default();
        ci.set_zones(vec![Zone {
            title: format!("v{i}"),
            is_inbox: true,
            ..Default::default()
        }]);
        s.save(&ci).unwrap();
        s.backup().unwrap();
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(fs::read_dir(dir.join("sauvegardes")).unwrap().count(), 10);

    for e in fs::read_dir(dir.join("sauvegardes")).unwrap() {
        fs::write(e.unwrap().path(), "x").unwrap();
    }
    fs::write(dir.join("config.json"), "x").unwrap();
    assert!(s.load().is_err());
    assert_eq!(fs::read_to_string(dir.join("config.json")).unwrap(), "x");

    for bad in [
        "null",
        r#"{"version":99}"#,
        r#"{"version":1,"zones":null}"#,
        r#"{"version":1,"zones":[{"w":0}]}"#,
        r#"{"version":1,"zones":[{"title":"sans À trier"}]}"#,
    ] {
        assert!(Store::read(bad).is_err(), "devrait refuser: {bad}");
    }

    s.save_snapshot(&c, "Réunion : a/b?").unwrap();
    let snaps: Vec<_> = s
        .snapshots()
        .into_iter()
        .filter(|x| !x.name.is_empty())
        .collect();
    assert_eq!(snaps.len(), 1);
    assert_eq!(snaps[0].name, "Réunion - a-b-");
    assert_eq!(s.load_snapshot(&snaps[0]).unwrap().zones_vec().len(), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn history_and_brotli_persistence() {
    let mut before = Config::default();
    before.set_zones(vec![
        Zone {
            is_inbox: true,
            ..Default::default()
        },
        Zone {
            items: Some(vec!["C:\\b\\a.txt".into()]),
            ..Default::default()
        },
    ]);
    let mut r = History::default();
    r.push(Step::new("x", Store::write(&before).unwrap()));
    r.rename("C:\\b\\a.txt", "C:\\b\\b.txt");
    let popped = r.pop().unwrap();
    assert_eq!(
        Store::read(&popped.before).unwrap().zones_vec()[1].items_slice(),
        &["C:\\b\\b.txt"]
    );

    let mut h = History::default();
    assert!(h.pop().is_none());
    for i in 0..60 {
        h.push(Step::new(format!("{i}"), ""));
    }
    assert_eq!(h.next_label(), Some("59"));
    assert_eq!(h.pop().unwrap().label, "59");
    assert_eq!(h.next_label(), Some("58"));
    let mut n = 0;
    while h.pop().is_some() {
        n += 1;
    }
    assert_eq!(n, 49);

    let of = |items: &[&str]| -> String {
        let mut c = Config::default();
        c.set_zones(vec![
            Zone {
                id: Uuid::nil(),
                title: "À trier".into(),
                is_inbox: true,
                ..Default::default()
            },
            Zone {
                id: Uuid::from_u128(1 << 96),
                title: "Été".into(),
                items: Some(items.iter().map(|s| s.to_string()).collect()),
                ..Default::default()
            },
        ]);
        Store::write(&c).unwrap()
    };

    let dir = temp_dir();
    let file = dir.join("annulations.br");
    let mut s = Store::new(&dir);
    assert!(s.load_history().is_empty());
    s.save_history(&[]).unwrap();
    assert!(!file.exists());
    s.save(&Store::read(&of(&[])).unwrap()).unwrap();

    let mut h = History::default();
    h.push(Step::new("ancienne", of(&["a"])));
    h.push(Step::with_files(
        "fichiers",
        of(&["b"]),
        std::sync::Arc::new(|| true),
        None,
    ));
    h.push(Step::new("Déplacer « Été »", of(&["c"])));
    h.push(Step::new("dernière", of(&["d"])));
    let kept_labels: Vec<_> = h.kept().iter().map(|s| s.label.clone()).collect();
    assert_eq!(kept_labels, vec!["Déplacer « Été »", "dernière"]);
    h.rename("c", "c2");
    h.rename("c2", "c3");
    s.save_history(&h.kept()).unwrap();

    let mut back = History::new(Store::new(&dir).load_history());
    let d = back.pop().unwrap();
    assert_eq!(d.label, "dernière");
    assert!(d.undo_files.is_none());
    assert_eq!(d.before, of(&["d"]));
    let m = back.pop().unwrap();
    assert_eq!(m.label, "Déplacer « Été »");
    assert_eq!(m.before, of(&["c3"]));
    assert!(back.pop().is_none());

    h.pop();
    h.pop();
    assert!(h.kept().is_empty());
    h.pop();
    assert_eq!(h.kept()[0].label, "ancienne");

    let fifty: Vec<Step> = (0..50)
        .map(|i| Step::new(format!("{i}"), of(&[&i.to_string()])))
        .collect();
    s.save_history(&fifty).unwrap();
    assert!(fs::metadata(&file).unwrap().len() < 10_000);
    let mut full = History::new(Store::new(&dir).load_history());
    full.push(Step::new("50", of(&[])));
    let k = full.kept();
    assert_eq!(k.len(), 50);
    assert_eq!(k[0].label, "1");
    assert_eq!(k[49].label, "50");

    let good = fs::read(&file).unwrap();
    let bad_cases: Vec<(&str, Vec<u8>)> = vec![
        ("vide", vec![]),
        ("tronqué", good[..good.len() / 2].to_vec()),
        ("au hasard", vec![1, 2, 3, 250, 7]),
        ("null", pack_brotli("null")),
        ("étape nulle", pack_brotli("[null]")),
        ("étape incomplète", pack_brotli(r#"[["x"]]"#)),
        ("disposition invalide", pack_brotli(r#"[["x","{}{}"]]"#)),
        (
            "zones absentes",
            pack_brotli(r#"[["x","{\"zones\":[null]}"]]"#),
        ),
    ];
    for (what, data) in bad_cases {
        fs::write(&file, data).unwrap();
        let mut t = Store::new(&dir);
        assert!(t.load_history().is_empty(), "corrupt {what}");
        assert_eq!(t.load().unwrap().0.unwrap().zones_vec().len(), 2);
        t.save_history(&[Step::new("après", of(&[]))]).unwrap();
        assert_eq!(Store::new(&dir).load_history()[0].label, "après");
    }
    fs::remove_file(dir.join("config.json")).unwrap();
    assert!(Store::new(&dir).load_history().is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn starter_rules_filters_search_and_tabs() {
    let m = mon("A", 0.0, 0.0, 1920.0, 1080.0, 1.0, true);
    let mut items: Vec<Item> = (0..30)
        .map(|i| it(&format!("C:\\b\\{i}.lnk"), false, 0, 0, ""))
        .collect();
    items.push(it("C:\\b\\d.pdf", false, 0, 0, ""));
    items.push(it("C:\\b\\Projets.v2", true, 0, 0, ""));
    items.push(it("::{645FF040}", false, 0, 0, ""));
    let z = Starter::propose(&items, &m, |k| k.to_string());
    let titles: Vec<_> = z.iter().map(|x| x.title.as_str()).collect();
    assert_eq!(titles, vec!["Programs", "Documents", "Folders", "Inbox"]);
    let rects: Vec<_> = Layout::place(&z, std::slice::from_ref(&m))
        .values()
        .map(|x| x.rect)
        .collect();
    for i in 0..rects.len() {
        for j in (i + 1)..rects.len() {
            assert!(!rects[i].overlaps(rects[j]));
        }
        assert!(rects[i].x >= 0.0 && rects[i].bottom() <= 1032.0);
    }
    let mut alone = Starter::propose(&[], &m, |k| k.to_string());
    Starter::arrange(&mut alone, 7, &m);
    assert_eq!(alone[0].h, 218.0);
    assert_eq!(Starter::propose(&[], &m, |k| k.to_string()).len(), 1);

    // Règles
    let now = Local::now().naive_local();
    let inbox = Zone {
        is_inbox: true,
        ..Default::default()
    };
    let bills = Zone::default();
    let docs = Zone {
        items: Some(vec!["C:\\b\\main.pdf".into()]),
        ..Default::default()
    };
    let folder = Zone {
        folder: Some("C:\\x".into()),
        ..Default::default()
    };
    let (inbox_id, bills_id, docs_id, folder_id) = (inbox.id, bills.id, docs.id, folder.id);
    let mut c = Config::default();
    c.set_zones(vec![inbox, bills, docs, folder]);
    c.set_rules(vec![
        Rule::new(
            folder_id,
            Filter {
                kind: Kind::Documents,
                ..Default::default()
            },
        ),
        Rule::new(
            Uuid::new_v4(),
            Filter {
                kind: Kind::Documents,
                ..Default::default()
            },
        ),
        Rule::new(bills_id, Filter::default()),
        Rule::new(
            bills_id,
            Filter {
                name: "facture, devis".into(),
                ..Default::default()
            },
        ),
        Rule::new(
            docs_id,
            Filter {
                extensions: "pdf; .DOCX".into(),
                ..Default::default()
            },
        ),
    ]);
    let here = vec![
        it("C:\\b\\main.pdf", false, 0, 0, ""),
        it("C:\\b\\Facturé mai.pdf", false, 0, 0, ""),
        it("C:\\b\\note.pdf", false, 0, 0, ""),
        it("C:\\b\\a.docx", false, 0, 0, ""),
        it("C:\\b\\b.png", false, 0, 0, ""),
        it("C:\\b\\dossier.pdf", true, 0, 0, ""),
        it("::{645FF040}", false, 0, 0, ""),
    ];
    let before = Store::write(&c).unwrap();
    let d = c.distribute(&here, now, None);
    let names_of = |id: Uuid| {
        d[&id]
            .iter()
            .map(|i| i.name.as_str())
            .collect::<Vec<_>>()
            .join("|")
    };
    assert_eq!(names_of(bills_id), "Facturé mai.pdf");
    assert_eq!(names_of(docs_id), "main.pdf|a.docx|note.pdf");
    assert_eq!(d[&inbox_id].len(), 3);
    assert_eq!(d[&folder_id].len(), 0);
    assert_eq!(Store::write(&c).unwrap(), before);
    c.assign(&["C:\\b\\note.pdf".into()], inbox_id, usize::MAX, None);
    assert!(
        c.distribute(&here, now, None)[&inbox_id]
            .iter()
            .any(|i| i.name == "note.pdf")
    );
    c.remove(bills_id);
    assert_eq!(c.rules_vec().len(), 3);

    // Critères
    let pdf = it("C:\\b\\Été 2.pdf", false, 10, 3 << 20, "");
    let lnk = it("C:\\b\\Jeu.url", false, 0, 0, "steam://rungameid/10");
    assert!(
        Filter {
            kind: Kind::Documents,
            ..Default::default()
        }
        .matches(&pdf, now)
    );
    assert!(
        !Filter {
            kind: Kind::Media,
            ..Default::default()
        }
        .matches(&pdf, now)
    );
    assert!(
        Filter {
            kind: Kind::Folders,
            ..Default::default()
        }
        .matches(&it("C:\\b\\x", true, 0, 0, ""), now)
    );
    assert!(
        Filter {
            kind: Kind::Archives,
            ..Default::default()
        }
        .matches(&it("C:\\b\\x.ZIP", false, 0, 0, ""), now)
    );
    assert!(
        Filter {
            days: 11,
            ..Default::default()
        }
        .matches(&pdf, now)
    );
    assert!(
        !Filter {
            days: 7,
            ..Default::default()
        }
        .matches(&pdf, now)
    );
    assert!(
        Filter {
            days: -7,
            ..Default::default()
        }
        .matches(&pdf, now)
    );
    assert!(
        !Filter {
            days: -30,
            ..Default::default()
        }
        .matches(&pdf, now)
    );
    assert!(
        Filter {
            megabytes: 2,
            ..Default::default()
        }
        .matches(&pdf, now)
    );
    assert!(
        !Filter {
            megabytes: 5,
            ..Default::default()
        }
        .matches(&pdf, now)
    );
    assert!(
        Filter {
            megabytes: -5,
            ..Default::default()
        }
        .matches(&pdf, now)
    );
    assert!(
        !Filter {
            megabytes: -5,
            ..Default::default()
        }
        .matches(&it("C:\\b\\x", true, 0, 0, ""), now)
    );
    assert!(
        Filter {
            target: "Steam".into(),
            ..Default::default()
        }
        .matches(&lnk, now)
    );
    assert!(
        !Filter {
            target: "epic".into(),
            ..Default::default()
        }
        .matches(&lnk, now)
    );
    assert!(
        Filter {
            name: "ete".into(),
            extensions: "png, *.pdf".into(),
            ..Default::default()
        }
        .matches(&pdf, now)
    );
    assert!(
        Filter {
            name: " , ".into(),
            ..Default::default()
        }
        .is_empty()
    );
    assert_eq!(
        Filter::guess(&[pdf.clone(), pdf.clone(), lnk.clone()]).extensions,
        "pdf"
    );
    assert_eq!(
        Filter::guess(&[
            it("a.png", false, 0, 0, ""),
            it("b.jpg", false, 0, 0, ""),
            it("c.gif", false, 0, 0, "")
        ])
        .kind,
        Kind::Media
    );
    assert!(Filter::guess(&[]).is_empty());
    assert_eq!(
        Filter::guess(&[it("a.lnk", false, 0, 0, ""), it("b.lnk", false, 0, 0, "")]).kind,
        Kind::Programs
    );

    // Recherche et tri naturel
    assert!(Search::match_text("Relevé bancaire Été.pdf", "ete releve"));
    assert!(!Search::match_text("Relevé.pdf", "releve mai"));
    assert!(Search::match_text("x", ""));
    assert_eq!(Search::marks("Été été.txt", "été et").len(), 1);
    assert_eq!(Search::marks("Un Deux", "deux un").len(), 2);
    assert!(Search::match_text("a@b#{x}[1].txt", "@b #{ [1]"));
    assert!(!Search::match_text("abc", "*"));
    assert_eq!(Search::rank("Projet", "pro"), 0);
    assert_eq!(Search::rank("Mon projet", "pro"), 1);
    assert_eq!(Search::rank("Repro", "pro"), 2);
    assert!(Search::rank("doc 39.txt", "doc 39") < Search::rank("doc 139.txt", "doc 39"));

    let list = vec![
        it("C:\\Photo 10.png", false, 1, 5, ""),
        it("C:\\photo 2.png", false, 3, 9, ""),
        it("C:\\Z", true, 2, 0, ""),
    ];
    let sorted = |s: Sort| {
        Sorting::apply(&list, s)
            .iter()
            .map(|i| i.name.as_str())
            .collect::<Vec<_>>()
            .join("|")
    };
    assert_eq!(sorted(Sort::Name), "Z|photo 2.png|Photo 10.png");
    assert_eq!(sorted(Sort::Date), "Photo 10.png|Z|photo 2.png");
    assert!(sorted(Sort::Size).starts_with("photo 2"));

    // Onglets
    let a = z_at("a", BoxRect::new(20.0, 20.0, 300.0, 300.0), &m, true);
    let b = z_at("b", BoxRect::new(400.0, 20.0, 500.0, 400.0), &m, false);
    let x = z_at("c", BoxRect::new(1000.0, 20.0, 300.0, 300.0), &m, false);
    let (aid, bid, xid) = (a.id, b.id, x.id);
    let mut c = Config::default();
    c.set_zones(vec![a, b, x]);
    c.merge(aid, bid);
    assert_eq!(
        c.fronts().iter().map(|z| z.id).collect::<Vec<_>>(),
        vec![aid, xid]
    );
    assert_eq!(
        Layout::wanted(c.zone_by_id(aid).unwrap(), &m),
        BoxRect::new(400.0, 20.0, 500.0, 400.0)
    );
    assert_eq!(
        c.tabs(bid).iter().map(|z| z.id).collect::<Vec<_>>(),
        vec![bid, aid]
    );
    c.merge(bid, xid);
    assert_eq!(
        c.tabs(xid).iter().map(|z| z.id).collect::<Vec<_>>(),
        vec![xid, bid, aid]
    );
    assert_eq!(
        c.fronts().iter().map(|z| z.id).collect::<Vec<_>>(),
        vec![bid]
    );
    c.merge(xid, aid);
    assert_eq!(c.tabs(xid).len(), 3);
    Layout::remember(
        c.zone_by_id_mut(bid).unwrap(),
        BoxRect::new(10.0, 10.0, 200.0, 200.0),
        &m,
    );
    c.share(bid);
    for id in [aid, bid, xid] {
        assert_eq!(
            Layout::wanted(c.zone_by_id(id).unwrap(), &m),
            BoxRect::new(10.0, 10.0, 200.0, 200.0)
        );
    }
    let mut c = Store::read(&Store::write(&c).unwrap()).unwrap();
    assert_eq!(
        c.fronts().iter().map(|z| z.id).collect::<Vec<_>>(),
        vec![bid]
    );
    c.order(aid, Some(xid));
    assert_eq!(
        c.tabs(aid).iter().map(|z| z.id).collect::<Vec<_>>(),
        vec![aid, xid, bid]
    );
    c.order(aid, None);
    assert_eq!(
        c.tabs(aid).iter().map(|z| z.id).collect::<Vec<_>>(),
        vec![xid, bid, aid]
    );
    c.order(aid, Some(aid));
    assert_eq!(c.tabs(aid).len(), 3);
    c.split(bid);
    assert_eq!(c.fronts().len(), 2);
    assert_eq!(c.tabs(aid).len(), 2);
    c.remove(xid);
    assert!(c.zone_by_id(aid).unwrap().group.is_none());
}

#[test]
fn shortcuts_bring_phase1_compat_why_learn_contexts_basket() {
    // Raccourcis
    assert!(Settings::default().peek.allowed());
    assert!(Shortcut::new(Shortcut::CTRL | Shortcut::SHIFT, 0x45).allowed());
    assert!(Shortcut::new(Shortcut::ALT, 0x20).allowed());
    assert!(Shortcut::new(0, 0x78).allowed());
    assert!(!Shortcut::new(Shortcut::CTRL | Shortcut::ALT, 0x45).allowed());
    assert!(!Shortcut::new(Shortcut::CTRL | Shortcut::ALT | Shortcut::SHIFT, 0x78).allowed());
    assert!(!Shortcut::new(Shortcut::WIN, 0x20).allowed());
    assert!(!Shortcut::new(Shortcut::SHIFT, 0x45).allowed());
    assert!(!Shortcut::new(0, 0x45).allowed());
    assert!(!Shortcut::new(Shortcut::CTRL, 0).allowed());

    // Remettre zones supprimées
    let inbox = Zone {
        is_inbox: true,
        ..Default::default()
    };
    let grp = Uuid::new_v4();
    let a = Zone {
        title: "a".into(),
        w: 300.0,
        group: Some(grp),
        ..Default::default()
    };
    let b = Zone {
        title: "b".into(),
        w: 300.0,
        group: Some(grp),
        items: Some(vec!["C:\\b\\1.txt".into(), "C:\\b\\2.txt".into()]),
        ..Default::default()
    };
    let x = Zone {
        title: "x".into(),
        ..Default::default()
    };
    let (aid, bid, xid) = (a.id, b.id, x.id);
    let mut c = Config::default();
    c.set_zones(vec![inbox, a, b, x]);
    c.set_rules(vec![Rule::new(bid, Filter::default())]);
    let mut ctx = Context {
        title: "travail".into(),
        ..Default::default()
    };
    ctx.zones_mut().insert(bid, Act::Hide);
    c.set_contexts(vec![ctx]);
    let past = Store::write(&c).unwrap();
    c.remove(bid);
    c.remove(xid);
    c.assign(&["C:\\b\\2.txt".into()], aid, usize::MAX, None);
    c.zone_by_id_mut(aid).unwrap().w = 500.0;
    c.zones_slice_mut().push(Some(Zone {
        title: "nouvelle".into(),
        ..Default::default()
    }));
    assert_eq!(
        c.missing(&Store::read(&past).unwrap())
            .iter()
            .map(|z| z.title.as_str())
            .collect::<Vec<_>>(),
        vec!["b", "x"]
    );
    c.bring(&Store::read(&past).unwrap());
    assert_eq!(
        c.zones_vec()
            .iter()
            .map(|z| z.title.as_str())
            .collect::<Vec<_>>(),
        vec!["", "a", "b", "x", "nouvelle"]
    );
    assert_eq!(c.zone_by_id(bid).unwrap().items_slice(), &["C:\\b\\1.txt"]);
    assert_eq!(c.zone_by_id(aid).unwrap().items_slice().len(), 1);
    assert!(c.zone_by_id(bid).unwrap().group.is_none());
    assert_eq!(c.rules_vec().len(), 1);
    assert_eq!(c.contexts_vec()[0].zones_map().get(&bid), Some(&Act::Hide));
    c.bring(&Store::read(&past).unwrap());
    assert_eq!(c.zones_vec().len(), 5);

    // Compatibilité JSON phase 1 (.NET)
    let p1 = Store::read(r#"{"version":1,"welcomed":true,"settings":{"theme":"dark","openOnHover":false},"zones":[{"title":"À trier","isInbox":true,"w":300,"h":200}]}"#).unwrap();
    assert_eq!(p1.settings().theme, ThemeChoice::Dark);
    assert_eq!(p1.settings().title_align, TitleAlign::Left);
    assert!(
        !p1.settings().title_bold
            && !p1.settings().title_italic
            && p1.settings().title_font.is_none()
    );
    assert!(!p1.settings().open_on_hover && p1.settings().dialogs);
    assert!(Store::read(r#"{"version":1,"rules":[{"if":null}]}"#).is_err());
    assert!(Store::read(r#"{"version":1,"zones":[{"isInbox":true,"folder":"C:\\x"}]}"#).is_err());

    // Why / Effect / Learn
    let now = Local::now().naive_local();
    let inbox = Zone {
        title: "À trier".into(),
        is_inbox: true,
        ..Default::default()
    };
    let f = Zone {
        title: "Factures".into(),
        ..Default::default()
    };
    let (inbox_id, fid) = (inbox.id, f.id);
    let mut c = Config::default();
    c.set_zones(vec![inbox, f]);
    let all = vec![
        it(r"C:\d\a.pdf", false, 0, 0, ""),
        it(r"C:\d\b.PDF", false, 0, 0, ""),
        it(r"C:\d\c.pdf", false, 0, 0, ""),
        it(r"C:\d\d.pdf", false, 0, 0, ""),
        it(r"C:\d\x.txt", false, 0, 0, ""),
        it(r"C:\d\dossier.pdf", true, 0, 0, ""),
    ];
    let rule = Rule::new(
        fid,
        Filter {
            extensions: "pdf".into(),
            ..Default::default()
        },
    );
    let eff = c.effect(std::slice::from_ref(&rule), &all, now);
    assert_eq!(eff.len(), 4);
    assert_eq!(eff[0].1.id, inbox_id);
    assert_eq!(eff[0].2.id, fid);
    let day = NaiveDate::from_ymd_opt(2026, 3, 12)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap();
    c.assign(&[all[0].key.clone()], fid, usize::MAX, Some(day));
    assert_eq!(c.why(&all[0], now), (Reason::ByHand, None, Some(day)));
    assert_eq!(c.why(&all[4], now).0, Reason::Nowhere);
    c.rename(&all[0].key, r"C:\d\z.pdf", false);
    assert_eq!(c.placed.get(r"c:\D\Z.pdf"), Some(&day));
    c.rename(r"C:\d\z.pdf", &all[0].key, false);
    let mut c = Store::read(&Store::write(&c).unwrap()).unwrap();
    assert_eq!(c.placed.get(r"c:\D\A.pdf"), Some(&day));
    c.assign(&[all[1].key.clone()], fid, usize::MAX, None);
    assert!(c.learn(&[all[1].clone()], fid, now).is_none());
    c.assign(&[all[2].key.clone()], fid, usize::MAX, None);
    let learned = c.learn(&[all[2].clone()], fid, now).unwrap();
    assert_eq!(learned.cond().unwrap().extensions, "pdf");
    c.remember_asked(&learned);
    c.assign(&[all[3].key.clone()], fid, usize::MAX, None);
    assert!(c.learn(&[all[3].clone()], fid, now).is_none());
    assert!(
        Store::read(&Store::write(&c).unwrap())
            .unwrap()
            .learn(&[all[3].clone()], fid, now)
            .is_none()
    );

    // Contextes
    let inbox = Zone {
        title: "À trier".into(),
        is_inbox: true,
        ..Default::default()
    };
    let a = Zone {
        title: "a".into(),
        ..Default::default()
    };
    let b = Zone {
        title: "b".into(),
        ..Default::default()
    };
    let d = Uuid::new_v4();
    let mut photo = Context {
        app: Some("Photoshop, gimp.exe".into()),
        ..Default::default()
    };
    photo.zones_mut().insert(a.id, Act::Show);
    photo.zones_mut().insert(b.id, Act::Hide);
    photo.zones_mut().insert(inbox.id, Act::Hide);
    let mut c = Config::default();
    c.set_zones(vec![inbox.clone(), a.clone(), b.clone()]);
    c.set_contexts(vec![photo]);
    let sit = |app: &str, desk: Uuid, screens: &[&str]| Situation {
        app: app.into(),
        desktop: desk,
        screens: if screens.is_empty() {
            vec!["A".into()]
        } else {
            screens.iter().map(|s| s.to_string()).collect()
        },
    };
    assert_eq!(
        c.shape(&a, &sit("photoshop", Uuid::nil(), &[])),
        (false, false)
    );
    c.contexts_slice_mut()[0].as_mut().unwrap().on = true;
    assert_eq!(
        c.shape(&a, &sit("photoshop", Uuid::nil(), &[])),
        (false, false)
    );
    assert!(c.shape(&b, &sit("GIMP", Uuid::nil(), &[])).0);
    assert!(!c.shape(&inbox, &sit("photoshop", Uuid::nil(), &[])).0);
    assert!(c.shape(&a, &sit("word", Uuid::nil(), &[])).0);
    let mut c1 = Context {
        on: true,
        desktop: d,
        screen: Some(Context::MANY_SCREENS.into()),
        ..Default::default()
    };
    c1.zones_mut().insert(a.id, Act::Roll);
    let mut c2 = Context {
        on: true,
        screen: Some("B".into()),
        ..Default::default()
    };
    c2.zones_mut().insert(a.id, Act::Hide);
    c.set_contexts(vec![c1, c2]);
    assert_eq!(c.shape(&a, &sit("", d, &["A", "B"])), (false, true));
    assert_eq!(
        c.shape(&a, &sit("", Uuid::nil(), &["A", "B"])),
        (true, false)
    );

    // Panier
    let inbox = Zone {
        is_inbox: true,
        title: "À trier".into(),
        ..Default::default()
    };
    let mut p = Zone {
        title: "p".into(),
        basket: Some(vec![]),
        ..Default::default()
    };
    let q = Zone {
        title: "q".into(),
        basket: Some(vec![Some(r"C:\a\1".into())]),
        ..Default::default()
    };
    let (pid, qid) = (p.id, q.id);
    Config::collect(
        &[
            r"C:\a\1".into(),
            r"D:\b\2".into(),
            r"c:\A\1".into(),
            r"C:\a\3".into(),
        ],
        &mut p,
        usize::MAX,
    );
    assert_eq!(
        p.basket_strings().unwrap(),
        vec![r"C:\a\1", r"D:\b\2", r"C:\a\3"]
    );
    Config::collect(&[r"C:\a\1".into()], &mut p, 2);
    assert_eq!(
        p.basket_strings().unwrap(),
        vec![r"D:\b\2", r"C:\a\1", r"C:\a\3"]
    );
    let mut c = Config::default();
    c.set_zones(vec![inbox, p, q]);
    assert!(c.rename(r"C:\A\1", r"C:\a\un", false));
    assert_eq!(
        c.zone_by_id(qid).unwrap().basket_strings().unwrap(),
        vec![r"C:\a\un"]
    );
    c.release(&[r"C:\A\UN".into()], Some(pid));
    assert_eq!(
        c.zone_by_id(pid).unwrap().basket_strings().unwrap().len(),
        2
    );
    assert_eq!(
        c.zone_by_id(qid).unwrap().basket_strings().unwrap().len(),
        1
    );
    c.release(&[r"C:\a\un".into()], None);
    assert!(
        c.zone_by_id(qid)
            .unwrap()
            .basket_strings()
            .unwrap()
            .is_empty()
    );
    assert!(
        Store::read(
            r#"{"version":1,"zones":[{"title":"À trier","isInbox":true},{"basket":[null]}]}"#
        )
        .is_err()
    );
    assert!(Store::read(r#"{"version":1,"zones":[{"isInbox":true,"basket":[]}]}"#).is_err());
}

#[test]
fn cleanup_scan_broken_unreachable_twins_old() {
    let dir = temp_dir();
    let make = |name: &str, text: &str, days: u64| -> String {
        let p = dir.join(name);
        let mut f = File::create(&p).unwrap();
        f.write_all(text.as_bytes()).unwrap();
        drop(f);
        if days > 0 {
            set_file_times(&p, days);
        }
        p.to_string_lossy().to_string()
    };
    let rec = |p: String, target: &str| -> Item {
        let meta = fs::metadata(&p).unwrap();
        let dt: chrono::DateTime<Local> = meta.modified().unwrap().into();
        Item {
            key: p.clone(),
            name: Path::new(&p)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string(),
            folder: false,
            is_virtual: false,
            can_rename: true,
            can_delete: true,
            modified: Some(dt.naive_local()),
            size: meta.len() as i64,
            target: target.into(),
        }
    };
    let big = "x".repeat(70_000);
    let dead_drive = ['Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z']
        .into_iter()
        .find(|l| !Path::new(&format!("{l}:\\")).exists())
        .unwrap();
    let ok_target = make("cible.exe", "exe", 0);
    let all = vec![
        rec(make("ok.lnk", "1", 300), &ok_target),
        rec(
            make("cassé.lnk", "22", 0),
            &dir.join("parti.exe").to_string_lossy(),
        ),
        rec(
            make("absent.lnk", "333", 0),
            &format!(r"{dead_drive}:\jeu.exe"),
        ),
        rec(make("web.url", "4444", 0), "steam://run/1"),
        rec(make("vide.lnk", "55555", 0), ""),
        rec(make("var.lnk", "666666", 0), r"%windir%\explorer.exe"),
        rec(make("rapport.txt", "même contenu", 0), ""),
        rec(make("rapport - Copie.txt", "même contenu", 0), ""),
        rec(make("autre.txt", "Même contenu", 0), ""),
        rec(make("gros1.bin", &format!("{big}a"), 0), ""),
        rec(make("gros2.bin", &format!("{big}b"), 0), ""),
        rec(make("gros3.bin", &format!("{big}a"), 0), ""),
        rec(make("vide1.txt", "", 0), ""),
        rec(make("vide2.txt", "", 0), ""),
        rec(make("oublié.txt", "seul", 91), ""),
        rec(make("récent.txt", "seule", 89), ""),
    ];
    let found = Cleanup::scan(&all, Local::now().naive_local(), Duration::from_secs(5));
    let of = |flaw: Flaw| -> String {
        found
            .iter()
            .filter(|f| f.flaw == flaw)
            .map(|f| {
                if flaw == Flaw::Twin {
                    format!("{} = {}", f.item.name, f.detail)
                } else {
                    f.item.name.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    assert_eq!(of(Flaw::Broken), "cassé.lnk");
    assert_eq!(of(Flaw::Unreachable), "absent.lnk");
    assert_eq!(
        of(Flaw::Twin),
        "rapport - Copie.txt = rapport.txt, gros3.bin = gros1.bin"
    );
    assert_eq!(of(Flaw::Old), "oublié.txt");

    let t0 = Instant::now();
    let slow = Cleanup::scan(
        &[rec(all[1].key.clone(), r"\\127.0.0.1\partage-absent\x.exe")],
        Local::now().naive_local(),
        Duration::from_secs(1),
    );
    assert_eq!(slow.len(), 1);
    assert_eq!(slow[0].flaw, Flaw::Unreachable);
    assert!(t0.elapsed() < Duration::from_secs(3));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dotnet_cross_compat_fixture_and_perf() {
    let fixture = r#"{
      "version": 1,
      "welcomed": true,
      "settings": { "theme": "dark", "titleAlign": "Center", "titleBold": true, "peek": { "mods": 12, "key": 69 } },
      "zones": [
        { "id": "11111111-1111-1111-1111-111111111111", "title": "À trier", "isInbox": true, "dx": 40, "dy": 40, "w": 420, "h": 300, "items": [] },
        { "id": "22222222-2222-2222-2222-222222222222", "title": "Partage", "dx": 40, "dy": 380, "w": 420, "h": 200, "folder": "C:\\Partage", "view": "details", "tint": "Teal" },
        { "id": "55555555-5555-5555-5555-555555555555", "title": "Licenciements", "dx": 500, "dy": 40, "w": 300, "h": 300, "private": true, "query": { "folder": "C:\\Secret", "if": { "name": "plan" } } }
      ],
      "placed": {
        "C:\\Users\\Demo\\Desktop\\a.pdf": "2026-03-12T10:15:30.1234567"
      }
    }"#;
    let c = Store::read(fixture).unwrap();
    assert_eq!(c.zones_vec().len(), 3);
    assert_eq!(c.zones_vec()[1].view, enclave_core::View::Details);
    assert!(c.zones_vec()[2].private);
    assert!(c.placed.contains_key(r"c:\users\demo\desktop\A.PDF"));
    let written = Store::write(&c).unwrap();
    assert!(written.contains("\"Dark\"") && written.contains("\"Details\""));
}
