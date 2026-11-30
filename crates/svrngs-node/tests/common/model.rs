//! Where a test that needs a real model finds llama-server and the model:
//! the one home `scene borrow` (crates/svrngs/tests/scenes/borrow.rs),
//! `door borrow::chat` and `door club::model` read, each including this
//! file by `#[path]`. It names no path on anyone's computer: llama-server
//! is the one `SVRNGS_LLAMA_SERVER` names, or the first on `PATH`; the
//! model is the `.gguf` `SVRNGS_CLUB_MODEL` names. The gate image sets
//! both, pinned (scripts/gate/Containerfile), so there the tests are whole.

use std::path::PathBuf;

/// llama-server and the model to run under it.
pub struct Model {
    pub server: PathBuf,
    pub gguf: PathBuf,
}

/// Both, or what is missing and how to get it: the test's never-ran.
pub fn here() -> Result<Model, String> {
    let server = match std::env::var_os("SVRNGS_LLAMA_SERVER") {
        Some(named) => Some(PathBuf::from(named)).filter(|p| p.is_file()),
        None => std::env::var_os("PATH").and_then(|path| {
            std::env::split_paths(&path)
                .map(|dir| dir.join("llama-server"))
                .find(|p| p.is_file())
        }),
    };
    let gguf = std::env::var_os("SVRNGS_CLUB_MODEL")
        .map(PathBuf::from)
        .filter(|p| p.is_file());
    let mut missing = Vec::new();
    if server.is_none() {
        missing.push(match std::env::var_os("SVRNGS_LLAMA_SERVER") {
            Some(named) => format!(
                "no llama-server at {} (SVRNGS_LLAMA_SERVER)",
                PathBuf::from(named).display()
            ),
            None => "no llama-server on PATH".to_string(),
        });
    }
    if gguf.is_none() {
        missing.push(match std::env::var_os("SVRNGS_CLUB_MODEL") {
            Some(named) => format!(
                "no model at {} (SVRNGS_CLUB_MODEL)",
                PathBuf::from(named).display()
            ),
            None => "SVRNGS_CLUB_MODEL names no model".to_string(),
        });
    }
    match (server, gguf) {
        (Some(server), Some(gguf)) => Ok(Model { server, gguf }),
        _ => Err(format!(
            "{}: the gate image has both (scripts/gate/README.md); elsewhere, put llama.cpp's llama-server on PATH and set SVRNGS_CLUB_MODEL to Qwen2.5-0.5B-Instruct Q4_K_M's .gguf",
            missing.join(", ")
        )),
    }
}
