//! What `rules` says of a program it changed (rules_verb.rs `said`).

use super::*;
use svrngs_keeper::rules::Memory;

/// A memory size set for a running program says what became of it: over
/// the size, it was started again and why; within it, nothing; and not
/// read, that the size holds only from its next start, and the command
/// that makes it hold now.
#[test]
fn a_memory_size_says_whether_the_program_was_started_again_and_why() {
    let most = Memory::parse("32m").unwrap();
    let rules = Rules {
        memory: Some(most),
        ..Rules::default()
    };
    let last = |took| said("coder", &rules, took, true).1;
    assert_eq!(
        last(Took::Over(most)),
        "coder was using more than 32m of memory, so it was started again under that size."
    );
    assert_eq!(last(Took::Running), "coder was not restarted: it took them as it runs.");
    assert_eq!(
        last(Took::Unmeasured(most)),
        "coder was not restarted. How much memory it is using could not be read: if that is more than 32m, \
         the size holds only from its next start. To be sure now: svrngs-keeper restart coder"
    );
}
