//! Tests the keeper's round decisions (plan.rs `plan`), pure over folds and what runs here, so each choice is tested
//! without podman or svrngs.

use std::collections::BTreeMap;
use std::time::Duration;

use give_fold::fold;
use give_fold::plan::{EARLY, EVERY, Heard, Held, RETRY, Running, Step, plan, resay};
use serde_json::{Value, json};

fn op(id: &str, actor: &str, payload: Value) -> Value {
    json!({ "id": id, "actor": actor, "person": actor, "person_key": actor, "ts_unix": 1, "voided": false, "payload": payload })
}

fn ready(id: &str, actor: &str) -> Value {
    op(id, actor, json!({ "kind": "ready" }))
}

fn started(id: &str, actor: &str, app: &str) -> Value {
    op(
        id,
        actor,
        json!({ "kind": "started", "app": app, "card": "v1", "agreed": true }),
    )
}

fn running(group: &str, act: &str, snapshot: u64) -> Running {
    Running {
        group: group.into(),
        act: act.into(),
        at: 40000,
        snapshot,
        began: 0,
        from: None,
    }
}

const NONE: BTreeMap<String, (String, u64)> = BTreeMap::new();
const HELD: BTreeMap<String, Held> = BTreeMap::new();

/// svrngs has heard from the group since it came up, one computer having
/// answered: what every test here not about hearing from it plans by.
const HEARD: Heard = Heard::From(std::num::NonZeroU64::MIN);

#[test]
fn a_computer_that_has_not_said_it_can_keep_says_so_and_starts_nothing() {
    let folds = [("g1".to_string(), HEARD, fold(&[]))];
    assert_eq!(
        plan("a1", &folds, &BTreeMap::new(), &HELD, &NONE, 100, EVERY),
        [Step::Ready { group: "g1".into() }]
    );
}

#[test]
fn it_starts_what_the_record_names_it_for_and_nothing_named_for_another() {
    let kept = fold(&[
        ready("r1", "a1"),
        ready("r2", "b1"),
        started("s1", "a1", "mine"),
        started("s2", "b1", "theirs"),
    ]);
    let steps = plan(
        "a1",
        &[("g1".into(), HEARD, kept.clone())],
        &BTreeMap::new(),
        &HELD,
        &NONE,
        100,
        EVERY,
    );
    assert_eq!(
        steps,
        [Step::Start {
            group: "g1".into(),
            app: "mine".into(),
            keeping: kept.apps["mine"].clone()
        }]
    );
}

#[test]
fn it_copies_what_it_keeps_each_interval_and_not_before() {
    let kept = fold(&[ready("r1", "a1"), started("s1", "a1", "mine")]);
    let folds = [("g1".to_string(), HEARD, kept)];
    let here = BTreeMap::from([("mine".to_string(), running("g1", "s1", 100))]);
    let every = Duration::from_secs(300);
    assert_eq!(plan("a1", &folds, &here, &HELD, &NONE, 399, every), []);
    assert_eq!(
        plan("a1", &folds, &here, &HELD, &NONE, 400, every),
        [Step::Snapshot { app: "mine".into() }]
    );
}

#[test]
fn it_stops_what_another_computer_keeps_now() {
    let taken = op(
        "t1",
        "b1",
        json!({ "kind": "taken", "app": "mine", "card": "v1", "over": "s1", "from": "give/mine/a1/1", "sum": "5e2", "agreed": true }),
    );
    let kept = fold(&[ready("r1", "a1"), ready("r2", "b1"), started("s1", "a1", "mine"), taken]);
    let here = BTreeMap::from([("mine".to_string(), running("g1", "s1", 100))]);
    let steps = plan("a1", &[("g1".into(), HEARD, kept)], &here, &HELD, &NONE, 101, EVERY);
    assert!(
        matches!(&steps[..], [Step::Stop { app, .. }] if app == "mine"),
        "{steps:?}"
    );
}

