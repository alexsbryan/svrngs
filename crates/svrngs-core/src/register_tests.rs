// SPDX-License-Identifier: AGPL-3.0-or-later
//! Redeeming a link, given / when / then on the decider, and end to end
//! through `commit` against a store held in memory.

use crate::tests_support::*;
use crate::*;

fn issuer() -> SigningKey {
    key(1)
}
fn link() -> SigningKey {
    key(9)
}
fn joining() -> SigningKey {
    key(7)
}

fn invite_by(by: &SigningKey, names: &SigningKey, until: i64) -> Op<SignedOp> {
    signed(
        by,
        100,
        0,
        RailAct::Invite {
            key: actor_of(names),
            until,
            device_of: None,
        },
    )
}

fn redeem(invite: &Op<SignedOp>) -> Redeem {
    redeem_from(invite, Device::Computer)
}

fn redeem_from(invite: &Op<SignedOp>, device: Device) -> Redeem {
    let id = derive_id(invite, NS);
    Redeem {
        invite: id.clone(),
        person: p("hal"),
        key: actor_of(&joining()),
        cosig: Redemption::sign(&joining(), NS, &id, &p("hal"), device).sig,
        device,
        link: actor_of(&link()),
        issuer: actor_of(&issuer()),
    }
}

fn author<'a>(signer: &'a SigningKey, roster: &'a Roster, now: i64) -> Author<'a> {
    Author {
        signer,
        roster,
        namespace: NS,
        now,
        data_an_hour: crate::DATA_AN_HOUR,
    }
}

fn stands(store: &Memory, k: &SigningKey) -> bool {
    let held = store.0.borrow();
    admit(&held, &[], &ring(), NS, &Ed25519Verifier)
        .membership()
        .standing
        .contains(&actor_of(k))
}

#[test]
fn given_an_invite_a_redemption_writes_one_admit_and_the_key_stands() {
    let invite = invite_by(&issuer(), &link(), 10_000);
    let store = Memory::holding(&[invite.clone()]);
    let roster = ring();
    let recorded = commit(&store, &redeem(&invite), &author(&issuer(), &roster, 1_000))
        .unwrap()
        .unwrap();
    assert_eq!(recorded.lines().len(), 1);
    assert!(stands(&store, &joining()));
}

/// A redemption for a browser-held key writes an Admit naming a browser, and the register says the key stands as a
/// browser's (u4-1); likewise a computer.
#[test]
fn a_redemption_writes_the_device_it_names() {
    for device in [Device::Browser, Device::Computer] {
        let invite = invite_by(&issuer(), &link(), 10_000);
        let store = Memory::holding(&[invite.clone()]);
        let roster = ring();
        let recorded = commit(
            &store,
            &redeem_from(&invite, device),
            &author(&issuer(), &roster, 1_000),
        )
        .unwrap()
        .unwrap();
        let written = match &recorded.lines()[0].kind.act {
            RailAct::Admit {
                invite: Some(r), ..
            } => r.device,
            other => panic!("an Admit redeeming the Invite, not {other:?}"),
        };
        assert_eq!(written, device, "the Admit names what the request named");
        let held = store.0.borrow();
        let register = admit(&held, &[], &ring(), NS, &Ed25519Verifier)
            .membership()
            .clone();
        assert_eq!(register.device(&actor_of(&joining())), Some(device));
    }
}

#[test]
fn redeeming_again_writes_nothing() {
    let invite = invite_by(&issuer(), &link(), 10_000);
    let store = Memory::holding(&[invite.clone()]);
    let roster = ring();
    let signer = issuer();
    let a = author(&signer, &roster, 1_000);
    commit(&store, &redeem(&invite), &a).unwrap().unwrap();
    let again = commit(&store, &redeem(&invite), &a).unwrap().unwrap();
    assert!(again.is_empty());
    assert_eq!(store.0.borrow().len(), 2);
}

#[test]
fn the_decider_refuses_what_the_invite_does_not_allow() {
    let invite = invite_by(&issuer(), &link(), 10_000);
    let none = admitted(&[]);
    assert_eq!(redeem(&invite).decide(&none), Err(RedeemRefusal::NoInvite));

    let theirs = invite_by(&key(2), &link(), 10_000);
    let mut asked = redeem(&theirs);
    asked.issuer = actor_of(&issuer());
    assert_eq!(
        asked.decide(&admitted(&[theirs])),
        Err(RedeemRefusal::NotOwn)
    );

    let elsewhere = invite_by(&issuer(), &key(5), 10_000);
    assert_eq!(
        redeem(&elsewhere).decide(&admitted(&[elsewhere.clone()])),
        Err(RedeemRefusal::OtherLink)
    );
}

