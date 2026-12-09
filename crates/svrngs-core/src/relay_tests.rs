// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use alloc::string::ToString;

/// [`dotless`] drops only a host's trailing dot: n0's four as iroh spells them, an operator relay, a port kept, an
/// address untouched. Plant: identity.
#[test]
fn a_relays_url_loses_its_hosts_trailing_dot_and_nothing_else() {
    let rows = [
        (
            "n0's NA east, as iroh spells it",
            "https://use1-1.relay.n0.iroh.link./",
            "https://use1-1.relay.n0.iroh.link/",
        ),
        (
            "n0's NA west, as iroh spells it",
            "https://usw1-1.relay.n0.iroh.link./",
            "https://usw1-1.relay.n0.iroh.link/",
        ),
        (
            "n0's EU, as iroh spells it",
            "https://euc1-1.relay.n0.iroh.link./",
            "https://euc1-1.relay.n0.iroh.link/",
        ),
        (
            "n0's Asia-Pacific, as iroh spells it",
            "https://aps1-1.relay.n0.iroh.link./",
            "https://aps1-1.relay.n0.iroh.link/",
        ),
        (
            "n0's NA east, dotless already",
            "https://use1-1.relay.n0.iroh.link/",
            "https://use1-1.relay.n0.iroh.link/",
        ),
        (
            "a relay of one's own, dotted",
            "https://relay.example./",
            "https://relay.example/",
        ),
        (
            "a relay of one's own",
            "https://relay.example/",
            "https://relay.example/",
        ),
        (
            "a port, dotted",
            "https://relay.example.:8443/",
            "https://relay.example:8443/",
        ),
        (
            "a loopback relay",
            "http://127.0.0.1:3340/",
            "http://127.0.0.1:3340/",
        ),
        ("an IPv6 relay", "http://[::1]:3340/", "http://[::1]:3340/"),
    ];
    for (row, given, then) in rows {
        let when = dotless(given.parse().unwrap());
        assert_eq!(when.to_string(), then, "{row}");
    }
}

/// **A group never meets without the build's relays** (GROUP_RELAYS §7), never as its own; a link carries home first,
/// then the build's (F2).
#[test]
fn a_group_never_meets_without_the_builds_relays() {
    let url = |u: &str| Url::parse(u).unwrap();
    let build = [
        url("https://use1-1.relay.n0.iroh.link./"),
        url("https://euc1-1.relay.n0.iroh.link/"),
    ];
    let (a, b) = (url("http://10.0.0.2:3340/"), url("http://10.0.0.3:3340/"));
    let dotless_build: Vec<Url> = build.iter().cloned().map(dotless).collect();
    for own in [
        vec![],
        vec![a.clone()],
        vec![a.clone(), b.clone(), build[1].clone()],
    ] {
        let meeting = Meeting::of(own.clone(), &build, &[]);
        let all: Vec<&Url> = meeting.relays().collect();
        for relay in dotless_build.iter().chain(&own) {
            assert!(all.contains(&relay), "{relay} in the meeting of {own:?}");
        }
    }
    let homed_at_n0 = Meeting::of([dotless_build[0].clone(), a.clone()], &build, &[]);
    assert_eq!(
        homed_at_n0.own(),
        &BTreeSet::from([a.clone()]),
        "a build's relay is never a group's own"
    );
    let mesh = Meeting::of([a.clone(), b.clone()], &build, &[]);
    // The build's first, euc1 in the set's order, whatever the tier (F2).
    let first = &dotless_build[1];
    assert_eq!(mesh.carried(Some(&b)), [b.clone(), first.clone()]);
    assert_eq!(
        mesh.carried(Some(&dotless_build[0])),
        [dotless_build[0].clone(), a.clone()]
    );
    assert_eq!(mesh.carried(None), [a.clone(), first.clone()]);
    assert_eq!(
        Meeting::of([a.clone()], &[], &[]).carried(Some(&a)),
        [a.clone()]
    );
    let plain = Meeting::of([], &build, &[]);
    assert_eq!(
        plain.carried(Some(&dotless_build[1])),
        [dotless_build[1].clone()]
    );
    assert_eq!(
        plain.carried(Some(&a)),
        [dotless_build[1].clone()],
        "a home not the meeting's is not carried"
    );
    assert_eq!(mesh.join(plain).relays().count(), 4);
}

/// **A group meets at the build's fallback while it answers, its own when not** (GROUP_RELAYS §7). Plant: own preferred
/// while the build's answers.
#[test]
fn a_group_meets_at_the_builds_fallback_while_it_answers() {
    let url = |u: &str| Url::parse(u).unwrap();
    let (a, n0) = (
        url("http://10.0.0.2:3340/"),
        url("https://use1-1.relay.n0.iroh.link/"),
    );
    let mesh = || Meeting::of([a.clone()], core::slice::from_ref(&n0), &[]);
    for (meeting, answers, tier, held) in [
        (
            mesh(),
            Answer::First,
            Tier::Fallback,
            BTreeSet::from([n0.clone()]),
        ),
        (
            mesh(),
            Answer::Second,
            Tier::Own,
            BTreeSet::from([a.clone()]),
        ),
        (
            mesh().join(Meeting::of([], core::slice::from_ref(&n0), &[])),
            Answer::First,
            Tier::Fallback,
            BTreeSet::from([n0.clone()]),
        ),
        (
            mesh().join(Meeting::of([], core::slice::from_ref(&n0), &[])),
            Answer::Second,
            Tier::Own,
            BTreeSet::from([a.clone()]),
        ),
        (
            Meeting::of([], core::slice::from_ref(&n0), &[]).join(mesh()),
            Answer::Second,
            Tier::Own,
            BTreeSet::from([a.clone()]),
        ),
        (
            Meeting::of([], core::slice::from_ref(&n0), &[]),
            Answer::First,
            Tier::Unowned,
            BTreeSet::from([n0.clone()]),
        ),
    ] {
        assert_eq!(meeting.decide(answers), (tier, held), "{tier:?}");
    }
    // A build with no relay at all answers nothing: a group's own relays
    // are held, and a group naming none holds none.
    assert_eq!(
        Meeting::of([a.clone()], &[], &[]).decide(Answer::First),
        (Tier::Own, BTreeSet::from([a.clone()]))
    );
    assert_eq!(
        Meeting::of([], &[], &[]).decide(Answer::First),
        (Tier::Unowned, BTreeSet::new())
    );
}

