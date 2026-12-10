//! Share: a game on two UDP ports lent as one (GIVE §6.1), through its restarts and its computer's (catalog §2.7).

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::net::UdpSocket;

use crate::computer::{until, until_said, ByHand, Computer, World};
use crate::keep::lent_row;

/// What a game's ports are lent as: the main by its own name, the other with it, named by its port (cli.rs `share`).
const GAME: &str = "valheim";

/// SH-20: Ana's game on two UDP ports, lent as one, reaches Bo through its restart; after a power cut, away until
/// started; another program then, held.
#[tokio::test(flavor = "multi_thread")]
async fn sh_20_a_game_on_two_udp_ports_is_carried_through_its_restarts_and_power_cuts() {
    let world = World::new("sh_20");
    let Some(mut ana) = world.computer("ana").await else {
        return;
    };
    let Some(bo) = world.computer("bo").await else {
        return;
    };
    let elm = ana.founds("elm").await;
    bo.joins(&ana.invites(&elm).await, "elm").await;
    let ports = [ana.port(), ana.port()];
    let game = Game::copied(&ana, GAME, ports);
    let running = game.started(&ana).await;
    lends(&ana, ports).await;
    let names = [GAME.to_string(), format!("{GAME}-{}", ports[1])];
    let plays = connects(&bo, &elm, &ana.key().await, &names).await;

    // Its server restarted by hand, as after an update: the same program, so each port is carried still.
    carried(&plays, ports, "before its restart").await;
    running.stop();
    let running = game.started(&ana).await;
    carried(&plays, ports, "after Ana restarts it").await;

    // The power cut, and back with svrngs before the game: away, which the game's start ends, never held.
    drop(running);
    ana.cut_power();
    ana.boots().await;
    for (name, play) in names.iter().zip(&plays) {
        told(
            &bo,
            play,
            name,
            "cannot be reached here: nothing answers on its port",
        )
        .await;
        let (status, row) = lent_row(&ana, name).await;
        assert_eq!(status, 200, "Ana's row for {name}: {row}");
        assert!(
            row.get("held").is_none(),
            "{name} is away, not held, after a boot: {row}"
        );
    }
    let running = game.started(&ana).await;
    carried(&plays, ports, "once Ana starts it after the boot").await;

    // Another program on its ports after a boot is not what she lent: held, told, and carried nothing.
    drop(running);
    ana.cut_power();
    ana.boots().await;
    let other = Game::copied(&ana, "other", ports).started(&ana).await;
    for (name, play) in names.iter().zip(&plays) {
        told(
            &bo,
            play,
            name,
            "a program ana didn’t choose was on its port",
        )
        .await;
        let what = format!("Ana's row says {name} is held");
        until(&what, || async {
            let (status, row) = lent_row(&ana, name).await;
            (status == 200 && row["held"] == "another").then_some(row)
        })
        .await;
    }
    for (play, port) in plays.iter().zip(ports) {
        let heard = answer(*play, "to another").await;
        assert_eq!(
            heard, None,
            "nothing of another program on {port} reaches Bo"
        );
    }
    other.stop();
}

/// A game's server on its ports: the stand-in answering UDP (standin.py `--udp`), in a folder of its name.
struct Game {
    program: PathBuf,
    folder: PathBuf,
    ports: [u16; 2],
}

impl Game {
    fn copied(at: &Computer, name: &str, ports: [u16; 2]) -> Game {
        let (program, folder) = at.standin(name);
        Game {
            program,
            folder,
            ports,
        }
    }

    /// Started by hand in its folder, the same command each time, once it answers on each port there.
    async fn started(&self, at: &Computer) -> ByHand {
        let [first, then] = self.ports.map(|p| p.to_string());
        let argv = [self.program.to_str().unwrap(), &first, "--udp", &then];
        let running = at.by_hand(&argv, &self.folder);
        for port in self.ports {
            let here = SocketAddr::from(([127, 0, 0, 1], port));
            until(
                &format!("the game answers on {port} on {}", at.name),
                || answer(here, "here"),
            )
            .await;
        }
        running
    }
}

/// `svrngs share` of the game's ports while it runs, the second `--with` the first, to the group elm.
async fn lends(ana: &Computer, [first, then]: [u16; 2]) {
    let first = first.to_string();
    let main = [
        "share",
        &first,
        "--udp",
        "--program",
        GAME,
        "--name",
        GAME,
        "--group",
        "elm",
    ];
    let said = ana.svrngs(&main).await;
    assert_eq!(said.code, 0, "Ana lends {GAME}: {said:?}");
    let then = then.to_string();
    let said = ana
        .svrngs(&["share", &then, "--udp", "--program", GAME, "--with", GAME])
        .await;
    assert_eq!(said.code, 0, "Ana lends {then} with {GAME}: {said:?}");
}

/// Bo's Connect on Ana's game, once he lists it: where his game sends to each of `names`, as Play says them.
async fn connects(bo: &Computer, elm: &str, key: &str, names: &[String]) -> Vec<SocketAddr> {
    bo.lend_of(elm, "ana", GAME).await;
    let on = json!({ "on": { "key": key, "name": GAME } });
    let (status, said) = bo.home_page("POST", "/v1/play", Some(on)).await;
    assert_eq!(status, 200, "Bo connects to {GAME}: {said}");
    let mut at = Vec::new();
    for name in names {
        let what = format!("Bo's Play opens {name}");
        let to = until_said(&what, || async {
            let row = played(bo, name).await;
            let to = row["at"].as_str().and_then(|a| a.parse().ok());
            to.ok_or(row.to_string())
        });
        at.push(to.await);
    }
    at
}

/// Bo's Play row for `name`, as his home page reads it.
async fn played(bo: &Computer, name: &str) -> Value {
    let (_, plays) = bo.home_page("GET", "/v1/play", None).await;
    let plays = plays.as_array().cloned().unwrap_or_default();
    plays
        .into_iter()
        .find(|p| p["name"] == name)
        .unwrap_or(Value::Null)
}

/// Each port of the game answers Bo's game at `plays`, through Ana's svrngs: its datagram back after its own port.
async fn carried(plays: &[SocketAddr], ports: [u16; 2], when: &str) {
    for (play, port) in plays.iter().zip(ports) {
        let back = format!("{port}:{when}");
        until_said(&format!("Bo's game hears {port} {when}"), || async {
            let heard = answer(*play, when).await;
            heard
                .clone()
                .filter(|h| *h == back)
                .ok_or(format!("{heard:?}"))
        })
        .await;
    }
}

/// Bo's game sends to `play` until his Play row for `name` says what Ana's computer last told it: `words`.
async fn told(bo: &Computer, play: &SocketAddr, name: &str, words: &str) {
    until_said(&format!("Bo is told of {name}: {words}"), || async {
        answer(*play, "anyone there?").await;
        let row = played(bo, name).await;
        let said = row["said"].as_str().unwrap_or_default();
        said.contains(words).then_some(()).ok_or(row.to_string())
    })
    .await;
}

/// One datagram `said` from a program here to `to`, and what came back within a second; none if nothing did.
async fn answer(to: SocketAddr, said: &str) -> Option<String> {
    let program = UdpSocket::bind("127.0.0.1:0").await.ok()?;
    program.send_to(said.as_bytes(), to).await.ok()?;
    let mut heard = vec![0; 65_535];
    let got = tokio::time::timeout(Duration::from_secs(1), program.recv_from(&mut heard)).await;
    let (n, _) = got.ok()?.ok()?;
    Some(String::from_utf8_lossy(&heard[..n]).into_owned())
}