#[test]
fn a_lapsed_invite_is_refused_by_the_register_and_nothing_is_written() {
    let invite = invite_by(&issuer(), &link(), 500);
    let store = Memory::holding(&[invite.clone()]);
    let roster = ring();
    let refused = commit(&store, &redeem(&invite), &author(&issuer(), &roster, 1_000)).unwrap();
    assert_eq!(refused, Err(Refused::Command(RedeemRefusal::Uncounted)));
    assert_eq!(store.0.borrow().len(), 1);
    assert!(!stands(&store, &joining()));
}

#[test]
fn a_signer_without_standing_writes_nothing() {
    let invite = invite_by(&issuer(), &link(), 10_000);
    let store = Memory::holding(&[invite.clone()]);
    let roster = ring();
    let stranger = key(8);
    let refused = commit(&store, &redeem(&invite), &author(&stranger, &roster, 1_000)).unwrap();
    assert_eq!(refused, Err(Refused::NoStanding));
    assert_eq!(store.0.borrow().len(), 1);
}

// ── removal (U7) ────────────────────────────────────────────────

/// A group alex made, alex keeping it: bo on two computers, cy on one, and
/// an act of bo's on each key.
fn alexs_group() -> (Roster, Memory) {
    let seed = Roster::new([(p("alex"), vec![actor_of(&key(1))])].into_iter().collect());
    // Bo and cy let in by alex's link: no bare `Admit` counts (release 2).
    let open = signed(&key(1), 100, 0, invite_of(&key(10), 10_000, None));
    let admit = |person: &str, k: u8| redeeming(&open, person, &key(k), Device::Computer);
    let bo = after(&key(1), &open, 101, admit("bo", 2));
    let cy = after(&key(1), &bo, 102, admit("cy", 3));
    let ins = vec![open, bo, cy];
    // Bo's second computer joins by bo's device link (bash-devices); admitting it as `bo` by hand would now make
    // another person of that name.
    let (link, second) = device_link(&key(2), &key(5), 105);
    let bo_again = signed(&key(5), 111, 0, record("bo-again"));
    let store = Memory::holding(&[ins, vec![link, second, bo_again]].concat());
    (seed, store)
}

/// `of`'s device link, made at `ts`, and the `Admit` redeeming it for
/// `new`, a computer, as `of`'s computer writes them.
fn device_link(of: &SigningKey, new: &SigningKey, ts: i64) -> (Op<SignedOp>, Op<SignedOp>) {
    let act = RailAct::Invite {
        key: actor_of(&key(8)),
        until: 10_000,
        device_of: Some(actor_of(of)),
    };
    let link = signed(of, ts, 0, act);
    let id = derive_id(&link, NS);
    let admit = RailAct::Admit {
        person: p("bo"),
        key: actor_of(new),
        invite: Some(Redemption::sign(new, NS, &id, &p("bo"), Device::Computer)),
    };
    let redeemed = after(of, &link, ts + 1, admit);
    (link, redeemed)
}

fn register(store: &Memory, seed: &Roster) -> Membership {
    admit(&store.0.borrow(), &[], seed, NS, &Ed25519Verifier)
        .membership()
        .clone()
}

/// `by`'s link to `link()` in `store`, minted through `commit` at `now`, so
/// it follows `by`'s chain: its `Invite`.
fn mint(store: &Memory, seed: &Roster, by: &SigningKey, now: i64) -> Op<SignedOp> {
    let mint = MintInvite {
        key: actor_of(&link()),
        until: 10_000,
        device_of: None,
    };
    let done = commit(store, &mint, &author(by, seed, now))
        .unwrap()
        .unwrap();
    done.lines()[0].clone()
}

/// `by`'s newest `Invite` in `store`: its one open link.
fn newest_invite(store: &Memory, by: &SigningKey) -> Op<SignedOp> {
    let held = store.0.borrow();
    let theirs = held.iter().filter(|o| o.actor == actor_of(by));
    let invites = theirs.filter(|o| matches!(o.kind.act, RailAct::Invite { .. }));
    invites.max_by_key(|o| o.kind.seq).cloned().unwrap()
}

/// The hand-on waiting in `store` taken by its recipient, one of `keys`,
/// as its computer's Accept: the office passes only so.
fn accepted(store: &Memory, seed: &Roster, keys: &[SigningKey], now: i64) -> String {
    let Office::Pending { to, .. } = register(store, seed).office else {
        panic!("a hand-on waits: {:?}", register(store, seed).office)
    };
    let Some(by) = keys.iter().find(|k| actor_of(k) == to) else {
        panic!("the hand-on went to none of these: {to}")
    };
    commit(store, &Take(to.clone()), &author(by, seed, now))
        .unwrap()
        .unwrap();
    to
}