/// A stop and a start change what runs here, so the node lends neither in that round (custody/run.rs `round`); a copy
/// leaves it running.
#[test]
fn a_stop_or_a_start_changes_what_runs_and_a_copy_does_not() {
    let taken = op(
        "t1",
        "a1",
        json!({ "kind": "taken", "app": "mine", "card": "v1", "over": "s1", "from": "give/mine/b1/1", "sum": "5e2", "agreed": true }),
    );
    let kept = fold(&[ready("r1", "a1"), ready("r2", "b1"), started("s1", "a1", "mine"), taken]);
    let here = BTreeMap::from([("mine".to_string(), running("g1", "s1", 100))]);
    let steps = plan("a1", &[("g1".into(), HEARD, kept)], &here, &HELD, &NONE, 101, EVERY);
    let changes: Vec<_> = steps.iter().map(Step::changes).collect();
    assert_eq!(
        changes,
        [Some("mine"), Some("mine")],
        "a stop, then the start instead: {steps:?}"
    );
    assert_eq!(Step::Snapshot { app: "mine".into() }.changes(), None);
    assert_eq!(Step::Check { app: "mine".into() }.changes(), None);
}

#[test]
fn it_keeps_one_app_of_a_kind_however_many_groups_name_it() {
    let one = fold(&[ready("r1", "a1"), started("s1", "a1", "mine")]);
    let two = fold(&[ready("r9", "a1"), started("s9", "a1", "mine")]);
    let steps = plan(
        "a1",
        &[("g1".into(), HEARD, one), ("g2".into(), HEARD, two)],
        &BTreeMap::new(),
        &HELD,
        &NONE,
        100,
        EVERY,
    );
    assert!(
        matches!(&steps[..], [Step::Refuse { group, why, .. }, Step::Start { group: g, .. }]
            if group == "g2" && why.contains("for g1 already") && g == "g1"),
        "{steps:?}"
    );
}

#[test]
fn a_start_that_failed_waits_before_the_same_act_is_tried_again() {
    let kept = fold(&[ready("r1", "a1"), started("s1", "a1", "mine")]);
    let folds = [("g1".to_string(), HEARD, kept)];
    let failed = BTreeMap::from([("mine".to_string(), ("s1".to_string(), 100))]);
    assert_eq!(
        plan(
            "a1",
            &folds,
            &BTreeMap::new(),
            &HELD,
            &failed,
            100 + RETRY.as_secs() - 1,
            EVERY
        ),
        []
    );
    let again = plan(
        "a1",
        &folds,
        &BTreeMap::new(),
        &HELD,
        &failed,
        100 + RETRY.as_secs(),
        EVERY,
    );
    assert!(matches!(&again[..], [Step::Start { .. }]), "{again:?}");
}

fn offered(id: &str, actor: &str, app: &str, over: &str, to: &str) -> Value {
    op(
        id,
        actor,
        json!({ "kind": "offered", "app": app, "over": over, "to": to }),
    )
}

fn answered(id: &str, actor: &str, kind: &str, app: &str, offer: &str) -> Value {
    op(
        id,
        actor,
        json!({ "kind": kind, "app": app, "offer": offer, "agreed": true }),
    )
}

/// On the yes of the person of the computer it is offered to, the
/// computer that keeps an app moves it there (GIVE.md §3 scene 3).
#[test]
fn on_a_yes_it_moves_what_it_keeps_to_the_computer_offered() {
    let kept = fold(&[
        ready("r1", "a1"),
        ready("r2", "b1"),
        started("s1", "a1", "mine"),
        offered("o1", "a1", "mine", "s1", "b1"),
        answered("y1", "b1", "accepted", "mine", "o1"),
    ]);
    let here = BTreeMap::from([("mine".to_string(), running("g1", "s1", 100))]);
    let steps = plan(
        "a1",
        &[("g1".into(), HEARD, kept.clone())],
        &here,
        &HELD,
        &NONE,
        101,
        EVERY,
    );
    assert_eq!(
        steps,
        [Step::Move {
            app: "mine".into(),
            keeping: kept.apps["mine"].clone()
        }]
    );
    // The computer offered starts nothing until the move is written.
    assert_eq!(
        plan(
            "b1",
            &[("g1".into(), HEARD, kept)],
            &BTreeMap::new(),
            &HELD,
            &NONE,
            101,
            EVERY
        ),
        []
    );
}

