//! **Every refusal and answer the command prints is pinned, word for word**
//! (AGENTS 6; DESIGN §1): what a person reads is the contract, so a change
//! to it is a change here, in the same commit. Each enum is matched with no
//! wildcard, so a new variant fails this file's build until its words are
//! written here too.

use std::net::SocketAddr;
use std::path::PathBuf;

use svrngs::cli::{Refusal, Refused as R, Said, Unjudged as U};
use svrngs::group::Name;
use svrngs_node::lend::LendName;
use svrngs_node::removal::Outcome as O;

fn name(s: &str) -> Name {
    Name::parse(s).unwrap()
}
fn lend(s: &str) -> LendName {
    LendName::parse(s).unwrap()
}
fn io() -> std::io::Error {
    std::io::Error::other("planted")
}
fn lock() -> PathBuf {
    PathBuf::from("/home/sam/.svrngs/lock")
}
const AT: &str = "http://127.0.0.1:1";

/// One of every refusal [`R`] holds, by its fixtures above.
fn refused() -> Vec<R> {
    vec![
        R::Said("no".into()),
        R::Busy(lock()),
        R::Older,
        R::NoName(name("house")),
        R::NoNameToJoin,
        R::LinkRefused,
        R::NameTaken {
            holder: name("Sam"),
            group: name("house"),
        },
        R::Left(name("house")),
        R::NoGroup("work".into()),
        R::MadeOlder(name("house")),
        R::Ambiguous {
            name: "house".into(),
            ids: vec!["3f2a91c0".into(), "77e0b1d2".into()],
        },
        R::NotIn(name("house")),
        R::Share(svrngs::share::ShareRefusal::NoKind(
            std::num::NonZeroU16::new(8080).unwrap(),
        )),
        R::Readers(lend("wiki"), "no".into()),
        R::NotLent {
            name: lend("wiki"),
            lent: vec![lend("films"), lend("chat")],
        },
        R::Linked(lend("wiki"), "Yard".into()),
        R::Listed(lend("wiki")),
        R::NotAPage(lend("wiki")),
        R::NotTrusted(lend("wiki"), "Yard".into(), "Lab".into()),
        R::NoAppAddress("https://svrnme.sh".into()),
        R::Folder("no".into()),
        R::RelayForNobody,
        R::Unshown(lend("wiki")),
        R::Unproven(AT.into()),
        R::Unstopped(lock()),
        R::Stuck("no".into()),
        R::Unreturned("launchctl kickstart gui/501/sh.svrnme.svrngs".into(), 120),
        R::Unwritten(lock(), "no".into()),
        R::Newer("99.0.0".into()),
        R::Unrestarted(AT.into()),
        R::Asked("/v1/groups".into(), 403, "no".into()),
    ]
}