/// **The keeper's removal cuts every key of the person, through what the keeper holds** (U7 (e)): a Remove per key, and
/// bo stands nowhere.
#[test]
fn the_keepers_removal_cuts_every_key_of_the_person() {
    let (seed, store) = alexs_group();
    let done = commit(
        &store,
        &Removal {
            person: p("bo"),
            joined: None,
        },
        &author(&key(1), &seed, 200),
    )
    .unwrap()
    .unwrap();
    assert_eq!(done.lines().len(), 2, "one Remove per key");
    for line in done.lines() {
        let RailAct::Remove { through, .. } = &line.kind.act else {
            panic!("a Remove")
        };
        assert_eq!(through.len(), 1, "the key's one newest act");
    }
    let m = register(&store, &seed);
    assert!(!m.standing.contains(&actor_of(&key(2))) && !m.standing.contains(&actor_of(&key(5))));
    assert!(m.standing.contains(&actor_of(&key(3))), "cy stays");
}

/// **A member's removal is an ask and cuts nobody** (U7 (e)) until the keeper asks the same. Red with the keeper check
/// out (`let keeps = true`).
#[test]
fn a_members_removal_is_an_ask_until_the_keeper_asks_the_same() {
    let (seed, store) = alexs_group();
    let asked = commit(
        &store,
        &Removal {
            person: p("cy"),
            joined: None,
        },
        &author(&key(2), &seed, 200),
    )
    .unwrap()
    .unwrap();
    assert_eq!(asked.lines().len(), 1, "the ask is written");
    assert!(
        register(&store, &seed)
            .standing
            .contains(&actor_of(&key(3))),
        "cy stands"
    );
    commit(
        &store,
        &Removal {
            person: p("cy"),
            joined: None,
        },
        &author(&key(1), &seed, 201),
    )
    .unwrap()
    .unwrap();
    assert!(
        !register(&store, &seed)
            .standing
            .contains(&actor_of(&key(3))),
        "the keeper's cuts"
    );
    let refused = commit(
        &store,
        &Removal {
            person: p("bo"),
            joined: None,
        },
        &author(&key(3), &seed, 202),
    )
    .unwrap();
    assert_eq!(
        refused,
        Err(Refused::NoStanding),
        "a removed person asks nothing"
    );
}

/// **The keeper is not removed, and only the keeper hands on** (U7 (e)): `Keeps`, `NotKeeper`; after a hand-on the old
/// keeper can be cut.
#[test]
fn the_keeper_hands_on_and_is_removed_only_after() {
    let (seed, store) = alexs_group();
    let bo = key(2);
    let as_bo = author(&bo, &seed, 200);
    assert_eq!(
        commit(
            &store,
            &Removal {
                person: p("alex"),
                joined: None
            },
            &as_bo
        )
        .unwrap(),
        Err(Refused::Command(RemovalRefusal::Keeps))
    );
    let held = store.0.borrow().len();
    assert_eq!(
        commit(
            &store,
            &HandOnTo {
                person: p("cy"),
                joined: None
            },
            &as_bo
        )
        .unwrap(),
        Err(Refused::Command(HandOnRefusal::NotKeeper))
    );
    assert_eq!(store.0.borrow().len(), held, "nothing written");
    assert_eq!(
        commit(
            &store,
            &Removal {
                person: p("dee"),
                joined: None
            },
            &as_bo
        )
        .unwrap(),
        Err(Refused::Command(RemovalRefusal::NotInGroup))
    );
    commit(
        &store,
        &HandOnTo {
            person: p("bo"),
            joined: None,
        },
        &author(&key(1), &seed, 201),
    )
    .unwrap()
    .unwrap();
    let bos = [key(2), key(5)];
    accepted(&store, &seed, &bos, 201);
    let keeper = register(&store, &seed).keeper.unwrap();
    let Some(bo_keeps) = bos.iter().find(|k| actor_of(k) == keeper) else {
        panic!("one of bo's computers keeps")
    };
    commit(
        &store,
        &Removal {
            person: p("alex"),
            joined: None,
        },
        &author(bo_keeps, &seed, 202),
    )
    .unwrap()
    .unwrap();
    assert!(
        !register(&store, &seed)
            .standing
            .contains(&actor_of(&key(1))),
        "alex is out"
    );
}

// ── a name binds once (bash-person; the charter's "The name") ───────

/// `name`, redeemed by `joiner` through the keeper's link in
/// [`alexs_group`], as the keeper's computer writes it.
fn redeem_in_alexs_group(store: &Memory, seed: &Roster, name: &str, joiner: &SigningKey) -> bool {
    let id = mint(store, seed, &key(1), 999).id.clone();
    let asked = Redeem {
        invite: id.clone(),
        person: p(name),
        key: actor_of(joiner),
        cosig: Redemption::sign(joiner, NS, &id, &p(name), Device::Computer).sig,
        device: Device::Computer,
        link: actor_of(&link()),
        issuer: actor_of(&key(1)),
    };
    commit(store, &asked, &author(&key(1), seed, 1_000))
        .unwrap()
        .is_ok()
}

