// adapted from n0-computer/iroh-esp32-examples server-esp32-s3-psram/src/main.rs@55b1431

//! A lamp on an ESP32-S3 with PSRAM: paired once with svrngs, then lent through it from anywhere (README.md).

use core::convert::TryInto;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::gpio::{AnyOutputPin, Gpio0, Input, Level, Output, PinDriver, Pull};
use esp_idf_svc::hal::modem::Modem;
use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::nvs::{EspDefaultNvsPartition, EspNvs, NvsDefault};
use esp_idf_svc::wifi::{BlockingWifi, ClientConfiguration, Configuration, EspWifi};
use iroh::endpoint::Connection;
use iroh::protocol::{AcceptError, ProtocolHandler, Router};
use iroh::{EndpointId, RelayMode, RelayUrl, SecretKey};
use iroh_device::lamp::{self, Board, Code, Lamp, LetIn};
use iroh_device::tls;
use iroh_tickets::endpoint::EndpointTicket;
use log::{error, info, warn};

mod std_dns_resolver;

const WIFI_CONFIG: &str = match option_env!("WIFI_CONFIG") {
    Some(value) => value,
    None => panic!("WIFI_CONFIG is not set. Build with WIFI_CONFIG='SSID:PASSWORD' cargo build"),
};

const fn has_colon(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b':' {
            return true;
        }
        i += 1;
    }
    false
}

// The build stops here, not the board: a firmware built this way would never join.
const _: () = assert!(has_colon(WIFI_CONFIG), "WIFI_CONFIG must be SSID:PASSWORD, with a colon between");

/// The relay the lamp homes on, so it is reached from anywhere; svrngs computers meet at this one unless told otherwise.
const RELAY: &str = match option_env!("RELAY") {
    Some(value) => value,
    None => "https://relay.svrnme.sh",
};

/// The GPIO the LED is on, with a resistor to ground. The DevKitC-1's own RGB LED needs a driver of its own.
const LED_GPIO: &str = match option_env!("LED_GPIO") {
    Some(value) => value,
    None => "2",
};

/// How long the lamp waits for its relay before printing a ticket that holds only its LAN address.
const RELAY_WITHIN: Duration = Duration::from_secs(30);

/// How long a person holds BOOT to clear the paired key; long enough that a brush against it does nothing.
const HOLD_TO_CLEAR: Duration = Duration::from_secs(5);

/// The words a key that is not the paired one is told, so its person knows how to pair again.
const PAIR_AGAIN: &str = "To pair it again, hold its BOOT button for 5 seconds.";

/// Says `words` on serial and stops here. The build has no panic messages (Cargo.toml, for flash), so none panics.
fn stop(words: &str) -> ! {
    loop {
        error!("{words}");
        std::thread::sleep(Duration::from_secs(10));
    }
}

/// A result the lamp cannot go on without: its value, or `stop` with words that say what to do.
trait OrStop<T> {
    fn or_stop(self, words: &str) -> T;
}

impl<T, E: std::fmt::Display> OrStop<T> for Result<T, E> {
    fn or_stop(self, words: &str) -> T {
        self.unwrap_or_else(|e| stop(&format!("{words}: {e}")))
    }
}

fn connect_wifi(
    modem: Modem,
    sys_loop: EspSystemEventLoop,
    nvs: EspDefaultNvsPartition,
) -> (BlockingWifi<EspWifi<'static>>, std::net::Ipv4Addr) {
    let (ssid, password) = WIFI_CONFIG.split_once(':').unwrap_or((WIFI_CONFIG, ""));

    let mut wifi = BlockingWifi::wrap(
        EspWifi::new(modem, sys_loop.clone(), Some(nvs)).or_stop("The WiFi radio did not start"),
        sys_loop,
    )
    .or_stop("The WiFi radio did not start");

    let config = Configuration::Client(ClientConfiguration {
        ssid: ssid.try_into().unwrap_or_else(|_| stop("WIFI_CONFIG's network name is over 32 bytes")),
        password: password.try_into().unwrap_or_else(|_| stop("WIFI_CONFIG's password is over 64 bytes")),
        ..Default::default()
    });

    wifi.set_configuration(&config).or_stop("WIFI_CONFIG was not taken");
    wifi.start().or_stop("The WiFi radio did not start");
    loop {
        info!("Joining WiFi network {ssid}");
        match wifi.connect().and_then(|()| wifi.wait_netif_up()) {
            Ok(()) => break,
            Err(e) => {
                warn!("{ssid} did not let the lamp join ({e}). Check its name and password in WIFI_CONFIG, and that it is 2.4 GHz. Trying again in 10 s.");
                let _ = wifi.disconnect();
                std::thread::sleep(Duration::from_secs(10));
            }
        }
    }
    let ip = wifi.wifi().sta_netif().get_ip_info().or_stop("WiFi joined with no address").ip;
    info!("WiFi joined: {ip}");
    let octets = ip.octets();
    (wifi, std::net::Ipv4Addr::new(octets[0], octets[1], octets[2], octets[3]))
}

