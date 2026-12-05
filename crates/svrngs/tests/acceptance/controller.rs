//! The controller (svrngs-node keep.rs), with no layer above it yet: a
//! test's own intent drives its loop over a real computer's manager, and
//! the computer is read only by its person's own tools. Not a scenario of
//! the catalog: what Keep and Give will stand on once they are layers.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use svrngs_node::keep::control::{Control, Report};
use svrngs_node::keep::systemd::Systemd;
use svrngs_node::keep::{
    Boot, Card, Intent, Name, Native, Origin, Program, Rules, Source, Status, Want,
};

use crate::computer::{fetch, repo, until, Os, Unready};

/// `standin.py` kept under `name`, answering on `port`, as its person asks.
fn standin(name: &Name, port: u16, want: Want) -> Intent {
    let script = repo().join("crates/svrngs/tests/acceptance/standin.py");
    let card = format!(
        "x-svrngs:\n  title: {name}\n  about: A stand-in\n  door: {{ port: {port}, protocol: http }}\n  state: []\n  native: {{ command: [/usr/bin/python3, '{script}', '{port}'], folder: /tmp }}\n",
        name = name.as_str(),
        script = script.display(),
    );
    let program = Program {
        source: Source::Native(Native::of(Card::parse(&card).unwrap()).unwrap()),
        rules: Rules::default(),
        boot: Boot::AtLogin,
        want,
        origin: Origin("the acceptance suite".into()),
    };
    BTreeMap::from([(name.clone(), program)])
}

/// The loop's report once a round has followed `intent`: the loop takes
/// its messages in order, so the report is read after that round.
fn after(control: &Control, intent: &Intent) -> Report {
    intend(control, intent);
    control.report().expect("the loop answers")
}

/// Each program of `intent` asked of the loop as a layer asks it.
fn intend(control: &Control, intent: &Intent) {
    for (name, program) in intent.clone() {
        let edit = Box::new(move |_: Option<&_>| Ok(Some(program)));
        control.change(&name, edit).expect("the intent is saved");
    }
}

/// Kept by the loop, a program runs in its own unit in the slice its
/// person comes first by and answers; stopped by its person, it stops, is
/// no longer started at login, and stays so however often the loop plans.
#[tokio::test(flavor = "multi_thread")]
async fn the_loop_keeps_a_program_and_never_undoes_its_person_s_stop() {
    // Every decision the loop makes, said with the test's output.
    let _ = tracing_subscriber::fmt()
        .with_env_filter("keep=debug")
        .with_test_writer()
        .try_init();
    let dir = repo().join("target/acceptance/controller");
    let _ = std::fs::remove_dir_all(&dir);
    let home = dir.join("ana");
    std::fs::create_dir_all(&home).unwrap();
    let linux = match crate::linux::Linux::boot("controller", &home, &dir) {
        Ok(linux) => linux,
        Err(Unready::NeverRan(why)) => {
            return crate::unjudged::never_ran(&format!("controller: {why}"))
        }
        Err(Unready::CouldNotJudge(why)) => {
            return crate::unjudged::unjudged(&format!("controller: {why}"))
        }
    };
    let env = linux
        .env()
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect();
    let os = Arc::new(Systemd::at(&home.join(".config"), env));
    // A tick past any wait here: every round below is one a message made.
    let control = Control::start(os, &home.join("keep"), Duration::from_secs(3600)).unwrap();
    let name = Name::new("standin").unwrap();
    // Below the blocks the scenarios' computers take (computer.rs `PORTS`).
    let port = 20990;

    let running = standin(&name, port, Want::Running { starts: 1 });
    intend(&control, &running);
    let job = until("the stand-in answers from a unit of its own", || {
        let listeners = linux.listeners(port);
        async move {
            fetch(port).await?;
            listeners.into_iter().find_map(|l| l.job)
        }
    })
    .await;
    assert_eq!(job, "svrngs-keeper-standin.service");
    let kept = linux.job(&job);
    assert!(kept.running && kept.at_login, "{kept:?}");
    assert_eq!(
        kept.said.get("Slice").map(String::as_str),
        Some("kept.slice"),
        "{kept:?}"
    );
    let report = until("the loop says it runs", || {
        let report = after(&control, &running);
        let runs = report.programs.get(&name) == Some(&Status::Running);
        async move { runs.then_some(report) }
    })
    .await;
    assert!(
        report.failed.is_empty() && report.unread.is_none(),
        "{report:?}"
    );

    let stopped = standin(&name, port, Want::Stopped);
    intend(&control, &stopped);
    until("the stand-in stops", || {
        let job = linux.job(&job);
        async move { (!job.running && !job.at_login && fetch(port).await.is_none()).then_some(()) }
    })
    .await;
    for _ in 0..3 {
        let report = after(&control, &stopped);
        assert_eq!(
            report.programs.get(&name),
            Some(&Status::Stopped),
            "{report:?}"
        );
        let job = linux.job(&job);
        assert!(
            !job.running && !job.at_login,
            "its person's stop stands: {job:?}"
        );
    }
}