/// Its words, each variant's own arm: a variant with none fails the build.
/// Where a build's release is said, it is `{build}`.
fn refused_words(r: &R) -> &'static str {
    match r {
        R::Said(_) => "no",
        R::Busy(_) => "svrngs is already running on this computer (/home/sam/.svrngs/lock is held); stop it, then run this again",
        R::Older => "the svrngs running here is too old to do this: run `svrngs update`, then `svrngs restart`, then run this again",
        R::NoName(_) => "who are you in house? say `svrngs new house --as <your name>`",
        R::NoNameToJoin => "who are you? open the link again with `svrngs join <link> --as <your name>`",
        R::LinkRefused => "this link lets nobody new in: ask whoever sent it for a new one",
        R::NameTaken { .. } => "someone in house already goes by Sam, so you were not let in as them. If that's you, add this computer from one of yours: `svrngs link house --device` there makes a link it joins as you by. Else join under another name, with `--as <your name>` after the link",
        R::Left(_) => "you're no longer in house on this computer, and you can't join it again from here yet: join from your phone or another computer instead",
        R::NoGroup(_) => "you are in no group called work on this computer",
        R::MadeOlder(_) => "MADE_OLDER",
        R::Ambiguous { .. } => "more than one group here is called house; say which by the start of its id: 3f2a91c0, 77e0b1d2",
        R::NotIn(_) => "you are not in house on this computer, so you cannot send its link",
        R::Share(_) => "SHARE",
        R::Readers(..) => "wiki's readers were not let in: no",
        R::NotLent { .. } => "NOT_LENT",
        R::Linked(..) => "wiki has a link for Yard already. To make a new one, stop the first with `svrngs unshare wiki --key \"Yard\"`, then run this again",
        R::Listed(_) => "wiki trusts that key, or a key by that name, already. To give it another name, take it away with `svrngs unshare wiki --key <key>`, then trust it again",
        R::NotAPage(_) => "wiki is not a page lent from a port here (it is lent with --udp or --tcp, or from a group's folder), and a pass from a key opens only such a page: lend the page with `svrngs share <port>`, then trust the key",
        R::NotTrusted(..) => "wiki trusts no key Yard, by its key or its name; it trusts Lab",
        R::NoAppAddress(_) => "https://svrnme.sh gives each app no address of its own, so on a phone every app would open where your group's page keeps who each person is. Use a host that serves your page at every name under it, as group.svrnme.sh does",
        R::Folder(_) => "the folder was refused: no",
        R::RelayForNobody => "you are in no group on this computer, so a relay for your groups would let nobody through: join one first, or say --open to relay for everyone",
        R::Unshown(_) => "svrngs approve shows you what answers on wiki's port before it keeps sharing wiki, and there's no terminal here to ask you: run it in a terminal, or press Keep sharing it on your home page",
        R::Unproven(_) => "Something other than your svrngs answers at http://127.0.0.1:1, where svrngs listens, so svrngs sent it none of your token. Stop that program (`lsof -nP -iTCP -sTCP:LISTEN` on a Mac, or `ss -ltnp` on Linux, names each program listening), then start svrngs again with `svrngs restart`",
        R::Unstopped(_) => "The svrngs running here didn't stop when asked, as one older than this one ({build}) can't: stop it with `kill $(lsof -t /home/sam/.svrngs/lock)`, then run this again",
        R::Stuck(_) => "svrngs couldn't start here: no",
        R::Unreturned(..) => match cfg!(target_os = "macos") {
            true => "svrngs asked what keeps it running at login to start it, by `launchctl kickstart gui/501/sh.svrnme.svrngs`, which had not returned after 120 seconds, so svrngs stopped waiting. `launchctl print gui/$(id -u)/sh.svrnme.svrngs` says why; `launchctl bootout gui/$(id -u)/sh.svrnme.svrngs` lets it go, and then `svrngs open` starts svrngs.",
            false => "svrngs asked what keeps it running at login to start it, by `launchctl kickstart gui/501/sh.svrnme.svrngs`, which had not returned after 120 seconds, so svrngs stopped waiting. `systemctl --user status svrngs.service` says why; `systemctl --user stop svrngs.service` stops it, and then `svrngs open` starts svrngs.",
        },
        R::Unwritten(..) => "svrngs couldn't write its login entry (/home/sam/.svrngs/lock) again: no. Delete that file, then run `svrngs open`, which writes it new",
        R::Newer(_) => "The svrngs running here (99.0.0) is newer than this command ({build}), so it was asked nothing: run `svrngs update`, then this again",
        R::Unrestarted(_) => "svrngs restarted the svrngs your login service runs, and what answers at http://127.0.0.1:1 is still another build than this one ({build}), so svrngs sent it none of your token: your login service runs another svrngs than this one, so update that one, or use it",
        R::Asked(..) => "svrngs refused /v1/groups: 403 no",
    }
}

/// One of every could-not-judge [`U`] holds.
fn unjudged() -> Vec<U> {
    let at = SocketAddr::from(([127, 0, 0, 1], 9000));
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(svrngs::identity::NODE_KEY_FILE), b"short").unwrap();
    let _key = svrngs::identity::load_or_generate_node_key(dir.path()).unwrap_err();
    vec![
        U::NoDataDir,
        U::DataDir(lock(), io()),
        U::Start,
        U::Taken(at, PathBuf::from("/home/sam/.svrngs/api")),
        U::Api(svrngs_node::api::ApiError::NoAddress(PathBuf::from(
            "/home/sam/.svrngs/api",
        ))),
        U::IssuerAway,
        U::Keep("wiki".into()),
        U::Untouched(lend("wiki"), "keeps Yard", "no".into()),
        U::Prompt(io()),
        U::SignIn(svrngs_node::oidc::KeyFailure::Store(lock(), io())),
        U::NotRunning,
        U::Unlooked(lock(), io()),
        U::Unopened("no".into()),
        U::Unanswered(AT.into()),
        U::CannotCheck("https://svrnme.sh".into()),
        U::Unchanged(name("house")),
        U::GroupsUnread("no".into()),
        U::RelayStart("no".into()),
    ]
}

