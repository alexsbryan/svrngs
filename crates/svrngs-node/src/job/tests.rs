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
/// and loses nothing. Planted, each watched failing: the backslash not
/// asked (`ExecStart=/bin/x \` then `MemoryMax=1` left out); the line
/// before not asked to begin at a letter (the comment between left it
/// out); the carriage return not asked.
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
    let after = "ExecStart=/bin/x \\\nMemoryMax=1\nMemoryMax=2\n";
    let (kept, left) = runs(after.as_bytes());
    assert_eq!(kept, b"ExecStart=/bin/x \\\nMemoryMax=1\n");
    assert_eq!(left, [Added::Memory]);
    // A backslash that is not the line's last byte joins nothing.
    assert_eq!(
        runs(b"ExecStart=/bin/x \\ \nMemoryMax=1\n").1,
        [Added::Memory]
    );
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
