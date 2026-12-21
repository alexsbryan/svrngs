//! The home page's update (PLAN §1; DESIGN §7): a signed `SHA256SUMS` decides the release; only a matching regular file
//! replaces the binary.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::HashMap;
use std::path::Path;

use ring::signature::Ed25519KeyPair;
use sha2::{Digest, Sha256};
use svrngs_node::invite::ORIGIN_FILE;
use svrngs_node::update::signed::{verify, Refusal, RELEASE_KEYS};
#[path = "common/signing.rs"]
mod signing;
use signing::{framed, point, test_key, Packet};
use svrngs_node::update::{
    apply_at, check_by, fetch, packaged as packaged_words, Check, Get, Outcome, UpdateError, BUILT,
    PROGRAM, RELEASE_FILE,
};

/// The tarball’s name, as `install.sh` and `scripts/build-release.sh`
/// spell it for this computer.
fn tarball_name() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    format!("svrngs-{os}-{}.tar.gz", std::env::consts::ARCH)
}

/// `bytes` in a tarball named `name`, as the release’s is: svrngs, as
/// this computer's release names it (`PROGRAM`).
fn tarball(dir: &Path, name: &str, bytes: &[u8]) -> Vec<u8> {
    let src = tempfile::tempdir().unwrap();
    std::fs::write(src.path().join(PROGRAM), bytes).unwrap();
    let at = dir.join(name);
    let made = std::process::Command::new("tar")
        .arg("-czf")
        .arg(&at)
        .arg("-C")
        .arg(src.path())
        .arg(PROGRAM)
        .status()
        .unwrap();
    assert!(made.success());
    std::fs::read(at).unwrap()
}

/// A tarball whose `svrngs` is a symlink, never a file this computer runs.
#[cfg(unix)]
fn symlink_tarball(dir: &Path, name: &str) -> Vec<u8> {
    let src = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink("/etc/passwd", src.path().join("svrngs")).unwrap();
    let at = dir.join(name);
    let made = std::process::Command::new("tar")
        .arg("-czf")
        .arg(&at)
        .arg("-C")
        .arg(src.path())
        .arg("svrngs")
        .status()
        .unwrap();
    assert!(made.success());
    std::fs::read(at).unwrap()
}

/// `SHA256SUMS`’s line for `name`, as the release writes it.
fn sums(name: &str, tarball: &[u8]) -> Vec<u8> {
    format!("{}  {name}\n", hex::encode(Sha256::digest(tarball))).into_bytes()
}

fn exe(dir: &Path) -> std::path::PathBuf {
    dir.join(PROGRAM)
}

/// The tests' default release signing time: after this build's commit, so no release falls under the build's floor as
/// commits pass a fixed time.
const SIGNED_AT: u32 = BUILT + 1_000;

/// The key the tests' pages sign their releases with, never the release
/// key, and the keys their updates are held to: that one alone.
fn page_key() -> Ed25519KeyPair {
    test_key(9)
}

fn keys() -> [[u8; 32]; 1] {
    [point(&page_key())]
}

/// A page's `SHA256SUMS`, `sums`, and its signature by [`page_key`] made at
/// `created`.
fn signed_page(sums: Vec<u8>, created: u32) -> HashMap<String, Vec<u8>> {
    let sig = Packet::at(created).sign(&sums, &page_key());
    HashMap::from([
        ("get/SHA256SUMS".to_string(), sums),
        ("get/SHA256SUMS.sig".to_string(), sig),
    ])
}

/// A page's release of `tarball` as `name`: its sums, their signature made
/// at `created`, and the tarball.
fn release(name: &str, tarball: Vec<u8>, created: u32) -> HashMap<String, Vec<u8>> {
    let mut files = signed_page(sums(name, &tarball), created);
    files.insert(format!("get/{name}"), tarball);
    files
}

#[tokio::test]
async fn an_update_already_running_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let held = std::fs::File::create(dir.path().join("update.lock")).unwrap();
    held.try_lock().unwrap();
    std::fs::write(exe(dir.path()), b"the old svrngs").unwrap();

    assert!(matches!(
        apply_at(dir.path(), &exe(dir.path()), fetch, &keys()).await,
        Err(UpdateError::Busy)
    ));
}

/// The page this computer was installed from, kept as `install.sh` keeps
/// it, at an address no test asks.
const PAGE: &str = "http://page.invalid/";

/// A page with no socket under it: `files` at their paths under [`PAGE`],
/// any other answered as [`fetch`] answers a page with no such file.
fn page(files: &HashMap<String, Vec<u8>>) -> impl Get + '_ {
    async move |url: &str, _max: usize| {
        let path = url.strip_prefix(PAGE).unwrap_or(url);
        let file = files.get(path).cloned();
        file.ok_or(UpdateError::Missing)
    }
}