fn unjudged_words(u: &U) -> &'static str {
    match u {
        U::NoDataDir => "no place for svrngs's data: set $SVRNGS_DIR, or $HOME for ~/.svrngs",
        U::DataDir(..) => "cannot make /home/sam/.svrngs/lock: planted",
        // This computer's key, refused in identity.rs's words: its own tests'.
        U::Key(_) => unreachable!("identity_tests.rs pins its words"),
        U::Start => "this computer cannot be reached from here yet (RUST_LOG=debug says why)",
        U::Taken(..) => "TAKEN",
        U::Api(_) => "/home/sam/.svrngs/api names no address svrngs listens at: delete it, and svrngs takes a new one as it starts",
        U::IssuerAway => "the computer that sent this link cannot be reached; it may be off, so try again later",
        U::Keep(_) => "cannot keep wiki on this computer (RUST_LOG=debug says why)",
        U::Untouched(..) => "wiki keeps Yard: svrngs could not read or change its settings just then (no). Run it again",
        U::Prompt(_) => "cannot read the password: planted",
        U::SignIn(_) => "cannot make a sign-in for it on this computer: cannot keep the sign-in key at /home/sam/.svrngs/lock: planted",
        U::NotRunning => "svrngs is not running on this computer: start it with `svrngs`, then run this again",
        U::Unlooked(..) => "what answers at svrngs's address is older than this command or isn't svrngs, and svrngs can't tell whether an older svrngs holds /home/sam/.svrngs/lock (planted), so it restarted nothing and sent none of your token: run `svrngs restart` if svrngs runs here, then try again",
        U::Unopened(_) => "svrngs running here did not open your home page: no",
        U::Unanswered(_) => "UNANSWERED",
        U::CannotCheck(_) => "cannot tell from here whether https://svrnme.sh gives each app an address of its own: the page does not open there (RUST_LOG=debug says why); try again",
        U::Unchanged(_) => "house cannot be changed on this computer (RUST_LOG=debug says why)",
        U::GroupsUnread(_) => "the groups this computer is in cannot be read on it (no), so a relay for them could not tell whom to let through",
        U::RelayStart(_) => "the relay did not start: no",
    }
}

/// Words another module holds, said through a transparent arm, and words
/// built from another decider: each pinned here as the command prints it.
fn elsewhere(said: &str) -> String {
    said.to_string()
}

