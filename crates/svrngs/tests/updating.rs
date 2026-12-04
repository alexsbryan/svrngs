// SPDX-License-Identifier: AGPL-3.0-or-later
//! **`svrngs update`, this build's, as a person runs it** (INTERFACE §9
//! item 1; svrn-docs CONTRACT_COVERAGE_CLI_2026-11-29.md, "Gaps left"):
//! the shipped binary, copied into a folder of its own as install.sh puts
//! it, updating from a page on 127.0.0.1 (common/release.rs, the upgrade
//! gate's page). This build trusts the real release key alone, so here
//! only what it refuses is read: a release the key did not sign, and a
//! page that does not answer. A release it takes, restarting onto it, is
//! upgrade/main.rs `this_build_s_update_puts_the_release_in_place_and_runs_it`,
//! whose build trusts the tests' key (gate.sh). The words and restart
//! decided with no download: words.rs `update_says_what_it_did_and_restarts_only_onto_a_new_svrngs`.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

#[path = "common/release.rs"]
mod release;

use std::path::{Path, PathBuf};
use std::process::Stdio;

use release::{host, sha256};
use svrngs_node::invite::ORIGIN_FILE;
use svrngs_node::update::RELEASE_FILE;

/// A seed no build's release key is the point of: the tests' key is 7
/// (upgrade/release-key), the real one no test holds.
const NOBODY_S: u8 = 9;

/// A computer as install.sh leaves it: this build's svrngs in `bin`, the
/// page it came from, `page`, and what it installed kept in `data`.
struct Computer {
    world: tempfile::TempDir,
    exe: PathBuf,
    data: PathBuf,
}

impl Computer {
    fn from(page: &str) -> Self {
        let world = tempfile::tempdir().unwrap();
        let (bin, data) = (world.path().join("bin"), world.path().join("data"));
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        let exe = bin.join("svrngs");
        // Put in place by `install`, as common/as_main.rs puts its program,
        // so this process never holds it open for writing: the other test
        // here forking meanwhile inherited that handle until it exec'd, and
        // Linux refused to run the copy, "Text file busy" (the gate image's
        // whole check at 24a8120b, 2026-12-04, updating.rs:74).
        #[cfg(not(windows))]
        let put = std::process::Command::new("install")
            .args(["-m", "0755", env!("CARGO_BIN_EXE_svrngs")])
            .arg(&exe)
            .status()
            .unwrap()
            .success();
        #[cfg(windows)]
        let put = std::fs::copy(env!("CARGO_BIN_EXE_svrngs"), &exe).is_ok();
        assert!(put, "svrngs put at {}", exe.display());
        std::fs::write(data.join(ORIGIN_FILE), page).unwrap();
        std::fs::write(data.join(RELEASE_FILE), format!("{}\n", "0".repeat(64))).unwrap();
        Computer { world, exe, data }
    }

    /// `svrngs update`, with nothing of this computer's: its exit code and
    /// what it said on stderr.
    async fn update(&self) -> (Option<i32>, String) {
        let mut command = tokio::process::Command::new(&self.exe);
        command.env_clear();
        // Windows's home is USERPROFILE (cli.rs `home`), and its sockets
        // start only with SystemRoot set, which `env_clear` took: there the
        // page went unreached, "error sending request" (run 46692758093).
        // Set after the clear, which takes all set before it (46709604412).
        #[cfg(windows)]
        command
            .env(
                "SystemRoot",
                std::env::var_os("SystemRoot").unwrap_or_default(),
            )
            .env("USERPROFILE", self.world.path());
        let out = command
            .arg("update")
            .env("HOME", self.world.path())
            .env("SVRNGS_DIR", &self.data)
            .env("PATH", "/usr/bin:/bin")
            .stdin(Stdio::null())
            .output()
            .await
            .unwrap();
        assert!(out.stdout.is_empty(), "{out:?}");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into(),
        )
    }

    /// Nothing replaced: svrngs's bytes the shipped binary's, no Keeper put
    /// beside it, and what it installed kept as it was.
    fn unchanged(&self) {
        let shipped = sha256(&std::fs::read(env!("CARGO_BIN_EXE_svrngs")).unwrap());
        assert_eq!(
            sha256(&std::fs::read(&self.exe).unwrap()),
            shipped,
            "svrngs replaced"
        );
        assert!(
            !self.exe.with_file_name("svrngs-keeper").exists(),
            "a Keeper put in place"
        );
        let kept = std::fs::read_to_string(self.data.join(RELEASE_FILE)).unwrap();
        assert_eq!(
            kept,
            format!("{}\n", "0".repeat(64)),
            "the release kept changed"
        );
    }
}

/// A release of two small files, never fetched, its sums signed by `seed`.
fn release_signed_by(dir: &Path, seed: u8) -> PathBuf {
    let (svrngs, keeper) = (dir.join("new-svrngs"), dir.join("new-keeper"));
    std::fs::write(&svrngs, "#!/bin/sh\necho a release nobody signed\n").unwrap();
    std::fs::write(&keeper, "a keeper").unwrap();
    release::signed(dir, &svrngs, &keeper, seed)
}

/// **A release the release key did not sign is refused, in words that
/// name the page and the fix, exit 1, and nothing is replaced**: a page
/// whose sums are signed by another key. Planted, watched failing:
/// update/refusal.rs `UpdateError::judged` without BadSignature (exit 3, said as
/// could-not-judge).
#[tokio::test(flavor = "multi_thread")]
async fn a_release_the_release_key_did_not_sign_is_refused_and_nothing_replaced() {
    let pages = tempfile::tempdir().unwrap();
    let port = host(release_signed_by(pages.path(), NOBODY_S)).await;
    let computer = Computer::from(&format!("http://127.0.0.1:{port}/"));
    let (code, said) = computer.update().await;
    assert_eq!(code, Some(1), "{said}");
    let want = format!("svrngs: No update: 127.0.0.1:{port} offers a new svrngs whose signature (get/SHA256SUMS.sig) is not the svrngs release key’s (no release key made it), so it can’t be told from anyone’s. Whoever runs that page can put the release’s own signature there.\n");
    assert_eq!(said, want);
    computer.unchanged();
}

/// **A page that does not answer is could-not-judge, exit 3, never a
/// refusal, and nothing is replaced**: the page kept is 127.0.0.1 at port
/// 0, where no connection can be made, the same branch any page that
/// cannot be reached takes (update.rs `fetch`, `send`'s error). Planted,
/// watched failing: `fetch`'s send error made `UpdateError::Refused`
/// (exit 1).
#[tokio::test(flavor = "multi_thread")]
async fn a_page_that_does_not_answer_is_could_not_judge_and_nothing_replaced() {
    let computer = Computer::from("http://127.0.0.1:0/");
    let (code, said) = computer.update().await;
    assert_eq!(code, Some(3), "{said}");
    assert!(
        said.starts_with("svrngs: cannot reach the page svrngs came from: ")
            && said.ends_with('\n'),
        "{said}"
    );
    computer.unchanged();
}
