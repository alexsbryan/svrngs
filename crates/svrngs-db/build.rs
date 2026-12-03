// SPDX-License-Identifier: AGPL-3.0-or-later
//! cr-sqlite, built from its source for the target and linked into
//! svrngs-db as one object whose only global symbol is the shim SQLite calls
//! as it opens each connection ([`SHIM`]; `shim.c`, `/.cargo/config.toml`), so no Rust in
//! svrngs calls cr-sqlite. Its source is the submodule `vendor/cr-sqlite`,
//! the fork's `svrngs` branch (svrn-docs `rings/current/APP_STATE.md` §8 q8),
//! built as `app-state-diligence/b1-targets.md`, "What B1's `build.rs` must
//! do", has it, for the release's four targets (scripts/build-release.sh),
//! x86_64 Linux's gnu, the gate's (scripts/gate/Containerfile), and x86_64
//! Windows's msvc (issue #6, [`private`]). Any other target stops the
//! build, saying so. The build asks no network: a
//! fresh checkout or worktree runs what [`fetch`] says once.

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The shim's name, the one global the object may define (`shim.c`).
const SHIM: &str = "svrngs_crsqlite";

/// cr-sqlite's source, from this crate's directory.
const SOURCE: &str = "../../vendor/cr-sqlite/core";

/// What a fresh checkout or worktree runs once, so this build needs no
/// network: the submodule, then a fetch of the copy of the bundle's manifest
/// this build writes in OUT_DIR (below), which has a workspace of its own,
/// so it fetches in a worktree inside another checkout too, where the
/// submodule's own manifest is taken for a stray of that checkout's.
fn fetch() -> String {
    let out = std::env::var("OUT_DIR").unwrap_or_default();
    format!(
        "run `git submodule update --init` and build again; if a crate is still missing, run `cargo fetch --manifest-path {out}/bundle_static/Cargo.toml` once"
    )
}

/// Where the programs this build runs come from, said when one doesn't start.
const TOOLS: &str = "git and ld come with Xcode's command line tools on a Mac (xcode-select --install), \
    and git with Linux; rust-lld and rust-objcopy with rustc, as rust-toolchain.toml pins it";

