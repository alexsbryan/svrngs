// SPDX-License-Identifier: AGPL-3.0-or-later
use svrngs_keeper::rules::Memory;

use super::super::{Card, Invocation, State};
use super::*;

const UNIT: &str = "[Service]\nNice=10\nCPUQuota=50%\nMemoryMax=1000\nExecStart=/bin/a\n";

fn running(memory: Option<u64>) -> State {
    State::Running {
        invocation: Invocation("1".into()),
        memory,
        since: None,
    }
}

#[test]
fn only_most_cores_and_a_most_memory_it_fits_under_reach_a_running_unit_unstarted() {
    let cores = UNIT.replace("CPUQuota=50%", "CPUQuota=150%");
    assert_eq!(
        takes(UNIT, &cores, Kind::Unit, &running(Some(10))),
        Takes::Reload
    );
    let smaller = UNIT.replace("MemoryMax=1000", "MemoryMax=100");
    assert_eq!(
        takes(UNIT, &smaller, Kind::Unit, &running(Some(10))),
        Takes::Reload
    );
    assert_eq!(
        takes(UNIT, &smaller, Kind::Unit, &running(Some(500))),
        Takes::Start,
        "under what it holds"
    );
    assert_eq!(
        takes(UNIT, &smaller, Kind::Unit, &running(None)),
        Takes::Start,
        "what it holds unread"
    );
    let command = UNIT.replace("/bin/a", "/bin/b");
    assert_eq!(
        takes(UNIT, &command, Kind::Unit, &running(Some(10))),
        Takes::Start
    );
    assert_eq!(
        takes(UNIT, &cores, Kind::Container, &running(Some(10))),
        Takes::Start,
        "a container's every line"
    );
    assert_eq!(
        takes(UNIT, &cores, Kind::Agent, &running(Some(10))),
        Takes::Start
    );
}

#[test]
fn a_container_is_one_quadlet_unit_with_its_rules_and_quoted_words() {
    let card = Card::parse(
        "services:\n  web:\n    image: docker.io/library/nginx:1@sha256:d12aed7e35981dfe259b60fbfee77d23a19b5898a7a31dca298d18b47b7b5776\n    ports: [80:80/tcp]\n    environment: { GREETING: 'say \"100%\" $HOME' }\n    command: [nginx, -g, 'daemon off;']\nx-svrngs:\n  title: a\n  about: A page\n  door: { port: 80, protocol: http }\n  state: []\n",
    )
    .unwrap();
    let images = Images::of(card, 9000, false).unwrap();
    let rules = Rules {
        memory: Some(Memory::parse("1g").unwrap()),
        ..Rules::default()
    };
    let text = container(
        &Name::new("a").unwrap(),
        &images,
        &rules,
        Want::Running { starts: 1 },
        Boot::AtLogin,
    );
    for line in [
        "[Container]",
        "ContainerName=a-web",
        "PublishPort=127.0.0.1:9000:80/tcp",
        r#"Environment="GREETING=say \"100%%\" $HOME""#,
        r#"Exec="nginx" "-g" "daemon off;""#,
        "MemoryMax=1073741824",
        "Slice=kept.slice",
        "WantedBy=default.target",
    ] {
        assert!(text.lines().any(|l| l == line), "{line} in\n{text}");
    }
}

/// A card's health command reaches Podman as written, a list as a list, never a quoted shell line. Planted: HealthCmd
/// written through `quoted`.
#[test]
fn a_container_s_health_command_is_its_words_unquoted() {
    let card = Card::parse(
        "services:\n  web:\n    image: docker.io/library/nginx:1@sha256:d12aed7e35981dfe259b60fbfee77d23a19b5898a7a31dca298d18b47b7b5776\n    ports: [80:80/tcp]\n    healthcheck:\n      test: [CMD, wget, -q, 'http://127.0.0.1:80/']\n      interval: 1s\n      retries: 3\nx-svrngs:\n  title: a\n  about: A page\n  door: { port: 80, protocol: http }\n  state: []\n",
    )
    .unwrap();
    let images = Images::of(card, 9000, false).unwrap();
    let text = container(
        &Name::new("a").unwrap(),
        &images,
        &Rules::default(),
        Want::Running { starts: 1 },
        Boot::AtLogin,
    );
    let line = r#"HealthCmd=["wget","-q","http://127.0.0.1:80/"]"#;
    assert!(text.lines().any(|l| l == line), "{line} in\n{text}");
}

