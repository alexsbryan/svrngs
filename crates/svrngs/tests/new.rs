//! `svrngs new` and `svrngs link` (PLAN §4, U2): parsing, help, refusals, build relays, and page-host checks; groups
//! and links are verbs/new.rs's.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
#[path = "common/made.rs"]
mod made;
use svrngs::cli::{self, Refusal, Refused, Unjudged, Verb};
use svrngs::group::{self, Name};
use svrngs_core::relay::Meeting;
use svrngs_node::invite::kept_page;
use svrngs_node::iroh::{RelayConfig, RelayUrl};
use svrngs_node::link::Origin;
use svrngs_node::node::Node;
use svrngs_node::SigningKey;

fn no_relay() -> RelayConfig {
    RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: false,
    }
}

async fn start(dir: &tempfile::TempDir) -> Node {
    Node::start(
        dir.path().to_path_buf(),
        SigningKey::from_bytes(&[1; 32]),
        &no_relay(),
        group::seed_text,
        "127.0.0.1:0".parse().unwrap(),
    )
    .await
    .expect("a node starts")
}

fn name(s: &str) -> Name {
    Name::parse(s).unwrap()
}

/// A link carries its issuer's home relay, lookup or not, so a phone's page opens it; else the build's first, else the
/// key alone (relay-park (c)).
#[test]
fn a_link_carries_its_issuer_s_relay_with_lookup_or_without() {
    let url = |u: &str| svrngs_core::relay::Url::parse(u).unwrap();
    let home = url("https://relay.example/");
    for n0_services in [true, false] {
        let relay = RelayConfig {
            relay_urls: vec!["https://relay.example./".into()],
            n0_services,
            loopback_only: false,
        };
        let said = format!("n0_services {n0_services}");
        let meeting = Meeting::of([], &relay.build(), &[]);
        assert_eq!(
            meeting.carried(Some(&home)),
            [home.clone()],
            "{said}: its home relay"
        );
        assert_eq!(
            meeting.carried(None),
            [home.clone()],
            "{said}: the build's first, dotless"
        );
    }
    assert!(Meeting::of([], &no_relay().build(), &[])
        .carried(None)
        .is_empty());
}

/// The build's relays, kept in no record or joiner's file (relay-park (c)): n0's four at n0's, svrngs's at svrngs's.
/// Plant: `RelayConfig::build`.
#[test]
fn the_build_s_relays_are_n0_s_at_n0_s_and_svrngs_s_at_svrngs_s() {
    let n0: Vec<RelayUrl> = svrngs_node::relay::n0_relays().urls();
    assert_eq!(n0.len(), 4, "control: n0's four, {n0:?}");
    let at_n0 = RelayConfig {
        relay_urls: Vec::new(),
        ..cli::reach(cli::MeetAt::N0)
    };
    for config in [cli::reach(cli::MeetAt::N0), at_n0] {
        assert_eq!(
            config.build(),
            n0.iter().cloned().map(Into::into).collect::<Vec<_>>()
        );
    }
    assert_eq!(
        cli::reach(cli::MeetAt::Svrngs).build(),
        [cli::DEFAULT_RELAY.parse().unwrap()]
    );
    assert!(no_relay().build().is_empty());
}

/// An unreadable group seed or origin is refused, never read as none kept (ARCH 6); none kept means only no file there
/// (#20).
#[test]
fn an_unreadable_seed_or_origin_is_refused_never_none() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(group::read_seed(dir.path()), Ok(None)));
    assert!(matches!(kept_page(dir.path()), Ok(None)));
    for file in ["seed.json", "origin"] {
        std::fs::create_dir(dir.path().join(file)).unwrap();
    }
    let refused = group::read_seed(dir.path())
        .expect_err("seed.json")
        .to_string();
    assert!(refused.contains("seed.json"), "{refused}");
    kept_page(dir.path()).expect_err("an origin that cannot be read is refused");
}

fn argv(s: &str) -> Vec<String> {
    std::iter::once("svrngs".to_string())
        .chain(s.split_whitespace().map(str::to_string))
        .collect()
}

