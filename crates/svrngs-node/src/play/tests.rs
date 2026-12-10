// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

/// A lend in a set, `name` going with `part_of`, its program on `usual`, as its lender's list tells it.
fn offered(name: &str, part_of: Option<&str>, usual: u16) -> Offered {
    let listed = serde_json::json!({
        "name": name, "kind": "ps5", "limit": null, "using": 0, "upload_bps": null, "reads": [], "groups": ["house"],
        "raw": "udp", "part_of": part_of, "usual": usual,
    });
    serde_json::from_value(listed).unwrap()
}

/// PS5's set: the session on 19295, the rest at +1, +2 and +7.
fn ps5() -> Vec<Offered> {
    vec![
        offered("ps5-session", None, 19295),
        offered("ps5-stream", Some("ps5-session"), 19296),
        offered("ps5-probe", Some("ps5-session"), 19297),
        offered("ps5-wake", Some("ps5-session"), 19302),
    ]
}

/// **The spacing is kept (GIVE §6.1 #4)**: base typed, else its own ports if free, else hashed; each at its offset.
/// Planted: all at the base.
#[test]
fn a_set_s_ports_keep_their_spacing_from_the_base_chosen() {
    let set = ps5();
    let set: Vec<&Offered> = set.iter().collect();
    let main = LendName::parse("ps5-session").unwrap();
    let ports = |typed, free: bool| {
        let typed = NonZeroU16::new(typed);
        let at = spaced(&set, (&main, typed), free, Some(41_000)).unwrap();
        at.iter().map(|p| p.get()).collect::<Vec<_>>()
    };
    assert_eq!(
        ports(9295, false),
        [9295, 9296, 9297, 9302],
        "typed: Chiaki's own"
    );
    assert_eq!(
        ports(0, true),
        [19295, 19296, 19297, 19302],
        "its own, all free"
    );
    assert_eq!(
        ports(0, false),
        [41_000, 41_001, 41_002, 41_007],
        "one taken: its main's label's"
    );
    let past = spaced(&set, (&main, NonZeroU16::new(65_530)), true, None).unwrap_err();
    let words = "ps5-session's ports would run from 65530 to 65537, and a port here is 1024 to 65535: type a local port from 1024 to 65528.";
    assert_eq!(past, words);
    let mut unlisted = ps5();
    unlisted[1].usual = None;
    let unlisted: Vec<&Offered> = unlisted.iter().collect();
    assert!(
        spaced(&unlisted, (&main, None), true, Some(41_000)).is_err(),
        "never at a guessed offset"
    );
}
