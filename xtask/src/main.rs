//! The repository's own tasks ([`USAGE`]); `comments` holds every comment to 150 characters (AGENTS.md 3).

mod contract;
mod dev;
mod tasks;
mod watch;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const LIMIT: usize = 150;
const WIDTH: usize = 120; // rustfmt.toml max_width

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Line,
    Outer,
    Inner,
    Block,
}

impl Kind {
    fn marker(self) -> &'static str {
        match self {
            Kind::Line => "//",
            Kind::Outer => "///",
            Kind::Inner => "//!",
            Kind::Block => "/*",
        }
    }
}

/// A run of comment lines of one kind with no blank or code line between, a comment after code, or a `/* */` block.
#[derive(Debug, Clone)]
struct Comment {
    kind: Kind,
    start: usize,
    end: usize,
    col: usize,
    lines: Vec<String>,
    trailing: bool,
}

impl Comment {
    /// The counted text: lines trimmed and joined by single spaces, Rust doctests left out (a `text` fence is prose).
    fn prose(&self) -> String {
        let mut out: Vec<&str> = Vec::new();
        let mut fence: Option<bool> = None; // Some(true) inside a Rust doctest
        for l in &self.lines {
            let t = l.trim();
            if matches!(self.kind, Kind::Outer | Kind::Inner) && t.starts_with("```") {
                fence = match fence {
                    Some(_) => None,
                    None => Some(doctest(&t[3..])),
                };
                continue;
            }
            if fence != Some(true) && !t.is_empty() {
                out.push(t);
            }
        }
        out.join(" ")
    }

    fn has_doctest(&self) -> bool {
        let mut open = false;
        for l in self.lines.iter().map(|l| l.trim()) {
            if let Some(info) = l.strip_prefix("```") {
                if !open && doctest(info) && matches!(self.kind, Kind::Outer | Kind::Inner) {
                    return true;
                }
                open = !open;
            }
        }
        false
    }

    fn len(&self) -> usize {
        if self.lines.len() == 1 && provenance(&self.lines[0]) {
            return 0;
        }
        self.prose().chars().count()
    }
}

/// Whether a fence's info string makes rustdoc compile it: none, `rust`, or only rustdoc's own attributes.
fn doctest(info: &str) -> bool {
    let rustdoc = [
        "rust",
        "compile_fail",
        "no_run",
        "should_panic",
        "ignore",
        "edition2018",
        "edition2021",
        "edition2024",
    ];
    info.split(',')
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .all(|a| rustdoc.contains(&a))
}

/// A license or provenance line (`SPDX-License-Identifier:`, `ported from …`): attribution kept word for word, its own comment, not counted.
fn provenance(text: &str) -> bool {
    text.contains("SPDX-License-Identifier:")
        || text.split_once("ported from ").is_some_and(|(_, rest)| {
            rest.split_whitespace().next().is_some_and(|w| w.contains('@'))
                || rest.split_whitespace().nth(1).is_some_and(|w| w.contains('@'))
        })
}

