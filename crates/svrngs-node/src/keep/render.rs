// SPDX-License-Identifier: AGPL-3.0-or-later
//! A program's file, as text: pure, a value in and text out. A native
//! program's systemd unit is Keeper's own render (svrngs-keeper unit.rs
//! `native`), byte for byte, so a unit Keeper wrote is this controller's
//! with nothing changed, and a lend kept to it is renewed with nothing
//! asked (job.rs hashes every byte but `Added`'s). The six lines a rule adds
//! are Keeper's alone (unit.rs `ruled`), in a container's unit too.

use svrngs_keeper::card::{HealthTest, Native as Given};
use svrngs_keeper::rules::Rules;
use svrngs_keeper::systemd::escape_specifiers;
use svrngs_keeper::unit;

use super::{Agents, Host, Images, Kind, Name, Program, Source, State, Want};

/// The slice's file (Keeper's, unit.rs `SLICE_FILE`): its person's own work
/// comes first on the processor and the disk.
pub const SLICE: &str = unit::SLICE_FILE;

/// `program`'s file under `name`, as `host`'s manager reads it. A program
/// of images on a Mac has none: [`super::kind`] refuses it first.
pub fn text(name: &Name, program: &Program, host: &Host) -> String {
    match (&program.source, host) {
        (Source::Native(native), Host::Systemd { .. }) => {
            unit::native(name, native.card(), native.native(), &program.rules)
        }
        (Source::Native(native), Host::Launchd(agents)) => agent(name, native.native(), agents),
        (Source::Images { images, .. }, _) => container(name, images, &program.rules, program.want),
    }
}

/// What a change of a program's file takes to reach what runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Takes {
    /// Its manager reading its files again, or nothing: the same text, or
    /// on a running unit a new
    /// most cores and a larger most memory so (Keeper's rules, measured
    /// on Fedora 2026-12-03, unit.rs `settings`).
    Reload,
    /// A start: every other line, a memory size under what it holds now,
    /// a container's every line, and every line of a launchd agent.
    Start,
}

/// The settings a running systemd unit takes when its manager reads its
/// files again.
const RELOADED: [&str; 3] = ["CPUQuota", "MemoryMax", "MemorySwapMax"];

/// What going from the file `was` to `now` takes, for a program `state`.
pub fn takes(was: &str, now: &str, kind: Kind, state: &State) -> Takes {
    if was == now {
        return Takes::Reload;
    }
    let lines = |text: &'_ str| {
        text.lines()
            .map(str::to_owned)
            .collect::<std::collections::BTreeSet<_>>()
    };
    let (before, after) = (lines(was), lines(now));
    let mut changed = before.symmetric_difference(&after);
    let reloaded = changed.all(|line| {
        RELOADED
            .iter()
            .any(|key| line.starts_with(&format!("{key}=")))
    });
    let most = after
        .iter()
        .find_map(|line| line.strip_prefix("MemoryMax=")?.parse::<u64>().ok());
    let holds = match state {
        State::Running { memory, .. } => *memory,
        _ => Some(0),
    };
    // A size under what it holds now stops it at once; one unread, maybe.
    let fits = match (most, holds) {
        (None, _) => true,
        (Some(most), Some(holds)) => holds <= most,
        (Some(_), None) => false,
    };
    match kind == Kind::Unit && reloaded && fits {
        true => Takes::Reload,
        false => Takes::Start,
    }
}

/// A Mac's launch agent for a native program: Keeper's own (its
/// launchd.plist, the one home of what an agent says), its program and
/// folder written out from `~`, its output beside its card as Keeper's.
fn agent(name: &Name, native: &Given, agents: &Agents) -> String {
    let home = &agents.home;
    let path = |s: &str| match s.strip_prefix('~') {
        Some("") => home.clone(),
        Some(tail) if tail.starts_with('/') => format!("{home}{tail}"),
        _ => s.to_owned(),
    };
    let string = |s: &str| format!("<string>{}</string>", xml_escape(s));
    let mut words = native.command.iter();
    let program = path(words.next().map(String::as_str).unwrap_or_default());
    let args: String = std::iter::once(string(native.argv0.as_deref().unwrap_or(&program)))
        .chain(words.map(|word| string(&path(word))))
        .collect();
    let log = format!("{}/{}/program.log", agents.logs, name.as_str());
    format!(
        include_str!("../../../../apps/svrngs-keeper/src/launchd.plist"),
        label = string(&format!("{}{}", agents.labels, name.as_str())),
        program = string(&program),
        args = args,
        folder = string(&path(&native.folder)),
        log = string(&log),
        path = string(&agents.path),
    )
}

