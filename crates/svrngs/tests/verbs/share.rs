//! `svrngs share` and `unshare` on the wire: share.rs's claims whose
//! decision is `cli::audience_of`'s, `svrngs_node::lend::declare`'s or `cli::unshare`'s
//! over groups `made::new_group` made (docs/seams.tsv). The port a lend
//! names is said to listen by the probe `share::lend_of` is handed, so no
//! service answers on it; that a port is probed is share.rs's.

use crate::made;
use std::num::NonZeroU16;

use svrngs::cli::{self, Refusal, Refused, Said, Unjudged};
use svrngs::share::{self, Share};
use svrngs_node::lend::Program as LentProgram;
use svrngs_node::node::Wire;

use crate::{computer, name, no_relay};

/// Sam's password for Sam's own service: Jellyfin 12's form.
const SECRET: &str = r#"MediaBrowser Token="sams-own-1234""#;

/// The port Sam's pad is lent at, nothing listening there.
const PAD: u16 = 8123;

/// What `svrngs share <port> --kind <kind>` asks, nothing else said.
fn share_of(port: u16, kind: &str) -> Share {
    Share {
        port: NonZeroU16::new(port).unwrap(),
        name: None,
        kind: Some(LentProgram::parse(kind).unwrap()),
        limit: None,
        refused: Vec::new(),
        upload: None,
        reads: Vec::new(),
        asks: None,
        sign_in: false,
        readers: false,
        raw: None,
        audience: svrngs_node::lend::Audience::Legacy,
        pid: None,
        replace: false,
    }
}

/// Who can open a lend is said, never assumed (LENDING_SCOPE §"User
/// interface and commands"): `share` with no `--group` lends to no group,
/// never to all; each `--group` is a group held here, by name, kept by its
/// id; `unshare --group` takes only that group from the audience, its
/// secret kept, and bare `unshare` still withdraws it. Planted: no
/// `--group` read as the legacy lend, paused, the checkpoint's parse.
#[tokio::test(flavor = "multi_thread")]
async fn a_share_names_who_can_open_it_and_unshare_takes_one_group_away() {
    use svrngs_node::lend::{self, Audience};
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let mut seeds = Vec::new();
    for group in ["house", "trip"] {
        let made = made::new_group(&sam.node, name(group), name("Sam"), None, &[]);
        seeds.push(made.await.expect("Sam makes the group").0.id());
    }
    let dir = sam.dir.path();
    let (none, no_names) = cli::audience_of(dir, &[]).unwrap();
    assert_eq!(none, Audience::Selected(Vec::new()));
    assert!(no_names.is_empty());
    let named = |g: &[&str]| g.iter().map(|g| g.to_string()).collect::<Vec<_>>();
    let (both, names) = cli::audience_of(dir, &named(&["house", "trip"])).unwrap();
    assert_eq!(both, Audience::Selected(seeds.clone()));
    let (reversed, reversed_names) = cli::audience_of(dir, &named(&["trip", "house"])).unwrap();
    assert_eq!(
        reversed,
        Audience::Selected(seeds.iter().rev().cloned().collect())
    );
    assert_eq!(names, reversed_names);
    let yard = cli::audience_of(dir, &named(&["yard"]));
    assert!(
        matches!(yard, Err(Refusal::Refused(Refused::NoGroup(_)))),
        "{yard:?}"
    );

    let asked = Share {
        audience: both,
        ..share_of(PAD, "pad")
    };
    let mut pad = share::lend_of(&asked, None, "").unwrap();
    svrngs_node::node::approve(&mut pad);
    svrngs_node::lend::declare(dir, &pad, Some((svrngs_node::lend::SECRET_HEADER, SECRET)))
        .unwrap();
    let here = dir.to_path_buf();
    let narrowed = cli::unshare(&here, &pad.name, &named(&["trip"]))
        .await
        .unwrap();
    assert_eq!(narrowed, Said::Narrowed(pad.name.clone()));
    let kept = lend::read(dir, &pad.name).unwrap().unwrap();
    assert_eq!(
        kept.terms.audience,
        Audience::Selected(vec![seeds[0].clone()])
    );
    let secret = svrngs_node::declared::read_declared_in(&lend::secret_dir(dir, &pad.name));
    assert!(secret.iter().any(|(_, v)| v == SECRET), "{secret:?}");
    let gone = cli::unshare(&here, &pad.name, &[]).await.unwrap();
    assert_eq!(gone, Said::Unshared(pad.name.clone()));
}

/// Two groups of one name never share a grant (LENDING_SCOPE §"Policy and
/// representation": a duplicate display name must not retarget it): Sam
/// holds two called House. `--group House` is refused as ambiguous, naming
/// both ids' starts; the start of one's id chooses that one alone, and the
/// declaration keeps its id, which a rename or a third House never moves.
/// Planted: a name read as the first group that has it.
#[tokio::test(flavor = "multi_thread")]
async fn two_groups_of_one_name_are_chosen_by_id_never_by_name() {
    use svrngs_node::lend::Audience;
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let mut ids = Vec::new();
    for _ in 0..2 {
        let made = made::new_group(&sam.node, name("House"), name("Sam"), None, &[]);
        ids.push(made.await.expect("Sam makes a House").0.id());
    }
    let dir = sam.dir.path();
    let both = cli::audience_of(dir, &["House".to_string()]);
    assert!(
        matches!(&both, Err(Refusal::Refused(Refused::Ambiguous { ids: i, .. })) if i.len() == 2),
        "{both:?}"
    );
    let (second, _) = cli::audience_of(dir, &[ids[1][..8].to_string()]).unwrap();
    assert_eq!(second, Audience::Selected(vec![ids[1].clone()]));
}

/// `unshare --group` on a legacy lend, which a start now lends to its
/// computer's groups, so only one made since: that group cannot open it, and
/// the words say that, not that a change was made (audit F12). It still
/// needs selection.
#[tokio::test(flavor = "multi_thread")]
async fn unshare_a_group_from_a_legacy_lend_leaves_it_lent_to_none() {
    use svrngs_node::lend::{self, Audience};
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let made = made::new_group(&sam.node, name("house"), name("Sam"), None, &[]);
    made.await.expect("Sam makes house");
    let mut pad = share::lend_of(&share_of(PAD, "pad"), None, "").unwrap();
    svrngs_node::node::approve(&mut pad);
    svrngs_node::lend::declare(sam.dir.path(), &pad, None).unwrap();
    let house = ["house".to_string()];
    let said = cli::unshare(&sam.dir.path().to_path_buf(), &pad.name, &house).await;
    said.expect("true already: a legacy lend reaches no group");
    let kept = lend::read(sam.dir.path(), &pad.name).unwrap().unwrap();
    assert_eq!(kept.terms.audience, Audience::Legacy);
}

