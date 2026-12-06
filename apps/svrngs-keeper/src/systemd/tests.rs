// ported from commonwealth-ai shared/crates/host-kit/src/service/tests.rs@8ed8d99b0
use super::*;

#[test]
fn the_probe_asks_logind_for_the_linger_property() {
    assert_eq!(
        linger_probe_argv("alex"),
        ["show-user", "alex", "--property=Linger"],
        "show-user answers for a user with no active session; `list-users` \
         does not list one, which is the state a remote install runs in"
    );
}

#[test]
fn enabling_is_per_user_and_asks_for_no_elevation() {
    assert_eq!(linger_enable_argv("alex"), ["enable-linger", "alex"]);
}

#[test]
fn linger_is_read_from_the_whole_line_not_a_substring() {
    assert!(linger_is_enabled("Linger=yes"));
    assert!(linger_is_enabled("IdleHint=no\nLinger=yes\nState=active\n"));
    assert!(!linger_is_enabled("Linger=no"));
    assert!(!linger_is_enabled(""));
    // The trap this guards: a `contains("Linger")` check reads "no" as "yes"
    // and the install then silently skips the only step that matters.
    assert!(!linger_is_enabled("Linger=no\nLingerHint=yes-ish"));
}

/// A refusal must arrive as its consequence plus its repair, never as
/// logind's stderr alone (ARCH principle 6).
#[test]
fn the_warning_names_the_consequence_and_the_exact_fix() {
    let w = linger_refusal_warning("svrnmesh", "daemon", "alex", "Access denied\n");
    assert!(
        w.contains("loginctl enable-linger alex"),
        "the fix must be a command the user can paste: {w}"
    );
    assert!(
        w.contains("The daemon will STOP AT LOGOUT"),
        "the consequence must be in plain words: {w}"
    );
    assert!(
        w.contains("nothing can reach it"),
        "and what that means for whoever reaches it: {w}"
    );
    assert!(
        w.contains("Access denied"),
        "logind's own words survive, they are just not the whole message: {w}"
    );
    assert!(
        w.lines().all(|l| l.starts_with("svrnmesh:")),
        "every line speaks as the caller's program: {w}"
    );
}

/// An empty detail must not leave a dangling `()` in the sentence.
#[test]
fn the_warning_reads_cleanly_with_no_detail() {
    let w = linger_refusal_warning("svrnmesh", "daemon", "alex", "   ");
    assert!(w.contains("for alex."), "{w}");
    assert!(!w.contains("()"), "{w}");
}

#[test]
fn a_percent_survives_the_unit_file() {
    assert_eq!(escape_specifiers("/opt/50%/bin"), "/opt/50%%/bin");
}
