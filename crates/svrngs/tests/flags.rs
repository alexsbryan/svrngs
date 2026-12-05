//! The flags that take a value (#147): each reads the next argument as its
//! value, and nothing else does.

use svrngs::cli;

fn argv(args: &[&str]) -> Vec<String> {
    std::iter::once("svrngs")
        .chain(args.iter().copied())
        .map(String::from)
        .collect()
}

/// **Each flag taking a value wants one, and an argument that is no flag
/// takes none** (#147): every one of the fourteen, last on the line, is
/// refused as wanting a value; and an empty argument before a word leaves
/// the word unexpected, never read as the empty argument's value. Red on
/// the plant the finding names, a doubled space in the space-joined string
/// the flags were kept in: the empty string among the flags, so `""` took
/// `x` as its value.
#[test]
fn each_flag_taking_a_value_wants_one_and_no_other_argument_takes_one() {
    let valued = [
        "--as",
        "--origin",
        "--name",
        "--program",
        "--kind",
        "--limit",
        "--refuse",
        "--upload",
        "--reads",
        "--sign-in",
        "--folder",
        "--group",
        "--ask",
        "--pid",
    ];
    for flag in valued {
        let said = cli::parse(argv(&["share", "8080", flag]));
        assert_eq!(said.err(), Some(format!("{flag} wants a value")), "{flag}");
    }
    let said = cli::parse(argv(&["share", "", "x"]));
    assert_eq!(said.err(), Some("unexpected argument `x`".to_string()));
}

#[test]
fn update_is_a_verb_of_its_own_and_says_which_verdict_it_reached() {
    assert_eq!(cli::parse(argv(&["update"])), Ok(cli::Verb::Update));
    assert_eq!(cli::parse(argv(&["restart"])), Ok(cli::Verb::Restart));
    use svrngs_node::update::UpdateError;
    assert_eq!(cli::Refusal::Update(UpdateError::NoPage).exit_code(), 3);
    assert_eq!(cli::Refusal::Update(UpdateError::Mismatch).exit_code(), 1);
    // A release refused for its signature is a refusal; a page with no such
    // file, a precondition absent.
    let unsigned = UpdateError::Unsigned("group.svrnme.sh".into());
    assert_eq!(cli::Refusal::Update(unsigned).exit_code(), 1);
    assert_eq!(cli::Refusal::Update(UpdateError::Missing).exit_code(), 3);
}

/// **Each refusal exits as it always has: 1 refused, 3 could-not-judge**
/// (cli.rs's module docs, "Exit codes"): every one but `Update`, whose
/// verdict `update_is_a_verb_of_its_own_and_says_which_verdict_it_reached`
/// pins. Red on the plant of any one moved to the other code.
#[test]
fn every_refusal_keeps_its_exit_code() {
    use cli::{Refused as R, Unjudged as U};
    use std::path::PathBuf;
    let port = std::num::NonZeroU16::new(8080).unwrap();
    let name = || svrngs::group::Name::parse("house").unwrap();
    let lend = || svrngs_node::lend::LendName::parse("wiki").unwrap();
    let io = || std::io::Error::other("planted");
    let path = || PathBuf::from("/home/sam/.svrngs/lock");
    let at = std::net::SocketAddr::from(([127, 0, 0, 1], 9000));
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(svrngs::identity::NODE_KEY_FILE), b"short").unwrap();
    let key = svrngs::identity::load_or_generate_node_key(dir.path()).unwrap_err();
    let refused = [
        R::NoName(name()),
        R::NoNameToJoin,
        R::LinkRefused,
        R::NameTaken {
            holder: name(),
            group: name(),
        },
        R::Left(name()),
        R::NoGroup("work".into()),
        R::MadeOlder(name()),
        R::Ambiguous {
            name: "house".into(),
            ids: vec!["3f2a91c0".into()],
        },
        R::NotIn(name()),
        R::Share(svrngs::share::ShareRefusal::NoKind(port)),
        R::NotLent {
            name: lend(),
            lent: vec![],
        },
        R::NoAppAddress("https://svrnme.sh".into()),
        R::Said("no".into()),
        R::Folder("no".into()),
        R::RelayForNobody,
        R::Unstopped(path()),
        R::Stuck("no".into()),
        R::Newer("1.14.0".into()),
        R::Older,
        R::Readers(lend(), "no".into()),
        R::Busy(path()),
        R::Unproven("http://127.0.0.1:1".into()),
        R::Unrestarted("http://127.0.0.1:1".into()),
    ];
    let unjudged = [
        U::NoDataDir,
        U::DataDir(path(), io()),
        U::Key(key),
        U::Start,
        U::Taken(at, path()),
        U::Api(svrngs_node::api::ApiError::NoAddress(path())),
        U::IssuerAway,
        U::Prompt(io()),
        U::SignIn(svrngs_node::oidc::KeyFailure::Store(path(), io())),
        U::CannotCheck("https://svrnme.sh".into()),
        U::NotRunning,
        U::Unopened("no".into()),
        U::Unanswered("http://127.0.0.1:1".into()),
        U::Unchanged(name()),
        U::RelayStart("no".into()),
        U::GroupsUnread("no".into()),
        U::Keep("house".into()),
    ];
    let refused = refused.map(cli::Refusal::from);
    let unjudged = unjudged.map(cli::Refusal::from);
    for (code, each) in [(1, Vec::from(refused)), (3, Vec::from(unjudged))] {
        for r in each {
            assert_eq!(r.exit_code(), code, "{r:?}");
        }
    }
}

