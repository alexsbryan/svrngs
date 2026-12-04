// SPDX-License-Identifier: AGPL-3.0-or-later
//! The laws of a tile (door/tile.rs): look.css's colors are the set's
//! rule's, and a text says each key once, whole, or drops it.

use super::*;

#[path = "../../../tests/common/timing.rs"]
mod timing;

/// Each color look.css draws a tile in, by name and sRGB, in the order of
/// their hue: the set the rule ([`offered`]) takes, one spelling each.
const COLORS: [(&str, u32); 71] = [
    ("indianred", 0xcd5c5c),
    ("lightcoral", 0xf08080),
    ("rosybrown", 0xbc8f8f),
    ("salmon", 0xfa8072),
    ("darksalmon", 0xe9967a),
    ("coral", 0xff7f50),
    ("lightsalmon", 0xffa07a),
    ("chocolate", 0xd2691e),
    ("peachpuff", 0xffdab9),
    ("sandybrown", 0xf4a460),
    ("peru", 0xcd853f),
    ("bisque", 0xffe4c4),
    ("darkorange", 0xff8c00),
    ("antiquewhite", 0xfaebd7),
    ("burlywood", 0xdeb887),
    ("tan", 0xd2b48c),
    ("blanchedalmond", 0xffebcd),
    ("navajowhite", 0xffdead),
    ("papayawhip", 0xffefd5),
    ("moccasin", 0xffe4b5),
    ("orange", 0xffa500),
    ("wheat", 0xf5deb3),
    ("olivedrab", 0x6b8e23),
    ("yellowgreen", 0x9acd32),
    ("greenyellow", 0xadff2f),
    ("chartreuse", 0x7fff00),
    ("lawngreen", 0x7cfc00),
    ("forestgreen", 0x228b22),
    ("darkseagreen", 0x8fbc8f),
    ("lightgreen", 0x90ee90),
    ("lime", 0x00ff00),
    ("limegreen", 0x32cd32),
    ("palegreen", 0x98fb98),
    ("seagreen", 0x2e8b57),
    ("mediumseagreen", 0x3cb371),
    ("springgreen", 0x00ff7f),
    ("mediumspringgreen", 0x00fa9a),
    ("aquamarine", 0x7fffd4),
    ("mediumaquamarine", 0x66cdaa),
    ("turquoise", 0x40e0d0),
    ("lightseagreen", 0x20b2aa),
    ("mediumturquoise", 0x48d1cc),
    ("cyan", 0x00ffff),
    ("darkcyan", 0x008b8b),
    ("lightcyan", 0xe0ffff),
    ("paleturquoise", 0xafeeee),
    ("darkturquoise", 0x00ced1),
    ("cadetblue", 0x5f9ea0),
    ("powderblue", 0xb0e0e6),
    ("deepskyblue", 0x00bfff),
    ("lightblue", 0xadd8e6),
    ("skyblue", 0x87ceeb),
    ("lightskyblue", 0x87cefa),
    ("steelblue", 0x4682b4),
    ("slategray", 0x708090),
    ("dodgerblue", 0x1e90ff),
    ("lightslategray", 0x778899),
    ("lightsteelblue", 0xb0c4de),
    ("cornflowerblue", 0x6495ed),
    ("mediumslateblue", 0x7b68ee),
    ("mediumpurple", 0x9370db),
    ("mediumorchid", 0xba55d3),
    ("magenta", 0xff00ff),
    ("plum", 0xdda0dd),
    ("violet", 0xee82ee),
    ("orchid", 0xda70d6),
    ("deeppink", 0xff1493),
    ("hotpink", 0xff69b4),
    ("palevioletred", 0xdb7093),
    ("pink", 0xffc0cb),
    ("lightpink", 0xffb6c1),
];

