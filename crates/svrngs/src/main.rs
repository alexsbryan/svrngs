// SPDX-License-Identifier: AGPL-3.0-or-later
//! `svrngs`, the binary: everything is in the library beside it, so the tests exercise the code this runs.

#![deny(unsafe_code)]

use std::process::ExitCode;

use svrngs::cli;

// zig's musl malloc (Linux release) kept ~20 KiB per lends read and never returned it; mimalloc keeps none
// (svrn-docs rings/demo/runs/leak/2026-10-17/).
#[cfg(target_env = "musl")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let command = match cli::parse(std::env::args()) {
        Ok(c) => c,
        Err(why) => {
            // The whole help after one wrong word buried the error under ~290 lines (svrn-docs first-home-run, B5).
            eprintln!("svrngs: {why}");
            eprintln!("Type `svrngs help` to see every command.");
            // Usage is a refusal, not an abstention: the command ran and
            // said no to what was typed.
            return ExitCode::from(1);
        }
    };
    // `error` by default: a person reads the command's own words (DESIGN §1); RUST_LOG=debug shows every decision. The
    // relay keeps warnings (relay::FILTER).
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new(match &command {
                    cli::Verb::Relay(_) => svrngs::relay::FILTER,
                    _ => "error",
                })
            }),
        )
        .with_writer(std::io::stderr)
        .init();
    let root = match cli::data_dir() {
        Ok(r) => r,
        Err(e) => return refuse(e),
    };
    // A host with no runtime is a precondition absent, not a refusal.
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("svrngs: cannot start on this computer: {e}");
            return ExitCode::from(3);
        }
    };
    let relay = cli::reach(cli::SHIPPED);
    match runtime.block_on(cli::run(command, root, &relay)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => refuse(e),
    }
}

fn refuse(e: cli::Refusal) -> ExitCode {
    match &e {
        // What `check` was asked for, whatever it found: its verdict is the exit code (INTERFACE §15.7 row 14).
        cli::Refusal::Check(report) => print!("{report}"),
        _ => eprintln!("svrngs: {e}"),
    }
    ExitCode::from(e.exit_code())
}