/// `svrngs rules <name>` takes every word after the name as typed, for the
/// keeper to read, which alone knows its flags; and with no name it says
/// what it wants, as `run` does. Planted, watched failing: the name taken
/// as the first of the flags.
#[test]
fn rules_takes_its_words_as_typed_and_wants_a_name() {
    let typed = [
        "rules", "coder", "--cores", "0.5", "--memory", "none", "--json",
    ];
    let rest = typed[2..].iter().map(|w| w.to_string()).collect();
    assert_eq!(
        cli::parse(argv(&typed)),
        Ok(cli::Verb::Rules("coder".into(), rest))
    );
    assert_eq!(
        cli::parse(argv(&["rules", "coder"])),
        Ok(cli::Verb::Rules("coder".into(), Vec::new()))
    );
    assert_eq!(
        cli::parse(argv(&["rules"])).unwrap_err(),
        "rules wants a name: `svrngs rules <name> [--first on|off] [--cores <n>|none] [--memory <size>|none]`"
    );
}

/// `svrngs keep <port> -- <command>` takes every word after the port as
/// typed, the command's own flags too, since svrngs's flags never reach it;
/// and a port nothing is lent on is refused, saying how to lend it first,
/// before the keeper is asked. Planted, watched failing: the `--` taken as
/// svrngs's own and dropped.
#[tokio::test]
async fn keep_takes_the_command_as_typed_and_refuses_a_port_nothing_is_lent_on() {
    let typed = [
        "keep",
        "8102",
        "--",
        "llama-server",
        "--port",
        "8102",
        "--name",
        "x",
    ];
    let verb = cli::parse(argv(&typed)).unwrap();
    let rest = typed[2..].iter().map(|w| w.to_string()).collect();
    assert_eq!(verb, cli::Verb::Keep("8102".into(), rest));
    let dir = tempfile::tempdir().unwrap();
    let relay = svrngs_node::iroh::RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: true,
    };
    let refused = cli::answer(verb, &dir.path().to_path_buf(), &relay)
        .await
        .unwrap_err();
    assert_eq!(refused.exit_code(), 1, "{refused}");
    assert_eq!(
        refused.to_string(),
        "Nothing is lent on port 8102 here. Lend it first on your home page (`svrngs open`), under Apps on this computer, then run this again."
    );
}

/// **`unshare` and `approve` each read the lend they name first**: none
/// named is refused with the verb's own usage, a name no lend can have
/// with what a name is, and a name is read as that lend.
#[test]
fn unshare_and_approve_each_want_a_lend_named() {
    for verb in ["unshare", "approve"] {
        let usage = format!("{verb} wants a name: `svrngs {verb} <name>`");
        assert_eq!(cli::parse(argv(&[verb])).err(), Some(usage), "{verb}");
        let bad = cli::parse(argv(&[verb, "a/b"])).err();
        let what = "`a/b` is not a name: letters, digits, - and _ only";
        assert_eq!(bad.as_deref(), Some(what), "{verb}");
    }
    let named = |args: &[&str]| match cli::parse(argv(args)) {
        Ok(cli::Verb::Unshare(name, groups, _)) => format!("unshare {name} {groups:?}"),
        Ok(cli::Verb::Approve(name, ..)) => format!("approve {name}"),
        other => format!("{other:?}"),
    };
    let film = named(&["unshare", "film", "--group", "house"]);
    assert_eq!(film, r#"unshare film ["house"]"#);
    assert_eq!(named(&["approve", "film"]), "approve film");
}
