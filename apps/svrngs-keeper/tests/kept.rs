//! `svrngs-keeper keep`, `list`, `stop`, `start` and `remove`, against a
//! stand-in `systemctl`, `loginctl` and `journalctl` that record every argv, as host-kit's
//! own tests drive its install (src/systemd/tests.rs). The real units are
//! proved on a host by `tests/host.sh`. Unix's: Windows keeps nothing yet
//! (tests/windows.rs).
#![cfg(unix)]

use std::fs::File;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use svrngs_keeper::card::Card;
use svrngs_keeper::kept::{
    self, Boot, KeptError, Places, Refreshed, Row, Ruled, Running, Starts, Status, Stopped, Stored, Took,
};
use svrngs_keeper::podman::{Podman, Runs};
use svrngs_keeper::rules::{Change, First, Refusal, Rule, Rules, Under};
use svrngs_keeper::runtime::Name;
use svrngs_keeper::systemd::SystemdUser;
use svrngs_keeper::unit;

const CODER: &str = r#"x-svrngs:
  title: Coder
  about: llama-server with qwen2.5-7b
  door: { port: 8101, protocol: http }
  state: []
  native:
    command: [/usr/bin/llama-server, -m, ~/models/q.gguf, --alias, "50% \"$HOME\" \\n", --port, 8101]
    folder: ~/models
    environment: [HIP_VISIBLE_DEVICES]
"#;

const SHOW: &str =
    "--user show svrngs-keeper-coder.service -p LoadState,FragmentPath,DropInPaths,NeedDaemonReload,ActiveState";
const ABSENT: &str = "--user show svrngs-keeper-coder.service -p LoadState";
/// The slice's weight, asked of systemd before anything starts in it.
const WEIGHT: &str = "--user show kept.slice -p CPUWeight";
const RELOAD: &str = "--user daemon-reload";
/// What a running unit holds, asked after a memory size is set or lowered.
const HELD: &str = "--user show svrngs-keeper-coder.service -P MemoryCurrent";
/// The run a running unit is, asked when a start it may owe is noted or
/// judged.
const RUN: &str = "--user show svrngs-keeper-coder.service -P InvocationID";

/// The unit `CODER` renders to, every word quoted and escaped.
const CODER_UNIT: &str = r#"[Unit]
Description=coder, kept by svrngs-keeper
StartLimitIntervalSec=60
StartLimitBurst=4

[Service]
Nice=10
Slice=kept.slice
OOMScoreAdjust=1000
OOMPolicy=kill
WorkingDirectory=%h/models
ExecStart="/usr/bin/llama-server" "-m" "%h/models/q.gguf" "--alias" "50%% \"$$HOME\" \\n" "--port" "8101"
PassEnvironment=HIP_VISIBLE_DEVICES
Restart=on-failure
RestartSec=2
# A program that dies of the SIGTERM a stop sends may exit 143: a stop.
SuccessExitStatus=143

[Install]
WantedBy=default.target
"#;

struct Here {
    _dir: tempfile::TempDir,
    root: PathBuf,
    systemd: SystemdUser,
    places: Places,
    _guard: File,
}