/// `dir`'s computer, installed from [`PAGE`], running `the old svrngs`.
fn installed(dir: &Path) {
    std::fs::write(dir.join(ORIGIN_FILE), PAGE).unwrap();
    std::fs::write(exe(dir), b"the old svrngs").unwrap();
}

/// **A page's release is checked and its verified bytes replace the binary, with no socket** (update.rs `check_by`,
/// `apply_at`): then Current.
#[tokio::test]
async fn a_page_s_release_replaces_the_binary_read_with_no_socket() {
    let dir = tempfile::tempdir().unwrap();
    let name = tarball_name();
    let tarball = tarball(dir.path(), &name, b"the new svrngs");
    let files = release(&name, tarball.clone(), SIGNED_AT);
    installed(dir.path());

    assert_eq!(
        check_by(dir.path(), page(&files), &keys()).await.unwrap(),
        Check::Available
    );
    let applied = apply_at(dir.path(), &exe(dir.path()), page(&files), &keys()).await;
    assert_eq!(applied.unwrap(), Outcome::Updated);
    assert_eq!(std::fs::read(exe(dir.path())).unwrap(), b"the new svrngs");
    assert_eq!(
        std::fs::read_to_string(dir.path().join(RELEASE_FILE)).unwrap(),
        format!("{}\n{SIGNED_AT}\n", hex::encode(Sha256::digest(&tarball)))
    );
    assert_eq!(
        check_by(dir.path(), page(&files), &keys()).await.unwrap(),
        Check::Current
    );
}

/// **A tarball that is not the page's is refused, with no socket**: sum one digit off; Mismatch, the binary stays, no
/// release file.
#[tokio::test]
async fn a_tarball_not_the_page_s_is_refused_read_with_no_socket() {
    let dir = tempfile::tempdir().unwrap();
    let name = tarball_name();
    let tarball = tarball(dir.path(), &name, b"the new svrngs");
    let mut sums = sums(&name, &tarball);
    sums[0] = if sums[0] == b'0' { b'1' } else { b'0' };
    let mut files = signed_page(sums, SIGNED_AT);
    files.insert(format!("get/{name}"), tarball);
    installed(dir.path());

    let applied = apply_at(dir.path(), &exe(dir.path()), page(&files), &keys()).await;
    assert!(matches!(applied, Err(UpdateError::Mismatch)), "{applied:?}");
    assert_eq!(std::fs::read(exe(dir.path())).unwrap(), b"the old svrngs");
    assert!(!dir.path().join(RELEASE_FILE).exists());
}

/// **A tarball whose svrngs is a symlink is refused, with no socket** (update.rs `apply_at`): Refused, the binary
/// stays.
#[cfg(unix)]
#[tokio::test]
async fn a_tarball_whose_svrngs_is_a_symlink_is_refused_read_with_no_socket() {
    let dir = tempfile::tempdir().unwrap();
    let name = tarball_name();
    let tarball = symlink_tarball(dir.path(), &name);
    let files = release(&name, tarball, SIGNED_AT);
    installed(dir.path());

    let applied = apply_at(dir.path(), &exe(dir.path()), page(&files), &keys()).await;
    assert!(
        matches!(applied, Err(UpdateError::Refused(_))),
        "{applied:?}"
    );
    assert_eq!(std::fs::read(exe(dir.path())).unwrap(), b"the old svrngs");
}

/// **A page with no line for this computer is not judged current, with no socket**: NotListed (update.rs `wanted`).
#[tokio::test]
async fn a_page_with_no_line_for_this_computer_is_not_current_read_with_no_socket() {
    let dir = tempfile::tempdir().unwrap();
    let other =
        b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  svrngs-other.tar.gz\n";
    let files = signed_page(other.to_vec(), SIGNED_AT);
    installed(dir.path());
    let checked = check_by(dir.path(), page(&files), &keys()).await;
    assert!(
        matches!(checked, Err(UpdateError::NotListed)),
        "{checked:?}"
    );
}

/// **A page that does not answer is not judged current, with no socket**: [`fetch`] says it cannot judge, as a refused
/// connection does; never Current.
#[tokio::test]
async fn a_page_that_does_not_answer_is_not_current_with_no_socket() {
    let said = fetch("http://[not-an-address/get/SHA256SUMS", 1024).await;
    assert!(
        matches!(&said, Err(UpdateError::CouldNotJudge(why)) if why.starts_with("cannot reach the page svrngs came from")),
        "{said:?}"
    );
    let dir = tempfile::tempdir().unwrap();
    installed(dir.path());
    let unanswered = async |url: &str, max: usize| fetch(&format!("http://[{url}"), max).await;
    let checked = check_by(dir.path(), unanswered, &keys()).await;
    assert!(
        matches!(checked, Err(UpdateError::CouldNotJudge(_))),
        "{checked:?}"
    );
}