/// A move within a minute of start is not watched as a failed start, since the move stops it; after a failed move waits
/// RETRY it is. Plant: Check first.
#[test]
fn an_app_moving_within_a_minute_of_its_start_is_not_watched_while_it_moves() {
    let kept = fold(&[
        ready("r1", "a1"),
        ready("r2", "b1"),
        started("s1", "a1", "mine"),
        offered("o1", "a1", "mine", "s1", "b1"),
        answered("y1", "b1", "accepted", "mine", "o1"),
    ]);
    let mut just = running("g1", "s1", 100);
    just.began = 96;
    let here = BTreeMap::from([("mine".to_string(), just)]);
    let folds = [("g1".into(), HEARD, kept.clone())];
    let moving = Step::Move {
        app: "mine".into(),
        keeping: kept.apps["mine"].clone(),
    };
    assert_eq!(plan("a1", &folds, &here, &HELD, &NONE, 101, EVERY), [moving]);
    let failed = BTreeMap::from([("mine".to_string(), ("o1".to_string(), 100))]);
    assert_eq!(
        plan("a1", &folds, &here, &HELD, &failed, 101, EVERY),
        [Step::Check { app: "mine".into() }],
        "a move that failed waits, and the app started again is watched"
    );
}

/// An offer waiting, or said no to, moves nothing: the app stays kept
/// where it is, and is copied each interval as before.
#[test]
fn an_offer_waiting_or_said_no_to_moves_nothing() {
    let waiting = [
        ready("r1", "a1"),
        ready("r2", "b1"),
        started("s1", "a1", "mine"),
        offered("o1", "a1", "mine", "s1", "b1"),
    ];
    let mut no = waiting.to_vec();
    no.push(answered("n1", "b1", "declined", "mine", "o1"));
    let here = BTreeMap::from([("mine".to_string(), running("g1", "s1", 100))]);
    for ops in [waiting.to_vec(), no] {
        let folds = [("g1".to_string(), HEARD, fold(&ops))];
        assert_eq!(plan("a1", &folds, &here, &HELD, &NONE, 101, EVERY), []);
        assert_eq!(
            plan("a1", &folds, &here, &HELD, &NONE, 100 + EVERY.as_secs(), EVERY),
            [Step::Snapshot { app: "mine".into() }]
        );
    }
}

/// A move that failed here waits before it is tried again, as a start does.
#[test]
fn a_move_that_failed_waits_before_it_is_tried_again() {
    let kept = fold(&[
        ready("r1", "a1"),
        ready("r2", "b1"),
        started("s1", "a1", "mine"),
        offered("o1", "a1", "mine", "s1", "b1"),
        answered("y1", "b1", "accepted", "mine", "o1"),
    ]);
    let folds = [("g1".to_string(), HEARD, kept)];
    let here = BTreeMap::from([("mine".to_string(), running("g1", "s1", 100))]);
    let failed = BTreeMap::from([("mine".to_string(), ("o1".to_string(), 100))]);
    assert_eq!(
        plan("a1", &folds, &here, &HELD, &failed, 100 + RETRY.as_secs() - 1, EVERY),
        []
    );
    let again = plan("a1", &folds, &here, &HELD, &failed, 100 + RETRY.as_secs(), EVERY);
    assert!(matches!(&again[..], [Step::Move { .. }]), "{again:?}");
}

fn taken(id: &str, actor: &str, over: &str, from: &str) -> Value {
    op(
        id,
        actor,
        json!({ "kind": "taken", "app": "mine", "card": "v1", "over": over, "from": from, "sum": "5e2", "agreed": true }),
    )
}

fn held(group: &str, act: &str, copied: bool) -> BTreeMap<String, Held> {
    let h = Held {
        group: group.into(),
        act: act.into(),
        copied,
    };
    BTreeMap::from([("mine".to_string(), h)])
}

