// SPDX-License-Identifier: AGPL-3.0-or-later
//! One approved step of J at the door: apps/airlock-sim as P's step controller (`--state`), J/17 and K/18 both 240 °C.
use super::*;

/// P's controller started over its own folder in `dir` and P's: the port it listens on, its sensor, its log.
async fn controller(
    dir: &std::path::Path,
) -> (
    tokio::process::Child,
    u16,
    std::path::PathBuf,
    std::path::PathBuf,
) {
    let (state, p) = (dir.join("state"), dir.join("p"));
    let more = [
        "--state".as_ref(),
        state.as_os_str(),
        "--device".as_ref(),
        p.as_os_str(),
    ];
    printer_with(dir, &more).await
}

/// What P's controller over `dir` keeps as `name`, as an Authorization header's value.
fn bearer(dir: &std::path::Path, name: &str) -> String {
    let token = std::fs::read_to_string(dir.join("state").join(name)).unwrap();
    format!("Bearer {}", token.trim())
}

/// P lent as `lend` says, the door sending its controller's door token in `dir` as the lend's Authorization.
fn lend(world: &World, dir: &std::path::Path, lend: serde_json::Value) {
    world.secret("printer", "authorization", &bearer(dir, "door.token"));
    world.lend("printer", lend);
}

/// The issuer's `op` at P's controller over `dir` on `port`, with its issuer token, never through the door: its status
/// and answer.
async fn issue(
    dir: &std::path::Path,
    port: u16,
    op: &str,
    body: serde_json::Value,
) -> (u16, serde_json::Value) {
    let mut sock = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    let (status, said) = on(
        &mut sock,
        "POST",
        &format!("/issuer/v1/{op}"),
        &format!("{JSON}Authorization: {}\r\n", bearer(dir, "issuer.token")),
        &body.to_string(),
    )
    .await;
    (status, serde_json::from_str(&said).unwrap_or_default())
}

/// P's funds as its controller on `port` says: spent and available.
async fn ledger(port: u16) -> (u64, u64) {
    let mut sock = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    let (_, said) = on(&mut sock, "GET", "/ledger", "", "").await;
    let said: serde_json::Value = serde_json::from_str(&said).unwrap();
    (
        said["spent"].as_u64().unwrap(),
        said["available"].as_u64().unwrap(),
    )
}

/// 100 funded, J/17 at `celsius` and K/18 at 240 registered, 80 held for J: both orders open in the controller's journal.
async fn control(dir: &std::path::Path, port: u16, celsius: i64) {
    let work = |step: u32, order: &str, celsius: i64| serde_json::json!({ "step": step, "order": order, "revision": 1, "celsius": celsius });
    for (op, body) in [
        ("fund", serde_json::json!({ "units": 100 })),
        ("register", work(17, "J", celsius)),
        ("register", work(18, "K", 240)),
        ("reserve", serde_json::json!({ "step": 17, "units": 80 })),
    ] {
        assert_eq!(
            issue(dir, port, op, body.clone()).await.0,
            200,
            "{op} {body}"
        );
    }
}

/// Each work P ran, from its own log: (order, step).
fn p_ran(dir: &std::path::Path) -> Vec<(String, u64)> {
    let text = std::fs::read_to_string(dir.join("p/ran.jsonl")).unwrap_or_default();
    let line = |l: &str| serde_json::from_str::<serde_json::Value>(l).unwrap();
    let work = |v: serde_json::Value| {
        (
            v["ran"]["order"].as_str().unwrap().to_string(),
            v["ran"]["step"].as_u64().unwrap(),
        )
    };
    text.lines().map(line).map(work).collect()
}

/// The lend of P to the makerspace: its controller's one command, `run_step`, a registered step's number its key.
fn stepped(port: u16) -> serde_json::Value {
    serde_json::json!({ "port": port, "kind": "airlock", "refused": [], "groups": [NS],
        "governed": { "v": 1, "resource": "printer", "reads": ["/status"], "requires": [MAKER], "commands": [
            { "verb": "run_step", "key": { "name": "step", "unit": "step", "min": 1, "max": 1000000, "step": 1,
                "may_lower": false } } ] } })
}

