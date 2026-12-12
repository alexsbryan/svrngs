//! `iroh-lamp [--data <dir>] [--relay <url>] [--led <name>]`: the device contract's lamp on any Linux computer (README.md).
#![deny(unsafe_code)]

use iroh::endpoint::{Connection, presets};
use iroh::protocol::{AcceptError, ProtocolHandler, Router};
use iroh::{Endpoint, EndpointId, RelayMode, SecretKey};
use iroh_device::lamp::{self, Board, Code, Lamp, LetIn};
use iroh_tickets::endpoint::EndpointTicket;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const USAGE: &str = "usage: iroh-lamp [--data <dir>] [--relay <url>] [--led <name in /sys/class/leds>]";

#[tokio::main]
async fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return Err(USAGE.into());
    }
    let home = std::env::var("XDG_STATE_HOME").map(PathBuf::from);
    let home = home.or_else(|_| std::env::var("HOME").map(|h| Path::new(&h).join(".local/state")));
    let data = flag("--data")
        .map(PathBuf::from)
        .or_else(|| home.ok().map(|h| h.join("iroh-lamp")));
    let data = data.ok_or("No HOME to keep the lamp's key in: give --data <dir>")?;
    std::fs::create_dir_all(&data).map_err(|e| format!("{} can't be made: {e}", data.display()))?;
    let relay = flag("--relay").unwrap_or("https://relay.svrnme.sh".into());
    let relay = relay.parse().map_err(|e| format!("{relay} is no relay address: {e}"))?;
    let led = flag("--led").map(|name| Path::new("/sys/class/leds").join(name).join("brightness"));
    let key = SecretKey::from_bytes(&kept(&data.join("key"), random)?);
    let let_in = match std::fs::read_to_string(data.join("paired")) {
        Ok(key) => LetIn::One(
            key.trim()
                .parse()
                .map_err(|_| format!("{} holds no key: remove it", data.join("paired").display()))?,
        ),
        Err(_) => LetIn::Unpaired(Code::from_random(kept(&data.join("code"), random)?)),
    };
    let endpoint = Endpoint::builder(presets::Minimal)
        .secret_key(key)
        .relay_mode(RelayMode::custom([relay]))
        .alpns(vec![lamp::ALPN.to_vec()]);
    let endpoint = endpoint
        .bind()
        .await
        .map_err(|e| format!("iroh would not start: {e}"))?;
    if tokio::time::timeout(Duration::from_secs(30), endpoint.online())
        .await
        .is_err()
    {
        eprintln!(
            "The relay did not answer within 30s: this ticket reaches the lamp from its own network only, for now."
        );
    }
    let ticket = EndpointTicket::new(endpoint.addr());
    println!("ticket: {ticket}");
    match &let_in {
        LetIn::Unpaired(code) => println!(
            "share: svrngs share {ticket} --alpn demo/lamp/0 --pair {}",
            code.as_str()
        ),
        LetIn::One(key) => println!("paired with: {key}"),
    }
    let (paired, code) = (data.join("paired"), data.join("code"));
    let board = Board {
        light: Box::new(move |on| light(led.as_deref(), on)),
        keep: Box::new(move |key: EndpointId| match std::fs::write(&paired, key.to_string()) {
            Ok(()) => println!(
                "paired with: {key}{}",
                if std::fs::remove_file(&code).is_ok() {
                    ""
                } else {
                    " (its code file stays)"
                }
            ),
            Err(e) => eprintln!(
                "Paired with {key}, but {} could not keep it ({e}): pair again after a restart",
                paired.display()
            ),
        }),
        say: Box::new(|line| eprintln!("{line}")),
        pair_again: "To pair it again, remove the file paired in its data folder and restart it.",
        clock,
    };
    let _router = Router::builder(endpoint)
        .accept(lamp::ALPN, Lamped(Arc::new(Lamp::new(let_in, board))))
        .spawn();
    tokio::signal::ctrl_c()
        .await
        .map_err(|e| format!("Ctrl-C can't be heard: {e}"))
}

/// The LED at `led` (a name in /sys/class/leds) set, else the state printed, so the lamp runs on any Linux computer.
fn light(led: Option<&Path>, on: bool) {
    let Some(led) = led else {
        return println!("The lamp is {}.", if on { "on" } else { "off" });
    };
    if let Err(e) = std::fs::write(led, if on { "1" } else { "0" }) {
        eprintln!(
            "{} could not be set ({e}): run as a user who may write it, or without --led",
            led.display()
        );
    }
}

/// The bytes kept in `path`, readable by this account alone; made by `make` the first time.
fn kept<const N: usize>(path: &Path, make: fn() -> [u8; N]) -> Result<[u8; N], String> {
    if let Ok(bytes) = std::fs::read(path) {
        return bytes
            .try_into()
            .map_err(|_| format!("{} is damaged: remove it to make a new one", path.display()));
    }
    let bytes = make();
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path);
    let file = file
        .as_mut()
        .map_err(|e| format!("{} can't be written: {e}", path.display()))?;
    file.write_all(&bytes)
        .map_err(|e| format!("{} can't be written: {e}", path.display()))?;
    Ok(bytes)
}

#[expect(clippy::disallowed_methods, reason = "main is the adapter that draws randomness")]
fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("the system's randomness");
    bytes
}

#[expect(clippy::disallowed_methods, reason = "main is the adapter that reads the clock")]
fn clock() -> Instant {
    Instant::now()
}

/// The router's hand-off to the lamp, which decides who is let in.
struct Lamped(Arc<Lamp>);

impl std::fmt::Debug for Lamped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Lamped")
    }
}

impl ProtocolHandler for Lamped {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        self.0.serve(connection).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_key_is_made_once_readable_by_its_account_alone_and_read_back() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("key");
        let made: [u8; 32] = kept(&at, || [7; 32]).unwrap();
        assert_eq!(kept(&at, || [9; 32]).unwrap(), made);
        assert_eq!(std::fs::metadata(&at).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::write(&at, b"short").unwrap();
        assert!(kept::<32>(&at, || [9; 32]).unwrap_err().contains("is damaged"));
    }

    #[test]
    fn the_led_is_written_one_or_zero_and_none_prints() {
        let dir = tempfile::tempdir().unwrap();
        let led = dir.path().join("brightness");
        light(Some(&led), true);
        assert_eq!(std::fs::read_to_string(&led).unwrap(), "1");
        light(Some(&led), false);
        assert_eq!(std::fs::read_to_string(&led).unwrap(), "0");
        light(None, true);
    }
}