/// A just-started program waits, never starts, in a group svrngs has not heard from: another computer may keep the app.
/// Plant: `unheard` made `false`.
#[test]
fn it_starts_nothing_in_a_group_svrngs_has_not_heard_from_since_it_came_up() {
    let kept = fold(&[ready("r1", "a1"), ready("r2", "b1"), started("s1", "a1", "mine")]);
    let folds = [("g1".to_string(), Heard::NotYet, kept)];
    for now in [100, 100 + RETRY.as_secs(), 100 + EVERY.as_secs()] {
        assert_eq!(
            plan(
                "a1",
                &folds,
                &BTreeMap::new(),
                &held("g1", "s1", false),
                &NONE,
                now,
                EVERY
            ),
            [Step::Wait {
                group: "g1".into(),
                app: "mine".into(),
                act: "s1".into()
            }],
            "its first step is the wait, at {now}"
        );
    }
}

/// After svrngs's round ends, it does what the record says: starts if named, else copies what it had. Plant: `unheard`
/// = `*heard != Heard::FromNone`.
#[test]
fn once_svrngs_has_heard_from_the_group_it_does_what_the_record_then_says() {
    let before = [ready("r1", "a1"), ready("r2", "b1"), started("s1", "a1", "mine")];
    let mine = fold(&before);
    let steps = plan(
        "a1",
        &[("g1".into(), HEARD, mine.clone())],
        &BTreeMap::new(),
        &held("g1", "s1", false),
        &NONE,
        100,
        EVERY,
    );
    assert_eq!(
        steps,
        [Step::Start {
            group: "g1".into(),
            app: "mine".into(),
            keeping: mine.apps["mine"].clone()
        }],
        "it starts what the record still names it for"
    );
    let theirs = fold(&[&before[..], &[taken("t1", "b1", "s1", "give/mine/a1/1")]].concat());
    let steps = plan(
        "a1",
        &[("g1".into(), HEARD, theirs)],
        &BTreeMap::new(),
        &held("g1", "s1", false),
        &NONE,
        100,
        EVERY,
    );
    assert_eq!(
        steps,
        [Step::Had {
            group: "g1".into(),
            app: "mine".into(),
            act: "s1".into()
        }],
        "it copies what it had, another computer keeping it now"
    );
}

/// Alone or reaching nobody in its group, a computer still starts what it keeps. Plant: `unheard` = `!matches!(heard,
/// Heard::From(_))`.
#[test]
fn a_computer_that_reaches_nobody_in_its_group_starts_what_it_keeps() {
    let kept = fold(&[ready("r1", "a1"), started("s1", "a1", "mine")]);
    let steps = plan(
        "a1",
        &[("g1".into(), Heard::FromNone, kept.clone())],
        &BTreeMap::new(),
        &held("g1", "s1", false),
        &NONE,
        100,
        EVERY,
    );
    assert_eq!(
        steps,
        [Step::Start {
            group: "g1".into(),
            app: "mine".into(),
            keeping: kept.apps["mine"].clone()
        }],
        "alone or offline, it starts what it keeps"
    );
}

/// Waiting to hear from a group holds back only a start; stops and copies go on the record it has. Plant: `plan`
/// emptying steps where `unheard` holds.
#[test]
fn waiting_to_hear_from_a_group_holds_back_nothing_but_a_start() {
    let before = [ready_stops("r1", "a1"), ready("r2", "b1"), started("s1", "a1", "mine")];
    let theirs = fold(&[&before[..], &[taken("t1", "b1", "s1", "give/mine/a1/1")]].concat());
    let folds = [("g1".to_string(), Heard::NotYet, theirs)];
    let steps = plan(
        "a1",
        &folds,
        &BTreeMap::new(),
        &held("g1", "s1", false),
        &NONE,
        100,
        EVERY,
    );
    assert!(
        matches!(&steps[..], [Step::Had { app, act, .. }] if app == "mine" && act == "s1"),
        "what it had is copied: {steps:?}"
    );
    let here = BTreeMap::from([("mine".to_string(), running("g1", "s1", 100))]);
    let steps = plan("a1", &folds, &here, &HELD, &NONE, 101, EVERY);
    assert!(
        matches!(&steps[..], [Step::Stop { app, copy: true, .. }] if app == "mine"),
        "what another keeps now is stopped: {steps:?}"
    );
    let asked = op("x1", "a1", json!({ "kind": "stop_asked", "app": "mine", "over": "s1" }));
    let folds = [("g1".to_string(), Heard::NotYet, fold(&[&before[..], &[asked]].concat()))];
    let steps = plan("a1", &folds, &here, &HELD, &NONE, 101, EVERY);
    assert!(
        matches!(&steps[..], [Step::Halt { app, .. }] if app == "mine"),
        "a stop its person asked is carried out: {steps:?}"
    );
}

