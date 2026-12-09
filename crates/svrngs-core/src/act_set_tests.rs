// SPDX-License-Identifier: AGPL-3.0-or-later
//! The set's own laws, which every convergence test assumes and none pinned
// (the test audit of 2026-11-16, svrn-docs rings/demo/runs/test-audit/): what `ActSet`
//! What the type promises (order and repetition cannot be written down) is its own property, not admission's; a
//! regression reaches every rail.

use crate::*;

use crate::tests_support::*;

/// **The property the type exists for.** The same lines, reordered or repeated, are one set; else nodes gossiping in
/// other orders hold other journals.
#[test]
fn neither_arrival_order_nor_repetition_can_be_written_down() {
    let one = signed(&key(1), 100, 0, record("one"));
    let two = signed(&key(2), 101, 0, record("two"));
    let three = after(&key(1), &one, 102, record("three"));
    let plain = ActSet::of([&one, &two, &three]);
    for order in [
        vec![&three, &one, &two],
        vec![&two, &three, &one],
        // The same lines, each said twice, as a redelivery would.
        vec![&one, &two, &one, &three, &two, &three],
    ] {
        assert_eq!(
            ActSet::of(order),
            plain,
            "a different telling is the same set"
        );
    }
    assert_eq!(plain.len(), 3);
}

/// Two copies merge by union, a shared line held once. `insert` says `false` only for the exact line already there,
/// never one that merely resembles it.
#[test]
fn two_copies_merge_by_union_and_only_the_exact_line_is_a_duplicate() {
    let ours = signed(&key(1), 100, 0, record("ours"));
    let yours = signed(&key(2), 101, 0, record("yours"));
    let shared = signed(&key(3), 102, 0, record("shared"));
    let mut a = ActSet::of([&ours, &shared]);
    let b = ActSet::of([&yours, &shared]);

    assert!(a.insert(yours.clone()), "a line only they held is added");
    assert!(
        !a.insert(shared.clone()),
        "the exact line already held is not"
    );
    // The union from either side: each copy's lines inserted into the other.
    let from_ours = {
        let mut m = b.clone();
        for op in a.iter() {
            m.insert(op.clone());
        }
        m
    };
    assert_eq!(a, from_ours, "the merge is the union");
    assert_eq!(a.len(), 3, "the shared line is held once");
}
