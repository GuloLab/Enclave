//! Tests unitaires purs de `enclave-ui` (aucune fenêtre créée sur l'hôte).

use std::collections::HashMap;

use enclave_core::{BoxRect, Corner, Filter, Kind, Monitor, Settings, Shortcut, ThemeChoice, Zone};
use enclave_shell::Wallpaper;
use enclave_ui::d2d::{D2dEngine, draw_miniature};
use enclave_ui::dnd::{cell_drop_index, same_volume};
use enclave_ui::strings::{ALL_KEYS, describe_filter, format_keys, format_size, t};
use enclave_ui::theme::{
    Palette, Rgba, ThemeState, ZONE_TINT_NAMES, validate_title_font, zone_tint_color,
};

#[test]
fn strings_all_295_keys_present_and_non_empty() {
    assert_eq!(ALL_KEYS.len(), 295, "attendu 295 clés dans Strings.resx");
    for &k in ALL_KEYS {
        assert!(!t(k).is_empty(), "clé vide: {k}");
    }
    assert_eq!(t("Inbox"), "À trier");
}

#[test]
fn format_size_and_keys_and_filter() {
    assert_eq!(format_size(512), "512 o");
    assert_eq!(format_size(1536), "1,5 Ko");
    assert_eq!(format_size(250 * 1024 * 1024), "250 Mo");
    assert_eq!(
        format_keys(Shortcut::new(Shortcut::WIN | Shortcut::SHIFT, 0x45)),
        "Win + Maj + E"
    );
    assert_eq!(format_keys(Shortcut::default()), t("PeekNone"));
    assert_eq!(t("PeekNone"), "Aucun");

    let f = Filter {
        kind: Kind::Documents,
        extensions: "pdf".into(),
        days: 7,
        megabytes: 5,
        ..Default::default()
    };
    let d = describe_filter(&f);
    assert!(d.contains("pdf"));
    assert!(d.contains("7"));
    assert!(d.contains("5"));
}

#[test]
fn theme_tokens_hc_tints_and_font_validation() {
    let dark = Palette::dark();
    let light = Palette::light();
    assert!(dark.dark && !light.dark);
    assert_eq!(dark.zone_line_px, 1.0);
    assert_eq!(light.zone_line_px, 1.0);

    let hc = Palette::high_contrast_from(
        Rgba::rgb(0, 0, 0),
        Rgba::rgb(255, 255, 255),
        Rgba::rgb(255, 255, 0),
        Rgba::rgb(0, 0, 0),
        Rgba::rgb(255, 255, 255),
        Rgba::rgb(0, 0, 0),
        Rgba::rgb(255, 255, 255),
    );
    assert!(hc.high_contrast);
    assert_eq!(hc.zone_line_px, 2.0);

    assert_eq!(ZONE_TINT_NAMES.len(), 8);
    for &name in ZONE_TINT_NAMES {
        assert!(zone_tint_color(name, true).is_some(), "tint dark {name}");
        assert!(zone_tint_color(name, false).is_some(), "tint light {name}");
    }

    assert_eq!(validate_title_font("Segoe UI").as_deref(), Some("Segoe UI"));
    assert!(validate_title_font("bad/font").is_none());
    assert!(validate_title_font("bad\\font").is_none());
    assert!(validate_title_font("bad#font").is_none());
    assert!(validate_title_font("Wingdings").is_none());
    assert!(validate_title_font("Segoe Fluent Icons").is_none());

    let s = Settings {
        theme: ThemeChoice::Dark,
        ..Default::default()
    };
    let ts = ThemeState::from_settings(&s);
    assert!(ts.palette.dark || ts.palette.high_contrast);
}

#[test]
fn dnd_helpers_volume_and_cell_edges() {
    assert!(same_volume(r"C:\Users\a.txt", r"c:\temp\b.txt"));
    assert!(!same_volume(r"C:\a.txt", r"D:\b.txt"));
    assert!(same_volume(r"\\srv\share\a", r"\\SRV\SHARE\b"));
    assert_eq!(cell_drop_index(2, 0.1), 2);
    assert_eq!(cell_drop_index(2, 0.5), 2);
    assert_eq!(cell_drop_index(2, 0.9), 3);
}

