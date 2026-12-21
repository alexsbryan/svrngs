// SPDX-License-Identifier: AGPL-3.0-or-later
//! An app's database's refusals, as its page reads them ([`super::told`]).

use super::*;

/// `full` is `room`, 507, never 503, which Magnets reads as no computer answering (apps/magnets/index.js `why`).
/// Planted: `room` at 503.
#[tokio::test]
async fn a_full_database_is_room_at_507_never_503() {
    let said = refused(&Refused::Full(64 << 20));
    assert_eq!(said.status().as_u16(), 507);
    assert_eq!(said.headers()["x-svrngs-refused"], "room");
    let body = axum::body::to_bytes(said.into_body(), usize::MAX)
        .await
        .unwrap();
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        (&body["kind"], &body["refused"]),
        (&"room".into(), &"full".into())
    );
    assert_eq!(
        body["words"], body["error"],
        "Magnets and Saturday read `words`, else `error`"
    );
}

/// A subscription past the most says why it ended, in a last `event: ended`, only to a reader that asks. Planted: the
/// event said to every reader.
#[tokio::test]
async fn a_subscription_past_the_most_says_it_ended_only_to_a_reader_that_asks() {
    use http_body_util::BodyExt;
    let dir = tempfile::tempdir().unwrap();
    let states = svrngs_db::States::new(dir.path(), svrngs_core::SigningKey::from_bytes(&[1; 32]));
    let schema = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL);\n";
    let db = states.open("g", "board", Some(schema));
    let db = db.unwrap_or_else(|r| panic!("refused {r:?}: {r}"));
    let asker: Asker = ("g".into(), "board".into(), "ana".into());
    for asks in [true, false] {
        let (opening, newer) = watch::channel(BTreeMap::from([(asker.clone(), 1)]));
        let q = ("SELECT id FROM cards".to_string(), asks);
        let said = subscribed(db.clone(), q, (false, || true), (newer, asker.clone(), 1)).await;
        let mut body = said.into_body();
        let first = body.frame().await.unwrap().unwrap().into_data().unwrap();
        assert_eq!(first, "data: {\"more\":false,\"rows\":[]}\n\n");
        // The person opens their ninth while the first is open.
        opening.send_modify(|o| _ = o.insert(asker.clone(), 1 + SUBSCRIPTIONS_MOST));
        let last = tokio::time::timeout(std::time::Duration::from_secs(10), body.collect()).await;
        let last = String::from_utf8(last.unwrap().unwrap().to_bytes().to_vec()).unwrap();
        if !asks {
            assert_eq!(
                last, "",
                "a reader that didn't ask is told nothing, as before"
            );
            continue;
        }
        let said = last.strip_prefix("event: ended\ndata: ");
        let said: Value =
            serde_json::from_str(said.unwrap_or_else(|| panic!("{last}")).trim_end()).unwrap();
        assert_eq!(said["kind"], "limit", "{said}");
        let words = said["error"].as_str().unwrap();
        assert!(words.contains("at most 8 subscriptions"), "{words}");
    }
}

/// The adapter supplies facts. Eudoxia orders simultaneous refusals, including a reader who has since stopped.
#[tokio::test]
async fn a_carried_write_maps_the_locked_facts_to_the_profile() {
    use svrngs_core::{actor_of, tests_support::*};
    let dir = tempfile::tempdir().unwrap();
    let node = key(1);
    let actor = actor_of(&node);
    let public = node.verifying_key().to_bytes();
    let rail = svrngs_runtime::RingRail::new(dir.path(), Arc::new(node));
    rail.set_seed(NS, &ring()).unwrap();
    let reader_now = std::sync::atomic::AtomicBool::new(false);
    let body = json!({"op":{"kind":"entry"}});
    let entry = |body: &Value| svrngs_core::grant::entry("Money", body);
    let original = rail
        .commit_said(NS, &Batch(vec![record("other")]))
        .unwrap()
        .unwrap();
    let wrong = entry(&json!({"op": null,"corrects":original.lines()[0].id}));
    let read = || {
        Ok(if reader_now.load(std::sync::atomic::Ordering::SeqCst) {
            app::Class::Connector
        } else {
            app::Class::Record
        })
    };
    for (reader, here, sized, act, words) in [
        (true, false, false, None, READER.1),
        (false, false, false, None, "Open Money"),
        (false, true, false, None, TOO_LARGE.1),
        (false, true, true, None, NOT_AN_ACT.1),
        (false, true, true, wrong.clone(), NOT_ITS_OWN.1),
        (true, true, true, wrong, READER.1),
        (true, true, true, entry(&body), READER.1),
    ] {
        let command = Writes {
            node: &public,
            group: NS,
            person: &actor,
            app: "Money",
            source: WriteFrom::Route {
                class: &read,
                here,
                sized,
            },
            entries: vec![act],
        };
        reader_now.store(reader, std::sync::atomic::Ordering::SeqCst);
        let refusal = rail.commit_said(NS, &command).unwrap().unwrap_err();
        let text = to_bytes(refusal.into_body(), 8192).await.unwrap();
        let reason = String::from_utf8(text.to_vec()).unwrap();
        assert!(reason.contains(words), "{reason} does not say {words}");
        assert_eq!(rail.admission(NS).unwrap().held(), 1);
    }
}