fn sync_time_sntp() -> esp_idf_svc::sntp::EspSntp<'static> {
    info!("Starting SNTP time sync...");
    let sntp = esp_idf_svc::sntp::EspSntp::new_default().or_stop("SNTP did not start");
    let mut retries = 0;
    while sntp.get_sync_status() != esp_idf_svc::sntp::SyncStatus::Completed {
        retries += 1;
        if retries > 30 {
            warn!("SNTP sync timed out after 30s: the relay's certificate can't be checked until the clock is set");
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    if sntp.get_sync_status() == esp_idf_svc::sntp::SyncStatus::Completed {
        info!("SNTP synced");
    }
    sntp
}

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    // SAFETY: esp_fill_random writes exactly `len` bytes to `buf`; true random once WiFi's radio is on.
    unsafe { esp_idf_svc::sys::esp_fill_random(bytes.as_mut_ptr().cast(), bytes.len()) };
    bytes
}

/// The lamp's own key, kept in NVS so its ticket outlives a reflash; made on first boot, after WiFi starts its RNG.
fn identity(store: &mut EspNvs<NvsDefault>) -> SecretKey {
    let mut held = [0u8; 32];
    if let Ok(Some(bytes)) = store.get_raw("key", &mut held) {
        if let Ok(bytes) = <[u8; 32]>::try_from(bytes) {
            return SecretKey::from_bytes(&bytes);
        }
    }
    let key = SecretKey::from_bytes(&random());
    store.set_raw("key", &key.to_bytes()).or_stop("The lamp's key could not be kept in NVS");
    info!("A new key, kept in NVS: this lamp's ticket stays the same from now on");
    key
}

/// Who the lamp lets in: the key kept when it paired, else a one-time code, kept until it is used.
fn let_in(store: &mut EspNvs<NvsDefault>) -> LetIn {
    let mut held = [0u8; 32];
    if let Ok(Some(bytes)) = store.get_raw("paired", &mut held) {
        if let Some(key) = <[u8; 32]>::try_from(bytes).ok().and_then(|b| EndpointId::from_bytes(&b).ok()) {
            return LetIn::One(key);
        }
    }
    let mut kept = [0u8; 32];
    if let Some(code) = store.get_str("code", &mut kept).ok().flatten().and_then(Code::parse) {
        return LetIn::Unpaired(code);
    }
    let code = Code::from_random(random());
    store.set_str("code", code.as_str()).or_stop("The pairing code could not be kept in NVS");
    LetIn::Unpaired(code)
}

/// What the lamp tells the board's thread.
enum Told {
    Light(bool),
    Paired(EndpointId),
}

