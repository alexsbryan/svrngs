//! Keep: run, verify, refuse (catalog §2.1), and what each Keep scenario
//! does alike. Each scenario names its catalog id first; the program kept
//! is the stand-in (standin.py), on a port of its computer's own.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::computer::{Computer, Job, Seen, World};

/// What `POST /run` answers once svrngs keeps `name`, verified, for a
/// person whose account starts nothing before they log in (native_run.rs
/// `Boot::back`; words.rs `started`).
/// The words of an answer from the home page: the answer itself where it
/// is words, or a refusal's `error`.
pub(crate) fn words(answer: &Value) -> String {
    match answer.as_str() {
        Some(said) => said.to_string(),
        None => answer["error"].as_str().unwrap_or_default().to_string(),
    }
}

pub(crate) fn kept_words(name: &str) -> Value {
    json!(format!(
        "svrngs runs {name} now. It comes back when you log in."
    ))
}

/// The home page's Keep it running for `name` on `port`: `command` run in
/// `folder`, started at login. Its status and answer.
pub(crate) async fn keep_it_running(
    at: &Computer,
    name: &str,
    port: u16,
    folder: &Path,
    command: &str,
) -> (u16, Value) {
    let asked =
        json!({ "name": name, "port": port, "folder": folder, "command": command, "boot": false });
    at.home_page("POST", "/run", Some(asked)).await
}

/// `name` kept from the home page and answering on `port`: the job that
/// holds it.
pub(crate) async fn kept(at: &Computer, name: &str, port: u16) -> Job {
    let (program, folder) = at.standin(name);
    let command = format!("{} {port}", program.display());
    let answer = keep_it_running(at, name, port, &folder, &command).await;
    assert_eq!(
        answer,
        (200, kept_words(name)),
        "{name} kept on {}",
        at.name
    );
    at.holder(port).unwrap_or_else(|| {
        panic!(
            "a job holds {port} once {name} is kept: {:?}",
            at.listeners(port)
        )
    })
}

/// The home page's row for `name` under Already running here (GET /run).
pub(crate) async fn row(at: &Computer, name: &str) -> Value {
    let (status, rows) = at.home_page("GET", "/run", None).await;
    assert_eq!(status, 200, "GET /run: {rows}");
    let rows = rows["rows"].as_array().cloned().unwrap_or_default();
    rows.into_iter()
        .find(|r| r["name"] == name)
        .unwrap_or(Value::Null)
}

/// K-RUN-01 — "Keep it running" from the home page runs it and says when it
/// comes back: a program Ana lent while she ran it by hand is kept by
/// svrngs once she stops her copy; its job alone holds the port and starts
/// at login, her row says svrngs runs it, and once the page approves what
/// answers as that job, Bo opens it.
#[tokio::test(flavor = "multi_thread")]
async fn k_run_01_keep_it_running_from_the_home_page() {
    let world = World::new("k_run_01");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let Some(bo) = world.computer("bo").await else {
        return;
    };
    let (elm, port, program, folder) = lent_by_hand(&ana, &bo, "pad").await;
    let command = format!("{} {port}", program.display());
    let answer = keep_it_running(&ana, "pad", port, &folder, &command).await;
    assert_eq!(answer, (200, kept_words("pad")));
    let job = ana.holder(port).expect("one job holds pad's port");
    assert!(
        job.running && job.at_login && job.run.is_some(),
        "pad's job runs and starts at login: {job:?}"
    );
    let row = row(&ana, "pad").await;
    let text = row["text"].as_str().unwrap_or_default();
    // launchd keeps no time an agent started, so a Mac's row says none
    // (catalog P-01; svrngs-keeper launchd.rs `observe`).
    let says = match cfg!(target_os = "macos") {
        true => text == "Run by svrngs.",
        false => text.starts_with("Run by svrngs, since "),
    };
    assert!(says, "Ana's row: {row}");
    assert_eq!(row["button"], "Stop pad", "{row}");
    // What the page does once Start answered (keep-running.js `carry`).
    let (status, lent) = lent_row(&ana, "pad").await;
    let approve = json!({ "token": lent["token"], "keep": true });
    let (status, approved) = match status {
        200 => {
            ana.home_page("POST", "/v1/lends/pad/approve", Some(approve))
                .await
        }
        _ => (status, lent),
    };
    assert!(
        (200..300).contains(&status),
        "the page approves pad as svrngs's job: {status} {approved}"
    );
    bo_opens(&bo, &elm, port).await;
}

