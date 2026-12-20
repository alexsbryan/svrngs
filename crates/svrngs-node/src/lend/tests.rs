// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

/// A type's serde field names, for any test of this crate that holds the
/// parts of a flattened object to names of their own.
pub(crate) mod fields;
/// Linked lends (GIVE §6.1): a set's one decider, its count, and its file.
mod set;

fn refused(raw: &str) -> RefusedPath {
    RefusedPath::parse(raw).unwrap()
}

/// `covers` at a segment boundary, as upstream's: the path itself and
/// what is under it, never a longer name beside it.
#[test]
fn a_refused_path_covers_itself_and_what_is_under_it() {
    let r = refused("/admin");
    assert!(r.covers("/admin"));
    assert!(r.covers("/admin/users"));
    assert!(!r.covers("/administer"));
    assert!(!r.covers("/"));
    assert!(refused("/admin/").covers("/admin/x"));
}

/// The failing inputs svrngs's comparison exists for: the spellings a
/// service reads as the refused path.
#[test]
fn a_refused_path_is_not_dodged_by_case_encoding_or_slashes() {
    let r = refused("/Auth/Keys");
    for dodge in [
        "/auth/keys",
        "/AUTH/KEYS/1",
        "/%41uth/Keys",
        "//auth//keys",
        "/auth%2Fkeys",
    ] {
        assert!(r.covers(dodge), "{dodge}");
    }
}

#[test]
fn a_lend_name_cannot_express_a_path() {
    assert!(LendName::parse("shelf-1_a").is_ok());
    for bad in ["", "..", "a/b", "a%2fb", "a b", "a\u{7f}", &"x".repeat(65)] {
        assert!(LendName::parse(bad).is_err(), "{bad:?}");
    }
}

