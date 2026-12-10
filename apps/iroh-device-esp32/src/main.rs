// adapted from n0-computer/iroh-esp32-examples server-esp32-s3-psram/src/main.rs@55b1431

//! A lamp on an ESP32-S3 with PSRAM: HTTP on its own ALPN, one key let in, its ticket on serial (README.md).

use core::convert::TryInto;
use std::sync::Arc;

use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::gpio::{AnyOutputPin, Level, Output, PinDriver};
use esp_idf_svc::hal::modem::Modem;
use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::nvs::{EspDefaultNvsPartition, EspNvs};
use esp_idf_svc::wifi::{BlockingWifi, ClientConfiguration, Configuration, EspWifi};
use iroh::endpoint::Connection;
use iroh::protocol::{AcceptError, ProtocolHandler, Router};
use iroh::tls::CaTlsConfig;
use iroh::{EndpointId, RelayMode, RelayUrl, SecretKey};
use iroh_tickets::endpoint::EndpointTicket;
use log::{info, warn};

mod insecure_verifier;
mod quic_crypto_provider;
mod std_dns_resolver;

use iroh_device::lamp::{self, Lamp, LetIn};

const WIFI_CONFIG: &str = match option_env!("WIFI_CONFIG") {
    Some(value) => value,
    None => panic!("WIFI_CONFIG is not set. Build with WIFI_CONFIG='SSID:PASSWORD' cargo build"),
};

/// The relay the lamp homes on, so it is reached from anywhere; svrngs computers meet at this one unless told otherwise.
const RELAY: &str = match option_env!("RELAY") {
    Some(value) => value,
    None => "https://relay.svrnme.sh",
};

/// The key to let in: the one `svrngs share` prints, `anyone`, or unset for nobody yet.
const LET_IN: Option<&str> = option_env!("LET_IN");

/// The GPIO the LED is on, with a resistor to ground. The DevKitC-1's own RGB LED needs a driver of its own.
const LED_GPIO: &str = match option_env!("LED_GPIO") {
    Some(value) => value,
    None => "2",
};

/// How long the lamp waits for its relay before printing a ticket that holds only its LAN address.
const RELAY_WITHIN: std::time::Duration = std::time::Duration::from_secs(30);

fn connect_wifi(
    modem: Modem,
    sys_loop: EspSystemEventLoop,
    nvs: EspDefaultNvsPartition,
) -> (BlockingWifi<EspWifi<'static>>, std::net::Ipv4Addr) {
    let (ssid, password) = WIFI_CONFIG
        .split_once(':')
        .expect("WIFI_CONFIG must be in the format SSID:PASSWORD");

    info!("Connecting to WiFi network: {ssid}");

    let mut wifi = BlockingWifi::wrap(
        EspWifi::new(modem, sys_loop.clone(), Some(nvs)).expect("Failed to create EspWifi"),
        sys_loop,
    )
    .expect("Failed to create BlockingWifi");

    let config = Configuration::Client(ClientConfiguration {
        ssid: ssid.try_into().expect("SSID too long"),
        password: password.try_into().expect("Password too long"),
        ..Default::default()
    });

    wifi.set_configuration(&config)
        .expect("Failed to set WiFi configuration");
    wifi.start().expect("Failed to start WiFi");
    info!("WiFi started");

    wifi.connect().expect("Failed to connect to WiFi");
    info!("WiFi connected");

    wifi.wait_netif_up().expect("Failed to wait for netif up");
    let ip_info = wifi
        .wifi()
        .sta_netif()
        .get_ip_info()
        .expect("Failed to get IP info");
    info!("WiFi DHCP info: {ip_info:?}");

    let ip = ip_info.ip;
    (
        wifi,
        std::net::Ipv4Addr::new(
            ip.octets()[0],
            ip.octets()[1],
            ip.octets()[2],
            ip.octets()[3],
        ),
    )
}