/// `ana` lends `name` while she runs it by hand, in a group `bo` joins,
/// as `svrngs share <port> --name <name> --group elm` lends it from a
/// terminal-less shell; then stops her own copy. The group's id, the
/// port, the program and its folder.
pub(crate) async fn lent_by_hand(
    ana: &Computer,
    bo: &Computer,
    name: &str,
) -> (String, u16, PathBuf, PathBuf) {
    let elm = ana.founds("elm").await;
    bo.joins(&ana.invites(&elm).await, "elm").await;
    let port = ana.port();
    let (program, folder) = ana.standin(name);
    let own = ana.by_hand(&[program.to_str().unwrap(), &port.to_string()], &folder);
    ana.listening(port).await;
    let shared = ana
        .svrngs(&[
            "share",
            &port.to_string(),
            "--program",
            name,
            "--name",
            name,
            "--group",
            "elm",
        ])
        .await;
    assert_eq!(
        shared.code, 0,
        "Ana lends {name} while she runs it: {shared:?}"
    );
    own.stop();
    (elm, port, program, folder)
}

/// The home page's row for the lend `name` under What you lend (GET /lent).
pub(crate) async fn lent_row(at: &Computer, name: &str) -> (u16, Value) {
    let (status, lent) = at.home_page("GET", "/lent", None).await;
    let rows = lent["lent"].as_array().cloned().unwrap_or_default();
    match rows.into_iter().find(|l| l["name"] == name) {
        Some(row) if status == 200 => (200, row),
        _ => (status, lent),
    }
}

/// Bo opens Ana's pad in the group `elm`, and the stand-in on `port`
/// answers him.
pub(crate) async fn bo_opens(bo: &Computer, elm: &str, port: u16) {
    let origin = bo.lend_of(elm, "ana", "pad").await;
    let (status, body) = bo.opens(&origin, "/").await;
    assert_eq!(status, 200, "Bo opens pad: {body}");
    assert!(
        body.starts_with(&format!("standin answers on {port}")),
        "what Bo got: {body}"
    );
}

/// K-RUN-10 — the page's command line is split as a shell would, and what
/// only a shell understands points to the terminal: each refused, the world
/// as it was; `~` runs as the home's path.
#[tokio::test(flavor = "multi_thread")]
async fn k_run_10_shell_only_syntax_points_to_the_terminal() {
    let world = World::new("k_run_10");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    let (program, folder) = ana.standin("notes");
    let p = program.display();
    let before = ana.world(&[port]);
    for (command, says) in [
        (
            format!("{p} {port} | cat"),
            "which only a shell understands",
        ),
        (
            format!("{p} $(echo {port})"),
            "which only a shell understands",
        ),
        (
            format!("{p} `echo {port}`"),
            "which only a shell understands",
        ),
        (
            format!("{p} {port} && true"),
            "which only a shell understands",
        ),
        (format!("A=1 {p} {port}"), "only a shell can give one"),
    ] {
        let (status, why) = keep_it_running(&ana, "notes", port, &folder, &command).await;
        let why = words(&why);
        assert!(!(200..300).contains(&status), "{command:?} was kept: {why}");
        assert!(
            why.contains(says) && why.contains(&format!("svrngs keep {port} --")),
            "{command:?}: {why}"
        );
        assert_eq!(
            ana.world(&[port]),
            before,
            "{command:?} changed the computer"
        );
    }
    let home = format!("~/programs/notes/standin.py {port}");
    let answer = keep_it_running(&ana, "notes", port, &folder, &home).await;
    assert_eq!(answer, (200, kept_words("notes")), "{home:?}");
    let job = ana.holder(port).expect("a job holds notes's port");
    let args = std::process::Command::new("ps")
        .args(["-o", "args=", "-p"])
        .arg(job.pid.unwrap().to_string())
        .output()
        .unwrap();
    let args = String::from_utf8_lossy(&args.stdout);
    assert!(
        args.contains(&format!("{p} {port}")),
        "~ runs as the home's path: {args}"
    );
}

