// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a folder app's page asks that the policy refuses, read before anyone opens it (EXTENSION_POINT §7, G3): the
//! browser blanks the page silently.

use std::path::Path;

/// What the policy refuses, a closed set (AGENTS 9), each said one way.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Refused {
    /// A font from another server, by its host.
    Font(String),
    /// A script from another server, by its host.
    Script(String),
    /// A style sheet from another server, by its host.
    Style(String),
    /// An image from another server, by its host: an `<img>` or an icon
    /// `<link>`, or a style's `url(…)` that names no font
    /// (`img-src 'self' data:`).
    Image(String),
    /// Data from another server, by host: `fetch`, `XMLHttpRequest`, `WebSocket` or `EventSource` at an address written
    /// on that line (`connect-src 'self'`).
    Data(String),
    /// A script written inside the page: a `<script>` with no `src`, a
    /// handler such as `onclick=`, or a `javascript:` address.
    Inline,
    /// A file of the app's own the page loads that isn't in its folder, by
    /// the name the page gives it.
    Missing(String),
}

impl Refused {
    /// What it is, why, and what to change, for a person and an agent alike.
    pub fn words(&self) -> String {
        let (host, what, fix) = match self {
            Refused::Inline => return "This page has a script written inside it, and apps run scripts only from their own files. Move it to a .js file beside index.html.".into(),
            Refused::Missing(file) => return format!("This page loads {file}, and the app's folder has no {file}, so the page would be blank or broken. Save {file} beside index.html, or point the page at the file you meant."),
            Refused::Font(host) => (host, "a font", "save the .woff2 beside index.html and point @font-face at it"),
            Refused::Script(host) => (host, "a script", "save the script beside index.html and load it from there"),
            Refused::Style(host) => (host, "a style sheet", "save the style sheet beside index.html and load it from there"),
            Refused::Image(host) => (host, "an image", "save the image beside index.html and point to it there"),
            Refused::Data(host) => (host, "data", "have a friend lend that service to your group, name its program in reads.txt beside index.html, and ask it through its lend: `svrngs guide` shows how"),
        };
        format!("This page asks {host} for {what}, and apps load only their own files. That way, opening an app tells nobody outside your group you were here. To fix it, {fix}.")
    }
}

/// One thing the policy refuses: the file it is in, its line from 1, what.
pub type Finding = (String, usize, Refused);

/// What the policy will refuse in the app at `dir`, by file and line; none without an `index.html`. Not judged: `eval`
/// and what a script asks as it runs.
pub fn check(dir: &Path) -> Option<Vec<Finding>> {
    let page = std::fs::read_to_string(dir.join("index.html")).ok()?;
    // Names, schemes and hosts are any case; a file name is no matter here.
    let low = page.to_ascii_lowercase();
    let mut found = Vec::new();
    for (start, _) in low.match_indices('<') {
        let end = low[start..].find('>').map_or(low.len(), |e| start + e);
        let (tag, line) = (&low[start + 1..end], low[..start].matches('\n').count() + 1);
        let body = &low[(end + 1).min(low.len())..];
        let body = &body[..body.find("</").unwrap_or(0)];
        let script = tag.starts_with("script");
        let sheet = tag.starts_with("link") && tag.contains("stylesheet");
        let img = tag.starts_with("img") || tag.starts_with("link") && tag.contains("icon");
        let on = |a: &str| a.starts_with("on") && a.contains('=');
        let handler = tag.split_ascii_whitespace().any(on) || tag.contains("javascript:");
        // A `<script>` with a `src` loads that; one of JSON is data, not run.
        let elsewhere = tag.contains("src=") || tag.contains("json");
        let inline = script && !elsewhere && !body.trim().is_empty();
        let asked = away(tag, script, img).filter(|_| script || sheet || img);
        let inline = (inline || handler).then_some(Refused::Inline);
        // A file of its own it loads, named as the page names it, that isn't
        // there, and that the shelf doesn't bring beside it as it places it.
        let own = named(tag, &page[start + 1..end]).filter(|_| script || sheet || img);
        let missing = own
            .filter(|f| !dir.join(f).is_file() && !super::carried::brings(dir, &page, f))
            .map(|f| Refused::Missing(f.into()));
        let styled = asks(body, line, false).filter(|_| tag.starts_with("style"));
        let said = (asked.into_iter().chain(inline).chain(missing))
            .map(|r| (line, r))
            .chain(styled);
        found.extend(said.map(|(n, r)| ("index.html".to_string(), n, r)));
    }
    let beside = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path());
    let ours = |e: &std::ffi::OsStr| e == "css" || e == "js" || e == "mjs";
    for path in beside.filter(|p| p.extension().is_some_and(ours)) {
        let css = path.extension().is_some_and(|e| e == "css");
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let read = std::fs::read_to_string(&path);
        tracing::debug!(target: "folder", %file, read = read.is_ok(), "check: a style sheet or script beside the page, read, or not");
        let text = read.unwrap_or_default();
        found.extend(asks(&text, 1, !css).map(|(n, r)| (file.to_string(), n, r)));
    }
    found.sort();
    found.dedup();
    tracing::debug!(target: "folder", dir = %dir.display(), found = found.len(), "check: what the policy will refuse in the app's page and the styles and scripts beside it");
    Some(found)
}