/// A `sends:` row matches one method and one exact path, byte for byte (CONTRACTS.md §6.4); a row holding an encoding
/// or a GET is refused on read.
#[test]
fn a_send_is_one_method_and_one_exact_path() {
    let row = SendRow::parse("POST /v1/embeddings").unwrap();
    assert!(row.is("POST", "/v1/embeddings"));
    assert_eq!(row.path(), "/v1/embeddings");
    for (method, path) in [
        ("POST", "/V1/embeddings"),
        ("POST", "/v1//embeddings"),
        ("POST", "/v1/%65mbeddings"),
        ("POST", "/v1/embeddings/"),
        ("POST", "/v1/embeddings?x=1"),
        ("PUT", "/v1/embeddings"),
        ("post", "/v1/embeddings"),
    ] {
        assert!(!row.is(method, path), "{method} {path}");
    }
    let root = tempfile::tempdir().unwrap();
    let name = LendName::parse("model").unwrap();
    std::fs::create_dir_all(lends_dir(root.path())).unwrap();
    let file = lends_dir(root.path()).join("model.json");
    for (sends, read_back) in [
        (r#"["POST /v1/embeddings"]"#, true),
        (r#"["GET /v1/models"]"#, false),
        (r#"["POST /v1/%65mbeddings"]"#, false),
    ] {
        let text = format!(r#"{{"port": 8080, "kind": "llama-server", "sends": {sends}}}"#);
        std::fs::write(&file, text).unwrap();
        assert_eq!(read(root.path(), &name).is_ok(), read_back, "{sends}");
    }
}

/// A field the door does not know is refused, so a misspelt refusal is
/// never read as none; a missing file is no lend, not an error.
#[test]
fn a_declaration_is_read_strictly() {
    let root = tempfile::tempdir().unwrap();
    let name = LendName::parse("shelf").unwrap();
    assert!(read(root.path(), &name).unwrap().is_none());
    std::fs::create_dir_all(lends_dir(root.path())).unwrap();
    let file = lends_dir(root.path()).join("shelf.json");
    std::fs::write(
        &file,
        r#"{"port": 8096, "kind": "k", "limit": 3, "refusd": ["/admin"]}"#,
    )
    .unwrap();
    assert!(matches!(
        read(root.path(), &name),
        Err(LendError::Malformed { .. })
    ));
    std::fs::write(&file, r#"{"port": 0, "kind": "k", "limit": 3}"#).unwrap();
    assert!(read(root.path(), &name).is_err(), "port 0 is no port");
    for unsaid in [
        r#"{"port": 8096, "limit": 3}"#,
        r#"{"port": 8096, "kind": "k", "limit": 0}"#,
        r#"{"port": 8096, "kind": "a/b", "limit": 3}"#,
    ] {
        std::fs::write(&file, unsaid).unwrap();
        assert!(
            read(root.path(), &name).is_err(),
            "a kind absent, or a kind or limit not one, is refused, never defaulted: {unsaid}"
        );
    }
    std::fs::write(
        &file,
        r#"{"port": 8096, "kind": "k", "limit": 3, "refused": ["/admin"]}"#,
    )
    .unwrap();
    let lend = read(root.path(), &name).unwrap().unwrap();
    assert_eq!(lend.source, Source::Port(NonZeroU16::new(8096).unwrap()));
    assert_eq!(
        lend.refusing("/Admin/x").map(RefusedPath::as_str),
        Some("/admin")
    );
}

/// A lend as read, its revision left out: one the door may approve afresh
/// is read with it (`read`), which a declaration never holds.
fn unrevised(read: Result<Option<Lend>, LendError>) -> Option<Lend> {
    let mut lend = read.unwrap()?;
    lend.terms.revision = None;
    Some(lend)
}

fn lend(name: &str, port: u16) -> Lend {
    Lend {
        name: LendName::parse(name).unwrap(),
        source: Source::Port(NonZeroU16::new(port).unwrap()),
        kind: Program::parse("k").unwrap(),
        terms: crate::lend::Terms {
            since: None,
            for_programs: false,
            display: None,
            tells_origin: false,
            audience: Audience::Selected(vec!["house".to_string()]),
            keys: Vec::new(),
            limit: NonZeroU16::new(3),
            refused: vec![refused("/admin")],
            upload: None,
            allowances: Vec::new(),
            declares: Default::default(),
            conditions: Vec::new(),
            ends: None,
            governed: None,
            reads: Vec::new(),
            sign_in_with_svrngs: None,
            asks: None,
            sends: Vec::new(),
            drops: Vec::new(),
            approved: None,
            keep: None,
            follows: None,
            links: None,
            source: None,
            part_of: None,
            usual: None,
            revision: None,
        },
    }
}

/// **The door's reads never hold a lend's lock against a person's change**: a UDP door reads per datagram, and a locked
/// read refused `mutate` as Busy.
#[test]
fn a_read_takes_no_lock_so_a_person_s_change_is_never_refused_by_the_door() {
    let root = tempfile::tempdir().unwrap();
    let echo = lend("echo", 9000);
    declare(root.path(), &echo, None).unwrap();
    let name = echo.name.clone();
    let _changing = lock_lend(root.path(), &name, true).unwrap();
    let read = read(root.path(), &name).unwrap().unwrap();
    assert!(
        read.terms.revision.is_some(),
        "read whole while a change runs"
    );
}

/// What `declare` writes, `read` and `all` read back; `withdraw` takes it back with its secret, and says when there was
/// nothing to take.
#[test]
fn a_lend_declared_is_read_back_and_withdrawn_whole() {
    let root = tempfile::tempdir().unwrap();
    let mut shelf = lend("shelf", 8096);
    shelf.terms.upload = Some(Upload::from_mbit(NonZeroU32::new(30).unwrap()));
    // The kinds it reads (u5-2) come back too; planted: not written.
    shelf.terms.reads = vec![
        Program::parse("films").unwrap(),
        Program::parse("music").unwrap(),
    ];
    // What its lender approved (SHARE_BINDING §5.1), every field; planted,
    // watched failing: `write` leaving it out (read back as none).
    shelf.terms.approved = Some(eudoxia_community::binding::Approved {
        boot: Some(u64::MAX - 7),
        sockets: [0x700e, 0x100e].into(),
        cgroups: [4242].into(),
        processes: [(812, 1_763_600_000_123_456)].into(),
        at: "::1".parse().unwrap(),
        held: true,
    });
    // What it follows through restarts; planted, watched failing: `write`
    // leaving it out (read back as none).
    shelf.terms.follows = Some(crate::lend::Follows::Program {
        account: 1000,
        path: "/usr/bin/serve".into(),
        command: "5f1c".into(),
    });
    declare(root.path(), &shelf, Some(("authorization", "s3cret"))).unwrap();
    declare(root.path(), &lend("pad", 9000), None).unwrap();
    assert_eq!(
        unrevised(read(root.path(), &shelf.name)),
        Some(shelf.clone())
    );
    let names: Vec<String> = all(root.path())
        .unwrap()
        .into_iter()
        .map(|l| l.unwrap().name.to_string())
        .collect();
    assert_eq!(names, ["pad", "shelf"], "every lend, by name, nothing else");
    let secrets = secret_dir(root.path(), &shelf.name);
    assert_eq!(
        crate::declared::read_declared_in(&secrets),
        vec![("authorization".to_string(), "s3cret".to_string())]
    );

    declare(root.path(), &shelf, None).unwrap();
    assert!(
        crate::declared::read_declared_in(&secrets).is_empty(),
        "declared again with no secret, it keeps none"
    );
    assert!(withdraw(root.path(), &shelf.name).unwrap());
    assert!(read(root.path(), &shelf.name).unwrap().is_none());
    assert!(!secrets.exists());
    assert!(
        !withdraw(root.path(), &shelf.name).unwrap(),
        "nothing left to take"
    );
}

/// What the last lend of a program kept back outlasts its withdrawal; the next lend of it replaces it
/// (can-73253e18435e).
#[test]
fn the_last_lend_of_a_program_keeps_its_paths_past_its_withdrawal() {
    let root = tempfile::tempdir().unwrap();
    let kind = Program::parse("k").unwrap();
    assert!(
        last_kept(root.path(), &kind).unwrap().is_empty(),
        "no lend of it yet"
    );
    let shelf = lend("shelf", 8096);
    declare(root.path(), &shelf, None).unwrap();
    assert!(withdraw(root.path(), &shelf.name).unwrap());
    assert_eq!(last_kept(root.path(), &kind).unwrap(), [refused("/admin")]);
    let mut open = lend("open", 8097);
    open.terms.refused.clear();
    declare(root.path(), &open, None).unwrap();
    let last = last_kept(root.path(), &kind).unwrap();
    assert!(last.is_empty(), "the last lend's, not the strongest");
    std::fs::write(last_path(root.path(), &kind), "[\"admin\"]").unwrap();
    assert!(matches!(
        last_kept(root.path(), &kind),
        Err(LendError::NotAPath(_))
    ));
}

/// A V1.12.2 lend written again keeps its unread `owner`, `sandbox` and `command`, so V1.12.2 restarted finds its own
/// (SHARE_BINDING_REVIEWS §6 #9).
#[test]
fn a_lend_from_v1_12_2_written_again_keeps_what_v1_12_2_wrote() {
    let root = tempfile::tempdir().unwrap();
    let dir = lends_dir(root.path());
    std::fs::create_dir_all(&dir).unwrap();
    let then = r#"{"port":8096,"kind":"k","groups":["g"],"owner":501,"sandbox":"no","command":{"name":"serve","digest":"5f1c"}}"#;
    std::fs::write(dir.join("old.json"), then).unwrap();
    let name = LendName::parse("old").unwrap();
    assert_eq!(
        read(root.path(), &name).unwrap().unwrap().terms.approved,
        None
    );
    assert!(set_audience(root.path(), &name, vec!["h".into()]).unwrap());
    let now: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("old.json")).unwrap()).unwrap();
    assert_eq!(now["groups"], serde_json::json!(["h"]));
    assert_eq!(now["owner"], serde_json::json!(501));
    assert_eq!(now["sandbox"], serde_json::json!("no"));
    assert_eq!(now["command"]["digest"], serde_json::json!("5f1c"));
}

/// A lend keeps the day it was first lent through changes and republishing; one from before this says none and stays
/// none, never today.
#[test]
fn a_lend_keeps_when_it_was_first_lent_and_an_old_one_says_none() {
    let root = tempfile::tempdir().unwrap();
    let shelf = lend("shelf", 8096);
    let since = |name: &str| {
        read(root.path(), &LendName::parse(name).unwrap())
            .unwrap()
            .unwrap()
            .terms
            .since
    };
    let again = |lend: &Lend| {
        let rev = revision(root.path(), &lend.name).unwrap();
        publish(root.path(), lend.clone(), rev, (Credentials::Keep, false)).unwrap();
    };
    again(&shelf);
    let now = crate::door::unix_now().unwrap();
    assert!(since("shelf").is_some_and(|s| (now - 60..=now).contains(&s)));
    let dir = lends_dir(root.path());
    for (name, then) in [("then", r#","since":1000"#), ("old", "")] {
        let text = format!(r#"{{"port":8097,"kind":"k","groups":["g"]{then}}}"#);
        std::fs::write(dir.join(format!("{name}.json")), text).unwrap();
        mutate(root.path(), &LendName::parse(name).unwrap(), |l| {
            l.terms.for_programs = true
        })
        .unwrap();
    }
    assert_eq!((since("then"), since("old")), (Some(1000), None));
    again(&lend("then", 8097));
    assert_eq!(
        since("then"),
        Some(1000),
        "published again, it keeps its day"
    );
}

/// A declaration holding a lender's own sign-in is refused as an unknown field, never ignored: sign-in is the door's
/// own (SIGN_IN_WITH_SVRNGS §5, §8 9).
#[test]
fn an_old_declaration_s_sign_in_is_refused_not_ignored() {
    let root = tempfile::tempdir().unwrap();
    let name = LendName::parse("signed").unwrap();
    std::fs::create_dir_all(lends_dir(root.path())).unwrap();
    let file = lends_dir(root.path()).join("signed.json");
    for unknown in [
        r#"{"port": 8096, "kind": "k", "sign_in": 9000}"#,
        r#"{"port": 8096, "kind": "k", "sign_in_with_svrngs": {}, "bogus": true}"#,
    ] {
        std::fs::write(&file, unknown).unwrap();
        match read(root.path(), &name) {
            Err(LendError::Malformed { .. }) => {}
            other => panic!("a declaration holding an unknown field is read: {other:?}"),
        }
    }
}

/// A lend's upload is its lender's to state: absent is none, never a default; zero is refused; a stated one reads back
/// in bits a second.
#[test]
fn an_upload_is_declared_or_absent_never_defaulted() {
    let root = tempfile::tempdir().unwrap();
    let name = LendName::parse("shelf").unwrap();
    std::fs::create_dir_all(lends_dir(root.path())).unwrap();
    let file = lends_dir(root.path()).join("shelf.json");
    std::fs::write(&file, r#"{"port": 8096, "kind": "k", "limit": 3}"#).unwrap();
    assert_eq!(
        read(root.path(), &name).unwrap().unwrap().terms.upload,
        None
    );
    std::fs::write(
        &file,
        r#"{"port": 8096, "kind": "k", "limit": 3, "upload_bps": 0}"#,
    )
    .unwrap();
    assert!(read(root.path(), &name).is_err(), "no upload is not one");
    std::fs::write(
        &file,
        r#"{"port": 8096, "kind": "k", "limit": 3, "upload_bps": 30000000}"#,
    )
    .unwrap();
    let upload = read(root.path(), &name)
        .unwrap()
        .unwrap()
        .terms
        .upload
        .unwrap();
    assert_eq!(upload.bps(), 30_000_000);
    assert_eq!(upload.to_string(), "30 Mbit/s");
    assert_eq!(
        Upload(NonZeroU64::new(1_500_000).unwrap()).to_string(),
        "1500000 bit/s"
    );
}

/// A pre-bash-limit declaration reads as it was (a limit of three refuses a fourth); one naming no limit lets everyone
/// in: absence held, never a number.
#[test]
fn a_limit_declared_is_kept_and_one_absent_is_none() {
    use crate::door::limit::{Counts, Verdict};
    use crate::network::Whereabouts;
    #[expect(
        clippy::disallowed_methods,
        reason = "the time is the counts' argument"
    )]
    let now = std::time::Instant::now();
    let root = tempfile::tempdir().unwrap();
    let name = LendName::parse("shelf").unwrap();
    std::fs::create_dir_all(lends_dir(root.path())).unwrap();
    let file = lends_dir(root.path()).join("shelf.json");
    let fourth = |text: &str| {
        std::fs::write(&file, text).unwrap();
        let lend = read(root.path(), &name).unwrap().unwrap();
        let mut counts = Counts::default();
        for who in ["ana", "bo", "cy"] {
            counts.ask((&lend, None), who, Whereabouts::Away, now);
        }
        counts.ask((&lend, None), "dee", Whereabouts::Away, now)
    };
    let before = "{\n  \"port\": 8096,\n  \"kind\": \"k\",\n  \"limit\": 3,\n  \"refused\": []\n}";
    assert!(matches!(fourth(before), Verdict::Full { using: 3, .. }));
    let unnamed = r#"{"port": 8096, "kind": "k", "refused": []}"#;
    assert!(matches!(fourth(unnamed), Verdict::In { .. }));
}

/// A sign-in client uses allowed characters, is kept at 0600 (refused on read otherwise), never beside a lend's own
/// password (SIGN_IN_WITH_SVRNGS §5).
#[cfg(unix)]
#[test]
fn a_sign_in_client_is_checked_written_owner_only_and_never_both() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let mut shelf = lend("shelf", 8096);
    let client = SignInWithSvrngs {
        client_id: "abc.DEF-1_~".into(),
        client_secret: Some("s3cret-._~".into()),
    };
    shelf.terms.sign_in_with_svrngs = Some(client.clone());
    declare(root.path(), &shelf, None).unwrap();
    assert_eq!(
        unrevised(read(root.path(), &shelf.name)),
        Some(shelf.clone())
    );
    let file = lends_dir(root.path()).join("shelf.json");
    assert_eq!(
        std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600,
        "the declaration holding a secret is owner-only"
    );

    std::fs::write(
        &file,
        r#"{"port":8096,"kind":"k","sign_in_with_svrngs":{"client_id":"a b","client_secret":"x"}}"#,
    )
    .unwrap();
    assert!(
        matches!(read(root.path(), &shelf.name), Err(LendError::NotAClient)),
        "a client outside the alphabet is refused, never repaired"
    );

    assert!(
        matches!(
            declare(root.path(), &shelf, Some(("authorization", "s3cret"))),
            Err(LendError::TwoSecrets)
        ),
        "a lend declares its own password or a sign-in, never both"
    );
}

/// A declaration naming no groups is legacy and needs selection, never all groups; a selection reaches only its IDs.
#[test]
fn a_lend_with_no_selection_reaches_nothing_and_a_selection_reaches_its_ids() {
    let root = tempfile::tempdir().unwrap();
    let name = LendName::parse("jellyfin").unwrap();
    std::fs::create_dir_all(lends_dir(root.path())).unwrap();
    let file = lends_dir(root.path()).join("jellyfin.json");
    std::fs::write(&file, r#"{"port": 8096, "kind": "k", "refused": []}"#).unwrap();
    let legacy = read(root.path(), &name).unwrap().unwrap();
    assert_eq!(legacy.terms.audience, Audience::Legacy);
    assert!(
        !legacy.terms.audience.reaches("house") && !legacy.terms.audience.reaches("trip"),
        "a legacy declaration reaches no group"
    );
    std::fs::write(
        &file,
        r#"{"port": 8096, "kind": "k", "refused": [], "groups": ["house"]}"#,
    )
    .unwrap();
    let scoped = read(root.path(), &name).unwrap().unwrap();
    assert_eq!(
        scoped.terms.audience,
        Audience::Selected(vec!["house".into()])
    );
    assert!(scoped.terms.audience.reaches("house"));
    assert!(!scoped.terms.audience.reaches("trip"));
    assert_eq!(
        scoped.terms.audience.ids(),
        Some(["house".to_string()].as_slice())
    );
}

/// An audience edit keeps every other field; a limit edit keeps the audience, so it never restores a grant another
/// narrowed (LENDING_SCOPE §"Updates").
#[test]
fn an_audience_edit_keeps_the_rest_and_a_limit_edit_keeps_the_audience() {
    let root = tempfile::tempdir().unwrap();
    let mut jellyfin = lend("jellyfin", 8096);
    jellyfin.terms.audience = Audience::Selected(vec!["house".into()]);
    jellyfin.terms.upload = Some(Upload::from_mbit(NonZeroU32::new(30).unwrap()));
    declare(root.path(), &jellyfin, Some(("authorization", "s3cret"))).unwrap();
    let file = lends_dir(root.path()).join("jellyfin.json");

    set_audience(
        root.path(),
        &jellyfin.name,
        vec!["house".into(), "trip".into()],
    )
    .unwrap();
    let after = read(root.path(), &jellyfin.name).unwrap().unwrap();
    assert_eq!(
        after.terms.audience,
        Audience::Selected(vec!["house".into(), "trip".into()])
    );
    assert_eq!(
        after.terms.upload, jellyfin.terms.upload,
        "the upload is kept"
    );
    assert_eq!(after.kind, jellyfin.kind, "the kind is kept");
    assert_eq!(
        crate::declared::read_declared_in(&secret_dir(root.path(), &jellyfin.name)),
        vec![("authorization".to_string(), "s3cret".to_string())],
        "the declared password is kept"
    );
    let bytes_before = std::fs::read_to_string(&file).unwrap();
    assert!(bytes_before.contains("trip"), "the audience is written");

    mutate(root.path(), &jellyfin.name, |l| {
        l.terms.limit = NonZeroU16::new(5)
    })
    .unwrap();
    let after_limit = read(root.path(), &jellyfin.name).unwrap().unwrap();
    assert_eq!(
        after_limit.terms.audience,
        Audience::Selected(vec!["house".into(), "trip".into()]),
        "a limit edit preserves the audience"
    );
    assert_eq!(after_limit.terms.limit, NonZeroU16::new(5));
}

/// A lend as a list tells it, lent to `groups`, carried in `carried`.
fn offered(groups: Option<Vec<String>>, carried: Option<&str>) -> Offered {
    Offered {
        token: None,
        trusts: Vec::new(),
        measured: None,
        given: Vec::new(),
        ends: None,
        ended: false,
        mine: None,
        holds: None,
        links: None,
        source: None,
        since: None,
        for_programs: false,
        display: None,
        name: LendName::parse("jellyfin").unwrap(),
        kind: Program::parse("k").unwrap(),
        limit: None,
        using: 0,
        upload: None,
        reads: Vec::new(),
        asks: None,
        group: carried.map(str::to_string),
        groups,
        raw: None,
        sends: Vec::new(),
        answering: None,
        unready: None,
        held: None,
        closed: None,
        release: None,
        answers: None,
        unread: None,
        part_of: None,
        usual: None,
    }
}

/// `listed` discloses a declared lend only through a selected ID, a legacy or paused one never, and a carried app only
/// in its own group.
#[test]
fn a_lend_is_listed_only_through_a_group_it_is_lent_to() {
    let house = |g: &str| g == "house";
    assert!(offered(Some(vec!["house".into()]), None).listed(house));
    assert!(!offered(Some(vec!["house".into()]), None).listed(|g| g == "trip"));
    assert!(
        !offered(None, None).listed(|_| true),
        "a legacy declaration is not listed even to a member of every group"
    );
    assert!(
        !offered(Some(Vec::new()), None).listed(|_| true),
        "a paused lend is not listed"
    );
    assert!(offered(Some(vec!["house".into()]), Some("house")).listed(house));
    assert!(!offered(Some(vec!["house".into()]), Some("house")).listed(|g| g == "trip"));
    // A member's lend, flattened beside its own `version`, reads each back where written; field-name clashes are
    // another test's.
    let mut lend = offered(Some(vec!["house".into()]), None);
    lend.release = Some("1.18.0".into());
    let lending = crate::node::Lending {
        person: crate::Person::parse("ada").unwrap(),
        key: "k".into(),
        relay: None,
        version: 6,
        offered: lend,
    };
    let said = serde_json::to_string(&lending).unwrap();
    let read: crate::node::Lending = serde_json::from_str(&said).unwrap();
    assert_eq!(
        (read.version, read.offered.release.as_deref()),
        (6, Some("1.18.0"))
    );
    // Listed, it tells only the groups the asker shares, never the rest of
    // its audience. Planted: the whole selection disclosed.
    let mut both = offered(Some(vec!["house".into(), "trip".into()]), None);
    assert!(both.listed(house));
    assert_eq!(both.groups, Some(vec!["house".into()]), "trip is not told");
}

/// Parts flattened into one object share no field name: serde lets duplicates in, and a page reads the last while
/// svrngs refuses the whole (7fcd888c1).
#[test]
fn no_two_parts_of_a_flattened_object_share_a_name() {
    use crate::node::Lending;
    use fields::{disjoint, fields};
    // serde names no field of a flattening type, so Lending's are named here; the pattern has no `..`, so a new Lending
    // field fails to compile until named.
    let _ = |lending: Lending| {
        let Lending {
            person: _,
            key: _,
            relay: _,
            version: _,
            offered: _,
        } = lending;
    };
    let own = ["person", "key", "relay", "version"];
    // serde's list leaves out a field skipped on read, `unread`, which a
    // lender's own list still writes: the names a lend with it set writes
    // join the list.
    let mut lend = offered(None, None);
    lend.unread = Some(crate::uid::Unread::NoReader);
    let written = serde_json::to_value(&lend).unwrap();
    let mut lent = fields::<Offered>().to_vec();
    lent.extend(written.as_object().unwrap().keys().map(String::as_str));
    // What lists add beside a lend's names: surface.rs `told`, carried.rs `said`, and the page's spreads of it.
    // Planted: `usual` here.
    let page = [
        "origin",
        "check",
        "reading",
        "title",
        "about",
        "brought",
        "label",
        "called",
        "yours",
        "sharing",
        "proposed",
        "borrowing",
        "activity",
    ];
    assert!(
        ["part_of", "usual"].iter().all(|n| lent.contains(n)),
        "a set's two names are Offered's: {lent:?}"
    );
    disjoint(&[("Lending", &own), ("Offered", &lent), ("the page's", &page)]);
    // A lend's file, its parts tied to Declared the same way.
    let _ = |declared: Declared<'_>| {
        let Declared {
            head: _,
            terms: _,
            before: _,
        } = declared;
    };
    disjoint(&[
        ("Head", fields::<Head>()),
        ("Terms", fields::<Terms>()),
        ("BEFORE", &BEFORE),
    ]);
}

/// origin/main's `LendFile` (lend.rs:282-306 at d6d2a120), verbatim but its name: the pre-groups parser a downgrade
/// would run on these files.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct OldLendFile {
    port: NonZeroU16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    raw: Option<Raw>,
    kind: Program,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    limit: Option<NonZeroU16>,
    #[serde(default)]
    refused: Vec<String>,
    #[serde(
        default,
        rename = "upload_bps",
        skip_serializing_if = "Option::is_none"
    )]
    upload: Option<Upload>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    reads: Vec<Program>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sign_in_with_svrngs: Option<SignInWithSvrngs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    asks: Option<String>,
}