/// The board's one owner of the LED, the BOOT button and NVS: it lights, keeps the paired key, and clears it on a hold.
fn board(
    told: Receiver<Told>,
    mut led: PinDriver<'static, AnyOutputPin, Output>,
    boot: PinDriver<'static, Gpio0, Input>,
    mut store: EspNvs<NvsDefault>,
) {
    let mut held_since: Option<Instant> = None;
    loop {
        match told.recv_timeout(Duration::from_millis(100)) {
            Ok(Told::Light(on)) => match led.set_level(if on { Level::High } else { Level::Low }) {
                Ok(()) => info!("LED on GPIO {LED_GPIO} is now {}", if on { "on" } else { "off" }),
                Err(e) => warn!("LED on GPIO {LED_GPIO} could not be set: {e}"),
            },
            Ok(Told::Paired(key)) => {
                let kept = store.set_raw("paired", key.as_bytes()).and_then(|_| store.remove("code"));
                match kept {
                    Ok(_) => info!("Paired with {key}, kept in NVS: the code is spent"),
                    Err(e) => warn!("Paired with {key}, but NVS did not keep it ({e}): after a restart, pair again"),
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        // BOOT reads low while pressed. A press at power-on starts the bootloader instead, so it is read only here.
        held_since = if boot.is_low() { held_since.or(Some(Instant::now())) } else { None };
        if held_since.is_some_and(|since| since.elapsed() >= HOLD_TO_CLEAR) {
            let cleared = store.remove("paired").and_then(|_| store.remove("code"));
            match cleared {
                Ok(_) => info!("BOOT held {}s: the paired key is cleared. Restarting with a new pairing code.", HOLD_TO_CLEAR.as_secs()),
                Err(e) => stop(&format!("BOOT held, but NVS did not clear the paired key: {e}")),
            }
            esp_idf_svc::hal::reset::restart();
        }
    }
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

fn main() {
    // Once, or esp-idf-sys's runtime patches may not link: https://github.com/esp-rs/esp-idf-template/issues/71
    esp_idf_svc::sys::link_patches();

    // Bind the log crate to the ESP Logging facilities
    esp_idf_svc::log::EspLogger::initialize_default();

    // Register eventfd VFS — needed by mio's poll implementation which powers tokio I/O
    let eventfd_config = esp_idf_svc::sys::esp_vfs_eventfd_config_t {
        max_fds: 5,
        ..Default::default()
    };
    // SAFETY: the config lives across the call, which copies it; called once, before tokio starts.
    unsafe { esp_idf_svc::sys::esp_vfs_eventfd_register(&eventfd_config) };

    // A bad RELAY or LED_GPIO stops here, before WiFi, with the words to fix it.
    let relay: RelayUrl = RELAY.parse().unwrap_or_else(|_| {
        stop(&format!("RELAY is \"{RELAY}\", which is no URL: leave it unset for https://relay.svrnme.sh"))
    });
    let led_gpio: i32 = match LED_GPIO.parse() {
        Ok(0) => stop("LED_GPIO is 0, the BOOT button's pin: put the LED on another GPIO"),
        Ok(pin) => pin,
        Err(_) => stop(&format!("LED_GPIO is \"{LED_GPIO}\", which is no GPIO number")),
    };

    let provider = Arc::new(tls::provider());

    let peripherals = Peripherals::take().or_stop("The board's peripherals were taken twice");
    let sys_loop = EspSystemEventLoop::take().or_stop("The event loop was taken twice");
    let nvs = EspDefaultNvsPartition::take().or_stop("NVS did not open; erasing the flash clears it");

    // SAFETY: LED_GPIO names one pin, not BOOT's (checked above), and nothing else in this firmware drives it.
    let led = PinDriver::output(unsafe { AnyOutputPin::new(led_gpio) }).or_stop("LED_GPIO is no output pin");
    let mut boot = PinDriver::input(peripherals.pins.gpio0).or_stop("The BOOT button's pin did not open");
    boot.set_pull(Pull::Up).or_stop("The BOOT button's pin did not open");

    let (_wifi, wifi_ip) = connect_wifi(peripherals.modem, sys_loop, nvs.clone());
    let mut store = EspNvs::new(nvs, "lamp", true).or_stop("NVS did not open the lamp's namespace");
    let secret = identity(&mut store);
    let let_in = let_in(&mut store);

    let (tell, told): (Sender<Told>, Receiver<Told>) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .stack_size(8192)
        .spawn(move || board(told, led, boot, store))
        .or_stop("The board's thread did not start");

    // The relay's certificate is checked against the clock: set it first. Kept alive so it keeps the clock set.
    let _sntp = sync_time_sntp();

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(1)
        .thread_stack_size(4096)
        .build()
        .or_stop("The tokio runtime did not start");

    rt.block_on(async {
        let dns_resolver = iroh::dns::DnsResolver::custom(std_dns_resolver::StdDnsResolver);

        // No address lookup: the ticket carries the relay and the LAN address, as svrngs dials it.
        let builder = iroh::Endpoint::builder(iroh::endpoint::presets::Empty)
            .secret_key(secret)
            .crypto_provider(provider)
            .ca_tls_config(tls::relay_tls())
            .dns_resolver(dns_resolver)
            .relay_mode(RelayMode::custom([relay.clone()]))
            // No HTTPS probes or captive-portal check: each is a TLS connection more, and the lamp needs neither.
            .net_report_config({
                let mut c = iroh::NetReportConfig::default();
                c.https_probes = false;
                c.captive_portal_check = false;
                c
            });

        let endpoint = builder.bind().await.or_stop("The lamp's endpoint did not start");
        let port = endpoint.bound_sockets().first().map_or(0, |s| s.port());

        info!("Homing on {relay}; waiting up to {}s", RELAY_WITHIN.as_secs());
        if tokio::time::timeout(RELAY_WITHIN, endpoint.online()).await.is_err() {
            warn!(
                "{relay} did not answer within {}s. Check that the lamp's WiFi reaches the internet, and that the relay's \
                 certificate is ECDSA from a root browsers trust, as Let's Encrypt's are; this lamp checks no RSA. Until then \
                 this ticket reaches the lamp from its own network only.",
                RELAY_WITHIN.as_secs()
            );
        }

        // One ticket: the relay, once homed, and the LAN address, so a computer near it goes direct.
        let mut addr = endpoint.addr();
        addr.addrs.insert(iroh::TransportAddr::Ip(std::net::SocketAddr::new(wifi_ip.into(), port)));
        let ticket = EndpointTicket::new(addr);
        let alpn = String::from_utf8_lossy(lamp::ALPN).into_owned();
        let said = match &let_in {
            LetIn::Unpaired(code) => format!("share: svrngs share {ticket} --alpn {alpn} --pair {}", code.as_str()),
            LetIn::One(key) => format!("paired with: {key}"),
        };

        let (light, keep) = (tell.clone(), tell);
        let board = Board {
            light: Box::new(move |on| {
                let _ = light.send(Told::Light(on));
            }),
            keep: Box::new(move |key| {
                let _ = keep.send(Told::Paired(key));
            }),
            say: Box::new(|line| info!("{line}")),
            pair_again: PAIR_AGAIN,
            clock: Instant::now,
        };
        let _router = Router::builder(endpoint)
            .accept(lamp::ALPN, Lamped(Arc::new(Lamp::new(let_in, board))))
            .spawn();

        // The lines to copy, each at the start of its own line, so `grep '^share: '` finds it.
        println!("ticket: {ticket}");
        println!("{said}");

        loop {
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
    });
}