/// K-RUN-11 — nothing kept from a group's synced folder: a folder, or a
/// program, inside it is refused, naming the synced folder, and the world
/// is as it was.
#[tokio::test(flavor = "multi_thread")]
async fn k_run_11_nothing_kept_from_a_synced_folder() {
    let world = World::new("k_run_11");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let elm = ana.founds("elm").await;
    let synced = ana.folder(&elm).await;
    let port = ana.port();
    let (program, folder) = ana.standin("pad");
    let inside = synced.join("pad");
    std::fs::create_dir_all(&inside).unwrap();
    let copy = inside.join("standin.py");
    std::fs::copy(&program, &copy).unwrap();
    let before = ana.world(&[port]);
    for (folder, program) in [(&inside, &program), (&folder, &copy)] {
        let command = format!("{} {port}", program.display());
        let (status, why) = keep_it_running(&ana, "pad", port, folder, &command).await;
        let why = words(&why);
        assert!(
            !(200..300).contains(&status),
            "kept from {}: {why}",
            folder.display()
        );
        assert!(
            why.contains("a folder your group syncs")
                && why.contains(&synced.display().to_string()),
            "{why}"
        );
        assert_eq!(ana.world(&[port]), before, "a refusal changed the computer");
    }
}

/// K-RUN-02 — `svrngs keep <port> -- <command>` shows the command and
/// folder and waits for Enter: nothing changes before Enter; after it, the
/// port's one job runs the command, the lend is approved as that job, and
/// Bo opens it.
#[tokio::test(flavor = "multi_thread")]
async fn k_run_02_svrngs_keep_waits_for_enter_then_keeps() {
    let world = World::new("k_run_02");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let Some(bo) = world.computer("bo").await else {
        return;
    };
    let (elm, port, program, folder) = lent_by_hand(&ana, &bo, "pad").await;
    let p = port.to_string();
    let before = ana.world(&[port]);
    let mut terminal = ana.terminal(&["keep", &p, "--", program.to_str().unwrap(), &p], &folder);
    assert!(
        terminal.shows("Press Enter to keep it").await,
        "{}",
        terminal.shown()
    );
    let shown = terminal.shown();
    let line = format!("{} {port}", program.display());
    assert!(
        shown.contains(&line) && shown.contains(&folder.display().to_string()),
        "{shown}"
    );
    assert_eq!(ana.world(&[port]), before, "nothing changes before Enter");
    terminal.types("").await;
    no_linger(&mut terminal).await;
    let said = terminal.ends().await;
    assert_eq!(said.code, 0, "{said:?}");
    assert!(said.out.contains("pad is kept to"), "{}", said.out);
    let job = ana.holder(port).expect("one job holds pad's port");
    assert!(job.running && job.at_login, "{job:?}");
    bo_opens(&bo, &elm, port).await;
}

/// Whether to start what is kept before anyone logs in, asked at a
/// terminal where the account's linger is off or can't be read (kept.rs
/// `boot`): no. Nothing, where it is not asked.
async fn no_linger(terminal: &mut crate::computer::Terminal) {
    if terminal.shows("even before you log in?").await {
        terminal.types("n").await;
    }
}