/// A svrngs from before ends refuses a lend with one, and reads a newer list whole (GIVE_BUT_BOUNDED §6). Planted:
/// `Offered` refusing unknown names.
#[test]
fn an_older_svrngs_refuses_a_lend_with_an_end_and_reads_a_newer_list_whole() {
    let lent = r#"{"port":8096,"kind":"media","limit":2}"#;
    assert!(serde_json::from_str::<OldLendFile>(lent).is_ok());
    let ending = r#"{"port":8096,"kind":"media","limit":2,"ends":1900000000}"#;
    assert!(serde_json::from_str::<OldLendFile>(ending).is_err());
    // A list's reader before `ends` and `ended` meets them as this one meets a name from later.
    let mut listed = offered(Some(vec!["house".into()]), None);
    (listed.ends, listed.ended) = (Some(1_900_000_000), true);
    let mut newer = serde_json::to_value(&listed).unwrap();
    assert_eq!(
        (&newer["ends"], &newer["ended"]),
        (&1_900_000_000.into(), &true.into())
    );
    newer["a_name_from_later"] = 1.into();
    let read: Offered = serde_json::from_value(newer).unwrap();
    assert_eq!(read, listed);
}

/// A legacy declaration is stamped `"groups": null` once, so an old parser refuses it rather than lend to every group;
/// a failed stamp leaves it unlisted.
#[cfg(unix)]
#[test]
fn a_legacy_declaration_is_stamped_once_so_an_old_parser_refuses_it() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let lends = lends_dir(dir.path());
    std::fs::create_dir_all(&lends).unwrap();
    let client = r#"{"client_id":"svrngs-media","client_secret":"s3cret"}"#;
    let legacy =
        format!(r#"{{"port":8096,"kind":"media","limit":2,"sign_in_with_svrngs":{client}}}"#);
    std::fs::write(lends.join("media.json"), &legacy).unwrap();
    assert!(
        serde_json::from_str::<OldLendFile>(&legacy).is_ok(),
        "the old parser reads legacy"
    );
    stamp(dir.path(), &[]);
    let stamped = std::fs::read_to_string(lends.join("media.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&stamped).unwrap();
    assert_eq!(json["groups"], serde_json::Value::Null, "{stamped}");
    assert!(
        json.as_object().unwrap().contains_key("groups"),
        "{stamped}"
    );
    assert!(
        serde_json::from_str::<OldLendFile>(&stamped).is_err(),
        "an old svrngs refuses it"
    );
    let name = LendName::parse("media").unwrap();
    let media = read(dir.path(), &name).unwrap().unwrap();
    assert_eq!(media.terms.audience, Audience::Legacy);
    assert_eq!(
        (media.terms.limit, media.terms.sign_in_with_svrngs.is_some()),
        (NonZeroU16::new(2), true)
    );
    stamp(dir.path(), &[]);
    assert_eq!(
        std::fs::read_to_string(lends.join("media.json")).unwrap(),
        stamped,
        "once"
    );

    std::fs::write(lends.join("pad.json"), r#"{"port":9,"kind":"pad"}"#).unwrap();
    std::fs::set_permissions(&lends, std::fs::Permissions::from_mode(0o555)).unwrap();
    stamp(dir.path(), &[]);
    std::fs::set_permissions(&lends, std::fs::Permissions::from_mode(0o755)).unwrap();
    let pad = std::fs::read_to_string(lends.join("pad.json")).unwrap();
    assert_eq!(
        pad, r#"{"port":9,"kind":"pad"}"#,
        "an unwritable stamp leaves it"
    );
    let pad = read(dir.path(), &LendName::parse("pad").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(
        pad.terms.audience,
        Audience::Legacy,
        "and it reaches nobody"
    );

    let house = vec!["house".to_string()];
    stamp(dir.path(), &house);
    let audience = |name: &str| {
        let name = LendName::parse(name).unwrap();
        read(dir.path(), &name).unwrap().unwrap().terms.audience
    };
    assert_eq!(audience("media"), Audience::Selected(house.clone()));
    assert_eq!(audience("pad"), Audience::Selected(house.clone()));
    let kept = read(dir.path(), &LendName::parse("media").unwrap()).unwrap();
    assert_eq!(
        kept.unwrap().terms.limit,
        NonZeroU16::new(2),
        "the rest kept"
    );
    let later = vec!["house".to_string(), "later".to_string()];
    stamp(dir.path(), &later);
    assert_eq!(audience("media"), Audience::Selected(house), "a snapshot");
    std::fs::write(
        lends.join("still.json"),
        r#"{"port":9,"kind":"pad","groups":[]}"#,
    )
    .unwrap();
    stamp(dir.path(), &later);
    assert_eq!(
        audience("still"),
        Audience::Selected(Vec::new()),
        "paused stays paused"
    );
}

/// A withdrawal is serialized with every other change: asked while a change holds the lock, it is busy, so the change
/// can't write back a withdrawn lend.
#[test]
fn a_withdrawal_while_a_change_holds_the_lend_is_busy_never_undone() {
    let root = tempfile::tempdir().unwrap();
    let shelf = lend("shelf", 9);
    declare(root.path(), &shelf, None).unwrap();
    let mut during = None;
    let changed = mutate(root.path(), &shelf.name, |l| {
        during = Some(withdraw(root.path(), &shelf.name));
        l.terms.limit = NonZeroU16::new(5);
    });
    assert!(changed.unwrap(), "the change is written");
    let said = during.unwrap();
    let back = read(root.path(), &shelf.name).unwrap().is_some();
    assert!(
        !(matches!(said, Ok(true)) && back),
        "withdraw said it withdrew, and the change wrote the lend back"
    );
    assert!(matches!(said, Err(LendError::Busy { .. })), "{said:?}");
    assert!(
        withdraw(root.path(), &shelf.name).unwrap(),
        "taken once let go"
    );
    assert_eq!(
        read(root.path(), &shelf.name).unwrap(),
        None,
        "and it stays withdrawn"
    );
}

#[test]
fn w1_a_tombstone_is_not_a_declaration() {
    let root = tempfile::tempdir().unwrap();
    let shelf = lend("shelf", 9);
    let other = lend("pad", 10);
    declare(root.path(), &shelf, None).unwrap();
    declare(root.path(), &other, None).unwrap();
    let before = revision(root.path(), &shelf.name).unwrap();
    assert!(withdraw(root.path(), &shelf.name).unwrap());
    let listed = all(root.path()).unwrap();
    assert_eq!(
        listed.len(),
        1,
        "a tombstone must not enter the listing: {listed:?}"
    );
    assert_eq!(listed[0].as_ref().unwrap().name, other.name);
    assert_eq!(revision(root.path(), &shelf.name).unwrap(), before + 1);
}

#[test]
fn w1_a_concurrent_withdrawal_wins() {
    let root = tempfile::tempdir().unwrap();
    let shelf = lend("shelf", 9);
    declare(root.path(), &shelf, None).unwrap();
    let (ready, racing) = std::sync::mpsc::sync_channel(0);
    let (release, withdrawn) = std::sync::mpsc::sync_channel(0);
    std::thread::scope(|scope| {
        let (dir, draft) = (root.path(), &shelf);
        let confirmation = scope.spawn(move || {
            let previewed = revision(dir, &draft.name).unwrap();
            ready.send(()).unwrap();
            withdrawn.recv().unwrap();
            publish(dir, draft.clone(), previewed, (Credentials::Keep, false))
        });
        racing.recv().unwrap();
        let stopped = withdraw(root.path(), &shelf.name);
        release.send(()).unwrap();
        assert!(stopped.unwrap());
        let result = confirmation.join().unwrap();
        assert!(
            matches!(result, Err(LendError::RevisionChanged(_))),
            "withdrawal lost: {result:?}"
        );
    });
    assert!(read(root.path(), &shelf.name).unwrap().is_none());
}

#[test]
fn w1_stale_publication_cannot_resurrect_or_overwrite_a_share() {
    let root = tempfile::tempdir().unwrap();
    let mut shelf = lend("shelf", 9);
    let path = root.path();
    let lagged = revision(path, &shelf.name).unwrap();
    // Stop sharing can race even the first confirmation for this name.
    assert!(!withdraw(path, &shelf.name).unwrap());
    let expect_stale = |draft: &Lend, at| {
        let result = publish(path, draft.clone(), at, (Credentials::Keep, false));
        assert!(
            matches!(result, Err(LendError::RevisionChanged(_))),
            "stale publication was not refused: {result:?}"
        );
    };
    expect_stale(&shelf, lagged);
    let fresh = revision(path, &shelf.name).unwrap();
    let published = publish(path, shelf.clone(), fresh, (Credentials::Keep, false)).unwrap();
    let previewed = revision(path, &shelf.name).unwrap();
    assert_eq!(published, previewed);
    assert!(withdraw(path, &shelf.name).unwrap());
    expect_stale(&shelf, previewed);
    assert!(read(path, &shelf.name).unwrap().is_none());

    // Even a byte-for-byte redeclaration does not restore the old revision.
    declare(path, &shelf, None).unwrap();
    expect_stale(&shelf, previewed);
    let before_edit = revision(path, &shelf.name).unwrap();
    set_audience(path, &shelf.name, vec!["house".into()]).unwrap();
    shelf.terms.limit = NonZeroU16::new(5);
    expect_stale(&shelf, before_edit);
    let kept = read(path, &shelf.name).unwrap().unwrap();
    assert_eq!(
        kept.terms.audience,
        Audience::Selected(vec!["house".into()])
    );
    assert_ne!(kept.terms.limit, shelf.terms.limit);
}

/// A re-declaration is serialized with other changes (audit F4): a narrowing asked during a limit change is busy, so a
/// stale write never undoes it.
#[test]
fn a_redeclaration_while_a_change_holds_the_lend_is_busy_never_undone() {
    let root = tempfile::tempdir().unwrap();
    let both = Audience::Selected(vec!["house".into(), "trip".into()]);
    let mut shelf = lend("shelf", 9);
    shelf.terms.audience = both;
    declare(root.path(), &shelf, None).unwrap();
    let mut narrowed = shelf.clone();
    narrowed.terms.audience = Audience::Selected(vec!["house".into()]);
    let mut during = None;
    let changed = mutate(root.path(), &shelf.name, |l| {
        during = Some(declare(root.path(), &narrowed, None));
        l.terms.limit = NonZeroU16::new(5);
    });
    assert!(changed.unwrap(), "the change is written");
    let said = during.unwrap();
    let now = read(root.path(), &shelf.name)
        .unwrap()
        .unwrap()
        .terms
        .audience;
    assert!(
        !(said.is_ok() && now != narrowed.terms.audience),
        "declare said it narrowed, and the change wrote the old audience back"
    );
    assert!(matches!(said, Err(LendError::Busy { .. })), "{said:?}");
    declare(root.path(), &narrowed, None).unwrap();
    let kept = read(root.path(), &shelf.name)
        .unwrap()
        .unwrap()
        .terms
        .audience;
    assert_eq!(kept, narrowed.terms.audience, "taken once let go");
}

/// A program started while a change holds the lock shares its open file, so a lock released by close alone stays held;
/// the next change must not be busy.
#[test]
fn a_change_let_go_is_never_held_by_a_program_starting_at_the_time() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;
    let root = tempfile::tempdir().unwrap();
    let pad = lend("pad", 9000);
    let (started, done) = (
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicBool::new(false)),
    );
    let starting = std::thread::spawn({
        let (started, done) = (started.clone(), done.clone());
        move || {
            while !done.load(Ordering::Relaxed) {
                // Windows has no /usr/bin/true; cmd's `exit` is as quick.
                let (program, args): (&str, &[&str]) = if cfg!(windows) {
                    ("cmd", &["/c", "exit"])
                } else {
                    ("/usr/bin/true", &[])
                };
                std::process::Command::new(program)
                    .args(args)
                    .status()
                    .unwrap();
                started.fetch_add(1, Ordering::Relaxed);
            }
        }
    });
    let mut changes = 0;
    // Until the starter stops too: its panic is this test's, never a hang.
    while (changes < 100 || started.load(Ordering::Relaxed) < 100) && !starting.is_finished() {
        let changed =
            declare(root.path(), &pad, None).and_then(|()| withdraw(root.path(), &pad.name));
        assert!(changed.is_ok(), "change {changes}: {changed:?}");
        changes += 1;
    }
    done.store(true, Ordering::Relaxed);
    starting.join().unwrap();
}

/// Unreadable declarations are an error, never no lends (routes answer 500, door.rs `offered`); no lends directory at
/// all is lending nothing.
#[test]
fn declarations_that_cannot_be_read_are_an_error_never_none() {
    let dir = tempfile::tempdir().unwrap();
    assert!(all(dir.path()).unwrap().is_empty(), "none declared");
    std::fs::write(lends_dir(dir.path()), "not a directory").unwrap();
    assert!(matches!(all(dir.path()), Err(LendError::Unreadable { .. })));
}

/// A key as a pass names its signer, 64 lowercase hex, and nothing else.
fn signer(byte: char) -> Signer {
    Signer::parse(&byte.to_string().repeat(64)).unwrap()
}

/// A file with no key is byte for byte today's; one with a key adds `keys`, which an older build refuses as unknown
/// (I14).
#[test]
fn a_file_with_no_key_is_today_s_and_one_with_a_key_is_refused_by_an_older_build() {
    let root = tempfile::tempdir().unwrap();
    let shelf = lend("shelf", 8096);
    declare(root.path(), &shelf, None).unwrap();
    let file = lends_dir(root.path()).join("shelf.json");
    let today = r#"{
  "port": 8096,
  "kind": "k",
  "groups": [
    "house"
  ],
  "limit": 3,
  "refused": [
    "/admin"
  ]
}"#;
    assert_eq!(std::fs::read_to_string(&file).unwrap(), today);

    assert_eq!(
        trust(root.path(), &shelf.name, signer('a'), "Film Club".into()).unwrap(),
        Trusting::Added
    );
    let mut with: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let keys = with.remove("keys").expect("a key trusted is written");
    assert_eq!(
        keys,
        serde_json::json!([{"key": "a".repeat(64), "name": "Film Club", "longest": 300, "since": 2}])
    );
    let without: serde_json::Value = serde_json::from_str(today).unwrap();
    assert_eq!(
        serde_json::Value::Object(with.clone()),
        without,
        "keys is all that changed"
    );
    with.insert("keyz".into(), keys);
    std::fs::write(&file, serde_json::to_string(&with).unwrap()).unwrap();
    assert!(
        matches!(
            read(root.path(), &shelf.name),
            Err(LendError::Malformed { .. })
        ),
        "a field the reader does not know is refused, as an older build refuses keys"
    );
}

/// A key's entry is stamped with the revision of the change that adds it (DESIGN §3); re-added is a new entry; another
/// spelling is refused.
#[test]
fn a_key_is_stamped_with_the_revision_that_adds_it_and_added_again_is_another_entry() {
    let root = tempfile::tempdir().unwrap();
    let shelf = lend("shelf", 8096);
    declare(root.path(), &shelf, None).unwrap();
    let keys = || read(root.path(), &shelf.name).unwrap().unwrap().terms.keys;
    let at = || revision(root.path(), &shelf.name).unwrap();
    let words = |w: &str| w.to_string();

    assert_eq!(
        trust(root.path(), &shelf.name, signer('a'), words("Film Club")).unwrap(),
        Trusting::Added
    );
    let first = keys();
    assert_eq!(first.len(), 1);
    assert_eq!(
        (first[0].since(), &first[0].name),
        (at(), &words("Film Club"))
    );
    assert_eq!(
        trust(root.path(), &shelf.name, signer('b'), words("Waller Block")).unwrap(),
        Trusting::Added
    );
    assert_eq!(keys()[1].since(), at(), "each entry its own change's");

    mutate(root.path(), &shelf.name, |l| {
        l.terms.keys.retain(|k| k.key != signer('a'))
    })
    .unwrap();
    assert_eq!(
        trust(root.path(), &shelf.name, signer('a'), words("Film Club")).unwrap(),
        Trusting::Added
    );
    let again = keys().into_iter().find(|k| k.key == signer('a')).unwrap();
    assert_eq!(again.since(), at());
    assert_ne!(again, first[0], "added again, another entry");

    let before = keys();
    let rev = revision(root.path(), &shelf.name).unwrap();
    publish(root.path(), shelf.clone(), rev, (Credentials::Keep, false)).unwrap();
    assert_eq!(keys(), before, "published again, its keys are kept");
    assert_eq!(
        trust(
            root.path(),
            &LendName::parse("none").unwrap(),
            signer('c'),
            words("x")
        )
        .unwrap(),
        Trusting::Unlent
    );

    for spelled in [
        "A".repeat(64),
        "a".repeat(63),
        "g".repeat(64),
        format!(" {}", "a".repeat(63)),
    ] {
        assert!(
            matches!(Signer::parse(&spelled), Err(LendError::NotAKey(_))),
            "{spelled:?}"
        );
    }
    let file = lends_dir(root.path()).join("shelf.json");
    let text = std::fs::read_to_string(&file)
        .unwrap()
        .replace(&"b".repeat(64), &"B".repeat(64));
    std::fs::write(&file, text).unwrap();
    assert!(
        read(root.path(), &shelf.name).is_err(),
        "a key in a file in another spelling"
    );
}

/// A lend its lender is using keeps its declaration intact; a passed end reads as shared again, writing nothing (DESIGN
/// §3; LENDER_HOLD §3.1).
#[test]
fn a_lend_its_lender_is_using_keeps_its_terms_and_comes_back_by_itself() {
    let root = tempfile::tempdir().unwrap();
    let shelf = lend("shelf", 8096);
    declare(root.path(), &shelf, Some(("authorization", "s3cret"))).unwrap();
    let declared = lends_dir(root.path()).join("shelf.json");
    let before = std::fs::read(&declared).unwrap();
    let at = |from, back| Some(Mine { from, back });

    assert!(keep_mine(root.path(), &shelf.name, Some(Back::At(1_000)), 900).unwrap());
    assert_eq!(
        mine(root.path(), &shelf.name, Some(999)).unwrap(),
        at(900, Back::At(1_000))
    );
    assert_eq!(
        mine(root.path(), &shelf.name, Some(1_000)).unwrap(),
        None,
        "its end passed"
    );
    assert_eq!(
        mine(root.path(), &shelf.name, None).unwrap(),
        at(900, Back::At(1_000)),
        "no clock: not passed"
    );
    assert_eq!(
        std::fs::read(&declared).unwrap(),
        before,
        "its declaration untouched"
    );
    assert_eq!(
        unrevised(read(root.path(), &shelf.name)),
        Some(shelf.clone())
    );

    assert!(keep_mine(root.path(), &shelf.name, Some(Back::Done), 950).unwrap());
    let kept = std::fs::read_to_string(mine_path(root.path(), &shelf.name)).unwrap();
    assert_eq!(
        kept, r#"{"from":900,"back":"done"}"#,
        "a new end never moves its grace"
    );
    assert_eq!(
        mine(root.path(), &shelf.name, Some(i64::MAX)).unwrap(),
        at(900, Back::Done)
    );
    assert!(keep_mine(root.path(), &shelf.name, None, 960).unwrap());
    assert_eq!(
        mine(root.path(), &shelf.name, Some(0)).unwrap(),
        None,
        "done, shared again"
    );
    assert!(
        keep_mine(root.path(), &shelf.name, None, 960).unwrap(),
        "done twice is done"
    );
    assert!(keep_mine(root.path(), &shelf.name, Some(Back::Done), 970).unwrap());
    assert_eq!(
        mine(root.path(), &shelf.name, None).unwrap(),
        at(970, Back::Done),
        "a hold after done begins now"
    );

    let other = LendName::parse("none").unwrap();
    assert!(
        !keep_mine(root.path(), &other, Some(Back::Done), 0).unwrap(),
        "nothing lent by that name"
    );
    assert!(!mine_path(root.path(), &other).exists());

    std::fs::write(
        mine_path(root.path(), &shelf.name),
        r#"{"from":1,"back":"done","why":1}"#,
    )
    .unwrap();
    assert!(
        mine(root.path(), &shelf.name, Some(0)).is_err(),
        "a field it does not know"
    );
    assert!(withdraw(root.path(), &shelf.name).unwrap());
    assert!(
        !mine_path(root.path(), &shelf.name).exists(),
        "withdrawn whole"
    );
}

/// A hold whose end is at or before now is refused in words, nothing kept: it would read as shared at once while its
/// lender thinks it held (§3.1).
#[test]
fn a_hold_whose_end_has_passed_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let shelf = lend("shelf", 8096);
    declare(root.path(), &shelf, None).unwrap();
    for at in [999, 1_000] {
        let kept = keep_mine(root.path(), &shelf.name, Some(Back::At(at)), 1_000);
        assert!(matches!(kept, Err(LendError::Passed)), "{at}: {kept:?}");
    }
    assert!(
        !mine_path(root.path(), &shelf.name).exists(),
        "nothing kept"
    );
    let said = LendError::Passed.to_string();
    assert!(said.contains("passed") && said.contains("later"), "{said}");
}