/// The own-folder file `tag`'s `src=` or `href=` names, read from the raw tag since names keep case; none for a scheme
/// or host address, or no attribute.
fn named<'t>(tag: &str, raw: &'t str) -> Option<&'t str> {
    let attr = |a| {
        tag.match_indices(a)
            .find(|(i, _)| tag[..*i].ends_with(char::is_whitespace))
    };
    let (at, _) = attr("src=").or_else(|| attr("href="))?;
    let value = raw[at..].split_once('=')?.1.trim_start_matches(['"', '\'']);
    let value = value.split(['"', '\'', ' ', '>', '?', '#', '\n']).next()?;
    let own = !value.is_empty() && !value.contains(':') && !value.starts_with("//");
    own.then(|| value.trim_start_matches("./").trim_start_matches('/'))
}

/// Where an address's host ends.
const ENDS: [char; 7] = ['/', '?', '#', '"', '\'', ')', '>'];
/// What a font's address names.
const FONTS: [&str; 4] = ["font", ".woff", ".ttf", ".otf"];

/// What loading the first address in `text` is refused as, when another server's: data, script, font, image or style
/// sheet, in that order of checks.
fn away(text: &str, script: bool, fetched: bool) -> Option<Refused> {
    let host = text[text.find("//")? + 2..].split(ENDS).next()?.trim();
    let font = FONTS.iter().any(|f| text.contains(f));
    let host =
        Some(host.to_string()).filter(|h| !h.is_empty() && !h.contains(char::is_whitespace))?;
    Some(match (script, font, fetched) {
        (true, _, true) => Refused::Data(host),
        (true, _, false) => Refused::Script(host),
        (false, true, _) => Refused::Font(host),
        (false, false, true) => Refused::Image(host),
        (false, false, false) => Refused::Style(host),
    })
}

/// What a script asks another server for data with, the address on the same line; `.open(` but not `window.open(`,
/// which loads nothing into this page.
const CALLS: &str = "fetch( XMLHttpRequest .open( WebSocket( EventSource(";

/// Each thing a style sheet or script asks of another server, by line: imports, `url(…)` fonts and images, [`CALLS`].
/// Runtime-built addresses unjudged.
fn asks(text: &str, first: usize, script: bool) -> impl Iterator<Item = (usize, Refused)> + '_ {
    text.lines().zip(first..).filter_map(move |(line, at)| {
        let code = line.trim_start();
        let import =
            code.starts_with("import") || code.contains("import(") || code.contains("@import");
        let url = !script && code.contains("url(");
        let called = CALLS.split(' ').any(|c| code.contains(c)) && !code.contains("window.open");
        let data = script && called;
        let asked = away(code, script, (url || data) && !import).filter(|_| import || url || data);
        Some((at, asked.filter(|_| !code.starts_with("//"))?))
    })
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
