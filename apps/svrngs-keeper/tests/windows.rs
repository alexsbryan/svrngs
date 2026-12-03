//! Keeper on Windows keeps nothing yet (issue #6): each way in refuses
//! before a file is read or a service manager asked, saying so in the
//! words the node says it (src/given.rs `Refusal::NotHere`).
#![cfg(windows)]

use svrngs_keeper::given::{Account, Refusal};

/// **Keeper refuses on Windows before anything is checked or written**:
/// the account is never read, and a path never trusted, since who may
/// change a file there is its ACL's to say, which Keeper does not read.
#[test]
fn keeper_on_windows_keeps_nothing_and_says_so() {
    assert_eq!(Account::read(), Err(Refusal::NotHere));
    let said = Refusal::NotHere.to_string();
    assert!(said.contains("isn't on Windows yet"), "{said}");
    let svrngs = std::process::Command::new(env!("CARGO_BIN_EXE_svrngs-keeper"))
        .args(["run", "pad", "--port", "9000", "--", "notepad"])
        .output()
        .unwrap();
    assert_eq!(svrngs.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&svrngs.stderr).contains("isn't on Windows yet"));
}
