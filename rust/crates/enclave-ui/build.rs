use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let resx_path = manifest_dir.join("../../../src/Enclave/UI/Strings.resx");
    println!("cargo:rerun-if-changed={}", resx_path.display());

    let xml = fs::read_to_string(&resx_path)
        .unwrap_or_else(|e| panic!("impossible de lire {}: {e}", resx_path.display()));
    let entries = parse_resx(&xml);
    assert!(
        !entries.is_empty(),
        "aucune chaîne extraite de Strings.resx"
    );

    let mut code = String::with_capacity(entries.len() * 64 + 512);
    code.push_str("pub const ALL_KEYS: &[&str] = &[\n");
    for (k, _) in &entries {
        code.push_str(&format!("    {k:?},\n"));
    }
    code.push_str("];\n\npub fn raw(key: &str) -> Option<&'static str> {\n    match key {\n");
    for (k, v) in &entries {
        code.push_str(&format!("        {k:?} => Some({v:?}),\n"));
    }
    code.push_str("        _ => None,\n    }\n}\n");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(out_dir.join("strings_gen.rs"), code).expect("écriture strings_gen.rs impossible");
}

fn parse_resx(xml: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(data_pos) = rest.find("<data ") {
        rest = &rest[data_pos..];
        let Some(tag_end) = rest.find('>') else {
            break;
        };
        let open_tag = &rest[..tag_end];
        let Some(name_start) = open_tag.find("name=\"") else {
            rest = &rest[tag_end + 1..];
            continue;
        };
        let name_rest = &open_tag[name_start + 6..];
        let Some(name_end) = name_rest.find('"') else {
            rest = &rest[tag_end + 1..];
            continue;
        };
        let key = decode_xml(&name_rest[..name_end]);
        let body_start = tag_end + 1;
        let Some(data_end) = rest[body_start..].find("</data>") else {
            break;
        };
        let body = &rest[body_start..body_start + data_end];
        if let Some(vs) = body.find("<value>")
            && let Some(ve) = body[vs + 7..].find("</value>")
        {
            let val = decode_xml(&body[vs + 7..vs + 7 + ve]);
            out.push((key, val));
        } else if body.contains("<value/>") || body.contains("<value />") {
            out.push((key, String::new()));
        }
        rest = &rest[body_start + data_end + 7..];
    }
    out
}

fn decode_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s;
    while let Some(amp) = chars.find('&') {
        out.push_str(&chars[..amp]);
        let after = &chars[amp + 1..];
        if let Some(semi) = after.find(';') {
            let ent = &after[..semi];
            match ent {
                "amp" => out.push('&'),
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "quot" => out.push('"'),
                "apos" => out.push('\''),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    if let Ok(code) = u32::from_str_radix(&ent[2..], 16)
                        && let Some(ch) = char::from_u32(code)
                    {
                        out.push(ch);
                    }
                }
                _ if ent.starts_with('#') => {
                    if let Ok(code) = ent[1..].parse::<u32>()
                        && let Some(ch) = char::from_u32(code)
                    {
                        out.push(ch);
                    }
                }
                _ => {
                    out.push('&');
                    out.push_str(ent);
                    out.push(';');
                }
            }
            chars = &after[semi + 1..];
        } else {
            out.push('&');
            chars = after;
        }
    }
    out.push_str(chars);
    out
}