/// `dir/bin/svrngs`, `the old svrngs`, beside a package's `updated-by`
/// saying `said` (update.rs `UPDATED_BY`), installed from [`PAGE`].
fn packaged(dir: &Path, said: &str) -> std::path::PathBuf {
    std::fs::write(dir.join(ORIGIN_FILE), PAGE).unwrap();
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::create_dir_all(dir.join("lib/svrngs")).unwrap();
    std::fs::write(dir.join("lib/svrngs/updated-by"), said).unwrap();
    let exe = dir.join("bin/svrngs");
    std::fs::write(&exe, b"the old svrngs").unwrap();
    exe
}

/// **A svrngs a package updates never replaces itself, and says the package's words** (update.rs `packaged`);
/// unreadable `updated-by`, svrngs's own.
#[tokio::test]
async fn a_svrngs_a_package_updates_never_replaces_itself() {
    let dir = tempfile::tempdir().unwrap();
    let name = tarball_name();
    let tarball = tarball(dir.path(), &name, b"the new svrngs");
    let files = release(&name, tarball, SIGNED_AT);
    let exe = packaged(dir.path(), "\n  Updated with pacman.  \nignored\n");

    let applied = apply_at(dir.path(), &exe, page(&files), &keys()).await;
    assert_eq!(
        applied.unwrap(),
        Outcome::Packaged("Updated with pacman.".into())
    );
    assert_eq!(std::fs::read(&exe).unwrap(), b"the old svrngs");
    assert!(!dir.path().join(RELEASE_FILE).exists());

    std::fs::write(dir.path().join("lib/svrngs/updated-by"), "\n\n").unwrap();
    assert_eq!(
        packaged_words(&exe).as_deref(),
        Some("svrngs updates with this computer's system updates.")
    );
}

/// **A svrngs that cannot write beside itself is refused before any download** (update.rs `apply_at`): Refused naming
/// why, the binary kept.
#[cfg(unix)]
#[tokio::test]
async fn a_svrngs_that_cannot_write_beside_itself_is_refused_before_the_download() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let name = tarball_name();
    let tarball = tarball(dir.path(), &name, b"the new svrngs");
    let files = release(&name, tarball, SIGNED_AT);
    installed(dir.path());
    let held = dir.path().join("held");
    std::fs::create_dir(&held).unwrap();
    let exe = held.join("svrngs");
    std::fs::write(&exe, b"the old svrngs").unwrap();
    std::fs::set_permissions(&held, std::fs::Permissions::from_mode(0o555)).unwrap();

    let asked = std::sync::Mutex::new(Vec::new());
    let watched = async |url: &str, max: usize| {
        asked.lock().unwrap().push(url.to_string());
        page(&files)(url, max).await
    };
    let applied = apply_at(dir.path(), &exe, watched, &keys()).await;
    std::fs::set_permissions(&held, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert!(
        matches!(&applied, Err(UpdateError::Refused(why)) if why.contains("whoever installed svrngs where it is updates it")),
        "{applied:?}"
    );
    assert!(!asked.lock().unwrap().iter().any(|u| u.ends_with(&name)));
    assert_eq!(std::fs::read(&exe).unwrap(), b"the old svrngs");
}

/// What a page asks of the computer it updates, as `apply_at` asks it,
/// kept so a test can say the tarball was never fetched.
fn asked_of<'a>(
    files: &'a HashMap<String, Vec<u8>>,
    asked: &'a std::sync::Mutex<Vec<String>>,
) -> impl Get + 'a {
    async move |url: &str, max: usize| {
        asked.lock().unwrap().push(url.to_string());
        page(files)(url, max).await
    }
}