#[test]
fn the_verbs_parse() {
    assert_eq!(cli::parse(argv("")).unwrap(), Verb::Run);
    assert_eq!(
        cli::parse(argv("new house --as Sam")).unwrap(),
        Verb::New {
            name: name("house"),
            person: Some(name("Sam")),
            origin: None,
            relays: Vec::new(),
        }
    );
    // --relay: the group's own, a name read as its https address
    // (relay-default (a)).
    for (typed, url) in [
        ("relay.example.org", "https://relay.example.org/"),
        ("https://relay.example.org./", "https://relay.example.org/"),
        ("http://127.0.0.1:3340", "http://127.0.0.1:3340/"),
    ] {
        let Verb::New { relays, .. } =
            cli::parse(argv(&format!("new house --relay {typed}"))).unwrap()
        else {
            panic!("new");
        };
        let said: Vec<String> = relays.iter().map(ToString::to_string).collect();
        assert_eq!(said, [url], "{typed}");
    }
    // Once for each relay the group meets at (relay fallbacks).
    let Verb::New { relays, .. } = cli::parse(argv(
        "new house --relay http://10.0.0.2:3340 --relay http://10.0.0.3:3340",
    ))
    .unwrap() else {
        panic!("new");
    };
    assert_eq!(relays.len(), 2);
    assert!(cli::parse(argv("new house --relay ::")).is_err());
    assert!(cli::parse(argv("join x --relay relay.example.org")).is_err());
    assert_eq!(
        cli::parse(argv("link house --origin https://links.example.org/")).unwrap(),
        Verb::Link {
            group: "house".into(),
            origin: Some(Origin::parse("https://links.example.org/").unwrap()),
            device: false,
            relays: Vec::new(),
        }
    );
    assert_eq!(
        cli::parse(argv("link house --device")).unwrap(),
        Verb::Link {
            group: "house".into(),
            origin: None,
            device: true,
            relays: Vec::new(),
        },
        "--device: a link for another device of yours (bash-devices)"
    );
    assert_eq!(
        cli::parse(argv("link house")).unwrap(),
        Verb::Link {
            group: "house".into(),
            origin: None,
            device: false,
            relays: Vec::new(),
        },
        "no --origin is the group's own, not the default"
    );
    assert_eq!(cli::parse(argv("--help")).unwrap(), Verb::Help);
}

/// `--help` opens with how to build an app, and `guide` prints docs/guide/build.md whole (EXTENSION_POINT.md §7, G4,
/// G6). Plant: 25444fb6's help.
#[test]
fn the_help_opens_with_how_to_build_an_app_and_the_guide_prints_whole() {
    let opening = cli::USAGE.split("\n\n").nth(1).unwrap();
    for said in [
        "~/svrngs/<group>/apps/<name>/index.html",
        "fetch('svrngs/acts')",
        "goes to every member",
        "for good",
        "(`svrngs new`)",
        "`svrngs guide`",
    ] {
        assert!(
            opening.contains(said),
            "the help's opening lacks {said}: {opening}"
        );
    }
    assert_eq!(cli::parse(argv("guide")).unwrap(), Verb::Guide);
    assert_eq!(
        cli::parse(argv("pack apps")).unwrap(),
        Verb::Pack("apps".into())
    );
    let printed = std::process::Command::new(env!("CARGO_BIN_EXE_svrngs"))
        .arg("guide")
        .output()
        .unwrap();
    assert!(printed.status.success(), "{printed:?}");
    let guide = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/guide/build.md");
    let guide = std::fs::read_to_string(guide).unwrap();
    assert_eq!(String::from_utf8(printed.stdout).unwrap(), guide);
}

/// Every one of these is a guess some hand-rolled parser has made: a
/// missing value, an unknown flag, a flag on the wrong verb, a typo'd verb.
#[test]
fn a_wrong_argument_is_an_error_not_a_guess() {
    for wrong in [
        "new",
        "link",
        "new house --as",
        "new house --forever",
        "link house --as Sam",
        "new house extra",
        "new house --origin svrnme.sh",
        "neww house",
    ] {
        assert!(cli::parse(argv(wrong)).is_err(), "{wrong}");
    }
}

/// Nothing a refusal of `new` or `link` says uses a word DESIGN §1 keeps
/// from people.
#[test]
fn refusals_use_only_a_persons_words() {
    let refusals = [
        Refusal::Unjudged(Unjudged::NoDataDir),
        Refusal::Refused(Refused::Busy("/home/sam/.svrngs/lock".into())),
        Refusal::Unjudged(Unjudged::Start),
        Refusal::Refused(Refused::NoName(name("house"))),
        Refusal::Unjudged(Unjudged::Keep("house".into())),
        Refusal::Refused(Refused::NoGroup("work".into())),
        Refusal::Refused(Refused::Ambiguous {
            name: "house".into(),
            ids: vec!["3f2a91c0".into()],
        }),
        Refusal::Refused(Refused::NotIn(name("house"))),
    ];
    // This computer's key, too short to read, refused with its file named;
    // the temporary directory's own name is not the command's to choose.
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(svrngs::identity::NODE_KEY_FILE), b"short").unwrap();
    let unreadable = svrngs::identity::load_or_generate_node_key(dir.path()).unwrap_err();
    let refusals = refusals
        .into_iter()
        .chain([Refusal::Unjudged(Unjudged::Key(unreadable))]);
    for r in refusals {
        let said = r
            .to_string()
            .replace(&dir.path().display().to_string(), "")
            .to_lowercase();
        for word in ["ring", "member", "key", "sync", "journal", "node", "relay"] {
            assert!(!said.contains(word), "{said:?} says {word}");
        }
    }
}

