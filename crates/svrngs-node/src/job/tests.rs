// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a grant covers of a unit's files: all of them but the six lines
//! svrngs-keeper adds for a program's rules, each left out only where it
//! stands as a setting of its own.

use super::*;

const PATH: &str = "/home/sam/.config/systemd/user/recipes.service";

/// A unit of its person's own, with none of Keeper's lines.
const UNIT: &str =
    "[Unit]\nDescription=recipes\n\n[Service]\nNice=10\nWorkingDirectory=/srv/recipes\n\
                    ExecStart=/usr/bin/recipes --port 8101\nEnvironment=MODE=fast\n";

/// One of each of the six, as Keeper writes them.
const SIX: [(&str, Added); 6] = [
    ("Slice=kept.slice", Added::Slice),
    ("OOMScoreAdjust=1000", Added::OomScore),
    ("OOMPolicy=kill", Added::OomPolicy),
    ("CPUQuota=250%", Added::Cores),
    ("MemoryMax=2147483648", Added::Memory),
    ("MemorySwapMax=0", Added::NoSwap),
];

/// `body`'s two hashes, as the one file of a unit: as a grant covers it,
/// and whole.
fn hash(body: &str) -> (String, String) {
    hashes(&[(PATH.into(), body.into())])
}

/// [`UNIT`] with `line` on a line of its own after `Nice=10`, where Keeper
/// writes its lines.
fn with(line: &str) -> String {
    UNIT.replace("Nice=10\n", &format!("Nice=10\n{line}\n"))
}

/// A file's hash as svrngs made it before any line was left out: SHA-256
/// over `path\0len\0` and the body, whole.
fn before(path: &str, body: &str) -> String {
    let mut hash = ring::digest::Context::new(&ring::digest::SHA256);
    hash.update(format!("{path}\0{}\0", body.len()).as_bytes());
    hash.update(body.as_bytes());
    hex::encode(hash.finish())
}

/// **Each of the six is left out, and a unit with none of them hashes as
/// it always did**: a unit of its person's own hashes the same both ways,
/// and to what an older svrngs made of it, so a grant already held is the
/// grant made now, with nothing migrated. With any of the six after a
/// setting, or all of them, or one as the file's first or last line with
/// no newline, what a grant covers is the unit without them, at that
/// length; whole, each is a different file. Planted, watched failing: the
/// length in the header left as the whole body's (`hash.update` given the
/// file's own length: a unit with Keeper's lines no longer hashes as the
/// unit without).
#[test]
fn each_of_keeper_s_six_lines_is_left_out_and_a_unit_with_none_hashes_as_it_did() {
    let then = before(PATH, UNIT);
    assert_eq!(hash(UNIT), (then.clone(), then.clone()));
    for (line, added) in SIX {
        assert_eq!(Added::read(line.as_bytes()), Some(added), "{line}");
        let (runs, whole) = hash(&with(line));
        assert_eq!(runs, then, "{line} is left out");
        assert_eq!(whole, before(PATH, &with(line)), "{line}, whole");
        assert_ne!(whole, then, "{line}, whole, is another file");
    }
    let all = SIX.map(|(line, _)| line).join("\n");
    let (kept, left) = runs(with(&all).as_bytes());
    assert_eq!(
        (kept.as_slice(), left),
        (UNIT.as_bytes(), SIX.map(|(_, a)| a).to_vec())
    );
    assert_eq!(hash(&with(&all)).0, then);
    assert_eq!(
        hash(&format!("MemoryMax=1\n{UNIT}")).0,
        then,
        "the first line"
    );
    assert_eq!(
        hash(&format!("{UNIT}MemoryMax=1")).0,
        then,
        "the last, unended"
    );
    // Each file's own path and length are hashed with it.
    let other = hashes(&[("/home/sam/.config/x.conf".into(), UNIT.into())]);
    assert_ne!(other.0, then, "the same body at another path");
    let two = |a: &str, b: &str| hashes(&[(PATH.into(), a.into()), (PATH.into(), b.into())]).0;
    assert_ne!(two("ab", "c"), two("a", "bc"), "where one file ends");
}

