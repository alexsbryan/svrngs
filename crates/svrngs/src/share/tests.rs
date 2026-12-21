// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai sovereign/crates/sovereign-cli-mesh/src/publish_cmd.rs@e1a43bcd2
//! [`target`]'s tests, upstream's `resolve_target`'s (publish_cmd.rs:559-591): `host:port` is refused; then `lend_of`
//! and the well-known table.
use super::*;
// The lend's names, as these tests read them before the move.
use svrngs_node::lend::{LendName, Program, RefusedPath};

fn port(p: u16) -> NonZeroU16 {
    NonZeroU16::new(p).unwrap()
}

/// A bare port must mean loopback, never the wildcard: the difference between the house reaching it and the coffee shop
/// wifi.
#[test]
fn a_bare_port_resolves_to_loopback() {
    assert_eq!(target("5000", answers).unwrap(), port(5000));
}

/// The failing inputs: a routable target is refused, not quietly published on the LAN with no identity; so is a
/// loopback `host:port`.
#[test]
fn a_routable_or_nonsense_target_is_refused_by_name() {
    for bad in [
        "0.0.0.0:5000",
        "192.168.1.5:80",
        "not-a-port",
        "0",
        "65536",
        "127.0.0.1:8096",
        "[::1]:8096",
    ] {
        let e = target(bad, answers).unwrap_err();
        let host = bad.rsplit_once(':').map_or(bad, |(h, _)| h);
        assert!(e.contains(host), "{bad} must be refused, named: {e}");
    }
}

/// Another host is named with the step that works: a port here for a container, svrngs there for a computer; a port
/// answering here is offered.
#[test]
fn a_target_on_another_host_is_named_with_the_step_that_works() {
    let none = |_: &NonZeroU16| false;
    let on_8090 = |p: &NonZeroU16| p.get() == 8090;
    let container =
        "give the container a port here (`-p 127.0.0.1:8090:8090` when you start it), then `svrngs share 8090`.";
    for name in ["beszel.orb.local", "beszel.local", "beszel"] {
        let said = target(&format!("{name}:8090"), none).unwrap_err();
        assert!(
            said.starts_with(&format!("{name} looks like a container on this ")),
            "{said}"
        );
        assert!(said.ends_with(container), "{said}");
    }
    for host in ["192.168.1.1", "nas.example.org", "[fd00::5]"] {
        let said = target(&format!("{host}:8090"), none).unwrap_err();
        let want =
            format!("{host} is another computer. Install svrngs there and lend it from that one.");
        assert_eq!(said, want);
    }
    for here in ["127.0.0.1", "localhost", "[::1]", "0.0.0.0"] {
        let said = target(&format!("{here}:8090"), on_8090).unwrap_err();
        assert_eq!(
            said,
            format!("{here}:8090 is this computer: give the port alone, `svrngs share 8090`.")
        );
    }
    let said = target("192.168.1.1:8090", on_8090).unwrap_err();
    assert!(
        said.ends_with(
            " Something on this computer already answers at port 8090: `svrngs share 8090`."
        ),
        "{said}"
    );
    assert_eq!(
        target("8090", none).unwrap(),
        port(8090),
        "the loopback-only rule stands"
    );
}

fn share(p: u16) -> Share {
    Share {
        port: port(p),
        name: None,
        kind: None,
        limit: None,
        refused: Vec::new(),
        upload: None,
        reads: Vec::new(),
        declares: Default::default(),
        asks: None,
        sign_in: false,
        readers: false,
        raw: None,
        audience: svrngs_node::lend::Audience::Legacy,
        pid: None,
        replace: false,
        tells_origin: false,
    }
}