/// The text of every string literal in `file`, each `{…}` and shell
/// `$name` in it a wildcard (`'\0'`), its whitespace one space.
fn literals(file: &str) -> Vec<Vec<char>> {
    let text =
        std::fs::read_to_string(format!("{}/../../{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let (mut all, mut it) = (Vec::new(), text.chars().peekable());
    while let Some(c) = it.next() {
        if c != '"' {
            continue;
        }
        let mut said = Vec::new();
        while let Some(c) = it.next() {
            match c {
                '"' => break,
                '\\' => match it.next() {
                    Some('\n') => while it.next_if(|c| c.is_whitespace()).is_some() {},
                    Some(e) => said.push(e),
                    None => {}
                },
                '{' => {
                    while it.next_if(|c| *c != '}').is_some() {}
                    it.next();
                    said.push('\0');
                }
                '$' if it.peek().is_some_and(|c| c.is_alphanumeric() || *c == '_') => {
                    while it.next_if(|c| c.is_alphanumeric() || *c == '_').is_some() {}
                    said.push('\0');
                }
                c if c.is_whitespace() && said.last() == Some(&' ') => {}
                c if c.is_whitespace() => said.push(' '),
                c => said.push(c),
            }
        }
        all.push(said);
    }
    all
}

/// Whether some text reads as both `quoted`, where `…` stands for any
/// words, and the start of `literal`, where `'\0'` does: with at least
/// two in three of the quote's letters the literal's own, so a literal
/// that is mostly blanks, as `"{0}: {1}"`, reads as nothing.
fn reads_as(quoted: &[char], literal: &[char]) -> bool {
    let letters = quoted.iter().filter(|c| **c != '…').count();
    let mut memo = std::collections::HashMap::new();
    most(quoted, literal, (0, 0), &mut memo).is_some_and(|own| own * 3 >= letters * 2)
}

/// The most of `quoted`'s letters from `at` on that `literal`'s own letters
/// can read as, or none where no reading reaches the quote's end.
fn most(
    quoted: &[char],
    literal: &[char],
    at: (usize, usize),
    memo: &mut std::collections::HashMap<(usize, usize), Option<usize>>,
) -> Option<usize> {
    let (i, j) = at;
    if i == quoted.len() {
        return Some(0);
    }
    if let Some(known) = memo.get(&at) {
        return *known;
    }
    let (q, l) = (quoted[i], literal.get(j).copied());
    let mut ways = Vec::new();
    if q == '…' || l == Some('\0') {
        ways.push(((i + 1, j), 0));
        if l.is_some() {
            ways.push(((i, j + 1), 0));
        }
    }
    if l == Some(q) && q != '…' {
        ways.push(((i + 1, j + 1), 1));
    }
    let best = ways
        .into_iter()
        .filter_map(|(next, own)| Some(most(quoted, literal, next, memo)? + own))
        .max();
    memo.insert(at, best);
    best
}

/// **What the troubleshooting guide quotes svrngs saying, svrngs says**
/// (AGENTS 3): each ``**`svrngs: …`**`` there reads as the start of a
/// refusal in the command, the install line or the node, `…` and an
/// example's name standing where the words are filled in. A person finds
/// their words in the guide only while they are the same.
#[test]
fn the_troubleshooting_guide_quotes_what_svrngs_says() {
    let files = [
        "crates/svrngs/src/cli.rs",
        "crates/svrngs/src/refusal.rs",
        "crates/svrngs/src/share.rs",
        "web/install.sh",
        "crates/svrngs-node/src/api.rs",
        "crates/svrngs-node/src/share.rs",
        "crates/svrngs-node/src/room/route.rs",
    ];
    let said: Vec<Vec<char>> = files.iter().flat_map(|f| literals(f)).collect();
    let guide = include_str!("../../../docs/guide/troubleshooting.md");
    let mut quoted = 0;
    for line in guide.lines() {
        let Some((_, rest)) = line.split_once("**`") else {
            continue;
        };
        let rest = rest.trim_start_matches('`');
        let Some(words) = rest.strip_prefix("svrngs: ") else {
            continue;
        };
        let Some((words, _)) = words.split_once("`**") else {
            continue;
        };
        let words: Vec<char> = words.trim_end_matches('`').trim_end().chars().collect();
        quoted += 1;
        let found = said.iter().any(|l| reads_as(&words, l));
        assert!(
            found,
            "the guide quotes words svrngs never says: {}",
            String::from_iter(&words)
        );
    }
    assert!(quoted >= 10, "the guide's quotes were not found: {quoted}");
}

#[test]
fn every_refusal_says_its_own_words() {
    let build = svrngs_node::api::build();
    let fill = |w: &str| w.replace("{build}", &build);
    let mut unsaid = Vec::new();
    for r in refused() {
        let want = match refused_words(&r) {
            "MADE_OLDER" => svrngs_node::made_older("house"),
            "SHARE" => elsewhere(&r.to_string()),
            "NOT_LENT" => {
                "you lend nothing called wiki from this computer; you lend films, chat".into()
            }
            w => fill(w),
        };
        let said = Refusal::from(r).to_string();
        if said != want {
            unsaid.push(format!("says {said:?}\n not {want:?}"));
        }
    }
    for u in unjudged() {
        let want = match unjudged_words(&u) {
            "TAKEN" => format!("Another program on this computer holds 127.0.0.1:9000, where svrngs keeps your home page, {}, and what your groups lend: stop that program, then start svrngs again. Or delete /home/sam/.svrngs/api, and svrngs takes a new address as it starts, which bookmarks and programs set to this one do not reach", svrngs_node::home::address(9000)),
            "UNANSWERED" => format!("Nothing at http://127.0.0.1:1, where svrngs listens, proved it is your svrngs within {} seconds, so svrngs sent it none of your token. Try again in a moment; if this keeps happening, run `svrngs restart`", svrngs_node::api::PROVE_WITHIN.as_secs()),
            w => fill(w),
        };
        let said = Refusal::from(u).to_string();
        if said != want {
            unsaid.push(format!("says {said:?}\n not {want:?}"));
        }
    }
    assert!(unsaid.is_empty(), "{}", unsaid.join("\n"));
}

fn argv(args: &[&str]) -> Vec<String> {
    std::iter::once("svrngs")
        .chain(args.iter().copied())
        .map(String::from)
        .collect()
}

/// Each verb the command takes, as typed first: the help says each, as
/// `  svrngs <verb>` at the start of a line. `guide`, `check` and `help`
/// the help's opening paragraph says instead.
const VERBS: [&str; 24] = [
    "new", "join", "link", "keep", "rules", "run", "share", "approve", "unshare", "mine", "trust",
    "borrow", "open", "ask", "card", "update", "version", "restart", "room", "remove", "handover",
    "accept", "leave", "relay",
];

/// **The help says every verb, and every flag it says its verb takes**
/// (DESIGN §1, rule 2): each verb the command takes has its entry, each
/// entry's verb is one the command takes, and each `--flag` an entry's
/// line names is read by that verb, never refused as unknown or as
/// another verb's. A flag left out of the parser, or a verb out of the
/// help, is a person told of what isn't there, or never told of what is.
#[test]
fn the_help_says_every_verb_and_each_flag_it_names_is_its_verbs() {
    let help = svrngs::cli::USAGE;
    for verb in VERBS {
        let entry = format!("\n  svrngs {verb}");
        assert!(
            help.contains(&entry),
            "the help has no entry for `svrngs {verb}`"
        );
    }
    for line in help.lines().filter_map(|l| l.strip_prefix("  svrngs ")) {
        let verb = line.split_whitespace().next().unwrap();
        assert!(
            VERBS.contains(&verb),
            "the help says `svrngs {verb}`, which the command does not take"
        );
        let named = line
            .split(['[', ']', ' ', '|'])
            .filter(|w| w.starts_with("--") && w.len() > 2);
        for flag in named {
            let mut typed = vec![verb, "x", flag];
            if line.contains(&format!("{flag} <")) {
                typed.push("x");
            }
            if let Err(why) = svrngs::cli::parse(argv(&typed)) {
                let theirs = why.starts_with("unknown")
                    || why.contains(&format!("{flag} is a"))
                    || why.contains("are `");
                assert!(
                    !theirs,
                    "`svrngs {verb}` refuses {flag}, which its help names: {why}"
                );
            }
        }
    }
}

/// The installed command, over a data dir of its own, with nothing of this
/// computer's: `HOME` and `SVRNGS_DIR` as given, no terminal.
fn svrngs(
    args: &[&str],
    home: Option<&std::path::Path>,
    dir: Option<&std::path::Path>,
) -> std::process::Output {
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_svrngs"));
    c.args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .stdin(std::process::Stdio::null());
    // The home the command reads: Windows's is USERPROFILE (cli.rs `home`).
    if let Some(home) = home {
        c.env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, home);
    }
    if let Some(dir) = dir {
        c.env("SVRNGS_DIR", dir);
    }
    c.output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// **A wrong argument is said with the help after it, and exits 1; `version`
/// says this build and exits 0; no place for data exits 3, saying where to
/// set one** (cli.rs's module docs, "Exit codes"; main.rs): as the binary
/// prints them, on stderr where refused.
#[test]
fn the_command_exits_and_says_as_its_help_promises() {
    let home = tempfile::tempdir().unwrap();
    let wrong = svrngs(&["neww", "house"], Some(home.path()), None);
    assert_eq!(wrong.status.code(), Some(1), "{wrong:?}");
    let want = format!("svrngs: unknown command `neww`\n\n{}\n", svrngs::cli::USAGE);
    assert_eq!(text(&wrong.stderr), want);
    assert!(wrong.stdout.is_empty(), "{wrong:?}");

    for typed in ["version", "--version"] {
        let version = svrngs(&[typed], Some(home.path()), None);
        assert_eq!(version.status.code(), Some(0), "{version:?}");
        assert_eq!(
            text(&version.stdout),
            format!("svrngs {}\n", svrngs_node::api::build())
        );
    }

    let homeless = svrngs(&["version"], None, None);
    assert_eq!(homeless.status.code(), Some(3), "{homeless:?}");
    let said = "svrngs: no place for svrngs's data: set $SVRNGS_DIR, or $HOME for ~/.svrngs\n";
    assert_eq!(text(&homeless.stderr), said);
}

/// **`svrngs update` on a computer that never ran the install line says so,
/// with the step, and exits 3** (help.txt, `update`): no page is kept in
/// its data dir, so there is nowhere to update from.
#[test]
fn update_with_no_page_says_to_run_the_install_line_and_exits_3() {
    let (home, dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let out = svrngs(&["update"], Some(home.path()), Some(dir.path()));
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let said = "svrngs: this computer does not know the page svrngs came from, so it cannot update: run the install line from your group’s page once\n";
    assert_eq!(text(&out.stderr), said);
}

/// **`svrngs update` says what it did, and restarts only onto a new svrngs**
/// (cli.rs `updated`; INTERFACE §9 item 1): the release already in place
/// says so, a package's words are said as the package wrote them, and a new
/// svrngs put in place says nothing itself, as the arm then execs its
/// `restart`, which says it runs. Each outcome's own arm, so one the
/// updater adds fails this file's build until it is decided here. Read with
/// no download (tests/update.rs and upgrade/main.rs run the download).
#[test]
fn update_says_what_it_did_and_restarts_only_onto_a_new_svrngs() {
    use svrngs_node::update::Outcome;
    for outcome in [
        Outcome::Current,
        Outcome::Updated,
        Outcome::Packaged("pacman updates svrngs.".into()),
    ] {
        let said = svrngs::cli::updated(outcome.clone());
        let want = match outcome {
            Outcome::Current => Some("This computer has the latest svrngs.\n"),
            Outcome::Updated => None,
            Outcome::Packaged(_) => Some("pacman updates svrngs.\n"),
        };
        assert_eq!(said.as_deref(), want, "{outcome:?}");
    }
}

/// What `remove`/`handover` and `leave`/`accept` say of each outcome the
/// node answers, Bo in house: each outcome's own arm, so one the node
/// adds fails this file's build until its words are written here.
fn outcome_words(o: &O) -> (&'static str, &'static str) {
    const UNCHANGED: &str = "house cannot be changed on this computer (RUST_LOG=debug says why)\n";
    const NO_LONGER: &str = "You are no longer in house.\n";
    match o {
        O::Out => ("Bo is no longer in house. What Bo already has stays with them; nothing new reaches them.\n", UNCHANGED),
        O::Asked { .. } => ("You asked whoever decides who is removed to remove Bo from house. Bo stays in it until whoever decides who is removed does.\n", UNCHANGED),
        O::Handed => ("Bo now decides who is removed from house, instead of you.\n", UNCHANGED),
        O::Offered => ("Bo decides who is removed from house once they accept it, with `svrngs accept house` or on their home page. Until then nobody does; `svrngs accept house` here takes it back.\n", UNCHANGED),
        O::Taken => (UNCHANGED, "You decide who is removed from house now.\n"),
        O::NotOffered => (UNCHANGED, "Nobody handed you who is removed from house, so there is nothing to accept. Whoever decides it hands it on with `svrngs handover <name> --group house`.\n"),
        O::Uncounted => ("house's record would not count that from you, so nothing changed (RUST_LOG=debug says why).\n", UNCHANGED),
        O::Left => (NO_LONGER, "You left house, from every computer and phone of yours. Your copy of it and the files its folder gave you stay on this computer; nothing new reaches you, and what you lend no longer reaches its people. Rejoining needs a new invitation, and this computer cannot rejoin yet.\n"),
        O::LeftVacant => (NO_LONGER, "You left house, from every computer and phone of yours, and nobody decides who is removed from it now: the others agree together on who does. Your copy of it and the files its folder gave you stay on this computer; nothing new reaches you. Rejoining needs a new invitation, and this computer cannot rejoin yet.\n"),
        O::NotInGroup => ("Nobody called Bo is in house.\n", UNCHANGED),
        O::Which { .. } => ("svrngs cannot tell which person called Bo in house you mean, so nothing changed. Say which by when they joined, adding one of these to the command: .\n", UNCHANGED),
        O::Decides => ("Bo decides who is removed from house, so cannot be removed: hand that to someone else first, with `svrngs handover <name> --group house`.\n", "You decide who is removed from house, so you cannot leave it yet: hand that to someone else first, with `svrngs handover <name> --group house`, then leave.\n"),
        O::Own => ("Bo is you, and you cannot remove yourself from house, so nothing changed: `svrngs leave house` leaves it.\n", UNCHANGED),
        O::NotDecider { .. } => ("Only whoever decides who is removed can let someone else decide who is removed from house.\n", "Only whoever decides who is removed from house can move it.\n"),
        O::NotDeciderUnread => ("You do not decide who is removed from house, and this computer could not read who is in the group, so cannot say who does (RUST_LOG=debug says why).\n", UNCHANGED),
        O::NotIn => (NO_LONGER, NO_LONGER),
        O::Older | O::Fault => (UNCHANGED, UNCHANGED),
    }
}

/// **Each outcome of a removal, a handover, a leave or an accept is said in
/// its own words** (help.txt, `remove` to `leave`): the node answers what
/// happened, and the command says it to the person who asked.
#[test]
fn every_outcome_of_remove_and_leave_says_its_own_words() {
    let outcomes = [
        O::Out,
        O::Asked { decides: None },
        O::Handed,
        O::Offered,
        O::Taken,
        O::NotOffered,
        O::Uncounted,
        O::Left,
        O::LeftVacant,
        O::NotInGroup,
        O::Which { joined: vec![] },
        O::Decides,
        O::Own,
        O::NotDecider { decides: None },
        O::NotDeciderUnread,
        O::NotIn,
        O::Older,
        O::Fault,
    ];
    let mut unsaid = Vec::new();
    for o in outcomes {
        let (removal, left) = outcome_words(&o);
        let said = Said::Removal {
            group: name("house"),
            person: name("Bo"),
            outcome: o.clone(),
        }
        .to_string();
        if said != removal {
            unsaid.push(format!("remove {o:?} says {said:?}\n not {removal:?}"));
        }
        let said = Said::Left {
            group: name("house"),
            outcome: o.clone(),
        }
        .to_string();
        if said != left {
            unsaid.push(format!("leave {o:?} says {said:?}\n not {left:?}"));
        }
    }
    assert!(unsaid.is_empty(), "{}", unsaid.join("\n"));
}

/// **What is typed wrong on the main path is said, with what to type**
/// (cli.rs's module docs: "an error string for a wrong argument, never a
/// guess"): each verb a person types first, `new`, `join`, `link` and
/// `share`, missing what it wants or given what isn't its, word for word.
#[test]
fn the_main_path_verbs_refuse_a_wrong_argument_in_their_own_words() {
    let wrong = [
        ("new", "new wants a name: `svrngs new <name>`"),
        ("join", "join wants a link: `svrngs join <link>`"),
        ("join svrngs://join/abc", "`svrngs://join/abc` is not a whole link; copy all of it, to the end"),
        ("link", "link wants a group: `svrngs link <group>`"),
        ("share", "share wants a port: `svrngs share <port>`"),
        ("new house --forever", "unknown argument `--forever`"),
        ("new house extra", "unexpected argument `extra`"),
        ("link house --as Sam", "--as is a `new` and `join` flag"),
        ("join x --origin https://svrnme.sh/", "--origin is a `new` and `link` flag"),
        ("new house --origin svrnme.sh", "--origin `svrnme.sh` is not an http(s) address without a '#'"),
        ("new house --name wiki", "--name, --program, --pid, --limit, --refuse, --upload, --reads, --ask and --sign-in-with-svrngs are `share` flags"),
        ("join x --no-run --device", "unknown argument `--device`"),
        ("leave", "leave wants a group: `svrngs leave <group>`"),
        ("remove Bo", "remove wants --group: `svrngs remove <name> --group <group>`"),
        ("share 8080 --udp --tcp", "a port is lent as UDP or as TCP: give one of --udp and --tcp"),
        ("ask v1/groups", "ask wants a route on svrngs, then one JSON body or none: `svrngs ask /v1/groups`, or `svrngs ask <route> '<json>'` to post it there"),
        ("neww house", "unknown command `neww`"),
    ];
    let mut unsaid = Vec::new();
    for (typed, want) in wrong {
        let said = svrngs::cli::parse(argv(&typed.split(' ').collect::<Vec<_>>())).err();
        if said.as_deref() != Some(want) {
            unsaid.push(format!("`svrngs {typed}` says {said:?}\n not {want:?}"));
        }
    }
    assert!(unsaid.is_empty(), "{}", unsaid.join("\n"));
}

/// **What `new`, `link`, `join`, `unshare` and `trust` say once they have
/// done it, word for word** (help.txt): the link's day, that a new link
/// stops the last one letting anyone in, a device link's warning, and who
/// can now use a lend.
#[test]
fn the_main_path_verbs_say_what_they_did_in_their_own_words() {
    let key = ed25519_dalek::SigningKey::from_bytes(&[7; 32]).verifying_key();
    let seed = || svrngs::group::Seed::from_parts(name("house"), name("Sam"), key, [1; 16]);
    let link = || svrngs::cli::Printed {
        client: "svrngs://join/abc".into(),
        https: None,
        page: None,
    };
    let said = [
        (
            Said::Made { seed: seed(), link: link(), beside: vec![] },
            "Made house, with you as Sam.\nSend this link to the people you want in it. It works for a day, while this computer is on:\n\n  svrngs://join/abc\n",
        ),
        (
            Said::Linked { seed: seed(), link: link(), device: None },
            "A new link to house. Any link you sent before stops letting anyone new in; everyone it let in stays.\nIt works for a day, while this computer is on:\n\n  svrngs://join/abc\n",
        ),
        (
            Said::Linked { seed: seed(), link: link(), device: Some(svrngs_node::Person::from(name("Sam"))) },
            "A link that adds another computer or phone of yours to house: open it there, and it joins as you, Sam, asked no name. Send it to nobody else: whoever opens it joins as you. Any link you sent before stops letting anyone new in; everyone it let in stays.\nA computer or phone already in house on its own stays as it joined.\nIt works for a day, while this computer is on:\n\n  svrngs://join/abc\n",
        ),
        (Said::Joined { seed: seed(), person: name("Bo") }, "You're in house, as Bo.\n"),
        (Said::AlreadyIn(seed()), "You're in house already, on this computer.\n"),
        (Said::Unshared(lend("wiki")), "You no longer lend wiki.\n"),
        (Said::Narrowed(lend("wiki")), "Those groups cannot open wiki.\n"),
        (
            Said::Trusted(lend("wiki"), "Yard".into(), "Yard".into()),
            "wiki is open to Yard.\nYard can use wiki, as lent; they cannot see your files, your other programs, or who else borrows it. `svrngs unshare wiki --key \"Yard\"` stops them.\n",
        ),
        (Said::Untrusted(lend("wiki"), vec!["Yard".into(), "Lab".into()]), "A pass from Yard or Lab no longer opens wiki.\n"),
        (
            Said::Removal { group: name("house"), person: name("Bo"), outcome: O::Asked { decides: Some(name("Sam").into()) } },
            "You asked Sam to remove Bo from house. Bo stays in it until Sam does.\n",
        ),
    ];
    let mut unsaid = Vec::new();
    for (s, want) in said {
        let got = s.to_string();
        if got != want {
            unsaid.push(format!("says {got:?}\n not {want:?}"));
        }
    }
    assert!(unsaid.is_empty(), "{}", unsaid.join("\n"));
}

/// **The install line refuses what it can't use, before it fetches or
/// installs anything, saying what to paste** (web/install.sh; the
/// troubleshooting guide): a line missing its page, a `--relay` with no
/// name, an `--at` that is no group's place on the home page. Run as the
/// page serves it, with nothing but the system's own programs.
#[test]
fn the_install_line_refuses_a_line_it_cannot_use_in_its_words() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/install.sh");
    let wrong: [(&[&str], &str); 4] = [
        (&["svrngs://join/abc"], "paste the whole line from your group's page, its link included: it says where svrngs comes from."),
        (&["https://group.svrnme.sh/", "--relay"], "--relay wants the name the relay is reached at, as relay.example.org is."),
        (&["https://group.svrnme.sh/", "--relay", "relay.example.org", "--as"], "a relay takes --open and nothing else, not --as."),
        (&["https://group.svrnme.sh/", "--at", "/elsewhere"], "the local group destination must start with /#group-."),
    ];
    for (args, words) in wrong {
        let home = tempfile::tempdir().unwrap();
        let out = std::process::Command::new("sh")
            .arg(script)
            .args(args)
            .env_clear()
            .env("HOME", home.path())
            .env("PATH", "/usr/bin:/bin")
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1), "{args:?}: {out:?}");
        assert_eq!(text(&out.stderr), format!("svrngs: {words}\n"), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
        let left: Vec<_> = std::fs::read_dir(home.path()).unwrap().collect();
        assert!(left.is_empty(), "{args:?} put {left:?} in its home");
    }
}