fn sync_time_sntp() -> esp_idf_svc::sntp::EspSntp<'static> {
    info!("Starting SNTP time sync...");
    let sntp = esp_idf_svc::sntp::EspSntp::new_default().expect("Failed to start SNTP");
    let mut retries = 0;
    while sntp.get_sync_status() != esp_idf_svc::sntp::SyncStatus::Completed {
        retries += 1;
        if retries > 30 {
            warn!("SNTP sync timed out after 30s, continuing anyway");
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    if sntp.get_sync_status() == esp_idf_svc::sntp::SyncStatus::Completed {
        info!("SNTP synced");
    }
    sntp
}

/// The lamp's key, kept in NVS so its ticket outlives a reflash; made on first boot, after WiFi starts its RNG.
fn identity(nvs: EspDefaultNvsPartition) -> SecretKey {
    let mut store = EspNvs::new(nvs, "lamp", true).expect("Failed to open NVS namespace lamp");
    let mut held = [0u8; 32];
    if let Ok(Some(bytes)) = store.get_raw("key", &mut held) {
        if let Ok(bytes) = <[u8; 32]>::try_from(bytes) {
            info!("Kept key read from NVS");
            return SecretKey::from_bytes(&bytes);
        }
    }
    let key = SecretKey::generate();
    store
        .set_raw("key", &key.to_bytes())
        .expect("Failed to keep the key in NVS");
    info!("New key made and kept in NVS: this lamp's ticket stays the same from now on");
    key
}

/// The router's hand-off to the lamp, which decides who is let in.
#[derive(Clone)]
struct Lamped(Arc<Lamp>);

impl std::fmt::Debug for Lamped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Lamped({:?})", self.0.let_in)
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
    unsafe { esp_idf_svc::sys::esp_vfs_eventfd_register(&eventfd_config) };

    // A bad LET_IN or RELAY stops here, before WiFi, with the words to fix it.
    let let_in: LetIn<EndpointId> = LetIn::parse(LET_IN).unwrap_or_else(|why| panic!("{why}"));
    let relay: RelayUrl = RELAY
        .parse()
        .unwrap_or_else(|_| panic!("RELAY is \"{RELAY}\", which is no URL: leave it unset for https://relay.svrnme.sh"));
    let led_gpio: i32 = LED_GPIO
        .parse()
        .unwrap_or_else(|_| panic!("LED_GPIO is \"{LED_GPIO}\", which is no GPIO number"));

    // Pure-Rust crypto provider with minimal QUIC support
    let provider = std::sync::Arc::new(quic_crypto_provider::provider());

    let peripherals = Peripherals::take().expect("Failed to take peripherals");
    let sys_loop = EspSystemEventLoop::take().expect("Failed to take event loop");
    let nvs = EspDefaultNvsPartition::take().expect("Failed to take NVS partition");

    // SAFETY: LED_GPIO names one pin, and nothing else in this firmware drives it.
    let mut led: PinDriver<'static, AnyOutputPin, Output> =
        PinDriver::output(unsafe { AnyOutputPin::new(led_gpio) }).expect("Failed to drive LED_GPIO");
    // The LED has one owner, this thread; the lamp sends it each level.
    let (light, levels) = std::sync::mpsc::channel::<bool>();
    std::thread::Builder::new()
        .stack_size(8192)
        .spawn(move || {
            for on in levels {
                let level = if on { Level::High } else { Level::Low };
                match led.set_level(level) {
                    Ok(()) => info!("LED on GPIO {led_gpio} is now {}", if on { "on" } else { "off" }),
                    Err(e) => warn!("LED on GPIO {led_gpio} could not be set: {e}"),
                }
            }
        })
        .expect("Failed to start the LED's thread");

    let (_wifi, wifi_ip) = connect_wifi(peripherals.modem, sys_loop, nvs.clone());
    let secret = identity(nvs);

    // Sync system clock via SNTP — needed for TLS certificate validation
    // Keep _sntp alive so the periodic re-sync continues
    let _sntp = sync_time_sntp();

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(1)
        .thread_stack_size(4096)
        .build()
        .expect("Failed to create tokio runtime");

    rt.block_on(async {
        let dns_resolver = iroh::dns::DnsResolver::custom(std_dns_resolver::StdDnsResolver);

        // No address lookup: the ticket carries the relay and the LAN address, as svrngs dials it.
        let builder = iroh::Endpoint::builder(iroh::endpoint::presets::Empty)
            .secret_key(secret)
            .crypto_provider(provider)
            .ca_tls_config(CaTlsConfig::custom_server_cert_verifier(
                insecure_verifier::skip_verify(),
            ))
            .dns_resolver(dns_resolver)
            .relay_mode(RelayMode::custom([relay.clone()]))
            // No HTTPS probes or captive-portal check: the minimal crypto provider can't verify their certs. QAD (UDP) still runs.
            .net_report_config({
                let mut c = iroh::NetReportConfig::default();
                c.https_probes = false;
                c.captive_portal_check = false;
                c
            });

        let endpoint = builder.bind().await.expect("unable to bind endpoint");
        let endpoint_id = endpoint.id();
        let port = endpoint
            .bound_sockets()
            .first()
            .map(|s| s.port())
            .expect("no bound socket");

        info!("Homing on {relay}; waiting up to {}s", RELAY_WITHIN.as_secs());
        if tokio::time::timeout(RELAY_WITHIN, endpoint.online()).await.is_err() {
            warn!("{relay} did not answer within {}s: this ticket reaches the lamp from its own network only", RELAY_WITHIN.as_secs());
        }

        // One ticket: the relay, once homed, and the LAN address, so a computer near it goes direct.
        let mut addr = endpoint.addr();
        addr.addrs.insert(iroh::TransportAddr::Ip(std::net::SocketAddr::new(
            wifi_ip.into(),
            port,
        )));
        let ticket = EndpointTicket::new(addr);

        let lamp = Lamp::new(
            let_in,
            move |on| {
                if light.send(on).is_err() {
                    warn!("the LED's thread has stopped: the lamp's state changed, its LED did not");
                }
            },
            |line| info!("{line}"),
        );
        let lets_in = match &lamp.let_in {
            LetIn::Nobody => "nobody yet: build again with LET_IN=<the key svrngs share prints>".to_string(),
            LetIn::One(key) => format!("one key, {key}"),
            LetIn::Anyone => "ANYONE who has this ticket".to_string(),
        };
        let _router = Router::builder(endpoint)
            .accept(lamp::ALPN, Lamped(Arc::new(lamp)))
            .spawn();

        info!("Endpoint {endpoint_id} on {wifi_ip}:{port}");
        // The one line to copy, at the start of its own line so `grep '^ticket: '` finds it.
        println!("ticket: {ticket}");
        println!("alpn: {}", String::from_utf8_lossy(lamp::ALPN));
        println!("lets in: {lets_in}");

        // Keep the router running indefinitely
        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(3600)).await;
        }
    });
}
