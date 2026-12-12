// adapted from n0-computer/iroh-esp32-examples server-esp32-s3-psram/build.rs@55b1431

//! The lamp keeps its key in NVS (src/main.rs, `identity`), so the build bakes no secret in, as upstream's did.
fn main() {
    embuild::espidf::sysenv::output();
}