/// Every comment in `src`, in order. Strings, raw strings, chars and lifetimes are skipped, so a `//` in a URL is code.
fn comments(src: &str) -> Vec<Comment> {
    let chars: Vec<char> = src.chars().collect();
    let mut found: Vec<Comment> = Vec::new();
    let (mut i, mut line, mut col, mut code_on_line) = (0usize, 0usize, 0usize, false);
    let at = |i: usize, s: &str| s.chars().enumerate().all(|(k, c)| chars.get(i + k) == Some(&c));
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            (line, col, code_on_line) = (line + 1, 0, false);
            i += 1;
            continue;
        }
        if at(i, "//") {
            let kind = if at(i, "///") && !at(i, "////") {
                Kind::Outer
            } else if at(i, "//!") {
                Kind::Inner
            } else {
                Kind::Line
            };
            let skip = kind.marker().len();
            let mut j = i + skip;
            while j < chars.len() && chars[j] != '\n' {
                j += 1;
            }
            let raw: String = chars[i + skip..j].iter().collect();
            let text = raw.strip_prefix(' ').unwrap_or(&raw).to_string();
            let joins = |p: &Comment| {
                !p.trailing && !code_on_line && p.kind == kind && p.end + 1 == line && !provenance(&p.lines[0])
            };
            match found.last_mut() {
                Some(p) if joins(p) && !provenance(&text) => {
                    p.end = line;
                    p.lines.push(text);
                }
                _ => found.push(Comment {
                    kind,
                    start: line,
                    end: line,
                    col,
                    lines: vec![text],
                    trailing: code_on_line,
                }),
            }
            col += j - i;
            i = j;
            continue;
        }
        if at(i, "/*") {
            let (start, start_col, trailing) = (line, col, code_on_line);
            let mut depth = 0;
            let mut j = i;
            let mut text = String::new();
            while j < chars.len() {
                if at(j, "/*") {
                    depth += 1;
                    j += 2;
                    col += 2;
                } else if at(j, "*/") {
                    depth -= 1;
                    j += 2;
                    col += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    if chars[j] == '\n' {
                        (line, col) = (line + 1, 0);
                    } else {
                        col += 1;
                    }
                    text.push(chars[j]);
                    j += 1;
                }
            }
            let lines = text
                .lines()
                .map(|l| l.trim().trim_start_matches(['*', '!']).trim().to_string())
                .collect();
            found.push(Comment {
                kind: Kind::Block,
                start,
                end: line,
                col: start_col,
                lines,
                trailing,
            });
            i = j;
            code_on_line = true;
            continue;
        }
        let skipped = skip_literal(&chars, i);
        if skipped > i {
            for &c in &chars[i..skipped] {
                if c == '\n' {
                    (line, col) = (line + 1, 0);
                } else {
                    col += 1;
                }
            }
            i = skipped;
            code_on_line = true;
            continue;
        }
        if !c.is_whitespace() {
            code_on_line = true;
        }
        col += 1;
        i += 1;
    }
    found
}

/// The index just past a string, raw string, byte or C string, or char literal at `i`; `i` itself when none starts there.
fn skip_literal(chars: &[char], i: usize) -> usize {
    if i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_') {
        return i;
    }
    let mut k = i;
    if matches!(chars[k], 'b' | 'c') {
        k += 1;
    }
    match chars.get(k) {
        Some('r') => {
            let mut h = k + 1;
            while chars.get(h) == Some(&'#') {
                h += 1;
            }
            if chars.get(h) != Some(&'"') {
                return i;
            }
            let hashes = h - k - 1;
            let mut j = h + 1;
            while j < chars.len() {
                if chars[j] == '"' && (1..=hashes).all(|n| chars.get(j + n) == Some(&'#')) {
                    return j + 1 + hashes;
                }
                j += 1;
            }
            chars.len()
        }
        Some('"') => {
            let mut j = k + 1;
            while j < chars.len() {
                match chars[j] {
                    '\\' => j += 2,
                    '"' => return j + 1,
                    _ => j += 1,
                }
            }
            chars.len()
        }
        Some('\'') if chars.get(k + 1) == Some(&'\\') => {
            let mut j = k + 3;
            while j < chars.len() && chars[j] != '\'' {
                j += 1;
            }
            j + 1
        }
        Some('\'') if chars.get(k + 2) == Some(&'\'') => k + 3,
        _ => i,
    }
}

fn tracked(root: &Path) -> Result<Vec<PathBuf>, String> {
    let out = Command::new("git")
        .args(["-C", &root.to_string_lossy(), "ls-files", "-z", "*.rs"])
        .output()
        .map_err(|e| format!("git ls-files: {e}"))?;
    if !out.status.success() {
        return Err(format!("git ls-files: {}", String::from_utf8_lossy(&out.stderr)));
    }
    Ok(out
        .stdout
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| PathBuf::from(String::from_utf8_lossy(p).as_ref()))
        .collect())
}