/// The exact approval: Bo may run step `step` of Ada's printer, that number alone (min = max).
fn step_approval(step: i64) -> canon_core::ActKind {
    let key = serde_json::json!({ "name": "step", "unit": "step", "min": step, "max": step });
    let text = serde_json::json!({ "svrngs.command": { "v": 1, "lender": svrngs_node::actor_of(&super::super::signing(1)),
        "resource": "printer", "verb": "run_step", "key": key, "people": [svrngs_node::actor_of(&super::super::signing(2))] } });
    canon_core::ActKind::Assert {
        text: text.to_string(),
        from: None,
        source: None,
    }
}

/// The makerspace with Ada, Cy and Dee, deciding its commands room by everyone.
async fn makerspace() -> (World, Record) {
    let world = World::new(|dir| {
        let rail =
            svrngs_runtime::RingRail::new(dir, std::sync::Arc::new(super::super::signing(1)));
        let people = [("ada", 1), ("cy", 3), ("dee", 4)].map(|(p, k)| {
            (
                svrngs_node::Person::parse(p).unwrap(),
                vec![svrngs_node::actor_of(&super::super::signing(k))],
            )
        });
        rail.set_seed(
            MAKER,
            &svrngs_node::Roster::new(people.into_iter().collect()),
        )
        .unwrap();
    })
    .await;
    let mut rec = Record::new();
    let room = canon_core::ActKind::Ratification {
        text: "Everyone agrees.".into(),
        rule: canon_core::Ratify::Unanimous,
        scope: Some(house()),
        governs: Some(canon_core::Governs::All),
        personal: None,
    };
    let room = rec.write(&world, CY, room);
    rec.write(&world, DEE, yes(&room));
    rec.write(&world, ADA, yes(&room));
    (world, rec)
}

/// `step`'s approval adopted by everyone in the commands room: its id.
fn adopt(world: &World, rec: &mut Record, step: i64) -> canon_core::ActId {
    let grant = rec.write(world, ADA, step_approval(step));
    rec.write(world, ADA, placed(&grant));
    rec.write(world, DEE, yes(&grant));
    rec.write(world, CY, yes(&grant));
    grant
}

/// `grant` withdrawn by everyone.
fn withdraw(world: &World, rec: &mut Record, grant: &canon_core::ActId) {
    let out = canon_core::ActKind::Retract {
        target: grant.clone(),
        rationale: "cancelled".into(),
    };
    let out = rec.write(world, CY, out);
    rec.write(world, DEE, yes(&out));
    rec.write(world, ADA, yes(&out));
}

/// Bo asks step `body` of P through the door on `sock`, P's reading fresh: status and answer.
async fn run(
    sock: &mut tokio::net::TcpStream,
    sensor: &std::path::Path,
    body: &str,
) -> (u16, String) {
    std::fs::write(sensor, format!("200 {}", now())).unwrap();
    on(sock, "POST", "/lend/printer/ops/v1/run_step", JSON, body).await
}

/// A refusal at the door, before dispatch: nothing reached P's controller.
fn closed((status, said): &(u16, String), log: &std::path::Path, had: usize, why: &str) {
    assert_eq!((*status, effects(log).len()), (403, had), "{why}: {said}");
    assert!(
        said.contains("closed"),
        "{why}: refused at the door: {said}"
    );
}

