//! `cargo xtask contract [--check]`: contract/svrngs.yaml made Rust and JavaScript names (svrn-docs INTERFACE.md
//! §15.4); handlers stay hand-written.

use std::collections::BTreeMap;
use std::path::Path;

use serde::de::{DeserializeOwned, IgnoredAny};
use serde_yaml::Value;

const DOCUMENT: &str = "contract/svrngs.yaml";
const RUST: &str = "crates/svrngs-contract/src/generated.rs";
const JS: &str = "crates/svrngs-node/src/home/contract.js";

/// Names, each with what it names.
type Names = Vec<(String, String)>;

/// Each file the document makes, written; with `check`, none is, and one that differs fails the check.
pub fn contract(root: &Path, check: bool) -> Result<bool, String> {
    let text = std::fs::read_to_string(root.join(DOCUMENT)).map_err(|e| format!("{DOCUMENT}: {e}"))?;
    let doc: Value = serde_yaml::from_str(&text).map_err(|e| format!("{DOCUMENT}: {e}"))?;
    let rebuilt = &doc["components"]["responses"]["Rebuilt"];
    let data = part::<BTreeMap<String, IgnoredAny>>(rebuilt, "content")?;
    let mut inert = Names::new();
    for (name, header) in part::<BTreeMap<String, Value>>(rebuilt, "headers")? {
        inert.push((name, part(&header, "schema.const")?));
    }
    let data: Vec<String> = data.into_keys().collect();
    let sets = [
        ("HEADER", headers(&doc)?),
        ("ROUTE", routes(&doc)?),
        ("LEND_INERT", inert),
    ];
    let version: String = part(&doc, "info.version")?;
    let head = format!("Made by `cargo xtask contract` from {DOCUMENT} {version}");
    let mut same = true;
    for (file, made) in [(RUST, rust(&head, &sets, &data)), (JS, js(&head, &sets, &data))] {
        if std::fs::read_to_string(root.join(file)).is_ok_and(|held| held == made) {
            println!("{file}: what {DOCUMENT} makes");
        } else if check {
            same = false;
            println!("{file}: not what {DOCUMENT} makes, so edited by hand or not made again: cargo xtask contract");
        } else {
            std::fs::write(root.join(file), made).map_err(|e| format!("{file}: {e}"))?;
            println!("{file}: made from {DOCUMENT}");
        }
    }
    Ok(same)
}

/// The part of `value` at `path`, keys between dots, read as `T`; where it is not one, the path is named.
fn part<T: DeserializeOwned>(value: &Value, path: &str) -> Result<T, String> {
    let at = path.split('.').fold(value, |v, key| &v[key]);
    serde_yaml::from_value(at.clone()).map_err(|e| format!("{DOCUMENT}, {path}: {e}"))
}

/// `words` as a constant's name: `declared-share-bps` is `DECLARED_SHARE_BPS`.
fn constant(words: &str) -> String {
    words.replace('-', "_").to_uppercase()
}

/// The headers by name less the prefix, the prefix first.
fn headers(doc: &Value) -> Result<Names, String> {
    let prefix: String = part(doc, "components.schemas.HeaderName.x-svrngs-prefix")?;
    let mut names = vec![("PREFIX".to_string(), prefix.clone())];
    for name in part::<Vec<String>>(doc, "components.schemas.HeaderName.x-extensible-enum")? {
        let key = name
            .strip_prefix(&prefix)
            .ok_or(format!("{name} is not under {prefix}"))?;
        names.push((constant(key), name));
    }
    Ok(names)
}

/// The routes by path less `v1`, `svrngs` and parameters; with parameters, its `_HEAD` before them and `_TAIL` after,
/// as a router matches it.
fn routes(doc: &Value) -> Result<Names, String> {
    let mut names = Names::new();
    for path in part::<BTreeMap<String, IgnoredAny>>(doc, "paths")?.into_keys() {
        let named = |w: &&str| !["", "v1", "svrngs"].contains(w) && !w.starts_with('{');
        let words: Vec<_> = path
            .split('/')
            .filter(named)
            .map(|w| w.trim_start_matches("svrngs-"))
            .collect();
        let name = constant(&words.join("_"));
        if let (Some(head), Some(tail)) = (path.find("/{"), path.rfind('}')) {
            names.push((format!("{name}_HEAD"), path[..head].into()));
            if tail + 1 < path.len() {
                names.push((format!("{name}_TAIL"), path[tail + 1..].into()));
            }
        }
        names.push((name, path));
    }
    Ok(names)
}

fn rust(head: &str, sets: &[(&str, Names); 3], data: &[String]) -> String {
    let mut out = format!("//! {head}: edit that, never this.\n");
    for (set, names) in &sets[..2] {
        out += &format!("\npub mod {} {{\n", set.to_lowercase());
        for (name, value) in names {
            out += &format!("    pub const {name}: &str = {value:?};\n");
        }
        out += "}\n";
    }
    out += &format!("\npub const LEND_DATA: [&str; {}] = {data:#?};\n", data.len());
    out += &format!("\npub const LEND_INERT: [(&str, &str); {}] = [\n", sets[2].1.len());
    for (name, value) in &sets[2].1 {
        out += &format!("    ({name:?}, {value:?}),\n");
    }
    out + "];\n"
}

/// The names as frozen objects, and the types a lend's answer may be, a list as oxfmt lays one past its width.
fn js(head: &str, sets: &[(&str, Names); 3], data: &[String]) -> String {
    let mut out = format!("// {head}: edit that, never this.\n");
    for (set, names) in sets {
        out += &format!("\nexport const {set} = Object.freeze({{\n");
        for (name, value) in names {
            let name = if name.contains('-') {
                format!("'{name}'")
            } else {
                name.clone()
            };
            out += &format!("  {name}: '{value}',\n");
        }
        out += "});\n";
    }
    out += "\nexport const LEND_DATA = Object.freeze([\n";
    for value in data {
        out += &format!("  '{value}',\n");
    }
    out + "]);\n"
}
