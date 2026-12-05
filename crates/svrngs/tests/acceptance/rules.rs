//! Keep: rules, its person first (catalog §2.2): what a kept program may
//! use of its computer, read back from what the OS's own tool says of its
//! job. Linux's: a computer that can't bound a job's cores and memory (no
//! controllers handed to its manager) never runs these.

use serde_json::{json, Value};

use crate::computer::{Computer, Job, World};
use crate::keep::{kept, row, words};

/// Ana's computer, where it can bound a job; or none, said never-ran.
/// A Mac bounds no program's cores or memory, so each scenario using this
/// is ignored off Linux by its own attribute.
async fn bounding(world: &World, scenario: &str) -> Option<Computer> {
    let at = world.computer("ana").await?;
    match at.cannot_bound() {
        None => Some(at),
        Some(why) => {
            crate::unjudged::never_ran(&format!("{scenario}: {why}"));
            None
        }
    }
}

/// The home page's Save rules on `name`'s row (running-here.js `Rules`).
async fn save_rules(at: &Computer, name: &str, rules: Value) -> (u16, Value) {
    at.home_page("POST", "/run/rules", Some(json!([name, rules])))
        .await
}

fn said<'a>(job: &'a Job, key: &str) -> &'a str {
    job.said.get(key).map(String::as_str).unwrap_or_default()
}

/// K-RULE-01 — with nothing set, a kept program steps back for its person:
/// its job is in a slice weighed at 1 for CPU and IO, first to go when
/// memory runs short.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "a Linux claim: a Mac's launchd bounds no program's cores or memory (svrngs-keeper rules.rs `Under::Agent`); a Mac's is K-RULE-09"
)]
async fn k_rule_01_with_nothing_set_it_steps_back() {
    let world = World::new("k_rule_01");
    let Some(ana) = bounding(&world, "k_rule_01").await else {
        return;
    };
    let job = kept(&ana, "pad", ana.port()).await;
    assert_eq!(said(&job, "Slice"), "kept.slice", "{job:?}");
    assert_eq!(
        (said(&job, "OOMScoreAdjust"), said(&job, "OOMPolicy")),
        ("1000", "kill"),
        "{job:?}"
    );
    let slice = ana.job(said(&job, "Slice"));
    assert_eq!(
        (said(&slice, "CPUWeight"), said(&slice, "IOWeight")),
        ("1", "1"),
        "{slice:?}"
    );
}

/// K-RULE-02 — cores and memory reach a running program with no restart,
/// from the page and from `svrngs rules`: its job's quota and memory
/// bound, no swap, the same run; the answer says it took them as it runs.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "a Linux claim: a Mac's launchd bounds no program's cores or memory (svrngs-keeper rules.rs `Under::Agent`); a Mac's is K-RULE-09"
)]
async fn k_rule_02_cores_and_memory_reach_it_as_it_runs() {
    let world = World::new("k_rule_02");
    let Some(ana) = bounding(&world, "k_rule_02").await else {
        return;
    };
    let port = ana.port();
    let was = kept(&ana, "pad", port).await;
    let (status, answer) = save_rules(&ana, "pad", json!({ "cores": "0.5", "memory": "2G" })).await;
    assert_eq!(
        (status, answer),
        (
            200,
            json!("pad was not restarted: it took them as it runs.")
        )
    );
    let now = ana.job(&was.name);
    assert_eq!(said(&now, "CPUQuotaPerSecUSec"), "500ms", "{now:?}");
    assert_eq!(
        (said(&now, "MemoryMax"), said(&now, "MemorySwapMax")),
        ("2147483648", "0"),
        "{now:?}"
    );
    assert_eq!(
        now.run, was.run,
        "a restart for rules a running program takes"
    );
    let text = row(&ana, "pad").await["text"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        text.contains("At most 0.5 cores.") && text.contains("of memory."),
        "{text}"
    );
    let typed = ana
        .svrngs(&["rules", "pad", "--cores", "1", "--memory", "1G"])
        .await;
    assert_eq!(typed.code, 0, "{typed:?}");
    let now = ana.job(&was.name);
    assert_eq!(
        (said(&now, "CPUQuotaPerSecUSec"), said(&now, "MemoryMax")),
        ("1s", "1073741824"),
        "{now:?}"
    );
    assert_eq!(
        now.run, was.run,
        "a restart for rules a running program takes"
    );
}

/// K-RULE-06 — the same rules again change nothing: its job's file and run
/// as they were, and the answer says nothing changed.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "a Linux claim: a Mac's launchd bounds no program's cores or memory (svrngs-keeper rules.rs `Under::Agent`); a Mac's is K-RULE-09"
)]
async fn k_rule_06_the_same_rules_again_change_nothing() {
    let world = World::new("k_rule_06");
    let Some(ana) = bounding(&world, "k_rule_06").await else {
        return;
    };
    let was = kept(&ana, "pad", ana.port()).await;
    let rules = json!({ "cores": "0.5" });
    assert_eq!(save_rules(&ana, "pad", rules.clone()).await.0, 200);
    let file = std::fs::read_to_string(said(&ana.job(&was.name), "FragmentPath")).unwrap();
    let (status, answer) = save_rules(&ana, "pad", rules).await;
    let same = json!("These were the rules for pad already. Nothing was changed or restarted.");
    assert_eq!((status, answer), (200, same));
    let now = ana.job(&was.name);
    assert_eq!(
        std::fs::read_to_string(said(&now, "FragmentPath")).unwrap(),
        file,
        "its file changed"
    );
    assert_eq!(now.run, was.run);
}

/// K-RULE-12 — a refused rule change leaves everything as it was: a size
/// that is none, and no cores, each refused in words, its job's bounds and
/// run unchanged.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "a Linux claim: a Mac's launchd bounds no program's cores or memory (svrngs-keeper rules.rs `Under::Agent`); a Mac's is K-RULE-09"
)]
async fn k_rule_12_a_refused_rule_changes_nothing() {
    let world = World::new("k_rule_12");
    let Some(ana) = bounding(&world, "k_rule_12").await else {
        return;
    };
    let was = kept(&ana, "pad", ana.port()).await;
    let bounds =
        |job: &Job| [said(job, "CPUQuotaPerSecUSec"), said(job, "MemoryMax")].map(String::from);
    for rules in [json!({ "memory": "lots" }), json!({ "cores": "0" })] {
        let (status, why) = save_rules(&ana, "pad", rules.clone()).await;
        assert!(!(200..300).contains(&status), "{rules}: {why}");
        assert!(!words(&why).is_empty(), "{rules}: refused in no words");
        let now = ana.job(&was.name);
        assert_eq!(
            (bounds(&now), &now.run),
            (bounds(&was), &was.run),
            "{rules} changed pad"
        );
    }
}