/// K-RUN-03 — no terminal, nothing kept: `svrngs keep` and `svrngs run`
/// with nothing to press Enter in end not 0, saying it needs a terminal,
/// and the world is as it was.
#[tokio::test(flavor = "multi_thread")]
async fn k_run_03_no_terminal_nothing_kept() {
    let world = World::new("k_run_03");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let Some(bo) = world.computer("bo").await else {
        return;
    };
    let (_, port, program, _) = lent_by_hand(&ana, &bo, "pad").await;
    let (p, program) = (port.to_string(), program.display().to_string());
    let before = ana.world(&[port]);
    let keep = ["keep", &p, "--", &program, &p];
    let run = ["run", "notes", "--port", &p, "--", &program, &p];
    for args in [&keep[..], &run[..]] {
        let said = ana.svrngs(args).await;
        assert_ne!(said.code, 0, "{args:?}: {said:?}");
        assert!(
            said.text().contains("press Enter in a terminal"),
            "{args:?}: {said:?}"
        );
        assert_eq!(ana.world(&[port]), before, "{args:?} changed the computer");
    }
}

/// K-RUN-04 — `svrngs run` keeps a program and lends nothing: its job runs
/// and starts at login once Enter is pressed, and no lend has its name.
#[tokio::test(flavor = "multi_thread")]
async fn k_run_04_svrngs_run_keeps_and_lends_nothing() {
    let world = World::new("k_run_04");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    let (program, folder) = ana.standin("notes");
    let p = port.to_string();
    let mut terminal = ana.terminal(
        &[
            "run",
            "notes",
            "--port",
            &p,
            "--",
            program.to_str().unwrap(),
            &p,
        ],
        &folder,
    );
    assert!(
        terminal.shows("Press Enter to keep it").await,
        "{}",
        terminal.shown()
    );
    terminal.types("").await;
    no_linger(&mut terminal).await;
    let said = terminal.ends().await;
    assert_eq!(said.code, 0, "{said:?}");
    let job = ana.holder(port).expect("one job holds notes's port");
    assert!(job.running && job.at_login, "{job:?}");
    let (status, lent) = lent_row(&ana, "notes").await;
    assert_eq!(status, 200, "{lent}");
    assert!(lent.get("name").is_none(), "notes is lent: {lent}");
}

/// K-RUN-05 — a port the person's own copy holds is refused, and their
/// program is left alone: refused in words naming it, the world as it was,
/// their copy still running and holding the port.
#[tokio::test(flavor = "multi_thread")]
async fn k_run_05_a_port_someone_else_holds_is_refused() {
    let world = World::new("k_run_05");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    let (program, folder) = ana.standin("pad");
    let mut own = ana.by_hand(&[program.to_str().unwrap(), &port.to_string()], &folder);
    let held = ana.listening(port).await;
    let before = ana.world(&[port]);
    let command = format!("{} {port}", program.display());
    let (status, why) = keep_it_running(&ana, "pad", port, &folder, &command).await;
    assert!(!(200..300).contains(&status), "kept on a held port: {why}");
    assert!(
        words(&why).contains(&format!("Port {port} is in use by")),
        "{why}"
    );
    assert_eq!(
        ana.world(&[port]),
        before,
        "the refusal changed the computer"
    );
    assert!(own.runs(), "Ana's own copy was stopped");
    assert_eq!(ana.listeners(port), held, "Ana's copy still holds the port");
}

/// Keep it running for a program that exits 3 at once: the world before,
/// and the refusal's status and words. Spends Keep's 30 s wait for an
/// answer, which no setting shortens (native_run.rs `install`).
async fn exits_at_once(ana: &Computer) -> (Seen, u16, String, u16) {
    let port = ana.port();
    let (program, folder) = ana.standin("pad");
    let before = ana.world(&[port]);
    let command = format!("{} {port} --exit 3", program.display());
    let (status, why) = keep_it_running(ana, "pad", port, &folder, &command).await;
    (before, status, words(&why), port)
}