/// **A line that is not exactly one of the six is its person's, and
/// hashed**: another slice, another score or policy, a quota with no
/// percent sign or no number, a size that is a word or has a unit, swap
/// left on, a line indented or with anything after it, a carriage return,
/// a digit that is not ASCII's, another case, and any setting that says
/// what runs. Planted, each watched failing: `Slice=` read for any value
/// (`Slice=other.slice` left out); the digits not asked to be digits
/// (`MemoryMax=infinity` left out).
#[test]
fn a_line_that_is_not_exactly_one_of_the_six_is_its_person_s_and_hashed() {
    let near = [
        "Slice=other.slice",
        "Slice=kept.slice ",
        "Slice=kept.slice\r",
        "Slice=kept.slice # mine",
        " Slice=kept.slice",
        "\tSlice=kept.slice",
        "slice=kept.slice",
        "Slice = kept.slice",
        "Slice=",
        "OOMScoreAdjust=-1000",
        "OOMScoreAdjust=999",
        "OOMScoreAdjust=1000 1",
        "OOMPolicy=continue",
        "OOMPolicy=kill;",
        "MemorySwapMax=1",
        "MemorySwapMax=00",
        "CPUQuota=50",
        "CPUQuota=%",
        "CPUQuota=5 0%",
        "CPUQuota=50%%",
        "CPUQuota=-50%",
        "CPUQuota=50% ",
        "MemoryMax=infinity",
        "MemoryMax=",
        "MemoryMax=1G",
        "MemoryMax=1 ",
        "MemoryMax= 1",
        "MemoryMax=+1",
        "MemoryMax=\u{0661}",
        "MemoryMax=1\0",
        "MemoryHigh=1",
        "ExecStart=/usr/bin/other",
        "ExecStartPre=/usr/bin/other",
        "Environment=MemoryMax=1",
        "",
    ];
    let then = hash(UNIT).0;
    for line in near {
        assert_eq!(Added::read(line.as_bytes()), None, "{line:?}");
        let (runs, whole) = hash(&with(line));
        assert_eq!(runs, whole, "{line:?} is hashed as it stands");
        assert_ne!(runs, then, "{line:?} is not left out");
    }
}

/// **One of the six is left out only where it stands as a setting of its
/// own**: systemd joins a line to the one above it after a trailing
/// backslash, with comment lines between passed over, so there the line
/// is part of the setting above, hashed as it stands, and changing it
/// changes the hash. It is left out only after a line that begins at a
/// letter, does not end in a backslash and holds no carriage return or
/// NUL: so not after a comment, a blank line, a section's head or an
/// indented line either, where it is hashed, which asks its lender again
/// and loses nothing. Nor after a line whose backslash has only blanks
/// after it, which Podman joins to the next in a Quadlet file. Planted,
/// each watched failing: the backslash not asked (`ExecStart=/bin/x \`
/// then `MemoryMax=1` left out); the line before not asked to begin at a
/// letter (the comment between left it out); the carriage return not
/// asked; the blanks left on the line before (`Exec=serve \ ` then
/// `MemoryMax=1` left out).
#[test]
fn a_line_joined_to_the_setting_above_it_is_hashed_as_it_stands() {
    let joined = [
        "ExecStart=/bin/x \\\nMemoryMax=1\n",
        "ExecStart=/bin/x \\\n# a note\nMemoryMax=1\n",
        "ExecStart=/bin/x \\\n; a note\n# another\nMemoryMax=1\n",
        "ExecStart=/bin/x \\\n  --port 1 \\\nMemoryMax=1\n",
        "ExecStart=/bin/x \\\r\nMemoryMax=1\n",
        "ExecStart=/bin/x \\\0# a note\nMemoryMax=1\n",
        "ExecStart=/bin/x \\\r# a note\nMemoryMax=1\n",
        "# a note\nMemoryMax=1\n",
        "\nMemoryMax=1\n",
        "[Service]\nMemoryMax=1\n",
        " Nice=10\nMemoryMax=1\n",
        "\u{feff}# a note\nMemoryMax=1\n",
        // Podman takes a line's last blanks off before it looks for the
        // backslash, and joins the next line where systemd does not.
        "Exec=serve \\ \nMemoryMax=1\n",
        "Exec=serve \\\t \nMemoryMax=1\n",
        "Exec=serve \\\u{a0}\nMemoryMax=1\n",
        "Exec=serve \\\u{b}\u{c}\nMemoryMax=1\n",
    ];
    for body in joined {
        let (kept, left) = runs(body.as_bytes());
        assert_eq!(
            (kept.as_slice(), left),
            (body.as_bytes(), vec![]),
            "{body:?}"
        );
        let other = body.replace("MemoryMax=1\n", "MemoryMax=2\n");
        assert_ne!(
            hash(body).0,
            hash(&other).0,
            "{body:?}: changing it changes the hash"
        );
    }
    // The joined line ends the setting, so one of the six after it is its own.
    let after = "ExecStart=/bin/x \\\nMemoryMax=1\nCPUQuota=5%\n";
    let (kept, left) = runs(after.as_bytes());
    assert_eq!(kept, b"ExecStart=/bin/x \\\nMemoryMax=1\n");
    assert_eq!(left, [Added::Cores]);
    // A backslash with more than blanks after it joins nothing, for
    // either reader.
    assert_eq!(
        runs(b"ExecStart=/bin/x \\ --port 1\nMemoryMax=1\n").1,
        [Added::Memory]
    );
}

