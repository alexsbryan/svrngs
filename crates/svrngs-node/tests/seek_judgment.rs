//! The film's seeks judged (browser/load.rs `seeks_judged`), moved from the
//! browser target. No host measurement, media, browser or relay is required
//! to judge these explicit observations.
#[path = "browser/load.rs"]
#[allow(dead_code)]
mod load;
use load::seeks_judged;
use serde_json::{json, Value};

fn seeks(ms: [Value; 3]) -> Vec<Value> {
    ms.into_iter().map(|ms| json!({ "ms": ms })).collect()
}

#[test]
fn a_seek_that_never_played_again_fails() {
    let never = seeks([json!(null), json!(null), json!(531)]);
    assert_eq!(
        seeks_judged(&never),
        Err(r#"{"ms":null}, {"ms":null}"#.to_string())
    );
    let unread = vec![json!({ "error": "no <video> on the page" })];
    assert_eq!(
        seeks_judged(&unread),
        Err(r#"{"error":"no <video> on the page"}"#.to_string())
    );
}

/// A seek's time is a reading, not a verdict: one past Demo A's 5 s that
/// played again passes, said by the test as a `TIMING` line.
#[test]
fn seeks_that_played_again_pass_however_long_they_took() {
    let held = seeks([json!(1853), json!(5000), json!(11424)]);
    assert_eq!(seeks_judged(&held), Ok(()));
}