/// **A link lets no stranger in under a standing person's name**, in any case: `cy` and `CY` refused, nothing written.
/// Red at bash-person's base.
#[test]
fn a_link_refuses_a_name_a_standing_person_holds_in_any_case() {
    let let_in: Vec<(&str, bool, usize)> = ["cy", "CY"]
        .into_iter()
        .map(|name| {
            let (seed, store) = alexs_group();
            let before = store.0.borrow().len();
            redeem_in_alexs_group(&store, &seed, name, &joining());
            let stands = register(&store, &seed)
                .standing
                .contains(&actor_of(&joining()));
            let held = store.0.borrow().len() - before;
            (name, stands, held)
        })
        .collect();
    assert_eq!(
        let_in,
        [("cy", false, 1), ("CY", false, 1)],
        "(name, the stranger stands, acts held): nothing past the Invite"
    );
}

/// **No key the keeper can't remove stands under the keeper's name**: a stranger redeeming as `alex` never stands. Red
/// at bash-person's base.
#[test]
fn a_stranger_under_the_keepers_name_does_not_stand() {
    let (seed, store) = alexs_group();
    redeem_in_alexs_group(&store, &seed, "alex", &joining());
    let _ = commit(
        &store,
        &Removal {
            person: p("alex"),
            joined: None,
        },
        &author(&key(1), &seed, 1_001),
    )
    .unwrap();
    assert!(
        !register(&store, &seed)
            .standing
            .contains(&actor_of(&joining())),
        "the stranger stands as alex"
    );
}

/// **A hand-on to a person reaches their computer, never a same-named stranger's.** Red at bash-person's base
/// (`HandOnTo::key` took the first key).
#[test]
fn a_hand_on_to_a_name_never_reaches_a_strangers_computer() {
    let (seed, store) = alexs_group();
    let bos = [actor_of(&key(2)), actor_of(&key(5))];
    let stranger = (10..=60)
        .map(key)
        .find(|k| bos.iter().all(|b| actor_of(k) < *b))
        .expect("a key sorting before bo's");
    redeem_in_alexs_group(&store, &seed, "bo", &stranger);
    let _ = commit(
        &store,
        &HandOnTo {
            person: p("bo"),
            joined: None,
        },
        &author(&key(1), &seed, 1_001),
    )
    .unwrap();
    let keeper = accepted(&store, &seed, &[key(2), key(5), stranger], 1_002);
    assert!(bos.contains(&keeper), "a stranger keeps: {keeper}");
}

/// **A removed person's name is free again**: a stranger redeeming as `Cy` is refused while cy stands, and admitted
/// once the keeper removes cy.
#[test]
fn a_removed_persons_name_is_free_again() {
    let (seed, store) = alexs_group();
    let id = mint(&store, &seed, &key(1), 999).id.clone();
    let asked = Redeem {
        invite: id.clone(),
        person: p("Cy"),
        key: actor_of(&joining()),
        cosig: Redemption::sign(&joining(), NS, &id, &p("Cy"), Device::Computer).sig,
        device: Device::Computer,
        link: actor_of(&link()),
        issuer: actor_of(&key(1)),
    };
    let alex = key(1);
    let keeper = author(&alex, &seed, 1_000);
    assert_eq!(
        commit(&store, &asked, &keeper).unwrap(),
        Err(Refused::Command(RedeemRefusal::NameTaken(p("cy"))))
    );
    commit(
        &store,
        &Removal {
            person: p("cy"),
            joined: None,
        },
        &keeper,
    )
    .unwrap()
    .unwrap();
    commit(&store, &asked, &author(&alex, &seed, 1_001))
        .unwrap()
        .unwrap();
    let m = register(&store, &seed);
    assert!(m.standing.contains(&actor_of(&joining())));
    assert_eq!(
        m.person_of(&actor_of(&joining())).map(|(_, n)| n),
        Some(&p("Cy"))
    );
}

// ── a person is their first key (bash-devices) ──────────────────────

/// **Two people a race gave one name are two people**: removal or hand-on by the name alone is refused and both stand.
/// Red at bash-devices' base.
#[test]
fn two_people_a_race_gave_one_name_are_not_taken_as_one() {
    let seed = Roster::new([(p("alex"), vec![actor_of(&key(1))])].into_iter().collect());
    // Alex's link lets bo and a dee in; bo's own link lets another dee in,
    // neither computer having seen the other's.
    let alexs_link = signed(&key(1), 100, 0, invite_of(&key(10), 10_000, None));
    let admit = |person: &str, k: u8| redeeming(&alexs_link, person, &key(k), Device::Computer);
    let bo = after(&key(1), &alexs_link, 101, admit("bo", 2));
    let alexs = vec![
        alexs_link.clone(),
        bo.clone(),
        after(&key(1), &bo, 102, admit("dee", 6)),
    ];
    let bos_link = signed(&key(2), 120, 0, invite_of(&key(11), 10_000, None));
    let dee = redeeming(&bos_link, "dee", &key(8), Device::Computer);
    let bos = vec![bos_link.clone(), after(&key(2), &bos_link, 121, dee)];
    let raced = || Memory::holding(&[alexs.clone(), bos.clone()].concat());
    let alex = key(1);
    let as_alex = author(&alex, &seed, 200);
    let (removing, handing) = (raced(), raced());
    let removed = commit(
        &removing,
        &Removal {
            person: p("dee"),
            joined: None,
        },
        &as_alex,
    )
    .unwrap();
    let handed = commit(
        &handing,
        &HandOnTo {
            person: p("dee"),
            joined: None,
        },
        &as_alex,
    )
    .unwrap();
    let (r, h) = (register(&removing, &seed), register(&handing, &seed));
    let stand = [6, 8].map(|k| r.standing.contains(&actor_of(&key(k))));
    assert_eq!(
        (removed.is_err(), handed.is_err(), stand, h.keeper),
        (true, true, [true, true], Some(actor_of(&key(1)))),
        "(removal refused, hand-on refused, each dee stands, the keeper)"
    );
}