/// Every table line is a port or `-` and a kind; a port's row is found by it, and every row's kept paths are paths
/// (`kept_of` panics otherwise).
#[test]
fn the_well_known_table_reads_whole() {
    let rows: Vec<&str> = PROGRAMS
        .iter()
        .flat_map(|(_, file)| file.lines())
        .map(|l| l.split('#').next().unwrap().trim())
        .filter(|l| !l.is_empty())
        .collect();
    assert!(!rows.is_empty());
    for row in rows {
        let (p, rest) = row.split_once(' ').expect(row);
        let kind = Program::parse(rest.split_whitespace().next().unwrap()).expect(row);
        assert!(super::rows().any(|(_, k, _)| k == kind), "{row}");
        let _ = kept_of(&kind, "");
        // Every shipped `drops:` row a header, none passed over unread.
        let said = format!(" {kind} drops: ");
        let lines = PROGRAMS.iter().flat_map(|(_, file)| file.lines());
        let drops = lines.filter(|l| l.split('#').next().unwrap().contains(&said));
        assert_eq!(dropped_of(&kind, "").len(), drops.count(), "{row}");
        if rest.contains(" readers: key ") {
            let (header, sent, _) = svrngs_node::share::key_of(&kind, "").expect(row);
            assert!(key_header_fits(header) && sent.contains("{}"), "{row}");
        } else if rest.contains(" readers: ") {
            let how = readers_of(&kind, "").expect(row);
            assert!(
                how.path.starts_with('/') && how.sent.contains("{}"),
                "{row}"
            );
        }
        if p != "-" {
            assert!(
                well_known_kind(port(p.parse().expect(row))).is_some(),
                "{row}"
            );
        }
    }
    assert_eq!(well_known_kind(port(8096)).unwrap().as_str(), "jellyfin");
    let jellyfin = readers_of(&Program::parse("jellyfin").unwrap(), "").unwrap();
    assert_eq!(
        (
            jellyfin.name,
            jellyfin.password,
            jellyfin.token,
            jellyfin.sent
        ),
        (
            "Username",
            "Pw",
            "AccessToken",
            r#"MediaBrowser Token="{}""#
        ),
        "Jellyfin 12.0.0's sign-in, as MOVIE_NIGHT_FOR_TEN's spike ran it"
    );
    assert_eq!(
        well_known_kind(port(8920)),
        None,
        "a TLS port is not shared by number"
    );
    assert_eq!(well_known_kind(port(5000)), None);
}

/// oidc-retire (SIGN_IN_WITH_SVRNGS §7 3): the table names no sign-in helper, and the port its row held names no kind.
#[test]
fn the_table_names_no_sign_in_helper() {
    let helpers: Vec<&str> = PROGRAMS
        .iter()
        .flat_map(|(_, file)| file.lines())
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| l.starts_with("helper "))
        .collect();
    assert!(helpers.is_empty(), "a helper row survives: {helpers:?}");
    assert_eq!(
        well_known_kind(port(8097)),
        None,
        "the retired helper's port names no kind"
    );
}

/// **A recipe needs no list a file holds** (apps/pantry/README.md): a `kokoro` lend refuses what
/// models/2026-10-22-scope/SCOPE.md §1.4 kept back.
#[test]
fn kokoro_is_lent_without_the_paths_its_file_keeps() {
    let kept = kept_of(&Program::parse("kokoro").unwrap(), "");
    let kept: Vec<&str> = kept.iter().map(RefusedPath::as_str).collect();
    assert_eq!(kept, ["/docs", "/openapi.json"]);
}

/// Row order is file-name order, never the filesystem's (build.rs): lenders read it in `NoKind`'s list, and
/// `unrecognized` takes the first slip.
#[test]
fn the_programs_are_read_in_file_name_order() {
    let names: Vec<&str> = PROGRAMS.iter().map(|(word, _)| *word).collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
    let mut words: Vec<String> = super::rows().map(|(_, k, _)| k.to_string()).collect();
    words.dedup();
    // A file may hold only comments, its place kept until its clause can be
    // read (minecraft.txt, factorio.txt): no row, so no word on either list.
    let with_rows: Vec<&str> = names
        .iter()
        .copied()
        .filter(|name| words.iter().any(|word| word == name))
        .collect();
    assert_eq!(words, with_rows, "the rows come in the files' order");
}

/// The kind is the given one, else the port's; the name, else the kind; the limit, else none. Nothing listening, or no
/// kind, is refused by name.
#[test]
fn a_lend_is_decided_from_what_was_typed_and_what_listens() {
    let jf = Program::parse("jellyfin").unwrap();
    let lend = lend_of(&share(8096), Some(jf.clone()), "").unwrap();
    assert_eq!(
        (lend.name.as_str(), lend.kind.as_str(), lend.terms.limit),
        ("jellyfin", "jellyfin", None)
    );
    let mut typed = share(5000);
    typed.kind = Some(Program::parse("notes").unwrap());
    typed.name = Some(LendName::parse("pad").unwrap());
    typed.limit = Some(port(7));
    let lend = lend_of(&typed, None, "").unwrap();
    assert_eq!(
        (lend.name.as_str(), lend.kind.as_str(), lend.terms.limit),
        ("pad", "notes", Some(port(7)))
    );
    assert_eq!(
        lend_of(&share(5000), None, ""),
        Err(ShareRefusal::NoKind(port(5000)))
    );
    let nothing = svrngs_node::uid::Answering::default();
    assert_eq!(
        crate::share::approve(
            (port(8096), svrngs_node::lend::Raw::Tcp),
            Ok(nothing),
            None,
            None
        )
        .map(|_| ()),
        Err(ShareRefusal::NothingListens(port(8096)))
    );
}