/// CSS's named colors the set leaves out, each its sRGB: with [`COLORS`],
/// every name CSS knows, one spelling each (`-gray`, never `-grey`).
const LEFT_OUT: [(&str, u32); 70] = [
    ("aliceblue", 0xf0f8ff),
    ("aqua", 0x00ffff),
    ("azure", 0xf0ffff),
    ("beige", 0xf5f5dc),
    ("black", 0x000000),
    ("blue", 0x0000ff),
    ("blueviolet", 0x8a2be2),
    ("brown", 0xa52a2a),
    ("cornsilk", 0xfff8dc),
    ("crimson", 0xdc143c),
    ("darkblue", 0x00008b),
    ("darkgoldenrod", 0xb8860b),
    ("darkgray", 0xa9a9a9),
    ("darkgreen", 0x006400),
    ("darkkhaki", 0xbdb76b),
    ("darkmagenta", 0x8b008b),
    ("darkolivegreen", 0x556b2f),
    ("darkorchid", 0x9932cc),
    ("darkred", 0x8b0000),
    ("darkslateblue", 0x483d8b),
    ("darkslategray", 0x2f4f4f),
    ("darkviolet", 0x9400d3),
    ("dimgray", 0x696969),
    ("firebrick", 0xb22222),
    ("floralwhite", 0xfffaf0),
    ("fuchsia", 0xff00ff),
    ("gainsboro", 0xdcdcdc),
    ("ghostwhite", 0xf8f8ff),
    ("gold", 0xffd700),
    ("goldenrod", 0xdaa520),
    ("gray", 0x808080),
    ("green", 0x008000),
    ("honeydew", 0xf0fff0),
    ("indigo", 0x4b0082),
    ("ivory", 0xfffff0),
    ("khaki", 0xf0e68c),
    ("lavender", 0xe6e6fa),
    ("lavenderblush", 0xfff0f5),
    ("lemonchiffon", 0xfffacd),
    ("lightgoldenrodyellow", 0xfafad2),
    ("lightgray", 0xd3d3d3),
    ("lightyellow", 0xffffe0),
    ("linen", 0xfaf0e6),
    ("maroon", 0x800000),
    ("mediumblue", 0x0000cd),
    ("mediumvioletred", 0xc71585),
    ("midnightblue", 0x191970),
    ("mintcream", 0xf5fffa),
    ("mistyrose", 0xffe4e1),
    ("navy", 0x000080),
    ("oldlace", 0xfdf5e6),
    ("olive", 0x808000),
    ("orangered", 0xff4500),
    ("palegoldenrod", 0xeee8aa),
    ("purple", 0x800080),
    ("rebeccapurple", 0x663399),
    ("red", 0xff0000),
    ("royalblue", 0x4169e1),
    ("saddlebrown", 0x8b4513),
    ("seashell", 0xfff5ee),
    ("sienna", 0xa0522d),
    ("silver", 0xc0c0c0),
    ("slateblue", 0x6a5acd),
    ("snow", 0xfffafa),
    ("teal", 0x008080),
    ("thistle", 0xd8bfd8),
    ("tomato", 0xff6347),
    ("white", 0xffffff),
    ("whitesmoke", 0xf5f5f5),
    ("yellow", 0xffff00),
];

/// Names CSS gives a color the set holds by another name.
const ALIASES: [(&str, &str); 2] = [("aqua", "cyan"), ("fuchsia", "magenta")];