/// **A second device stands as its person by their device link, never by typing their name**; the keeper's removal
/// takes both. Red at bash-devices' base.
#[test]
fn a_persons_second_device_stands_as_them_by_a_link_of_theirs() {
    let (seed, store) = alexs_group();
    let cy = key(3);
    let invite = signed(
        &cy,
        200,
        0,
        RailAct::Invite {
            key: actor_of(&link()),
            until: 10_000,
            device_of: Some(actor_of(&cy)),
        },
    );
    assert_eq!(invite.kind.line_version(), DEVICE_LINE_VERSION);
    store.0.borrow_mut().insert(invite.clone());
    let id = derive_id(&invite, NS);
    let asked = Redeem {
        invite: id.clone(),
        person: p("whoever"),
        key: actor_of(&joining()),
        cosig: Redemption::sign(&joining(), NS, &id, &p("whoever"), Device::Computer).sig,
        device: Device::Computer,
        link: actor_of(&link()),
        issuer: actor_of(&cy),
    };
    let redeemed = commit(&store, &asked, &author(&cy, &seed, 1_000)).unwrap();
    assert!(redeemed.is_ok(), "cy's second device let in: {redeemed:?}");
    let (cys, joins) = (actor_of(&cy), actor_of(&joining()));
    assert_eq!(
        register(&store, &seed).person_of(&joins),
        Some((cys.as_str(), &p("cy")))
    );
    commit(
        &store,
        &Removal {
            person: p("cy"),
            joined: None,
        },
        &author(&key(1), &seed, 1_001),
    )
    .unwrap()
    .unwrap();
    let m = register(&store, &seed);
    assert!(
        !m.standing.contains(&cys) && !m.standing.contains(&joins),
        "cy's two devices go together"
    );
}

/// **A device link counts only from a key standing as its person**: cy's link adding bo's device is refused. Plant:
/// `theirs` always true (membership.rs).
#[test]
fn a_device_link_counts_only_from_a_key_standing_as_its_person() {
    let (seed, store) = alexs_group();
    let (forged, _) = device_link(&key(2), &joining(), 100);
    let RailAct::Invite { device_of, .. } = &forged.kind.act else {
        panic!("an Invite")
    };
    let cy = key(3);
    let act = RailAct::Invite {
        key: actor_of(&link()),
        until: 10_000,
        device_of: device_of.clone(),
    };
    let invite = signed(&cy, 200, 0, act);
    store.0.borrow_mut().insert(invite.clone());
    let id = derive_id(&invite, NS);
    let asked = Redeem {
        invite: id.clone(),
        person: p("bo"),
        key: actor_of(&joining()),
        cosig: Redemption::sign(&joining(), NS, &id, &p("bo"), Device::Computer).sig,
        device: Device::Computer,
        link: actor_of(&link()),
        issuer: actor_of(&cy),
    };
    let redeemed = commit(&store, &asked, &author(&cy, &seed, 1_000)).unwrap();
    let m = register(&store, &seed);
    assert_eq!(
        (redeemed, m.standing.contains(&actor_of(&joining()))),
        (Err(Refused::Command(RedeemRefusal::Uncounted)), false),
        "(the redemption, the key stands)"
    );
}

/// **A plain redemption of a name is a new person, never a merge**: two dees, each their own first key; removal by name
/// is refused `Which`.
#[test]
fn a_plain_redemption_is_a_new_person_keyed_by_its_own_key() {
    let (seed, store) = alexs_group();
    redeem_in_alexs_group(&store, &seed, "dee", &joining());
    // Another dee let in under the same link at once, as by a second
    // computer of alex's group: no bare `Admit` counts (release 2).
    let by_hand = redeeming(
        &newest_invite(&store, &key(1)),
        "dee",
        &key(6),
        Device::Computer,
    );
    let alexs = (store.0.borrow().iter())
        .filter(|o| o.actor == actor_of(&key(1)))
        .max_by_key(|o| o.kind.seq)
        .cloned()
        .unwrap();
    store
        .0
        .borrow_mut()
        .insert(after(&key(1), &alexs, 1_002, by_hand));
    let m = register(&store, &seed);
    let firsts = [actor_of(&joining()), actor_of(&key(6))]
        .map(|k| m.person_of(&k).map(|(f, n)| (f.to_string(), n.clone())));
    assert_eq!(
        firsts,
        [
            Some((actor_of(&joining()), p("dee"))),
            Some((actor_of(&key(6)), p("dee")))
        ]
    );
    assert_eq!(
        commit(
            &store,
            &Removal {
                person: p("dee"),
                joined: None
            },
            &author(&key(1), &seed, 1_003)
        )
        .unwrap(),
        Err(Refused::Command(RemovalRefusal::Which(vec![
            Joined::At(1_000),
            Joined::At(1_002)
        ])))
    );
}