/// **A lend stopped is closed to this WiFi, so one lent again under its
/// name is not served there** (DESIGN §3, "The room", call 3), by each way
/// to stop it. As Sam's svrngs starts, his room.json has his pad on, and
/// Ana's pad, which he opened to his WiFi too, each at a network whose
/// router is 02:00:5e:00:53:01, so nothing binds here whatever this host's
/// network reads. With svrngs running, the home page's Stop, then `svrngs
/// unshare pad`, which asks it, each turn his pad off at the room's owner
/// before withdrawing it, and Sam lends pad again: `/v1/room`, as the home
/// page and `svrngs room` read it, has Ana's pad alone, so his is served on
/// no network, and so has room.json, which a restart reads. With svrngs
/// stopped, `unshare` turns it off through the room's own owner, run for
/// that one turn, and svrngs started again has none of Sam's either.
/// Planted, watched failing in each part, Sam's pad lent again still on:
/// the home page's Stop as `lend::withdraw` alone (home.rs `change`);
/// `unshare` with svrngs running asking it nothing (cli.rs `withdrawn`);
/// and with svrngs stopped telling no owner (room/owner.rs
/// `withdraw_stopped`).
#[tokio::test(flavor = "multi_thread")]
async fn a_lend_stopped_is_closed_to_this_wifi_and_lent_again_is_not_served_there() {
    use serde_json::{json, Value};
    use svrngs_node::{actor_of, node::Node, room, SigningKey};
    let key = SigningKey::from_bytes(&[7; 32]);
    let (sams, anas) = (actor_of(&key), actor_of(&SigningKey::from_bytes(&[8; 32])));
    let dir = tempfile::tempdir().unwrap();
    // This computer's key, where the command reads it.
    std::fs::write(
        dir.path().join(svrngs::identity::NODE_KEY_FILE),
        key.to_bytes(),
    )
    .unwrap();
    let kept = dir.path().join(room::ROOM_FILE);
    let both_on = || {
        let on = [&sams, &anas]
            .map(|k| json!({ "key": k, "name": "pad", "network": "02:00:5e:00:53:01" }));
        std::fs::write(&kept, json!(on).to_string()).unwrap();
    };
    let keys = |room: &str| -> Vec<String> {
        let room: Vec<Value> = serde_json::from_str(room).unwrap_or_else(|_| panic!("{room}"));
        room.iter()
            .map(|r| format!("{}/{}", r["key"].as_str().unwrap(), r["name"]))
            .collect()
    };
    let (sam_pad, ana_pad) = (format!("{sams}/\"pad\""), format!("{anas}/\"pad\""));
    let start = async |wire: &Wire, dir: tempfile::TempDir| {
        let node = Node::on_wire(
            wire,
            dir.path().to_path_buf(),
            key.clone(),
            svrngs::group::seed_text,
        );
        let node = node.await.expect("Sam's svrngs starts over the data dir");
        crate::Computer {
            node,
            key: key.clone(),
            dir,
        }
    };
    let room_of = async |node: &Node| {
        let (status, room) = crate::ask(node, "GET", room::ROUTE, &Value::Null).await;
        assert_eq!(status, 200, "{room}");
        keys(&room)
    };
    let mut pad = share::lend_of(&share_of(PAD, "pad"), None, "").unwrap();
    svrngs_node::node::approve(&mut pad);
    let lent_again = async |sam: &crate::Computer, how: &str| {
        svrngs_node::lend::declare(sam.dir.path(), &pad, None).unwrap();
        assert_eq!(
            room_of(&sam.node).await,
            [ana_pad.clone()],
            "{how}: Sam's lent again is on"
        );
        let on = keys(&std::fs::read_to_string(&kept).unwrap());
        assert_eq!(on, [ana_pad.clone()], "{how}: Sam's lent again is kept on");
    };

    // ── The home page's Stop, svrngs running.
    both_on();
    let wire = Wire::default();
    let sam = start(&wire, dir).await;
    svrngs_node::lend::declare(sam.dir.path(), &pad, None).unwrap();
    assert_eq!(
        room_of(&sam.node).await,
        [sam_pad.clone(), ana_pad.clone()],
        "both on"
    );
    let stop = json!({ "lend": "pad", "to": "stop" });
    let (stopped, said) = crate::home::paged(&sam.node, "POST", "/lent", stop).await;
    assert_eq!(stopped, axum::http::StatusCode::NO_CONTENT, "{said}");
    lent_again(&sam, "the home page's Stop").await;

    // ── `svrngs unshare`, svrngs running: its lock held, as `svrngs` holds it.
    let crate::Computer { node, dir, .. } = sam;
    drop(node);
    both_on();
    let wire = Wire::default();
    let sam = start(&wire, dir).await;
    let held = cli::claim(sam.dir.path()).expect("svrngs holds the data dir");
    assert_eq!(
        room_of(&sam.node).await,
        [sam_pad.clone(), ana_pad.clone()],
        "both on again"
    );
    let stopped = cli::unshare(&crate::Running(&sam), &pad.name, &[]).await;
    assert_eq!(stopped.unwrap(), Said::Unshared(pad.name.clone()));
    lent_again(&sam, "`svrngs unshare`, svrngs running").await;

    // ── `svrngs unshare`, svrngs stopped: nothing holds the data dir or owns its room.
    let crate::Computer { node, dir, .. } = sam;
    drop((node, held));
    both_on();
    let stopped = cli::unshare(&dir.path().to_path_buf(), &pad.name, &[]).await;
    assert_eq!(stopped.unwrap(), Said::Unshared(pad.name.clone()));
    svrngs_node::lend::declare(dir.path(), &pad, None).unwrap();
    let wire = Wire::default();
    let sam = start(&wire, dir).await;
    let on = (
        room_of(&sam.node).await,
        keys(&std::fs::read_to_string(&kept).unwrap()),
    );
    assert_eq!(
        on,
        (vec![ana_pad.clone()], vec![ana_pad]),
        "`svrngs unshare`, svrngs stopped"
    );
}

/// **A folder is synced by asking svrngs running here, in one group**
/// (gf-1, sy-1, syp-4): `share --folder <dir> --group <group>` takes the
/// folder's absolute path and the group as typed, and only `share` takes
/// `--folder`, never without `--group` (a folder is one group's); asked
/// through `cli::Here` of the running node's routes, a group it does not
/// hold is refused by name and one it holds is answered; with no svrngs
/// running here (the product's `Here` over a data dir that wrote no API)
/// the ask is refused as a precondition absent, never answered empty.
/// Watched failing on two plants: the folder route's answer read as
/// refused whatever it said (cli.rs `folder`), and the route answering a
/// held group 409 (folder.rs `ask`).
#[tokio::test]
async fn a_folder_is_synced_by_asking_svrngs_running_here() {
    use svrngs::cli::Verb;
    let argv = |rest: &[&str]| {
        std::iter::once("svrngs".to_string())
            .chain(rest.iter().map(|s| s.to_string()))
            .collect::<Vec<_>>()
    };
    let cwd = std::env::current_dir().unwrap();
    assert_eq!(
        cli::parse(argv(&["share", "--folder", "films", "--group", "house"])),
        Ok(Verb::Folder {
            dir: cwd.join("films"),
            group: "house".into()
        })
    );
    assert!(cli::parse(argv(&["share", "--folder", "films"])).is_err());
    assert!(cli::parse(argv(&["share", "--folder", "films", "--both-ways"])).is_err());
    assert!(cli::parse(argv(&["share", "--group", "house"])).is_err());
    assert!(cli::parse(argv(&["unshare", "--folder", "films"])).is_err());
    assert!(cli::parse(argv(&["link", "x", "--folder", "films"])).is_err());

    let wire = Wire::default();
    let sam = computer(&wire, 5).await;
    let relay = no_relay();
    let films = tempfile::tempdir().unwrap();
    let folder = |group: &str| Verb::Folder {
        dir: films.path().to_path_buf(),
        group: group.into(),
    };
    made::new_group(&sam.node, name("house"), name("Sam"), None, &[])
        .await
        .unwrap();
    let running = crate::Running(&sam);
    let nope = cli::answer(folder("nope"), &running, &relay).await;
    assert!(
        matches!(&nope, Err(Refusal::Refused(Refused::NoGroup(g))) if g == "nope"),
        "{nope:?}"
    );
    let synced = cli::answer(folder("house"), &running, &relay).await;
    assert!(synced.is_ok(), "{synced:?}");

    let away = sam.dir.path().to_path_buf();
    let refused = cli::answer(folder("house"), &away, &relay).await;
    assert!(
        matches!(refused, Err(Refusal::Unjudged(Unjudged::NotRunning))),
        "{refused:?}"
    );
    assert_eq!(refused.unwrap_err().exit_code(), 3);
}

/// `unshare` of a name nothing is lent by says what is lent, or nothing
/// more when nothing is.
#[test]
fn unshare_of_nothing_lent_says_what_is() {
    let lend = |n: &str| svrngs_node::lend::LendName::parse(n).unwrap();
    let said = |lent: Vec<_>| {
        Refusal::Refused(Refused::NotLent {
            name: lend("pad"),
            lent,
        })
        .to_string()
    };
    assert_eq!(
        said(vec![]),
        "you lend nothing called pad from this computer"
    );
    assert_eq!(
        said(vec![lend("films"), lend("tea")]),
        "you lend nothing called pad from this computer; you lend films, tea"
    );
}

/// Sam's computer on `wire` holding Lab, its folder placed, its svrngs
/// running: the data dir's lock held and its API's address written, as
/// `svrngs` keeps them.
async fn sams_lab(wire: &Wire) -> (crate::Computer, std::fs::File) {
    let sam = computer(wire, 5).await;
    let made = made::new_group(&sam.node, name("Lab"), name("Sam"), None, &[]);
    let (lab, _) = made.await.expect("Sam makes Lab");
    let (_, placed) = sam.node.folders().place(&lab);
    placed.expect("Lab's folder, placed as `svrngs new` places it");
    let held = cli::claim(sam.dir.path()).expect("svrngs holds the data dir");
    let api = format!("http://{}", sam.node.api_addr());
    std::fs::write(sam.dir.path().join(svrngs_node::api::API_FILE), api).unwrap();
    (sam, held)
}

/// Sam at the terminal as the command reaches it ([`crate::Running`]):
/// `typed` at every prompt, and each prompt's words kept.
struct Lender<'a> {
    running: crate::Running<'a>,
    typed: &'a str,
    asked: std::cell::RefCell<Vec<String>>,
    /// What answers on each port, where a test says; else as `running`'s.
    answers: Option<crate::Answered>,
    /// What answers once a prompt is asked, where a test says: what changed
    /// while its person read it.
    changed: Option<crate::Answered>,
    /// Whether a person is at the terminal ([`cli::Here::terminal`]).
    terminal: bool,
    /// What svrngs running here answers a keep (`plan::KEEP_ROUTE`), where
    /// a test says: kept, so no program is started for it.
    keeps: Option<&'a str>,
}

impl<'a> Lender<'a> {
    fn of(sam: &'a crate::Computer, typed: &'a str) -> Self {
        let (running, asked) = (crate::Running(sam), Default::default());
        Self {
            running,
            typed,
            asked,
            answers: None,
            changed: None,
            terminal: false,
            keeps: None,
        }
    }
}

