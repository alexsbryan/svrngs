//! The shared HTTP usage demo: one lender's model and film remain useful and counted across its restart.

use std::time::Duration;

use serde_json::{json, Value};

use crate::people::{Person, Scene};

fn stream_url(scene: &Scene, played: &Value) -> String {
    let path = played["people"]["alex"]["streamed"]["path"]
        .as_str()
        .expect("Alex received his film's stream");
    let index = std::fs::read_to_string(scene.scratch("received").join("alex/index.jsonl"))
        .expect("Alex's received responses were kept");
    index
        .lines()
        .find_map(|line| {
            let row: Value = serde_json::from_str(line).ok()?;
            let url = row["url"].as_str()?;
            let at = reqwest::Url::parse(url).ok()?;
            let video = row["headers"]["content-type"]
                .as_str()?
                .starts_with("video/");
            (at.path().eq_ignore_ascii_case(path)
                && video
                && [200, 206].contains(&row["status"].as_u64()?))
            .then(|| url.to_string())
        })
        .expect("the film response has its actual URL")
}

fn bare_origin(url: &str) -> String {
    let at = reqwest::Url::parse(url).expect("a lend address");
    at.origin().ascii_serialization()
}

fn count(rows: &Value, lend: &str, key: &str) -> u64 {
    rows["lends"][lend][key]
        .as_u64()
        .unwrap_or_else(|| panic!("{lend}'s usage {key} is absent or unreadable: {rows}"))
}

async fn rows(sam: &Person, film: u64, model: u64) -> Value {
    let mut last = Value::Null;
    for _ in 0..crate::people::tries(Duration::from_millis(250)) {
        let got = sam.on_home_get("/lent").await;
        last = got["usage"].clone();
        assert!(
            !last.is_null(),
            "Sam's usage is unreadable, never zero: {got}"
        );
        assert!(
            last["lends"].is_object(),
            "Sam's usage has no lend rows: {got}"
        );
        if last["lends"].get("jellyfin").is_none() || last["lends"].get("model").is_none() {
            tokio::time::sleep(Duration::from_millis(250)).await;
            continue;
        }
        if count(&last, "jellyfin", "requests") >= film
            && count(&last, "model", "requests") >= model
            && count(&last, "jellyfin", "out_bytes") > 0
            && count(&last, "model", "in_bytes") > 0
            && count(&last, "model", "out_bytes") > 0
        {
            return last;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    panic!("Sam's two usage rows did not become readable: {last}");
}

fn answer(body: &Value) -> &str {
    body["choices"][0]["message"]["content"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| panic!("the model did not answer: {body}"))
}

/// After the browser's first film, ask a real model and read both rows; restart Sam and ask both again.
pub(crate) async fn demo(
    scene: &Scene,
    sam: Person,
    alex: &Person,
    group: &str,
    played: &Value,
) -> Person {
    let model = match crate::model::here() {
        Ok(model) => model,
        Err(why) => {
            scene.never_ran(&why);
            return sam;
        }
    };
    let (_server, port) = match crate::borrow::llama(&model, scene.scratch("usage-llama.log")).await
    {
        Ok(up) => up,
        Err(why) => {
            scene.never_ran(&why);
            return sam;
        }
    };
    let port = port.to_string();
    let shared = scene
        .command(
            &sam,
            &[
                "share",
                &port,
                "--program",
                "llama-server",
                "--name",
                "model",
                "--group",
                "House",
            ],
            "\n",
        )
        .await;
    assert!(shared.contains("You lend model"), "{shared}");
    let origin = bare_origin(&alex.lent_by(group, "Sam", "model").await);
    let question = json!({ "messages": [{ "role": "user", "content": "Say one short word for a neighborhood library." }], "temperature": 0, "seed": 42, "max_tokens": 8, "stream": false });
    let first = alex
        .on_lend(&origin, "/v1/chat/completions", &question)
        .await;
    let first_words = answer(&first).to_string();

    let url = stream_url(scene, played);
    let token = std::fs::read_to_string(scene.scratch("received").join("alex/token"))
        .expect("Alex's Jellyfin sign-in was kept");
    let film_before = alex.on_lend_get(&url, token.trim()).await;
    assert!(
        [200, 206].contains(&film_before.0) && !film_before.1.is_empty(),
        "Alex's film body did not arrive: {}",
        film_before.0
    );
    let mut before = rows(&sam, 1, 1).await;
    assert_eq!(
        count(&before, "model", "errors"),
        0,
        "the model answered: {before}"
    );
    // Plant: a lost model byte count must fail the row's persistence claim after Sam restarts.
    if std::env::var("SCENES_PLANT").as_deref() == Ok("usage:lost-model-bytes") {
        before["lends"]["model"]["out_bytes"] = json!(0);
    }
    let sam = scene.again(sam, &[]).await;
    let carried = rows(
        &sam,
        count(&before, "jellyfin", "requests"),
        count(&before, "model", "requests"),
    )
    .await;
    assert_eq!(
        carried["since"], before["since"],
        "usage began before the restart"
    );
    for lend in ["jellyfin", "model"] {
        assert_eq!(
            carried["lends"][lend], before["lends"][lend],
            "{lend}'s row after restart"
        );
    }

    // A friend may see `away` while its computer redials a restarted lender; only that verdict is retried.
    let again = tokio::time::timeout(crate::timing::HANG_GUARD, async {
        loop {
            let (status, body) = alex
                .on_lend_response(&origin, "/v1/chat/completions", &question)
                .await;
            if (200..300).contains(&status) {
                break body;
            }
            assert_eq!(
                (status, body["kind"].as_str()),
                (502, Some("away")),
                "model after Sam's restart: {body}"
            );
            eprintln!("usage: model was away while Sam's friend redialed");
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    })
    .await
    .expect("the model answers again within the restart's hang guard");
    assert_eq!(
        answer(&again),
        first_words,
        "the same model question after restart"
    );
    let film_after = tokio::time::timeout(crate::timing::HANG_GUARD, async {
        loop {
            let answer = alex.on_lend_get(&url, token.trim()).await;
            if [200, 206].contains(&answer.0) {
                break answer;
            }
            let body: Value = serde_json::from_slice(&answer.1).unwrap_or(Value::Null);
            assert_eq!(
                (answer.0, body["kind"].as_str()),
                (502, Some("away")),
                "film after Sam's restart: {body}"
            );
            eprintln!("usage: film was away while Sam's friend redialed");
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    })
    .await
    .expect("the film answers again within the restart's hang guard");
    assert_eq!(
        film_after, film_before,
        "the same film bytes and status after restart"
    );
    let now = rows(
        &sam,
        count(&before, "jellyfin", "requests") + 1,
        count(&before, "model", "requests") + 1,
    )
    .await;
    for lend in ["jellyfin", "model"] {
        assert_eq!(
            count(&now, lend, "errors"),
            count(&before, lend, "errors"),
            "{lend} still answers"
        );
        assert!(
            count(&now, lend, "out_bytes") > count(&before, lend, "out_bytes"),
            "{lend}'s new answer was counted"
        );
    }
    assert!(
        count(&now, "model", "in_bytes") > count(&before, "model", "in_bytes"),
        "the model's second question was counted"
    );
    sam
}