/// WCAG 2's relative luminance of `rgb`.
fn luminance(rgb: u32) -> f64 {
    let linear = |at: u32| {
        let c = f64::from((rgb >> at) & 0xff) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
}

/// `rgb`'s HSL: its hue in degrees, its saturation and its lightness, as
/// Python's `colorsys.rgb_to_hls` reads them.
fn hsl(rgb: u32) -> (f64, f64, f64) {
    let [r, g, b] = [16, 8, 0].map(|at| f64::from((rgb >> at) & 0xff) / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let light = (most + least) / 2.0;
    if most == least {
        return (0.0, 0.0, light);
    }
    let span = most - least;
    let sat = if light <= 0.5 {
        span / (most + least)
    } else {
        span / (2.0 - most - least)
    };
    let sixths = match () {
        _ if most == r => (g - b) / span,
        _ if most == g => 2.0 + (b - r) / span,
        _ => 4.0 + (r - g) / span,
    };
    ((sixths * 60.0).rem_euclid(360.0), sat, light)
}

/// The rule (canon can-914cfff6861b): CSS's named colors on which black
/// text reads at 4.5 to 1 or more (WCAG 2), so a cell it filled would read
/// too; none of svrngs's own nor beside them (`yellow`, a button to press
/// and the doorbell; `tomato`, what went wrong; `red`, `orangered`); no
/// yellow, a hue of 40° to 75° at a saturation over 0.3, as goldenrod sat
/// too near the doorbell; and none near white or gray, a chroma under
/// 0.12, which reads as no color.
fn offered(name: &str, rgb: u32) -> bool {
    let ratio = (luminance(rgb) + 0.05) / 0.05;
    let (hue, sat, light) = hsl(rgb);
    let own = ["yellow", "tomato", "red", "orangered"].contains(&name);
    let yellow = (40.0..=75.0).contains(&hue) && sat > 0.3;
    let gray = sat * (1.0 - (2.0 * light - 1.0).abs()) < 0.12;
    ratio >= 4.5 && !own && !yellow && !gray
}

/// **look.css draws the rule's colors, no more and no less** (look.css,
/// a tile's rules; tile.rs `color`): one `[data-tile="<name>"] { --tile:
/// <name>; }` for each color the rule takes, in the order of their hue,
/// and none other names a tile, so a page never draws a color the rule
/// left out; each CSS name left out is one the rule refuses or another
/// name of one it holds; and the two are every name CSS knows, once.
/// Planted, watched failing: a rule for `yellow` added to look.css.
#[test]
fn look_css_draws_the_rule_s_colors_no_more_and_no_less() {
    let rule = |line: &'static str| {
        let (name, drawn) = line
            .strip_prefix("[data-tile=\"")?
            .split_once("\"] { --tile: ")?;
        Some((name, drawn.strip_suffix("; }")?))
    };
    let drawn: Vec<_> = LOOK.lines().filter_map(rule).collect();
    let set: Vec<_> = COLORS.iter().map(|&(name, _)| (name, name)).collect();
    assert_eq!(drawn, set, "a rule each, in the set's order");
    assert_eq!(
        LOOK.matches("[data-tile=").count(),
        COLORS.len(),
        "none names a tile another way"
    );
    for (name, rgb) in COLORS {
        assert!(offered(name, rgb), "{name} is drawn, against the rule");
    }
    for (name, rgb) in LEFT_OUT {
        match ALIASES.iter().find(|(alias, _)| *alias == name) {
            Some((_, of)) => {
                let held = COLORS
                    .iter()
                    .find(|(color, _)| color == of)
                    .map(|(_, rgb)| *rgb);
                assert_eq!(
                    held,
                    Some(rgb),
                    "{name} is another name of {of}, which the set holds"
                );
            }
            None => assert!(
                !offered(name, rgb),
                "{name} is left out, but the rule takes it"
            ),
        }
    }
    let names: std::collections::BTreeSet<_> = COLORS
        .iter()
        .chain(&LEFT_OUT)
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(names.len(), 141, "CSS's named colors, one spelling each");
    assert!(
        names.iter().all(|name| !name.contains("grey")),
        "the -gray spellings"
    );
    let hues = COLORS.map(|(_, rgb)| hsl(rgb).0.round());
    assert!(hues.is_sorted(), "in the order of their hue: {hues:?}");
}

/// What `text` makes, as the wire carries it.
fn made(text: &str) -> serde_json::Value {
    serde_json::to_value(read(text.as_bytes())).unwrap()
}

/// **A text says each key once, whole, or drops it** (tile.rs `read`,
/// `of`): a comment, a blank line and a key it doesn't know are
/// passed over, so the keys it knows are read; a color in any case, CRLF,
/// spaces and a tab are read, `colour` as `color`, and a byte-order mark
/// before the first key passed over; and a color look.css draws no rule
/// for, a line past 40 characters, a title past 32, one holding a mark
/// that hides text (borrow.rs `hides`), an empty value and a key said
/// twice are each dropped, whole, never cut to fit, the rest kept. A text
/// past 1 KiB, or not UTF-8, is none. Planted, each watched failing:
/// `color` taking any name of letters, look.css unread; a line of 41; a
/// title of 33; `words` without `hides`; the mark kept; `colour` a key it
/// doesn't know; a key it doesn't know refusing the whole text; the first
/// of a key said twice kept.
#[test]
fn a_text_says_each_key_once_whole_or_drops_it() {
    let full = "# how its cell looks\ncolor papayawhip\nline now playing: Stereolab, Dots and Loops\ntitle record shop\n";
    let worn = serde_json::json!({ "color": "papayawhip", "line": "now playing: Stereolab, Dots and Loops", "title": "record shop" });
    assert_eq!(made(full), worn);
    let loose =
        "\r\n  color\tPapayaWhip  \r\nfont comic sans\r\n\r\nline   hi there  \r\n#color plum\n";
    assert_eq!(
        made(loose),
        serde_json::json!({ "color": "papayawhip", "line": "hi there" })
    );
    assert_eq!(made("colour plum"), serde_json::json!({ "color": "plum" }));
    assert_eq!(
        made("\u{feff}color plum\ntitle shop"),
        serde_json::json!({ "color": "plum", "title": "shop" })
    );
    let (forty, two_and_thirty) = ("é".repeat(40), "é".repeat(32));
    let fits = format!("line {forty}\ntitle {two_and_thirty}");
    assert_eq!(
        made(&fits),
        serde_json::json!({ "line": forty, "title": two_and_thirty })
    );
    let (long, longer) = (format!("line {forty}é"), format!("title {two_and_thirty}é"));
    let (line, color) = (("line kept", "line"), ("color plum", "color"));
    for (dropped, (kept, key)) in [
        ("color aqua", line),
        ("color yellow", line),
        ("color #ff0000", line),
        ("color plum; background: url(x)", line),
        ("color plum\"] { --tile: plum; }", line),
        (long.as_str(), color),
        (longer.as_str(), color),
        ("line ring \u{7} ring", color),
        ("line a\u{202e}b", color),
        ("line back\u{200b}sunday", color),
        ("line back\u{2028}Opens", color),
        ("title back\u{e0041}sunday", color),
        ("line", color),
        ("title   ", color),
        ("color plum\ncolor pink", line),
        ("color plum\ncolour pink", line),
        ("title one\ntitle two", line),
    ] {
        let worn = made(&format!("{dropped}\n{kept}"));
        let value = kept.split_once(' ').map(|(_, value)| value);
        assert_eq!(worn, serde_json::json!({ key: value }), "{dropped:?}");
    }
    assert_eq!(made(""), serde_json::Value::Null);
    assert_eq!(
        made(&format!("line {}", "a".repeat(1100))),
        serde_json::Value::Null
    );
    assert_eq!(
        serde_json::to_value(read(b"color \xff")).unwrap(),
        serde_json::Value::Null
    );
}

/// **A text says a key it can't draw as none, and leaves one it doesn't
/// say unsaid** (tile.rs `of`, `Says`; the operator's call on SN9 of the
/// tile looks security read): a key said with nothing, with a value svrngs
/// can't draw, or twice is said as none, which a lender's file will say
/// over its program; a key not said at all, a comment's among them, is
/// unsaid, which leaves it to the program. Planted, each watched failing:
/// a key not said taken as one said as none; a key said with a value it
/// can't draw taken as one not said.
#[test]
fn a_text_says_a_key_it_cannot_draw_as_none_and_leaves_one_unsaid() {
    let says = |text: &str| {
        let said = super::text(text.as_bytes()).expect("a text");
        (said.color, said.line, said.title)
    };
    let none = Some(None);
    assert_eq!(says("line\n# title shop"), (None, none.clone(), None));
    assert_eq!(
        says("color teal\ntitle one\ntitle two"),
        (none.clone(), None, none.clone())
    );
    let plum = Some(Some("plum".to_owned()));
    assert_eq!(says("colour Plum\nline   "), (plum, none, None));
    assert_eq!(says(""), (None, None, None));
}

/// **A tile on the wire keeps only what parses** (tile.rs `lenient`): read
/// on the asker's side as this computer reads its own, a color look.css
/// draws no rule for, one that would read as a rule of its own, a line
/// that isn't one, a value of another type and a key it doesn't know are
/// each left out, the rest kept; a tile that is no object, or none, is
/// none; and none of them refuses the answer it came in. Planted, each
/// watched failing: `lenient` reading the tile as an object or failing;
/// `color` taking any name of letters, look.css unread.
#[test]
fn a_tile_on_the_wire_keeps_only_what_parses() {
    #[derive(serde::Deserialize)]
    struct Listed {
        #[serde(default, deserialize_with = "lenient")]
        tile: Option<Tile>,
        name: String,
    }
    let read = |json: serde_json::Value| {
        let listed: Listed = serde_json::from_value(json).unwrap();
        (serde_json::to_value(listed.tile).unwrap(), listed.name)
    };
    let films = |tile: serde_json::Value| serde_json::json!({ "tile": tile, "name": "films" });
    // Two of look.css's rules, side by side there: a value that holds
    // both names a rule whole, but is no name.
    let rule = "pink\"] { --tile: pink; }\n[data-tile=\"lightpink";
    let said = serde_json::json!({ "color": "aqua", "line": "hi", "title": 7, "font": "comic" });
    assert_eq!(
        read(films(said)),
        (serde_json::json!({ "line": "hi" }), "films".into())
    );
    let said = serde_json::json!({ "color": rule, "line": "a\u{202e}b", "title": "shop" });
    assert_eq!(read(films(said)).0, serde_json::json!({ "title": "shop" }));
    for none in [
        serde_json::json!("plum"),
        serde_json::json!(null),
        serde_json::json!({ "color": "teal" }),
    ] {
        assert_eq!(read(films(none)), (serde_json::Value::Null, "films".into()));
    }
    let (absent, _) = read(serde_json::json!({ "name": "films" }));
    assert_eq!(absent, serde_json::Value::Null);
}

/// **Only a plain file is read for a tile** (tile.rs `kept`; the security
/// read, L3): a FIFO at `tile/<lend>` with no writer, whose open would hold
/// the listing until one came, is none at once, never opened; so is a
/// folder; a plain file is read. Planted, watched failing: `kept` opening
/// whatever is there, past the hang guard.
#[cfg(unix)]
#[test]
fn only_a_plain_file_is_read_for_a_tile() {
    let dir = tempfile::tempdir().unwrap();
    let name = LendName::parse("music").unwrap();
    let at = lend::tile_path(dir.path(), &name);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    let made = std::process::Command::new("mkfifo").arg(&at).status();
    assert!(made.unwrap().success(), "a FIFO made");
    let (read, heard) = std::sync::mpsc::channel();
    let (root, asked) = (dir.path().to_path_buf(), name.clone());
    let reading = std::thread::spawn(move || read.send(kept(&root, &asked)));
    let heard = heard.recv_timeout(timing::HANG_GUARD);
    if heard.is_err() {
        // A writer, so an open that waited for one returns.
        drop(std::fs::OpenOptions::new().write(true).open(&at));
    }
    drop(reading.join());
    assert_eq!(heard.ok(), Some(None), "a FIFO, none at once");
    std::fs::remove_file(&at).unwrap();
    std::fs::create_dir(&at).unwrap();
    assert_eq!(kept(dir.path(), &name), None, "a folder");
    std::fs::remove_dir(&at).unwrap();
    std::fs::write(&at, "color plum\n").unwrap();
    assert_eq!(
        kept(dir.path(), &name),
        Some(b"color plum\n".to_vec()),
        "a plain file"
    );
}

/// **A lender's file speaks for every key it says** (tile.rs `worn`; the
/// operator's call on SN9 of the tile looks small security read): a key
/// the file says is the file's, none where it says it empty or with a value
/// svrngs can't draw, never its program's then; a key it doesn't say is its
/// program's. Planted, each watched failing: `worn` wearing the program's
/// key where the file says none; `worn` wearing the program's key over the
/// file's.
#[test]
fn a_lender_s_file_speaks_for_every_key_it_says() {
    let program = read(b"color plum\nline from the program\ntitle record shop");
    let worn = |file: &str| {
        let file = super::text(file.as_bytes());
        serde_json::to_value(super::worn(file, program.clone())).unwrap()
    };
    assert_eq!(
        worn("line\ncolor teal"),
        serde_json::json!({ "title": "record shop" })
    );
    assert_eq!(
        worn("# its program's look, but its own color\ncolor pink"),
        serde_json::json!({ "color": "pink", "line": "from the program", "title": "record shop" })
    );
    assert_eq!(worn("line\ncolor\ntitle   "), serde_json::Value::Null);
    assert_eq!(worn(""), serde_json::to_value(&program).unwrap());
}
