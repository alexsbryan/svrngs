// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

/// What `check` says of an app of `files`, each finding as `file:line`
/// and what.
fn said(files: &[(&str, &str)]) -> Vec<(String, Refused)> {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    let found = check(dir.path()).expect("an index.html");
    (found.into_iter())
        .map(|(file, line, r)| (format!("{file}:{line}"), r))
        .collect()
}

/// What an assistant writes first is found by file and line (EXTENSION_POINT §5, §7 G3), in the approved words. Plant:
/// `inline` never set.
#[test]
fn what_an_assistant_writes_first_is_found_by_file_and_line() {
    let page = r#"<!doctype html>
<html>
<head>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Inter">
<link rel=stylesheet href=https://cdn.jsdelivr.net/npm/water.css>
<script src="https://unpkg.com/preact@10/dist/preact.min.js"></script>
<link
  rel="stylesheet"
  href="//cdn.example.org/site.css"
/>
<script type="module">
  document.title = 'hi';
</script>
</head>
<body><button onclick="sign()">Sign</button> <a href="javascript:go()">go</a></body>
</html>
"#;
    let font = Refused::Font("fonts.googleapis.com".into());
    assert_eq!(
        said(&[("index.html", page)]),
        [
            ("index.html:4".to_string(), font.clone()),
            (
                "index.html:5".to_string(),
                Refused::Style("cdn.jsdelivr.net".into())
            ),
            (
                "index.html:6".to_string(),
                Refused::Script("unpkg.com".into())
            ),
            (
                "index.html:7".to_string(),
                Refused::Style("cdn.example.org".into())
            ),
            ("index.html:11".to_string(), Refused::Inline),
            ("index.html:15".to_string(), Refused::Inline),
        ]
    );
    assert_eq!(
        font.words(),
        "This page asks fonts.googleapis.com for a font, and apps load only their own files. That way, opening an app tells nobody outside your group you were here. To fix it, save the .woff2 beside index.html and point @font-face at it."
    );
    assert_eq!(
        Refused::Script("unpkg.com".into()).words(),
        "This page asks unpkg.com for a script, and apps load only their own files. That way, opening an app tells nobody outside your group you were here. To fix it, save the script beside index.html and load it from there."
    );
    assert_eq!(
        Refused::Inline.words(),
        "This page has a script written inside it, and apps run scripts only from their own files. Move it to a .js file beside index.html."
    );
}

/// A page of its own files is told nothing. Plant: every `<script>` read as inline, and `index.html:3` is said.
#[test]
fn a_page_of_its_own_files_is_told_nothing() {
    let page = r#"<!doctype html><title>ok</title>
<link rel="stylesheet" href="./look.css?v=2">
<script type="module" src="index.js"></script>
<script type="application/json" id="data">{"a": 1}</script>
<style>body { font: 16px Own; }</style>
<p style="color: red"><img src="data:image/png;base64,AAAA" alt="">
<a href="https://example.org/">a link out is a navigation, not a load</a>
"#;
    let css = "@font-face { font-family: Own; src: url(own.woff2); }\nbody { background: url(bg.png); }\n";
    let js = "// import('https://example.org/x.js') is never run\nimport { x } from './x.js';\nconst r = await fetch('svrngs-reads');\nwindow.open('https://example.org/', '_blank');\n";
    let files = [("index.html", page), ("look.css", css), ("index.js", js)];
    assert_eq!(said(&files), []);
}

/// Style sheets and scripts beside the page are read too; no `index.html` is none, never nothing found. Plant: the
/// files beside it never read.
#[test]
fn the_style_sheets_and_scripts_beside_it_are_read_too() {
    let page = "<!doctype html>\n<style>@font-face { src: url(https://fonts.gstatic.com/s/inter.woff2) }</style>\n";
    let css = "body { margin: 0 }\n@import url(\"https://fonts.googleapis.com/css2?family=Inter\");\n@import 'https://cdn.example.org/a.css';\n";
    let js = "import { h } from 'https://esm.sh/preact';\nconst m = await import(\"https://cdn.example.org/m.js\");\n";
    assert_eq!(
        said(&[("index.html", page), ("look.css", css), ("app.mjs", js)]),
        [
            ("app.mjs:1".to_string(), Refused::Script("esm.sh".into())),
            (
                "app.mjs:2".to_string(),
                Refused::Script("cdn.example.org".into())
            ),
            (
                "index.html:2".to_string(),
                Refused::Font("fonts.gstatic.com".into())
            ),
            (
                "look.css:2".to_string(),
                Refused::Font("fonts.googleapis.com".into())
            ),
            (
                "look.css:3".to_string(),
                Refused::Style("cdn.example.org".into())
            ),
        ]
    );
    let none = tempfile::tempdir().unwrap();
    std::fs::write(none.path().join("app.js"), js).unwrap();
    assert_eq!(check(none.path()), None);
}

