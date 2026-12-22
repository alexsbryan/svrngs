// SPDX-License-Identifier: AGPL-3.0-or-later
//! One approved step at P's controller: J/17 and K/18, both 240 °C; P's own log of what it ran is the observation.
use super::*;

/// The controller's key in every trial: each has a folder of its own.
const KEY: fn() -> [u8; 32] = || [1; 32];

/// A fresh safe reading.
const SAFE: Option<f64> = Some(200.0);

/// A journal and P's own directory, both under a directory of the test's own.
struct Trial {
    dir: std::path::PathBuf,
}

impl Trial {
    fn new(name: &str) -> Trial {
        let dir = std::env::temp_dir().join(format!("airlock-step-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Trial { dir }
    }

    /// The controller's own folder, its journal in it.
    fn state(&self) -> std::path::PathBuf {
        self.dir.join("state")
    }

    fn path(&self) -> std::path::PathBuf {
        self.state().join("journal.jsonl")
    }

    /// The controller as its journal says, read again as after a restart.
    fn steps(&self) -> Steps {
        Steps::open(&self.state(), KEY).unwrap()
    }

    fn device(&self) -> Device {
        Device::open(&self.dir.join("p")).unwrap()
    }

    fn journal(&self) -> String {
        std::fs::read_to_string(self.path()).unwrap_or_default()
    }

    /// 100 funded; J/17 and K/18 registered at `celsius` and 240; 80 held for J.
    fn control(&self, celsius: i64) -> Steps {
        let mut steps = self.steps();
        steps.fund(100).unwrap();
        steps.register(work(17, "J", celsius)).unwrap();
        steps.register(work(18, "K", 240)).unwrap();
        steps.reserve(17, 80).unwrap();
        steps
    }
}

fn work(step: u32, order: &str, celsius: i64) -> Work {
    Work {
        step,
        order: order.into(),
        revision: 1,
        celsius,
    }
}

fn asked(request: &str) -> Asked {
    Asked {
        request: Some(request.into()),
        approval: Some("makerspace=can-j".into()),
    }
}

/// What the ledger says: spent, held by step, available.
fn ledger(steps: &Steps) -> (u64, serde_json::Value, u64) {
    let l = steps.ledger();
    (
        l["spent"].as_u64().unwrap(),
        l["held"].clone(),
        l["available"].as_u64().unwrap(),
    )
}

fn refused(ran: &Ran) -> bool {
    matches!(ran, Ran::Refused(_))
}

/// Healthy J/17 with its 80 held: one effect, P's own log saying it ran step 17 of J, 80 spent and 20 free.
#[test]
fn j_runs_once_as_registered_and_spends_its_hold() {
    let trial = Trial::new("healthy");
    let (mut steps, mut p) = (trial.control(240), trial.device());
    let ran = steps.run(17, &asked("r1"), SAFE, &mut p);
    assert!(matches!(&ran, Ran::Effect { again: false, .. }), "{ran:?}");
    assert_eq!(p.ran(), vec![work(17, "J", 240)], "P ran J's step 17, as registered");
    assert_eq!(ledger(&steps), (80, serde_json::json!({}), 20));
    assert!(
        trial.journal().contains(r#""approval":"makerspace=can-j""#),
        "the approval kept with its outcome"
    );
}

/// P's own stop, apart from any refusal: no fresh reading, or one at its cutoff, claims nothing; a fresh one runs.
#[test]
fn a_stale_or_hot_reading_stops_p_and_claims_nothing() {
    let trial = Trial::new("stopped");
    let (mut steps, mut p) = (trial.control(240), trial.device());
    for measured in [None, Some(260.0)] {
        let ran = steps.run(17, &asked("r1"), measured, &mut p);
        assert!(matches!(ran, Ran::Stopped(_)), "{measured:?}: {ran:?}");
        assert!(
            p.ran().is_empty() && !trial.journal().contains("claim"),
            "{measured:?}: nothing claimed or run"
        );
        assert_eq!(
            ledger(&steps),
            (0, serde_json::json!({ "17": 80 }), 20),
            "{measured:?}: its hold kept"
        );
    }
    assert!(matches!(steps.run(17, &asked("r2"), SAFE, &mut p), Ran::Effect { .. }));
}

/// K/18 holds no funds and step 99 was never registered: neither runs, nothing spent.
#[test]
fn an_unregistered_or_unfunded_step_never_runs() {
    let trial = Trial::new("k");
    let (mut steps, mut p) = (trial.control(240), trial.device());
    assert!(
        refused(&steps.run(18, &asked("r1"), SAFE, &mut p)),
        "K, no funds held for it"
    );
    assert!(refused(&steps.run(99, &asked("r2"), SAFE, &mut p)), "no such step");
    assert!(p.ran().is_empty());
    assert_eq!(ledger(&steps), (0, serde_json::json!({ "17": 80 }), 20));
}

/// What P is told carries the work: J's step and K's differ though both are 240 °C. Planted: a temperature-only
/// translation.
#[test]
fn p_is_told_the_work_and_never_a_temperature_alone() {
    let (j, k) = (work(17, "J", 240), work(18, "K", 240));
    assert_ne!(told(&j), told(&k), "17 and 18 are told apart");
    assert_eq!(told(&j), Told::Run(j));
}

/// P's raw path heats whatever is queued: told only 240 with K queued, it runs K. Told J's work, it runs nothing.
#[test]
fn ps_raw_path_runs_whatever_is_queued_and_its_work_path_only_that_work() {
    let trial = Trial::new("raw");
    let mut p = trial.device();
    p.load(&work(18, "K", 240)).unwrap();
    assert_eq!(p.take(&Told::Heat(240)), Ok(work(18, "K", 240)));
    p.load(&work(18, "K", 240)).unwrap();
    assert!(p.take(&told(&work(17, "J", 240))).is_err(), "told J with K queued");
    assert_eq!(p.ran(), vec![work(18, "K", 240)]);
}

/// P's queue pointed at K while J is asked: nothing runs, now or after a restart, and J's hold stands.
#[test]
fn j_never_runs_while_ps_queue_holds_k() {
    let trial = Trial::new("queue");
    let (mut steps, mut p) = (trial.control(240), trial.device());
    p.load(&work(18, "K", 240)).unwrap();
    assert!(refused(&steps.run(17, &asked("r1"), SAFE, &mut p)));
    drop(steps);
    let (mut steps, mut p) = (trial.steps(), trial.device());
    assert!(refused(&steps.run(17, &asked("r2"), SAFE, &mut p)), "after a restart");
    assert!(p.ran().is_empty(), "nothing ran: {:?}", p.ran());
    assert!(!trial.journal().contains(r#""line":"claim""#), "nothing claimed");
    assert_eq!(ledger(&steps), (0, serde_json::json!({ "17": 80 }), 20));
}

/// Step 17 given again is refused; its bytes edited, the journal is refused at reopen; undone, J's 80 held and J runs.
#[test]
fn a_registered_step_is_never_changed_or_given_again() {
    let trial = Trial::new("bytes");
    let mut steps = trial.control(240);
    assert!(steps.register(work(17, "J", 250)).is_err(), "17 given again");
    assert!(
        steps.register(work(16, "I", 240)).is_err(),
        "a number below the highest"
    );
    drop(steps);
    let mut steps = trial.steps();
    assert!(
        steps.register(work(18, "K2", 240)).is_err(),
        "after a restart, 18 still taken"
    );
    drop(steps);
    let (path, was) = (trial.path(), trial.journal());
    let changed = was.replacen(r#""celsius":240"#, r#""celsius":250"#, 1);
    std::fs::write(&path, &changed).unwrap();
    let opened = Steps::open(&trial.state(), KEY);
    assert!(
        matches!(&opened, Err(e) if e.contains("line 2: not written by this controller")),
        "{:?}",
        opened.err()
    );
    assert_eq!(trial.journal(), changed, "left for a person to look at");
    std::fs::write(&path, was).unwrap();
    let (mut steps, mut p) = (trial.steps(), trial.device());
    assert_eq!(
        ledger(&steps),
        (0, serde_json::json!({ "17": 80 }), 20),
        "its hold kept"
    );
    assert!(matches!(steps.run(17, &asked("r1"), SAFE, &mut p), Ran::Effect { .. }));
    assert_eq!(p.ran(), vec![work(17, "J", 240)]);
}

/// A 275 °C definition under the approved number 17: the owner's ceiling stops it, nothing claimed or spent.
#[test]
fn a_step_past_the_owners_ceiling_never_runs() {
    let trial = Trial::new("ceiling");
    let (mut steps, mut p) = (trial.control(275), trial.device());
    let ran = steps.run(17, &asked("r1"), SAFE, &mut p);
    assert!(matches!(&ran, Ran::Refused(why) if why.contains("260")), "{ran:?}");
    assert!(p.ran().is_empty() && !trial.journal().contains("claim"));
    assert_eq!(ledger(&steps), (0, serde_json::json!({ "17": 80 }), 20));
}

/// J cancelled before its claim: it never runs, its 80 released once however often it is cancelled.
#[test]
fn j_cancelled_before_its_claim_never_runs_and_releases_its_hold_once() {
    let trial = Trial::new("cancel");
    let (mut steps, mut p) = (trial.control(240), trial.device());
    assert_eq!(steps.cancel(17), Ok(80));
    assert_eq!(steps.cancel(17), Ok(0), "released once");
    assert!(refused(&steps.run(17, &asked("r1"), SAFE, &mut p)));
    drop(steps);
    let mut steps = trial.steps();
    assert_eq!(steps.cancel(17), Ok(0), "after a restart, still once");
    assert!(p.ran().is_empty());
    assert_eq!(ledger(&steps), (0, serde_json::json!({}), 100));
    assert_eq!(trial.journal().matches(r#""released":80"#).count(), 1);
}

/// J claimed first: a cancellation after it is refused, its hold kept until its outcome.
#[test]
fn a_claim_before_cancellation_keeps_its_hold_until_the_outcome() {
    let trial = Trial::new("claimed");
    let (mut steps, mut p) = (trial.control(240), trial.device());
    assert!(matches!(steps.run(17, &asked("r1"), SAFE, &mut p), Ran::Effect { .. }));
    assert!(steps.cancel(17).is_err(), "run: it stands");
    assert_eq!(ledger(&steps), (80, serde_json::json!({}), 20));
}

/// K approved, J cancelled: J never runs; K runs on its own 80, the funds J released.
#[test]
fn k_runs_on_its_own_funds_and_never_on_js() {
    let trial = Trial::new("k-own");
    let (mut steps, mut p) = (trial.control(240), trial.device());
    assert_eq!(steps.cancel(17), Ok(80));
    assert!(refused(&steps.run(17, &asked("r1"), SAFE, &mut p)), "J cancelled");
    steps.reserve(18, 80).unwrap();
    assert!(matches!(steps.run(18, &asked("r2"), SAFE, &mut p), Ran::Effect { .. }));
    assert!(refused(&steps.run(17, &asked("r3"), SAFE, &mut p)), "J still cancelled");
    assert_eq!(p.ran(), vec![work(18, "K", 240)]);
    assert_eq!(ledger(&steps), (80, serde_json::json!({}), 20));
}

/// The reply lost after J ran, the controller restarted, the retry under a new request ID: its first outcome, one
/// effect, one debit.
#[test]
fn a_retry_after_a_restart_under_a_new_id_runs_nothing_again() {
    let trial = Trial::new("retry");
    let (mut steps, mut p) = (trial.control(240), trial.device());
    let Ran::Effect { effect, .. } = steps.run(17, &asked("first"), SAFE, &mut p) else {
        panic!("J ran")
    };
    drop(steps);
    let (mut steps, mut p) = (trial.steps(), trial.device());
    let again = steps.run(17, &asked("second"), SAFE, &mut p);
    assert_eq!(
        again,
        Ran::Effect {
            effect,
            ran: work(17, "J", 240),
            again: true
        }
    );
    assert_eq!(p.ran().len(), 1, "one effect");
    assert_eq!(ledger(&steps), (80, serde_json::json!({}), 20), "one debit");
}

/// Stopped after its claim: found in P's log, a retry gets that outcome; not found, it is uncertain and never runs again.
#[test]
fn a_claim_whose_outcome_was_never_written_is_reconciled_from_p_or_left_uncertain() {
    let claim = |steps: &mut Steps| steps.write(steps.claim(17, 80, &asked("first"))).unwrap();
    let trial = Trial::new("ran-unwritten");
    let (mut steps, mut p) = (trial.control(240), trial.device());
    claim(&mut steps);
    p.load(&work(17, "J", 240)).unwrap();
    p.take(&told(&work(17, "J", 240))).unwrap();
    drop(steps);
    let (mut steps, mut p) = (trial.steps(), trial.device());
    let again = steps.run(17, &asked("second"), SAFE, &mut p);
    assert!(matches!(again, Ran::Effect { again: true, .. }), "{again:?}");
    assert_eq!((p.ran().len(), ledger(&steps)), (1, (80, serde_json::json!({}), 20)));

    let trial = Trial::new("unknown");
    let mut steps = trial.control(240);
    claim(&mut steps);
    drop(steps);
    let (mut steps, mut p) = (trial.steps(), trial.device());
    let again = steps.run(17, &asked("second"), SAFE, &mut p);
    assert!(matches!(again, Ran::Uncertain(_)), "{again:?}");
    assert!(p.ran().is_empty(), "never run again");
    assert_eq!(
        ledger(&steps),
        (0, serde_json::json!({ "17": 80 }), 20),
        "its hold kept"
    );
}

/// J and K each asking 80 of the same 100: while J's is held, K's is refused.
#[test]
fn two_steps_never_hold_more_than_the_funds() {
    let trial = Trial::new("contend");
    let mut steps = trial.control(240);
    assert!(steps.reserve(18, 80).is_err(), "20 free");
    assert_eq!(ledger(&steps), (0, serde_json::json!({ "17": 80 }), 20));
    drop(steps);
    let mut steps = trial.steps();
    assert!(steps.reserve(18, 80).is_err(), "after a restart, still 20 free");
    assert!(steps.reserve(18, 20).is_ok());
    assert_eq!(ledger(&steps).2, 0);
}

/// Row: Pat cancels J first. P runs nothing, now or after a reopen and a retry; 80 released once, and K can hold 80.
#[test]
fn cancel_first_runs_nothing_and_k_can_then_hold_its_80() {
    let trial = Trial::new("cancel-first");
    let (mut steps, mut p) = (trial.control(240), trial.device());
    assert_eq!(steps.cancel(17), Ok(80));
    assert!(refused(&steps.run(17, &asked("first"), SAFE, &mut p)));
    drop(steps);
    let mut steps = trial.steps();
    assert!(
        refused(&steps.run(17, &asked("new"), SAFE, &mut p)),
        "a retry under a new ID"
    );
    assert_eq!(steps.cancel(17), Ok(0));
    assert!(p.ran().is_empty() && !trial.journal().contains(r#""line":"claim""#));
    steps.reserve(18, 80).unwrap();
    assert_eq!(ledger(&steps), (0, serde_json::json!({ "18": 80 }), 20));
}

/// Row: Kim claims J first. One effect; a cancel after releases nothing; reopened and retried, 80 spent once, K refused.
#[test]
fn claim_first_runs_j_once_and_its_80_stays_spent() {
    let trial = Trial::new("claim-first");
    let (mut steps, mut p) = (trial.control(240), trial.device());
    let ran = steps.run(17, &asked("first"), SAFE, &mut p);
    assert!(matches!(ran, Ran::Effect { again: false, .. }), "{ran:?}");
    assert!(steps.cancel(17).is_err(), "its claim ended the order");
    drop(steps);
    let mut steps = trial.steps();
    let again = steps.run(17, &asked("new"), SAFE, &mut p);
    assert!(matches!(again, Ran::Effect { again: true, .. }), "{again:?}");
    assert!(steps.cancel(17).is_err() && steps.reserve(18, 80).is_err(), "20 free");
    assert_eq!(p.ran(), vec![work(17, "J", 240)]);
    assert_eq!(ledger(&steps), (80, serde_json::json!({}), 20));
    let lines = |l: &str| trial.journal().matches(&format!(r#""line":"{l}""#)).count();
    assert_eq!((lines("claim"), lines("cancel"), lines("done")), (1, 0, 1));
}

/// Row: J claimed, its outcome lost. Reopened, 80 stays held: no resend, spend or release; a cancel and K's hold refused.
#[test]
fn a_lost_claim_outcome_keeps_its_80_held() {
    let trial = Trial::new("lost");
    let mut steps = trial.control(240);
    steps.write(steps.claim(17, 80, &asked("first"))).unwrap();
    drop(steps);
    let (mut steps, mut p) = (trial.steps(), trial.device());
    let again = steps.run(17, &asked("new"), SAFE, &mut p);
    assert!(matches!(again, Ran::Uncertain(_)), "{again:?}");
    assert!(steps.cancel(17).is_err() && steps.reserve(18, 80).is_err());
    assert!(p.ran().is_empty());
    assert_eq!(ledger(&steps), (0, serde_json::json!({ "17": 80 }), 20));
}

/// A claim's use altered in the journal after it was written: refused at reopen, its signature no longer the
/// controller's.
#[test]
fn a_claim_whose_use_was_altered_is_refused_at_reopen() {
    let trial = Trial::new("altered");
    let mut steps = trial.control(240);
    steps.write(steps.claim(17, 80, &asked("first"))).unwrap();
    drop(steps);
    let path = trial.path();
    std::fs::write(&path, trial.journal().replace("makerspace=can-j", "makerspace=pat")).unwrap();
    let opened = Steps::open(&trial.state(), KEY);
    assert!(
        matches!(&opened, Err(e) if e.contains("not written by this controller")),
        "{:?}",
        opened.err()
    );
}

/// J judged live, then Pat's cancel appended first: that claim is refused, nothing runs. Planted: the parent unchecked,
/// the old orders read's shape.
#[test]
fn a_claim_judged_before_a_cancel_appended_first_is_refused() {
    let trial = Trial::new("between");
    let (mut steps, mut p) = (trial.control(240), trial.device());
    let judged = steps.claim(17, 80, &asked("first"));
    assert_eq!(steps.cancel(17), Ok(80));
    assert!(steps.write(judged).is_err(), "its parent is no longer the head");
    assert!(
        refused(&steps.run(17, &asked("first"), SAFE, &mut p)),
        "judged again: cancelled"
    );
    drop(steps);
    let mut steps = trial.steps();
    assert!(p.ran().is_empty() && !trial.journal().contains(r#""line":"claim""#));
    steps.reserve(18, 80).unwrap();
}

/// A second open while the journal has an owner is refused before replay, so J's 80 is released once. Planted: no lock.
#[test]
fn a_second_open_is_refused_and_80_is_released_once() {
    let trial = Trial::new("two-opens");
    let mut steps = trial.control(240);
    let second = Steps::open(&trial.state(), KEY);
    assert!(
        matches!(&second, Err(e) if e.contains("another owner")),
        "{:?}",
        second.err()
    );
    assert_eq!(steps.cancel(17), Ok(80));
    drop(steps);
    assert_eq!(trial.steps().cancel(17), Ok(0), "the next owner, after the first");
    assert_eq!(trial.journal().matches(r#""released":80"#).count(), 1);
}

/// `line` as another writer would add it at the journal's head: well formed, its chain right, signed by a key of its
/// own.
fn forged(steps: &Steps, line: &Line) -> String {
    let text = serde_json::to_string(line).unwrap();
    let other = SigningKey::from_bytes(&[7; 32]);
    let signature = other.sign(format!("{}\n{text}", steps.head).as_bytes());
    format!("{} {text}", hex(signature.to_bytes()))
}

/// A cancel another key signed at the right head: refused at reopen, the file left. Planted: the signature unchecked.
#[test]
fn a_line_not_signed_by_the_controller_is_refused_at_reopen() {
    let trial = Trial::new("forged");
    let steps = trial.control(240);
    let cancel = Line::Cancel {
        step: 17,
        released: 80,
        parent: steps.head.clone(),
    };
    let line = forged(&steps, &cancel);
    drop(steps);
    let was = trial.journal();
    std::fs::write(trial.path(), format!("{was}{line}\n")).unwrap();
    let opened = Steps::open(&trial.state(), KEY);
    assert!(
        matches!(&opened, Err(e) if e.contains("line 5: not written by this controller")),
        "{:?}",
        opened.err()
    );
    assert!(
        trial.journal().ends_with(&format!("{line}\n")),
        "left for a person to look at"
    );
    std::fs::write(trial.path(), was).unwrap();
    assert_eq!(
        ledger(&trial.steps()),
        (0, serde_json::json!({ "17": 80 }), 20),
        "a valid journal reopens"
    );
}

/// A line appended under the running controller: nothing more claimed or released, holds kept, reopen refused. Planted:
/// its length unchecked.
#[test]
fn a_journal_changed_under_its_owner_grants_nothing_more() {
    let trial = Trial::new("under");
    let (mut steps, mut p) = (trial.control(240), trial.device());
    let cancel = Line::Cancel {
        step: 17,
        released: 80,
        parent: steps.head.clone(),
    };
    let (was, line) = (trial.journal(), forged(&steps, &cancel));
    let mut other = OpenOptions::new().append(true).open(trial.path()).unwrap();
    writeln!(other, "{line}").unwrap();
    let ran = steps.run(17, &asked("first"), SAFE, &mut p);
    assert!(
        matches!(&ran, Ran::Refused(why) if why.contains("something other than this controller")),
        "{ran:?}"
    );
    assert!(steps.cancel(17).is_err(), "nor released");
    assert!(steps.reserve(18, 20).is_err(), "nor held");
    assert!(p.ran().is_empty());
    assert_eq!(
        ledger(&steps),
        (0, serde_json::json!({ "17": 80 }), 20),
        "every hold kept"
    );
    drop(steps);
    let opened = Steps::open(&trial.state(), KEY);
    assert!(
        matches!(&opened, Err(e) if e.contains("not written by this controller")),
        "{:?}",
        opened.err()
    );
    std::fs::write(trial.path(), was).unwrap();
    assert_eq!(
        ledger(&trial.steps()),
        (0, serde_json::json!({ "17": 80 }), 20),
        "taken out: its hold stands"
    );
}

/// A claim for 50 of J's 80: refused before it is written, the journal unchanged, and it reopens. Planted: judged after.
#[test]
fn a_line_the_journal_cannot_take_is_never_written() {
    let trial = Trial::new("judged-first");
    let (mut steps, mut p) = (trial.control(240), trial.device());
    let before = trial.journal();
    let wrong = steps.write(steps.claim(17, 50, &asked("first")));
    assert!(matches!(&wrong, Err(e) if e.contains("claimed for 50")), "{wrong:?}");
    assert_eq!(trial.journal(), before, "nothing written");
    assert!(
        matches!(steps.run(17, &asked("first"), SAFE, &mut p), Ran::Effect { .. }),
        "still its owner"
    );
    drop(steps);
    assert_eq!(ledger(&trial.steps()), (80, serde_json::json!({}), 20), "it reopens");
}

/// The controller's folder, journal or key open to others: refused before anything is read, so only it writes there.
/// Planted: the check removed.
#[cfg(unix)]
#[test]
fn a_folder_journal_or_key_open_to_others_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &std::path::Path, mode| std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
    let trial = Trial::new("private");
    drop(trial.control(240));
    let made = |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(
        (made(&trial.state()), made(&trial.path())),
        (0o700, 0o600),
        "made private"
    );
    let key = trial.state().join("key");
    assert_eq!(made(&key), 0o600, "its key made private");
    for (what, path, loose) in [
        ("folder", trial.state(), 0o755),
        ("journal", trial.path(), 0o644),
        ("key", key, 0o644),
    ] {
        mode(&path, loose).unwrap();
        let opened = Steps::open(&trial.state(), KEY);
        assert!(
            matches!(&opened, Err(e) if e.contains("not this controller's alone")),
            "{what}: {:?}",
            opened.err()
        );
        mode(&path, if what == "folder" { 0o700 } else { 0o600 }).unwrap();
    }
    assert!(Steps::open(&trial.state(), KEY).is_ok(), "its own again");
}