#[test]
fn a_mac_agent_is_keeper_s_plist_with_its_home_written_out() {
    let card = Card::parse(
        "x-svrngs:\n  title: a\n  about: Run\n  door: { port: 8080, protocol: http }\n  state: []\n  native: { command: [~/bin/run, '<x>'], folder: '~' }\n",
    )
    .unwrap();
    let native = card.native.clone().unwrap();
    let agents = Agents {
        home: "/Users/a".into(),
        path: "/usr/bin".into(),
        labels: "t.".into(),
        logs: "/Users/a/k".into(),
        podman: Ok("/opt/podman/bin/podman".into()),
        arch: "aarch64".into(),
        rosetta: Ok(()),
    };
    let text = agent(&Name::new("a").unwrap(), &native, &agents);
    // Keeper's own, byte for byte: nothing where an agent of images says
    // how long a stop may take.
    assert!(
        text.contains("<key>KeepAlive</key><true/>\n  <key>Nice</key>"),
        "{text}"
    );
    for part in [
        "<key>Label</key><string>t.a</string>",
        "<key>Program</key><string>/Users/a/bin/run</string>",
        "<string>&lt;x&gt;</string>",
        "<key>WorkingDirectory</key><string>/Users/a</string>",
        "<string>/Users/a/k/a/program.log</string>",
    ] {
        assert!(text.contains(part), "{part} in\n{text}");
    }
}

/// A Mac's images agent runs `podman run` attached, no shell; launchd waits out its stop. Planted: door on every
/// address; grace alone as ExitTimeOut.
#[test]
fn a_mac_agent_of_images_runs_its_container_attached_in_podman() {
    let card = Card::parse(
        "services:\n  web:\n    image: docker.io/library/nginx:1@sha256:d12aed7e35981dfe259b60fbfee77d23a19b5898a7a31dca298d18b47b7b5776\n    ports: [80:80/tcp]\n    volumes: [data:/srv]\n    environment: { GREETING: '<hi>' }\n    command: [nginx, -g, 'daemon off;']\nvolumes:\n  data: {}\nx-svrngs:\n  title: a\n  about: A page\n  door: { port: 80, protocol: http }\n  state: [data]\n",
    )
    .unwrap();
    let images = Images::of(card, 9000, false).unwrap();
    let rules = Rules {
        memory: Some(Memory::parse("1g").unwrap()),
        ..Rules::default()
    };
    let agents = Agents {
        home: "/Users/a".into(),
        path: "/usr/bin".into(),
        labels: "t.".into(),
        logs: "/Users/a/k".into(),
        podman: Ok("/opt/podman/bin/podman".into()),
        arch: "aarch64".into(),
        rosetta: Ok(()),
    };
    let text = images_agent(&Name::new("a").unwrap(), &images, &rules, &agents);
    let args = "<string>podman</string><string>run</string><string>--rm</string><string>--replace</string><string>--name</string><string>a-web</string><string>--label=svrngs.keep=a</string><string>--publish=127.0.0.1:9000:80/tcp</string>";
    for part in [
        "<key>Label</key><string>t.a</string>",
        "<key>Program</key><string>/opt/podman/bin/podman</string>",
        args,
        "<string>--volume=a-data:/srv</string>",
        "<string>--env=GREETING=&lt;hi&gt;</string>",
        "<string>--memory=1073741824</string><string>--memory-swap=1073741824</string>",
        "<string>--</string><string>docker.io/library/nginx:1@sha256:d12aed7e35981dfe259b60fbfee77d23a19b5898a7a31dca298d18b47b7b5776</string><string>nginx</string><string>-g</string><string>daemon off;</string>",
        "<key>KeepAlive</key><true/>\n  <key>ExitTimeOut</key><integer>40</integer>\n",
    ] {
        assert!(text.contains(part), "{part} in\n{text}");
    }
}

