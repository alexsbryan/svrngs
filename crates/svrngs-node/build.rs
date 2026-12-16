// SPDX-License-Identifier: AGPL-3.0-or-later
//! Embeds the shelf (src/shelf.txt) and the programs' terms, and says where House rules is, so svrngs's own code
//! names no app (scripts/vocab_check.py).

use std::path::{Path, PathBuf};

fn main() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let listed = std::fs::read_to_string(here.join("src/shelf.txt")).expect("shelf.txt is read");
    println!("cargo::rerun-if-changed=src/shelf.txt");
    // A file include_str! reads rustc watches itself, so this script reruns
    // only when the list changes.
    let file = |at: &Path, f: &str| format!("({f:?}, include_str!({:?}))", at.join(f));
    let kit = file(&here.join("../../apps/kit"), "kit.js");
    let mut shelf = String::from("&[");
    let mut rules = None;
    let lines = listed
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty());
    for fields in lines.map(|l| l.split('\t').collect::<Vec<_>>()) {
        let [name, app, beside]: [&str; 3] = fields.try_into().expect("three shelf fields");
        rules = rules.or((name == "House-rules").then(|| (name.to_string(), app.to_string())));
        let (app, beside) = (here.join("../../apps").join(app), beside.split(' '));
        let files = Vec::from_iter(["index.html", "index.js"].into_iter().chain(beside));
        let files: Vec<_> = files.into_iter().map(|f| file(&app, f)).collect();
        shelf += &format!("({name:?}, &[{}, {kit}]),", files.join(", "));
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    std::fs::write(out.join("shelf.rs"), shelf + "]").expect("the shelf is written");
    // House rules by its shelf line: the `app` its entries carry is its folder, the record's part that decides (door/house.rs).
    let (kind, rules) = rules.expect("the shelf holds House rules");
    println!("cargo::rustc-env=SVRNGS_HOUSE_RULES_APP={rules}");
    // Its kind in a group's folder, which names its page there (lend.rs `Lend::carried`).
    println!("cargo::rustc-env=SVRNGS_HOUSE_RULES_KIND={kind}");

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

    // The page's modules, each folder's .js, embedded in a release; a debug build embeds and watches none, so an edit
    // rebuilds nothing (home.rs `module`).
    let release = std::env::var_os("CARGO_CFG_DEBUG_ASSERTIONS").is_none();
    let (mut folders, mut modules) = (String::from("&["), String::from("&["));
    // Relative: a debug build joins it to its own manifest dir, as a container's checkout and the host's differ.
    for (at, place) in [
        ("page", "src/home/page"),
        ("ui", "src/home/ui"),
        ("vendor", "../../web/vendor"),
    ] {
        folders += &format!("({at:?}, {place:?}),");
        let dir = here.join(place);
        let listed = std::fs::read_dir(&dir)
            .expect("a module folder is read")
            .map(|e| e.expect("a file").file_name());
        let names: std::collections::BTreeSet<_> = listed.filter(|_| release).collect();
        release.then(|| println!("cargo::rerun-if-changed={}", dir.display()));
        for name in names
            .iter()
            .filter_map(|n| n.to_str())
            .filter(|n| n.ends_with(".js"))
        {
            modules += &format!("(({at:?}, {name:?}), include_str!({:?})),", dir.join(name));
        }
    }
    let both = format!("({folders}], {modules}])");
    std::fs::write(out.join("modules.rs"), both).expect("the modules are written");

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