/// **A page serving no signature beside its sums offers nothing, and says why** (update.rs `latest`): Unsigned, naming
/// the page, file and fix.
#[tokio::test]
async fn an_unsigned_page_offers_nothing_and_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let name = tarball_name();
    let tarball = tarball(dir.path(), &name, b"the new svrngs");
    let mut files = release(&name, tarball, SIGNED_AT);
    files.remove("get/SHA256SUMS.sig");
    installed(dir.path());

    let checked = check_by(dir.path(), page(&files), &keys()).await;
    let Err(refused) = checked else {
        panic!("{checked:?}")
    };
    assert!(
        matches!(&refused, UpdateError::Unsigned(at) if at == "page.invalid"),
        "{refused:?}"
    );
    assert!(refused.judged());
    assert_eq!(
        refused.to_string(),
        "No update: page.invalid offers a new svrngs without the svrngs release key’s signature (get/SHA256SUMS.sig), so it can’t be told from anyone’s. Whoever runs that page can add the signature from the release."
    );
    let asked = std::sync::Mutex::new(Vec::new());
    let applied = apply_at(
        dir.path(),
        &exe(dir.path()),
        asked_of(&files, &asked),
        &keys(),
    )
    .await;
    assert!(
        matches!(applied, Err(UpdateError::Unsigned(_))),
        "{applied:?}"
    );
    assert!(!asked.lock().unwrap().iter().any(|u| u.ends_with(&name)));
    assert_eq!(std::fs::read(exe(dir.path())).unwrap(), b"the old svrngs");
    assert!(!dir.path().join(RELEASE_FILE).exists());
}

/// **A release signed by another key offers nothing, and says why**: BadSignature with Key; sums changed after signing,
/// Digest; the binary kept.
#[tokio::test]
async fn a_release_signed_by_another_key_offers_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let name = tarball_name();
    let tarball = tarball(dir.path(), &name, b"the new svrngs");
    let mut files = release(&name, tarball, SIGNED_AT);
    let theirs = Packet::at(SIGNED_AT).sign(&files["get/SHA256SUMS"], &test_key(5));
    files.insert("get/SHA256SUMS.sig".to_string(), theirs);
    installed(dir.path());

    let applied = apply_at(dir.path(), &exe(dir.path()), page(&files), &keys()).await;
    let Err(refused) = applied else {
        panic!("{applied:?}")
    };
    assert!(
        matches!(&refused, UpdateError::BadSignature(at, Refusal::Key) if at == "page.invalid"),
        "{refused:?}"
    );
    assert!(refused.judged());
    assert!(refused.to_string().starts_with("No update: page.invalid offers a new svrngs whose signature (get/SHA256SUMS.sig) is not the svrngs release key’s (no release key made it)"), "{refused}");
    assert_eq!(std::fs::read(exe(dir.path())).unwrap(), b"the old svrngs");

    let mut files = release(&name, files[&format!("get/{name}")].clone(), SIGNED_AT);
    files.get_mut("get/SHA256SUMS").unwrap().push(b'\n');
    let checked = check_by(dir.path(), page(&files), &keys()).await;
    assert!(
        matches!(checked, Err(UpdateError::BadSignature(_, Refusal::Digest))),
        "{checked:?}"
    );
}

/// `dir`'s computer as an update left it: `release` keeping a hash not the
/// page's and the time of the signature it was accepted under.
fn updated_at(dir: &Path, created: u32) {
    installed(dir);
    let kept = format!("{}\n{created}\n", "a".repeat(64));
    std::fs::write(dir.join(RELEASE_FILE), kept).unwrap();
}

/// **A validly signed release older than the last one accepted is refused**: Older, binary and kept time unchanged; one
/// at the kept time is offered.
#[tokio::test]
async fn a_signed_release_older_than_the_last_accepted_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let name = tarball_name();
    let tarball = tarball(dir.path(), &name, b"an older svrngs");
    let older = release(&name, tarball.clone(), SIGNED_AT - 1);
    updated_at(dir.path(), SIGNED_AT);

    let checked = check_by(dir.path(), page(&older), &keys()).await;
    assert!(
        matches!(&checked, Err(UpdateError::Older(at)) if at == "page.invalid"),
        "{checked:?}"
    );
    let applied = apply_at(dir.path(), &exe(dir.path()), page(&older), &keys()).await;
    let Err(refused) = applied else {
        panic!("{applied:?}")
    };
    assert!(refused.judged());
    assert_eq!(
        refused.to_string(),
        "No update: page.invalid offers a svrngs older than the one this computer runs, and svrngs never goes back, so nothing changed. Whoever runs that page can put the newest release there."
    );
    assert_eq!(std::fs::read(exe(dir.path())).unwrap(), b"the old svrngs");
    let kept = std::fs::read_to_string(dir.path().join(RELEASE_FILE)).unwrap();
    assert!(kept.ends_with(&format!("\n{SIGNED_AT}\n")), "{kept}");

    let same = release(&name, tarball, SIGNED_AT);
    let checked = check_by(dir.path(), page(&same), &keys()).await;
    assert_eq!(checked.unwrap(), Check::Available);
}