/// Each file whole, byte for byte: changed text restarts its program (`takes`) and asks a lend again (job.rs `runs`).
/// Planted: `Nice=11` in `container`.
#[test]
fn every_file_rendered_is_the_one_pinned() {
    use svrngs_keeper::rules::{Cores, First};
    let full = "services:\n  web:\n    image: docker.io/library/nginx:1@sha256:d12aed7e35981dfe259b60fbfee77d23a19b5898a7a31dca298d18b47b7b5776\n    ports: [80:80/tcp]\n    volumes: [data:/srv, /cache]\n    environment: { GREETING: 'say \"100%\" <hi> $HOME' }\n    user: '1000'\n    working_dir: /srv\n    platform: linux/amd64\n    entrypoint: [/bin/sh, -c]\n    command: [nginx, -g, 'daemon off;']\n    healthcheck:\n      test: [CMD, wget, -q, 'http://127.0.0.1:80/']\n      interval: 1s\n      retries: 3\nvolumes:\n  data: {}\nx-svrngs:\n  title: a\n  about: A page\n  door: { port: 80, protocol: http }\n  state: [data]\n";
    let native = "x-svrngs:\n  title: a\n  about: Run\n  door: { port: 8080, protocol: http }\n  state: []\n  native: { command: [~/bin/run, '<x>', '100%'], folder: '~/srv' }\n";
    let rules = Rules {
        first: First::Off,
        cores: Some(Cores::parse("1.5").unwrap()),
        memory: Some(Memory::parse("1g").unwrap()),
    };
    let program = |text: &str, images: bool, rules: Rules, want: Want, boot: Boot| Program {
        source: match images {
            true => Source::Images {
                images: Images::of(Card::parse(text).unwrap(), 9000, false).unwrap(),
                from: None,
                when_stopped: None,
            },
            false => Source::Native(super::super::Native::of(Card::parse(text).unwrap()).unwrap()),
        },
        rules,
        boot,
        want,
        origin: super::super::Origin("a test".into()),
    };
    let systemd = Host::Systemd {
        containers: Ok(()),
        slice: None,
        weighted: false,
        occupied: false,
        lingers: None,
    };
    let mac = Host::Launchd(Agents {
        home: "/Users/a".into(),
        path: "/usr/bin:/bin".into(),
        labels: "t.svrngs-keeper-".into(),
        logs: "/Users/a/k".into(),
        podman: Ok("/opt/podman/bin/podman".into()),
        arch: "aarch64".into(),
        rosetta: Ok(()),
    });
    let run = Want::Running { starts: 1 };
    let name = Name::new("a").unwrap();
    let cases = [
        (
            program(native, false, Rules::default(), run, Boot::AtLogin),
            &systemd,
            include_str!("golden/native.service.txt"),
        ),
        (
            program(native, false, rules, run, Boot::AtBoot),
            &systemd,
            include_str!("golden/native-ruled.service.txt"),
        ),
        (
            program(full, true, rules, run, Boot::AtLogin),
            &systemd,
            include_str!("golden/images.container.txt"),
        ),
        (
            program(full, true, Rules::default(), Want::Stopped, Boot::WhenAsked),
            &systemd,
            include_str!("golden/images-stopped.container.txt"),
        ),
        (
            program(native, false, rules, run, Boot::AtLogin),
            &mac,
            include_str!("golden/native.plist.txt"),
        ),
        (
            program(full, true, rules, run, Boot::AtLogin),
            &mac,
            include_str!("golden/images.plist.txt"),
        ),
    ];
    for (program, host, pinned) in cases {
        assert_eq!(
            text(&name, &program, host),
            pinned,
            "{program:?} on {host:?}"
        );
    }
    assert_eq!(SLICE, include_str!("golden/kept.slice.txt"));
}