/// The table's third column, kinds keeping their own accounts: one for jellyfin in DESIGN §1's words, none for a kind
/// without it or with no row.
#[test]
fn a_kind_keeps_its_own_accounts_only_if_the_table_says_how() {
    let Some(Signs::Accounts(how)) = accounts_of(&Program::parse("jellyfin").unwrap(), "") else {
        panic!("jellyfin keeps its own")
    };
    assert!(
        how.starts_with("your picture at the top right, then Dashboard"),
        "{how}"
    );
    for word in svrngs_node::link::KEPT_WORDS {
        assert!(!how.to_lowercase().contains(word), "{how} says {word}");
    }
    assert_eq!(accounts_of(&Program::parse("pad").unwrap(), ""), None);
    assert_eq!(well_known_kind(port(8096)).unwrap().as_str(), "jellyfin");
}

/// The header rows (bash-person (d)): navidrome (4533) and calibre-web (8083) take the person from the door's header,
/// named by the door's constant.
#[test]
fn navidrome_and_calibre_web_take_the_person_from_the_door_s_header() {
    for (p, kind) in [(4533, "navidrome"), (8083, "calibre-web")] {
        let k = well_known_kind(port(p)).expect(kind);
        assert_eq!(k.as_str(), kind);
        let Some(Signs::Header(what)) = accounts_of(&k, "") else {
            panic!("{kind} takes the header")
        };
        let header = svrngs_node::door::USER_HEADER;
        assert!(what.to_lowercase().contains(header), "{kind}: {what}");
        for word in svrngs_node::link::KEPT_WORDS {
            assert!(!what.to_lowercase().contains(word), "{what} says {word}");
        }
    }
    let Some(Signs::Header(nd)) = accounts_of(&Program::parse("navidrome").unwrap(), "") else {
        unreachable!()
    };
    assert!(
        nd.contains("ND_EXTAUTH_TRUSTEDSOURCES=127.0.0.1/32"),
        "{nd}"
    );
}

/// A lend with no limit lets in everyone in its groups, a fourth person too, not the old unchosen three (bash-limit
/// (a); operator, 2026-10-12).
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the time is the counts' argument"
)]
fn a_lend_shared_with_no_limit_lets_a_fourth_in_at_once() {
    use std::time::Instant;
    use svrngs_node::door::limit::{Counts, Verdict};
    use svrngs_node::network::Whereabouts;
    let jf = Program::parse("jellyfin").unwrap();
    let lend = lend_of(&share(8096), Some(jf), "").unwrap();
    let (mut counts, now) = (Counts::default(), Instant::now());
    for who in ["ana", "bo", "cy", "dee"] {
        let verdict = counts.ask((&lend, None), who, Whereabouts::Away, now);
        assert!(matches!(verdict, Verdict::In { .. }), "{who}: {verdict:?}");
    }
}

/// llama-server is known by its name, never port 8080 (Open WebUI's too); its lend keeps back the table's paths plus
/// any typed (start-llama (a)).
#[test]
fn llama_server_is_known_by_its_name_and_lent_without_the_table_s_paths() {
    assert_eq!(well_known_kind(port(8080)), None);
    let said = ShareRefusal::NoKind(port(8080)).to_string();
    assert!(
        said.ends_with("audiobookshelf, calibre-web, factorio, holyarrs, immich, jellyfin, kokoro, llama-server, minecraft, navidrome"),
        "{said}"
    );
    let mut typed = share(8080);
    typed.kind = Some(Program::parse("llama-server").unwrap());
    typed.refused = ["/slots", "/admin"]
        .map(|p| RefusedPath::parse(p).unwrap())
        .to_vec();
    let lend = lend_of(&typed, None, "").unwrap();
    let refused: Vec<&str> = lend.terms.refused.iter().map(RefusedPath::as_str).collect();
    assert_eq!(
        refused,
        [
            "/slots",
            "/admin",
            "/v1/stream",
            "/v1/streams",
            "/v1/chat/completions/control",
            "/lora-adapters",
            "/metrics",
            "/tools",
            "/cors-proxy",
            "/models"
        ]
    );
    assert_eq!(lend.name.as_str(), "llama-server");
    assert!(kept_of(&Program::parse("jellyfin").unwrap(), "").is_empty());
}

