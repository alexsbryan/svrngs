//! The home page's "Open shared files", on the wire: an `open`/`xdg-open` planted first on `PATH`, so no window opens
//! and its ask is read beside it.

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use serde_json::json;

use super::computers::found;
use super::on_wire::{http, start, Browser};

/// **The home page's open of the group's folder asks the file browser for that folder, and no other**: 204; any other
/// directory refused `closed`.
#[cfg(unix)]
#[tokio::test]
async fn the_home_page_opens_the_group_s_folder_by_this_computer_s_opener() {
    let dir = tempfile::tempdir().unwrap();
    let ana = start(1, dir.path()).await;
    let group = found("house", 33, &ana, &[]);
    let (folder, bin) = (dir.path().join("house"), dir.path().join("bin"));
    std::fs::create_dir(&folder).unwrap();
    std::fs::create_dir(&bin).unwrap();
    for opener in ["open", "xdg-open"] {
        let at = bin.join(opener);
        std::fs::write(&at, "#!/bin/sh\necho \"$1\" >> \"$1.opened\"\n").unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    // The planted bin first: this binary runs no other opener.
    let path = std::env::var_os("PATH").unwrap_or_default();
    let paths = std::iter::once(bin.clone()).chain(std::env::split_paths(&path));
    std::env::set_var("PATH", std::env::join_paths(paths).unwrap());
    let kept = http()
        .post(format!("http://{}/v1/folders", ana.api_addr()))
        .asked_as_you()
        .json(&json!({ "dir": folder, "group": group }))
        .send()
        .await
        .unwrap();
    assert!(kept.status().is_success(), "{:?}", kept.text().await);
    let browser = &Browser::of(&ana);
    let home = format!("svrngs.localhost:{}", ana.api_addr().port());
    let own =
        format!("Sec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\nOrigin: http://{home}\r\n");
    let asked = |dir: &std::path::Path| json!({ "group": group, "dir": dir }).to_string();
    let got = super::ask(browser, "POST", &home, "/folder", &own, &asked(&folder)).await;
    assert_eq!(got.status, 204, "{}", got.body);
    // A 204 says the opener was asked and had not failed within a second; its own write lands when its shell runs.
    let at = dir.path().join("house.opened");
    let written = async {
        loop {
            match std::fs::read_to_string(&at) {
                Ok(line) if line.ends_with('\n') => return line,
                _ => tokio::time::sleep(std::time::Duration::from_millis(50)).await,
            }
        }
    };
    let opened = (tokio::time::timeout(std::time::Duration::from_secs(10), written).await)
        .unwrap_or_default();
    assert_eq!(
        opened.lines().collect::<Vec<_>>(),
        [folder.display().to_string()]
    );
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    let got = super::ask(browser, "POST", &home, "/folder", &own, &asked(&elsewhere)).await;
    assert_eq!(got.status, 403, "{}", got.body);
    assert!(got.body.contains("closed"), "{}", got.body);
    assert!(
        !dir.path().join("elsewhere.opened").exists(),
        "nothing else asked"
    );
    ana.net().close().await;
}
