// SPDX-License-Identifier: AGPL-3.0-or-later
//! Two real rings and a library in neither (LENDING_CLUB_FIRST_PROOF, "Set
//! up the proof"). Film Club's record is on Mei's computer, Waller Block's on
//! Eli's: each is founded there and admits Nora, so Nora's one key is the
//! only person the two rosters share. Kim holds a key and is in neither.
//! The library is a computer of its own: it holds neither record, and
//! neither roster names its key. Each ring also has a key made to vouch for
//! its people that stands in no group, as a lender would list it.
//!
//! I13, "the library holds no ring and no ring names the library": what a
//! lend by key builds on is that a provider deals with a ring that already
//! chose its people, and keeps nothing of them.

use std::collections::BTreeSet;

use super::super::{signing, start};
use svrngs_core::tests_support::{applied, let_in_by, record, Fixture};
use svrngs_node::node::Node;
use svrngs_node::seed::Seed;
use svrngs_node::{actor_of, Name, SigningKey};

/// The library's computer.
const LIBRARY: u8 = 40;
pub(super) const NORA: u8 = 41;
pub(super) const MEI: u8 = 42;
pub(super) const ELI: u8 = 43;
pub(super) const KIM: u8 = 44;
/// The keys Film Club and Waller Block vouch with.
pub(super) const FILM_KEY: u8 = 45;
pub(super) const WALLER_KEY: u8 = 46;

/// One ring: the computer holding its record, the record's id, and the key
/// it vouches with.
pub(super) struct Ring {
    pub(super) node: Node,
    pub(super) id: String,
    pub(super) key: SigningKey,
    _dir: tempfile::TempDir,
}

impl Ring {
    /// `name`, founded by `founder` on their own computer, each of
    /// `members` let in as the person named; `vouch` seeds the ring's key.
    async fn found(name: &str, founder: (u8, &str), members: &[(u8, &str)], vouch: u8) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let node = start(founder.0, dir.path()).await;
        let seed = Seed::from_parts(
            Name::parse(name).unwrap(),
            Name::parse(founder.1).unwrap(),
            signing(founder.0).verifying_key(),
            [vouch; 16],
        );
        let id = seed.id();
        node.rail().set_seed(&id, &seed.roster()).unwrap();
        let group = node.rail().group_dir(&id).unwrap();
        std::fs::write(group.join("seed.json"), seed.to_text()).unwrap();
        for &(key, person) in members {
            let_in_by(&id, &signing(key), person, |act| {
                node.rail()
                    .commit(&id, &Fixture { act })
                    .unwrap()
                    .unwrap()
                    .lines()[0]
                    .id
                    .clone()
            });
        }
        Ring {
            node,
            id,
            key: signing(vouch),
            _dir: dir,
        }
    }

    /// Every key standing in this ring's record, by person.
    pub(super) fn roster(&self) -> BTreeSet<(String, String)> {
        let admission = self.node.rail().admission(&self.id).unwrap();
        let membership = admission.membership();
        membership
            .standing
            .iter()
            .map(|key| {
                let (_, person) = membership
                    .person_of(key)
                    .expect("a standing key names its person");
                (person.as_str().to_string(), key.clone())
            })
            .collect()
    }

    /// The `what` of every act this ring's own computer reads in its record.
    pub(super) fn acts(&self) -> Vec<String> {
        applied(&self.node.rail().admission(&self.id).unwrap())
    }
}

/// The library, and the two rings it will lend to.
pub(super) struct Rings {
    pub(super) library: Node,
    pub(super) film: Ring,
    pub(super) waller: Ring,
    /// The library's data directory.
    pub(super) dir: tempfile::TempDir,
}

impl Rings {
    pub(super) async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let library = start(LIBRARY, dir.path()).await;
        let film = Ring::found("Film Club", (MEI, "mei"), &[(NORA, "nora")], FILM_KEY).await;
        let waller = Ring::found("Waller Block", (ELI, "eli"), &[(NORA, "nora")], WALLER_KEY).await;
        Rings {
            library,
            film,
            waller,
            dir,
        }
    }

    /// Nora's, Mei's, Eli's and Kim's keys: the four who ask.
    pub(super) fn askers() -> [SigningKey; 4] {
        [signing(NORA), signing(MEI), signing(ELI), signing(KIM)]
    }
}

fn people(roster: &BTreeSet<(String, String)>) -> BTreeSet<&str> {
    roster.iter().map(|(p, _)| p.as_str()).collect()
}

#[tokio::test]
async fn two_rings_share_only_nora_and_neither_holds_the_library() {
    let rings = Rings::new().await;
    let [nora, mei, eli, kim] = Rings::askers().map(|k| actor_of(&k));
    let (film, waller) = (rings.film.roster(), rings.waller.roster());

    assert_eq!(people(&film), BTreeSet::from(["mei", "nora"]), "{film:?}");
    assert_eq!(
        people(&waller),
        BTreeSet::from(["eli", "nora"]),
        "{waller:?}"
    );
    let shared: Vec<_> = film.intersection(&waller).collect();
    assert_eq!(
        shared,
        [&("nora".to_string(), nora.clone())],
        "Nora, by her one key, is all they share"
    );
    let keys =
        |r: &BTreeSet<(String, String)>| r.iter().map(|(_, k)| k.clone()).collect::<BTreeSet<_>>();
    assert!(keys(&film).contains(&mei) && !keys(&waller).contains(&mei));
    assert!(keys(&waller).contains(&eli) && !keys(&film).contains(&eli));

    let library = actor_of(&signing(LIBRARY));
    for (ring, roster) in [(&rings.film, &film), (&rings.waller, &waller)] {
        for (who, key) in [("the library", &library), ("Kim", &kim)] {
            assert!(
                !keys(roster).contains(key),
                "{} names {who}'s key: {roster:?}",
                ring.id
            );
        }
        for vouch in [&rings.film.key, &rings.waller.key] {
            assert!(
                !keys(roster).contains(&actor_of(vouch)),
                "a ring's vouching key stands in {}: {roster:?}",
                ring.id
            );
        }
    }
    assert!(
        rings.library.rail().namespaces().unwrap().is_empty(),
        "the library holds a ring's record"
    );

    // The library stopped, each ring still writes and reads its own record,
    // and the other ring's computer holds none of it.
    rings.library.net().close().await;
    for (ring, other, what) in [
        (&rings.film, &rings.waller, "film club meets"),
        (&rings.waller, &rings.film, "waller block meets"),
    ] {
        ring.node
            .rail()
            .commit(&ring.id, &Fixture { act: record(what) })
            .unwrap()
            .unwrap();
        assert!(
            ring.acts().contains(&what.to_string()),
            "{} cannot read its own act",
            ring.id
        );
        assert!(
            !other.node.rail().namespaces().unwrap().contains(&ring.id),
            "{} holds {}'s record",
            other.id,
            ring.id
        );
    }
    assert!(rings.library.rail().namespaces().unwrap().is_empty());
    rings.film.node.net().close().await;
    rings.waller.node.net().close().await;
}