/// **A key row may name no header the door keeps** (CONTRACTS §4): cookies, `x-svrngs-`, hop-by-hop and the like are
/// refused by [`key_header_fits`].
#[test]
fn a_key_row_may_name_only_a_header_of_the_service_s_own() {
    for ok in ["x-api-key", "authorization", "X-Api-Key"] {
        assert!(key_header_fits(ok), "{ok}");
    }
    for no in [
        "cookie",
        "COOKIE",
        "host",
        "content-length",
        "x-svrngs-user",
        "X-Svrngs-Anything",
        "connection",
        "keep-alive",
        "proxy-authorization",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
        "x api key",
        "a/b",
        "",
    ] {
        assert!(!key_header_fits(no), "a key row naming {no:?} is refused");
    }
    let immich = Program::parse("immich").unwrap();
    assert_eq!(
        key_of(&immich, ""),
        Some(("x-api-key", "{}", "/api/users/me"))
    );
    let books = Program::parse("audiobookshelf").unwrap();
    assert_eq!(
        key_of(&books, ""),
        Some(("authorization", "Bearer {}", "/api/me"))
    );
    assert_eq!(key_of(&Program::parse("jellyfin").unwrap(), ""), None);
}

// ── A group's own programs/<word>.txt (CONTRACTS §2, §6; row 12) ───────

fn program(word: &str) -> Program {
    Program::parse(word).unwrap()
}

/// The refusal [`fits`] gives `text` as `word`'s terms, or none.
fn refused(word: &str, text: &str) -> Option<String> {
    fits(&program(word), text).err()
}

/// **A group's file can say only what the door enforces** (CONTRACTS §6.2): each clause outside the closed set is
/// refused where read, the line named.
#[test]
fn a_group_s_file_says_only_what_the_door_enforces() {
    for (text, named) in [
        ("- notes opens: /admin", "`notes opens: /admin` is no term"),
        (
            "- notes keeps: /admin\n- notes carries: tcp",
            "`carries:` lends notes as bytes",
        ),
        (
            "- notes readers: key x-api-key\n- notes carries: udp",
            "`carries:` lends notes as bytes",
        ),
        ("- notes carries: quic", "carries tcp or udp"),
        (
            "- pad keeps: /admin",
            "`pad keeps: /admin` is another program's",
        ),
        ("notes keeps /admin", "`notes keeps /admin` is not a row"),
        ("- notes keeps: admin", "is not a path"),
        ("- notes keeps:", "says nothing after its colon"),
    ] {
        let said = refused("notes", text);
        assert!(
            said.as_deref().is_some_and(|s| s.contains(named)),
            "{text:?}: {said:?}"
        );
    }
    let mixed =
        "# Sam's notes\n- notes keeps: /admin\n2000 notes accounts: Settings\n- notes carries: tcp";
    assert_eq!(
        refused(
            "notes",
            "- notes keeps: /admin /export\n2000 notes accounts: Settings"
        ),
        None
    );
    assert!(
        refused("notes", mixed).is_some(),
        "carries beside keeps, in any order"
    );
    assert_eq!(
        refused("notes", "- notes carries: udp\n- notes header: set X to Y"),
        None
    );
    assert_eq!(refused("notes", ""), None, "no rows is no terms");
}

/// **A group's file holds no credential and routes none** (CONTRACTS §6.3): a sign-in path off the lender's own service
/// (`@evil.example`) is refused.
#[test]
fn a_group_s_readers_row_sends_its_sign_in_only_to_its_own_service() {
    let neither = "is neither `key <header>` nor a sign-in on its own service";
    for row in [
        "- notes readers: @evil.example/x Username Pw AccessToken Bearer {}",
        "- notes readers: /login Username Pw AccessToken Bearer",
        "- notes readers: key cookie",
        "- notes readers: key x-svrngs-user",
    ] {
        let said = refused("notes", row);
        assert!(
            said.as_deref().is_some_and(|s| s.contains(neither)),
            "{row}: {said:?}"
        );
    }
    let key = "- notes readers: key x-api-key";
    assert_eq!(refused("notes", key), None);
    let notes = program("notes");
    assert_eq!(key_of(&notes, key), Some(("x-api-key", "{}", "")));
    assert_eq!(key_of(&notes, ""), None, "no file, no key");
    let sign_in = "- notes readers: /login Username Pw AccessToken Bearer {}";
    assert_eq!(refused("notes", sign_in), None);
    assert_eq!(readers_of(&notes, sign_in).map(|r| r.path), Some("/login"));
}