/// **A newer signed release installs and keeps its time**: Updated, `release` holding its hash and its signature's
/// time; then Current.
#[tokio::test]
async fn a_newer_signed_release_installs_and_keeps_its_time() {
    let dir = tempfile::tempdir().unwrap();
    let name = tarball_name();
    let tarball = tarball(dir.path(), &name, b"the new svrngs");
    let newer = release(&name, tarball.clone(), SIGNED_AT + 1);
    updated_at(dir.path(), SIGNED_AT);

    let applied = apply_at(dir.path(), &exe(dir.path()), page(&newer), &keys()).await;
    assert_eq!(applied.unwrap(), Outcome::Updated);
    assert_eq!(std::fs::read(exe(dir.path())).unwrap(), b"the new svrngs");
    let hash = hex::encode(Sha256::digest(&tarball));
    assert_eq!(
        std::fs::read_to_string(dir.path().join(RELEASE_FILE)).unwrap(),
        format!("{hash}\n{}\n", SIGNED_AT + 1)
    );
    let checked = check_by(dir.path(), page(&newer), &keys()).await;
    assert_eq!(checked.unwrap(), Check::Current);
}

/// **A fresh install takes no release signed before the svrngs it runs**: with no `release` kept, [`BUILT`] is the
/// floor; one at BUILT is offered.
#[tokio::test]
async fn a_fresh_install_takes_no_release_signed_before_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let name = tarball_name();
    let tarball = tarball(dir.path(), &name, b"an older svrngs");
    let older = release(&name, tarball.clone(), BUILT - 1);
    installed(dir.path());

    let checked = check_by(dir.path(), page(&older), &keys()).await;
    assert!(
        matches!(&checked, Err(UpdateError::Older(at)) if at == "page.invalid"),
        "{checked:?}"
    );
    let applied = apply_at(dir.path(), &exe(dir.path()), page(&older), &keys()).await;
    let Err(refused) = applied else {
        panic!("{applied:?}")
    };
    assert!(refused.judged());
    assert_eq!(
        refused.to_string(),
        "No update: page.invalid offers a svrngs older than the one this computer runs, and svrngs never goes back, so nothing changed. Whoever runs that page can put the newest release there."
    );
    assert_eq!(std::fs::read(exe(dir.path())).unwrap(), b"the old svrngs");
    assert!(!dir.path().join(RELEASE_FILE).exists());

    let v1_11_2 = HashMap::from([
        ("get/SHA256SUMS".to_string(), SUMS.to_vec()),
        ("get/SHA256SUMS.sig".to_string(), SIG.to_vec()),
    ]);
    let checked = check_by(dir.path(), page(&v1_11_2), RELEASE_KEYS).await;
    assert!(
        matches!(&checked, Err(UpdateError::Older(_))),
        "{checked:?}"
    );

    let own = release(&name, tarball, BUILT);
    let checked = check_by(dir.path(), page(&own), &keys()).await;
    assert_eq!(checked.unwrap(), Check::Available);
}

/// **`release` as `install.sh` writes it, one line, is still read**; a second line that is no time cannot be judged,
/// never read as none.
#[tokio::test]
async fn install_sh_s_one_line_release_is_still_read() {
    let dir = tempfile::tempdir().unwrap();
    let name = tarball_name();
    let tarball = tarball(dir.path(), &name, b"the new svrngs");
    let files = release(&name, tarball.clone(), SIGNED_AT);
    installed(dir.path());
    let hash = hex::encode(Sha256::digest(&tarball));
    std::fs::write(dir.path().join(RELEASE_FILE), &hash).unwrap();

    let checked = check_by(dir.path(), page(&files), &keys()).await;
    assert_eq!(checked.unwrap(), Check::Current);
    std::fs::write(dir.path().join(RELEASE_FILE), format!("{hash}\nsoon\n")).unwrap();
    let checked = check_by(dir.path(), page(&files), &keys()).await;
    assert!(
        matches!(checked, Err(UpdateError::CouldNotJudge(_))),
        "{checked:?}"
    );
}

// The signed-update check (update/signed.rs `verify`), against v1.11.2's own `SHA256SUMS` and signature, and against a
// test key's signatures.

/// v1.11.2's `SHA256SUMS` and `SHA256SUMS.sig` from `gh release download`: public, and signed by the release key.
const SUMS: &[u8] = include_bytes!("fixtures/v1.11.2/SHA256SUMS");
const SIG: &[u8] = include_bytes!("fixtures/v1.11.2/SHA256SUMS.sig");
/// When v1.11.2's signature was made: `gpg --list-packets`, "created".
const V1_11_2: u32 = 1_795_043_504;