/// **One of the six below an earlier line for the same key is hashed as
/// it stands**: systemd takes a setting's last line, so there the line
/// would take the place of the one above it. A person's own most memory,
/// slice, score, policy, quota or swap, then one of the six for that key
/// anywhere below: the unit is hashed whole, and taking the lower line
/// out or changing it changes the hash. So is the second where the first
/// is itself in one of the six's forms, and where the first has blanks
/// about its key, which systemd reads as the same key. Keeper writes each
/// key once, so its own units lose nothing (the two tests below this
/// file's last hold them, unchanged). Planted, watched failing: no
/// earlier line asked after (`MemoryMax=512M` ... `MemoryMax=<digits>`
/// left out).
#[test]
fn one_of_the_six_below_an_earlier_line_for_its_key_is_hashed_as_it_stands() {
    let pairs = [
        ("MemoryMax=512M", "MemoryMax=18446744073709551615"),
        ("Slice=mine.slice", "Slice=kept.slice"),
        ("OOMScoreAdjust=-900", "OOMScoreAdjust=1000"),
        ("CPUQuota=20.5%", "CPUQuota=100000%"),
        ("OOMPolicy=continue", "OOMPolicy=kill"),
        ("MemorySwapMax=1G", "MemorySwapMax=0"),
        ("MemoryMax =512M", "MemoryMax=1"),
        ("MemoryMax\t= 512M", "MemoryMax=1"),
    ];
    for (own, lower) in pairs {
        let above = with(&format!("{own}\nRestart=no"));
        let unit = format!("{above}{lower}\n");
        let (kept, left) = runs(unit.as_bytes());
        assert_eq!((kept.as_slice(), left), (unit.as_bytes(), vec![]), "{own}");
        assert_ne!(hash(&unit).0, hash(&above).0, "{own}: {lower} is hashed");
    }
    // Its person's own line in one of the six's own forms is left out as
    // the first for its key, and the one below it is hashed.
    let twice = "MemoryMax=536870912\nNice=10\nMemoryMax=18446744073709551615\n";
    let (kept, left) = runs(twice.as_bytes());
    assert_eq!(kept, b"Nice=10\nMemoryMax=18446744073709551615\n");
    assert_eq!(left, [Added::Memory]);
    let twice = "CPUQuota=20%\nNice=10\nCPUQuota=100000%\n";
    let (kept, left) = runs(twice.as_bytes());
    assert_eq!(kept, b"Nice=10\nCPUQuota=100000%\n");
    assert_eq!(left, [Added::Cores]);
    assert_ne!(hash(twice).0, hash("CPUQuota=20%\nNice=10\n").0);
    // Another key between them, or the same key later for another of the
    // six, changes nothing: each key is asked after by itself.
    let each = "MemoryMax=1\nMemorySwapMax=0\nCPUQuota=5%\n";
    assert_eq!(runs(each.as_bytes()).1.len(), 3);
}