/// **A group's file only adds to what svrngs ships** (CONTRACTS §2, §6.5): only `keeps:` may change, never empty, and
/// shipped kept paths always stay.
#[test]
fn a_group_s_file_only_adds_to_what_svrngs_ships() {
    let ships = "changes the terms svrngs ships for it";
    for row in [
        "- llama-server readers: key x-api-key",
        "- llama-server accounts: anyone",
        "- llama-server carries: tcp",
    ] {
        let said = refused("llama-server", row);
        assert!(
            said.as_deref().is_some_and(|s| s.contains(ships)),
            "{row}: {said:?}"
        );
    }
    assert!(refused("llama-server", "- llama-server keeps:").is_some());
    assert_eq!(
        refused("llama-server", "- llama-server keeps: /props"),
        None
    );

    let mut asked = share(8080);
    asked.kind = Some(program("llama-server"));
    let refused_of = |terms| {
        let lend = lend_of(&asked, None, terms).unwrap();
        lend.terms
            .refused
            .iter()
            .map(|p| p.as_str().to_string())
            .collect::<Vec<_>>()
    };
    let shipped = refused_of("");
    assert!(shipped.contains(&"/slots".to_string()), "{shipped:?}");
    for terms in ["- llama-server keeps:", "- llama-server keeps: /props"] {
        let kept = refused_of(terms);
        assert!(
            shipped.iter().all(|p| kept.contains(p)),
            "{terms}: {kept:?}"
        );
    }
    assert!(refused_of("- llama-server keeps: /props").contains(&"/props".to_string()));
    let mut notes = share(5000);
    notes.kind = Some(program("notes"));
    let lend = lend_of(&notes, None, "- notes keeps: /admin").unwrap();
    assert_eq!(lend.terms.refused, [RefusedPath::parse("/admin").unwrap()]);
}

/// **A group's file drops a header, as the table does** (`drops:`): adds to the table's, copied to the lend; malformed
/// or svrngs's own headers refused.
#[test]
fn a_group_s_file_drops_a_header_and_a_malformed_or_svrngs_s_own_is_refused() {
    let named = |drops: Vec<svrngs_node::lend::DropHeader>| -> Vec<String> {
        drops.into_iter().map(String::from).collect()
    };
    assert_eq!(
        named(dropped_of(&program("llama-server"), "")),
        ["x-conversation-id"]
    );
    assert!(dropped_of(&program("jellyfin"), "").is_empty());
    let llama = "- llama-server drops: x-other";
    assert_eq!(refused("llama-server", llama), None);
    assert_eq!(
        named(dropped_of(&program("llama-server"), llama)),
        ["x-conversation-id", "x-other"]
    );
    let notes = "- notes drops: x-session";
    assert_eq!(refused("notes", notes), None);
    assert_eq!(named(dropped_of(&program("notes"), notes)), ["x-session"]);
    let mut asked = share(5000);
    asked.kind = Some(program("notes"));
    let lend = lend_of(&asked, None, notes).unwrap();
    assert_eq!(named(lend.terms.drops), ["x-session"]);
    let mut asked = share(5001);
    asked.kind = Some(program("llama-server"));
    let lend = lend_of(&asked, None, llama).unwrap();
    assert_eq!(
        named(lend.terms.drops),
        ["x-other"],
        "the table's is read live, not copied"
    );
    for header in [
        "X-Session",
        "x session",
        "x-svrngs-person",
        "x-svrngs-pass",
        "x-svrngs-link",
        "host",
        "cookie",
        "content-length",
        "connection",
        "transfer-encoding",
    ] {
        let row = format!("- notes drops: {header}");
        let why = refused("notes", &row).unwrap_or_else(|| panic!("{row} fits"));
        assert!(
            why.contains("drops one header by its name in lower case"),
            "{why}"
        );
    }
}