/// A copy that did not start here is not retried on its own; a person chooses the copy before it (GIVE.md §3 scene 4).
/// Running, it stops with no copy.
#[test]
fn a_copy_that_did_not_start_is_not_tried_again() {
    let kept = fold(&[
        ready("r1", "a1"),
        ready("r2", "b1"),
        started("s1", "a1", "mine"),
        taken("t1", "b1", "s1", "give/mine/a1/1"),
        op("f1", "b1", json!({ "kind": "failed", "app": "mine", "over": "t1" })),
    ]);
    let folds = [("g1".to_string(), HEARD, kept)];
    let steps = plan("b1", &folds, &BTreeMap::new(), &HELD, &NONE, 1000, EVERY);
    assert!(
        matches!(&steps[..], [Step::Refuse { why, .. }] if why.contains("did not start")),
        "{steps:?}"
    );
    let here = BTreeMap::from([("mine".to_string(), running("g1", "t1", 100))]);
    assert_eq!(
        plan("b1", &folds, &here, &HELD, &NONE, 101, EVERY),
        [Step::Stop {
            app: "mine".into(),
            why: "the copy it started from did not start, so the group chooses another".into(),
            copy: false
        }]
    );
}

/// For a minute after its start, an app is checked each round: one that
/// exits then did not start.
#[test]
fn an_app_is_watched_for_a_minute_after_its_start() {
    let kept = fold(&[ready("r1", "a1"), started("s1", "a1", "mine")]);
    let folds = [("g1".to_string(), HEARD, kept)];
    let mut r = running("g1", "s1", 100);
    r.began = 100;
    let here = BTreeMap::from([("mine".to_string(), r)]);
    assert_eq!(
        plan("a1", &folds, &here, &HELD, &NONE, 100 + EARLY.as_secs() - 1, EVERY),
        [Step::Check { app: "mine".into() }]
    );
    assert_eq!(
        plan("a1", &folds, &here, &HELD, &NONE, 100 + EARLY.as_secs(), EVERY),
        []
    );
}

/// Back after a takeover, this computer copies the state it held once, as it had it (GIVE.md §3 scene 5); state a clean
/// stop copied is not copied again.
#[test]
fn back_after_a_takeover_it_copies_the_state_it_had() {
    let kept = fold(&[
        ready("r1", "a1"),
        ready("r2", "b1"),
        started("s1", "a1", "mine"),
        taken("t1", "b1", "s1", "give/mine/a1/1"),
    ]);
    let folds = [("g1".to_string(), HEARD, kept)];
    assert_eq!(
        plan(
            "a1",
            &folds,
            &BTreeMap::new(),
            &held("g1", "s1", false),
            &NONE,
            1000,
            EVERY
        ),
        [Step::Had {
            group: "g1".into(),
            app: "mine".into(),
            act: "s1".into()
        }]
    );
    assert_eq!(
        plan(
            "a1",
            &folds,
            &BTreeMap::new(),
            &held("g1", "s1", true),
            &NONE,
            1000,
            EVERY
        ),
        []
    );
    // Still named for it: a restart, from the state it holds.
    let mine = fold(&[ready("r1", "a1"), started("s1", "a1", "mine")]);
    let steps = plan(
        "a1",
        &[("g1".into(), HEARD, mine)],
        &BTreeMap::new(),
        &held("g1", "s1", false),
        &NONE,
        1000,
        EVERY,
    );
    assert!(matches!(&steps[..], [Step::Start { .. }]), "{steps:?}");
}