/// SIG with byte `at` changed, after checking it is `was` (offsets from `gpg --list-packets`: algorithm 4, hash 5, time
/// 33-36, digest 77, R 81).
fn sig_changed(at: usize, was: u8, to: u8) -> Vec<u8> {
    assert_eq!(SIG[at], was, "SIG's byte {at}");
    let mut sig = SIG.to_vec();
    sig[at] = to;
    sig
}

/// SIG with one more hashed subpacket, its counts said again.
fn sig_with_subpacket(kind: u8, said: &[u8]) -> Vec<u8> {
    let end = 8 + usize::from(u16::from_be_bytes([SIG[6], SIG[7]]));
    let mut body = SIG[2..end].to_vec();
    body.extend([said.len() as u8 + 1, kind]);
    body.extend(said);
    let hashed = u16::try_from(body.len() - 6).unwrap();
    body[4..6].copy_from_slice(&hashed.to_be_bytes());
    body.extend(&SIG[end..]);
    framed(body)
}

/// **v1.11.2's own sums verify against the release key**, in the old format's one- and two-byte lengths and the new
/// format's.
#[test]
fn v1_11_2_s_sums_verify_against_the_release_key() {
    let signed = verify(SUMS, SIG, RELEASE_KEYS).unwrap();
    assert_eq!(signed.created(), V1_11_2);
    let body = &SIG[2..];
    let two = [&[0x89, 0][..], &[SIG[1]], body].concat();
    let new = [&[0xC2, SIG[1]][..], body].concat();
    assert_eq!(verify(SUMS, &two, RELEASE_KEYS), Ok(signed));
    assert_eq!(verify(SUMS, &new, RELEASE_KEYS), Ok(signed));
}

/// **The sums with one byte changed are refused**: Digest, the signature's two digest-prefix bytes not these sums'.
#[test]
fn the_sums_one_byte_changed_are_refused() {
    let mut sums = SUMS.to_vec();
    sums[0] ^= 1;
    assert_eq!(verify(&sums, SIG, RELEASE_KEYS), Err(Refusal::Digest));
}

/// **The signature one byte changed is refused**: in R (Key), in the hashed creation time (Digest), in the digest's
/// prefix (Digest).
#[test]
fn the_signature_one_byte_changed_is_refused() {
    let r = sig_changed(81, 0x86, 0x87);
    assert_eq!(verify(SUMS, &r, RELEASE_KEYS), Err(Refusal::Key));
    let time = sig_changed(36, 0xb0, 0xb1);
    assert_eq!(verify(SUMS, &time, RELEASE_KEYS), Err(Refusal::Digest));
    let prefix = sig_changed(77, 0x4e, 0x4f);
    assert_eq!(verify(SUMS, &prefix, RELEASE_KEYS), Err(Refusal::Digest));
}

/// **Bytes after the signature are refused**: one byte, and a second
/// packet. Planted: what follows the packet not read (Ok).
#[test]
fn bytes_after_the_signature_are_refused() {
    let one = [SIG, &[0]].concat();
    assert_eq!(verify(SUMS, &one, RELEASE_KEYS), Err(Refusal::Trailing));
    let twice = [SIG, SIG].concat();
    assert_eq!(verify(SUMS, &twice, RELEASE_KEYS), Err(Refusal::Trailing));
}

/// **A critical subpacket svrngs does not read is refused**, in v1.11.2's signature and a test key's; the same
/// subpacket not critical is skipped.
#[test]
fn a_critical_subpacket_svrngs_does_not_read_is_refused() {
    let real = sig_with_subpacket(0x80 | 99, b"!");
    assert_eq!(
        verify(SUMS, &real, RELEASE_KEYS),
        Err(Refusal::Critical(99))
    );
    let key = test_key(7);
    let mut packet = Packet::at(V1_11_2);
    packet.hashed.push((0x80 | 99, b"!".to_vec()));
    let critical = packet.sign(SUMS, &key);
    assert_eq!(
        verify(SUMS, &critical, &[point(&key)]),
        Err(Refusal::Critical(99))
    );
    packet.hashed.last_mut().unwrap().0 = 99;
    let skipped = packet.sign(SUMS, &key);
    assert!(verify(SUMS, &skipped, &[point(&key)]).is_ok());
}