impl Here {
    fn new() -> Here {
        // Serialize fixtures on this test binary's inode. Otherwise a child
        // can inherit another fixture's writable script fd before exec,
        // making Linux briefly refuse to execute that script (ETXTBSY).
        let guard = File::open(std::env::current_exe().unwrap()).unwrap();
        guard.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let log = root.join("argv.log");
        let systemctl = root.join("systemctl");
        let places = Places::of(&root.join("home"), None, None);
        std::fs::write(
            &systemctl,
            format!(
                "#!/bin/sh\necho \"$@\" >> {log}\n\
                 if [ \"$2\" = show ] && [ \"$4\" = -P ]; then cat {root}/\"$5\" 2>/dev/null; exit 0; fi\n\
                 if [ \"$2\" = show ] && [ \"$3\" = kept.slice ]; then\n\
                   if [ -s {read} ]; then cat {read}; else echo 'CPUWeight=[not set]'; fi; exit 0\n\
                 elif [ \"$2\" = daemon-reload ] && [ ! -f {root}/deaf ]; then\n\
                   grep '^CPUWeight=' '{units}/kept.slice' > {read} 2>/dev/null || rm -f {read}\n\
                   rm -f {root}/*.unread\n\
                   for f in {root}/*.at-reload; do [ -f \"$f\" ] && mv \"$f\" \"${{f%.at-reload}}.show\"; done\n\
                 fi\n\
                 if [ \"$2\" = show ]; then\n\
                   if [ -f '{units}'/\"$3\" ]; then\n\
                     if [ -f {root}/foreign ]; then path='{root}/foreign'; else path='{units}'/\"$3\"; fi\n\
                     if [ -f {root}/\"$3\".unread ]; then unread=yes; else unread=no; fi\n\
                     printf 'LoadState=loaded\nFragmentPath=%s\nNeedDaemonReload=%s\n' \"$path\" \"$unread\"\n\
                     if [ -f {root}/\"$3\".show ]; then cat {root}/\"$3\".show; fi\n\
                     if [ -f {show} ]; then cat {show}; fi\n\
                   else echo LoadState=not-found; fi\n\
                 elif [ \"$2\" = disable ] && [ -f {root}/refuse-stop ]; then exit 1\n\
                 elif [ \"$2\" = restart ] || [ \"$2\" = try-restart ]; then\n\
                   if [ -f {root}/refuse-restart ]; then exit 1; fi\n\
                   echo \"run-$$\" > {root}/InvocationID\n\
                 fi\nexit 0\n",
                log = log.display(),
                read = root.join("slice-read").display(),
                show = root.join("show.txt").display(),
                root = root.display(),
                units = places.units.display()
            ),
        )
        .unwrap();
        // The slice as the manager last read it is the file `slice-read`,
        // which a `daemon-reload` writes from the slice's file unless the
        // file `deaf` is there; with none, the slice has no weight set.
        // One property asked alone (`show <unit> -P <property>`) is the
        // file named for it, and nothing said where there is none.
        // A unit is loaded from its own file, or from `foreign`. What the
        // manager says of one unit alone is the file `<unit>.show`, before
        // `show.txt`, which is said of every unit; and it has a unit's
        // file still to read while `<unit>.unread` is there, until a
        // `daemon-reload` it hears; and from that reload on it says of the
        // unit what the file `<unit>.at-reload` holds. The run a unit is
        // (`-P InvocationID`) is the file `InvocationID`, a new one at each
        // `restart` or `try-restart`, unless `refuse-restart` refuses it.
        // Linger is the file `lingers`, as `enable-linger` leaves it.
        let loginctl = root.join("loginctl");
        std::fs::write(
            &loginctl,
            format!(
                "#!/bin/sh\necho \"$@\" >> {root}/loginctl.log\n\
                 case \"$1\" in\n\
                 show-user) if [ -e {root}/lingers ]; then echo Linger=yes; else echo Linger=no; fi ;;\n\
                 enable-linger) touch {root}/lingers ;;\n\
                 esac\nexit 0\n",
                root = root.display()
            ),
        )
        .unwrap();
        std::fs::write(root.join("lingers"), "").unwrap();
        std::fs::write(root.join("InvocationID"), "first\n").unwrap();
        // The journal is the file `journal.txt`, printed as it is; with
        // none, a journal that cannot be read, as its own program says it.
        let journalctl = root.join("journalctl");
        std::fs::write(
            &journalctl,
            format!(
                "#!/bin/sh\necho \"$@\" >> {root}/journalctl.log\n\
                 if [ -f {root}/journal.txt ]; then cat {root}/journal.txt; exit 0; fi\n\
                 echo 'No journal files were opened due to insufficient permissions.' >&2\nexit 1\n",
                root = root.display()
            ),
        )
        .unwrap();
        for p in [&systemctl, &loginctl, &journalctl] {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        Here {
            _dir: dir,
            systemd: SystemdUser::at(systemctl, loginctl, journalctl),
            root,
            places,
            _guard: guard,
        }
    }

    /// Every argv systemctl was given since the last call.
    fn argv(&self) -> Vec<String> {
        let log = self.root.join("argv.log");
        let argv = std::fs::read_to_string(&log).unwrap_or_default();
        let _ = std::fs::remove_file(&log);
        argv.lines().map(str::to_string).collect()
    }

    fn unit(&self) -> PathBuf {
        self.places.units.join("svrngs-keeper-coder.service")
    }

    fn keep(&self, text: &str) -> Result<kept::Kept, KeptError> {
        kept::keep(&self.systemd, &self.places, text, None, || Boot::Lingers)
    }

    /// `svrngs-keeper rules coder`, with each rule's word as typed.
    fn rule(&self, first: Option<&str>, cores: Option<&str>, memory: Option<&str>) -> Result<Ruled, KeptError> {
        let change = Change::parse(first, cores, memory).unwrap();
        kept::rules_kept(&self.systemd, &self.places, "coder", &change).map(|kept| kept.expect("coder is kept"))
    }

    /// What systemd says of coder's unit from now on.
    fn active(&self, state: &str) {
        std::fs::write(self.root.join("show.txt"), format!("ActiveState={state}\n")).unwrap();
        self.argv();
    }

    /// What systemd says coder's unit holds of memory from now on.
    fn holds(&self, said: &str) {
        std::fs::write(self.root.join("MemoryCurrent"), format!("{said}\n")).unwrap();
    }

    /// What the journal holds of coder's unit from now on: an entry for
    /// each of `results`, oldest first, as `journalctl -o json
    /// --output-fields=UNIT_RESULT` prints them, each after an entry about
    /// the unit that is no stop and so has no result.
    fn journal(&self, results: &[&str]) {
        let entry = |n: usize, result: Option<&str>| {
            let result = result.map_or_else(String::new, |r| format!(",\"UNIT_RESULT\":\"{r}\""));
            format!(
                "{{\"__CURSOR\":\"s=5f0c;i={n:x}\",\"__REALTIME_TIMESTAMP\":\"17965{n:011}\",\
                 \"__MONOTONIC_TIMESTAMP\":\"{n}\",\"_BOOT_ID\":\"8d1f6f0c2b7e4c0f9d5a3e1b7c9d2f40\"{result}}}\n"
            )
        };
        let lines = results.iter().enumerate();
        let text: String = lines
            .flat_map(|(n, result)| [entry(2 * n, None), entry(2 * n + 1, Some(result))])
            .collect();
        std::fs::write(self.root.join("journal.txt"), text).unwrap();
        self.asked_journal();
    }

    /// Every argv journalctl was given since the last call.
    fn asked_journal(&self) -> Vec<String> {
        let log = self.root.join("journalctl.log");
        let argv = std::fs::read_to_string(&log).unwrap_or_default();
        let _ = std::fs::remove_file(&log);
        argv.lines().map(str::to_string).collect()
    }

    /// What systemd shows of coder's unit from now on, for `list`.
    fn shows(&self, active: &str, result: &str, restarts: u32) {
        let show = format!(
            "LoadState=loaded\nActiveState={active}\nResult={result}\nNRestarts={restarts}\nUnitFileState=enabled\n\
             ActiveEnterTimestamp=Thu 2026-12-03 11:20:05 PST\n"
        );
        std::fs::write(self.root.join("show.txt"), show).unwrap();
    }

    /// `list`'s one row, coder's, and what was traced at debug reading it.
    fn listed(&self) -> (Row, String) {
        let (rows, traced) = traced(|| kept::list(&self.systemd, &self.places).unwrap());
        let [row] = <[Row; 1]>::try_from(rows).unwrap();
        (row, traced)
    }

    fn rules_file(&self) -> PathBuf {
        self.places.data.join("coder/rules.json")
    }

    /// An account that doesn't linger.
    fn not_lingering(self) -> Here {
        std::fs::remove_file(self.root.join("lingers")).unwrap();
        self
    }

    /// Ask as `keep` does, answering `answer` (`None`: no terminal), and
    /// keep `CODER` with what it answered: the questions asked, the answer,
    /// and whether linger was turned on.
    fn keep_answering(&self, answer: Option<bool>) -> (Vec<String>, Boot, bool) {
        let before: &[&str] = if self.unit().exists() {
            &[SHOW, WEIGHT]
        } else {
            &[ABSENT, WEIGHT, RELOAD, WEIGHT]
        };
        let mut asked = Vec::new();
        let boot = kept::boot(&self.systemd, |q| {
            asked.push(q.to_string());
            answer
        });
        let _ = std::fs::remove_file(self.root.join("loginctl.log"));
        let kept_with = boot.clone();
        kept::keep(&self.systemd, &self.places, CODER, None, || kept_with).unwrap();
        let loginctl = std::fs::read_to_string(self.root.join("loginctl.log")).unwrap_or_default();
        let turned_on = loginctl.lines().any(|l| l.starts_with("enable-linger "));
        let after = [RELOAD, SHOW, "--user enable --now svrngs-keeper-coder.service"];
        assert_eq!(
            self.argv(),
            [before, &after].concat(),
            "the unit is enabled whatever the answer"
        );
        (asked, boot, turned_on)
    }
}

/// What was traced at debug while `f` ran, on this thread.
fn traced<T>(f: impl FnOnce() -> T) -> (T, String) {
    #[derive(Clone)]
    struct Sink(std::sync::mpsc::Sender<Vec<u8>>);
    impl std::io::Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let _ = self.0.send(bytes.to_vec());
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let (to, written) = std::sync::mpsc::channel();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_ansi(false)
        .with_writer(move || Sink(to.clone()))
        .finish();
    let out = tracing::subscriber::with_default(subscriber, f);
    let text = String::from_utf8_lossy(&written.try_iter().flatten().collect::<Vec<u8>>()).into_owned();
    (out, text)
}

fn body(unit: &Path) -> String {
    let text = std::fs::read_to_string(unit).unwrap();
    text.lines().skip(2).map(|l| format!("{l}\n")).collect()
}

#[test]
fn places_follow_xdg_and_default_under_home() {
    let p = Places::of(Path::new("/h"), None, Some(""));
    assert_eq!(p.data, Path::new("/h/.local/share/svrngs-keeper"));
    assert_eq!(p.units, Path::new("/h/.config/systemd/user"));
    let p = Places::of(Path::new("/h"), Some("/d"), Some("/c"));
    assert_eq!(
        (p.data.as_path(), p.units.as_path()),
        (Path::new("/d/svrngs-keeper"), Path::new("/c/systemd/user"))
    );
}

#[test]
fn a_name_is_the_title_made_plain() {
    assert_eq!(kept::name_of("Coder"), "coder");
    assert_eq!(kept::name_of("  Sam's model: 7B!"), "sam-s-model-7b");
}

#[test]
fn keep_stores_the_card_writes_its_unit_and_enables_it_now() {
    let here = Here::new();
    let kept = here.keep(CODER).unwrap();
    assert_eq!(
        (kept.name.as_str(), kept.unit.as_str(), kept.port, &kept.stored),
        ("coder", "svrngs-keeper-coder.service", 8101, &Stored::New)
    );
    assert_eq!(body(&here.unit()), CODER_UNIT);
    let head = std::fs::read_to_string(here.unit()).unwrap();
    let version = blake3::hash(CODER.as_bytes()).to_hex().to_string();
    assert!(
        head.starts_with(&format!(
            "# svrngs-keeper keeps coder from its card, version {version}.\n"
        )),
        "{head}"
    );
    assert_eq!(
        std::fs::read_to_string(here.places.data.join("coder/compose.yaml")).unwrap(),
        CODER
    );
    // The first keep here: the slice's file is new to the manager, so it
    // is told to read it and asked again before the unit is written.
    assert_eq!(
        here.argv(),
        [
            ABSENT,
            WEIGHT,
            RELOAD,
            WEIGHT,
            RELOAD,
            SHOW,
            "--user enable --now svrngs-keeper-coder.service"
        ]
    );
}

/// A renamed process's copy starts under its own name: systemd's `@` gives
/// the word after the program as its first argument.
#[test]
fn an_argv0_is_the_word_after_the_program() {
    let here = Here::new();
    let card = CODER.replace("    folder: ~/models\n", "    argv0: coder-py\n    folder: ~/models\n");
    here.keep(&card).unwrap();
    let exec = body(&here.unit())
        .lines()
        .find(|l| l.starts_with("ExecStart="))
        .unwrap()
        .to_string();
    assert!(
        exec.starts_with(r#"ExecStart=@"/usr/bin/llama-server" "coder-py" "-m" "%h/models/q.gguf""#),
        "{exec}"
    );
}

#[test]
fn keep_twice_resets_nothing() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.argv();
    let card = here.places.data.join("coder/compose.yaml");
    let written = std::fs::metadata(&card).unwrap().modified().unwrap();
    let again = here.keep(CODER).unwrap();
    assert_eq!(again.stored, Stored::Same);
    assert_eq!(
        here.argv(),
        [
            SHOW,
            WEIGHT,
            RELOAD,
            SHOW,
            "--user enable --now svrngs-keeper-coder.service"
        ],
        "no restart: enable --now leaves a running unit as it is"
    );
    assert_eq!(std::fs::metadata(&card).unwrap().modified().unwrap(), written);
    assert!(!here.places.data.join("coder/previous.yaml").exists());
}

#[test]
fn a_new_card_keeps_the_one_before_and_starts_again_from_it() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.argv();
    let changed = CODER.replace("--port, 8101", "--port, 8101, -c, 4096");
    let kept = here.keep(&changed).unwrap();
    let previous = here.places.data.join("coder/previous.yaml");
    assert_eq!(
        kept.stored,
        Stored::Changed {
            previous: previous.clone(),
            restarted: true
        }
    );
    assert_eq!(std::fs::read_to_string(&previous).unwrap(), CODER);
    assert!(body(&here.unit()).contains(r#""--port" "8101" "-c" "4096""#));
    assert_eq!(
        here.argv(),
        [
            SHOW,
            WEIGHT,
            RELOAD,
            SHOW,
            "--user enable --now svrngs-keeper-coder.service",
            "--user restart svrngs-keeper-coder.service"
        ]
    );
    // Its words alone changed, and so did its version, which the unit names
    // (the grant that renews its lend binds to it): it starts again.
    let reworded = changed.replace("qwen2.5-7b", "qwen2.5-7b, longer");
    let kept = here.keep(&reworded).unwrap();
    assert_eq!(
        kept.stored,
        Stored::Changed {
            previous,
            restarted: true
        }
    );
}

#[test]
fn keep_refuses_a_card_of_images_and_writes_nothing() {
    let here = Here::new();
    let images = include_str!("../../give/cards/factorio/compose.yaml");
    match here.keep(images) {
        Err(KeptError::NotNative(title)) => assert_eq!(title, "Factorio"),
        other => panic!("expected NotNative, got {other:?}"),
    }
    assert!(!here.places.data.exists() && !here.places.units.exists());
    assert!(here.argv().is_empty());
}

#[test]
fn stop_and_start_last_past_a_boot() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.argv();
    assert_eq!(
        kept::stop(&here.systemd, &here.places, "coder").unwrap().as_str(),
        "coder"
    );
    assert_eq!(here.argv(), [SHOW, "--user disable --now svrngs-keeper-coder.service"]);
    std::fs::write(here.root.join("show.txt"), "ActiveState=failed\n").unwrap();
    kept::start(&here.systemd, &here.places, "coder").unwrap();
    assert_eq!(
        here.argv(),
        [
            SHOW,
            WEIGHT,
            "--user reset-failed svrngs-keeper-coder.service",
            "--user enable --now svrngs-keeper-coder.service"
        ]
    );
}

#[test]
fn remove_deletes_the_unit_and_leaves_the_card() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.argv();
    let dir = kept::remove(&here.systemd, &here.places, "coder").unwrap();
    assert_eq!(dir, here.places.data.join("coder"));
    assert!(!here.unit().exists());
    assert_eq!(std::fs::read_to_string(dir.join("compose.yaml")).unwrap(), CODER);
    assert_eq!(
        here.argv(),
        [
            SHOW,
            "--user disable --now svrngs-keeper-coder.service",
            "--user daemon-reload"
        ]
    );
    std::fs::write(here.root.join("show.txt"), "").unwrap();
    let rows = kept::list(&here.systemd, &here.places).unwrap();
    assert!(
        matches!(&rows[..], [Row::Removed { name, .. }] if name == "coder"),
        "{rows:?}"
    );
}

#[test]
fn what_is_not_kept_is_refused_before_systemd_is_asked() {
    let here = Here::new();
    for name in ["coder", "../etc", "Coder"] {
        assert!(matches!(
            kept::stop(&here.systemd, &here.places, name),
            Err(KeptError::NotKept(_))
        ));
    }
    assert!(here.argv().is_empty());
}

#[test]
fn the_saved_unit_must_match_the_loaded_registration() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.argv();
    std::fs::write(here.root.join("foreign"), "another configuration").unwrap();
    assert!(kept::start(&here.systemd, &here.places, "coder").is_err());
    assert!(kept::remove(&here.systemd, &here.places, "coder").is_err());
    assert_eq!(here.argv(), [SHOW, SHOW]);
    assert!(here.unit().is_file());
    std::fs::remove_file(here.root.join("foreign")).unwrap();
    std::fs::write(here.root.join("show.txt"), "DropInPaths=/another/setup.conf\n").unwrap();
    assert!(kept::restart(&here.systemd, &here.places, "coder").is_err());
    assert_eq!(here.argv(), [SHOW]);
}

#[test]
fn an_edited_unit_is_not_started_and_a_failed_stop_keeps_its_setup() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.argv();
    let saved = std::fs::read_to_string(here.unit()).unwrap();
    std::fs::write(here.unit(), saved.replace("Nice=10", "Nice=11")).unwrap();
    assert!(kept::start(&here.systemd, &here.places, "coder").is_err());
    assert!(here.argv().is_empty());
    std::fs::write(here.unit(), &saved).unwrap();
    std::fs::write(here.root.join("refuse-stop"), "").unwrap();
    assert!(kept::remove(&here.systemd, &here.places, "coder").is_err());
    assert_eq!(here.argv(), [SHOW, "--user disable --now svrngs-keeper-coder.service"]);
    assert_eq!(std::fs::read_to_string(here.unit()).unwrap(), saved);
}

/// A unit an older Keeper wrote, before the seal and so before the slice
/// and what goes first for memory, is still its own: it starts, and the
/// next keep puts it behind its person's own work.
#[test]
fn a_unit_kept_before_the_seal_and_the_slice_is_still_its_own() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    let now = std::fs::read_to_string(here.unit()).unwrap();
    let first = "Slice=kept.slice\nOOMScoreAdjust=1000\nOOMPolicy=kill\n";
    let older = now.replace(first, "");
    assert_ne!(older, now);
    std::fs::write(here.unit(), older).unwrap();
    std::fs::remove_file(here.places.data.join("coder/unit.hash")).unwrap();
    kept::start(&here.systemd, &here.places, "coder").unwrap();
    here.keep(CODER).unwrap();
    assert_eq!(body(&here.unit()), CODER_UNIT);
    assert_eq!(
        here.argv().last().unwrap(),
        "--user restart svrngs-keeper-coder.service"
    );
}