/// Taking over from a copy, the state held here from an older keeping is
/// copied first, as this computer had it, then replaced.
#[test]
fn what_it_held_is_copied_before_a_takeover_replaces_it() {
    let kept = fold(&[
        ready("r1", "a1"),
        ready("r2", "b1"),
        started("s1", "a1", "mine"),
        taken("t1", "b1", "s1", "give/mine/a1/1"),
        taken("t2", "a1", "t1", "give/mine/b1/2"),
    ]);
    let steps = plan(
        "a1",
        &[("g1".into(), HEARD, kept)],
        &BTreeMap::new(),
        &held("g1", "s1", false),
        &NONE,
        1000,
        EVERY,
    );
    assert!(
        matches!(&steps[..], [Step::Had { act, .. }, Step::Start { keeping, .. }] if act == "s1" && keeping.act == "t2"),
        "{steps:?}"
    );
}

/// Two takeovers at once: the later's computer, having started it, stops
/// it and keeps its state as it had it, the first standing.
#[test]
fn the_later_of_two_takeovers_stops_with_a_copy_of_what_it_had() {
    let kept = fold(&[
        ready("r1", "a1"),
        ready("r2", "b1"),
        ready("r3", "c1"),
        started("s1", "a1", "mine"),
        taken("t1", "c1", "s1", "give/mine/a1/1"),
        taken("t2", "b1", "s1", "give/mine/a1/1"),
    ]);
    let here = BTreeMap::from([("mine".to_string(), running("g1", "t2", 100))]);
    let steps = plan("b1", &[("g1".into(), HEARD, kept)], &here, &HELD, &NONE, 1000, EVERY);
    assert!(matches!(&steps[..], [Step::Stop { copy: true, .. }]), "{steps:?}");
}

/// What a computer can't run is said again only when it changes (give-install (c)); the page reads the latest `ready`.
/// Plant: the latest read as first.
#[test]
fn what_a_computer_cannot_run_is_said_again_only_when_it_changes() {
    let ready = |actor: &str, cannot: Option<Value>| {
        let mut payload = json!({ "kind": "ready", "stops": true, "rules": give_fold::RULES });
        if let Some(c) = cannot {
            payload["cannot"] = c;
        }
        json!({ "actor": actor, "payload": payload })
    };
    let off = json!({ "factorio": "rosetta" });
    let acts = [ready("a1", None), ready("b1", Some(off.clone()))];
    assert!(!resay(&acts, "a1", &json!({})), "nothing said is nothing it can't run");
    assert!(resay(&acts, "a1", &off));
    assert!(!resay(&acts, "b1", &off));
    let later = [ready("b1", Some(off.clone())), ready("b1", Some(json!({})))];
    assert!(resay(&later, "b1", &off), "its latest said it can run it");
    assert!(!resay(&later, "b1", &json!({})));
}

/// A `ready` from before `stops` is said again, so fold and page know it stops with a copy (APP_ACCESS_AND_STOP.md §4).
/// Plant: `resay` on `cannot` alone.
#[test]
fn a_ready_from_a_program_before_stops_is_said_again_saying_it_stops() {
    let old = [json!({ "actor": "a1", "payload": { "kind": "ready", "cannot": {} } })];
    assert!(resay(&old, "a1", &json!({})), "a ready from before stops is said again");
    let now = [json!({ "actor": "a1", "payload": give_fold::plan::readiness(json!({})) })];
    assert!(!resay(&now, "a1", &json!({})), "and once said, not again");
    assert_eq!(now[0]["payload"]["stops"], json!(true));
}

