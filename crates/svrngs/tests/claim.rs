//! One svrngs per data dir (`cli::claim`), in its own binary: a child spawned by another test thread inherits the
//! `flock` until exec, holding the claim.

use svrngs::cli::{self, Refusal, Refused};

/// A second claim is refused while the first is held, and taken once it
/// is let go.
#[test]
fn a_second_svrngs_on_one_data_dir_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let held = cli::claim(dir.path()).expect("the first claim");
    assert!(matches!(
        cli::claim(dir.path()),
        Err(Refusal::Refused(Refused::Busy(_)))
    ));
    drop(held);
    cli::claim(dir.path()).expect("free again");
}