/// Every kept unit runs in one slice of the least weight, its file beside
/// the units: a keep writes it, and writes it again when it is changed or
/// gone. Removing the program leaves it.
#[test]
fn keep_writes_the_slice_its_unit_names_and_puts_it_right() {
    let here = Here::new();
    let slice = here.places.units.join("kept.slice");
    let read = || std::fs::read_to_string(&slice).unwrap();
    here.keep(CODER).unwrap();
    let text = read();
    let said: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
    assert_eq!(said, ["[Slice]", "CPUWeight=1", "IOWeight=1"]);
    std::fs::write(&slice, text.replace("CPUWeight=1", "CPUWeight=100")).unwrap();
    here.keep(CODER).unwrap();
    assert_eq!(read(), text, "a changed slice is written again");
    std::fs::remove_file(&slice).unwrap();
    here.keep(CODER).unwrap();
    assert_eq!(read(), text, "a missing slice is written again");
    kept::remove(&here.systemd, &here.places, "coder").unwrap();
    assert_eq!(read(), text);
}

/// A start and a restart put the slice's file back as a keep does, gone or
/// changed, and judge the slice by what systemd says of it, not by the
/// file: else systemd makes the slice the unit names at its default
/// weight, and what is kept no longer steps back. The manager is told to
/// read its files again only when its answer is not the weight, whatever
/// was or was not written: a file that is right and was never read (one
/// written whose reload failed) is read now.
#[test]
fn start_and_restart_put_the_slice_right_by_what_systemd_says() {
    let here = Here::new();
    let slice = here.places.units.join("kept.slice");
    let read = here.root.join("slice-read");
    here.keep(CODER).unwrap();
    let text = std::fs::read_to_string(&slice).unwrap();
    let changed = text.replace("CPUWeight=1", "CPUWeight=50");
    let verbs = [
        ("start", "--user enable --now svrngs-keeper-coder.service"),
        ("restart", "--user try-restart svrngs-keeper-coder.service"),
    ];
    // The file as it is left, what systemd says of the slice, and whether
    // that asks a reload.
    let gaps = [
        (None, None, true),
        (Some(&changed), Some("CPUWeight=50\n"), true),
        (Some(&text), None, true),
        (Some(&text), Some("CPUWeight=1\n"), false),
        (None, Some("CPUWeight=1\n"), false),
    ];
    for (verb, asks) in verbs {
        for (file, says, reloads) in gaps {
            match file {
                None => std::fs::remove_file(&slice).unwrap(),
                Some(left) => std::fs::write(&slice, left).unwrap(),
            }
            match says {
                None => drop(std::fs::remove_file(&read)),
                Some(says) => std::fs::write(&read, says).unwrap(),
            }
            here.argv();
            match verb {
                "start" => kept::start(&here.systemd, &here.places, "coder").unwrap(),
                _ => kept::restart(&here.systemd, &here.places, "coder").unwrap(),
            };
            let now = std::fs::read_to_string(&slice).unwrap_or_default();
            assert_eq!(now, text, "{verb}: the slice file, left {file:?}");
            let reload: &[&str] = if reloads { &[RELOAD, WEIGHT] } else { &[] };
            let asked = [&[SHOW, WEIGHT], reload, &[asks]].concat();
            assert_eq!(
                here.argv(),
                asked,
                "{verb}, the slice file left {file:?}, systemd saying {says:?}"
            );
        }
    }
}

/// A slice systemd still does not give its weight after a reload keeps
/// and starts nothing: something else sets it, and what is kept would run
/// beside its person's own work with nothing said. The refusal says what
/// systemd says, and the command that shows what sets it.
#[test]
fn a_slice_without_its_weight_after_a_reload_starts_nothing() {
    let here = Here::new();
    std::fs::write(here.root.join("deaf"), "").unwrap();
    let refused = |r: Result<(), KeptError>, says: &str| match r {
        Err(KeptError::Slice { said }) => {
            assert_eq!(said, says);
            let why = KeptError::Slice { said }.to_string();
            assert!(
                why.starts_with(&format!(
                    "kept.slice should have CPUWeight=1, and after reading its file again systemd says {says}, so nothing was started"
                )) && why.ends_with("systemctl --user cat kept.slice"),
                "{why}"
            );
        }
        other => panic!("expected the slice's refusal, got {other:?}"),
    };
    refused(here.keep(CODER).map(drop), "CPUWeight=[not set]");
    assert_eq!(here.argv(), [ABSENT, WEIGHT, RELOAD, WEIGHT]);
    assert!(
        !here.unit().exists() && !here.places.data.exists(),
        "a keep refused for its slice writes no unit and no card"
    );
    std::fs::remove_file(here.root.join("deaf")).unwrap();
    here.keep(CODER).unwrap();
    std::fs::write(here.root.join("deaf"), "").unwrap();
    std::fs::write(here.root.join("slice-read"), "CPUWeight=100\n").unwrap();
    here.argv();
    for verb in [kept::start, kept::restart] {
        refused(verb(&here.systemd, &here.places, "coder").map(drop), "CPUWeight=100");
        assert_eq!(here.argv(), [SHOW, WEIGHT, RELOAD, WEIGHT], "nothing is started");
    }
}

#[test]
fn list_reads_each_kept_card_from_systemd() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    std::fs::write(
        here.root.join("show.txt"),
        "LoadState=loaded\nActiveState=active\nResult=success\nNRestarts=1\nUnitFileState=enabled\n\
         ActiveEnterTimestamp=Sun 2026-11-22 09:14:03 PST\n",
    )
    .unwrap();
    here.argv();
    let rows = kept::list(&here.systemd, &here.places).unwrap();
    assert_eq!(
        rows,
        [Row::Kept {
            name: "coder".into(),
            port: 8101,
            status: Status {
                running: Running::Since(Some("09:14".into())),
                starts: Starts::AtBoot,
                restarts: 1,
                stopped: None,
            },
            rules: Rules::default(),
            typed: Rules::default().typed(),
            can: &[Rule::First, Rule::Cores, Rule::Memory],
        }]
    );
    assert_eq!(
        rows[0].to_string(),
        "coder   running since 09:14 · starts when this computer starts · 1 restart · port 8101"
    );
    assert_eq!(
        here.argv(),
        [
            SHOW,
            "--user show svrngs-keeper-coder.service -p LoadState,ActiveState,Result,NRestarts,UnitFileState,ActiveEnterTimestamp"
        ]
    );
}

#[test]
fn status_reads_every_state_it_names_and_refuses_the_rest() {
    let show = |active: &str, file: &str| {
        format!("LoadState=loaded\nActiveState={active}\nResult=start-limit-hit\nNRestarts=4\nUnitFileState={file}\n")
    };
    let s = kept::status(&show("failed", "enabled"), Ok(false)).unwrap();
    assert_eq!(
        (s.running, s.starts, s.restarts, s.stopped),
        (Running::Failed("start-limit-hit".into()), Starts::AtLogin, 4, None)
    );
    // Stopped by the kernel for memory, in systemd's own word for it.
    let killed = show("failed", "enabled").replace("start-limit-hit", "oom-kill");
    let s = kept::status(&killed, Ok(false)).unwrap();
    assert_eq!(
        (s.running, s.stopped),
        (Running::Failed("oom-kill".into()), Some(Stopped::Memory))
    );
    let s = kept::status(&show("inactive", "disabled"), Ok(true)).unwrap();
    assert_eq!((s.running, s.starts), (Running::Stopped, Starts::ByHand));
    let s = kept::status(&show("activating", "enabled"), Err("no logind".into())).unwrap();
    assert_eq!(
        (s.running, s.starts),
        (Running::Starting, Starts::Enabled("no logind".into()))
    );
    // Never a guess: what systemd did not say is said, not defaulted.
    assert!(kept::status("LoadState=not-found\n", Ok(true)).is_err());
    assert!(kept::status(&show("maintenance", "enabled"), Ok(true)).is_err());
    assert!(kept::status(&show("active", "enabled").replace("NRestarts=4\n", ""), Ok(true)).is_err());
}

#[test]
fn a_yes_turns_linger_on_and_it_starts_when_this_computer_starts() {
    let here = Here::new().not_lingering();
    let (asked, boot, turned_on) = here.keep_answering(Some(true));
    assert_eq!(asked, [kept::LINGER_ASK]);
    assert_eq!((&boot, turned_on), (&Boot::TurnOn, true));
    assert!(boot.starts().contains("when this computer starts"), "{}", boot.starts());
    // The line after a keep is read again, and says the same.
    let after = Boot::read(here.systemd.lingers());
    assert!(
        after.starts().contains("when this computer starts"),
        "{}",
        after.starts()
    );
}

#[test]
fn a_no_leaves_linger_off_and_it_starts_when_you_log_in() {
    let here = Here::new().not_lingering();
    let (asked, boot, turned_on) = here.keep_answering(Some(false));
    assert_eq!((&boot, turned_on), (&Boot::Login { unread: None }, false));
    assert_eq!(asked, [kept::LINGER_ASK]);
    assert!(boot.starts().contains("when you log in"), "{}", boot.starts());
    assert_eq!(here.systemd.lingers(), Ok(false));
    // Still off, so the next keep asks again.
    let (asked, _, _) = here.keep_answering(Some(false));
    assert_eq!(asked, [kept::LINGER_ASK]);
}

#[test]
fn with_no_terminal_to_ask_linger_stays_off() {
    let here = Here::new().not_lingering();
    let (asked, boot, turned_on) = here.keep_answering(None);
    assert_eq!((&boot, turned_on), (&Boot::Login { unread: None }, false));
    assert_eq!(asked, [kept::LINGER_ASK]);
    assert!(boot.starts().contains("when you log in"), "{}", boot.starts());
    assert_eq!(here.systemd.lingers(), Ok(false));
}

#[test]
fn an_account_that_lingers_already_is_not_asked() {
    let here = Here::new();
    let (asked, boot, turned_on) = here.keep_answering(Some(true));
    assert!(asked.is_empty(), "{asked:?}");
    assert_eq!((&boot, turned_on), (&Boot::Lingers, false));
    assert!(boot.starts().contains("when this computer starts"), "{}", boot.starts());
}

/// The unit and the card hold the command, which can hold a key: each file
/// is made its person's alone, and Keeper's folders too, and an older
/// Keeper's open ones are closed at the next keep, though it changes
/// nothing else.
#[test]
fn every_file_it_keeps_is_its_person_s_alone() {
    let here = Here::new();
    let dir = here.places.data.join("coder");
    let files = [here.unit(), dir.join("compose.yaml"), dir.join("unit.hash")];
    let modes = || {
        let at = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let mut seen: Vec<u32> = files.iter().map(|f| at(f)).collect();
        seen.extend([at(&dir), at(&here.places.data)]);
        seen
    };
    here.keep(CODER).unwrap();
    assert_eq!(modes(), [0o600, 0o600, 0o600, 0o700, 0o700]);
    for (path, mode) in files
        .iter()
        .map(|f| (f, 0o644))
        .chain([(&dir, 0o755), (&here.places.data, 0o755)])
    {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }
    assert_eq!(here.keep(CODER).unwrap().stored, Stored::Same);
    assert_eq!(modes(), [0o600, 0o600, 0o600, 0o700, 0o700]);
    let changed = here.keep(&CODER.replace("8101", "8102")).unwrap();
    assert!(matches!(changed.stored, Stored::Changed { .. }));
    let previous = std::fs::metadata(dir.join("previous.yaml")).unwrap();
    assert_eq!(previous.permissions().mode() & 0o777, 0o600);
}