/// **A group's own HTTPS relay precedes the build's; a plain-HTTP one follows it** (self-host; DESIGN §3). Plant: own
/// HTTPS left behind while answering.
#[test]
fn a_groups_own_https_relay_comes_before_the_builds() {
    let url = |u: &str| Url::parse(u).unwrap();
    let (a, b, ours) = (
        url("https://relay.example.org/"),
        url("http://10.0.0.2:3340/"),
        url("https://relay.svrnme.sh/"),
    );
    let mesh = Meeting::of([a.clone()], core::slice::from_ref(&ours), &[]);
    assert_eq!(
        mesh.decide(Answer::First),
        (Tier::Own, BTreeSet::from([a.clone()])),
        "the own HTTPS relay comes before the build's while it answers"
    );
    assert_eq!(
        mesh.decide(Answer::Second),
        (Tier::Fallback, BTreeSet::from([ours.clone()])),
        "the build's while the own HTTPS relay does not answer"
    );
    // A plain-HTTP own relay beside it stays behind the build's: held
    // neither while the own HTTPS relay answers nor while the build's does.
    let mixed = Meeting::of([a.clone(), b.clone()], core::slice::from_ref(&ours), &[]);
    assert_eq!(
        mixed.decide(Answer::First),
        (Tier::Own, BTreeSet::from([a.clone()]))
    );
    assert_eq!(
        mixed.decide(Answer::Second),
        (Tier::Fallback, BTreeSet::from([ours]))
    );
    // A build naming no relay of its own leaves the own tier whole.
    assert_eq!(
        Meeting::of([a.clone(), b.clone()], &[], &[]).decide(Answer::First),
        (Tier::Own, BTreeSet::from([a, b]))
    );
}

/// **n0's are the emergency, held only while neither ours nor a group's own answers** (RELAY_COMMONS 1, 2), never
/// beside ours, never a group's own.
#[test]
fn n0_s_relays_are_the_emergency_behind_ours() {
    let url = |u: &str| Url::parse(u).unwrap();
    let (a, ours, n0) = (
        url("http://10.0.0.2:3340/"),
        url("https://relay.svrnme.sh/"),
        url("https://use1-1.relay.n0.iroh.link/"),
    );
    let (build, emergency) = (core::slice::from_ref(&ours), core::slice::from_ref(&n0));
    let unowned = Meeting::of([], build, emergency);
    assert_eq!(
        unowned.decide(Answer::First),
        (Tier::Unowned, BTreeSet::from([ours.clone()]))
    );
    assert_eq!(
        unowned.decide(Answer::Second),
        (Tier::Emergency, BTreeSet::from([n0.clone()]))
    );
    let mesh = Meeting::of([a.clone()], build, emergency);
    assert_eq!(
        mesh.decide(Answer::First),
        (Tier::Fallback, BTreeSet::from([ours.clone()]))
    );
    assert_eq!(
        mesh.decide(Answer::Second),
        (Tier::Own, BTreeSet::from([a.clone()]))
    );
    let dialled = |tier| mesh.dialled(tier).cloned().collect::<BTreeSet<Url>>();
    let ours_both = BTreeSet::from([a.clone(), ours.clone()]);
    assert_eq!(
        dialled(Tier::Fallback),
        ours_both,
        "n0's dialled only at the emergency"
    );
    let everywhere = BTreeSet::from([a.clone(), ours.clone(), n0.clone()]);
    assert_eq!(
        dialled(Tier::Emergency),
        everywhere,
        "a member at n0's is dialled there"
    );
    let n0_alone = (Tier::Emergency, BTreeSet::from([n0.clone()]));
    assert_eq!(mesh.decide(Answer::Neither), n0_alone, "plain-HTTP own");
    let https = Meeting::of([url("https://relay.example.org/")], build, emergency);
    assert_eq!(https.decide(Answer::Neither), n0_alone, "HTTPS own");
    assert_eq!(
        https.decide(Answer::Second),
        (Tier::Fallback, BTreeSet::from([ours.clone()]))
    );
    assert_eq!(
        Meeting::of([a.clone()], &[], emergency).decide(Answer::Neither),
        (Tier::Own, BTreeSet::from([a.clone()])),
        "nothing behind a build with no relay, its own or not"
    );
    assert_eq!(
        Meeting::of([], &[], emergency).decide(Answer::Second),
        (Tier::Unowned, BTreeSet::new()),
        "nothing stands behind a build with no relay of its own"
    );
    assert_eq!(
        Meeting::of([n0.clone(), a.clone()], build, emergency).own(),
        &BTreeSet::from([a]),
        "a relay of n0's is never a group's own"
    );
}