/// A `ready` with no `rules` is said again (give_fold::RULES), so folds apply them once every computer says them.
/// Plant: `resay` on `cannot`, `stops`.
#[test]
fn a_ready_from_a_program_before_its_rules_is_said_again_saying_them() {
    let old = [json!({ "actor": "a1", "payload": { "kind": "ready", "cannot": {}, "stops": true } })];
    assert!(resay(&old, "a1", &json!({})), "a ready from before rules is said again");
    let now = [json!({ "actor": "a1", "payload": give_fold::plan::readiness(json!({})) })];
    assert!(!resay(&now, "a1", &json!({})), "and once said, not again");
    assert_eq!(now[0]["payload"]["rules"], json!(give_fold::RULES));
}

/// A computer that says it can keep, and that its program stops apps.
fn ready_stops(id: &str, actor: &str) -> Value {
    op(id, actor, json!({ "kind": "ready", "stops": true }))
}

/// A pending stop (APP_ACCESS_AND_STOP.md B2) is carried out; nothing else touches the app till done; a failed one
/// waits [`RETRY`]. Plant: Start, Had.
#[test]
fn a_stop_pending_is_carried_out_and_nothing_starts_it_again() {
    let kept = fold(&[
        ready_stops("r1", "a1"),
        started("s1", "a1", "mine"),
        op("x1", "a1", json!({ "kind": "stop_asked", "app": "mine", "over": "s1" })),
    ]);
    let folds = [("g1".to_string(), HEARD, kept)];
    let halt =
        |steps: &[Step]| matches!(steps, [Step::Halt { app, keeping, .. }] if app == "mine" && keeping.act == "s1");
    let here = BTreeMap::from([("mine".to_string(), running("g1", "s1", 0))]);
    let steps = plan("a1", &folds, &here, &HELD, &NONE, 10_000, EVERY);
    assert!(halt(&steps), "running: carried out, not copied as kept: {steps:?}");
    let steps = plan(
        "a1",
        &folds,
        &BTreeMap::new(),
        &held("g1", "s1", false),
        &NONE,
        10_000,
        EVERY,
    );
    assert!(
        halt(&steps),
        "started again after a restart, and nothing runs: {steps:?}"
    );
    let failed = BTreeMap::from([("mine".to_string(), ("x1".to_string(), 10_000))]);
    let steps = plan("a1", &folds, &BTreeMap::new(), &HELD, &failed, 10_001, EVERY);
    assert_eq!(steps, [], "a failed stop waits");
    let steps = plan(
        "a1",
        &folds,
        &BTreeMap::new(),
        &HELD,
        &failed,
        10_000 + RETRY.as_secs(),
        EVERY,
    );
    assert!(halt(&steps), "and is tried again: {steps:?}");
}

/// A stopped app stays stopped here (B2, B6), even after a restart; only a person's start from its last copy starts it.
/// Plant: stopped taken as Start.
#[test]
fn a_stopped_app_stays_stopped_until_a_person_starts_it_again() {
    let stop = [
        ready_stops("r1", "a1"),
        ready_stops("r2", "b1"),
        started("s1", "a1", "mine"),
        op("x1", "a1", json!({ "kind": "stop_asked", "app": "mine", "over": "s1" })),
        op(
            "k1",
            "a1",
            json!({ "kind": "stopped", "app": "mine", "over": "s1", "stop": "x1", "card": "v1", "from": "give/mine/a1/stopped/1", "sum": "5e2" }),
        ),
    ];
    let folds = [("g1".to_string(), HEARD, fold(&stop))];
    for copied in [false, true] {
        let steps = plan(
            "a1",
            &folds,
            &BTreeMap::new(),
            &held("g1", "s1", copied),
            &NONE,
            10_000,
            EVERY,
        );
        assert_eq!(steps, [], "a stopped app stays stopped (copied {copied})");
    }
    let again = [&stop[..], &[taken("t1", "b1", "s1", "give/mine/a1/stopped/1")]].concat();
    let folds = [("g1".to_string(), HEARD, fold(&again))];
    let steps = plan("b1", &folds, &BTreeMap::new(), &HELD, &NONE, 10_000, EVERY);
    assert!(
        matches!(&steps[..], [Step::Start { keeping, .. }] if keeping.from.as_deref() == Some("give/mine/a1/stopped/1")),
        "started again from its last copy: {steps:?}"
    );
}