/// K-RUN-07 — a program that exits at once is not kept, and its exit status
/// is said: refused naming status 3 and that nothing was kept; no row (the
/// computer as it was is [`k_run_07_world`]).
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    target_os = "macos",
    ignore = "known failure: on a Mac the refusal says its last exit code was 3, not Linux's exit status 3 (apps/svrngs-keeper/src/native_run.rs:413; Linux's, :347)"
)]
async fn k_run_07_words() {
    let world = World::new("k_run_07_words");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let (_, status, why, _) = exits_at_once(&ana).await;
    assert!(!(200..300).contains(&status), "kept: {why}");
    assert!(
        why.contains("exit status 3") && why.contains("nothing was kept"),
        "{why}"
    );
    assert!(
        row(&ana, "pad").await.is_null(),
        "a row for what was not kept"
    );
}

/// K-RUN-07 — a program not kept leaves the computer as it was: no job of
/// it left, failed or otherwise.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "known failure: a program not kept stays listed as a failed job, and kept.slice stays written: its unit is disabled and removed but never reset (apps/svrngs-keeper/src/systemd.rs:108-115, apps/svrngs-keeper/src/native_run.rs:367-369)"]
async fn k_run_07_world() {
    let world = World::new("k_run_07_world");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let (before, status, why, port) = exits_at_once(&ana).await;
    assert!(!(200..300).contains(&status), "kept: {why}");
    assert_eq!(
        ana.world(&[port]),
        before,
        "a program not kept changed the computer"
    );
}

/// K-RUN-13 — a program not found, or a folder that isn't one, is refused
/// by name, and the world is as it was.
#[tokio::test(flavor = "multi_thread")]
async fn k_run_13_not_found_and_not_a_folder_are_refused() {
    let world = World::new("k_run_13");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    let (program, folder) = ana.standin("pad");
    let (gone, nowhere) = (folder.join("gone.py"), folder.join("nowhere"));
    let before = ana.world(&[port]);
    for (folder, command, says) in [
        (
            &folder,
            format!("{} {port}", gone.display()),
            format!("{} isn't there", gone.display()),
        ),
        (
            &folder,
            format!("no-such-program {port}"),
            "can't find no-such-program in your PATH".into(),
        ),
        (
            &nowhere,
            format!("{} {port}", program.display()),
            format!("{} isn't there", nowhere.display()),
        ),
        (
            &program,
            format!("{} {port}", program.display()),
            format!("{} isn't a folder", program.display()),
        ),
    ] {
        let (status, why) = keep_it_running(&ana, "pad", port, folder, &command).await;
        let why = words(&why);
        assert!(
            !(200..300).contains(&status),
            "{command:?} in {}: kept",
            folder.display()
        );
        assert!(
            why.contains(&says),
            "{command:?} in {}: {why}",
            folder.display()
        );
        assert_eq!(
            ana.world(&[port]),
            before,
            "{command:?} changed the computer"
        );
    }
}

/// K-RUN-14 — a name that already runs is never replaced by Keep it
/// running: refused, saying it already runs here; its job's run unchanged.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    target_os = "macos",
    ignore = "known failure: on a Mac the refusal says this name already has a setup here, not the name as Linux's does (apps/svrngs-keeper/src/launchd.rs:175, by kept.rs:154; Linux's, native_run.rs:288)"
)]
async fn k_run_14_a_name_that_runs_is_never_replaced() {
    let world = World::new("k_run_14");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    let was = kept(&ana, "notes", port).await;
    let other = ana.port();
    let (program, folder) = ana.standin("notes");
    let command = format!("{} {other}", program.display());
    let (status, why) = keep_it_running(&ana, "notes", other, &folder, &command).await;
    let why = words(&why);
    assert!(!(200..300).contains(&status), "notes replaced: {why}");
    assert!(why.contains("notes already"), "{why}");
    let now = ana.holder(port).expect("notes still holds its port");
    assert_eq!(
        (now.name, now.run),
        (was.name, was.run),
        "the job's run changed"
    );
    assert!(
        ana.listeners(other).is_empty(),
        "something listens on {other}"
    );
}
