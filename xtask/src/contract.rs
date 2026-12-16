//! `cargo xtask contract [--check]`: contract/svrngs.yaml made Rust, JavaScript and JSON (svrn-docs INTERFACE.md
//! §15.4); handlers stay hand-written.

use std::collections::BTreeMap;
use std::path::Path;

use serde::de::{DeserializeOwned, IgnoredAny};
use serde_yaml::Value;

const DOCUMENT: &str = "contract/svrngs.yaml";
const RUST: &str = "crates/svrngs-contract/src/generated.rs";
const JS: &str = "crates/svrngs-node/src/home/contract.js";
/// The document as JSON, which Node reads with no YAML parser: the stand-in a folder app previews in reads it.
const JSON: &str = "contract/svrngs.json";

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
    let paths: BTreeMap<String, BTreeMap<String, Value>> = part(&doc, "paths")?;
    // A path whose every operation is deprecated is told by its mark, `DEPRECATED`, and is not one of the promised.
    let open = |op: &Value| op.is_mapping() && op["deprecated"] != true;
    // The node binds handlers under its own middleware. Only the document names their methods and paths.
    let (mut ids, mut arms) = (String::new(), String::new());
    for (path, methods) in &paths {
        for (verb, op) in methods.iter().filter(|(_, op)| open(op) && op["tags"][0] == "loopback") {
            let id: String = part(op, "operationId").map_err(|e| format!("{verb} {path}: {e}"))?;
            ids += &format!("\n                {id}: (),");
            arms += &format!(
                "                ({id}, $r:ident, $f:path) => {{ $r.route({path:?}, axum::routing::{verb}($f)) }};\n"
            );
        }
    }
    // A missing or repeated field is a compile error, even for two verbs sharing a path.
    let bindings = r#"