impl cli::Here for Lender<'_> {
    fn root(&self) -> &std::path::Path {
        self.running.root()
    }
    async fn asked(&self, route: &str, body: Option<String>) -> cli::Answered {
        match self.keeps {
            Some(said) if route == svrngs_node::plan::KEEP_ROUTE => Ok((200, said.into())),
            _ => self.running.asked(route, body).await,
        }
    }
    fn answering(
        &self,
        raw: svrngs_node::lend::Raw,
        port: NonZeroU16,
        pid: Option<u32>,
    ) -> crate::Answered {
        let changed = self
            .changed
            .clone()
            .filter(|_| !self.asked.borrow().is_empty());
        (changed.or_else(|| self.answers.clone()))
            .unwrap_or_else(|| self.running.answering(raw, port, pid))
    }
    fn terminal(&self) -> bool {
        self.terminal
    }
    fn typed(&self, asked: &str) -> Option<String> {
        self.asked.borrow_mut().push(asked.to_string());
        Some(self.typed.to_string())
    }
    async fn bound(&self, lend: &svrngs_node::lend::Lend) -> crate::Checked {
        self.running.bound(lend).await
    }
    fn prompt(&self, _: &svrngs_node::lend::LendName, asked: &str, _: bool) -> cli::Prompted {
        self.asked.borrow_mut().push(asked.to_string());
        Ok(Some(self.typed.to_string()))
    }
    fn browse(&self, what: &std::ffi::OsStr) -> bool {
        self.running.browse(what)
    }
}

/// `svrngs share <args>` as Sam types it, asked of `lender`: what it says.
async fn shares(lender: &Lender<'_>, args: &[&str]) -> Result<String, Refusal> {
    let argv = ["svrngs", "share"]
        .iter()
        .chain(args)
        .map(|s| s.to_string());
    let verb = cli::parse(argv).expect("share parses");
    cli::answer(verb, lender, &no_relay()).await
}

#[tokio::test]
async fn terminal_review_is_read_only_and_refuses_a_listener_that_changed_after_yes() {
    use svrngs_node::lend::{self, LendName};
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let name = LendName::parse("navidrome").unwrap();
    let mut lender = Lender::of(&sam, "y");
    lender.terminal = true;
    lender.answers = Some(answering(11, (4321, 77), "navidrome", None));
    lender.changed = Some(answering(12, (4322, 78), "other", None));
    let args = ["4533", "--group", "Lab"];
    let reviewed = shares(&lender, &[&args[..], &["--plan"]].concat())
        .await
        .unwrap();
    assert!(
        reviewed.contains("Lab can use it while it’s running."),
        "{reviewed}"
    );
    assert!(
        reviewed.contains("navidrome in ~/dev/navidrome"),
        "{reviewed}"
    );
    assert!(lender.asked.borrow().is_empty());
    assert_eq!(lend::revision(sam.dir.path(), &name).unwrap(), 0);

    let err = shares(&lender, &args)
        .await
        .expect_err("a changed listener must not be shared");
    assert!(
        err.to_string().starts_with(svrngs_node::plan::REVIEW_AGAIN),
        "{err}"
    );
    assert!(err.to_string().contains("other in ~/dev/other"), "{err}");
    // Started by hand, it is followed through its restarts (`Plan::follows`).
    assert!(lender.asked.borrow()[0].contains("Share navidrome"));
    assert!(lend::read(sam.dir.path(), &name).unwrap().is_none());
    assert_eq!(lend::revision(sam.dir.path(), &name).unwrap(), 0);
}

/// Every file under `dir` but `except`, by path, holding `needle`.
fn holding(dir: &std::path::Path, needle: &[u8], except: &std::path::Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path != except {
                let bytes = std::fs::read(&path).unwrap_or_default();
                if bytes.windows(needle.len()).any(|w| w == needle) {
                    found.push(path.display().to_string());
                }
            }
        }
    }
    found
}

/// Nothing a person reads says a word DESIGN §1 keeps from them, in
/// svrngs's own words: a path a line reports is the person's own, so it is
/// not judged (tests/share.rs `plain`).
fn plain(said: &str) {
    for line in said.lines() {
        let words = line.split_whitespace().filter(|w| !w.starts_with('/'));
        let lower = words.collect::<Vec<_>>().join(" ").to_lowercase();
        for word in svrngs_node::link::KEPT_WORDS {
            assert!(!lower.contains(word), "{line:?} says {word}");
        }
    }
}

/// The trace `heard` kept, as text.
fn traced(said: &crate::node_common::Said) -> String {
    String::from_utf8(said.0.lock().unwrap().clone()).unwrap()
}

/// **`share --sign-in-with-svrngs` turns it on for scripts** (SIGN_IN_WITH_
/// SVRNGS §5 "Turning it on", §8 9): the command makes a client id and
/// secret from the allowed alphabet, keeps them in the lend's declaration
/// at 0600, prints the issuer, the client and the deviations once, and
/// asks no password; the secret is in no other file and no trace. Asked
/// through `cli::Here` with svrngs running, no port probed and nothing at
/// the terminal. Watched failing on two plants: the client never put in
/// the lend (cli.rs `answer`'s Share arm), and the setup words claiming
/// credentials completed app setup (cli.rs `Said`).
#[cfg(unix)]
#[tokio::test]
async fn share_turns_on_signing_people_in_with_svrngs() {
    use std::os::unix::fs::PermissionsExt;
    let (heard, _heard) = crate::node_common::heard("cli=debug,share=debug");
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let lender = Lender::of(&sam, SECRET);
    let args = [
        "9001",
        "--kind",
        "pad",
        "--sign-in-with-svrngs",
        "--group",
        "Lab",
    ];
    let seen = shares(&lender, &args).await.expect("pad is lent");

    let name = svrngs_node::lend::LendName::parse("pad").unwrap();
    let declared = svrngs_node::lend::read(sam.dir.path(), &name)
        .unwrap()
        .unwrap();
    let client = declared
        .terms
        .sign_in_with_svrngs
        .expect("the declaration holds the client");
    let id = client.client_id;
    let secret = client.client_secret.expect("a secret");
    for made in [&id, &secret] {
        assert!(
            made.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b)),
            "{made:?} is made from the allowed alphabet"
        );
    }
    let wrote = seen
        .lines()
        .find(|l| l.contains("issuer http://127.0.0.1:") && l.contains("/oidc/pad"))
        .unwrap_or_else(|| panic!("the issuer is not printed: {seen}"));
    assert!(
        wrote.contains("Sign-in credentials created; app setup still required.")
            && wrote.contains("install any required OpenID Connect plugin")
            && wrote.contains("from the app server on this computer"),
        "credential creation must explain the remaining app setup"
    );
    assert!(!wrote.contains("It signs people in with svrngs."));
    assert!(wrote.contains(&id) && wrote.contains(&secret), "{wrote}");
    assert!(
        seen.lines()
            .any(|l| l.contains("plain http") && l.contains("ES256") && l.contains("no email")),
        "the deviations are in the lender's words: {seen}"
    );
    assert!(!seen.contains("Its password stays"), "{seen}");
    assert_eq!(lender.asked.borrow().len(), 0, "no password was asked");
    let file = sam.dir.path().join("lends/pad.json");
    let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "the declaration holding a secret");
    assert_eq!(
        holding(sam.dir.path(), secret.as_bytes(), &file),
        Vec::<String>::new(),
        "the secret is in no file but its declaration"
    );
    assert!(
        !traced(&heard).contains(&secret),
        "the secret is in no trace"
    );
}

/// A service that keeps its own accounts (u5-4; DESIGN §3, "Lent apps",
/// call 4): `share` asks no password, keeps none though one would be
/// typed, and tells its lender how to make each person an account there,
/// in DESIGN §1's words. Watched failing on two plants: its accounts
/// unread, so a password is asked (cli.rs `answer`'s Share arm), and the
/// accounts' words changed (cli.rs `Said`).
#[tokio::test]
async fn a_service_with_its_own_accounts_is_lent_with_no_password() {
    let (heard, _heard) = crate::node_common::heard("cli=debug");
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let lender = Lender::of(&sam, SECRET);
    let args = ["9002", "--kind", "jellyfin", "--group", "Lab"];
    let seen = shares(&lender, &args).await.expect("jellyfin is lent");

    let how = seen
        .lines()
        .find(|l| l.starts_with("jellyfin asks each person to sign in once, with an account you make them. In jellyfin: "))
        .unwrap_or_else(|| panic!("the lender is not told how to make accounts: {seen}"));
    assert!(
        how.contains("Dashboard, Users and +") && how.ends_with("Then tell each person theirs."),
        "{how}"
    );
    assert!(!seen.contains("Its password stays"), "{seen}");
    let dir = sam.dir.path();
    assert!(
        dir.join("lends/jellyfin.json").exists(),
        "jellyfin is declared"
    );
    assert!(
        !dir.join("secrets/lends/jellyfin").exists(),
        "a password was kept for jellyfin"
    );
    assert_eq!(
        holding(dir, b"sams-own", std::path::Path::new("")),
        Vec::<String>::new()
    );
    assert_eq!(lender.asked.borrow().len(), 0, "a password was asked");
    assert!(
        traced(&heard).contains("cli: share — no password asked"),
        "the branch is traced"
    );
    plain(&seen);
}

