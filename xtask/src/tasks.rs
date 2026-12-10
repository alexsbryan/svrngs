//! `cargo xtask build | test | check | fmt | lint | workflows`: each a step people run, under one name, from the checkout.

use std::path::Path;
use std::process::Command;

use crate::dev::{cargo, status};

/// `cmd` run in the checkout at `root`; whether it exited 0, its own output on this terminal.
fn ran(root: &Path, cmd: &mut Command) -> bool {
    match status(cmd.current_dir(root)) {
        Ok(()) => true,
        Err(why) => {
            eprintln!("xtask: {why}");
            false
        }
    }
}

/// scripts/check.sh with `args`, by bash, which it is written for, so it runs where bash is (Git Bash on Windows).
fn check_sh(root: &Path, args: &[String]) -> bool {
    ran(root, Command::new("bash").arg("scripts/check.sh").args(args))
}

/// A tool `npm ci --prefix web` installs, or why it isn't there.
fn web_tool(root: &Path, name: &str) -> Result<std::path::PathBuf, String> {
    let ext = if cfg!(windows) { ".cmd" } else { "" };
    let tool = root.join(format!("web/node_modules/.bin/{name}{ext}"));
    match tool.exists() {
        true => Ok(tool),
        false => Err(format!("{name} is not installed here: npm ci --prefix web")),
    }
}

/// The svrngs binary and the group's page, from a fresh checkout: cr-sqlite's source first where it is missing.
pub fn build(root: &Path) -> Result<bool, String> {
    let bundle = "vendor/cr-sqlite/core/rs/bundle_static/Cargo.toml";
    if root.join(bundle).exists() {
        println!("build: cr-sqlite's source is here ({bundle})");
    } else {
        println!(
            "build: cr-sqlite's source is not here yet, so it is fetched (CONTRIBUTING.md, \"Prepare a checkout\")"
        );
        let fetched = ran(root, Command::new("git").args(["submodule", "update", "--init"]))
            && ran(root, cargo().args(["fetch", "--manifest-path", bundle]));
        if !fetched {
            return Ok(false);
        }
    }
    println!("build: svrngs (cargo build -p svrngs)");
    if !ran(root, cargo().args(["build", "-p", "svrngs"])) {
        return Ok(false);
    }
    println!("build: the group's page (scripts/build-web.sh)");
    if !ran(root, Command::new("bash").arg("scripts/build-web.sh")) {
        return Ok(false);
    }
    let exe = format!("target/debug/svrngs{}", std::env::consts::EXE_SUFFIX);
    println!("build: done: {exe}, and the page in target/web/site; `cargo dev` runs it");
    Ok(true)
}

/// The quick tier: what a change since the upstream can reach (scripts/check.sh `--touched`), never the gate.
pub fn test(root: &Path, args: &[String]) -> Result<bool, String> {
    let args: Vec<String> = ["--touched".to_string()]
        .into_iter()
        .chain(args.iter().cloned())
        .collect();
    Ok(check_sh(root, &args))
}

/// The whole gate, scripts/check.sh, its arguments passed through: a change is done when it exits 0 (AGENTS.md).
pub fn check(root: &Path, args: &[String]) -> Result<bool, String> {
    Ok(check_sh(root, args))
}

/// Rust and JavaScript laid out as the gate's rustfmt and format steps want them.
pub fn fmt(root: &Path) -> Result<bool, String> {
    println!("fmt: Rust (cargo fmt --all)");
    let rust = ran(root, cargo().args(["fmt", "--all"]));
    let oxfmt = web_tool(root, "oxfmt")?;
    println!("fmt: JavaScript (oxfmt, as .oxfmtrc.json says)");
    let js = ran(root, Command::new(oxfmt).arg("**/*.{js,mjs,cjs}"));
    Ok(rust && js)
}

/// The gate's own lint and clippy steps, by name, so their flags stay check.sh's alone.
pub fn lint(root: &Path) -> Result<bool, String> {
    Ok(check_sh(root, &["--steps".into(), "lint\nclippy".into()]))
}

/// Each file in .github/workflows read as YAML: one that doesn't parse, GitHub fails on every push (windows-probe.yml, 89e524d59).
pub fn workflows(root: &Path) -> Result<bool, String> {
    let dir = root.join(".github/workflows");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| matches!(path.extension().and_then(|e| e.to_str()), Some("yml" | "yaml")))
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("no workflow in {}, so none was read", dir.display()));
    }
    let mut parsed = true;
    for file in &files {
        let name = file.strip_prefix(root).unwrap_or(file).display();
        let text = std::fs::read_to_string(file).map_err(|e| format!("{name}: {e}"))?;
        match serde_yaml::from_str::<serde_yaml::Value>(&text) {
            Ok(_) => println!("{name}: parses"),
            Err(e) => {
                parsed = false;
                println!("{name}: not YAML, so GitHub runs none of it: {e}");
            }
        }
    }
    Ok(parsed)
}