// ── two people of one name, told apart (bash-same-name) ─────────────

/// **The keeper removes one of two same-named people by join time**: by name alone, refused with each time; by a time,
/// that one only. Red before it.
#[test]
fn the_keeper_names_one_of_two_people_of_one_name_by_when_they_joined() {
    let (seed, store) = alexs_group();
    redeem_in_alexs_group(&store, &seed, "dee", &joining());
    let alexs = (store.0.borrow().iter())
        .filter(|o| o.actor == actor_of(&key(1)))
        .max_by_key(|o| o.kind.seq)
        .cloned()
        .unwrap();
    // Another dee let in under the same link at once, as by a second
    // computer of alex's group: no bare `Admit` counts (release 2).
    let by_hand = redeeming(
        &newest_invite(&store, &key(1)),
        "dee",
        &key(6),
        Device::Computer,
    );
    let by_hand = after(&key(1), &alexs, 1_002, by_hand);
    store.0.borrow_mut().insert(by_hand);
    let alexs_key = key(1);
    let as_alex = author(&alexs_key, &seed, 1_003);
    let each = vec![Joined::At(1_000), Joined::At(1_002)];
    let dee = |joined| Removal {
        person: p("dee"),
        joined,
    };
    let to_dee = |joined| HandOnTo {
        person: p("dee"),
        joined,
    };
    assert_eq!(
        (
            commit(&store, &dee(None), &as_alex).unwrap(),
            commit(&store, &dee(Some(Joined::At(1_001))), &as_alex).unwrap(),
            commit(&store, &to_dee(None), &as_alex).unwrap(),
        ),
        (
            Err(Refused::Command(RemovalRefusal::Which(each.clone()))),
            Err(Refused::Command(RemovalRefusal::Which(each.clone()))),
            Err(Refused::Command(HandOnRefusal::Which(each))),
        ),
        "(by name alone, by a time neither joined at, a hand-on by name alone)"
    );
    assert!(commit(&store, &dee(Some(Joined::At(1_002))), &as_alex)
        .unwrap()
        .is_ok());
    let m = register(&store, &seed);
    assert_eq!(
        [actor_of(&joining()), actor_of(&key(6))].map(|k| m.standing.contains(&k)),
        [true, false],
        "the dee who joined at 1,002 is out, the other stands"
    );
    let alex = || Removal {
        person: p("alex"),
        joined: Some(Joined::Started),
    };
    assert_eq!(
        commit(&store, &alex(), &as_alex).unwrap(),
        Err(Refused::Command(RemovalRefusal::Keeps)),
        "alex, who started the group, named so"
    );
    assert!(commit(&store, &to_dee(Some(Joined::At(1_000))), &as_alex)
        .unwrap()
        .is_ok());
    accepted(&store, &seed, &[joining()], 1_004);
    assert_eq!(register(&store, &seed).keeper, Some(actor_of(&joining())));
}

/// relay-in-record (b): a computer's relay is written on a move or withdrawal, never when unchanged, so a round asking
/// each time writes once per move.
#[test]
fn a_computers_relay_is_written_once_per_move() {
    let (seed, store) = alexs_group();
    let url = |u: &str| Some(relay::Url::parse(u).unwrap());
    let at = |u: Option<relay::Url>| RelayAt {
        key: actor_of(&key(3)),
        url: u,
    };
    for (now, asked, writes) in [
        (1_000, url("https://cy.example/"), 1),
        (1_001, url("https://cy.example/"), 0),
        (1_002, url("https://moved.example/"), 1),
        (1_003, None, 1),
        (1_004, None, 0),
    ] {
        let done = commit(&store, &at(asked.clone()), &author(&key(3), &seed, now))
            .unwrap()
            .unwrap();
        assert_eq!(done.lines().len(), writes, "at {now}");
        assert_eq!(
            register(&store, &seed).relay(&actor_of(&key(3))),
            asked,
            "at {now}"
        );
    }
}

