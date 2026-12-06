// SPDX-License-Identifier: AGPL-3.0-or-later
//! A page on 127.0.0.1 serving a release signed by a test key, as a
//! group's page serves `get/` (update.rs `latest`): moved whole from
//! upgrade/main.rs, so this build's own `svrngs update` (tests/updating.rs)
//! is read against the same page as the last release's (upgrade/). Each
//! binary that includes it uses a part.
#![allow(dead_code)]

#[path = "../../../svrngs-node/tests/common/signing.rs"]
pub mod signing;

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use ring::digest::{digest, SHA256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// This computer's tarball, as install.sh names it from `uname`.
pub fn tarball() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    format!("svrngs-{os}-{}.tar.gz", std::env::consts::ARCH)
}

pub fn sha256(bytes: &[u8]) -> String {
    hex::encode(digest(&SHA256, bytes).as_ref())
}

/// A page host: `site`'s files at their paths on 127.0.0.1, 404 else, as
/// install.rs's `host` serves one.
pub async fn host(site: PathBuf) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let site = site.clone();
            tokio::spawn(async move {
                let mut head = vec![0u8; 8192];
                let n = sock.read(&mut head).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&head[..n]);
                let path = head
                    .split(' ')
                    .nth(1)
                    .unwrap_or("/")
                    .trim_start_matches('/');
                let file = (!path.contains("..")).then(|| site.join(path));
                let reply = match file.and_then(|f| std::fs::read(f).ok()) {
                    Some(body) => {
                        let ok = format!(
                            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                            body.len()
                        );
                        [ok.into_bytes(), body].concat()
                    }
                    None => {
                        b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                            .to_vec()
                    }
                };
                let _ = sock.write_all(&reply).await;
            });
        }
    });
    port
}

/// The page's release, under `dir`: its tarball of `svrngs` as `svrngs`,
/// the one program a release holds (update.rs `PROGRAM`), with what
/// scripts/build-release.sh puts beside it for the updaters of v1.14.0 to
/// v1.18.0 (packaging/svrngs-keeper), the sums naming it, and their
/// signature by the test key of `seed`, made now, after the builds'
/// commits. The page's folder.
pub fn signed(dir: &Path, svrngs: &Path, seed: u8) -> PathBuf {
    let (stage, get) = (dir.join("stage"), dir.join("site/get"));
    std::fs::create_dir_all(&stage).unwrap();
    std::fs::create_dir_all(&get).unwrap();
    std::fs::copy(svrngs, stage.join("svrngs")).unwrap();
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/svrngs-keeper");
    std::fs::copy(bridge, stage.join("svrngs-keeper")).unwrap();
    let made = std::process::Command::new("tar")
        .arg("-czf")
        .arg(get.join(tarball()))
        .arg("-C")
        .arg(&stage)
        .args(["svrngs", "svrngs-keeper"])
        .status()
        .unwrap();
    assert!(made.success(), "the release's tarball is made");
    let sums = format!(
        "{}  {}\n",
        sha256(&std::fs::read(get.join(tarball())).unwrap()),
        tarball()
    );
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let sig = signing::Packet::at(u32::try_from(now).unwrap())
        .sign(sums.as_bytes(), &signing::test_key(seed));
    std::fs::write(get.join("SHA256SUMS"), sums).unwrap();
    std::fs::write(get.join("SHA256SUMS.sig"), sig).unwrap();
    dir.join("site")
}
