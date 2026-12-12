// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

/// Each mark's day is one `Deprecation` can say, the start of that day in Unix seconds.
#[test]
fn each_mark_s_day_is_told_as_unix_seconds() {
    for (piece, since, _) in DEPRECATED {
        let mut headers = HeaderMap::new();
        told(&mut headers, since);
        let at = headers
            .get("deprecation")
            .map(|v| v.to_str().unwrap().to_string());
        assert!(
            at.is_some_and(|at| at.starts_with('@') && at[1..].parse::<i64>().is_ok()),
            "{piece}: {headers:?}"
        );
        assert!(headers["link"]
            .to_str()
            .unwrap()
            .ends_with("#whats-going>; rel=\"deprecation\""));
        assert!(headers.get("sunset").is_none(), "{piece}: no major named");
    }
}

/// Uses are counted by piece and by who, the last kept; none counted is none, and an unreadable file is said.
#[test]
fn uses_are_counted_by_piece_and_who() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(read(dir.path()), Ok(Uses::new()));
    count(dir.path(), "GET /v1/folders", "a program", Some(5));
    count(dir.path(), "GET /v1/folders", "a program", Some(9));
    count(dir.path(), "GET /v1/folders", "a program", None);
    let uses = read(dir.path()).unwrap();
    assert_eq!(
        uses["GET /v1/folders"]["a program"],
        (2, 9),
        "a use with no clock is not counted"
    );
    std::fs::write(dir.path().join(FILE), "not json").unwrap();
    assert!(read(dir.path()).is_err());
}