fn over(root: &Path) -> Result<Vec<(PathBuf, String, Comment)>, String> {
    let mut all = Vec::new();
    for rel in tracked(root)? {
        let Ok(src) = std::fs::read_to_string(root.join(&rel)) else {
            continue;
        };
        for c in comments(&src).into_iter().filter(|c| c.len() > LIMIT) {
            all.push((rel.clone(), src.clone(), c));
        }
    }
    Ok(all)
}

fn check(root: &Path) -> Result<bool, String> {
    let all = over(root)?;
    for (rel, _, c) in &all {
        println!(
            "{}:{}: a {} comment of {} characters; at most {LIMIT}",
            rel.display(),
            c.start + 1,
            c.kind.marker(),
            c.len()
        );
    }
    if all.is_empty() {
        println!("every comment in a tracked Rust file is at most {LIMIT} characters");
    } else {
        println!(
            "{} comments over {LIMIT} characters: say why in fewer words, or let a type or test say it",
            all.len()
        );
    }
    Ok(all.is_empty())
}

fn dump(root: &Path, out: &Path) -> Result<(), String> {
    let mut rows = Vec::new();
    for (rel, src, c) in over(root)? {
        let lines: Vec<&str> = src.lines().collect();
        let after: Vec<&str> = lines.iter().skip(c.end + 1).take(8).copied().collect();
        let before: Vec<&str> = lines[c.start.saturating_sub(3)..c.start].to_vec();
        let row = serde_json::json!({
            "file": rel.to_string_lossy(), "start": c.start + 1, "end": c.end + 1, "kind": c.kind.marker(),
            "trailing": c.trailing, "fence": c.has_doctest(), "chars": c.len(), "text": c.prose(),
            "before": before.join("\n"), "after": after.join("\n"),
        });
        rows.push(row.to_string());
    }
    std::fs::write(out, rows.join("\n") + "\n").map_err(|e| format!("{}: {e}", out.display()))?;
    println!("{} comments written to {}", rows.len(), out.display());
    Ok(())
}

/// `text` as comment lines of `kind` at `indent`, words wrapped to the rustfmt width.
fn render(kind: Kind, indent: &str, text: &str) -> Vec<String> {
    let lead = format!("{indent}{} ", kind.marker());
    let room = WIDTH.saturating_sub(lead.chars().count()).max(40);
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for w in text.split_whitespace() {
        if !cur.is_empty() && cur.chars().count() + 1 + w.chars().count() > room {
            out.push(format!("{lead}{cur}"));
            cur.clear();
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
    }
    out.push(format!("{lead}{cur}"));
    out
}

fn apply(root: &Path, input: &Path) -> Result<(), String> {
    let body = std::fs::read_to_string(input).map_err(|e| format!("{}: {e}", input.display()))?;
    let mut by_file: std::collections::BTreeMap<String, Vec<(usize, String)>> = Default::default();
    for (n, l) in body.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let v: serde_json::Value =
            serde_json::from_str(l).map_err(|e| format!("{}:{}: {e}", input.display(), n + 1))?;
        let (Some(f), Some(s), Some(t)) = (v["file"].as_str(), v["start"].as_u64(), v["text"].as_str()) else {
            return Err(format!("{}:{}: wants file, start and text", input.display(), n + 1));
        };
        if t.trim().is_empty() || t.chars().count() > LIMIT {
            return Err(format!(
                "{f}:{s}: replacement has {} characters; 1 to {LIMIT}",
                t.chars().count()
            ));
        }
        by_file
            .entry(f.to_string())
            .or_default()
            .push((s as usize - 1, t.to_string()));
    }
    let mut done = 0;
    for (f, mut edits) in by_file {
        let path = root.join(&f);
        let src = std::fs::read_to_string(&path).map_err(|e| format!("{f}: {e}"))?;
        let found = comments(&src);
        let mut lines: Vec<String> = src.lines().map(String::from).collect();
        edits.sort_by_key(|e| std::cmp::Reverse(e.0));
        for (start, text) in edits {
            let c = found
                .iter()
                .find(|c| c.start == start && c.kind != Kind::Block)
                .ok_or_else(|| format!("{f}:{}: no line comment starts here", start + 1))?;
            if c.has_doctest() {
                return Err(format!("{f}:{}: holds a doctest; edit it by hand", start + 1));
            }
            if c.trailing {
                let l = &lines[start];
                let cut: String = l.chars().take(c.col).collect();
                lines[start] = format!("{}{} {text}", cut.trim_end().to_string() + " ", c.kind.marker());
            } else {
                let indent: String = lines[start].chars().take_while(|ch| ch.is_whitespace()).collect();
                lines.splice(start..=c.end, render(c.kind, &indent, &text));
            }
            done += 1;
        }
        let mut out = lines.join("\n");
        if src.ends_with('\n') {
            out.push('\n');
        }
        std::fs::write(&path, out).map_err(|e| format!("{f}: {e}"))?;
    }
    println!("{done} comments replaced");
    Ok(())
}