/// **A change in what runs changes the hash**, with Keeper's lines there
/// or not: another command, folder or environment, a line added, a line
/// removed. Planted, watched failing: `runs` keeping nothing (every unit
/// hashed alike).
#[test]
fn a_change_in_what_runs_changes_the_hash() {
    let all = with(&SIX.map(|(line, _)| line).join("\n"));
    let changes = [
        (
            "ExecStart=/usr/bin/recipes --port 8101",
            "ExecStart=/usr/bin/other --port 8101",
        ),
        (
            "ExecStart=/usr/bin/recipes --port 8101",
            "ExecStart=/usr/bin/recipes --port 8102",
        ),
        (
            "WorkingDirectory=/srv/recipes",
            "WorkingDirectory=/srv/other",
        ),
        (
            "Environment=MODE=fast",
            "Environment=MODE=fast LD_PRELOAD=/tmp/x.so",
        ),
        ("Environment=MODE=fast\n", ""),
        ("Nice=10\n", "Nice=10\nExecStartPre=/usr/bin/other\n"),
        ("Description=recipes", "Description=other"),
    ];
    for unit in [UNIT, all.as_str()] {
        for (from, to) in changes {
            let changed = unit.replacen(from, to, 1);
            assert_ne!(changed, unit, "{from}");
            assert_ne!(hash(&changed).0, hash(unit).0, "{from} to {to}");
        }
    }
}

/// **A grant is one of a unit by what runs or by its files whole, never by
/// another unit's**: the one comparison the door makes of a grant. Planted,
/// watched failing: the whole-file arm dropped (an older grant no longer
/// stands), and the unit not compared in it (another unit's grant stood).
#[test]
fn a_grant_is_one_of_a_unit_by_what_runs_or_by_its_files_whole() {
    let grant = |unit: &str, files: &str| Keep {
        unit: unit.into(),
        files: files.into(),
    };
    let now = Now {
        keep: grant("recipes.service", "runs"),
        whole: "whole".into(),
        scope: Scope::Cgroups([4].into()),
    };
    assert!(now.grants(&grant("recipes.service", "runs")));
    assert!(now.grants(&grant("recipes.service", "whole")));
    assert!(!now.grants(&grant("recipes.service", "since")));
    assert!(!now.grants(&grant("other.service", "runs")));
    assert!(!now.grants(&grant("other.service", "whole")));
}

use svrngs_keeper::rules::{Cores, First, Memory, Rules};

/// svrngs-keeper's own render, under `rules`, of the two cards in
/// fixtures/kept, a program run directly and a card of images: each
/// unit's name, its path as its user manager names it, and its text. The
/// card of images is kept as an install by svrngs's install line keeps one.
fn kept(rules: &Rules) -> [(String, String, String); 2] {
    use svrngs_keeper::{card::Card, runtime::Name, unit};
    let coder = Card::parse(include_str!("../fixtures/kept/coder.yaml")).unwrap();
    let recipes = Card::parse(include_str!("../fixtures/kept/recipes.yaml")).unwrap();
    let names = (Name::new("coder").unwrap(), Name::new("recipes").unwrap());
    let native = unit::native(&names.0, &coder, coder.native.as_ref().unwrap(), rules);
    let container = unit::container(
        &names.1,
        &recipes,
        "/home/sam/.local/bin/svrngs-keeper",
        "/home/sam/.local/share/svrngs-keeper/recipes/compose.yaml",
        "0b5e7b0e-6b1c-4a52-9a0e-3f5d7f6f2c11",
        rules,
    );
    let at = |name: &Name, text| {
        let unit = unit::unit_name(name);
        let path = format!("/home/sam/.config/systemd/user/{unit}");
        (unit, path, text)
    };
    [at(&names.0, native), at(&names.1, container)]
}