/// **Navidrome by its port alone** (bash-person (d); Demo C's dry run,
/// finding 2): `share 4533`, said to listen, lends it as navidrome, asks
/// no password and keeps none though one would be typed, and prints both
/// settings its lender sets in it so it takes each person from the header
/// svrngs sets. Nothing binds 4533: the probe is `cli::Here`'s. Watched
/// failing on two plants: the well-known port's kind dropped (cli.rs
/// `answer`'s Share arm, refused "say what is on port 4533"), and its
/// accounts unread, so a password is asked (the same arm).
#[tokio::test]
async fn share_4533_alone_lends_navidrome_asking_nothing_and_says_what_to_set() {
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let lender = Lender::of(&sam, SECRET);
    let seen = shares(&lender, &["4533", "--group", "Lab"]).await;
    let seen = seen.expect("navidrome is lent");

    assert!(
        seen.lines()
            .any(|l| l.starts_with("You lend navidrome (port 4533)")),
        "{seen}"
    );
    let set = seen
        .lines()
        .find(|l| l.contains("ND_EXTAUTH_USERHEADER=X-Svrngs-User"))
        .unwrap_or_else(|| panic!("the lender is not told what to set: {seen}"));
    assert!(
        set.contains("ND_EXTAUTH_TRUSTEDSOURCES=127.0.0.1/32"),
        "{set}"
    );
    assert!(!seen.contains("Its password stays"), "{seen}");
    let dir = sam.dir.path();
    assert!(dir.join("lends/navidrome.json").exists());
    assert!(!dir.join("secrets/lends/navidrome").exists());
    assert_eq!(lender.asked.borrow().len(), 0, "a password was asked");
    plain(&seen);
}