fn main() {
    let env = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("cargo sets {k}"));
    let core = PathBuf::from(env("CARGO_MANIFEST_DIR")).join(SOURCE);
    let (out, target) = (PathBuf::from(env("OUT_DIR")), env("TARGET"));
    println!("cargo::rerun-if-changed=shim.c");
    println!("cargo::rerun-if-changed={SOURCE}");
    let format = match target.as_str() {
        "aarch64-apple-darwin" => Format::MachO("arm64"),
        "x86_64-apple-darwin" => Format::MachO("x86_64"),
        "x86_64-unknown-linux-gnu" | "x86_64-unknown-linux-musl" | "aarch64-unknown-linux-musl" => Format::Elf,
        "x86_64-pc-windows-msvc" => Format::Coff,
        _ => panic!(
            "svrngs-db builds cr-sqlite for the release's targets, x86_64 Linux gnu and Windows msvc, not {target}"
        ),
    };
    // Mach-O's names carry a leading underscore.
    let shim = format!("{}{SHIM}", if matches!(format, Format::MachO(_)) { "_" } else { "" });
    let sha = run(Command::new("git").arg("-C").arg(&core).args(["rev-parse", "HEAD"]));
    // The bundle's manifest, copied with an empty `[workspace]` of its own,
    // its paths to its crates made whole: a checkout's worktree sits inside
    // the checkout's workspace, which cargo else takes it for a stray of.
    let (rs, copied) = (core.join("rs"), out.join("bundle_static"));
    std::fs::create_dir_all(copied.join("src")).expect("OUT_DIR is written");
    for file in ["Cargo.lock", "src/lib.rs"] {
        let to = copied.join(file);
        std::fs::copy(rs.join("bundle_static").join(file), to).expect("the bundle is copied");
    }
    let manifest = std::fs::read_to_string(rs.join("bundle_static/Cargo.toml"));
    let manifest = manifest.expect("the bundle's manifest is read");
    // Forward slashes: a Windows path's backslashes are escapes in TOML.
    let whole = rs.display().to_string().replace('\\', "/");
    let manifest = manifest.replace("path=\"../", &format!("path=\"{whole}/"));
    std::fs::write(copied.join("Cargo.toml"), manifest + "\n[workspace]\n").expect("written");
    // The bundle, by the cargo and rustc running this build, with none of
    // its wrappers or flags, which are this workspace's (a clippy run's).
    let mut bundle = Command::new(env("CARGO"));
    bundle.current_dir(&copied);
    bundle.env("CRSQLITE_COMMIT_SHA", String::from_utf8_lossy(&sha).trim());
    for flag in [
        "RUSTC_WRAPPER",
        "RUSTC_WORKSPACE_WRAPPER",
        "CARGO_ENCODED_RUSTFLAGS",
        "RUSTFLAGS",
    ] {
        bundle.env_remove(flag);
    }
    let features = ["--features", "static,omit_load_extension", "--target", &target];
    bundle.args(["rustc", "--release", "--frozen"]).args(features);
    run(bundle.arg("--target-dir").arg(out.join("rs")));
    let objects = cc::Build::new()
        .files(["crsqlite", "changes-vtab", "ext-data", "version-guard"].map(|f| core.join(format!("src/{f}.c"))))
        .file("shim.c")
        .includes([core.join("src"), core.join("src/sqlite")])
        .define("SQLITE_CORE", None)
        .define("HAVE_GETHOSTUUID", "0")
        .std("c99")
        .opt_level(2)
        .warnings(false)
        .compile_intermediates();
    let all = out.join("crsqlite_all.o");
    let rs = out.join(format!("rs/{target}/release/libcrsql_bundle_static.a"));
    // The lld and objcopy rustc ships beside itself, the same on a Mac
    // cross-building, on Linux and on Windows, so no host's own binutils decide.
    let sysroot = run(Command::new(env("RUSTC")).args(["--print", "sysroot"]));
    let tools = PathBuf::from(String::from_utf8_lossy(&sysroot).trim());
    let tools = tools.join("lib/rustlib").join(env("HOST")).join("bin");
    // Linked whole, the objects the shim is in; and on COFF, the bundle.
    let (linked, bundle) = match format {
        Format::MachO(arch) => {
            let mut ld = Command::new("ld");
            ld.args(["-r", "-arch", arch, "-o"]).arg(&all).args(&objects).arg(rs);
            run(ld.args(["-exported_symbol", &shim]));
            (vec![all], vec![])
        }
        Format::Elf => {
            let mut ld = Command::new(tools.join("rust-lld"));
            run(ld.args(["-flavor", "gnu", "-r", "-o"]).arg(&all).args(&objects).arg(rs));
            let mut objcopy = Command::new(tools.join("rust-objcopy"));
            run(objcopy.arg(format!("--keep-global-symbol={shim}")).arg(&all));
            (vec![all], vec![])
        }
        Format::Coff => {
            let bundle = out.join("crsql_private.lib");
            let rs = out.join(format!("rs/{target}/release/crsql_bundle_static.lib"));
            std::fs::copy(rs, &bundle).expect("the bundle is copied");
            private(&objects, &bundle, &shim, &tools.join("rust-objcopy"));
            println!("cargo::rustc-link-lib=static=crsql_private");
            (objects, vec![bundle])
        }
    };
    // A missed localization links without a word and dies at run, the
    // bundle's allocator and panic handler shared with svrngs's
    // (b1-targets.md, failure 4): so any other global stops the build.
    let all = [linked.as_slice(), &bundle].concat();
    let public: BTreeSet<_> = globals(&all).into_iter().filter(|s| !s.starts_with(PRIVATE)).collect();
    assert_eq!(public, BTreeSet::from([shim]), "one global, the shim");
    // Archived by the target's archiver, which cargo-zigbuild names, as
    // Apple's writes an ELF archive no index (b1-targets.md, failure 3); and
    // linked whole, as nothing in Rust names the shim: only SQLite does.
    // Named by its objects' hash, so rustc's command for svrngs-db changes
    // whenever the object does: sccache keys a crate on that command and
    // hashes a static library only of the plain kind `static`, never one
    // linked whole (sccache 0.15.0, src/compiler/rust.rs:1099-1102), so a
    // fork bump got back the library linked with the engine before it.
    // DefaultHasher::new is the same hash on every run of one toolchain.
    let mut hash = DefaultHasher::new();
    for file in &all {
        std::fs::read(file).expect("the object is read").hash(&mut hash);
    }
    cc::Build::new()
        .objects(&linked)
        .link_lib_modifier("+whole-archive")
        .compile(&format!("crsqlite_svrngs_{:016x}", hash.finish()));
}

