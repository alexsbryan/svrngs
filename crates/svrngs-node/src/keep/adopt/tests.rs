// SPDX-License-Identifier: AGPL-3.0-or-later
//! What Keeper kept, adopted over the model manager: running stays running, stopped stays stopped, edited is left,
//! images move once, lends too. Planted.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::keep::{plan, status, Effect, Kind, Status, Waits};
use svrngs_keeper::keep::model::{images_card, name, native_card, starts, Held, Model, RUN};

fn mine() -> Origin {
    Origin("mine".into())
}

/// `card` as Keeper kept it, with nothing set, its unit sealed as `seals`.
fn kept(card: Card, seals: Vec<String>) -> Kept {
    let program = program(card, Rules::default(), Boot::AtLogin, &mine()).unwrap();
    Kept { program, seals }
}

/// A native program Keeper kept, its unit as Keeper wrote it, sealed, held
/// by the model running (`run`) or stopped, enabled at login or not.
fn kept_native(os: &mut Model, run: Option<u32>, enabled: bool, file: Option<&str>) -> Kept {
    let card = native_card("/usr/bin/python3, standin.py");
    let host = os.observe(&Intent::new(), &BTreeMap::new()).host;
    let text = render::text(&name("a"), &kept(card.clone(), vec![]).program, &host);
    (os.slice, os.slice_read) = (Some(render::SLICE.into()), true);
    let file = file.map_or(text.clone(), str::to_owned);
    os.programs.insert(
        name("a"),
        Held {
            file: Some(file.clone()),
            read: Some(file),
            enabled,
            run,
            ..Held::default()
        },
    );
    kept(card, vec![hash(&text)])
}

/// `kept` adopted as `a` over what the model says now.
fn adopt(os: &Model, kept: Kept) -> Adopted {
    let asked = Intent::from([(name("a"), kept.program.clone())]);
    let observed = os.observe(&asked, &BTreeMap::new());
    let seen = &observed.programs[&name("a")];
    adopted(&name("a"), kept, seen, &observed.host)
}

#[test]
fn a_program_keeper_kept_is_taken_on_as_it_runs_or_stays_stopped() {
    let mut os = Model::systemd();
    let kept = kept_native(&mut os, Some(7), true, None);
    let a = adopt(&os, kept);
    assert_eq!(a.program.want, RUN);
    assert!(!a.retire);
    let intent = Intent::from([(name("a"), a.program)]);
    let mut applied = BTreeMap::from([(name("a"), a.applied.expect("its unit is now ours"))]);
    assert_eq!(
        plan(&intent, &os.observe(&intent, &applied), &applied),
        vec![],
        "nothing to do: it runs as written"
    );
    os.settle(&intent, &mut applied, 2);
    assert_eq!(os.programs[&name("a")].run, Some(7), "the same run");

    let mut os = Model::systemd();
    let kept = kept_native(&mut os, None, false, None);
    let a = adopt(&os, kept);
    assert_eq!(a.program.want, Want::Stopped, "as its person left it");
    let intent = Intent::from([(name("a"), a.program)]);
    let mut applied = BTreeMap::from([(name("a"), a.applied.unwrap())]);
    os.settle(&intent, &mut applied, 2);
    assert_eq!(starts(&os.done), 0, "nothing started: {:?}", os.done);
}

#[test]
fn a_unit_another_hand_changed_is_adopted_and_left_as_it_stands() {
    let mut os = Model::systemd();
    let kept = kept_native(
        &mut os,
        Some(3),
        true,
        Some("[Service]\nExecStart=/bin/mine\n"),
    );
    let a = adopt(&os, kept);
    let intent = Intent::from([(name("a"), a.program)]);
    let mut applied = BTreeMap::from([(name("a"), a.applied.unwrap())]);
    let observed = os.observe(&intent, &applied);
    assert_eq!(
        status(&intent, &observed, &applied)[&name("a")],
        Status::Waits(Waits::Edited)
    );
    os.settle(&intent, &mut applied, 2);
    assert!(os.done.is_empty(), "nothing done to it: {:?}", os.done);
    assert_eq!(
        os.programs[&name("a")].file.as_deref(),
        Some("[Service]\nExecStart=/bin/mine\n")
    );
}

#[test]
fn a_program_of_images_moves_to_this_controller_s_unit_once() {
    let mut os = Model::systemd();
    let keepers = "[Service]\nExecStart=/home/a/bin/svrngs-keeper serve-card a\n";
    os.programs.insert(
        name("a"),
        Held {
            file: Some(keepers.into()),
            read: Some(keepers.into()),
            enabled: true,
            run: Some(5),
            image: true,
            ..Held::default()
        },
    );
    let a = adopt(&os, kept(images_card(), vec![hash(keepers)]));
    assert!(a.retire, "Keeper's own unit, sealed: retired");
    assert_eq!((a.program.want, a.applied.clone()), (RUN, None));
    // Retired: stopped, and its file gone (systemd.rs `retire`).
    os.programs.remove(&name("a"));
    os.programs.entry(name("a")).or_default().image = true;
    let intent = Intent::from([(name("a"), a.program)]);
    let mut applied = BTreeMap::new();
    os.settle(&intent, &mut applied, 3);
    assert_eq!(starts(&os.done), 1, "started once: {:?}", os.done);
    assert!(os.done.iter().any(|e| matches!(
        e,
        Effect::Render {
            kind: Kind::Container,
            ..
        }
    )));

    let mut os = Model::systemd();
    os.programs.insert(
        name("a"),
        Held {
            file: Some(keepers.into()),
            read: Some(keepers.into()),
            ..Held::default()
        },
    );
    assert!(
        !adopt(&os, kept(images_card(), vec![])).retire,
        "a unit not Keeper's is never stopped"
    );
}

