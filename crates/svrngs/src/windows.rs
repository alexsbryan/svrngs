// SPDX-License-Identifier: AGPL-3.0-or-later
//! The verified public setup command calls the installed executable here.

use super::{
    came_up, claim_file, group, home, join_running, open, restart, user_name, Link, Name, Origin,
    Refusal, Refused,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::{
    fs::File,
    path::{Path, PathBuf},
    process::Command,
};
use svrngs_node::invite::ORIGIN_FILE;

const TASK_FILE: &str = "windows-task";

#[derive(Debug, PartialEq, Eq)]
pub struct Setup {
    arrival: Arrival,
    archive: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum Arrival {
    Founder(Origin),
    Invited(Box<Link>, Option<Name>),
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    address: String,
    name: Option<String>,
}

impl Setup {
    pub fn parse(mut arguments: impl Iterator<Item = String>) -> Result<Self, String> {
        let invalid = || "Use the Windows setup command from your invitation or the svrngs page.";
        let encoded = arguments
            .next()
            .filter(|s| s.len() <= 4096)
            .ok_or_else(invalid)?;
        let bytes = STANDARD.decode(encoded).map_err(|_| invalid())?;
        let request: Request = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        let archive = arguments.next();
        if arguments.next().is_some()
            || archive
                .as_ref()
                .is_some_and(|s| s.len() != 64 || !s.bytes().all(|c| c.is_ascii_hexdigit()))
        {
            return Err(invalid().into());
        }
        let arrival = if request.address.contains('#') {
            let link = Link::parse(&request.address).ok_or("This invitation is not complete.")?;
            let named = request
                .name
                .as_deref()
                .map(Name::parse)
                .transpose()
                .map_err(|why| format!("Use a name your friends know: {why}"))?;
            Arrival::Invited(Box::new(link), named)
        } else {
            Arrival::Founder(Origin::parse(&request.address).ok_or_else(invalid)?)
        };
        Ok(Self { arrival, archive })
    }

    pub async fn install(self, root: &PathBuf) -> Result<String, Refusal> {
        let refused = |e: std::io::Error| Refused::Stuck(e.to_string());
        let profile = home()
            .ok_or_else(|| Refused::Stuck("Windows did not give this account a profile".into()))?;
        if *root != profile.join(".svrngs") {
            return Err(Refused::Stuck("Windows setup uses the data folder in your Windows profile. Clear SVRNGS_DIR and run the setup command again.".into()).into());
        }
        let exe = std::env::current_exe().map_err(refused)?;
        svrngs_node::declared::secret_dir(root).map_err(refused)?;
        let lock = root.join("setup.lock");
        let _setup = claim_file(lock.clone(), File::create(lock).map_err(refused)?, || {})?;
        if let Some(archive) = self.archive {
            let recorded = root.join(svrngs_node::update::RELEASE_FILE);
            if !recorded.exists() {
                std::fs::write(recorded, archive).map_err(refused)?;
            }
        }
        if !root.join(ORIGIN_FILE).exists() {
            let page = match &self.arrival {
                Arrival::Founder(page) => page,
                Arrival::Invited(link, _) => {
                    link.origin.as_ref().expect("parsed as a page invitation")
                }
            };
            group::write_origin(root, page).map_err(|e| Refused::Stuck(e.to_string()))?;
        }
        task(root, Some(&exe))?;
        File::create(root.join(TASK_FILE)).map_err(refused)?;
        came_up(root, restart(root, false).await?).await?;
        println!("svrngs runs now and when you sign in. Find svrngs in Start to open your home page again.");
        let (at, said) = match self.arrival {
            Arrival::Founder(_) => (None, String::new()),
            Arrival::Invited(link, person) => {
                let person = person.or_else(user_name).ok_or(Refused::NoNameToJoin)?;
                let (id, said) = join_running(root, &link, &person).await?;
                (Some(format!("/#group-{id}")), said)
            }
        };
        Ok(said + &open(root, at.as_deref(), false).await?)
    }
}

pub(super) fn start(root: &Path) -> Result<bool, Refusal> {
    let kept = root.join(TASK_FILE).is_file();
    tracing::debug!(target: "cli", kept, "cli: Windows sign-in task recorded for this data dir");
    if kept {
        task(root, None)?;
    }
    Ok(kept)
}

fn task(root: &Path, create: Option<&Path>) -> Result<(), Refusal> {
    let script = include_str!("windows-login.ps1").encode_utf16();
    let encoded = STANDARD.encode(script.flat_map(u16::to_le_bytes).collect::<Vec<_>>());
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded])
        .env_remove("SVRNGS_SETUP_PROGRAM");
    if let Some(exe) = create {
        command
            .env("SVRNGS_SETUP_PROGRAM", exe)
            .env("SVRNGS_SETUP_DATA", root)
            .env("SVRNGS_SETUP_LOG", root.join(super::LOG))
            .env("SVRNGS_REPLACED", svrngs_node::update::REPLACED.to_string());
    }
    let reply = command
        .output()
        .map_err(|e| Refused::Stuck(e.to_string()))?;
    tracing::debug!(target: "cli", create = create.is_some(), status = %reply.status, "cli: Windows Task Scheduler answered");
    if !reply.status.success() {
        let why = String::from_utf8_lossy(&reply.stderr);
        return Err(
            Refused::Stuck(format!("Windows could not run svrngs at sign-in: {why}")).into(),
        );
    }
    Ok(())
}