/// **Another hash, key algorithm, version or kind of signature is refused**: only SHA-256 over Ed25519 by the key
/// verifies.
#[test]
fn another_hash_key_algorithm_version_or_kind_is_refused() {
    let sha1 = sig_changed(5, 10, 2);
    assert_eq!(verify(SUMS, &sha1, RELEASE_KEYS), Err(Refusal::Shape));
    let rsa = sig_changed(4, 22, 1);
    assert_eq!(verify(SUMS, &rsa, RELEASE_KEYS), Err(Refusal::Shape));
    let key = test_key(7);
    let keys = [point(&key)];
    let shaped = |change: fn(&mut Packet)| {
        let mut packet = Packet::at(V1_11_2);
        change(&mut packet);
        verify(SUMS, &packet.sign(SUMS, &key), &keys)
    };
    assert_eq!(shaped(|p| p.algorithm = 1), Err(Refusal::Shape));
    assert_eq!(shaped(|p| p.hash = 2), Err(Refusal::Shape));
    assert_eq!(shaped(|p| p.version = 3), Err(Refusal::Shape));
    assert_eq!(shaped(|p| p.kind = 0x01), Err(Refusal::Shape));
    assert!(shaped(|p| p.hash = 8).is_ok());
}

/// **Another key's signature is refused against the release key**, and verifies against its own, alone or as a second
/// entry.
#[test]
fn another_key_s_signature_is_refused() {
    let key = test_key(7);
    let theirs = Packet::at(V1_11_2 + 1).sign(SUMS, &key);
    assert_eq!(verify(SUMS, &theirs, RELEASE_KEYS), Err(Refusal::Key));
    let signed = verify(SUMS, &theirs, &[point(&key)]).unwrap();
    assert_eq!(signed.created(), V1_11_2 + 1);
    let rotated = [RELEASE_KEYS[0], point(&key)];
    assert_eq!(verify(SUMS, &theirs, &rotated), Ok(signed));
}

/// **A signature saying no time it was made is refused**, and so is one
/// saying two. Planted: no time read as 0 (Ok).
#[test]
fn a_signature_with_no_time_or_two_is_refused() {
    let key = test_key(7);
    let mut packet = Packet::at(V1_11_2);
    packet.hashed.retain(|(kind, _)| *kind != 2);
    let timeless = packet.sign(SUMS, &key);
    assert_eq!(
        verify(SUMS, &timeless, &[point(&key)]),
        Err(Refusal::NoTime)
    );
    let mut packet = Packet::at(V1_11_2);
    packet.hashed.push((2, 1u32.to_be_bytes().to_vec()));
    let two = packet.sign(SUMS, &key);
    assert_eq!(verify(SUMS, &two, &[point(&key)]), Err(Refusal::Packet));
}

/// **Anything but one whole signature packet is refused**: a partial length, a length to the end, a public key's tag,
/// nothing, a cut packet.
#[test]
fn anything_but_one_whole_signature_packet_is_refused() {
    let body = &SIG[2..];
    let partial = [&[0xC2, 0xE7][..], body].concat();
    assert_eq!(verify(SUMS, &partial, RELEASE_KEYS), Err(Refusal::Packet));
    let to_the_end = [&[0x8B][..], body].concat();
    assert_eq!(
        verify(SUMS, &to_the_end, RELEASE_KEYS),
        Err(Refusal::Packet)
    );
    let key_tag = [&[0x98, SIG[1]][..], body].concat();
    assert_eq!(verify(SUMS, &key_tag, RELEASE_KEYS), Err(Refusal::Packet));
    assert_eq!(verify(SUMS, &[], RELEASE_KEYS), Err(Refusal::Packet));
    assert_eq!(
        verify(SUMS, &SIG[..100], RELEASE_KEYS),
        Err(Refusal::Packet)
    );
}

/// **The pinned key is `svrngs-release-key.asc`'s**: its v4 EdDSA ed25519 point's 32 bytes are the first of
/// RELEASE_KEYS.
#[test]
fn the_pinned_key_is_svrngs_release_key_asc_s() {
    use base64::Engine;
    let asc = include_str!("../../../svrngs-release-key.asc");
    let armored: String = asc
        .lines()
        .skip_while(|line| !line.is_empty())
        .skip(1)
        .take_while(|line| !line.starts_with('=') && !line.starts_with("-----"))
        .collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(armored)
        .unwrap();
    assert_eq!(bytes[0], 0x98, "a public key packet, its length one byte");
    let key = &bytes[2..2 + usize::from(bytes[1])];
    assert_eq!((key[0], key[5]), (4, 22), "version 4, EdDSA");
    let ed25519 = [9, 0x2B, 6, 1, 4, 1, 0xDA, 0x47, 0x0F, 1];
    assert_eq!(key[6..16], ed25519, "on ed25519");
    assert_eq!(key[16..19], [1, 7, 0x40], "an MPI of 263 bits, 0x40 first");
    assert_eq!(RELEASE_KEYS[0], key[19..51]);
    assert_eq!(key.len(), 51);
}

