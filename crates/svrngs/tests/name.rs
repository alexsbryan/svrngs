// SPDX-License-Identifier: AGPL-3.0-or-later
//! The name a computer joins as with no `--as` (bash-person (e)); its own binary, since it sets `USER` and no other
//! test here may read it.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
#[path = "common/made.rs"]
mod made;
use svrngs::cli::{self, Said, Verb};
use svrngs::group;

use svrngs_node::node::{Node, Wire};
use svrngs_node::SigningKey;

/// The account's full name as the system shows it: `id -F` on macOS, GECOS up to its first comma elsewhere; empty when
/// none.
fn full_name_shown(user: &str) -> String {
    let local = format!("(Get-LocalUser -Name '{user}').FullName");
    let (cmd, args) = if cfg!(target_os = "macos") {
        ("id", vec!["-F", user])
    } else if cfg!(windows) {
        ("powershell", vec!["-NoProfile", "-Command", &local])
    } else {
        ("getent", vec!["passwd", user])
    };
    let out = std::process::Command::new(cmd)
        .args(&args)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    match !cfg!(target_os = "linux") {
        _ if !out.status.success() => String::new(),
        true => text,
        false => text
            .split(':')
            .nth(4)
            .unwrap_or("")
            .split(',')
            .next()
            .unwrap()
            .trim()
            .into(),
    }
}

/// What `svrngs new house` with no `--as` says of its founder under `USER`: the name `cli::user_name` takes, and the
/// first line `new` prints.
async fn founded_as(user: &str) -> String {
    let argv = ["svrngs", "new", "house"].map(String::from);
    let Ok(Verb::New {
        person: None, name, ..
    }) = cli::parse(argv)
    else {
        panic!("`new house` parses with no person");
    };
    std::env::set_var(if cfg!(windows) { "USERNAME" } else { "USER" }, user);
    let person = cli::user_name().expect("a name, from the account or USER");
    let dir = tempfile::tempdir().unwrap();
    let key = SigningKey::from_bytes(&[4; 32]);
    let wire = Wire::default();
    let node = Node::on_wire(&wire, dir.path().into(), key, group::seed_text);
    let node = node.await.unwrap();
    let (seed, link) = made::new_group(&node, name, person, None, &[])
        .await
        .unwrap();
    let made = Said::Made {
        seed,
        link,
        beside: Vec::new(),
    };
    format!("{}\n", made.to_string().lines().next().unwrap())
}

/// With no `--as`, `new` names its founder by the account's full name, else `USER` (bash-person (e)). Plants: `USER`
/// alone; `Said::Made`'s words.
#[tokio::test]
async fn new_with_no_name_takes_the_accounts_full_name() {
    let user = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" })
        .expect("the test runs as an account");
    let full = full_name_shown(&user);
    let want = if full.is_empty() { user.clone() } else { full };
    assert_eq!(
        founded_as(&user).await,
        format!("Made house, with you as {want}.\n"),
        "{user}'s full name, as the system shows it"
    );
    assert_eq!(
        founded_as("no-such-account-here").await,
        "Made house, with you as no-such-account-here.\n"
    );
}