/// The model as an [`Os`] for the edge, which only reads it: and how
/// many units it was told to retire.
struct Asked {
    os: Model,
    retired: AtomicUsize,
}

impl Os for Asked {
    fn observe(
        &self,
        intent: &Intent,
        _: &BTreeSet<Name>,
    ) -> Result<super::super::Observed, String> {
        Ok(self.os.observe(intent, &BTreeMap::new()))
    }

    fn apply(&self, effect: &Effect) -> Result<(), String> {
        Err(format!("adoption does nothing to a program: {effect:?}"))
    }

    fn retire(&self, _: &Name) -> Result<(), String> {
        self.retired.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

#[test]
fn keeper_s_files_are_adopted_once_and_then_gone() {
    let home = tempfile::tempdir().unwrap();
    let places = Places::of(home.path(), None, None);
    let mut model = Model::systemd();
    let kept = kept_native(&mut model, Some(2), true, None);
    let at = places.card_dir(&name("a"));
    std::fs::create_dir_all(&at).unwrap();
    std::fs::write(
        places.card_path(&name("a")),
        native_card("/usr/bin/python3, standin.py").text,
    )
    .unwrap();
    std::fs::write(at.join(kept::SEAL), format!("{}\n", kept.seals[0])).unwrap();
    std::fs::write(places.rules_path(&name("a")), "{\"cores\":2}").unwrap();
    let os = Asked {
        os: model,
        retired: AtomicUsize::new(0),
    };
    let dir = home.path().join("keep");
    keepers(&os, &places, &dir, Boot::AtLogin, &mine());
    let (intent, unread) = intent::load(&dir.join("intent")).unwrap();
    assert!(unread.is_empty());
    let program = &intent[&name("a")];
    assert_eq!((program.want, program.origin.clone()), (RUN, mine()));
    assert!(program.rules.cores.is_some(), "its rules carried");
    assert!(
        dir.join("applied/a.json").is_file(),
        "its unit recorded as this controller's"
    );
    assert!(!places.card_path(&name("a")).exists(), "Keeper's card gone");
    assert!(!places.rules_path(&name("a")).exists());
    assert_eq!(
        os.retired.load(Ordering::Relaxed),
        0,
        "a native unit is never retired"
    );

    // Its person removes it; a second start adopts nothing again.
    intent::forget(&dir.join("intent"), &name("a")).unwrap();
    keepers(&os, &places, &dir, Boot::AtLogin, &mine());
    assert!(intent::load(&dir.join("intent")).unwrap().0.is_empty());
}

#[test]
fn a_program_keeper_left_failed_stays_failed_until_its_person_starts_it() {
    let mut os = Model::systemd();
    let native = kept_native(&mut os, None, true, None);
    os.programs.get_mut(&name("a")).unwrap().failed = true;
    let a = adopt(&os, native);
    let intent = Intent::from([(name("a"), a.program)]);
    let mut applied = BTreeMap::from([(name("a"), a.applied.unwrap())]);
    os.settle(&intent, &mut applied, 2);
    assert_eq!(starts(&os.done), 0, "not started: {:?}", os.done);
    let observed = os.observe(&intent, &applied);
    assert!(matches!(
        status(&intent, &observed, &applied)[&name("a")],
        Status::Ended(Some(_))
    ));
    assert!(os.programs[&name("a")].enabled, "still at login");
    // Its person's Start (mine.rs `act`) starts it.
    let start = Want::Running { starts: 2 };
    let intent = Intent::from([(
        name("a"),
        Program {
            want: start,
            ..intent[&name("a")].clone()
        },
    )]);
    os.settle(&intent, &mut applied, 3);
    assert_eq!(starts(&os.done), 1, "started at Start: {:?}", os.done);

    // One of images: Keeper's unit retired, this controller's written, and
    // nothing started.
    let mut os = Model::systemd();
    let keepers = "[Service]\nExecStart=/home/a/bin/svrngs-keeper serve-card a\n";
    let held = Held {
        file: Some(keepers.into()),
        read: Some(keepers.into()),
        enabled: true,
        failed: true,
        image: true,
        ..Held::default()
    };
    os.programs.insert(name("a"), held);
    let a = adopt(&os, kept(images_card(), vec![hash(keepers)]));
    assert!(a.retire);
    os.programs.remove(&name("a"));
    os.programs.entry(name("a")).or_default().image = true;
    let intent = Intent::from([(name("a"), a.program)]);
    let mut applied = a.applied.map(|a| (name("a"), a)).into_iter().collect();
    os.settle(&intent, &mut applied, 3);
    assert_eq!(starts(&os.done), 0, "not started: {:?}", os.done);
}

#[test]
fn a_program_its_person_ran_by_hand_still_starts_only_when_they_start_it() {
    let mut os = Model::systemd();
    let kept = kept_native(&mut os, Some(4), false, None);
    let a = adopt(&os, kept);
    let intent = Intent::from([(name("a"), a.program)]);
    let mut applied = BTreeMap::from([(name("a"), a.applied.unwrap())]);
    os.settle(&intent, &mut applied, 2);
    let held = &os.programs[&name("a")];
    assert_eq!((held.run, held.enabled), (Some(4), false), "{:?}", os.done);
    assert!(os.done.is_empty(), "nothing done to it: {:?}", os.done);
}

/// **A lend approved to a program Keeper kept is granted the job svrngs runs it as after the move, and no other lend is
/// touched**.
#[test]
fn a_lend_approved_to_keeper_s_program_is_granted_the_job_svrngs_runs_it_as() {
    use crate::job::{Keep, Now, Scope};
    let dir = tempfile::tempdir().unwrap();
    let unit = crate::job::kept_as(&name("pad"));
    let keep = |unit: &str, files: &str| Keep {
        unit: unit.into(),
        files: files.into(),
    };
    let lend = |kind: &str, port: u16, grant: Option<Keep>| {
        let mut lend = crate::lend::Lend::carried(kind, "house").unwrap();
        lend.source = crate::lend::Source::Port(std::num::NonZeroU16::new(port).unwrap());
        lend.terms.keep = grant;
        crate::lend::declare(dir.path(), &lend, None).unwrap();
        lend.name
    };
    let pad = lend("pad", 9001, Some(keep(&unit, "keeper's")));
    let tv = lend("tv", 9002, Some(keep("tv.service", "keeper's")));
    let radio = lend("radio", 9003, None);
    let grant = |n| {
        crate::lend::read(dir.path(), n)
            .unwrap()
            .unwrap()
            .terms
            .keep
    };
    let now = Now {
        keep: keep(&unit, "svrngs's"),
        whole: "svrngs's".into(),
        scope: Scope::Cgroups([4].into()),
    };
    assert!(!now.grants(&grant(&pad).unwrap()), "held before the move");

    carried(dir.path(), &now.keep);
    assert_eq!(grant(&pad), Some(now.keep.clone()));
    assert!(now.grants(&grant(&pad).unwrap()), "renewed after it");
    assert_eq!(grant(&tv), Some(keep("tv.service", "keeper's")));
    assert_eq!(grant(&radio), None);
    let written = |n: &crate::lend::LendName| {
        let n = n.to_string();
        let events = crate::events::read(dir.path());
        let of = |e: &&serde_json::Value| e["event"] == "lend-written" && e["lend"] == n.as_str();
        events.iter().filter(of).count()
    };
    assert_eq!(
        (written(&pad), written(&tv)),
        (2, 1),
        "declared, then carried"
    );

    carried(dir.path(), &now.keep);
    assert_eq!(written(&pad), 2, "carried once");
}

/// **A lend following the program it is named for is granted the job svrngs runs it as after the move**; one
/// following nothing, or held, is left alone.
#[test]
fn a_lend_following_keeper_s_program_by_its_name_is_granted_the_job_svrngs_runs_it_as() {
    use crate::job::Keep;
    use crate::lend::{Follows, Lend, LendName};
    let dir = tempfile::tempdir().unwrap();
    let now = Keep {
        unit: crate::job::kept_as(&name("pad")),
        files: "svrngs's".into(),
    };
    let program = Follows::Program {
        account: 1000,
        path: "/usr/libexec/podman/rootlessport".into(),
        command: "args".into(),
    };
    let lend = |follows: Option<Follows>, held: bool| {
        let mut lend = Lend::carried("pad", "house").unwrap();
        lend.name = LendName::parse("pad").unwrap();
        lend.source = crate::lend::Source::Port(std::num::NonZeroU16::new(9001).unwrap());
        lend.terms.follows = follows;
        let approved = r#"{"sockets":[1],"at":"127.0.0.1"}"#;
        let mut approved: eudoxia_community::binding::Approved =
            serde_json::from_str(approved).unwrap();
        approved.held = held;
        lend.terms.approved = Some(approved);
        crate::lend::declare(dir.path(), &lend, None).unwrap();
    };
    let grant = || {
        let pad = crate::lend::read(dir.path(), &LendName::parse("pad").unwrap());
        pad.unwrap().unwrap().terms.keep
    };
    for (follows, held) in [
        (Some(Follows::Nothing), false),
        (Some(program.clone()), true),
        (None, false),
    ] {
        lend(follows.clone(), held);
        carried(dir.path(), &now);
        assert_eq!(grant(), None, "{follows:?}, held {held}");
    }
    lend(Some(program), false);
    carried(dir.path(), &now);
    assert_eq!(grant(), Some(now));
}