/// **The key install.sh pins for `ssh-keygen` is the release key**, so the installer's check and the update's answer to
/// one key.
#[test]
fn the_key_install_sh_pins_for_ssh_keygen_is_the_release_key() {
    use base64::Engine;
    let installer = include_str!("../../../web/install.sh");
    let pins: Vec<&str> = installer
        .lines()
        .filter_map(|l| l.split("'svrngs-release ssh-ed25519 ").nth(1))
        .collect();
    let [pin] = pins[..] else {
        panic!("install.sh pins one key for ssh-keygen: {pins:?}");
    };
    let blob = base64::engine::general_purpose::STANDARD
        .decode(pin.split('\'').next().unwrap())
        .unwrap();
    let kind = [&[0, 0, 0, 11][..], b"ssh-ed25519", &[0, 0, 0, 32]].concat();
    assert_eq!(blob[..19], kind, "an ed25519 key, its point 32 bytes");
    assert_eq!(RELEASE_KEYS[0], blob[19..]);
}

/// A pack of one app, as `svrngs pack` writes one: its bytes.
fn a_pack() -> Vec<u8> {
    let pack = serde_json::json!({ "version": "9.9.9", "apps": [{ "name": "Money", "license": "AGPL-3.0-or-later",
        "files": [["index.html", "<title>Money</title>"], ["kit.js", "// kit"]] }] });
    serde_json::to_vec(&pack).unwrap()
}

/// **The starter pack is read only where sums a release key signed name its bytes** (pack.rs `signed`). Plant: the
/// pack one byte off.
#[tokio::test]
async fn the_starter_pack_is_read_only_where_its_signed_sums_name_its_bytes() {
    use svrngs_node::pack::{signed, FILE};
    let dir = tempfile::tempdir().unwrap();
    installed(dir.path());
    let files = release(FILE, a_pack(), SIGNED_AT);
    let (pack, from) = signed(dir.path(), page(&files), &keys()).await.unwrap();
    assert_eq!(pack.version, "9.9.9");
    assert_eq!(
        pack.apps[0].file("index.html"),
        Some("<title>Money</title>")
    );
    let key = hex::encode(point(&page_key()));
    assert_eq!(
        from,
        serde_json::json!({ "pack": format!("{PAGE}get/"), "key": key })
    );

    let mut changed = files.clone();
    changed.insert(format!("get/{FILE}"), [a_pack(), b" ".to_vec()].concat());
    let refused = signed(dir.path(), page(&changed), &keys())
        .await
        .unwrap_err();
    assert!(
        refused.contains("they aren't what its release's signed list names"),
        "{refused}"
    );
}

/// **A computer keeping no page reads the pack from svrngs's** (pack.rs `PAGE`), held to the same keys. Plant: no
/// page kept refused.
#[tokio::test]
async fn a_computer_keeping_no_page_reads_the_pack_from_svrngs_s() {
    use svrngs_node::pack::{signed, FILE, PAGE};
    let dir = tempfile::tempdir().unwrap();
    let files = release(FILE, a_pack(), SIGNED_AT);
    let ours = async |url: &str, _: usize| {
        let path = url.strip_prefix(&format!("{PAGE}/")).unwrap_or(url);
        files.get(path).cloned().ok_or(UpdateError::Missing)
    };
    let (pack, from) = signed(dir.path(), ours, &keys()).await.unwrap();
    assert_eq!(pack.version, "9.9.9");
    assert_eq!(from["pack"], format!("{PAGE}/get/"));
}

/// **Each way the pack isn't read says what stopped, why and what to do**: unsigned, older, unreached. Plant: the
/// unsigned page's pack taken.
#[tokio::test]
async fn each_way_the_starter_pack_is_not_read_says_what_to_do() {
    use svrngs_node::pack::{signed, FILE};
    let dir = tempfile::tempdir().unwrap();
    let files = release(FILE, a_pack(), SIGNED_AT);
    installed(dir.path());
    let other = [point(&test_key(3))];
    let unsigned = signed(dir.path(), page(&files), &other).await.unwrap_err();
    assert!(
        unsigned.contains("they aren't signed by the svrngs release key"),
        "{unsigned}"
    );
    let older = release(FILE, a_pack(), BUILT - 1);
    let older = signed(dir.path(), page(&older), &keys()).await.unwrap_err();
    assert!(older.contains("they are older than this svrngs"), "{older}");
    let away =
        async |_: &str, _: usize| Err(UpdateError::CouldNotJudge("no route to the page".into()));
    let away = signed(dir.path(), away, &keys()).await.unwrap_err();
    assert!(
        away.contains("can't reach the page it came from") && away.contains("no route"),
        "{away}"
    );
}