/// What `cargo xtask` with no task, or one it doesn't know, prints.
const USAGE: &str = "usage: cargo xtask <task>
  build                  build svrngs and the group's page, from a fresh checkout
  dev                    run this checkout's svrngs over ~/.svrngs-dev, rebuilt on each save (`cargo dev`)
  dev --mine [off]       on a Mac, your login svrngs runs this build over your real groups; off undoes it
  test [base]            the quick tier: scripts/check.sh --touched
  check [args]           the whole gate: scripts/check.sh
  fmt                    lay out Rust and JavaScript as the gate wants
  lint                   the gate's lint and clippy steps
  workflows              each file in .github/workflows parses as YAML
  contract [--check]     make the app contract's Rust and JavaScript from contract/svrngs.yaml; --check: they are what it makes
  comments [dump <out.jsonl> | apply <in.jsonl>]";

/// A task, as `cargo xtask` is asked for it.
#[derive(Debug, PartialEq, Eq)]
enum Task {
    Comments,
    Dump(PathBuf),
    Apply(PathBuf),
    Build,
    Dev,
    Mine(bool),
    Test(Vec<String>),
    Check(Vec<String>),
    Fmt,
    Lint,
    Workflows,
    Contract(bool),
}

/// The task `args` name, or the usage.
fn parse(args: &[String]) -> Result<Task, String> {
    let rest = || args[1..].to_vec();
    Ok(match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["comments"] => Task::Comments,
        ["comments", "dump", out] => Task::Dump(out.into()),
        ["comments", "apply", input] => Task::Apply(input.into()),
        ["build"] => Task::Build,
        ["dev"] => Task::Dev,
        ["dev", "--mine"] => Task::Mine(true),
        ["dev", "--mine", "off"] => Task::Mine(false),
        ["test", ..] => Task::Test(rest()),
        ["check", ..] => Task::Check(rest()),
        ["fmt"] => Task::Fmt,
        ["lint"] => Task::Lint,
        ["workflows"] => Task::Workflows,
        ["contract"] => Task::Contract(false),
        ["contract", "--check"] => Task::Contract(true),
        _ => return Err(USAGE.into()),
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // cargo run sets it at run time: a binary another worktree built into a shared target names that tree, not this.
    let dir = std::env::var_os("CARGO_MANIFEST_DIR").map_or_else(|| env!("CARGO_MANIFEST_DIR").into(), PathBuf::from);
    let root = dir.join("..");
    let root = root.canonicalize().unwrap_or(root);
    let run = parse(&args).and_then(|task| match task {
        Task::Comments => check(&root),
        Task::Dump(out) => dump(&root, &out).map(|()| true),
        Task::Apply(input) => apply(&root, &input).map(|()| true),
        Task::Build => tasks::build(&root),
        Task::Dev => watch::dev(&root),
        Task::Mine(on) => dev::mine(&root, on),
        Task::Test(args) => tasks::test(&root, &args),
        Task::Check(args) => tasks::check(&root, &args),
        Task::Fmt => tasks::fmt(&root),
        Task::Lint => tasks::lint(&root),
        Task::Workflows => tasks::workflows(&root),
        Task::Contract(check) => contract::contract(&root, check),
    });
    match run {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lens(src: &str) -> Vec<(Kind, usize, usize)> {
        comments(src).iter().map(|c| (c.kind, c.start, c.len())).collect()
    }

    #[test]
    fn a_run_of_one_kind_is_one_comment_and_a_blank_or_code_line_ends_it() {
        let src = "/// a\n/// b\n\n/// c\nfn f() {}\n// d\n//! e\n";
        assert_eq!(
            lens(src),
            vec![
                (Kind::Outer, 0, 3),
                (Kind::Outer, 3, 1),
                (Kind::Line, 5, 1),
                (Kind::Inner, 6, 1)
            ]
        );
    }

    #[test]
    fn slashes_in_strings_chars_and_raw_strings_are_code() {
        let src = "let u = \"http://x\"; let r = r#\"a // b\"#; let c = '/'; let q = '\\''; fn f<'a>() {} // real\n";
        assert_eq!(lens(src), vec![(Kind::Line, 0, 4)]);
        assert!(comments(src)[0].trailing);
    }

    #[test]
    fn a_trailing_comment_stands_alone() {
        let src = "let a = 1; // one\n// two\n";
        assert_eq!(lens(src), vec![(Kind::Line, 0, 3), (Kind::Line, 1, 3)]);
    }

    #[test]
    fn a_doctest_and_a_provenance_line_are_not_counted_as_prose() {
        let src = "// ported from commonwealth-ai a/b.rs@123\n// next\n/// x\n/// ```\n/// let long = 1;\n/// ```\n";
        let found = comments(src);
        assert_eq!(found.len(), 3);
        let spdx = comments(&format!(
            "// SPDX-License-Identifier: AGPL-3.0-or-later\n// `f`: ported from x/{}@1\n// y\n",
            "p".repeat(200)
        ));
        assert_eq!(spdx.iter().map(Comment::len).collect::<Vec<_>>(), vec![0, 0, 1]);
        assert_eq!(found[1].lines, vec!["next"]);
        assert_eq!(found[2].prose(), "x");
        let text = &comments("/// x\n/// ```text\n/// a diagram\n/// ```\n")[0];
        assert_eq!(text.prose(), "x a diagram");
        assert!(!text.has_doctest() && found[2].has_doctest());
    }

    #[test]
    fn a_block_comment_nests_and_is_one_comment() {
        let src = "/* a /* b */ c\n * d */ fn f() {}\n";
        assert_eq!(comments(src).len(), 1);
        assert_eq!(comments(src)[0].end, 1);
    }

    #[test]
    fn a_long_comment_is_over_and_a_short_one_is_not() {
        let long = format!("// {}\n", "x".repeat(LIMIT + 1));
        assert!(comments(&long)[0].len() > LIMIT);
        assert!(comments("// short\n")[0].len() <= LIMIT);
    }

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn each_task_parses_and_anything_else_is_the_usage() {
        assert_eq!(parse(&args("dev")), Ok(Task::Dev));
        assert_eq!(parse(&args("dev --mine")), Ok(Task::Mine(true)));
        assert_eq!(parse(&args("dev --mine off")), Ok(Task::Mine(false)));
        assert_eq!(parse(&args("build")), Ok(Task::Build));
        assert_eq!(parse(&args("test")), Ok(Task::Test(vec![])));
        assert_eq!(parse(&args("test origin/main")), Ok(Task::Test(args("origin/main"))));
        assert_eq!(parse(&args("check --fast")), Ok(Task::Check(args("--fast"))));
        assert_eq!(parse(&args("fmt")), Ok(Task::Fmt));
        assert_eq!(parse(&args("lint")), Ok(Task::Lint));
        assert_eq!(parse(&args("workflows")), Ok(Task::Workflows));
        assert_eq!(parse(&args("contract --check")), Ok(Task::Contract(true)));
        assert_eq!(parse(&args("comments")), Ok(Task::Comments));
        assert_eq!(parse(&args("comments dump x")), Ok(Task::Dump("x".into())));
        for wrong in ["", "dev on", "dev --mine on", "build --release", "fmt --check", "nope"] {
            assert_eq!(parse(&args(wrong)), Err(USAGE.to_string()), "{wrong}");
        }
    }

    #[test]
    fn the_dev_data_folder_is_its_own_under_home_and_never_the_real_one() {
        let dir = watch::data_dir(Some("/home/sam".into())).unwrap();
        assert_eq!(dir, Path::new("/home/sam/.svrngs-dev"));
        assert_ne!(dir, Path::new("/home/sam/.svrngs"));
        assert!(!dir.starts_with("/home/sam/.svrngs/"));
        assert!(watch::data_dir(None).is_err());
        assert!(watch::data_dir(Some("".into())).is_err());
    }

    #[test]
    fn a_change_to_what_svrngs_is_built_from_is_watched_and_others_are_not() {
        for yes in [
            "crates/svrngs/src/cli.rs",
            "crates/svrngs-node/src/home/look.css",
            "apps/svrngs-keeper/src/kept.rs",
            "web/vendor/preact.js",
            "docs/brand/favicon.svg",
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
            ".cargo/config.toml",
        ] {
            assert!(watch::watched(yes), "{yes}");
        }
        for no in [
            "README.md",
            "docs/DESIGN.md",
            "scripts/check.sh",
            "xtask/src/main.rs",
            "target/debug/svrngs",
            "x/Cargo.toml",
        ] {
            assert!(!watch::watched(no), "{no}");
        }
    }

    #[test]
    fn a_change_is_a_file_edited_added_or_removed_said_in_one_line() {
        use std::time::{Duration, SystemTime};
        let at = |s| Some((SystemTime::UNIX_EPOCH + Duration::from_secs(s), 1));
        let was: watch::Seen = [("a".into(), at(1)), ("b".into(), at(1)), ("gone".into(), at(1))].into();
        let now: watch::Seen = [("a".into(), at(1)), ("b".into(), at(2)), ("new".into(), at(1))].into();
        assert_eq!(watch::changed(&was, &now), args("b gone new"));
        assert!(watch::changed(&now, &now).is_empty());
        let resized: watch::Seen = [("a".into(), Some((SystemTime::UNIX_EPOCH + Duration::from_secs(1), 2)))].into();
        assert_eq!(watch::changed(&[("a".into(), at(1))].into(), &resized), args("a"));
        assert_eq!(watch::said(&args("a b")), "a, b");
        assert_eq!(watch::said(&args("a b c d e")), "a, b, c and 2 more");
    }

    #[test]
    fn the_node_is_dialled_where_its_api_file_says() {
        let at = watch::address("http://127.0.0.1:58412\n");
        assert_eq!(at, Some(std::net::SocketAddr::from(([127, 0, 0, 1], 58412))));
        assert_eq!(watch::address("127.0.0.1:58412"), None);
        assert_eq!(watch::address(""), None);
    }

    #[test]
    fn the_node_restarts_only_for_a_build_other_than_the_one_it_runs() {
        use std::time::{Duration, SystemTime};
        let (one, two) = (SystemTime::UNIX_EPOCH, SystemTime::UNIX_EPOCH + Duration::from_secs(1));
        assert!(watch::fresh(None, Some(one)));
        assert!(watch::fresh(Some(one), Some(two)));
        assert!(!watch::fresh(Some(one), Some(one)));
        assert!(!watch::fresh(None, None));
    }

    #[test]
    fn render_wraps_at_the_rustfmt_width() {
        let text = "word ".repeat(40);
        for l in render(Kind::Outer, "    ", text.trim()) {
            assert!(l.chars().count() <= WIDTH, "{l}");
            assert!(l.starts_with("    /// "));
        }
    }
}
