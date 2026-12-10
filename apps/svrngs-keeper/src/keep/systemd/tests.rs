// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

#[test]
fn systemctl_show_reads_into_what_the_manager_knows() {
    let text = "Id=kept.slice\nCPUWeight=1\n\n\
                Id=svrngs-keeper-a.service\nLoadState=loaded\nActiveState=active\nResult=success\nInvocationID=abc\nMemoryCurrent=4096\nNeedDaemonReload=no\nUnitFileState=enabled\n\n\
                Id=svrngs-keeper-b.service\nLoadState=loaded\nActiveState=failed\nResult=exit-code\nInvocationID=\nNeedDaemonReload=yes\nUnitFileState=generated\n\n\
                Id=svrngs-keeper-c.service\nLoadState=not-found\nActiveState=inactive\n";
    let shown = shown(text);
    assert_eq!(shown["kept.slice"]["CPUWeight"], "1");
    let running = State::Running {
        invocation: Invocation("abc".into()),
        memory: Some(4096),
        since: None,
    };
    assert_eq!(
        known(shown.get("svrngs-keeper-a.service")),
        Unit::Known {
            unread: false,
            at_login: true,
            state: running
        }
    );
    let failed = State::Failed("exit-code".into());
    assert_eq!(
        known(shown.get("svrngs-keeper-b.service")),
        Unit::Known {
            unread: true,
            at_login: false,
            state: failed
        }
    );
    assert_eq!(known(shown.get("svrngs-keeper-c.service")), Unit::Unknown);
    assert_eq!(known(None), Unit::Unknown);
}

/// A computer where no release's Give was kept at login has nothing retired, and its manager is not asked. Planted.
#[test]
fn where_no_give_was_kept_at_login_none_is_retired_and_nothing_is_asked() {
    let config = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(config.path().join("systemd/user/default.target.wants")).unwrap();
    std::fs::write(config.path().join("systemd/user/svrngs.service"), "").unwrap();
    assert_eq!(
        Systemd::at(config.path(), vec![], config.path(), |_, _| Err(
            "this test reads no socket".into()
        ))
        .retire_give(),
        Ok(false)
    );
}