/// **Only the keeper says where the group meets** (GROUP_RELAYS §7): others refused `NotKeeper`; the keeper writes only
/// changes. Plant: confirm Ok.
#[test]
fn only_the_keeper_says_where_the_group_meets() {
    let (seed, store) = alexs_group();
    let at = |us: &[&str]| MeetsAt(us.iter().map(|u| relay::Url::parse(u).unwrap()).collect());
    let two = at(&["http://10.0.0.2:3340/", "http://10.0.0.3:3340/"]);
    assert_eq!(
        commit(&store, &two, &author(&key(3), &seed, 1_000)).unwrap(),
        Err(Refused::Command(HandOnRefusal::NotKeeper)),
        "cy does not keep the group"
    );
    assert_eq!(
        register(&store, &seed).meets_at(),
        None,
        "cy's said nothing"
    );
    for (now, asked, writes) in [
        (1_001, &two, 1),
        (1_002, &two, 0),
        (1_003, &at(&["http://10.0.0.3:3340/"]), 1),
    ] {
        let done = commit(&store, asked, &author(&key(1), &seed, now))
            .unwrap()
            .unwrap();
        assert_eq!(done.lines().len(), writes, "at {now}");
        assert_eq!(
            done.lines().first().map(|l| l.kind.line_version()),
            (writes == 1).then_some(MEETS_LINE_VERSION)
        );
        assert_eq!(
            register(&store, &seed).meets_at().as_ref(),
            Some(&asked.0),
            "at {now}"
        );
    }
}

// ── leaving (groups-leave) ──────────────────────────────────────

/// **A leave cuts every key of the person, from either computer, by them alone** (groups-leave (a)). Plant: signer's
/// key first left one standing.
#[test]
fn a_persons_leave_cuts_every_key_of_theirs() {
    for from in [key(2), key(5)] {
        let (seed, store) = alexs_group();
        let done = commit(&store, &Leave(actor_of(&from)), &author(&from, &seed, 200));
        let done = done.unwrap().unwrap();
        assert_eq!(done.lines().len(), 2, "one Remove per key");
        let m = register(&store, &seed);
        for k in [key(2), key(5)] {
            assert!(!m.standing.contains(&actor_of(&k)), "bo is out: {m:?}");
        }
        assert!(m.standing.contains(&actor_of(&key(1))) && m.standing.contains(&actor_of(&key(3))));
    }
}

/// **The keeper hands on and leaves** (groups-leave (a)); bo removing bo with `svrngs remove` is refused `Own`, not
/// read as half a leave.
#[test]
fn the_keeper_hands_on_then_leaves() {
    let (seed, store) = alexs_group();
    let alex = Leave(actor_of(&key(1)));
    let to_cy = HandOnTo {
        person: p("cy"),
        joined: None,
    };
    commit(&store, &to_cy, &author(&key(1), &seed, 201))
        .unwrap()
        .unwrap();
    accepted(&store, &seed, &[key(3)], 201);
    commit(&store, &alex, &author(&key(1), &seed, 202))
        .unwrap()
        .unwrap();
    assert!(
        !register(&store, &seed)
            .standing
            .contains(&actor_of(&key(1))),
        "alex left"
    );
    for from in [key(2), key(5)] {
        let bo = Removal {
            person: p("bo"),
            joined: None,
        };
        let refused = commit(&store, &bo, &author(&from, &seed, 203)).unwrap();
        assert_eq!(refused, Err(Refused::Command(RemovalRefusal::Own)));
    }
}

/// **A key that left is never let back in quietly** (groups-leave (c); LEAVING.md §5 bar 5): a new link for it is
/// refused `Cut`. Red at 1676df59.
#[test]
fn a_key_that_left_is_not_let_back_in() {
    let (invite, roster) = (invite_by(&issuer(), &link(), 10_000), ring());
    let store = Memory::holding(&[invite.clone()]);
    let signer = issuer();
    let as_issuer = |now| author(&signer, &roster, now);
    commit(&store, &redeem(&invite), &as_issuer(1_000))
        .unwrap()
        .unwrap();
    let hal = Leave(actor_of(&joining()));
    commit(&store, &hal, &author(&joining(), &roster, 1_001))
        .unwrap()
        .unwrap();
    assert!(!stands(&store, &joining()), "hal left");
    let mint = MintInvite {
        key: actor_of(&link()),
        until: 10_000,
        device_of: None,
    };
    let minted = commit(&store, &mint, &as_issuer(1_002)).unwrap().unwrap();
    let held = store.0.borrow().len();
    let again = commit(&store, &redeem(&minted.lines()[0]), &as_issuer(1_003));
    assert_eq!(again.unwrap(), Err(Refused::Command(RedeemRefusal::Cut)));
    assert_eq!(store.0.borrow().len(), held, "nothing written");
    assert!(!stands(&store, &joining()), "hal stands nowhere");
}