/// The lines a unit holds for the most its person set, where CODER_UNIT has
/// its folder.
const BOUNDED: &str = "CPUQuota=200%\nMemoryMax=2147483648\nMemorySwapMax=0\nWorkingDirectory=%h/models\n";

/// A program's rules are absent until its person sets one, then kept
/// beside its card, only what was set, its person's alone. A native unit
/// takes cores and memory on systemd's reload, the program left running:
/// the unit is rendered again and sealed, and nothing is restarted.
#[test]
fn a_native_program_takes_cores_and_memory_as_it_runs() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.active("active");
    let read = here.rule(None, None, None).unwrap();
    assert_eq!(
        (read.unit.as_deref(), read.rules, read.took),
        (Some("svrngs-keeper-coder.service"), Rules::default(), Took::Read)
    );
    assert_eq!(here.argv(), [SHOW], "reading asks only whose unit it is");
    assert!(!here.rules_file().exists(), "nothing set, so no file");

    here.holds("75497472");
    let set = here.rule(None, Some("2"), Some("2g")).unwrap();
    assert_eq!(set.took, Took::Running);
    assert_eq!(
        std::fs::read_to_string(here.rules_file()).unwrap(),
        "{\"cores\":2,\"memory\":2147483648}\n"
    );
    let mode = std::fs::metadata(here.rules_file()).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    assert_eq!(
        body(&here.unit()),
        CODER_UNIT.replace("WorkingDirectory=%h/models\n", BOUNDED)
    );
    let unit = std::fs::read_to_string(here.unit()).unwrap();
    assert_eq!(
        std::fs::read_to_string(here.places.data.join("coder/unit.hash")).unwrap(),
        blake3::hash(unit.as_bytes()).to_hex().as_str(),
        "the unit is sealed again, so it is still Keeper's own"
    );
    assert_eq!(
        here.argv(),
        [SHOW, WEIGHT, RUN, RELOAD, SHOW, HELD],
        "a reload and no restart: systemd reads the new bounds for the running program, which holds less than its size"
    );
    // Its own again, so a start goes on, and a keep of the same card
    // writes the same unit, rules and all.
    kept::restart(&here.systemd, &here.places, "coder").unwrap();
    assert_eq!(here.keep(CODER).unwrap().stored, Stored::Same);
    assert_eq!(std::fs::read_to_string(here.unit()).unwrap(), unit);
    here.argv();

    let same = here.rule(None, Some("2.0"), None).unwrap();
    assert_eq!((same.took, same.rules), (Took::Same, set.rules));
    assert_eq!(here.argv(), [SHOW], "nothing written, reloaded or restarted");

    let none = here.rule(None, Some("none"), Some("none")).unwrap();
    assert_eq!((none.took, none.rules), (Took::Running, Rules::default()));
    assert_eq!(body(&here.unit()), CODER_UNIT);
    assert_eq!(std::fs::read_to_string(here.rules_file()).unwrap(), "{}\n");
}

/// A memory size set under what a running program already holds is taken
/// by the kernel and leaves the program above it, so the size would not be
/// true until its next start (Fedora, 2026-12-03: holding 72 MB, given 32m,
/// `memory.current 72 MB, memory.max 33554432 … oom_kill 0`, `unit active,
/// restarts 0`). So systemd is asked what it holds once it has read the
/// size: over it, the unit is started again, once; within it, nothing is;
/// and with no number to read, nothing is, and that is its own answer. A
/// size raised or taken away, cores alone, and a program that is not
/// running ask nothing.
#[test]
fn a_memory_size_under_what_a_running_program_holds_starts_it_again() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.active("active");
    let restart = "--user try-restart svrngs-keeper-coder.service";
    let size = |text: &str| svrngs_keeper::rules::Memory::parse(text).unwrap();

    here.holds("75497472");
    let over = here.rule(None, None, Some("32m")).unwrap();
    assert_eq!(over.took, Took::Over(size("32m")));
    assert_eq!(
        here.argv(),
        [SHOW, WEIGHT, RUN, RELOAD, SHOW, HELD, restart],
        "started again once, after systemd read the size and said what the program holds"
    );

    here.holds("20971520");
    let within = here.rule(None, None, Some("24m")).unwrap();
    assert_eq!(within.took, Took::Running);
    assert_eq!(
        here.argv(),
        [SHOW, RUN, WEIGHT, RUN, RELOAD, SHOW, HELD],
        "the start owed before is seen made"
    );
    // Exactly the size is within it: the kernel stops what takes more.
    here.holds("16777216");
    assert_eq!(here.rule(None, None, Some("16m")).unwrap().took, Took::Running);
    here.argv();

    let sizes = ["15m", "14m", "13m", "12m"];
    for (said, most) in ["[not set]", "", "a lot", "18446744073709551615"]
        .into_iter()
        .zip(sizes)
    {
        here.holds(said);
        let untold = here.rule(None, None, Some(most)).unwrap();
        assert_eq!(untold.took, Took::Unmeasured(size(most)), "systemd saying {said:?}");
        assert_eq!(
            here.argv(),
            [SHOW, WEIGHT, RUN, RELOAD, SHOW, HELD],
            "systemd saying {said:?}: nothing is started again on a guess"
        );
    }

    // More room, no size, or cores alone: nothing it could be over.
    here.holds("75497472");
    for (cores, memory) in [(None, Some("2g")), (None, Some("none")), (Some("2"), None)] {
        assert_eq!(here.rule(None, cores, memory).unwrap().took, Took::Running);
        assert_eq!(here.argv(), [SHOW, RELOAD, SHOW], "{cores:?} {memory:?}");
    }
    here.active("inactive");
    assert_eq!(here.rule(None, None, Some("32m")).unwrap().took, Took::NextStart);
    assert_eq!(
        here.argv(),
        [SHOW, RELOAD, SHOW],
        "not running: nothing is asked or started"
    );
}

/// Turning "its person first" off takes the unit out of the slice and
/// drops what makes it go first for memory, and back on puts both back.
/// Either way a running program is started again, since a unit changes
/// slices only at a start. Off, its starts no longer ask after the slice.
#[test]
fn who_is_first_changes_at_a_restart_and_off_leaves_the_slice() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.active("active");
    let first = "Slice=kept.slice\nOOMScoreAdjust=1000\nOOMPolicy=kill\n";
    let off = here.rule(Some("off"), None, None).unwrap();
    assert_eq!(off.took, Took::Restarted);
    assert_eq!(body(&here.unit()), CODER_UNIT.replace(first, ""));
    assert_eq!(
        std::fs::read_to_string(here.rules_file()).unwrap(),
        "{\"first\":\"off\"}\n"
    );
    assert_eq!(
        here.argv(),
        [
            SHOW,
            RUN,
            RELOAD,
            SHOW,
            "--user try-restart svrngs-keeper-coder.service"
        ]
    );
    // A slice out of order is no reason to refuse a program not in it.
    std::fs::write(here.root.join("deaf"), "").unwrap();
    std::fs::write(here.root.join("slice-read"), "CPUWeight=100\n").unwrap();
    kept::start(&here.systemd, &here.places, "coder").unwrap();
    kept::restart(&here.systemd, &here.places, "coder").unwrap();
    assert_eq!(
        here.argv(),
        [
            SHOW,
            "--user enable --now svrngs-keeper-coder.service",
            SHOW,
            "--user try-restart svrngs-keeper-coder.service"
        ]
    );
    // Back on is refused while the slice has no weight, and changes nothing.
    assert!(matches!(
        here.rule(Some("on"), None, None),
        Err(KeptError::Slice { .. })
    ));
    assert_eq!(body(&here.unit()), CODER_UNIT.replace(first, ""));
    assert_eq!(here.argv(), [SHOW, RUN, WEIGHT, RELOAD, WEIGHT]);
    std::fs::remove_file(here.root.join("deaf")).unwrap();
    let on = here.rule(Some("on"), None, None).unwrap();
    assert_eq!((on.took, on.rules), (Took::Restarted, Rules::default()));
    assert_eq!(body(&here.unit()), CODER_UNIT);
    assert_eq!(
        here.argv(),
        [
            SHOW,
            WEIGHT,
            RELOAD,
            WEIGHT,
            RUN,
            RELOAD,
            SHOW,
            "--user try-restart svrngs-keeper-coder.service"
        ]
    );
}

/// A program that is not running is never started for a rule: its unit is
/// written, and it takes them when its person starts it.
#[test]
fn a_program_that_is_not_running_is_not_started_for_a_rule() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    for state in ["inactive", "failed"] {
        here.active(state);
        let set = here.rule(Some("off"), Some("0.5"), None).unwrap();
        assert_eq!(set.took, Took::NextStart, "{state}");
        assert!(body(&here.unit()).contains("CPUQuota=50%\n"));
        assert_eq!(here.argv(), [SHOW, RELOAD, SHOW], "{state}: nothing started");
        here.rule(Some("on"), Some("none"), None).unwrap();
    }
}

/// A card its author's next replaces keeps the rules its person set, and
/// removing the program leaves them with its card, for the next keep.
#[test]
fn a_card_kept_again_keeps_its_rules_and_remove_leaves_them() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.rule(None, Some("2"), Some("2g")).unwrap();
    let changed = CODER.replace("--port, 8101", "--port, 8101, -c, 4096");
    assert!(matches!(here.keep(&changed).unwrap().stored, Stored::Changed { .. }));
    let unit = body(&here.unit());
    assert!(unit.contains(BOUNDED) && unit.contains(r#""-c" "4096""#), "{unit}");
    kept::remove(&here.systemd, &here.places, "coder").unwrap();
    assert!(here.rules_file().is_file() && !here.unit().exists());
    std::fs::write(here.root.join("show.txt"), "").unwrap();
    here.keep(&changed).unwrap();
    assert!(body(&here.unit()).contains(BOUNDED));
}

/// Rules that are there and cannot be read are a refusal that names the
/// file, never the defaults: nothing is read as set, kept, started or
/// restarted, and its row says why.
#[test]
fn rules_that_cannot_be_read_are_refused_never_read_as_the_defaults() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.active("active");
    for (text, why) in [
        ("{\"gpu\":1}", "unknown field `gpu`"),
        ("not json", "expected"),
        ("[]", "not rules by name"),
    ] {
        std::fs::write(here.rules_file(), text).unwrap();
        let refusals = [
            here.rule(None, None, None).map(drop),
            here.rule(None, Some("2"), None).map(drop),
            here.keep(CODER).map(drop),
            kept::start(&here.systemd, &here.places, "coder").map(drop),
            kept::restart(&here.systemd, &here.places, "coder").map(drop),
        ];
        for refused in refusals {
            let Err(KeptError::Rules { name, path, why: said }) = &refused else {
                panic!("{text}: expected the rules' refusal, got {refused:?}")
            };
            assert_eq!((name.as_str(), path), ("coder", &here.rules_file()));
            assert!(said.contains(why), "{text}: {said}");
            let whole = refused.unwrap_err().to_string();
            assert!(
                whole.contains("so nothing was started or changed: rules are never guessed.")
                    && whole.ends_with("or delete it to go back to the defaults."),
                "{whole}"
            );
        }
        let asked = here.argv();
        assert!(
            asked.iter().all(|a| a.contains(" show ")),
            "{text}: nothing started, restarted or reloaded: {asked:?}"
        );
        assert_eq!(std::fs::read_to_string(here.rules_file()).unwrap(), text);
        let rows = kept::list(&here.systemd, &here.places).unwrap();
        assert!(
            matches!(&rows[..], [Row::Unread { name, why: said }] if name == "coder" && said.contains(why)),
            "{rows:?}"
        );
    }
}