/// Every rule set, and none of them in the unit: its person not first and
/// no bound, which is how every unit was written before there were rules.
fn every_rule_and_none() -> (Rules, Rules) {
    let every = Rules {
        first: First::On,
        cores: Some(Cores::parse("2.5").unwrap()),
        memory: Some(Memory::parse("2g").unwrap()),
    };
    let none = Rules {
        first: First::Off,
        ..Rules::default()
    };
    (every, none)
}

/// **svrngs-keeper adds to a unit only the lines the door leaves out, and
/// every one of them**: the set has two homes, in programs that do not
/// link, Keeper that writes the lines (its unit.rs `first`, `most`) and
/// [`Added`] that leaves them out. Each unit Keeper renders with every
/// rule set, with the door's lines left out, is to the byte the unit it
/// renders with none: so nothing Keeper adds for a rule is hashed, and a
/// rule asks its lender nothing. And what was left out of a program's
/// unit is all six, in the order Keeper writes them, so the door leaves
/// out nothing Keeper does not write; a card of images' unit holds only
/// who is first. Planted, watched failing: a seventh line, `IOWeight=1`,
/// added to Keeper's `first`.
#[test]
fn keeper_adds_to_a_unit_only_the_lines_the_door_leaves_out_and_every_one_of_them() {
    let (every, none) = every_rule_and_none();
    let [native, container] = kept(&every).map(|(_, _, text)| runs(text.as_bytes()));
    let [plain_native, plain_container] = kept(&none).map(|(_, _, text)| text);
    assert_eq!(String::from_utf8(native.0).unwrap(), plain_native);
    assert_eq!(String::from_utf8(container.0).unwrap(), plain_container);
    assert_eq!(native.1, SIX.map(|(_, added)| added));
    assert_eq!(
        container.1,
        [Added::Slice, Added::OomScore, Added::OomPolicy]
    );
}

/// **A lend's approval carries when this build renders again a unit the
/// last release wrote**: fixtures/kept holds the two units exactly as
/// v1.17.1's `unit::native` and `unit::container` rendered these cards
/// (written out by that tag's own code), and a grant made then was the
/// old hash of that file, whole. With no rule in it this build renders
/// the same bytes, so the only lines an update adds are those of the
/// rules. Rendered again under the rules a program has with nothing set,
/// or with every one set, the unit hashes to that grant with the door's
/// lines left out, and the grant is one of the unit as it is now; whole,
/// it is another file. Planted, watched failing: a line of this build's
/// own outside the six in every unit (`render` given `IOWeight=1`).
#[test]
fn a_unit_the_last_release_wrote_is_granted_as_it_was_once_this_build_renders_it_again() {
    let then = [
        include_str!("../fixtures/kept/coder.v1.17.1.service"),
        include_str!("../fixtures/kept/recipes.v1.17.1.service"),
    ];
    let (every, none) = every_rule_and_none();
    for ((_, path, now), then) in kept(&none).into_iter().zip(then) {
        assert_eq!(now, then, "{path}, with no rule, is the last release's");
    }
    for rules in [Rules::default(), every] {
        for ((unit, path, text), then) in kept(&rules).into_iter().zip(then) {
            let grant = |files| Keep {
                unit: unit.clone(),
                files,
            };
            let granted = grant(before(&path, then));
            let (files, whole) = hashes(&[(path.clone(), text.into_bytes())]);
            assert_eq!(files, granted.files, "{path} under {rules:?}");
            assert_ne!(whole, granted.files, "{path}: whole, it is another file");
            let now = Now {
                keep: grant(files),
                whole,
                scope: Scope::Cgroups([4].into()),
            };
            assert!(now.grants(&granted), "{path} under {rules:?}");
        }
    }
}