/// A limit that would pause sharing is asked under the lend's lock, so a change holding it is busy, never answered from
/// stale state (LENDER_HOLD §3.10).
#[test]
fn a_limit_that_would_pause_sharing_is_asked_under_the_lends_lock() {
    let root = tempfile::tempdir().unwrap();
    let mut shelf = lend("shelf", 8096);
    shelf.terms.limit = NonZeroU16::new(4);
    declare(root.path(), &shelf, None).unwrap();
    assert!(keep_mine(root.path(), &shelf.name, Some(Back::Done), 5).unwrap());
    let one = NonZeroU16::new(1);
    {
        let _another = lock_lend(root.path(), &shelf.name, true).unwrap();
        let asked = limit(root.path(), &shelf.name, one, false);
        assert!(matches!(asked, Err(LendError::Busy { .. })), "{asked:?}");
    }
    let asked = limit(root.path(), &shelf.name, one, false).unwrap();
    assert_eq!(
        asked,
        Limited::Asks("This pauses sharing while you use it.")
    );
    let had = read(root.path(), &shelf.name).unwrap().unwrap().terms.limit;
    assert_eq!(had, NonZeroU16::new(4), "nothing written before the yes");
    assert_eq!(
        limit(root.path(), &shelf.name, one, true).unwrap(),
        Limited::Set
    );
    let now = read(root.path(), &shelf.name).unwrap().unwrap().terms.limit;
    assert_eq!(now, one);
    let none = LendName::parse("none").unwrap();
    assert_eq!(
        limit(root.path(), &none, one, true).unwrap(),
        Limited::Unlent
    );
}