const RECIPES: &str = "services:
  web:
    image: docker.io/library/nginx:1@sha256:d12aed7e35981dfe259b60fbfee77d23a19b5898a7a31dca298d18b47b7b5776
    ports: [80:80/tcp]
    mem_limit: 1g
x-svrngs:
  title: coder
  about: A page of recipes
  door: { port: 80, protocol: http }
  state: []
";

/// A container card's unit, kept as `run --card` keeps one.
fn keep_container(here: &Here) -> (Card, String) {
    let card = Card::parse(RECIPES).unwrap();
    let name = Name::new("coder").unwrap();
    let path = here.places.data.join("coder/compose.yaml");
    let content = unit::container(
        &name,
        &card,
        "/opt/a keeper/svrngs-keeper",
        path.to_str().unwrap(),
        "0b5e7b0e-6b1c-4a52-9a0e-3f5d7f6f2c11",
        &Rules::default(),
    );
    let boot = || Boot::Lingers;
    kept::install(&here.systemd, &here.places, &card, name, boot, &content, First::On).unwrap();
    (card, content)
}

/// A container card's pod has its bounds from when it is made, so any
/// rule starts its unit again, and the pod is made under them
/// (src/runtime/tests.rs). The unit written again keeps the call it makes
/// to the letter, with the owner its pod is labelled with, or its next
/// start would leave the pod as another's.
/// Its unit holds who is first, and not the bounds, which are the pod's.
#[test]
fn a_container_card_is_started_again_for_any_rule_and_keeps_its_pod_its_own() {
    let here = Here::new();
    let (card, content) = keep_container(&here);
    assert!(
        content.contains(&format!(
            "\nSlice=kept.slice\nOOMScoreAdjust=1000\nOOMPolicy=kill\nType=exec\nKillMode=process\n\
             ExecStart=\"/opt/a keeper/svrngs-keeper\" serve-card coder \"{}\" 0b5e7b0e-6b1c-4a52-9a0e-3f5d7f6f2c11 {}\n",
            here.places.data.join("coder/compose.yaml").display(),
            card.version
        )),
        "{content}"
    );
    here.active("active");
    let change = |first, cores, memory| {
        let change = Change::parse(first, cores, memory).unwrap();
        kept::rules_kept(&here.systemd, &here.places, "coder", &change).map(Option::unwrap)
    };
    let bounded = change(None, Some("0.5"), Some("2g")).unwrap();
    assert_eq!(bounded.took, Took::Restarted);
    assert_eq!(
        std::fs::read_to_string(here.unit()).unwrap(),
        content,
        "the bounds are its pod's, so its unit says nothing of them"
    );
    assert_eq!(
        here.argv(),
        [
            SHOW,
            WEIGHT,
            RUN,
            RELOAD,
            SHOW,
            "--user try-restart svrngs-keeper-coder.service"
        ]
    );
    let evenly = change(Some("off"), None, None).unwrap();
    assert_eq!(evenly.took, Took::Restarted);
    let unit = std::fs::read_to_string(here.unit()).unwrap();
    assert!(
        !unit.contains("Slice=") && !unit.contains("OOM") && unit.contains("\nNice=10\nType=exec\n"),
        "{unit}"
    );
    assert_eq!(unit, content.replace(FIRST, ""), "its call is kept to the letter");
    // Its card asks for 1g: less than that for the whole program is
    // refused with both sizes, and nothing is written or restarted.
    here.argv();
    let refused = change(None, None, Some("512m")).unwrap_err();
    assert!(
        matches!(&refused, KeptError::Rule(Refusal::Smaller { service, .. }) if service == "web"),
        "{refused:?}"
    );
    assert!(
        refused.to_string().starts_with(
            "web asks for 1g of memory in its card (mem_limit), and the most memory set for all of coder is 512m."
        ),
        "{refused}"
    );
    assert_eq!(here.argv(), [SHOW]);
    assert_eq!(
        std::fs::read_to_string(here.rules_file()).unwrap(),
        "{\"first\":\"off\",\"cores\":0.5,\"memory\":2147483648}\n"
    );
}

/// The lines a unit holds while its person is first, which is the default.
const FIRST: &str = "Slice=kept.slice\nOOMScoreAdjust=1000\nOOMPolicy=kill\n";

/// A program kept under `name` as the last release kept one: its unit
/// with no line of a rule in it, sealed, and no rules set. The unit's text.
fn kept_before(here: &Here, name: &str, text: &str) -> String {
    let card = Card::parse(text).unwrap();
    let name = Name::new(name).unwrap();
    let then = Rules {
        first: First::Off,
        ..Rules::default()
    };
    let content = match &card.native {
        Some(program) => unit::native(&name, &card, program, &then),
        None => {
            let path = here.places.data.join(name.as_str()).join("compose.yaml");
            let (keeper, owner) = ("/opt/a keeper/svrngs-keeper", "0b5e7b0e-6b1c-4a52-9a0e-3f5d7f6f2c11");
            unit::container(&name, &card, keeper, path.to_str().unwrap(), owner, &then)
        }
    };
    let boot = || Boot::Lingers;
    kept::install(&here.systemd, &here.places, &card, name, boot, &content, First::Off).unwrap();
    content
}

/// `svrngs-keeper refresh`, no name held by another command.
fn refresh(here: &Here) -> Vec<(String, Refreshed)> {
    let did = kept::refresh(&here.systemd, &here.places, |_| Ok::<(), String>(())).unwrap();
    did.into_iter()
        .map(|(name, one)| (name.as_str().to_string(), one))
        .collect()
}

/// What `show` asks of the unit kept as `name`: whether its manager has
/// read its file, with its state, and whose it is with its state.
fn asks(name: &str) -> [String; 2] {
    let unit = format!("--user show svrngs-keeper-{name}.service -p");
    [
        format!("{unit} NeedDaemonReload,ActiveState"),
        format!("{unit} LoadState,FragmentPath,DropInPaths,NeedDaemonReload,ActiveState"),
    ]
}

/// A program kept by an older Keeper comes under the rules it has with
/// nothing set, by one command and no step of its person's: its unit is
/// written again, differing from the one before only in the lines for
/// who is first, and sealed, so it is still Keeper's own. Of four kept
/// here, the one that was running is started again, once, to take its
/// unit; the one that was stopped is written again and not started; the
/// one that holds those lines already is not written, reloaded or
/// restarted; and the one its person changed is
/// left as it is, and said. systemd reads its files once for them all.
/// The command again changes nothing and restarts nothing.
#[test]
fn refresh_brings_what_an_older_keeper_kept_under_its_rules_and_again_changes_nothing() {
    let here = Here::new();
    let unit = |name: &str| here.places.units.join(format!("svrngs-keeper-{name}.service"));
    let read = |name: &str| std::fs::read_to_string(unit(name)).unwrap();
    let older = ["ran", "idle", "edited"].map(|name| kept_before(&here, name, CODER));
    kept::keep(&here.systemd, &here.places, CODER, Some("now"), || Boot::Lingers).unwrap();
    let now = read("now");
    let edited = older[2].replace("Nice=10", "Nice=11");
    std::fs::write(unit("edited"), &edited).unwrap();
    for (name, state) in [
        ("ran", "active"),
        ("idle", "inactive"),
        ("edited", "active"),
        ("now", "active"),
    ] {
        let said = here.root.join(format!("svrngs-keeper-{name}.service.show"));
        std::fs::write(said, format!("ActiveState={state}\n")).unwrap();
    }
    here.argv();

    let did = refresh(&here);
    let left = "edited does not match a saved setup; review it in your service manager";
    assert_eq!(
        did,
        [
            ("edited".to_string(), Refreshed::Left(left.into())),
            ("idle".to_string(), Refreshed::Rendered { restarted: false }),
            ("now".to_string(), Refreshed::Current),
            ("ran".to_string(), Refreshed::Rendered { restarted: true }),
        ]
    );
    let asked = (asks("idle"), asks("now"), asks("ran"));
    let ([idle_read, idle], [now_read, _], [ran_read, ran]) = (
        asked.0.each_ref().map(String::as_str),
        asked.1.each_ref().map(String::as_str),
        asked.2.each_ref().map(String::as_str),
    );
    assert_eq!(
        here.argv(),
        [
            idle_read,
            idle,
            WEIGHT,
            now_read,
            ran_read,
            ran,
            WEIGHT,
            "--user show svrngs-keeper-ran.service -P InvocationID",
            RELOAD,
            idle,
            ran,
            "--user try-restart --no-block svrngs-keeper-ran.service"
        ],
        "one reload for them all, and one restart, of the one that ran"
    );
    for (name, before) in [("ran", &older[0]), ("idle", &older[1])] {
        let unit = read(name);
        assert!(unit.contains(&format!("\nNice=10\n{FIRST}")), "{unit}");
        assert_eq!(&unit.replace(FIRST, ""), before, "only who is first changed");
        assert_eq!(
            std::fs::read_to_string(here.places.data.join(name).join("unit.hash")).unwrap(),
            blake3::hash(unit.as_bytes()).to_hex().as_str(),
            "{name} is sealed again, so it is still Keeper's own"
        );
        kept::restart(&here.systemd, &here.places, name).unwrap();
    }
    assert_eq!((read("edited"), read("now")), (edited, now));
    assert_eq!(
        kept::refresh_reply(&kept::refresh(&here.systemd, &here.places, |_| Ok::<(), String>(())).unwrap()),
        serde_json::json!({
            "kind": "refreshed",
            "rendered": [],
            "restarted": [],
            "left": [{"name": "edited", "why": left}],
        })
    );
    here.argv();

    let again = refresh(&here);
    let current = |name: &str| (name.to_string(), Refreshed::Current);
    assert_eq!(again[1..], [current("idle"), current("now"), current("ran")]);
    assert_eq!(again[0], did[0]);
    assert_eq!(
        here.argv(),
        [idle_read, now_read, ran_read],
        "asked again, nothing is written, reloaded or restarted"
    );
}