/// Keeper's escape of a plist's string (svrngs-keeper launchd.rs).
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\r', "&#13;")
}

/// A program of images as a Quadlet container (podman-systemd.unit(5),
/// Podman 4.4 and later): Podman's generator makes the unit, runs the
/// container in its cgroup (`--cgroups=split`), so the six lines of its
/// rules hold the container itself, and removes it when the unit stops.
/// Set to start at login only while its person wants it running: the
/// generator, not `systemctl enable`, reads `[Install]`.
fn container(name: &Name, images: &Images, rules: &Rules, want: Want) -> String {
    let card = images.card();
    let service = &card.services[0];
    let (n, door) = (name.as_str(), card.door);
    let mut lines = vec![
        format!("ContainerName={n}-{}", service.name),
        format!("Image={}", service.image.as_str()),
        format!(
            "PublishPort=127.0.0.1:{}:{}/{}",
            images.at(),
            door.port,
            door.protocol.transport().as_str()
        ),
        // The card's services reach each other by name, as Keeper's pod
        // made them (runtime.rs `launch`).
        format!("PodmanArgs=--add-host={}:127.0.0.1", service.name),
        format!("PodmanArgs=--stop-timeout={}", service.stop_grace.as_secs()),
    ];
    for m in &service.mounts {
        let ro = if m.read_only { ":ro" } else { "" };
        match &m.volume {
            Some(v) => lines.push(format!("Volume={n}-{v}:{}{ro}", m.target.as_str())),
            None => lines.push(format!("Volume={}{ro}", m.target.as_str())),
        }
    }
    let asked = card.asks.iter().flat_map(|a| a.sets.iter());
    for (key, value) in service.environment.iter().chain(asked) {
        lines.push(format!("Environment={}", quoted(&format!("{key}={value}"))));
    }
    if let Some(user) = &service.user {
        lines.push(format!("User={}", escape_specifiers(user)));
    }
    if let Some(dir) = &service.working_dir {
        lines.push(format!("WorkingDir={}", escape_specifiers(dir)));
    }
    if let Some(platform) = &service.platform {
        lines.push(format!(
            "PodmanArgs=--platform={}",
            escape_specifiers(platform)
        ));
    }
    if let Some(bytes) = service.memory {
        lines.push(format!("PodmanArgs=--memory={bytes}"));
    }
    if let Some(entry) = &service.entrypoint {
        let entry = serde_json::to_string(entry).expect("a list of strings is JSON");
        lines.push(format!("PodmanArgs=--entrypoint={}", quoted(&entry)));
    }
    if let Some(command) = &service.command {
        lines.push(format!(
            "Exec={}",
            command
                .iter()
                .map(|w| quoted(w))
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    if let Some(h) = &service.health {
        let test = match &h.test {
            HealthTest::Exec(words) => {
                serde_json::to_string(words).expect("a list of strings is JSON")
            }
            HealthTest::Shell(line) => line.clone(),
        };
        lines.push(format!("HealthCmd={}", quoted(&test)));
        lines.push(format!("HealthInterval={}ms", h.interval.as_millis()));
        lines.push(format!("HealthTimeout={}ms", h.timeout.as_millis()));
        lines.push(format!(
            "HealthStartPeriod={}ms",
            h.start_period.as_millis()
        ));
        lines.push(format!("HealthRetries={}", h.retries));
    }
    let install = match want {
        Want::Running { .. } => "\n[Install]\nWantedBy=default.target\n",
        Want::Stopped => "",
    };
    let text = format!(
        "# svrngs keeps {n} from its card, version {version}.\n\
         [Unit]\n\
         Description={n}, kept by svrngs\n\
         StartLimitIntervalSec=60\n\
         StartLimitBurst=4\n\
         \n\
         [Container]\n\
         {lines}\n\
         \n\
         [Service]\n\
         Nice=10\n\
         Restart=on-failure\n\
         RestartSec=2\n\
         TimeoutStopSec={stop}\n\
         {install}",
        version = card.version,
        lines = lines.join("\n"),
        stop = service.stop_grace.as_secs() + 30,
    );
    unit::ruled(&text, rules).expect("a container's text has Keeper's [Service] head")
}

/// One word, in double quotes, as systemd and Quadlet split a line: a
/// specifier's `%` doubled, `\` and `"` escaped.
fn quoted(word: &str) -> String {
    format!(
        "\"{}\"",
        escape_specifiers(word)
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
    )
}

#[cfg(test)]
#[path = "render/tests.rs"]
mod tests;