/// A stand-in page host on 127.0.0.1 at `localhost`, every name of which resolves here: the page at `localhost`, what
/// `elsewhere` says elsewhere.
async fn page_host(elsewhere: Elsewhere) -> Origin {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    const PAGE: &str = "<!doctype html><title>the group's page</title>";
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut conn, _)) = listener.accept().await {
            tokio::spawn(async move {
                let (mut head, mut buf) = (Vec::new(), [0u8; 1024]);
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    match conn.read(&mut buf).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => head.extend_from_slice(&buf[..n]),
                    }
                }
                let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
                let at_page = head.contains(&format!("\r\nhost: localhost:{port}\r\n"));
                let (status, body) = match (at_page, elsewhere) {
                    (true, _) | (false, Elsewhere::Page) => ("200 OK", PAGE),
                    (false, Elsewhere::Other) => ("200 OK", "<!doctype html>another site"),
                    (false, Elsewhere::Nothing) => ("404 Not Found", ""),
                };
                let answer = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = conn.write_all(answer.as_bytes()).await;
            });
        }
    });
    Origin::parse(&format!("http://localhost:{port}/")).unwrap()
}

/// A page refused for giving no app an address of its own, the reason
/// saying what its host must do.
#[track_caller]
fn no_app_address(refused: &Refusal) {
    assert!(
        matches!(refused, Refusal::Refused(Refused::NoAppAddress(_))),
        "{refused}"
    );
    assert_eq!(refused.exit_code(), 1);
    let said = refused.to_string();
    assert!(
        said.contains("serves your page at every name under it"),
        "the refusal says what the host must do: {said}"
    );
}

/// What a stand-in page host serves at a name other than its own.
#[derive(Debug, Clone, Copy)]
enum Elsewhere {
    Page,
    Other,
    Nothing,
}

/// Apps get their own address only where every name serves the page; else refused, saying what the host must do (u5-10;
/// DESIGN §7). Plant: resolve-only.
#[tokio::test]
async fn each_app_opens_at_its_own_address_only_where_the_page_opens_there() {
    let host = page_host(Elsewhere::Page).await;
    assert_eq!(
        cli::checked_page(Some(host.clone())).await.unwrap(),
        Some(host)
    );
    for elsewhere in [Elsewhere::Other, Elsewhere::Nothing] {
        let refused = cli::checked_page(Some(page_host(elsewhere).await)).await;
        let Err(refused) = refused else {
            panic!("a host serving {elsewhere:?} at other names is refused: {refused:?}")
        };
        no_app_address(&refused);
    }
}

/// A page origin serving every name opens apps at their own addresses; one with no names is refused; one not serving
/// the page, not judged (u5-2).
#[tokio::test]
async fn a_page_origin_says_where_its_apps_open_or_is_refused() {
    let page = |raw: &str| Some(Origin::parse(raw).unwrap());
    let ours = cli::checked_page(Some(page_host(Elsewhere::Page).await))
        .await
        .unwrap()
        .expect("a page given is a page checked");
    let at = ours
        .as_str()
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_string();

    let refused = cli::checked_page(page("http://127.0.0.1:8123/"))
        .await
        .unwrap_err();
    no_app_address(&refused);
    let away = cli::checked_page(page("https://nowhere.invalid/"))
        .await
        .unwrap_err();
    assert!(
        matches!(away, Refusal::Unjudged(Unjudged::CannotCheck(_))),
        "{away}"
    );
    assert_eq!(away.exit_code(), 3);

    let dir = tempfile::tempdir().unwrap();
    let node = start(&dir).await;
    let (_, own) = made::new_group(&node, name("house"), name("Sam"), Some(&ours), &[])
        .await
        .unwrap();
    let https = own.https.clone().unwrap();
    assert!(
        https.starts_with(&format!("{}#", ours.as_str())) && !https.contains('~'),
        "the link carries nothing more: {https}"
    );
    assert!(
        own.to_string().contains(&format!(
            "each app opens at an address of its own under {at}"
        )),
        "{own}"
    );
    let (_, again, _) = made::link_to(&node, "house", None, false, &[])
        .await
        .unwrap();
    assert!(
        again
            .https
            .clone()
            .unwrap()
            .starts_with(&format!("{}#", ours.as_str())),
        "kept for the next link: {again}"
    );
    for said in [own.to_string(), refused.to_string(), away.to_string()] {
        for word in svrngs_node::link::KEPT_WORDS {
            assert!(!said.to_lowercase().contains(word), "{said:?} says {word}");
        }
    }
    node.endpoint().close().await;
}

