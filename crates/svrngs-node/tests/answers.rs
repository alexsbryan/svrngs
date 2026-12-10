// SPDX-License-Identifier: AGPL-3.0-or-later
//! What svrngs answers the command, byte for byte (join and link outcomes), as an older command reads them. Red on any
//! field or tag renamed or dropped.

use svrngs_node::group::Name;
use svrngs_node::home::LinkMade;
use svrngs_node::join::{NotJoined, Outcome};

#[test]
fn each_join_outcome_keeps_its_bytes() {
    let seed = || "{\"seed\":1}".to_string();
    let dir = || "/home/ana/svrngs/house".to_string();
    let name = |n: &str| Name::parse(n).unwrap();
    let group = || name("house");
    let cases = [
        (
            Outcome::In {
                seed: seed(),
                person: name("Ana"),
                dir: dir(),
                placed: None,
            },
            r#"{"outcome":"in","seed":"{\"seed\":1}","person":"Ana","dir":"/home/ana/svrngs/house"}"#,
        ),
        (
            Outcome::In {
                seed: seed(),
                person: name("Ana"),
                dir: dir(),
                placed: Some("taken".into()),
            },
            r#"{"outcome":"in","seed":"{\"seed\":1}","person":"Ana","dir":"/home/ana/svrngs/house","placed":"taken"}"#,
        ),
        (
            Outcome::AlreadyIn {
                seed: seed(),
                dir: dir(),
                placed: None,
            },
            r#"{"outcome":"already_in","seed":"{\"seed\":1}","dir":"/home/ana/svrngs/house"}"#,
        ),
        (
            Outcome::Not(NotJoined::LinkRefused),
            r#"{"outcome":"link_refused"}"#,
        ),
        (
            Outcome::Not(NotJoined::NameTaken {
                holder: name("Sam"),
                group: group(),
            }),
            r#"{"outcome":"name_taken","holder":"Sam","group":"house"}"#,
        ),
        (
            Outcome::Not(NotJoined::IssuerAway),
            r#"{"outcome":"issuer_away"}"#,
        ),
        (Outcome::Not(NotJoined::Offline), r#"{"outcome":"offline"}"#),
        (
            Outcome::Not(NotJoined::Keep { group: group() }),
            r#"{"outcome":"keep","group":"house"}"#,
        ),
        (
            Outcome::Not(NotJoined::Left { group: group() }),
            r#"{"outcome":"left","group":"house"}"#,
        ),
        (
            Outcome::Not(NotJoined::Older { group: group() }),
            r#"{"outcome":"older","group":"house"}"#,
        ),
        (
            Outcome::Not(NotJoined::Asked {
                code: "482 913".into(),
                group: group(),
            }),
            r#"{"outcome":"asked","code":"482 913","group":"house"}"#,
        ),
        (
            Outcome::Not(NotJoined::InWith {
                person: "Sam".into(),
                groups: vec![("g1".into(), group())],
            }),
            r#"{"outcome":"in_with","person":"Sam","groups":[["g1","house"]]}"#,
        ),
    ];
    for (outcome, bytes) in cases {
        assert_eq!(serde_json::to_string(&outcome).unwrap(), bytes);
        assert_eq!(serde_json::from_str::<Outcome>(bytes).unwrap(), outcome);
    }
}

#[test]
fn a_link_made_keeps_its_bytes() {
    let made = LinkMade {
        client: "svrngs://join/abc".into(),
        device: Some(svrngs_node::Person::parse("Sam").unwrap()),
        https: Some("https://group.svrnme.sh/#abc".into()),
        online: Some(false),
    };
    let bytes = r#"{"client":"svrngs://join/abc","device":"Sam","https":"https://group.svrnme.sh/#abc","online":false}"#;
    assert_eq!(serde_json::to_string(&made).unwrap(), bytes);
    assert_eq!(serde_json::from_str::<LinkMade>(bytes).unwrap(), made);
    let plain = r#"{"client":"svrngs://join/abc","device":null,"https":null,"online":true}"#;
    let made = LinkMade {
        device: None,
        https: None,
        online: Some(true),
        ..made
    };
    assert_eq!(serde_json::to_string(&made).unwrap(), plain);
}
