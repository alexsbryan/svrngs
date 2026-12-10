// adapted from n0-computer/iroh-esp32-examples server-esp32-s3-psram/build.rs@55b1431

use std::io::Read;

fn main() {
    // The key baked in, IROH_SECRET or one made and cached in OUT_DIR, keeps the ticket across reboots; cargo clean drops it.
    println!("cargo:rerun-if-env-changed=IROH_SECRET");
    let secret = std::env::var("IROH_SECRET").unwrap_or_else(|_| {
        let cache =
            std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("iroh_secret.hex");
        if let Ok(existing) = std::fs::read_to_string(&cache) {
            return existing;
        }
        let mut bytes = [0u8; 32];
        std::fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut bytes))
            .expect("generating IROH_SECRET: read /dev/urandom");
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        std::fs::write(&cache, &hex).expect("caching IROH_SECRET");
        hex
    });
    println!("cargo:rustc-env=IROH_SECRET={secret}");

    embuild::espidf::sysenv::output();
}