#[macro_export]
macro_rules! loopback {
    ($( $group:ident($state:ty) { $($id:ident => $handler:path),+ $(,)? } )+) => {
        const _: () = {
            #[allow(non_snake_case)]
            struct Required {@ids
            }
            let _ = Required { $($($id: (),)+)+ };
        };
        $(pub(crate) fn $group(state: $state) -> axum::Router {
            macro_rules! bind {
@routes            }
            let router = axum::Router::new();
            $(let router = bind!($id, router, $handler);)+
            router.with_state(state)
        })+
    };
}
"#
    .replace("@ids", &ids)
    .replace("@routes", &arms);
    let paths = paths.into_iter().filter(|(_, ops)| ops.values().any(open));
    let paths: Vec<String> = paths.map(|(path, _)| path).collect();
    let sets = [
        ("HEADER", headers(&doc)?),
        ("ROUTE", routes(&paths)),
        ("LEND_INERT", inert),
    ];
    let version: String = part(&doc, "info.version")?;
    let head = format!("Made by `cargo xtask contract` from {DOCUMENT} {version}");
    let set_of = |name: &str, to: &str, sig: &str| -> Result<String, String> {
        let about: String = part(&doc, &format!("components.schemas.{name}.description"))?;
        Ok(set(name, &about, &words(&doc, name, to)?, sig))
    };
    let rust = rust(&head, &version, &sets, (&data, &paths))
        + &bindings
        + &set_of("Kind", "status", "status(self) -> u16")?
        + &set_of("RecordWord", "kind", "kind(self) -> Kind")?
        + &set_of("GateWord", "kind", "kind(self) -> Kind")?
        + &set_of("BlobWord", "kind", "kind(self) -> Kind")?
        + &set_of("SqlWord", "kind", "kind(self) -> Kind")?
        + &deprecated(&doc)?
        + &structs(&doc)?;
    let kinds = words(&doc, "Kind", "status")?;
    let js = js(&head, &version, &sets, &data) + &statuses(&kinds) + &typedefs(&doc)?;
    let json = serde_json::to_string_pretty(&doc).map_err(|e| format!("{DOCUMENT} as JSON: {e}"))? + "\n";
    let mut same = true;
    for (file, made) in [(RUST, rust), (JS, js), (JSON, json)] {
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

/// A word of an open set: its spelling, what happened, and what it maps to (a status, a word).
type Word = (String, String, String);

/// `schema`'s words with their `x-svrngs-words` rows' `means` and `to`, in order. surface_list_tests.rs holds them to
/// its list.
fn words(doc: &Value, schema: &str, to: &str) -> Result<Vec<Word>, String> {
    let rows: serde_yaml::Mapping = part(doc, &format!("components.schemas.{schema}.x-svrngs-words"))?;
    let word = |(word, row): (Value, Value)| -> Result<Word, String> {
        let value = match row[to].as_str() {
            Some(kind) => format!("Kind::{}", variant(kind)),
            None => part::<u16>(&row, to)?.to_string(),
        };
        Ok((
            word.as_str().ok_or("a word is text")?.into(),
            part(&row, "means")?,
            value,
        ))
    };
    rows.into_iter().map(word).collect()
}

/// `word` as a variant's name: `not-here` is `NotHere`.
fn variant(word: &str) -> String {
    let cap = |w: &str| w.get(..1).unwrap_or_default().to_uppercase() + w.get(1..).unwrap_or_default();
    word.split(['-', '_']).map(cap).collect()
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
fn routes(paths: &[String]) -> Names {
    let mut names = Names::new();
    for path in paths {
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
        names.push((name, path.clone()));
    }
    names
}

/// The names, the version and `PATHS`, every path as a router matches it, so the node tells the version on each.
fn rust(head: &str, version: &str, sets: &[(&str, Names); 3], (data, paths): (&[String], &[String])) -> String {
    let mut out = format!("//! {head}: edit that, never this.\n\npub const CONTRACT: &str = {version:?};\n");
    for (set, names) in &sets[..2] {
        out += &format!("\npub mod {} {{\n", set.to_lowercase());
        for (name, value) in names {
            out += &format!("    pub const {name}: &str = {value:?};\n");
        }
        out += "}\n";
    }
    out += &format!("\npub const PATHS: [&str; {}] = {paths:#?};\n", paths.len());
    out += &format!("\npub const LEND_DATA: [&str; {}] = {data:#?};\n", data.len());
    out += &format!("\npub const LEND_INERT: [(&str, &str); {}] = [\n", sets[2].1.len());
    for (name, value) in &sets[2].1 {
        out += &format!("    ({name:?}, {value:?}),\n");
    }
    out + "];\n"
}

/// Each piece marked deprecated, as `<METHOD> <path>` or a header's name, with its `since` and `migration`; refused
/// without both.
fn deprecated(doc: &Value) -> Result<String, String> {
    let mut marked = Vec::new();
    for (path, ops) in part::<BTreeMap<String, BTreeMap<String, Value>>>(doc, "paths")? {
        let named = |(method, op): (String, Value)| (format!("{} {path}", method.to_uppercase()), op);
        marked.extend(ops.into_iter().map(named));
    }
    let headers = part::<BTreeMap<String, Value>>(doc, "components.parameters")?.into_values();
    marked.extend(headers.map(|p| (p["name"].as_str().unwrap_or_default().to_string(), p)));
    let (mut rows, i) = (Vec::new(), "\n        ");
    for (piece, mark) in marked.iter().filter(|(_, v)| v["deprecated"] == true) {
        let said =
            |key| part::<String>(mark, &format!("x-svrngs-deprecated.{key}")).map_err(|e| format!("{piece}: {e}"));
        let (since, migration) = (said("since")?, said("migration")?);
        rows.push(format!("    ({i}{piece:?},{i}{since:?},{i}{migration:?},\n    ),\n"));
    }
    let about = "Each piece marked deprecated, `<METHOD> <path>` or a header: since when, and how to move off it.";
    let head = format!("pub const DEPRECATED: [(&str, &str, &str); {}]", rows.len());
    Ok(format!("\n/// {about}\n{head} = [\n{}];\n", rows.concat()))
}

/// `words` as the enum `name`: `ALL`, `as_str`, what each maps to (`fn {to}`), `read` by spelling alone, serialized as
/// spelt; laid out as rustfmt does.
fn set(name: &str, about: &str, words: &[Word], to: &str) -> String {
    let lines =
        |of: &dyn Fn(&Word, String) -> String| -> String { words.iter().map(|w| of(w, variant(&w.0))).collect() };
    let each = lines(&|(_, means, _), v| format!("    /// {means}\n    {v},\n"));
    // On one line where it fits rustfmt's array width, 60% of the 120 a line holds; else one a line, as rustfmt lays it.
    let one = format!("[{}]", lines(&|_, v| format!("Self::{v}, ")).trim_end_matches(", "));
    let all = if one.len() <= 72 {
        one
    } else {
        format!("[\n{}    ]", lines(&|_, v| format!("        Self::{v},\n")))
    };
    let spelt = lines(&|(word, ..), v| format!("            Self::{v} => {word:?},\n"));
    let mapped = lines(&|(.., value), v| format!("            Self::{v} => {value},\n"));
    let n = words.len();
    format!(
        "\n/// {about}\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum {name} {{\n{each}}}\n\nimpl {name} {{\n\
         \x20   pub const ALL: [Self; {n}] = {all};\n\n\
         \x20   pub const fn as_str(self) -> &'static str {{\n        match self {{\n{spelt}        }}\n    }}\n\n\
         \x20   pub const fn {to} {{\n        match self {{\n{mapped}        }}\n    }}\n\n\
         \x20   pub fn read(word: &[u8]) -> Option<Self> {{\n        \
         Self::ALL.into_iter().find(|w| w.as_str().as_bytes() == word)\n    }}\n}}\n\n\
         impl serde::Serialize for {name} {{\n    \
         fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {{\n        \
         to.serialize_str(self.as_str())\n    }}\n}}\n"
    )
}

/// Each refusal word's one status, `STATUS`, which the phone's worker answers at (web/lend.js `say`).
fn statuses(kinds: &[Word]) -> String {
    let each: String = kinds
        .iter()
        .map(|(word, _, status)| format!("  {word}: {status},\n"))
        .collect();
    format!("\nexport const STATUS = Object.freeze({{\n{each}}});\n")
}

/// The names as frozen objects, and the types a lend's answer may be, a list as oxfmt lays one past its width.
fn js(head: &str, version: &str, sets: &[(&str, Names); 3], data: &[String]) -> String {
    let mut out = format!("// {head}: edit that, never this.\n\nexport const CONTRACT = '{version}';\n");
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

/// `s`'s fields, each with whether it is required, in the document's order.
fn fields(s: &Value) -> impl Iterator<Item = (&str, bool, &Value)> {
    let required = move |f: &str| s["required"].as_sequence().is_some_and(|r| r.iter().any(|x| x == f));
    let each = s["properties"].as_mapping().into_iter().flatten();
    each.filter_map(move |(f, p)| Some((f.as_str()?, required(f.as_str()?), p)))
}

/// `items` joined by `sep`.
fn joined(items: impl Iterator<Item = String>, sep: &str) -> String {
    items.collect::<Vec<_>>().join(sep)
}

/// `s`, a schema, as the type JSDoc reads: `{}` is `unknown`, and an open set its spelling's type.
fn ts(s: &Value) -> String {
    let all = |key, sep| s[key].as_sequence().map(|l| joined(l.iter().map(ts), sep));
    let literal = |v: &Value| serde_json::to_string(v).unwrap_or_default();
    let one = |t: &str| match t {
        "integer" | "number" => "number".to_string(),
        "array" if s["prefixItems"].is_sequence() => format!("[{}]", all("prefixItems", ", ").unwrap_or_default()),
        "array" => format!("Array<{}>", ts(&s["items"])),
        "object" if s["properties"].is_mapping() => {
            let each = fields(s).map(|(f, req, p)| format!("{f}{}: {}", if req { "" } else { "?" }, ts(p)));
            format!("{{ {} }}", joined(each, ", "))
        }
        "object" => format!("Record<string, {}>", ts(&s["additionalProperties"])),
        t => t.to_string(),
    };
    if let Some(name) = s["$ref"].as_str() {
        name.rsplit('/').next().unwrap_or_default().into()
    } else if let Some(v) = s.get("const") {
        literal(v)
    } else if let Some(words) = s["enum"].as_sequence() {
        joined(words.iter().map(literal), " | ")
    } else if let Some(t) = all("oneOf", " | ").or_else(|| all("allOf", " & ")) {
        t
    } else if let Some(types) = s["type"].as_sequence() {
        joined(types.iter().filter_map(Value::as_str).map(one), " | ")
    } else {
        s["type"].as_str().map_or("unknown".into(), one)
    }
}

/// Each schema as a JSDoc typedef, for the pages' `@import`s: an object's fields each a `@property`, with its words.
fn typedefs(doc: &Value) -> Result<String, String> {
    let mut out = String::new();
    for (name, s) in part::<serde_yaml::Mapping>(doc, "components.schemas")? {
        let name = name.as_str().ok_or("a schema's name is text")?;
        let about = s["description"].as_str().unwrap_or(name);
        let mut props = String::new();
        for (f, req, p) in fields(&s).filter(|_| s["type"] == "object") {
            let f = if req { f.to_string() } else { format!("[{f}]") };
            let words = p["description"].as_str().map(|d| format!(" {d}")).unwrap_or_default();
            props += &format!(" * @property {{{}}} {f}{words}\n", ts(p));
        }
        let ty = if props.is_empty() { ts(&s) } else { "object".into() };
        out += &format!("\n/**\n * {about}\n * @typedef {{{ty}}} {name}\n{props} */\n");
    }
    Ok(out)
}

/// Each object schema as a serde struct: its fields' names held by the compiler, their types the handler's; an
/// `allOf`'s `$ref` a flattened field.
fn structs(doc: &Value) -> Result<String, String> {
    let mut out = String::new();
    let schemas = part::<serde_yaml::Mapping>(doc, "components.schemas")?;
    let object = |(_, s): &(&Value, &Value)| s["properties"].is_mapping() || s["allOf"].is_sequence();
    for (name, s) in schemas.iter().filter(object) {
        let name = name.as_str().ok_or("a schema's name is text")?;
        // A closed schema is one svrngs reads: none of its fields unnamed, one not required absent and never `null`.
        let read = s["additionalProperties"] == false;
        let (mut body, mut types) = (String::new(), Vec::new());
        for s in s["allOf"].as_sequence().map_or(vec![s], |all| all.iter().collect()) {
            if let Some(of) = s["$ref"].as_str().and_then(|r| r.rsplit('/').next()) {
                let field: String = of.chars().flat_map(char::to_lowercase).collect();
                body += &format!("    #[serde(flatten)]\n    pub {field}: {of}T,\n");
                types.push(format!("{of}T"));
            }
            for (f, req, _) in fields(s) {
                let t = variant(f) + "T";
                let f = if f == "in" { "r#in" } else { f };
                // Read through `present`, which serde can't see needs its type read: that bound said for it.
                let bound = format!("    #[serde(bound(deserialize = \"{t}: serde::Deserialize<'de>\"))]\n");
                let skip = match (req, read) {
                    (true, _) => String::new(),
                    (false, false) => SKIP.into(),
                    (false, true) => format!("{PRESENT}{SKIP}{bound}"),
                };
                let held = if req { t.clone() } else { format!("Option<{t}>") };
                body += &format!("{skip}    pub {f}: {held},\n");
                types.push(t);
            }
        }
        let one = format!("pub struct {name}<{}> {{", types.join(", "));
        let many = format!("pub struct {name}<\n    {},\n> {{", types.join(",\n    "));
        let head = if one.len() <= 120 { one } else { many };
        let derive = if read { READ } else { DERIVE };
        out += &format!("\n/// `{name}`, as {DOCUMENT} says it.\n{derive}{head}\n{body}}}\n");
    }
    Ok(out)
}

/// What each struct derives, and what a field the document doesn't require says when it is `None`: nothing.
const DERIVE: &str = "#[derive(Debug, Clone, PartialEq, serde::Serialize)]\n";
const SKIP: &str = "    #[serde(skip_serializing_if = \"Option::is_none\")]\n";
/// What a closed schema's struct derives, read too; and a field it doesn't require, read absent but never `null`.
const READ: &str =
    "#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]\n#[serde(deny_unknown_fields)]\n";
const PRESENT: &str = "    #[serde(default = \"Option::default\", deserialize_with = \"crate::present\")]\n";