#[test]
fn miniature_renders_and_masks_private_zone_names() {
    // SAFETY: init COM STA nécessaire pour WIC/D2D dans le thread de test.
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        );
    }
    let engine = D2dEngine::new().expect("D2dEngine");
    let mon = Monitor {
        id: "m1".into(),
        bounds: BoxRect::new(0.0, 0.0, 1920.0, 1080.0),
        work: BoxRect::new(0.0, 0.0, 1920.0, 1040.0),
        scale: 1.0,
        primary: true,
    };
    let z_pub = Zone {
        title: "Documents".into(),
        monitor_id: "m1".into(),
        corner: Corner::TopLeft,
        dx: 20.0,
        dy: 20.0,
        w: 400.0,
        h: 300.0,
        ..Default::default()
    };
    let z_priv = Zone {
        title: "SecretTopConfidential".into(),
        monitor_id: "m1".into(),
        corner: Corner::TopRight,
        dx: 20.0,
        dy: 20.0,
        w: 400.0,
        h: 300.0,
        private: true,
        ..Default::default()
    };
    let mut walls = HashMap::new();
    walls.insert("m1".into(), Wallpaper::solid(240, 135, 30, 40, 70));

    let img_a = draw_miniature(
        &engine,
        &[z_pub.clone(), z_priv.clone()],
        std::slice::from_ref(&mon),
        &walls,
        320,
        180,
        &Palette::dark(),
    )
    .expect("miniature A");
    assert_eq!(img_a.len(), 320 * 180 * 4);
    assert!(img_a.iter().any(|&b| b != 0));

    // Changer le nom d'une zone privée ne doit produire AUCUN pixel différent.
    let mut z_priv_renamed = z_priv;
    z_priv_renamed.title = "TotallyDifferentSecret".into();
    let img_b = draw_miniature(
        &engine,
        &[z_pub, z_priv_renamed],
        &[mon],
        &walls,
        320,
        180,
        &Palette::dark(),
    )
    .expect("miniature B");
    assert_eq!(
        img_a, img_b,
        "le nom d'une zone discrète ne doit pas fuiter dans la miniature"
    );
}

#[test]
fn peek_shortcut_validation_opacity_and_cleanup_and_rules_effect() {
    use chrono::NaiveDate;
    use enclave_core::{Config, Finding, Flaw, Item, Rule};
    use enclave_ui::settings_window::{
        format_cleanup_groups, format_rules_effect, interpret_peek_key,
    };
    use enclave_ui::zone_window::clamp_opacity_pct;

    assert_eq!(interpret_peek_key(0x11, Shortcut::CTRL), Ok(None));
    assert_eq!(interpret_peek_key(0x1B, 0), Ok(Some(Shortcut::default())));
    assert_eq!(
        interpret_peek_key(0x45, Shortcut::CTRL | Shortcut::ALT),
        Err(())
    );
    assert_eq!(interpret_peek_key(0x20, Shortcut::WIN), Err(()));
    assert_eq!(
        interpret_peek_key(0x78, Shortcut::CTRL | Shortcut::SHIFT),
        Ok(Some(Shortcut::new(Shortcut::CTRL | Shortcut::SHIFT, 0x78)))
    );

    assert_eq!(clamp_opacity_pct(10), 62);
    assert_eq!(clamp_opacity_pct(83), 83);
    assert_eq!(clamp_opacity_pct(140), 100);

    let now = NaiveDate::from_ymd_opt(2026, 6, 1)
        .unwrap()
        .and_hms_opt(12, 0, 0)
        .unwrap();
    let mk_item = |n: &str| {
        let mut it = Item::new(format!(r"C:\Desk\{n}"), n, false);
        it.modified = Some(now);
        it
    };
    let findings = vec![
        Finding {
            item: mk_item("old.txt"),
            flaw: Flaw::Old,
            detail: String::new(),
        },
        Finding {
            item: mk_item("twin.txt"),
            flaw: Flaw::Twin,
            detail: "orig.txt".into(),
        },
        Finding {
            item: mk_item("lost.lnk"),
            flaw: Flaw::Unreachable,
            detail: r"\\srv\share".into(),
        },
        Finding {
            item: mk_item("bad.lnk"),
            flaw: Flaw::Broken,
            detail: r"C:\missing.exe".into(),
        },
    ];
    let groups = format_cleanup_groups(&findings);
    assert_eq!(groups.len(), 4);
    assert!(groups[0].0.starts_with(t("CleanBroken")));
    assert!(groups[1].0.starts_with(t("CleanLost")));
    assert!(groups[2].0.starts_with(t("CleanTwin")));
    assert!(groups[3].0.starts_with("Oubliés"));

    let z_inbox = Zone {
        title: "À trier".into(),
        is_inbox: true,
        ..Default::default()
    };
    let z_docs = Zone {
        title: "Docs".into(),
        ..Default::default()
    };
    let mut cfg = Config::default();
    cfg.set_zones(vec![z_inbox, z_docs.clone()]);
    assert_eq!(format_rules_effect(&cfg, &[], &[], now), t("EffectNone"));
    let rule = Rule::new(
        z_docs.id,
        Filter {
            extensions: "pdf".into(),
            ..Default::default()
        },
    );
    let one = vec![mk_item("a.pdf")];
    assert!(
        format_rules_effect(&cfg, std::slice::from_ref(&rule), &one, now).contains(t("EffectOne"))
    );
    let eight: Vec<Item> = (1..=8).map(|i| mk_item(&format!("{i}.pdf"))).collect();
    let multi = format_rules_effect(&cfg, &[rule], &eight, now);
    assert!(multi.contains("8 éléments"));
    assert!(multi.contains("et 2 autres"));
}
