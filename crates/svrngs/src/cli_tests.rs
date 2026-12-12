// SPDX-License-Identifier: AGPL-3.0-or-later
use super::{up, Started};

#[tokio::test]
async fn a_queued_sign_in_task_can_answer_after_the_first_probe() {
    let root = tempfile::tempdir().unwrap();
    let mut probes = [None, Some("running")].into_iter();
    let answer = up(root.path(), Started::Scheduled, async || {
        probes.next().flatten()
    })
    .await
    .expect("a queued task can answer even if it has not yet taken the data lock");
    assert_eq!(answer, "running");
}

/// **An ask of launchd or systemd that never returns is refused at its ceiling, saying how to see why**, never an
/// endless wait (seen 2026-12-05).
#[cfg(unix)]
#[tokio::test]
async fn an_ask_that_does_not_return_is_refused_at_its_ceiling() {
    use super::{ask, Refusal, Refused};
    use std::time::Duration;
    let refused = ask("/bin/sleep", &["5"], Duration::from_millis(300)).await;
    let Err(Refusal::Refused(said @ Refused::Unreturned(..))) = refused else {
        panic!("not refused at the ceiling: {refused:?}");
    };
    let said = said.to_string();
    let words = "svrngs asked what keeps it running at login to start it, by `/bin/sleep 5`, which had not returned after 0 seconds, so svrngs stopped waiting. ";
    assert!(said.starts_with(words), "{said}");
    assert!(
        said.ends_with("and then `svrngs open` starts svrngs."),
        "{said}"
    );
    let short = Duration::from_secs(5);
    assert!(matches!(ask("true", &[], short).await, Ok(true)));
    assert!(matches!(ask("false", &[], short).await, Ok(false)));
}

/// **A device share that couldn't check whether the device lets in anyone says so and why**, never silence that reads
/// as "it doesn't".
#[test]
fn a_device_share_that_could_not_check_anyone_says_so() {
    use svrngs_node::device::{Admits, Asked, Device, DeviceAlpn, Shared, Ticket};
    let id = svrngs_node::iroh::SecretKey::from_bytes(&[7; 32]).public();
    let ticket = Ticket(svrngs_node::iroh::EndpointAddr::from_parts(id, []));
    let name = svrngs_node::lend::LendName::parse("lamp").unwrap();
    let asked = Asked {
        device: Device {
            ticket,
            alpn: DeviceAlpn::try_from("demo/lamp/0".to_string()).unwrap(),
        },
        kind: svrngs_node::lend::Program::parse("lamp").unwrap(),
        name: name.clone(),
        groups: Vec::new(),
        pair: None,
    };
    let shared = Shared {
        name,
        port: std::num::NonZeroU16::new(8080).unwrap(),
        key: "k".into(),
        this_computer: Admits::Lets,
        anyone: Err("no socket".into()),
    };
    let said = super::device_said(&shared, &asked, vec!["house".into()]);
    assert!(
        said.contains("couldn't check whether this device lets in anyone who has its ticket (no socket). It is lent all the same"),
        "{said}"
    );
}