/// Healthy J/17 runs once, 80 spent; K/18, no step, raw heat never reach P; J again after a restart: its first outcome.
#[tokio::test(flavor = "multi_thread")]
async fn one_approved_step_of_j_runs_once_and_k_never() {
    let (world, mut rec) = makerspace().await;
    let dir = tempfile::tempdir().unwrap();
    let (sim, port, sensor, log) = controller(dir.path()).await;
    control(dir.path(), port, 240).await;
    lend(&world, dir.path(), stepped(port));
    adopt(&world, &mut rec, 17);
    let bo: SocketAddr = world.as_key(2, Alpn::Member).await;
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();

    let (status, said) = run(&mut sock, &sensor, r#"{"step":17}"#).await;
    assert_eq!(status, 200, "J's step: {said}");
    assert_eq!(
        p_ran(dir.path()),
        vec![("J".to_string(), 17)],
        "P ran J's 17"
    );
    assert_eq!(ledger(port).await, (80, 20));
    let approval = effects(&log)[0]["approval"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        approval.starts_with(&format!("{MAKER}=")),
        "the approval the door held it to, told: {approval:?}"
    );

    let k = run(&mut sock, &sensor, r#"{"step":18}"#).await;
    closed(&k, &log, 1, "K's step, never approved");
    for body in ["{}", r#"{"step":17,"celsius":240}"#] {
        let (status, said) = run(&mut sock, &sensor, body).await;
        assert!(
            (400..500).contains(&status) && effects(&log).len() == 1,
            "{body}: {status} {said}"
        );
    }
    let raw = on(
        &mut sock,
        "POST",
        "/lend/printer/ops/v1/set_temperature",
        JSON,
        r#"{"celsius":240}"#,
    )
    .await;
    assert!(
        (400..500).contains(&raw.0) && effects(&log).len() == 1,
        "raw temperature: {raw:?}"
    );

    // The reply lost, P's controller restarted, J asked again on a new connection: its first outcome.
    let mut sim = sim;
    sim.kill().await.unwrap();
    let (_sim, port, sensor, log) = controller(dir.path()).await;
    lend(&world, dir.path(), stepped(port));
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    let (status, said) = run(&mut sock, &sensor, r#"{"step":17}"#).await;
    assert_eq!(status, 200, "J again: {said}");
    assert!(
        said.contains(r#""again":true"#),
        "its first outcome: {said}"
    );
    assert_eq!(
        (p_ran(dir.path()).len(), ledger(port).await),
        (1, (80, 20)),
        "one effect, one debit"
    );
    let _ = log;
}

/// J asked straight at P's port with a forged approval and no door token: nothing runs; through the door it does.
/// Planted: the token unchecked.
#[tokio::test(flavor = "multi_thread")]
async fn a_step_asked_past_the_door_runs_nothing_whatever_approval_it_names() {
    let (world, mut rec) = makerspace().await;
    let dir = tempfile::tempdir().unwrap();
    let (_sim, port, sensor, log) = controller(dir.path()).await;
    control(dir.path(), port, 240).await;
    lend(&world, dir.path(), stepped(port));
    adopt(&world, &mut rec, 17);
    let forged = format!("{JSON}x-svrngs-approval: {MAKER}=forged\r\n");
    let issuer = bearer(dir.path(), "issuer.token");
    for (why, auth) in [
        ("no token", String::new()),
        ("the issuer's token", format!("Authorization: {issuer}\r\n")),
        ("another", "Authorization: Bearer 00\r\n".to_string()),
    ] {
        std::fs::write(&sensor, format!("200 {}", now())).unwrap();
        let mut sock = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        let headers = format!("{forged}{auth}");
        let (status, said) = on(
            &mut sock,
            "POST",
            "/ops/v1/run_step",
            &headers,
            r#"{"step":17}"#,
        )
        .await;
        assert_eq!(status, 401, "{why}: {said}");
        assert!(
            p_ran(dir.path()).is_empty() && effects(&log).is_empty(),
            "{why}: nothing ran"
        );
    }
    for auth in [
        String::new(),
        format!("Authorization: {}\r\n", bearer(dir.path(), "door.token")),
    ] {
        let mut sock = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        let cancel = on(
            &mut sock,
            "POST",
            "/issuer/v1/cancel",
            &format!("{JSON}{auth}"),
            r#"{"step":17}"#,
        )
        .await;
        assert_eq!(
            cancel.0, 401,
            "a cancel without the issuer's token: {cancel:?}"
        );
    }
    assert_eq!(ledger(port).await, (0, 20), "J's 80 still held");

    let bo: SocketAddr = world.as_key(2, Alpn::Member).await;
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    std::fs::write(&sensor, format!("200 {}", now())).unwrap();
    let (status, said) = on(
        &mut sock,
        "POST",
        "/lend/printer/ops/v1/run_step",
        &forged,
        r#"{"step":17}"#,
    )
    .await;
    assert_eq!(status, 200, "through the door: {said}");
    let approval = effects(&log)[0]["approval"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        approval.starts_with(&format!("{MAKER}=")) && !approval.contains("forged"),
        "the door's approval, never the asker's: {approval:?}"
    );
}

/// J held at its handoff: another approval never stands in; cancelled while it waits, never runs; K runs on its own 80.
#[tokio::test(flavor = "multi_thread")]
async fn j_held_at_its_handoff_runs_only_on_its_own_approval_and_never_once_cancelled() {
    let (world, mut rec) = makerspace().await;
    let dir = tempfile::tempdir().unwrap();
    let (_sim, port, sensor, log) = controller(dir.path()).await;
    control(dir.path(), port, 240).await;
    lend(&world, dir.path(), stepped(port));
    let j = adopt(&world, &mut rec, 17);
    let bo: SocketAddr = world.as_key(2, Alpn::Member).await;
    let held = async |sock: &mut tokio::net::TcpStream, change: &mut dyn FnMut()| {
        let stall = svrngs_node::door::stall::Stall::at_handoff(world.dir.path(), "printer");
        let ask = run(sock, &sensor, r#"{"step":17}"#);
        let hold = async {
            tokio::time::timeout(Duration::from_secs(10), stall.reached())
                .await
                .expect("admitted, then held");
            change();
            stall.release();
        };
        tokio::join!(ask, hold).0
    };
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();

    // A second approval of 17 adopted and J's own withdrawn while it waits: let in now, but not on what admitted it.
    let mut again = None;
    let swapped = held(&mut sock, &mut || {
        again = Some(adopt(&world, &mut rec, 17));
        withdraw(&world, &mut rec, &j);
    })
    .await;
    closed(&swapped, &log, 0, "another approval in J's place");
    assert!(
        swapped.1.contains("no longer stands"),
        "said why: {}",
        swapped.1
    );

    // J cancelled while it waits: its approval withdrawn and the issuer's cancel, before any claim.
    let again = again.unwrap();
    let mut released = None;
    let cancelled = held(&mut sock, &mut || {
        withdraw(&world, &mut rec, &again);
        let cancel = issue(
            dir.path(),
            port,
            "cancel",
            serde_json::json!({ "step": 17 }),
        );
        released = Some(tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(cancel)
        }));
    })
    .await;
    closed(&cancelled, &log, 0, "J cancelled while it waits");
    assert_eq!(released.unwrap().1["released"], 80, "its hold released");
    assert_eq!(
        issue(
            dir.path(),
            port,
            "cancel",
            serde_json::json!({ "step": 17 })
        )
        .await
        .1["released"],
        0,
        "once"
    );
    assert_eq!(ledger(port).await, (0, 100));

    // K approved, J cancelled: J is refused at the door; K runs on its own 80.
    adopt(&world, &mut rec, 18);
    assert_eq!(
        issue(
            dir.path(),
            port,
            "reserve",
            serde_json::json!({ "step": 18, "units": 80 })
        )
        .await
        .0,
        200
    );
    let j = run(&mut sock, &sensor, r#"{"step":17}"#).await;
    closed(&j, &log, 0, "K's approval is not J's");
    let (status, said) = run(&mut sock, &sensor, r#"{"step":18}"#).await;
    assert_eq!(status, 200, "K on its own: {said}");
    assert_eq!(p_ran(dir.path()), vec![("K".to_string(), 18)]);
    assert_eq!(ledger(port).await, (80, 20));
}

/// J let in, but P's queue holds K or J is 275 °C: refused, nothing run or spent; K's 80 refused while J holds 80 of 100.
#[tokio::test(flavor = "multi_thread")]
async fn j_let_in_never_runs_other_work_or_past_the_ceiling() {
    let (world, mut rec) = makerspace().await;
    adopt(&world, &mut rec, 17);
    let bo: SocketAddr = world.as_key(2, Alpn::Member).await;
    for (why, celsius, queued) in [
        ("P's queue holds K", 240, true),
        ("J at 275 °C", 275, false),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (_sim, port, sensor, _log) = controller(dir.path()).await;
        control(dir.path(), port, celsius).await;
        if queued {
            let k = serde_json::json!({ "step": 18, "order": "K", "revision": 1, "celsius": 240 });
            std::fs::write(dir.path().join("p/queue"), k.to_string()).unwrap();
        }
        lend(&world, dir.path(), stepped(port));
        let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
        let (status, said) = run(&mut sock, &sensor, r#"{"step":17}"#).await;
        assert_eq!(status, 403, "{why}: P's controller refuses: {said}");
        assert!(said.contains("refused"), "{why}: {said}");
        assert_eq!(
            (p_ran(dir.path()), ledger(port).await),
            (vec![], (0, 20)),
            "{why}: nothing ran or spent"
        );
        let k = issue(
            dir.path(),
            port,
            "reserve",
            serde_json::json!({ "step": 18, "units": 80 }),
        )
        .await;
        assert_eq!(k.0, 409, "{why}: K's 80 while J holds 80 of 100: {}", k.1);
    }
}

/// The printer's crew, a second group the lend requires, kept on Ada's computer: Ada and Bo, deciding by most.
const CREW: &str = "crew";

/// The lend of P to the makerspace, [`stepped`], that requires the crew as well.
fn crewed(port: u16) -> serde_json::Value {
    let mut lend = stepped(port);
    lend["governed"]["requires"] = serde_json::json!([MAKER, CREW]);
    lend
}

/// `value` put by Ada in `crew` and agreed by Bo: its id as the door names it, and as the record's answers do.
fn agreed(
    world: &World,
    crew: &mut Record,
    value: octavia::group::Value,
) -> (String, canon_core::ActId) {
    let text = octavia::group::Setting { scope: None, value }.text();
    let kind = canon_core::ActKind::Assert {
        text,
        from: None,
        source: None,
    };
    let (at, ada) = (
        crew.at,
        format!("human:{}", svrngs_node::actor_of(&super::super::signing(1))),
    );
    let named = canon_core::Act::new(kind.clone(), at, ada).id.to_string();
    let id = crew.write(world, ADA, kind);
    crew.write(world, BO, yes(&id));
    (named, id)
}

const BO: (u8, &str) = (2, "bo");

/// Bo's seat in the crew's operators job, agreed: its id as the door names it, and as the record's answers do.
fn seat_bo(world: &World, crew: &mut Record, job: &str) -> (String, canon_core::ActId) {
    let seat = octavia::group::Seat {
        job: job.into(),
        member: svrngs_node::actor_of(&super::super::signing(2)),
    };
    agreed(world, crew, octavia::group::Value::Seat(seat))
}

/// `seat` taken back by the crew: Ada's retraction, Bo's yes.
fn unseat(world: &World, crew: &mut Record, seat: &canon_core::ActId) {
    let out = canon_core::ActKind::Retract {
        target: seat.clone(),
        rationale: "rotated".into(),
    };
    let out = crew.write(world, ADA, out);
    crew.write(world, BO, yes(&out));
}

/// J in on the makerspace's approval and Bo's crew seat, held at its handoff; the seat replaced in its job, or gone:
/// never run. Planted: seats unheld.
#[tokio::test(flavor = "multi_thread")]
async fn j_held_at_its_handoff_never_runs_once_its_seat_is_replaced_or_removed() {
    let world = World::new(|dir| {
        let rail =
            svrngs_runtime::RingRail::new(dir, std::sync::Arc::new(super::super::signing(1)));
        let roster = |people: &[(&str, u8)]| {
            let each = people.iter().map(|(p, k)| {
                let key = svrngs_node::actor_of(&super::super::signing(*k));
                (svrngs_node::Person::parse(p).unwrap(), vec![key])
            });
            svrngs_node::Roster::new(each.collect())
        };
        rail.set_seed(MAKER, &roster(&[("ada", 1), ("cy", 3), ("dee", 4)]))
            .unwrap();
        rail.set_seed(CREW, &roster(&[("ada", 1), ("bo", 2)]))
            .unwrap();
    })
    .await;
    let mut rec = Record::new();
    let room = canon_core::ActKind::Ratification {
        text: "Everyone agrees.".into(),
        rule: canon_core::Ratify::Unanimous,
        scope: Some(house()),
        governs: Some(canon_core::Governs::All),
        personal: None,
    };
    let room = rec.write(&world, CY, room);
    rec.write(&world, DEE, yes(&room));
    rec.write(&world, ADA, yes(&room));
    adopt(&world, &mut rec, 17);
    // The crew decides by most of it, and keeps one job: who may run a step on the printer, held by one seat.
    let mut crew = Record::of(CREW);
    let most = canon_core::ActKind::Ratification {
        text: "Most of us agree.".into(),
        rule: canon_core::Ratify::Majority,
        scope: None,
        governs: None,
        personal: None,
    };
    crew.write(&world, ADA, most);
    let job = octavia::group::Job {
        thing: Some(octavia::group::ThingId("printer".into())),
        name: "operators".into(),
        may: ["run_step".to_string()].into(),
        starts: octavia::group::Starts::OnDecision,
        takes: octavia::group::Takes::Held,
    };
    let (job, _) = agreed(&world, &mut crew, octavia::group::Value::Job(job));
    let (_, first) = seat_bo(&world, &mut crew, &job);

    let dir = tempfile::tempdir().unwrap();
    let (_sim, port, sensor, log) = controller(dir.path()).await;
    control(dir.path(), port, 240).await;
    lend(&world, dir.path(), crewed(port));
    let bo: SocketAddr = world.as_key(2, Alpn::Member).await;
    let held = async |sock: &mut tokio::net::TcpStream, change: &mut dyn FnMut()| {
        let stall = svrngs_node::door::stall::Stall::at_handoff(world.dir.path(), "printer");
        let ask = run(sock, &sensor, r#"{"step":17}"#);
        let hold = async {
            tokio::time::timeout(Duration::from_secs(10), stall.reached())
                .await
                .expect("admitted, then held");
            change();
            stall.release();
        };
        tokio::join!(ask, hold).0
    };
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();

    // The seat replaced by a new one of Bo's in the same job while it waits: let in now, but not on its seat.
    let mut second = None;
    let replaced = held(&mut sock, &mut || {
        unseat(&world, &mut crew, &first);
        second = Some(seat_bo(&world, &mut crew, &job).1);
    })
    .await;
    closed(&replaced, &log, 0, "Bo's seat replaced in the same job");
    assert!(
        replaced.1.contains("no longer stands"),
        "said why: {}",
        replaced.1
    );

    // Only Bo's seat taken back while it waits: nothing at the crew lets it in.
    let second = second.unwrap();
    let removed = held(&mut sock, &mut || unseat(&world, &mut crew, &second)).await;
    closed(&removed, &log, 0, "Bo's seat taken back");
    assert!(p_ran(dir.path()).is_empty(), "nothing ran");

    // Seated again and let go unchanged: J runs once, told the makerspace's approval alone, the crew citing none.
    seat_bo(&world, &mut crew, &job);
    let (status, said) = held(&mut sock, &mut || {}).await;
    assert_eq!(status, 200, "J on the approval and the seat: {said}");
    assert_eq!(p_ran(dir.path()), vec![("J".to_string(), 17)]);
    let approval = effects(&log)[0]["approval"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        approval.starts_with(&format!("{MAKER}=")) && !approval.contains(CREW),
        "the approval it was held to, told: {approval:?}"
    );
}
