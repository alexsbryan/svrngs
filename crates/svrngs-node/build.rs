// SPDX-License-Identifier: AGPL-3.0-or-later
//! Embeds the shelf (each app src/shelf.txt lists) and the programs' terms, so svrngs's own code names no app
//! (scripts/vocab_check.py).

use std::path::{Path, PathBuf};

fn main() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let listed = std::fs::read_to_string(here.join("src/shelf.txt")).expect("shelf.txt is read");
    println!("cargo::rerun-if-changed=src/shelf.txt");
    // A file include_str! reads rustc watches itself, so this script reruns
    // only when the list changes.
    let file = |at: &Path, f: &str| format!("({f:?}, include_str!({:?}))", at.join(f));
    let look = file(&here.join("src/home"), "look.css");
    let kit = file(&here.join("../../apps/kit"), "kit.js");
    let mut shelf = String::from("&[");
    let lines = listed
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty());
    for fields in lines.map(|l| l.split('\t').collect::<Vec<_>>()) {
        let [name, app, beside]: [&str; 3] = fields.try_into().expect("three shelf fields");
        let (app, beside) = (here.join("../../apps").join(app), beside.split(' '));
        let files = Vec::from_iter(["index.html", "index.js"].into_iter().chain(beside));
        let files: Vec<_> = files.into_iter().map(|f| file(&app, f)).collect();
        shelf += &format!("({name:?}, &[{}, {look}, {kit}]),", files.join(", "));
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    std::fs::write(out.join("shelf.rs"), shelf + "]").expect("the shelf is written");

    // By name, never filesystem order. A file holding another program's row is refused: a row answers by its word, so
    // it would silently be those terms.
    println!("cargo::rerun-if-changed=src/programs");
    let listed = std::fs::read_dir(here.join("src/programs")).expect("src/programs is read");
    let paths: std::collections::BTreeSet<_> = listed.map(|e| e.expect("a file").path()).collect();
    let mut programs = String::from("&[");
    for path in paths {
        let word = path.file_stem().and_then(|s| s.to_str()).expect("a name");
        let text = std::fs::read_to_string(&path).expect("a program's file is read");
        let own = |line: &str| {
            let row = line.split('#').next().unwrap_or("").trim();
            row.is_empty() || row.split_whitespace().nth(1) == Some(word)
        };
        assert!(text.lines().all(own), "{path:?}: a row of another program");
        programs += &format!("({word:?}, include_str!({path:?})),");
    }
    std::fs::write(out.join("programs.rs"), programs + "]").expect("programs are written");

    // update.rs's `BUILT` floor: the later of SOURCE_DATE_EPOCH and HEAD's git time; neither known stops the build.
    // Only SOURCE_DATE_EPOCH reruns this.
    println!("cargo::rerun-if-env-changed=SOURCE_DATE_EPOCH");
    let mut ask = std::process::Command::new("git");
    let said = ask.args(["log", "-1", "--format=%ct"]).output().ok();
    let said = said.filter(|said| said.status.success());
    let git = said.and_then(|said| String::from_utf8(said.stdout).ok());
    let times = [std::env::var("SOURCE_DATE_EPOCH").ok(), git];
    let time = |t: &String| t.trim().parse().expect("SOURCE_DATE_EPOCH is seconds");
    let built: Option<u32> = times.iter().flatten().map(time).max();
    let built = built.expect("svrngs builds in its git checkout, or with SOURCE_DATE_EPOCH saying when its commit was made");
    std::fs::write(out.join("built.rs"), built.to_string()).expect("the floor is written");
}