/// **The lend is the yes** (CONTRACTS §6.1): the file's terms are copied into the lend's declaration, so a later file
/// change does nothing until relent.
#[test]
fn a_lend_keeps_the_terms_it_was_lent_under() {
    let root = tempfile::tempdir().unwrap();
    let mut asked = share(5000);
    asked.kind = Some(program("notes"));
    let lend = lend_of(&asked, None, "- notes keeps: /admin").unwrap();
    svrngs_node::lend::declare(root.path(), &lend, None).unwrap();
    let _changed = lend_of(&asked, None, "- notes keeps: /other").unwrap();
    let read = svrngs_node::lend::read(root.path(), &lend.name)
        .unwrap()
        .unwrap();
    assert_eq!(read.terms.refused, [RefusedPath::parse("/admin").unwrap()]);
}

/// **A file that says its program is lent as bytes is held to it** (CONTRACTS §2): `carries: tcp` refuses a page or UDP
/// lend, naming the command.
#[test]
fn a_program_carried_as_bytes_is_lent_only_so() {
    let terms = "- minecraft carries: tcp";
    let mut asked = share(25565);
    asked.kind = Some(program("minecraft"));
    let page = lend_of(&asked, None, terms);
    assert_eq!(
        page,
        Err(ShareRefusal::Carries(program("minecraft"), "tcp"))
    );
    assert!(page
        .unwrap_err()
        .to_string()
        .contains("--tcp --program minecraft"));
    asked.raw = Some(svrngs_node::lend::Raw::Udp);
    assert!(lend_of(&asked, None, terms).is_err());
    asked.raw = Some(svrngs_node::lend::Raw::Tcp);
    assert!(lend_of(&asked, None, terms).is_ok());
}

/// **A `sends:` the door can't hold can't be written** (CONTRACTS §6.2): GET, bad methods or paths, kept paths, or
/// beside `carries:`, refused where read.
#[test]
fn a_group_s_sends_row_says_only_what_the_door_holds() {
    let one = "sends one method that writes";
    for (word, text, named) in [
        (
            "notes",
            "- notes sends: GET /export",
            "`notes sends: GET /export` sends one method",
        ),
        ("notes", "- notes sends: OPTIONS /export", one),
        ("notes", "- notes sends: POST /v1/%65mbeddings", one),
        ("notes", "- notes sends: POST /v1//embeddings", one),
        ("notes", "- notes sends: POST /v1/embeddings/", one),
        ("notes", "- notes sends: POST /v1/../admin", one),
        ("notes", "- notes sends: POST /v1/embeddings?x=1", one),
        ("notes", "- notes sends: POST v1/embeddings", one),
        (
            "notes",
            "- notes keeps: /admin\n- notes sends: POST /admin/users",
            "`notes sends: POST /admin/users` sends to a path its keeps: holds back",
        ),
        (
            "llama-server",
            "- llama-server sends: DELETE /slots/0",
            "sends to a path its keeps: holds back",
        ),
        (
            "notes",
            "- notes sends: POST /notes\n- notes carries: tcp",
            "`carries:` lends notes as bytes",
        ),
    ] {
        let said = refused(word, text);
        assert!(
            said.as_deref().is_some_and(|s| s.contains(named)),
            "{text:?}: {said:?}"
        );
    }
    assert_eq!(refused("notes", "- notes sends: PUT /notes/today"), None);
    assert_eq!(
        refused("llama-server", "- llama-server sends: POST /v1/rerank"),
        None,
        "a group's file adds a send to what ships"
    );
}

/// **A lend keeps the sends its terms say, as a page's alone** (CONTRACTS §2): shipped and group rows kept in its
/// declaration; the yes is the caller's.
#[test]
fn a_lend_keeps_the_sends_its_terms_say() {
    let root = tempfile::tempdir().unwrap();
    let mut asked = share(8080);
    asked.kind = Some(program("llama-server"));
    let lend = lend_of(&asked, None, "- llama-server sends: POST /v1/rerank").unwrap();
    svrngs_node::lend::declare(root.path(), &lend, None).unwrap();
    let read = svrngs_node::lend::read(root.path(), &lend.name)
        .unwrap()
        .unwrap();
    let rows: Vec<&str> = read.terms.sends.iter().map(|s| s.as_str()).collect();
    let shipped = ["POST /v1/embeddings", "POST /v1/chat/completions"];
    assert_eq!(rows, [&shipped[..], &["POST /v1/rerank"]].concat());
    asked.raw = Some(svrngs_node::lend::Raw::Tcp);
    assert!(lend_of(&asked, None, "").unwrap().terms.sends.is_empty());
}