/// A card of images' unit is written again with the call it already
/// makes, to the letter: the Keeper it was kept by, its card's path and
/// the owner its pod is labelled with, so what it runs is what its person
/// kept and only who is first is added. Its slice is put right before the
/// unit names it.
#[test]
fn refresh_keeps_the_call_a_card_of_images_unit_makes_to_the_letter() {
    let here = Here::new();
    let before = kept_before(&here, "coder", RECIPES);
    here.active("active");
    let said = |did: Vec<(Name, Refreshed)>| kept::refresh_reply(&did);
    let did = said(kept::refresh(&here.systemd, &here.places, |_| Ok::<(), String>(())).unwrap());
    assert_eq!(
        did,
        serde_json::json!({"kind": "refreshed", "rendered": ["coder"], "restarted": ["coder"], "left": []})
    );
    let after = std::fs::read_to_string(here.unit()).unwrap();
    assert!(after.contains(&format!("\nNice=10\n{FIRST}Type=exec\n")), "{after}");
    assert_eq!(after.replace(FIRST, ""), before);
    assert!(
        after.contains("\nExecStart=\"/opt/a keeper/svrngs-keeper\" serve-card coder "),
        "{after}"
    );
    let asked = asks("coder");
    let [read, whose] = asked.each_ref().map(String::as_str);
    assert_eq!(
        here.argv(),
        [
            read,
            whose,
            WEIGHT,
            RELOAD,
            WEIGHT,
            RUN,
            RELOAD,
            whose,
            "--user try-restart --no-block svrngs-keeper-coder.service"
        ]
    );
}

/// Every rule set and none of them, with the steps between: who is first
/// alone, and each bound alone.
fn rules_between() -> Vec<Rules> {
    let (cores, memory) = (
        Change::parse(None, Some("2"), None),
        Change::parse(None, None, Some("2g")),
    );
    let (cores, memory) = (cores.unwrap().cores.unwrap(), memory.unwrap().memory.unwrap());
    let rules = |first, cores, memory| Rules { first, cores, memory };
    vec![
        rules(First::Off, None, None),
        rules(First::On, None, None),
        rules(First::Off, cores, None),
        rules(First::On, None, memory),
        rules(First::On, cores, memory),
    ]
}

/// **A unit written again for a rule is to the byte the one a keep
/// renders**: for a program run directly and for a card of images, from
/// each set of rules to each other, none and every one among them, the
/// unit Keeper rendered under the first, with its lines for a rule taken
/// out and the second's put in (`unit::ruled`), is the unit it renders
/// from the card under the second. So there is one place those lines go
/// and one list of them, whichever way a unit came to hold them. A card
/// of images' unit holds only who is first, and says so itself
/// (`unit::runs`). Planted, each watched failing: the lines it holds not
/// taken out (`held` skipping none: `Slice=kept.slice` twice); a bound
/// written for a pod's unit too (`settings` not asking how it runs).
#[test]
fn a_unit_written_again_for_a_rule_is_to_the_byte_the_one_a_keep_renders() {
    let coder = Card::parse(CODER).unwrap();
    let recipes = Card::parse(RECIPES).unwrap();
    let name = Name::new("coder").unwrap();
    let native = |rules: &Rules| unit::native(&name, &coder, coder.native.as_ref().unwrap(), rules);
    let container = |rules: &Rules| {
        let (keeper, owner) = ("/opt/a keeper/svrngs-keeper", "0b5e7b0e-6b1c-4a52-9a0e-3f5d7f6f2c11");
        unit::container(&name, &recipes, keeper, "/cards/coder/compose.yaml", owner, rules)
    };
    let all = rules_between();
    for from in &all {
        for to in &all {
            let (a, b) = (native(from), container(from));
            assert_eq!(unit::ruled(&a, to), Some(native(to)), "{from:?} to {to:?}");
            assert_eq!(unit::ruled(&b, to), Some(container(to)), "{from:?} to {to:?}");
            assert_eq!((unit::runs(&a), unit::runs(&b)), (Some(Under::Unit), Some(Under::Pod)));
        }
    }
    let every = &all[4];
    assert!(native(every).contains(&format!("\nNice=10\n{FIRST}{BOUNDED}")));
    assert!(container(every).contains(&format!("\nNice=10\n{FIRST}Type=exec\n")));
    // A unit with no place for them takes none, and is not guessed at.
    let unplaced = native(every).replace("Nice=10", "Nice=11");
    assert_eq!((unit::ruled(&unplaced, every), unit::runs(&unplaced)), (None, None));
}

/// **A refresh and a change of rule write nothing from the card, and
/// leave every line another build wrote**: the unit Keeper sealed is what
/// they change, and only in the lines for a rule. A program run directly
/// and a card of images, each kept as an older Keeper kept one whose unit
/// also holds a line this build does not write and words of its own in
/// the comment above; then its card's file is changed where it is kept
/// (another command, another image). Refresh adds who is first and
/// nothing else; a rule set and put back leaves the unit as it was kept,
/// to the byte; asked again, refresh writes nothing. So what a kept
/// program runs is what its person kept, and two builds with the same
/// rules agree on every unit. Planted, watched failing: refresh rendering
/// a program run directly from its card's file (`again` given `native` of
/// the card as it is on disk: the unit took the other command and lost the
/// other build's line).
#[test]
fn a_refresh_and_a_rule_write_nothing_from_the_card_and_keep_another_build_s_lines() {
    let other_card = [
        (CODER, CODER.replace("/usr/bin/llama-server", "/usr/bin/other")),
        (RECIPES, RECIPES.replace("nginx:1@sha256:d12a", "nginx:2@sha256:d12b")),
    ];
    for (card, changed) in other_card {
        assert!(Card::parse(&changed).unwrap().version != Card::parse(card).unwrap().version);
        let here = Here::new();
        // As another build of Keeper wrote it: a setting this one does not
        // write, and its own words above.
        let kept = Card::parse(card).unwrap();
        let name = Name::new("coder").unwrap();
        let before = kept_before(&here, "coder", card)
            .replace("RestartSec=2\n", "RestartSec=2\nTimeoutStopSec=20\n")
            .replace("change the card, not this file.", "a later Keeper's words.");
        let first = First::Off;
        kept::install(
            &here.systemd,
            &here.places,
            &kept,
            name,
            || Boot::Lingers,
            &before,
            first,
        )
        .unwrap();
        assert_eq!(std::fs::read_to_string(here.unit()).unwrap(), before);
        std::fs::write(here.places.data.join("coder/compose.yaml"), &changed).unwrap();
        here.active("active");

        let rendered = [("coder".to_string(), Refreshed::Rendered { restarted: true })];
        assert_eq!(refresh(&here), rendered);
        let after = std::fs::read_to_string(here.unit()).unwrap();
        assert!(after.contains(&format!("\nNice=10\n{FIRST}")), "{after}");
        assert_eq!(after.replace(FIRST, ""), before, "only who is first was added");
        here.argv();
        assert_eq!(refresh(&here), [("coder".to_string(), Refreshed::Current)]);
        let read = asks("coder")[0].clone();
        assert_eq!(here.argv(), [read.as_str(), RUN], "nothing written or restarted");

        here.rule(Some("off"), None, None).unwrap();
        assert_eq!(
            std::fs::read_to_string(here.unit()).unwrap(),
            before,
            "as it was kept, to the byte"
        );
        here.rule(Some("on"), Some("2"), None).unwrap();
        let ruled = std::fs::read_to_string(here.unit()).unwrap();
        assert_eq!(
            ruled.replace("CPUQuota=200%\n", ""),
            after,
            "a rule changed its own line alone"
        );
        assert_eq!(refresh(&here), [("coder".to_string(), Refreshed::Current)]);
        assert_eq!(std::fs::read_to_string(here.unit()).unwrap(), ruled);
    }
}

/// What refresh cannot bring under its rules it leaves as it is and says,
/// writing nothing, reloading no unit and restarting nothing: a name
/// another command holds, rules that cannot be read, a unit its manager
/// loads from elsewhere, and a slice without its weight. And a unit Keeper
/// sealed that its manager has not read, as a pass stopped after its
/// write leaves one, is read and started again by the next.
#[test]
fn refresh_leaves_what_it_cannot_render_again_and_finishes_a_pass_that_stopped() {
    let here = Here::new();
    let before = kept_before(&here, "coder", CODER);
    here.active("active");
    let asked = asks("coder");
    let [read, whose] = asked.each_ref().map(String::as_str);
    let left = |held: Option<&str>| {
        let hold = |_: &Name| held.map_or(Ok(()), |why| Err(why.to_string()));
        let did = kept::refresh(&here.systemd, &here.places, hold).unwrap();
        let [(_, Refreshed::Left(why))] = &did[..] else {
            panic!("expected it left as it is, got {did:?}")
        };
        assert_eq!(std::fs::read_to_string(here.unit()).unwrap(), before);
        (why.clone(), here.argv())
    };
    assert_eq!(
        left(Some("another command holds it")),
        ("another command holds it".into(), vec![])
    );

    std::fs::write(here.rules_file(), "not json").unwrap();
    let (why, asked) = left(None);
    assert!(
        why.contains("rules are never guessed") && asked.is_empty(),
        "{why} {asked:?}"
    );
    std::fs::remove_file(here.rules_file()).unwrap();

    std::fs::write(here.root.join("foreign"), "another configuration").unwrap();
    let (why, asked) = left(None);
    assert!(
        why.contains("is not loaded from the saved setup without overrides"),
        "{why}"
    );
    assert_eq!(asked, [read, whose]);
    std::fs::remove_file(here.root.join("foreign")).unwrap();

    std::fs::write(here.root.join("deaf"), "").unwrap();
    let (why, asked) = left(None);
    assert_eq!(
        why,
        KeptError::Slice {
            said: "CPUWeight=[not set]".into()
        }
        .to_string()
    );
    assert_eq!(asked, [read, whose, WEIGHT, RELOAD, WEIGHT]);
    std::fs::remove_file(here.root.join("deaf")).unwrap();

    let rendered = [("coder".to_string(), Refreshed::Rendered { restarted: true })];
    assert_eq!(refresh(&here), rendered);
    let restart = "--user try-restart --no-block svrngs-keeper-coder.service";
    assert_eq!(
        here.argv(),
        [read, whose, WEIGHT, RELOAD, WEIGHT, RUN, RELOAD, whose, restart]
    );
    std::fs::write(here.root.join("svrngs-keeper-coder.service.unread"), "").unwrap();
    assert_eq!(refresh(&here), rendered);
    assert_eq!(here.argv(), [read, RUN, RELOAD, whose, restart]);
    assert_eq!(refresh(&here), [("coder".to_string(), Refreshed::Current)]);
    assert_eq!(here.argv(), [read]);
}

/// A seal as Keeper writes one: the name of each text it names, a line each.
fn seal_of(texts: &[&str]) -> String {
    let names = texts
        .iter()
        .map(|text| blake3::hash(text.as_bytes()).to_hex().to_string());
    names.collect::<Vec<_>>().join("\n")
}