/// A link minted at `now` for a day, redeemed a minute later via `commit` over a store holding `held`: whether the key
/// then stands, and the Admit's time.
fn joined_over(held: &[Op<SignedOp>], now: i64) -> (bool, i64) {
    let (store, roster) = (Memory::holding(held), ring());
    let mint = MintInvite {
        key: actor_of(&link()),
        until: now + 86_400,
        device_of: None,
    };
    let minted = commit(&store, &mint, &author(&issuer(), &roster, now));
    let invite = minted.unwrap().unwrap().lines()[0].clone();
    let redeemed = commit(
        &store,
        &redeem(&invite),
        &author(&issuer(), &roster, now + 60),
    );
    let at = redeemed.unwrap().map_or(i64::MIN, |r| r.lines()[0].ts_unix);
    (stands(&store, &joining()), at)
}

/// **One act timed ahead does not close every link** (#188): the Admit is timed by the issuer's clock, not past a fast
/// act. Red at 02893e39: `Lapsed`.
#[test]
fn a_link_redeems_after_an_act_timed_days_ahead() {
    let now = 1_790_000_000;
    let fast = signed(&key(2), now + 2 * 86_400, 0, record("bo's clock runs fast"));
    assert_eq!(joined_over(&[fast], now), (true, now + 60));
}

/// **Nor does a line nobody signed** (#188): one timed two days ahead,
/// its signature not its signer's, as any member can push it.
#[test]
fn a_link_redeems_after_a_forged_line_timed_ahead() {
    let now = 1_790_000_000;
    let mut forged = signed(&key(5), now + 2 * 86_400, 0, record("nobody signed this"));
    forged.kind.sig = "00".repeat(64);
    assert_eq!(joined_over(&[forged], now), (true, now + 60));
}

/// **An act a little ahead is still followed** (#188's control): ten seconds ahead, the Invite and Admit are timed
/// after it, as the order needs.
#[test]
fn an_act_a_little_ahead_is_still_followed() {
    let now = 1_790_000_000;
    let ahead = signed(&key(2), now + 70, 0, record("bo's clock, ten seconds on"));
    assert_eq!(joined_over(&[ahead], now), (true, now + 72));
}

// ── asking after an invitation ends (svrngs-node redeem.rs `asked`) ──

/// **A link superseded by a newer one is refused as uncounted**: the
/// redemption reaches `confirm`, so the issuer's node can hold it as an ask.
#[test]
fn a_superseded_links_redemption_is_refused_as_uncounted() {
    let (invite, roster) = (invite_by(&issuer(), &link(), 10_000), ring());
    let store = Memory::holding(&[invite.clone()]);
    let newer = MintInvite {
        key: actor_of(&key(5)),
        until: 10_000,
        device_of: None,
    };
    commit(&store, &newer, &author(&issuer(), &roster, 1_000))
        .unwrap()
        .unwrap();
    let refused = commit(&store, &redeem(&invite), &author(&issuer(), &roster, 1_001));
    assert_eq!(
        refused.unwrap(),
        Err(Refused::Command(RedeemRefusal::Uncounted))
    );
    assert!(!stands(&store, &joining()));
}

/// **A second `Invite` naming an ended link's key opens that link again**:
/// what letting an asker in writes, redeemed under its own id.
#[test]
fn a_second_invite_naming_an_ended_links_key_lets_its_redemption_in() {
    let (invite, roster) = (invite_by(&issuer(), &link(), 500), ring());
    let store = Memory::holding(&[invite.clone()]);
    let signer = issuer();
    let as_issuer = |now| author(&signer, &roster, now);
    let ended = commit(&store, &redeem(&invite), &as_issuer(1_000)).unwrap();
    assert_eq!(ended, Err(Refused::Command(RedeemRefusal::Uncounted)));
    let again = MintInvite {
        key: actor_of(&link()),
        until: 1_000 + 86_400,
        device_of: None,
    };
    let minted = commit(&store, &again, &as_issuer(1_001)).unwrap().unwrap();
    let redeemed = commit(&store, &redeem(&minted.lines()[0]), &as_issuer(1_002));
    assert_eq!(redeemed.unwrap().unwrap().lines().len(), 1, "one Admit");
    assert!(stands(&store, &joining()), "let in under the second Invite");
}

/// **A member redeeming an ended link is already in**, never refused: the
/// standing key is weighed before the link's end, and nothing is written.
#[test]
fn a_member_redeeming_an_ended_link_is_already_in() {
    let (open, roster) = (invite_by(&issuer(), &link(), 10_000), ring());
    let store = Memory::holding(&[open.clone()]);
    let signer = issuer();
    let as_issuer = |now| author(&signer, &roster, now);
    commit(&store, &redeem(&open), &as_issuer(1_000))
        .unwrap()
        .unwrap();
    let newer = MintInvite {
        key: actor_of(&key(5)),
        until: 10_000,
        device_of: None,
    };
    commit(&store, &newer, &as_issuer(1_001)).unwrap().unwrap();
    let held = store.0.borrow().len();
    let again = commit(&store, &redeem(&open), &as_issuer(1_002)).unwrap();
    assert!(again.unwrap().is_empty(), "already in: nothing written");
    assert_eq!(store.0.borrow().len(), held);
}