/// `link --origin` is asked of svrngs running here, said as `new --origin` says, the page kept for the next link (C1
/// (c)). Plant: `Asking::linked`.
#[tokio::test]
async fn link_origin_is_asked_of_svrngs_running_here() {
    let page = page_host(Elsewhere::Page).await;
    let at = page.as_str().trim_start_matches("http://");
    let at = at.trim_end_matches('/').to_string();
    let dir = tempfile::tempdir().unwrap();
    let node = start(&dir).await;
    made::new_group(&node, name("house"), name("Sam"), None, &[])
        .await
        .expect("Sam makes house, with no page");
    let asked = Verb::Link {
        group: "house".into(),
        origin: Some(page.clone()),
        device: false,
        relays: Vec::new(),
    };
    let said = cli::asked(&dir.path().to_path_buf(), asked, &no_relay()).await;
    let said = said.expect("svrngs running here makes the link");
    let on_page = format!("\n  {}#", page.as_str());
    assert!(
        said.contains(&on_page),
        "its https link on the page: {said}"
    );
    let apps = format!("each app opens at an address of its own under {at}");
    assert!(said.contains(&apps), "{said}");
    let (_, again, _) = made::link_to(&node, "house", None, false, &[])
        .await
        .unwrap();
    let https = again.https.unwrap_or_default();
    assert!(
        https.starts_with(&format!("{}#", page.as_str())),
        "kept: {https}"
    );
    node.endpoint().close().await;
}

/// `room` names one or more lends, else errors, and says who can open each in the home page's wording (u6-1; room.rs
/// `Served::said`), no DESIGN §1 word.
#[test]
fn room_names_lends_and_says_who_can_open_them() {
    let lend = |n: &str| svrngs_node::lend::LendName::parse(n).unwrap();
    assert_eq!(
        cli::parse(argv("room jellyfin music")).unwrap(),
        Verb::Room(vec![lend("jellyfin"), lend("music")])
    );
    for wrong in [
        "room",
        "room jelly/fin",
        "room jellyfin --as Sam",
        "share 8096 extra",
    ] {
        assert!(cli::parse(argv(wrong)).is_err(), "{wrong}");
    }
    let served: svrngs_node::room::Served =
        serde_json::from_value(serde_json::json!({ "at": "192.168.1.4:45053" })).unwrap();
    let on = svrngs_node::room::InRoom {
        person: Some(svrngs_node::Person::parse("sam").unwrap()),
        key: "ab".repeat(32),
        name: lend("jellyfin"),
        served,
        said: served.said(),
    };
    let said = cli::Said::Room(vec![on]).to_string();
    assert!(
        said.contains(
            "sam's jellyfin: Type http://192.168.1.4:45053/ into an app or a browser on a device on this WiFi"
        ),
        "{said}"
    );
    println!("{said}");
    let refusals = [Refusal::Refused(Refused::Said(
        "nobody in your groups lends jellyfin to this computer now".into(),
    ))];
    for line in refusals.iter().map(ToString::to_string).chain([said]) {
        let lower = line.to_lowercase();
        for word in ["ring", "member", "key", "sync", "journal", "node", "relay"] {
            assert!(!lower.contains(word), "{line:?} says {word}");
        }
    }
}

/// **`svrngs pack apps` prints the pack a debug build reads from its checkout**, as the release's get/pack.json.
/// Plant: a pack of no apps.
#[test]
fn svrngs_pack_prints_the_pack_its_checkout_lists() {
    let apps = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps");
    let printed = std::process::Command::new(env!("CARGO_BIN_EXE_svrngs"))
        .args(["pack", apps])
        .output()
        .unwrap();
    assert!(printed.status.success(), "{printed:?}");
    let pack: svrngs_node::pack::Pack = serde_json::from_slice(&printed.stdout).unwrap();
    let made = svrngs_node::pack::made(std::path::Path::new(apps), env!("CARGO_PKG_VERSION"));
    assert_eq!(pack, made.unwrap());
    assert!(!pack.apps.is_empty(), "the checkout lists its examples");
}