/// **A change that stopped between its writes is still Keeper's, and the
/// next refresh, rule or keep finishes it**: a unit and its seal are
/// changed by three writes (src/kept/tests.rs holds what is on the disk
/// after each), and between them the seal names the text before and the
/// text after. Left at either point, with the unit's file still as it was
/// or already written, the program is one every verb knows as its own
/// (`restart` asks, and is not refused); a refresh, a change of rule, and
/// the same card kept again each end with the unit under its rules and a
/// seal that names that text alone; and a unit written that its manager
/// has not read is read and started again by the refresh. Planted, each
/// watched failing: a seal read as one name (`saved_unit` comparing it
/// whole: `restart` refused, "does not match a saved setup"); a refresh
/// that finds the unit under its rules leaving its seal as it is (the
/// seal still named two texts).
#[test]
fn a_change_that_stopped_between_its_writes_is_finished_by_the_next_refresh_rule_or_keep() {
    for unit_written in [false, true] {
        for finish in ["refresh", "rule", "keep"] {
            let here = Here::new();
            let before = kept_before(&here, "coder", CODER);
            let after = unit::ruled(&before, &Rules::default()).unwrap();
            let seal = here.places.data.join("coder/unit.hash");
            std::fs::write(&seal, seal_of(&[&before, &after])).unwrap();
            if unit_written {
                std::fs::write(here.unit(), &after).unwrap();
            }
            here.active("active");
            let at = format!("the unit written: {unit_written}, finished by {finish}");
            kept::restart(&here.systemd, &here.places, "coder").expect(&at);
            let ends = match finish {
                "refresh" => {
                    if unit_written {
                        std::fs::write(here.root.join("svrngs-keeper-coder.service.unread"), "").unwrap();
                    }
                    let rendered = [("coder".to_string(), Refreshed::Rendered { restarted: true })];
                    assert_eq!(refresh(&here), rendered, "{at}");
                    after.clone()
                }
                "rule" => {
                    let ruled = here.rule(None, Some("2"), None).expect(&at);
                    unit::ruled(&after, &ruled.rules).unwrap()
                }
                _ => {
                    here.keep(CODER).expect(&at);
                    after.clone()
                }
            };
            assert_eq!(std::fs::read_to_string(here.unit()).unwrap(), ends, "{at}");
            assert_eq!(std::fs::read_to_string(&seal).unwrap(), seal_of(&[&ends]), "{at}");
            assert_eq!(refresh(&here), [("coder".to_string(), Refreshed::Current)], "{at}");
        }
    }
}

/// **Refresh starts nothing again under an override that appeared while
/// it wrote**: it asks whose the unit is before it writes, and again
/// after its manager has read the files, before the restart. A drop-in
/// that was not there at the first look and is at the second leaves the
/// program as it runs, and is said: what would start is no longer the
/// unit Keeper wrote alone. Planted, watched failing: the second look
/// asking only whether it runs (the program was started again under the
/// override).
#[test]
fn refresh_starts_nothing_again_under_an_override_that_appeared_as_it_wrote() {
    let here = Here::new();
    kept_before(&here, "coder", CODER);
    here.active("active");
    let over = "DropInPaths=/home/sam/.config/systemd/user/svrngs-keeper-coder.service.d/more.conf\n";
    std::fs::write(here.root.join("svrngs-keeper-coder.service.at-reload"), over).unwrap();
    let did = refresh(&here);
    let [(_, Refreshed::Left(why))] = &did[..] else {
        panic!("expected it left as it runs, got {did:?}")
    };
    assert!(
        why.starts_with("its unit was rendered again, and it was not started again: svrngs-keeper-coder.service is not loaded from the saved setup without overrides"),
        "{why}"
    );
    let asked = asks("coder");
    let [read, whose] = asked.each_ref().map(String::as_str);
    assert_eq!(
        here.argv(),
        [read, whose, WEIGHT, RELOAD, WEIGHT, RUN, RELOAD, whose],
        "asked whose it is again after the reload, and nothing started again"
    );
}

/// **A program still running from before its unit was written is not
/// current**: refresh writes a running program's unit and systemd reads
/// it, and the restart that would take it is refused, as it is when a
/// pass stops before the start or the start fails: the run from before
/// goes on under the unit it started with. The next refresh, its unit as
/// its rules ask and read, starts it again, since that is still the run
/// noted before the unit was written; once systemd says another run, it
/// is current, and the note is gone. Planted, watched failing: refresh
/// judging a unit by its file and its manager's read alone (`owed` not
/// asked: the second refresh said `Current` with the old run going).
#[test]
fn a_program_still_running_from_before_its_unit_was_written_is_not_current() {
    let here = Here::new();
    kept_before(&here, "coder", CODER);
    here.active("active");
    std::fs::write(here.root.join("InvocationID"), "before\n").unwrap();
    std::fs::write(here.root.join("refuse-restart"), "").unwrap();
    let did = refresh(&here);
    let [(_, Refreshed::Left(why))] = &did[..] else {
        panic!("expected its restart refused, got {did:?}")
    };
    assert!(
        why.starts_with("its unit was rendered again, and it was not started again"),
        "{why}"
    );
    let note = here.places.data.join("coder/start.owed");
    assert_eq!(std::fs::read_to_string(&note).unwrap(), "before");
    std::fs::remove_file(here.root.join("refuse-restart")).unwrap();
    here.argv();

    let restarted = [("coder".to_string(), Refreshed::Rendered { restarted: true })];
    assert_eq!(refresh(&here), restarted, "the run from before is owed its start");
    let asked = asks("coder");
    let [read, whose] = asked.each_ref().map(String::as_str);
    let restart = "--user try-restart --no-block svrngs-keeper-coder.service";
    assert_eq!(here.argv(), [read, RUN, RELOAD, whose, restart]);
    assert_eq!(refresh(&here), [("coder".to_string(), Refreshed::Current)]);
    assert_eq!(here.argv(), [read, RUN], "another run: nothing written or restarted");
    assert!(!note.exists());
}

/// **The same rule asked again after a change that stopped short finishes
/// it, never "already set"**: who is first turned off for a running
/// program whose restart is refused leaves its rules and unit written and
/// the run from before going in the slice. Asked again, the rule is not
/// `Same`: the start noted before anything was written is still owed, and
/// it is made. Asked once more, another run going, it is `Same`. And a
/// size the program is within, taken as it runs, owes no start: the next
/// refresh finds it current. Planted, each watched failing: the rule
/// judged the same by its rules alone (`Same`, the old run going); the
/// note kept after a size taken as it runs (the refresh started it again).
#[test]
fn the_same_rule_after_a_change_that_stopped_short_finishes_it() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.active("active");
    std::fs::write(here.root.join("InvocationID"), "before\n").unwrap();
    std::fs::write(here.root.join("refuse-restart"), "").unwrap();
    assert!(here.rule(Some("off"), None, None).is_err());
    assert_eq!(body(&here.unit()), CODER_UNIT.replace(FIRST, ""));
    std::fs::remove_file(here.root.join("refuse-restart")).unwrap();
    here.argv();

    let again = here.rule(Some("off"), None, None).unwrap();
    assert_eq!(again.took, Took::Restarted, "the start it owed");
    let restart = "--user try-restart svrngs-keeper-coder.service";
    assert_eq!(here.argv(), [SHOW, RUN, RUN, RELOAD, SHOW, restart]);
    assert_eq!(here.rule(Some("off"), None, None).unwrap().took, Took::Same);
    assert_eq!(here.argv(), [SHOW, RUN]);

    here.holds("20971520");
    assert_eq!(here.rule(None, None, Some("24m")).unwrap().took, Took::Running);
    assert_eq!(
        refresh(&here),
        [("coder".to_string(), Refreshed::Current)],
        "a size taken as it runs owes no start"
    );
}

/// **A new card whose restart failed is started again by the next
/// refresh**: a running program kept again from a changed card, its
/// restart refused, runs the card before under the new card's unit,
/// which is as Keeper wrote it and read. The refresh does not call it
/// current: the start noted before the unit was written is owed, and it
/// is made. Planted, watched failing: `install` noting nothing (the
/// refresh said `Current`, the card before still running).
#[test]
fn a_new_card_whose_restart_failed_is_started_again_by_the_next_refresh() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.active("active");
    std::fs::write(here.root.join("refuse-restart"), "").unwrap();
    let changed = CODER.replace("--port, 8101", "--port, 8101, -c, 4096");
    assert!(here.keep(&changed).is_err());
    std::fs::remove_file(here.root.join("refuse-restart")).unwrap();
    let restarted = [("coder".to_string(), Refreshed::Rendered { restarted: true })];
    assert_eq!(refresh(&here), restarted);
    assert_eq!(refresh(&here), [("coder".to_string(), Refreshed::Current)]);
}

/// A stand-in Podman that knows a pod by name, or cannot be asked.
#[derive(Debug)]
struct Pods(Result<&'static str, &'static str>);

impl Runs for Pods {
    fn run(
        &self,
        args: &[&str],
        _: &[(std::ffi::OsString, std::ffi::OsString)],
    ) -> Result<(i32, String, String), String> {
        let ["pod", "exists", name] = args else {
            panic!("rules ask Podman only whether a pod exists, not {args:?}")
        };
        Ok(match self.0 {
            Ok(pod) => (i32::from(pod != *name), String::new(), String::new()),
            Err(why) => (125, String::new(), why.into()),
        })
    }
}

/// An app Keeper keeps no card for, one Give starts for a group, has its
/// rules in the same file by its pod's name, which the runtime reads when
/// it makes the pod (src/runtime/tests.rs). Nothing is restarted, and no
/// user manager asked: it takes them at its next start. A name that is
/// neither kept nor a pod Podman knows is refused, so a typo sets nothing.
#[test]
fn an_app_keeper_keeps_no_card_for_has_rules_by_its_pod_s_name() {
    let here = Here::new();
    let given = |podman: Pods, name: &str, first, cores, memory, under| {
        let change = Change::parse(first, cores, memory).unwrap();
        kept::rules_given(&Podman::by(Arc::new(podman)), &here.places, name, &change, under)
    };
    let file = here.places.data.join("recipes/rules.json");
    for name in ["recipes", "Recipes!", "../coder"] {
        let refused = given(Pods(Ok("another")), name, None, None, Some("2g"), Under::Pod).unwrap_err();
        assert!(matches!(&refused, KeptError::Unknown(n) if n == name), "{refused:?}");
        assert!(
            refused.to_string().starts_with(&format!(
                "svrngs-keeper keeps no program named {name} here, and Podman runs no app under that name, so there are no rules to read or set."
            )),
            "{refused}"
        );
    }
    let refused = given(Pods(Err("no runtime")), "recipes", None, None, None, Under::Pod).unwrap_err();
    assert!(
        matches!(&refused, KeptError::Unasked { why, .. } if why.contains("no runtime")),
        "{refused:?}"
    );
    assert!(!here.places.data.exists(), "a refusal writes nothing");

    let read = given(Pods(Ok("recipes")), "recipes", None, None, None, Under::Pod).unwrap();
    assert_eq!((read.unit, read.rules, read.took), (None, Rules::default(), Took::Read));
    assert!(!file.exists());
    let set = given(
        Pods(Ok("recipes")),
        "recipes",
        Some("off"),
        None,
        Some("2g"),
        Under::Pod,
    )
    .unwrap();
    assert_eq!((set.unit, set.took), (None, Took::NextStart));
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "{\"first\":\"off\",\"memory\":2147483648}\n"
    );
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    // Stopped, its pod is gone and its rules are still its own: read and
    // changed with Podman unasked.
    let stopped = given(Pods(Err("unasked")), "recipes", Some("on"), None, None, Under::Pod).unwrap();
    assert_eq!(stopped.took, Took::NextStart);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"memory\":2147483648}\n");
    // On a Mac its pod is inside Podman's machine: bounds, and no "first".
    let mac = given(Pods(Ok("recipes")), "recipes", None, Some("2"), None, Under::MachinePod).unwrap();
    assert_eq!(mac.took, Took::NextStart);
    let refused = given(
        Pods(Ok("recipes")),
        "recipes",
        Some("off"),
        None,
        None,
        Under::MachinePod,
    )
    .unwrap_err();
    assert!(
        matches!(refused, KeptError::Rule(Refusal::MacFirst { .. })),
        "{refused:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "{\"cores\":2,\"memory\":2147483648}\n"
    );
    assert!(
        here.argv().is_empty(),
        "no user manager is asked for an app it does not keep"
    );
}