/// An image or data from another server is found too, by file and line (EXTENSION_POINT §5); a font's `url(…)` stays a
/// font. Plant: `fetched` never set.
#[test]
fn an_image_or_data_from_another_server_is_found_too() {
    let page = "<!doctype html>\n<link rel=icon href=https://cdn.example.org/i.png>\n<img src=\"https://pics.example.org/cat.jpg\" alt=\"\">\n<style>body { background: url(https://pics.example.org/bg.png) }</style>\n";
    let css = "h1 { background: url('https://pics.example.org/h.png'); }\n@font-face { src: url(https://fonts.gstatic.com/a.woff2); }\n";
    let js = "const r = await fetch('https://api.example.org/v1/weather');\nconst x = new XMLHttpRequest();\nx.open('GET', \"https://api.example.org/x\");\nconst w = new WebSocket('wss://live.example.org/socket');\nconst e = new EventSource(`https://news.example.org/feed`);\n";
    let image = |host: &str| Refused::Image(host.into());
    let data = |host: &str| Refused::Data(host.into());
    assert_eq!(
        said(&[("index.html", page), ("look.css", css), ("app.js", js)]),
        [
            ("app.js:1".to_string(), data("api.example.org")),
            ("app.js:3".to_string(), data("api.example.org")),
            ("app.js:4".to_string(), data("live.example.org")),
            ("app.js:5".to_string(), data("news.example.org")),
            ("index.html:2".to_string(), image("cdn.example.org")),
            ("index.html:3".to_string(), image("pics.example.org")),
            ("index.html:4".to_string(), image("pics.example.org")),
            ("look.css:1".to_string(), image("pics.example.org")),
            (
                "look.css:2".to_string(),
                Refused::Font("fonts.gstatic.com".into())
            ),
        ]
    );
    assert_eq!(
        image("pics.example.org").words(),
        "This page asks pics.example.org for an image, and apps load only their own files. That way, opening an app tells nobody outside your group you were here. To fix it, save the image beside index.html and point to it there."
    );
    assert_eq!(
        data("api.example.org").words(),
        "This page asks api.example.org for data, and apps load only their own files. That way, opening an app tells nobody outside your group you were here. To fix it, have a friend lend that service to your group, name its program in reads.txt beside index.html, and ask it through its lend: `svrngs guide` shows how."
    );
}

/// A file the page loads that isn't there is said by file and line with its fix (docs/guide/build.md). Plant: `missing`
/// never chained; the page passed.
#[test]
fn a_file_the_page_loads_that_isn_t_there_is_said() {
    let page = r#"<!doctype html><title>Board</title>
<link rel="stylesheet" href="./Style.css?v=2">
<script type="module" src="index.js"></script>
<img src="data:image/png;base64,AAAA" alt="" data-src="gone.png">
<a href="notes.html">a link is a navigation, not a load</a>
"#;
    let missing = |f: &str| Refused::Missing(f.into());
    assert_eq!(
        said(&[("index.html", page)]),
        [
            ("index.html:2".to_string(), missing("Style.css")),
            ("index.html:3".to_string(), missing("index.js")),
        ]
    );
    let words = missing("index.js").words();
    assert!(words.contains("Save index.js beside index.html"), "{words}");
    let saved = [
        ("index.html", page),
        ("Style.css", "body {}\n"),
        ("index.js", "\n"),
    ];
    assert_eq!(said(&saved), []);
}

/// What comes beside a listed app (look.css) counts as there, never for another page. Plant: `brings` without the pack.
#[test]
fn what_the_shelf_brings_beside_its_app_counts_as_there() {
    let money = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/expenses");
    assert!(!money.join("kit.js").exists());
    assert_eq!(check(&money).unwrap(), []);
    let dir = tempfile::tempdir().unwrap();
    let house = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/house-rules");
    for f in ["index.html", "index.js", "house.js"] {
        std::fs::copy(house.join(f), dir.path().join(f)).unwrap();
    }
    assert!(!dir.path().join("look.css").exists());
    assert_eq!(check(dir.path()).unwrap(), []);
    let page = std::fs::read_to_string(dir.path().join("index.html")).unwrap();
    std::fs::write(
        dir.path().join("index.html"),
        page.replace("<title>", "<title>Mine "),
    )
    .unwrap();
    let found = check(dir.path()).unwrap();
    assert!(
        found
            .iter()
            .any(|(_, _, r)| *r == Refused::Missing("look.css".into())),
        "{found:?}"
    );
}