/// A hold belongs to one lifetime of a lend: one left behind is cleared when a declaration is written where none was,
/// kept through edits (§3.1).
#[test]
fn a_hold_left_from_a_lend_before_is_not_the_new_one_s() {
    let root = tempfile::tempdir().unwrap();
    let shelf = lend("shelf", 8096);
    let held = || mine(root.path(), &shelf.name, Some(0)).unwrap().is_some();
    let left = |dir: &Path| {
        std::fs::create_dir_all(dir.join("mine")).unwrap();
        std::fs::write(mine_path(dir, &shelf.name), r#"{"from":1,"back":"done"}"#).unwrap();
    };
    left(root.path());
    declare(root.path(), &shelf, None).unwrap();
    assert!(!held(), "declared anew");
    assert!(keep_mine(root.path(), &shelf.name, Some(Back::Done), 5).unwrap());
    declare(root.path(), &shelf, None).unwrap();
    assert!(mutate(root.path(), &shelf.name, |l| l.terms.limit = None).unwrap());
    assert!(held(), "kept through a declaration again and an edit");

    assert!(withdraw(root.path(), &shelf.name).unwrap());
    left(root.path());
    publish(
        root.path(),
        shelf.clone(),
        revision(root.path(), &shelf.name).unwrap(),
        (Credentials::Keep, false),
    )
    .unwrap();
    assert!(!held(), "published anew");
}

/// What a hold does to others is decided by the limit (LENDER_HOLD §3.3): none or 1 is the lender's alone; more keeps
/// them one place.
#[test]
fn a_hold_is_a_lock_without_a_limit_or_of_one_and_one_place_of_more() {
    let n = |n| NonZeroU16::new(n);
    assert_eq!(Held::of(None), Held::Lock);
    assert_eq!(Held::of(n(1)), Held::Lock);
    assert_eq!(Held::of(n(2)), Held::OnePlace(n(1).unwrap()));
    assert_eq!(Held::of(n(4)), Held::OnePlace(n(3).unwrap()));
    assert_eq!(
        serde_json::to_string(&Held::OnePlace(n(3).unwrap())).unwrap(),
        r#"{"place":3}"#
    );
    assert_eq!(serde_json::to_string(&Held::Lock).unwrap(), r#""lock""#);
}

/// Each write or withdrawal of a lend's declaration is kept once, in order, with its caller's code, release, pid and
/// approval outcome (crate::events).
#[test]
fn each_write_of_a_lend_keeps_its_code_and_what_became_of_its_approval() {
    use crate::events::Change;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let shelf = lend("shelf", 8096);
    let name = shelf.name.clone();
    declare(dir, &shelf, None).unwrap();
    let mut shared = shelf.clone();
    shared.terms.approved = Some(crate::node::approval());
    let rev = revision(dir, &name).unwrap();
    publish(dir, shared, rev, (Credentials::Keep, false)).unwrap();
    let mut other = crate::node::approval();
    other.processes = [(2, 2)].into();
    crate::share::reapproved(dir, &name, (other, None), None).unwrap();
    set_audience(dir, &name, vec!["g".into()]).unwrap();
    limit(dir, &name, NonZeroU16::new(2), true).unwrap();
    trust(dir, &name, signer('a'), "Film Club".into()).unwrap();
    mutate(dir, &name, |l| l.terms.approved = None).unwrap();
    mutate(dir, &name, |l| l.terms.for_programs = true).unwrap();
    let old = r#"{"port":8097,"kind":"k","refused":[]}"#;
    std::fs::write(lends_dir(dir).join("old.json"), old).unwrap();
    stamp(dir, &["g".to_string()]);
    assert!(withdraw(dir, &name).unwrap());
    assert!(!withdraw(dir, &name).unwrap());
    let kept = crate::events::read(dir);
    // The code's file, by its folder and name: `.../src/lend/tests.rs:9:5`.
    let file = |e: &serde_json::Value| {
        let path = e["code"].as_str()?.rsplitn(3, ':').last()?;
        let mut tail: Vec<_> = path.rsplit('/').take(2).collect();
        tail.reverse();
        Some(tail.join("/"))
    };
    let said: Vec<_> = (kept.iter())
        .map(|e| {
            let (event, lend) = (e["event"].as_str(), e["lend"].as_str());
            (event, lend, file(e), e["approved"].clone())
        })
        .collect();
    let at = |lend, file: &str, approved: Change| {
        let (file, approved) = (Some(file.to_string()), serde_json::json!(approved));
        (Some("lend-written"), Some(lend), file, approved)
    };
    let here = "lend/tests.rs";
    assert_eq!(
        said,
        [
            at("shelf", "lend/tests_support.rs", Change::Absent),
            at("shelf", here, Change::Added),
            at("shelf", here, Change::Changed),
            at("shelf", here, Change::Kept),
            at("shelf", here, Change::Kept),
            at("shelf", here, Change::Kept),
            at("shelf", here, Change::Dropped),
            at("shelf", here, Change::Absent),
            at("old", "src/lend.rs", Change::Absent),
            (
                Some("lend-withdrawn"),
                Some("shelf"),
                None,
                serde_json::Value::Null
            ),
        ]
    );
    let lines: std::collections::BTreeSet<_> =
        kept[1..8].iter().map(|e| e["code"].as_str()).collect();
    assert_eq!(lines.len(), 7, "each change its own line: {lines:?}");
    let exe = std::env::current_exe().unwrap().display().to_string();
    let here = (crate::api::build(), std::process::id(), exe);
    for e in &kept {
        let svrngs = (e["version"].as_str(), e["pid"].as_u64(), e["exe"].as_str());
        assert_eq!(
            svrngs,
            (Some(&*here.0), Some(here.1.into()), Some(&*here.2)),
            "{e}"
        );
    }
    assert!(
        kept.iter()
            .all(|e| e["at"].as_i64().is_some_and(|at| at > 0)),
        "each with its time"
    );
}

/// Eudoxia's `lend::reaches` judges every audience and group as the node's own rule did, kept here as the witness.
#[test]
fn which_groups_a_lend_reaches_is_eudoxia_s_and_as_before() {
    let old = |lend: &Lend, group: &str| match &lend.source {
        Source::Carried(_, own) => own == group,
        Source::Port(_) | Source::Raw(..) | Source::Device(..) => {
            matches!(&lend.terms.audience, Audience::Selected(ids) if ids.iter().any(|id| id == group))
        }
    };
    let mut lends = vec![Lend::carried("money", "house").unwrap()];
    for audience in [
        Audience::Legacy,
        Audience::Selected(vec![]),
        Audience::Selected(vec!["house".into(), "trip".into()]),
    ] {
        let mut lend = Lend::carried("money", "house").unwrap();
        lend.source = Source::Port(NonZeroU16::new(8096).unwrap());
        lend.terms.audience = audience;
        lends.push(lend);
    }
    for lend in &lends {
        for group in ["house", "trip", "yard", ""] {
            assert_eq!(
                lend.reaches(group),
                old(lend, group),
                "{:?} {group}",
                lend.source
            );
        }
    }
}

/// Eudoxia's hold rules judge as the node's own did (the witness): by limit, its wire words, facing, cut.
#[test]
fn a_lenders_hold_is_eudoxia_s_and_as_before() {
    use eudoxia_community::lend::{self as rules, Facing};
    let old_of = |limit: Option<NonZeroU16>| {
        let others = limit.and_then(|l| NonZeroU16::new(l.get() - 1));
        others.map_or(Held::Lock, Held::OnePlace)
    };
    let limits = [
        None,
        NonZeroU16::new(1),
        NonZeroU16::new(2),
        NonZeroU16::new(9),
    ];
    for limit in limits {
        assert_eq!(Held::of(limit), old_of(limit), "{limit:?}");
    }
    let wire = serde_json::to_string(&limits.map(Held::of)).unwrap();
    assert_eq!(wire, r#"["lock","lock",{"place":1},{"place":8}]"#);
    // The old door's match, its answers named: counted, own, waits, kept.
    let old = |hold: &Result<Option<Held>, ()>, own: bool| match (hold, own) {
        (Ok(None), _) => "counted".to_string(),
        (Ok(Some(_)) | Err(_), true) => "own".into(),
        (Ok(Some(Held::Lock)), false) | (Err(_), false) => "waits".into(),
        (Ok(Some(Held::OnePlace(n))), false) => format!("kept {n}"),
    };
    let holds = [
        Ok(None),
        Ok(Some(Held::Lock)),
        Ok(Some(Held::of(NonZeroU16::new(3)))),
        Err(()),
    ];
    for hold in &holds {
        for own in [false, true] {
            let new = match rules::facing(hold.map(|h| h.map(|h| ((), h))), own) {
                Facing::Counted => "counted".to_string(),
                Facing::Own => "own".into(),
                Facing::Waits(_) => "waits".into(),
                Facing::Kept(n) => format!("kept {n}"),
            };
            assert_eq!(new, old(hold, own), "{hold:?} {own}");
        }
    }
    let old_cut = |held: Held, own: bool, end: Option<i64>, now: Option<i64>| {
        let past = end.zip(now).is_none_or(|(e, now)| now >= e);
        !own && held == Held::Lock && past
    };
    for held in [Held::Lock, Held::of(NonZeroU16::new(3))] {
        for own in [false, true] {
            for end in [None, Some(99), Some(100), Some(101)] {
                for now in [None, Some(100)] {
                    assert_eq!(
                        rules::cut(held, own, end, now),
                        old_cut(held, own, end, now)
                    );
                }
            }
        }
    }
}

/// A governed declaration never falls back: a bad one refuses the lend; an edit keeps it. Planted: dropped on write.
#[test]
fn a_governed_declaration_is_kept_through_an_edit_and_never_read_as_none() {
    let dir = tempfile::tempdir().unwrap();
    let lends = lends_dir(dir.path());
    std::fs::create_dir_all(&lends).unwrap();
    let name = LendName::parse("printer").unwrap();
    let command = serde_json::json!([{ "verb": "list_files" }]);
    let write = |governed: serde_json::Value| {
        let body =
            serde_json::json!({ "port": 9, "kind": "airlock", "groups": [], "governed": governed });
        std::fs::write(lends.join("printer.json"), body.to_string()).unwrap();
    };
    for (governed, why) in [
        (
            serde_json::json!({ "v": 2, "resource": "printer", "commands": command }),
            "another version",
        ),
        (serde_json::Value::Null, "null"),
        (serde_json::json!({}), "empty"),
        (
            serde_json::json!({ "v": 1, "resource": "printer", "commands": command, "extra": 1 }),
            "an unknown key",
        ),
    ] {
        write(governed);
        assert!(read(dir.path(), &name).is_err(), "{why} refuses the lend");
    }
    write(serde_json::json!({ "v": 1, "resource": "printer", "commands": command }));
    let lent = read(dir.path(), &name).unwrap().unwrap();
    assert!(lent.terms.governed.is_some());
    mutate(dir.path(), &name, |lend| {
        lend.terms.limit = std::num::NonZeroU16::new(2)
    })
    .unwrap();
    let text = std::fs::read_to_string(lends.join("printer.json")).unwrap();
    let file: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        file["governed"]["commands"], command,
        "kept in its Head through an edit: {text}"
    );
    assert!(read(dir.path(), &name)
        .unwrap()
        .unwrap()
        .terms
        .governed
        .is_some());
}

/// Exact commands are HTTP's: a raw port declaring them refuses the lend, never serves its bytes unread.
#[test]
fn a_raw_port_declaring_exact_commands_refuses_the_lend() {
    let dir = tempfile::tempdir().unwrap();
    let lends = lends_dir(dir.path());
    std::fs::create_dir_all(&lends).unwrap();
    let name = LendName::parse("printer").unwrap();
    let governed = serde_json::json!({ "v": 1, "resource": "printer", "commands": [{ "verb": "list_files" }] });
    for raw in [None, Some("tcp")] {
        let mut body =
            serde_json::json!({ "port": 9, "kind": "airlock", "groups": [], "governed": governed });
        if let Some(raw) = raw {
            body["raw"] = raw.into();
        }
        std::fs::write(lends.join("printer.json"), body.to_string()).unwrap();
        assert_eq!(read(dir.path(), &name).is_err(), raw.is_some(), "{raw:?}");
    }
}