/// How a target's objects become ones whose only global is the shim: a
/// Mac's by Apple's linker for its arch, which localizes as it links; ELF's,
/// on any host, linked and localized after; COFF's renamed ([`private`]).
enum Format {
    MachO(&'static str),
    Elf,
    Coff,
}

/// The prefix of every global the C files and the bundle define on COFF but
/// the shim: no name outside them has it.
const PRIVATE: &str = "svrngs_crsql_private_";

/// COFF has no partial link (`ld -r`) to make the C files and the bundle one
/// object to localize, so each global they define but the shim takes
/// [`PRIVATE`] in every one of them alike: their references still meet
/// their own definitions, the bundle's allocator and panic handler among
/// them, and none can meet svrngs's. What they leave undefined, SQLite's API
/// and the C runtime's, keeps its name. crsqlite.c also asks, on _WIN32,
/// that a DLL export its entry (`__declspec(dllexport)`), a linker directive
/// no rename reaches: the C files' directives go, once each is shown to be
/// only that export or a C runtime library the final link names anyway.
fn private(objects: &[PathBuf], bundle: &Path, shim: &str, objcopy: &Path) {
    use object::{Object as _, ObjectSection as _};
    for object in objects {
        let bytes = std::fs::read(object).expect("the object is read");
        let file = object::File::parse(&*bytes).expect("a C file's object parses");
        let said = file
            .section_by_name(".drectve")
            .and_then(|s| s.data().ok())
            .unwrap_or_default();
        let said = String::from_utf8_lossy(said)
            .to_ascii_lowercase()
            .replace('"', "")
            .replace('\0', " ");
        let ours = |d: &&str| d.ends_with("export:sqlite3_crsqlite_init") || d.contains("defaultlib:");
        let other: Vec<&str> = said.split_whitespace().filter(|d| !ours(d)).collect();
        assert!(other.is_empty(), "{} directs {other:?}", object.display());
        run(Command::new(objcopy).arg("--remove-section=.drectve").arg(object));
    }
    let files = [objects, &[bundle.to_owned()]].concat();
    let renames = globals(&files).into_iter().filter(|s| s != shim);
    let renames: String = renames.map(|s| format!("{s} {PRIVATE}{s}\n")).collect();
    assert!(renames.lines().count() > 1, "globals to rename");
    let list = bundle.with_extension("renames");
    std::fs::write(&list, renames).expect("the renames are written");
    let renamed = format!("--redefine-syms={}", list.display());
    for file in &files {
        run(Command::new(objcopy).arg(&renamed).arg(file));
    }
}

/// Every global symbol `files` define, objects or archives of them, as
/// `nm -g -U` lists them, read by the object crate alike for every format
/// and host.
fn globals(files: &[PathBuf]) -> BTreeSet<String> {
    use object::read::archive::ArchiveFile;
    use object::{Object as _, ObjectSymbol as _};
    let mut defined = BTreeSet::new();
    for path in files {
        let bytes = std::fs::read(path).expect("the object is read");
        let members: Vec<&[u8]> = match ArchiveFile::parse(&*bytes) {
            Ok(archive) => archive
                .members()
                .map(|m| m.and_then(|m| m.data(&*bytes)).expect("a member"))
                .collect(),
            Err(_) => vec![&bytes],
        };
        for member in members {
            let file = object::File::parse(member);
            let file = file.unwrap_or_else(|e| panic!("{} holds no object: {e}", path.display()));
            let named = file.symbols().filter(|s| s.is_global() && s.is_definition());
            defined.extend(named.map(|s| s.name().expect("a symbol's name is UTF-8").to_owned()));
        }
    }
    defined
}

/// What `cmd` printed, or the build stopped with what it said, and [`fetch`].
fn run(cmd: &mut Command) -> Vec<u8> {
    let ran = cmd
        .output()
        .unwrap_or_else(|e| panic!("{cmd:?} did not start: {e}. {TOOLS}."));
    let said = String::from_utf8_lossy(&ran.stderr);
    assert!(
        ran.status.success(),
        "{cmd:?} failed: {said}\nIf it lacks its source or a crate, {}.",
        fetch()
    );
    ran.stdout
}