/// Until svrngs running on `sam`'s computer answers `group`'s
/// `programs/<word>.txt` with `text` in it, as its record now places it
/// (`/v1/programs`, the ask `share` makes); its answer.
async fn until_read(sam: &crate::Computer, group: &str, word: &str, text: &str) -> String {
    let asked = serde_json::json!([[group], word]);
    let began = std::time::Instant::now();
    while began.elapsed() < crate::timing::HANG_GUARD {
        let (_, said) = crate::ask(
            &sam.node,
            "POST",
            svrngs_node::folder::PROGRAMS_ROUTE,
            &asked,
        )
        .await;
        if said.contains(text) {
            return said;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("{word}: never read with {text} within the hang guard");
}

/// **`svrngs share` keeps what a group's own `programs/<word>.txt` adds,
/// and says whose words they are** (CONTRACTS §2), svrngs running and
/// asked through `cli::Here`: Sam writes `programs/kokoro.txt` in Lab's
/// folder; once svrngs reads it through Lab's record, `share --program
/// kokoro` keeps back `/admin`, saying Lab's file keeps it, beside the
/// paths svrngs ships for kokoro; the lend's own file holds it. Lab's
/// `programs/tea.txt` says how tea's lender makes each person an account,
/// and `share` says it as Sam's words, in Lab's file. A file outside the
/// closed set is refused, its line and group named, and nothing lent; Lab
/// and Trip each with a different `programs/notes.txt` refuse a lend to
/// both, naming them. With svrngs not running, what `share` says keeps
/// only what ships, and says so. Watched failing on two plants: `terms_of`
/// never asked (cli.rs `answer`'s Share arm: no `/admin` line, the bad
/// file lent), and who wrote the file left out of what `share` says
/// (cli.rs `Said`).
#[tokio::test]
async fn share_keeps_what_a_group_s_programs_file_adds_and_says_so() {
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let made = made::new_group(&sam.node, name("Trip"), name("Sam"), None, &[]);
    let (trip, _) = made.await.expect("Sam makes Trip");
    sam.node.folders().place(&trip).1.expect("Trip's folder");
    let lender = Lender::of(&sam, "");
    let ids: std::collections::BTreeMap<String, String> = svrngs::group::groups(sam.dir.path())
        .into_iter()
        .map(|s| (s.name().to_string(), s.id()))
        .collect();
    let folders = sam.dir.path().join("svrngs");
    let (lab, trip) = (folders.join("Lab/programs"), folders.join("Trip/programs"));
    std::fs::create_dir_all(&lab).unwrap();
    std::fs::create_dir_all(&trip).unwrap();

    std::fs::write(
        lab.join("kokoro.txt"),
        "# Lab's kokoro\n- kokoro keeps: /admin\n",
    )
    .unwrap();
    until_read(&sam, &ids["Lab"], "kokoro", "/admin").await;
    let said = shares(&lender, &["9011", "--program", "kokoro", "--group", "Lab"]).await;
    let said = said.expect("kokoro is lent");
    assert!(
        said.lines().any(
            |l| l == "They cannot open /admin: your groups' programs/kokoro.txt keeps it back."
        ),
        "{said}"
    );
    assert!(
        said.lines().any(
            |l| l.starts_with("They cannot open /docs, /openapi.json: svrngs keeps these back")
        ),
        "{said}"
    );
    let lent = std::fs::read_to_string(sam.dir.path().join("lends/kokoro.json")).unwrap();
    assert!(lent.contains("/admin") && lent.contains("/docs"), "{lent}");

    std::fs::write(
        lab.join("tea.txt"),
        "- tea accounts: Settings, People, Add for each person\n",
    )
    .unwrap();
    until_read(&sam, &ids["Lab"], "tea", "Add for each person").await;
    let said = shares(&lender, &["9014", "--program", "tea", "--group", "Lab"]).await;
    let said = said.expect("tea is lent");
    assert!(
        said.lines().any(|l| l == "tea asks each person to sign in once, with an account you make them. In tea, as Sam wrote in Lab's programs/tea.txt: Settings, People, Add for each person. Then tell each person theirs."),
        "{said}"
    );

    std::fs::write(lab.join("kokoro.txt"), "- kokoro opens: /admin\n").unwrap();
    until_read(&sam, &ids["Lab"], "kokoro", "is no term").await;
    let args = [
        "9012",
        "--program",
        "kokoro",
        "--name",
        "bad",
        "--group",
        "Lab",
    ];
    let refused = shares(&lender, &args)
        .await
        .expect_err("the bad file refuses it");
    assert_eq!(refused.exit_code(), 1);
    let told = refused.to_string();
    assert!(
        told.contains(
            "In Lab, programs/kokoro.txt can't be used: `kokoro opens: /admin` is no term"
        ),
        "{told}"
    );
    assert!(
        !sam.dir.path().join("lends/bad.json").exists(),
        "nothing lent"
    );

    std::fs::write(lab.join("notes.txt"), "- notes keeps: /lab\n").unwrap();
    std::fs::write(trip.join("notes.txt"), "- notes keeps: /trip\n").unwrap();
    until_read(&sam, &ids["Lab"], "notes", "/lab").await;
    until_read(&sam, &ids["Trip"], "notes", "/trip").await;
    let args = [
        "9013",
        "--program",
        "notes",
        "--group",
        "Lab",
        "--group",
        "Trip",
    ];
    let refused = shares(&lender, &args)
        .await
        .expect_err("two files refuse it");
    assert_eq!(refused.exit_code(), 1);
    let told = refused.to_string();
    assert!(
        told.contains("Lab and Trip say different things in programs/notes.txt"),
        "{told}"
    );
    assert!(
        !sam.dir.path().join("lends/notes.json").exists(),
        "nothing lent"
    );

    // svrngs not running: no terms read, and `share` says so before it runs.
    let pad = share_of(9010, "pad");
    let lend = share::lend_of(&pad, None, "").unwrap();
    let said = Said::Shared {
        open: "House".into(),
        lend: Box::new(lend),
        answers: Vec::new(),
        secret: false,
        accounts: None,
        client: None,
        issuer: None,
        terms: None,
    };
    assert!(
        said.to_string().lines().any(|l| l.starts_with(
            "svrngs wasn't running, so this keeps only the terms svrngs ships for pad."
        )),
        "{said}"
    );
}

/// What answers on a port as a test says it: socket `id`, held by process
/// `pid` started at `start`, shown as `program` in `~/dev/<program>`; `pid`'s
/// start now `now`.
fn answering(
    id: u64,
    (pid, start): (u32, u64),
    program: &str,
    now: Option<u64>,
) -> crate::Answered {
    let socket = svrngs_node::binding::Socket {
        id,
        cgroup: None,
        holders: [(pid, start)].into(),
        at: std::net::Ipv4Addr::LOCALHOST.into(),
        dual: false,
        peer: svrngs_node::binding::Peer::Unread,
    };
    let read = svrngs_node::binding::Read {
        boot: None,
        lasting: true,
        sockets: vec![socket],
        unlisted: false,
    };
    let shown = svrngs_node::lend::Answer::Program {
        pid,
        start,
        program: program.into(),
        folder: Some(format!("~/dev/{program}")),
    };
    Ok(svrngs_node::uid::Answering {
        read,
        parents: Default::default(),
        start: now,
        shown: vec![(id, shown)],
        beside: false,
        follows: None,
    })
}

/// **A share is kept to what answers on its port, and says what that is**
/// (SHARE_BINDING §5.1): `share 4533` approves the socket read there and
/// says it is navidrome in its folder; read as another account's on a Mac,
/// none of this account's listed, it is refused, exit 1, in words that say
/// what stopped it and the fix, and nothing is lent; so is one that listens
/// only on a LAN address, and a UDP one on IPv6 alone (SHARE_BINDING_REVIEWS
/// §6 #2). The home page's Lend says the same words (svrngs-node
/// tests/home.rs `what_the_page_lends_is_what_it_showed`). Lent, it says
/// what svrngs checks and when it closes. Planted, each watched failing:
/// `share::approve` not asked (lent, nothing approved); the UDP check of
/// the address skipped (lent at ::1, which its flows can't reach).
#[tokio::test]
async fn a_share_is_kept_to_what_answers_on_its_port_and_says_what_that_is() {
    use svrngs_node::lend::{self, LendName};
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let navidrome = LendName::parse("navidrome").unwrap();
    let mut theirs = Lender::of(&sam, SECRET);
    let mut unlisted = answering(1, (1, 1), "navidrome", None).unwrap();
    (unlisted.read.sockets, unlisted.read.unlisted) = (Vec::new(), true);
    theirs.answers = Some(Ok(unlisted));
    let refused = shares(&theirs, &["4533", "--group", "Lab"])
        .await
        .unwrap_err();
    let words = "svrngs can't share port 4533: the program there doesn't run as you, and on a Mac svrngs can keep a share only to programs that run as you. Run it as you, then share it again.";
    assert_eq!(
        (refused.to_string().as_str(), refused.exit_code()),
        (words, 1)
    );
    assert_eq!(
        lend::read(sam.dir.path(), &navidrome).unwrap(),
        None,
        "nothing lent"
    );
    let at = |at: &str| {
        let mut on = answering(1, (1, 1), "navidrome", None).unwrap();
        on.read.sockets[0].at = at.parse().unwrap();
        let mut lender = Lender::of(&sam, SECRET);
        lender.answers = Some(Ok(on));
        lender
    };
    let refused = shares(&at("192.168.1.5"), &["4533", "--group", "Lab"]).await;
    let words = "svrngs can't share port 4533: the program there listens only on 192.168.1.5, and svrngs reaches a share at this computer's own address. Have it listen on 127.0.0.1, ::1 or every address, then share it again.";
    assert_eq!(refused.unwrap_err().to_string(), words);
    let udp = ["4533", "--udp", "--program", "navidrome", "--group", "Lab"];
    let refused = shares(&at("::1"), &udp).await.unwrap_err().to_string();
    let words = "svrngs can't share UDP port 4533: svrngs sends a UDP share's datagrams to 127.0.0.1, and the program there doesn't listen on it. Have it listen on 127.0.0.1, or on every address, then share it again.";
    assert_eq!(refused, words);
    assert_eq!(
        lend::read(sam.dir.path(), &navidrome).unwrap(),
        None,
        "nothing lent"
    );
    let mut kept = Lender::of(&sam, SECRET);
    kept.answers = Some(answering(0x700e, (4321, 77), "navidrome", None));
    let said = shares(&kept, &["4533", "--group", "Lab"])
        .await
        .expect("navidrome is lent");
    assert!(
        said.contains("Lent navidrome: navidrome in ~/dev/navidrome. svrngs checks port 4533 before each connection it carries there. While another program is on the port, it is closed. If the program starts again, navidrome closes until you approve what runs there: `svrngs approve navidrome`."),
        "{said}"
    );
    let lent = lend::read(sam.dir.path(), &navidrome).unwrap().unwrap();
    assert_eq!(
        lent.terms.approved.map(|a| a.sockets),
        Some([0x700e].into())
    );
    // Its write kept with the command's code that asked for it, where the
    // home page's names home.rs (tests/home.rs `what_the_page_lends_...`).
    let events = std::fs::read_to_string(sam.dir.path().join(svrngs_node::events::FILE)).unwrap();
    let written = (events.lines()).rfind(|l| l.contains(r#""lend-written","lend":"navidrome""#));
    let code = written
        .and_then(|l| l.split(r#""code":""#).nth(1))
        .unwrap_or_default();
    assert!(code.starts_with("crates/svrngs/src/cli.rs:"), "{events}");
}

/// **A share is kept to the program its lender chose** (SHARE_BINDING
/// §5.1): `share 4533 --pid 999@1`, no socket on the port held by 999 or a
/// child, is refused, exit 1, in the doc's words, and nothing is lent;
/// `--pid 4321@76`, its start since another's, is refused as stopped;
/// `--pid 4321@77` is lent. `svrngs approve` approves what answers now,
/// with `--pid` as `share` takes it, its other fields kept, and says only
/// what it approved: a program on a LAN address of the port, which the door
/// never dials, is neither approved nor said. Planted, each watched failing:
/// the holder check skipped (999 lent); every socket's entry said (kept to
/// navidrome and other).
#[tokio::test]
async fn a_share_is_kept_to_the_program_its_lender_chose() {
    use svrngs_node::lend::{self, LendName};
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let navidrome = LendName::parse("navidrome").unwrap();
    let mut lender = Lender::of(&sam, SECRET);
    lender.answers = Some(answering(0x700e, (4321, 77), "navidrome", Some(1)));
    let chose = |pid| ["4533", "--group", "Lab", "--pid", pid];
    let refused = shares(&lender, &chose("999@1")).await.unwrap_err();
    let words = "svrngs can't share port 4533: another program also listens on port 4533. Stop it, or choose that one, then share it again.";
    assert_eq!(
        (refused.to_string().as_str(), refused.exit_code()),
        (words, 1)
    );
    lender.answers = Some(answering(0x700e, (4321, 77), "navidrome", Some(77)));
    let stale = shares(&lender, &chose("4321@76")).await.unwrap_err();
    let words = "svrngs can't share port 4533: that program stopped; choose it again.";
    assert_eq!(stale.to_string(), words);
    assert_eq!(
        lend::read(sam.dir.path(), &navidrome).unwrap(),
        None,
        "nothing lent"
    );
    shares(&lender, &chose("4321@77"))
        .await
        .expect("navidrome is lent");
    let lent = lend::read(sam.dir.path(), &navidrome).unwrap().unwrap();
    assert_eq!(
        lent.terms.approved.map(|a| a.sockets),
        Some([0x700e].into())
    );
    let mut beside = answering(0x800e, (5000, 90), "navidrome", Some(90)).unwrap();
    let lan = answering(0x900e, (6000, 1), "other", None).unwrap();
    let mut elsewhere = lan.read.sockets[0].clone();
    elsewhere.at = "192.168.1.5".parse().unwrap();
    beside.read.sockets.push(elsewhere);
    beside.shown.extend(lan.shown);
    lender.answers = Some(Ok(beside));
    (lender.terminal, lender.typed) = (true, "y");
    let approve =
        cli::parse(["svrngs", "approve", "navidrome", "--pid", "5000@90"].map(String::from));
    let said = cli::answer(approve.unwrap(), &lender, &no_relay())
        .await
        .unwrap();
    assert_eq!(
        said,
        "navidrome is kept to navidrome in ~/dev/navidrome now.\n"
    );
    let again = lend::read(sam.dir.path(), &navidrome).unwrap().unwrap();
    assert_eq!(
        again.terms.approved.clone().map(|a| a.sockets),
        Some([0x800e].into())
    );
    assert_eq!(
        (again.name, again.kind, again.terms.audience),
        (lent.name, lent.kind, lent.terms.audience)
    );
}

/// **`svrngs keep` approves only the program svrngs keeps** (DESIGN.md
/// "Keep it running": nothing its lender didn't see is approved but with
/// the grant of the job svrngs keeps it running as; share.rs `granted`, the
/// one decider): navidrome is lent, then `svrngs keep 4533 -- other`, Enter
/// pressed, svrngs running here saying it keeps it, while what answers on
/// the port is `other`, no job svrngs keeps. It is refused, exit 1, in
/// words, and navidrome stays as it was, approved as lent and kept to
/// nothing. Planted, watched failing: `svrngs keep` asking
/// `Keeping::Shown { ask: false }` (other approved).
#[tokio::test]
async fn svrngs_keep_approves_only_the_program_svrngs_keeps() {
    use svrngs_node::lend::{self, LendName};
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let navidrome = LendName::parse("navidrome").unwrap();
    let mut lender = Lender::of(&sam, "");
    lender.answers = Some(answering(0x700e, (4321, 77), "navidrome", None));
    shares(&lender, &["4533", "--group", "Lab"]).await.unwrap();
    let lent = lend::read(sam.dir.path(), &navidrome).unwrap().unwrap();
    lender.answers = Some(answering(0x800e, (5000, 90), "other", None));
    (lender.terminal, lender.keeps) = (true, Some(r#""svrngs runs navidrome now.""#));
    let keep = cli::parse(["svrngs", "keep", "4533", "--", "other"].map(String::from));
    let refused = cli::answer(keep.unwrap(), &lender, &no_relay())
        .await
        .unwrap_err();
    let words = "svrngs doesn't run what answers on navidrome's port, so it wasn't approved. Check what answers there, then approve it.";
    assert_eq!(
        (refused.to_string().as_str(), refused.exit_code()),
        (words, 1)
    );
    let kept = lend::read(sam.dir.path(), &navidrome).unwrap().unwrap();
    assert_eq!(kept.terms.approved, lent.terms.approved, "nothing approved");
    assert_eq!(kept.terms.keep, None, "kept to nothing");
}

/// **`svrngs approve` shows what answers before it approves** (SHARE_BINDING
/// §5.4; SHARE_BINDING_REVIEWS §9 #3): with no terminal and no token it is
/// refused, exit 1, in words that say where to approve, nothing approved.
/// At a terminal it says what answers now and asks: anything but y approves
/// nothing; y approves what it said, by that read's token, so a program that
/// took the port while its person read is refused as changed; with
/// `--token` from a lend's list it approves what that list showed, asking
/// nothing, and a token for what answered before is refused. Planted, each
/// watched failing: no look first (approved with no terminal); a y assumed
/// (approved on n); the token of what was said not passed (the program that
/// took the port approved).
#[tokio::test]
async fn svrngs_approve_shows_what_answers_before_it_approves() {
    use svrngs_node::lend::{self, LendName};
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let navidrome = LendName::parse("navidrome").unwrap();
    let mut lender = Lender::of(&sam, SECRET);
    lender.answers = Some(answering(0x700e, (4321, 77), "navidrome", None));
    shares(&lender, &["4533", "--group", "Lab"]).await.unwrap();
    let kept = || lend::read(sam.dir.path(), &navidrome).unwrap().unwrap();
    let sockets = || kept().terms.approved.map(|a| a.sockets);
    let other = answering(0x800e, (5000, 90), "other", None);
    let approve = |args: &[&str]| {
        let argv = ["svrngs", "approve", "navidrome"].iter().chain(args);
        cli::parse(argv.map(|s| s.to_string())).unwrap()
    };
    lender.answers = Some(other.clone());
    let refused = cli::answer(approve(&[]), &lender, &no_relay())
        .await
        .unwrap_err();
    let words = "svrngs approve shows you what answers on navidrome's port before it keeps sharing navidrome, and there's no terminal here to ask you: run it in a terminal, or press Keep sharing it on your home page";
    assert_eq!(
        (refused.to_string().as_str(), refused.exit_code()),
        (words, 1)
    );
    assert_eq!(sockets(), Some([0x700e].into()), "nothing approved unseen");
    lender.terminal = true;
    lender.typed = "n";
    let said = cli::answer(approve(&[]), &lender, &no_relay())
        .await
        .unwrap();
    assert_eq!(said, "Nothing approved: navidrome stays closed.\n");
    assert_eq!(
        lender.asked.borrow().last().map(String::as_str),
        Some("Now answering on navidrome's port: other in ~/dev/other. Keep sharing navidrome with it? Type y, then press Enter: ")
    );
    assert_eq!(sockets(), Some([0x700e].into()), "nothing approved on n");
    lender.typed = "y";
    lender.asked.borrow_mut().clear();
    lender.changed = Some(answering(0x900e, (6000, 1), "third", None));
    let refused = cli::answer(approve(&[]), &lender, &no_relay())
        .await
        .unwrap_err();
    let words = "svrngs can't share port 4533: what answers on port 4533 changed; choose it again.";
    assert_eq!(refused.to_string(), words);
    assert_eq!(
        sockets(),
        Some([0x700e].into()),
        "what took the port meanwhile not approved"
    );
    lender.changed = None;
    let said = cli::answer(approve(&[]), &lender, &no_relay())
        .await
        .unwrap();
    assert_eq!(said, "navidrome is kept to other in ~/dev/other now.\n");
    assert_eq!(sockets(), Some([0x800e].into()));
    let listed = svrngs_node::share::approve(
        (4533.try_into().unwrap(), lend::Raw::Tcp),
        other,
        None,
        None,
    );
    let token = svrngs_node::share::token(&listed.unwrap().0);
    let asked = lender.asked.borrow().len();
    lender.terminal = false;
    lender.answers = Some(answering(0xa00e, (7000, 2), "fourth", None));
    let refused = cli::answer(approve(&["--token", &token]), &lender, &no_relay())
        .await
        .unwrap_err();
    assert_eq!(
        refused.to_string(),
        "svrngs can't share port 4533: what answers on port 4533 changed; choose it again."
    );
    lender.answers = Some(answering(0x800e, (5000, 90), "other", None));
    let said = cli::answer(approve(&["--token", &token]), &lender, &no_relay())
        .await
        .unwrap();
    assert_eq!(said, "navidrome is kept to other in ~/dev/other now.\n");
    assert_eq!(lender.asked.borrow().len(), asked, "a token asks nothing");
}

/// **A name shared from another port moves only when asked** (SHARE_BINDING
/// §5.8; SHARE_BINDING_REVIEWS §6 #10): `share 4534 --name navidrome`, the
/// name shared from 4533, is refused with the fix; with `--replace`, it is
/// shared from 4534; shared as UDP from 4534, refused the same; its file
/// unreadable, refused as that, never taken for none. Planted, each watched
/// failing: `share::renamed` not asked (moved unasked); the port alone
/// compared (moved to UDP unasked); an unreadable file taken for none
/// (shared over it unasked).
#[tokio::test]
async fn a_name_shared_from_another_port_moves_only_when_asked() {
    use svrngs_node::lend::{self, LendName};
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let lender = Lender::of(&sam, SECRET);
    shares(&lender, &["4533", "--group", "Lab"]).await.unwrap();
    let moved = [
        "4534",
        "--group",
        "Lab",
        "--program",
        "navidrome",
        "--name",
        "navidrome",
    ];
    let refused = shares(&lender, &moved).await.unwrap_err();
    let words = "navidrome is already shared from port 4533: give this one another name, or add --replace to share navidrome from here instead.";
    assert_eq!(
        (refused.to_string().as_str(), refused.exit_code()),
        (words, 1)
    );
    let replaced = [&moved[..], &["--replace"]].concat();
    shares(&lender, &replaced).await.expect("moved when asked");
    let lent = lend::read(sam.dir.path(), &LendName::parse("navidrome").unwrap()).unwrap();
    assert_eq!(lent.and_then(|l| l.port()).map(|p| p.get()), Some(4534));
    let udp = [&moved[1..], &["4534", "--udp"]].concat();
    let refused = shares(&lender, &udp).await.unwrap_err().to_string();
    let words = "navidrome is already shared from port 4534: give this one another name, or add --replace to share navidrome from here instead.";
    assert_eq!(refused, words);
    let file = lend::lends_dir(sam.dir.path()).join("navidrome.json");
    std::fs::write(&file, "not a lend").unwrap();
    let refused = shares(&lender, &moved).await.unwrap_err().to_string();
    let unkept = "navidrome can't be changed on this computer: ";
    assert!(refused.starts_with(unkept), "{refused}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "not a lend");
}

/// `svrngs <args>` as Sam types it, asked of `lender`: what it says.
async fn says(lender: &Lender<'_>, args: &[&str]) -> Result<String, Refusal> {
    let argv = std::iter::once("svrngs").chain(args.iter().copied());
    let verb = cli::parse(argv.map(str::to_string)).expect("it parses");
    cli::answer(verb, lender, &no_relay()).await
}

/// **A lend in no group trusts a key until `unshare --key` takes it
/// away** (DESIGN §3, "A lend opens only to who its lender listed"):
/// `share 4533` with no `--group` lends navidrome to no one yet, and says
/// how to open it; `trust` adds a key, its change committed when it
/// returns, accepting the pass a member's computer signs, and says who
/// navidrome is open to and what they can and cannot see; the same key
/// again, a raw port, and a lend not lent are each refused with the fix and
/// change nothing; `--longest` and `--no-group` are gone; a name already listed is
/// refused, so `unshare --key` takes a key away by its name or by itself,
/// and refuses one it does not trust. Planted, watched failing:
/// `unshare --key` leaving the entry.
#[tokio::test]
async fn a_lend_in_no_group_trusts_a_key_until_unshare_key_takes_it_away() {
    use svrngs_node::lend::{self, Audience, LendName, Raw, Signer};
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let lender = Lender::of(&sam, SECRET);
    let (dir, nav) = (sam.dir.path(), LendName::parse("navidrome").unwrap());
    let keys = || lend::read(dir, &nav).unwrap().unwrap().terms.keys;
    let (film, waller) = ("a".repeat(64), "b".repeat(64));

    let paused = shares(&lender, &["4533", "--plan"]).await.unwrap();
    let lent = shares(&lender, &["4533"]).await.unwrap();
    let how = "To open it to one of your groups, open navidrome under What you lend on your home page, check the group, and press Save who can open this; or run `svrngs share 4533 --group <group>`.";
    assert!(
        paused.contains(&format!("Nobody can open it yet. {how}")),
        "{paused}"
    );
    let first = format!("You lend navidrome (port 4533) to no one yet. {how}");
    assert!(lent.lines().any(|l| l == first), "{lent}");
    let held = lend::read(dir, &nav).unwrap().unwrap();
    assert_eq!(held.terms.audience, Audience::Selected(Vec::new()));
    assert!(held.terms.keys.is_empty());

    let trust = |key: &str, words: &str| {
        let args = ["trust", "navidrome", key, "--name", words];
        args.map(str::to_string)
    };
    let said = says(
        &lender,
        &trust(&film, "Film Club").each_ref().map(String::as_str),
    )
    .await
    .unwrap();
    let open = "navidrome is open to whoever holds a pass from Film Club.";
    assert!(said.starts_with(open), "{said}");
    let can = "Film Club can use navidrome, as lent; they cannot see your files, your other programs, or who else borrows it.";
    assert!(said.contains(can), "{said}");
    assert_eq!(keys().len(), 1, "committed when it returns");
    assert_eq!(keys()[0].longest, svrngs_node::origin::OWN_PASS_FOR);

    let again = says(
        &lender,
        &trust(&film, "Films").each_ref().map(String::as_str),
    )
    .await;
    assert!(
        matches!(&again, Err(Refusal::Refused(Refused::Listed(n))) if *n == nav),
        "{again:?}"
    );
    assert_eq!(
        keys().len(),
        1,
        "a key listed twice is refused, nothing written"
    );

    for (args, why) in [
        (
            &[
                "trust",
                "navidrome",
                &film,
                "--name",
                "x",
                "--longest",
                "300",
            ][..],
            "unknown argument `--longest`",
        ),
        (&["trust", "navidrome", &film], "trust wants --name"),
        (
            &["trust", "navidrome", "--name", "x"],
            "trust wants a lend, then the key",
        ),
        (
            &["trust", "navidrome", &film.to_uppercase(), "--name", "x"],
            "is not a key",
        ),
        (
            &["unshare", "navidrome", "--key", "x", "--group", "Lab"],
            "--group takes groups away",
        ),
        (
            &["share", "4533", "--no-group"],
            "unknown argument `--no-group`",
        ),
    ] {
        let argv = std::iter::once("svrngs").chain(args.iter().copied());
        let refused = cli::parse(argv.map(str::to_string)).unwrap_err();
        assert!(refused.contains(why), "{args:?}: {refused}");
    }

    let gone = says(&lender, &["trust", "pad", &waller, "--name", "x"]).await;
    assert!(
        matches!(gone, Err(Refusal::Refused(Refused::NotLent { .. }))),
        "{gone:?}"
    );
    let game = Share {
        raw: Some(Raw::Udp),
        audience: Audience::Selected(Vec::new()),
        ..share_of(9020, "game")
    };
    let mut game = share::lend_of(&game, None, "").unwrap();
    svrngs_node::node::approve(&mut game);
    lend::declare(dir, &game, None).unwrap();
    let key = Signer::parse(&waller).unwrap();
    let raw = cli::trust(dir, &game.name, key, "Waller Block".into());
    assert!(
        matches!(raw, Err(Refusal::Refused(Refused::NotAPage(_)))),
        "{raw:?}"
    );
    assert!(lend::read(dir, &game.name)
        .unwrap()
        .unwrap()
        .terms
        .keys
        .is_empty());

    says(
        &lender,
        &trust(&waller, "Waller Block")
            .each_ref()
            .map(String::as_str),
    )
    .await
    .unwrap();
    let nope = says(&lender, &["unshare", "navidrome", "--key", "Book Club"]).await;
    let words = "navidrome trusts no key Book Club, by its key or its name; it trusts Film Club, Waller Block";
    assert_eq!(nope.unwrap_err().to_string(), words);
    let taken = says(&lender, &["unshare", "navidrome", "--key", "Film Club"]).await;
    assert_eq!(
        taken.unwrap(),
        "A pass from Film Club no longer opens navidrome.\n"
    );
    let left: Vec<String> = keys().iter().map(|k| k.name.clone()).collect();
    assert_eq!(left, ["Waller Block"], "the entry is gone");
    says(&lender, &["unshare", "navidrome", "--key", &waller])
        .await
        .unwrap();
    assert!(keys().is_empty(), "taken away by the key itself");

    let paused = cli::open_to(dir, &lend::read(dir, &nav).unwrap().unwrap());
    assert_eq!(paused, "no one yet");
    let trusts = async |key: &str, words: &str| {
        let args = trust(key, words);
        says(&lender, &args.each_ref().map(String::as_str)).await
    };
    trusts(&film, "Club").await.unwrap();
    let two = trusts(&waller, "Club").await;
    assert!(
        matches!(two, Err(Refusal::Refused(Refused::Listed(_)))),
        "{two:?}"
    );
    assert_eq!(
        keys().len(),
        1,
        "no two keys go by one name, so a name is one key"
    );
    trusts(&waller, "Waller Block").await.unwrap();
    let mut mixed = lend::read(dir, &nav).unwrap().unwrap();
    let lab = svrngs::group::groups(dir)[0].id();
    mixed.terms.audience = Audience::Selected(vec![lab, "trip-id".into()]);
    let open = "Lab, trip-id, and to whoever holds a pass from Club or Waller Block";
    assert_eq!(cli::open_to(dir, &mixed), open);
}

/// **A failed `unshare --key` says the key is still trusted.** A change
/// to navidrome's settings under way elsewhere (its lock held shared, as a
/// read holds it) lets `unshare --key` read the lend and refuses its
/// change: the key is still listed, and no trace says it was taken away.
/// Planted, watched failing: the trace said before the change.
#[tokio::test]
async fn a_failed_unshare_key_leaves_the_key_and_says_so() {
    use svrngs_node::lend::{self, LendName};
    let (heard, _heard) = crate::node_common::heard("cli=debug");
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let lender = Lender::of(&sam, SECRET);
    let (dir, nav) = (sam.dir.path(), LendName::parse("navidrome").unwrap());
    shares(&lender, &["4533"]).await.unwrap();
    let film = "a".repeat(64);
    let trust = ["trust", "navidrome", &film, "--name", "Film Club"];
    says(&lender, &trust).await.unwrap();

    let lock = std::fs::File::open(dir.join("locks/navidrome.lock")).unwrap();
    lock.try_lock_shared().unwrap();
    let failed = says(&lender, &["unshare", "navidrome", "--key", "Film Club"]).await;
    let words = failed.unwrap_err().to_string();
    assert_eq!(
        lend::read(dir, &nav).unwrap().unwrap().terms.keys.len(),
        1,
        "{words}"
    );
    let busy = "navidrome still trusts every key it did: svrngs could not read or change its settings just then (";
    assert!(
        words.starts_with(busy) && words.ends_with("). Run it again"),
        "{words}"
    );
    let said = traced(&heard);
    assert!(!said.contains("those keys taken away"), "{said}");
    assert!(said.contains("the lend cannot be changed"), "{said}");
    // Held whole, as a change holds it: neither read nor change, still trusted.
    drop(lock);
    let lock = std::fs::File::open(dir.join("locks/navidrome.lock")).unwrap();
    lock.try_lock().unwrap();
    let failed = says(&lender, &["unshare", "navidrome", "--key", "Film Club"]).await;
    assert!(failed.unwrap_err().to_string().starts_with(busy));
    let waller = "b".repeat(64);
    let more = ["trust", "navidrome", &waller, "--name", "Waller Block"];
    let refused = says(&lender, &more).await.unwrap_err().to_string();
    assert!(
        refused.starts_with("navidrome trusts no new key: svrngs could not read or change"),
        "{refused}"
    );
    drop(lock);
    assert_eq!(lend::read(dir, &nav).unwrap().unwrap().terms.keys.len(), 1);
}

/// **`share` says who a lend is open to** (LENDING_CLUB_BUILD I15), through
/// `cli::open_to`, for groups only, keys only, both and neither: a lend in
/// no group is paused only while it trusts no key, and once it trusts one
/// `share` names whoever holds that key's pass, never "the groups you
/// chose". Its closing line holds for each. Planted, watched failing:
/// `open_to` saying paused for a lend in no group whatever its keys.
#[tokio::test]
async fn share_status_says_who_a_lend_is_open_to() {
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let lender = Lender::of(&sam, SECRET);
    let first = |said: &str| {
        said.lines()
            .find(|l| l.starts_with("You lend"))
            .unwrap_or(said)
            .to_string()
    };
    let lent =
        |to: &str| format!("You lend navidrome (port 4533) to {to}, as many at once as want it.");
    let neither = shares(&lender, &["4533"]).await.unwrap();
    assert!(
        first(&neither).starts_with("You lend navidrome (port 4533) to no one yet. To open it"),
        "{neither}"
    );
    assert!(
        neither.contains("svrngs is running here already, so this is in effect now."),
        "{neither}"
    );
    let film = "a".repeat(64);
    let trust = ["trust", "navidrome", &film, "--name", "Film Club"];
    says(&lender, &trust).await.unwrap();
    let keys = shares(&lender, &["4533"]).await.unwrap();
    assert!(
        first(&keys).starts_with(&lent("whoever holds a pass from Film Club")),
        "{keys}"
    );
    let both = shares(&lender, &["4533", "--group", "Lab"]).await.unwrap();
    let to = "Lab, and to whoever holds a pass from Film Club";
    assert!(first(&both).starts_with(&lent(to)), "{both}");
    says(&lender, &["unshare", "navidrome", "--key", "Film Club"])
        .await
        .unwrap();
    let groups = shares(&lender, &["4533", "--group", "Lab"]).await.unwrap();
    assert!(first(&groups).starts_with(&lent("Lab")), "{groups}");
}

/// **`trust --from` asks nothing of sending, and `share` again lets apps
/// send in place**: llama-server lent with no yes to apps sending, as one
/// lent before its chat was a send, is lent to Film Club by a link, and the
/// command prints the link with no word of sending: a link uses the lend as
/// its group does, `sends:` rows or none. `share` again, typed y at a
/// terminal, adds the sends its terms say and leaves Film Club's key as
/// listed, so the link handed out still opens it. Planted, watched failing:
/// the command before links used a lend fully, saying "Film Club can’t send
/// to model yet".
#[tokio::test]
async fn trust_from_asks_nothing_of_sending_and_share_again_lets_apps_send() {
    use svrngs_node::lend::{self, LendName};
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let mut lender = Lender::of(&sam, "y");
    let (dir, model) = (sam.dir.path(), LendName::parse("model").unwrap());
    let held = || lend::read(dir, &model).unwrap().unwrap().terms;
    let share = ["4533", "--program", "llama-server", "--name", "model"];
    shares(&lender, &share).await.unwrap();
    assert!(held().sends.is_empty(), "sends kept with no yes");

    let link = |to: &'static str| {
        [
            "trust",
            "model",
            "--name",
            to,
            "--from",
            "Elm Street Library",
        ]
    };
    let said = says(&lender, &link("Film Club")).await.unwrap();
    assert!(!said.contains("can’t send"), "{said}");
    assert!(
        said.lines().last().unwrap().starts_with("svrngs://borrow/"),
        "{said}"
    );
    let keys = held().keys;

    lender.terminal = true;
    shares(&lender, &share).await.unwrap();
    let kind = LentProgram::parse("llama-server").unwrap();
    assert_eq!(held().sends, share::sends_of(&kind, ""));
    assert_eq!(held().keys, keys, "sharing again changed the link's key");
}

/// **`trust --from` makes no link for a group this computer is in**: Sam
/// is in Lab, so `trust navidrome --name lab --from Sam`, the name in any
/// case, is refused with the `share` that lends navidrome to Lab, as the
/// home page sends such a name to the group's box; no key is listed. A
/// group Sam is not in still gets its link. Planted, watched failing:
/// `lend_to` making the link whatever group is named.
#[tokio::test]
async fn trust_from_makes_no_link_for_a_group_this_computer_is_in() {
    use svrngs_node::lend::{self, LendName};
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let lender = Lender::of(&sam, SECRET);
    let (dir, nav) = (sam.dir.path(), LendName::parse("navidrome").unwrap());
    shares(&lender, &["4533"]).await.unwrap();
    let link = |to: &'static str| ["trust", "navidrome", "--name", to, "--from", "Sam"];
    let refused = says(&lender, &link(" lab ")).await.unwrap_err();
    let words = "You’re in Lab on this computer, so it needs no link. To lend navidrome to it, run `svrngs share 4533 --program navidrome --name navidrome --group \"Lab\"`, with a --group for each group that opens it. A link is for a group you’re not in.";
    assert_eq!(refused.to_string(), words);
    let keys = lend::read(dir, &nav).unwrap().unwrap().terms.keys;
    assert!(keys.is_empty(), "a key was listed for a group Sam is in");
    let made = says(&lender, &link("Film Club")).await.unwrap();
    assert!(
        made.lines().last().unwrap().starts_with("svrngs://borrow/"),
        "{made}"
    );
}

/// **A forgotten `--group` closes no lend**: navidrome lent to Lab, then
/// `share 4533` again with no `--group`, is still lent to Lab, and both the
/// review and the answer say Lab; a lend never lent to a group is still
/// lent to no one yet. Planted, watched failing: `share` reading no
/// `--group` as no group whatever the lend holds.
#[tokio::test]
async fn share_again_with_no_group_keeps_the_groups_a_lend_has() {
    use svrngs_node::lend::{self, LendName};
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let lender = Lender::of(&sam, SECRET);
    let (dir, nav) = (sam.dir.path(), LendName::parse("navidrome").unwrap());
    let audience = || lend::read(dir, &nav).unwrap().unwrap().terms.audience;
    shares(&lender, &["4533", "--group", "Lab"]).await.unwrap();
    let lab = audience();
    assert_eq!(lab.ids().map(<[_]>::len), Some(1));

    let plan = shares(&lender, &["4533", "--plan"]).await.unwrap();
    assert!(plan.contains("Lab can use it"), "{plan}");
    let again = shares(&lender, &["4533"]).await.unwrap();
    assert_eq!(audience(), lab, "a share with no --group closed it");
    let first = "You lend navidrome (port 4533) to Lab, as many at once as want it.";
    assert!(again.lines().any(|l| l.starts_with(first)), "{again}");
}

/// **`trust --from` makes a borrow link** (svrn-docs
/// rings/current/LENDING_CLUB_BORROW.md, "What is reused, and what is
/// new" 1): `trust navidrome --name "Film Club" --from "Elm Street
/// Library"` lists one key in Film Club's name on navidrome, the key the
/// link carries, and prints the link, which reads back to the lend and
/// both names; nothing else it prints is the key. A second link for Film
/// Club is refused with how to make a new one, and lists nothing; the
/// link given to `join` is told what it is.
#[tokio::test]
async fn trust_from_makes_one_borrow_link_for_a_group_and_lists_its_key() {
    use svrngs_node::borrow::Borrow;
    use svrngs_node::lend::{self, LendName};
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let lender = Lender::of(&sam, SECRET);
    let (dir, nav) = (sam.dir.path(), LendName::parse("navidrome").unwrap());
    let keys = || lend::read(dir, &nav).unwrap().unwrap().terms.keys;
    shares(&lender, &["4533"]).await.unwrap();

    let args = [
        "trust",
        "navidrome",
        "--name",
        "Film Club",
        "--from",
        "Elm Street Library",
    ];
    let said = says(&lender, &args).await.unwrap();
    eprintln!("{said}");
    let link = said.lines().last().unwrap();
    let made = Borrow::parse(link).expect("the last line is the link");
    assert_eq!(made.lend, nav);
    assert_eq!(
        (made.from.as_str(), made.to.as_str()),
        ("Elm Street Library", "Film Club")
    );
    let key = svrngs_node::actor_of(&made.token.key());
    let listed = keys();
    assert_eq!(listed.len(), 1);
    assert_eq!(
        (listed[0].key.as_str(), listed[0].name.as_str()),
        (key.as_str(), "Film Club")
    );
    assert!(
        !said.contains(&key),
        "the key printed apart from the link: {said}"
    );
    let open = "navidrome is open to whoever holds a pass from Film Club.";
    assert!(said.starts_with(open), "{said}");
    assert!(
        said.contains("Anyone they pass the link to can use it too, until you stop it"),
        "{said}"
    );

    let again = says(&lender, &args).await;
    let words = "navidrome has a link for Film Club already. To make a new one, stop the first with `svrngs unshare navidrome --key \"Film Club\"`, then run this again";
    assert!(
        matches!(&again, Err(e @ Refusal::Refused(Refused::Linked(..))) if e.to_string() == words),
        "{again:?}"
    );
    assert_eq!(keys().len(), 1, "a second link for one name lists nothing");

    // `borrow` keeps the link where a member's computer opens the lend
    // from (here the library's own data, which any computer's would be).
    let kept = says(&lender, &["borrow", link]).await.unwrap();
    let opens = "This link says it lends navidrome to “Film Club” from “Elm Street Library”; it opens on this computer now.\nAnyone with the link can use navidrome as “Film Club”: pass it only to your group. The page it opens is served by whoever made the link.";
    assert_eq!(kept.trim(), opens);
    let file = dir.join("borrowed").join(made.label().as_str());
    assert_eq!(std::fs::read_to_string(file).unwrap(), link);
    let again = says(&lender, &["borrow", link]).await.unwrap();
    assert_eq!(again.trim(), format!("You had this link already. {opens}"));

    for (args, why) in [
        (&["trust", "navidrome", "--name", "Film Club", "--from", " "][..], "trust wants a lend, then the key"),
        (&["trust", "navidrome", "--from", "Elm Street Library"], "trust wants --name"),
        (&["join", link], "That link says it lends navidrome to “Film Club” from “Elm Street Library”. It does not join a group."),
        (&["borrow", &link[..40]], "That is not a whole borrow link; copy all of it, to the end"),
        (&["borrow"], "borrow wants the link a library sent your group"),
    ] {
        let argv = std::iter::once("svrngs").chain(args.iter().copied());
        let refused = cli::parse(argv.map(str::to_string)).unwrap_err();
        assert!(refused.contains(why), "{args:?}: {refused}");
        // A link cut short is most of its secret: never printed back.
        assert!(!refused.contains(&link[16..40]), "{args:?}: {refused}");
    }
    // The help says what the library is told, and that the link is a secret.
    let help = cli::USAGE.split_whitespace().collect::<Vec<_>>().join(" ");
    for told in [
        "The library is told this computer's key and its address, never your name.",
        "The link is a secret: anyone who has it can use what it lends as your group",
        "The page it opens is served by whoever made the link.",
    ] {
        assert!(help.contains(told), "{told}");
    }
}