/// `list --json` says each rule its person set, and that a program was
/// stopped for memory, in systemd's own account; with nothing set and
/// nothing wrong it says neither. Beside them, each rule set in the word
/// `rules` takes for it (`typed`), and the rules its person can set for it
/// here (`can`): all three for a program systemd runs, which is what
/// `rules` takes for one. Planted, watched failing: `Under::can` giving a
/// program run directly on a Mac `cores` (rules.rs), which
/// src/rules/tests.rs `what_can_be_set_follows_how_the_program_runs` fails
/// on twice, the set and the refusal being one decision; and `row` giving
/// `can` as `&[]` (kept.rs), which this fails on.
#[test]
fn list_says_the_rules_set_and_a_stop_for_memory() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    let show = |result: &str, active: &str| {
        format!("LoadState=loaded\nActiveState={active}\nResult={result}\nNRestarts=1\nUnitFileState=enabled\n")
    };
    std::fs::write(here.root.join("show.txt"), show("success", "active")).unwrap();
    let rows = kept::list(&here.systemd, &here.places).unwrap();
    assert_eq!(
        serde_json::to_value(&rows).unwrap(),
        serde_json::json!([{
            "kind": "kept", "name": "coder", "port": 8101, "rules": {},
            "typed": {}, "can": ["first", "cores", "memory"],
            "status": {"running": {"since": null}, "starts": "at_boot", "restarts": 1}
        }])
    );
    here.rule(Some("off"), Some("1.5"), None).unwrap();
    std::fs::write(here.root.join("show.txt"), show("oom-kill", "failed")).unwrap();
    let rows = kept::list(&here.systemd, &here.places).unwrap();
    assert_eq!(
        serde_json::to_value(&rows).unwrap(),
        serde_json::json!([{
            "kind": "kept", "name": "coder", "port": 8101, "rules": {"first": "off", "cores": 1.5},
            "typed": {"first": "off", "cores": "1.5"}, "can": ["first", "cores", "memory"],
            "status": {"running": {"failed": "oom-kill"}, "starts": "at_boot", "restarts": 1, "stopped": "memory"}
        }])
    );
    assert_eq!(
        rows[0].to_string(),
        "coder   stopped: this computer ran short of memory · starts when this computer starts · 1 restart · port 8101 \
         · not behind your own work · at most 1.5 cores"
    );
    here.rule(Some("on"), Some("none"), None).unwrap();
    let rows = kept::list(&here.systemd, &here.places).unwrap();
    assert_eq!(
        rows[0].to_string(),
        "coder   stopped: this computer ran short of memory, and what you share goes first \
         · starts when this computer starts · 1 restart · port 8101"
    );
    here.rule(None, None, Some("2g")).unwrap();
    let rows = kept::list(&here.systemd, &here.places).unwrap();
    assert!(
        rows[0]
            .to_string()
            .starts_with("coder   stopped: it ran out of memory, at the 2g you set or with this computer short · ")
            && rows[0].to_string().ends_with(" · at most 2g of memory"),
        "{}",
        rows[0]
    );
}

/// The journal asked of coder's unit: its entries by field, as JSON.
const JOURNAL: &str = "--user _SYSTEMD_USER_UNIT=init.scope USER_UNIT=svrngs-keeper-coder.service -o json --output-fields=UNIT_RESULT -n 40";

/// A program stopped for memory is started again by systemd, four times a
/// minute at most, and then left stopped, its `Result` saying only
/// `start-limit-hit` (Fedora, 2026-12-03: `unit failed/failed result
/// start-limit-hit restarts 4`, and the row "keeps stopping, so it was
/// left stopped"). The journal keeps each result, so its last that is not
/// `start-limit-hit`, since the unit last became active, says why: memory,
/// in the row's words with what to do on a line of its own, and in
/// `list --json`.
#[test]
fn a_program_left_stopped_after_stops_for_memory_says_so_and_what_to_do() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.shows("failed", "start-limit-hit", 4);
    here.journal(&["oom-kill", "oom-kill", "oom-kill", "oom-kill", "start-limit-hit"]);
    let since = format!("{JOURNAL} --since 2026-12-03 11:20:05");

    // No size set: this computer ran short, and what is kept goes first.
    let (row, _) = here.listed();
    assert_eq!(
        serde_json::to_value(&row).unwrap()["status"],
        serde_json::json!({
            "running": {"failed": "start-limit-hit"}, "starts": "at_boot", "restarts": 4, "stopped": "memory"
        })
    );
    assert_eq!(
        row.to_string(),
        "coder   this computer ran short of memory, and what you keep for others goes first, so it was left stopped \
         · starts when this computer starts · 4 restarts · port 8101\n    \
         Start it again when this computer has room: svrngs-keeper start coder"
    );
    assert_eq!(
        here.asked_journal(),
        [since.as_str()],
        "only what was written since it last ran"
    );

    here.rule(Some("off"), None, None).unwrap();
    assert_eq!(
        here.listed().0.to_string(),
        "coder   this computer ran short of memory, so it was left stopped \
         · starts when this computer starts · 4 restarts · port 8101 · not behind your own work\n    \
         Start it again when this computer has room: svrngs-keeper start coder"
    );

    // A size set: it needed more than that, and the rule is where to give it.
    here.rule(Some("on"), None, Some("64m")).unwrap();
    assert_eq!(
        here.listed().0.to_string(),
        "coder   kept needing more than the 64m of memory you gave it, so it was left stopped \
         · starts when this computer starts · 4 restarts · port 8101 · at most 64m of memory\n    \
         To give it more: svrngs-keeper rules coder --memory <size>, or none for no limit. \
         Then start it: svrngs-keeper start coder"
    );
}

/// Only the journal's own word for memory is memory. A program left
/// stopped after plain failures, or one whose last stop was a failure
/// though an earlier one was for memory, keeps the words it had. A journal
/// that cannot be read, or holds no result, is not known, which is traced
/// and never guessed. And a unit whose `Result` already says why it
/// stopped, or that has no stop to explain, asks the journal nothing.
#[test]
fn a_stop_the_journal_does_not_call_memory_is_never_called_memory() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.shows("failed", "start-limit-hit", 4);
    let kept_stopping = "coder   keeps stopping, so it was left stopped · starts when this computer starts \
                         · 4 restarts · port 8101";
    let not_memory = |why: &str| {
        let (row, traced) = here.listed();
        assert!(
            matches!(&row, Row::Kept { status, .. } if status.stopped.is_none()),
            "{why}: {row:?}"
        );
        assert_eq!(row.to_string(), kept_stopping, "{why}");
        assert_eq!(here.asked_journal().len(), 1, "{why}: the journal is asked once");
        traced
    };
    for results in [
        &["exit-code", "exit-code", "exit-code", "exit-code", "start-limit-hit"][..],
        &["oom-kill", "oom-kill", "oom-kill", "signal", "start-limit-hit"],
        &["start-limit-hit"],
        &[],
    ] {
        here.journal(results);
        let traced = not_memory(&format!("{results:?}"));
        assert!(
            traced.contains("kept: why it last stopped, by the journal's last result")
                && traced.contains("stopped=None"),
            "{results:?}: {traced}"
        );
    }
    // Lines that are no entry, and a result that is no one word.
    std::fs::write(
        here.root.join("journal.txt"),
        "-- No entries --\n{\"UNIT_RESULT\":[\"oom-kill\",\"oom-kill\"]}\n[\"oom-kill\"]\n",
    )
    .unwrap();
    not_memory("no entry with a result");
    std::fs::remove_file(here.root.join("journal.txt")).unwrap();
    let traced = not_memory("a journal that cannot be read");
    assert!(
        traced.contains("kept: the journal could not be read, so why it last stopped is not known")
            && traced.contains("No journal files were opened due to insufficient permissions."),
        "{traced}"
    );

    // Nothing to ask: its `Result` is its last stop's, or it has not been
    // started again, or it was stopped as asked.
    here.journal(&["oom-kill"]);
    for (active, result, restarts, memory) in [
        ("failed", "exit-code", 2, false),
        ("failed", "oom-kill", 2, true),
        ("activating", "oom-kill", 1, true),
        ("active", "success", 0, false),
        ("inactive", "success", 0, false),
    ] {
        here.shows(active, result, restarts);
        let (row, traced) = here.listed();
        assert!(
            matches!(&row, Row::Kept { status, .. } if status.stopped.is_some() == memory),
            "{active} {result}: {row:?}"
        );
        assert_eq!(here.asked_journal(), [""; 0], "{active} {result}: not asked");
        let said = if memory {
            "kept: why it last stopped, by its Result"
        } else {
            "kept: why it last stopped is not asked of the journal"
        };
        assert!(traced.contains(said), "{active} {result}: {traced}");
    }
}

/// A program running again after systemd restarted it says, by its count
/// of restarts, that the last was for memory, when the journal's last
/// result for it is `oom-kill`: its `Result` is `success` again by then.
/// No time bounds the question, since that stop came before this run.
#[test]
fn a_program_running_again_after_a_stop_for_memory_says_so_by_its_restarts() {
    let here = Here::new();
    here.keep(CODER).unwrap();
    here.rule(None, None, Some("64m")).unwrap();
    here.journal(&["exit-code", "oom-kill"]);
    for (active, running, json) in [
        ("active", "running since 11:20", serde_json::json!({"since": "11:20"})),
        ("activating", "starting", serde_json::json!("starting")),
    ] {
        here.shows(active, "success", 3);
        let (row, _) = here.listed();
        assert_eq!(
            row.to_string(),
            format!(
                "coder   {running} · starts when this computer starts · 3 restarts, the last for memory · port 8101 \
                 · at most 64m of memory"
            )
        );
        assert_eq!(
            serde_json::to_value(&row).unwrap()["status"],
            serde_json::json!({"running": json, "starts": "at_boot", "restarts": 3, "stopped": "memory"})
        );
        assert_eq!(here.asked_journal(), [JOURNAL]);
    }
    // Its last stop was a plain failure: the count alone, as before.
    here.journal(&["oom-kill", "exit-code"]);
    assert_eq!(
        here.listed().0.to_string(),
        "coder   starting · starts when this computer starts · 3 restarts · port 8101 · at most 64m of memory"
    );
}

/// A Run that was not verified takes back the card it stored, and leaves
/// rules set under that name before it: they were its person's, for an
/// app given under the name or a keep since removed, not the Run's.
#[test]
fn an_unverified_run_takes_its_card_back_and_leaves_rules_set_before_it() {
    let here = Here::new();
    let name = Name::new("coder").unwrap();
    let dir = here.places.data.join("coder");
    here.keep(CODER).unwrap();
    here.places.forget(&name, &Stored::New).unwrap();
    assert!(!dir.exists(), "no rules, so its folder goes whole");
    let podman = Podman::by(Arc::new(Pods(Ok("coder"))));
    let change = Change::parse(None, Some("2"), None).unwrap();
    kept::rules_given(&podman, &here.places, "coder", &change, Under::Pod).unwrap();
    std::fs::write(dir.join("compose.yaml"), CODER).unwrap();
    std::fs::write(dir.join("unit.hash"), "a seal").unwrap();
    here.places.forget(&name, &Stored::New).unwrap();
    let left: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(left, ["rules.json"]);
    assert_eq!(std::fs::read_to_string(here.rules_file()).unwrap(), "{\"cores\":2}\n");
    assert_eq!(
        std::fs::metadata(here.rules_file()).unwrap().permissions().mode() & 0o777,
        0o600
    );
}
