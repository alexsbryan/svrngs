// SPDX-License-Identifier: AGPL-3.0-or-later
//! An app's database's refusals, as its page reads them ([`super::told`]).

use super::*;

/// The database's `full` is `room`, 507, never 503, which Magnets reads as no computer answering (apps/magnets/index.js
/// `why`). Planted: `room` at 503 in the document.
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
