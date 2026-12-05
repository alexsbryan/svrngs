//! A lend's tile on the wire (door/tile.rs): its program asked for its
//! look, as nobody, by a list of what the group lends that is drawn, this
//! computer's own or a member's, and by no list only read.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex};

use super::{actor_of, lend, signing, Person, Roster};
use super::{ask, on_wire, timing, Browser, NS};

/// A stand-in for a program on `listener` saying its own look: each
/// request's head kept, and each answered `reply` whole, or, with none,
/// held open and never answered.
fn tile_stand_in(
    listener: std::net::TcpListener,
    reply: Option<String>,
) -> Arc<Mutex<Vec<String>>> {
    let heads = Arc::<Mutex<Vec<String>>>::default();
    let kept = Arc::clone(&heads);
    std::thread::spawn(move || {
        for sock in listener.incoming().flatten() {
            let (kept, reply) = (Arc::clone(&kept), reply.clone());
            std::thread::spawn(move || {
                let (mut head, mut lines) = (String::new(), std::io::BufReader::new(&sock));
                while !head.ends_with("\r\n\r\n") && lines.read_line(&mut head).unwrap_or(0) > 0 {}
                if head.is_empty() {
                    // The door's dial that asks whether it is running.
                    return;
                }
                kept.lock().unwrap().push(head);
                match reply {
                    Some(reply) => drop((&sock).write_all(reply.as_bytes())),
                    None => std::thread::sleep(timing::HANG_GUARD),
                }
            });
        }
    });
    heads
}

/// **A lend's program says its own look, asked as nobody, and only for a
/// lend its asker sees** (door/tile.rs `wear`, `said`; DESIGN §3, "the
/// index"): Sam lends ports to his group whose programs each answer
/// `/.well-known/svrngs-tile` their own way, and one to another group.
/// His home page's list of the group's lends has shelf wear its program's
/// line and title under his file's color, which wins key by key; and wear
/// none for a 404, an HTML page, a 500, a redirect, a body past 1 KiB or
/// no answer in time, the list answered all the same. Each program was
/// asked once, with a `Host` naming the address its approval names and no
/// other header, never an `x-svrngs-*` one nor who is looking; a held
/// lend's program, one whose approval names a program that isn't there,
/// never; nor that of `away`, a lend this list doesn't show. Planted, each
/// watched failing: bound.rs `bound` not judging what answers (held's
/// asked); an `x-svrngs-key` sent with the ask; `worn` wearing the
/// program's key over its lender's; `Asking::lent` wearing every lend
/// before the group filters them (away's asked).
#[tokio::test]
async fn a_lend_s_program_says_its_own_look_asked_as_nobody() {
    let dir = tempfile::tempdir().unwrap();
    let sam = on_wire::start(2, dir.path()).await;
    let people = [(Person::parse("sam").unwrap(), vec![actor_of(&signing(2))])];
    let seed = Roster::new(people.into_iter().collect());
    sam.rail().set_seed(NS, &seed).unwrap();
    let at = lend::lends_dir(dir.path());
    std::fs::create_dir_all(&at).unwrap();
    let ok = |body: &str, kind: &str| {
        let length = body.len();
        let head = format!("HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
        Some(head + body)
    };
    let status = |line: &str| {
        Some(format!(
            "HTTP/1.1 {line}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        ))
    };
    let says = "color plum\nline from the program\ntitle record shop\n";
    let big = format!("line {}\n", "a".repeat(1100));
    let programs = [
        ("shelf", ok(says, "text/plain; charset=utf-8"), NS, true),
        ("gone", status("404 Not Found"), NS, true),
        ("html", ok(says, "text/html"), NS, true),
        ("broke", status("500 Oops"), NS, true),
        ("moved", status("302 Found\r\nLocation: /login"), NS, true),
        ("big", ok(&big, "text/plain"), NS, true),
        ("silent", None, NS, true),
        ("held", ok(says, "text/plain"), NS, false),
        ("away", ok(says, "text/plain"), "elsewhere", true),
    ];
    let mut asked_of = BTreeMap::new();
    for (name, reply, group, approved) in programs {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        asked_of.insert(name, (port, tile_stand_in(listener, reply)));
        on_wire::forward(&sam, port);
        let mut body = serde_json::json!({ "port": port, "kind": "k", "groups": [group] });
        if !approved {
            // An approval of a program that isn't there: held.
            body["approved"] = svrngs_node::node::approved();
        }
        let file = svrngs_node::node::approving(&body);
        std::fs::write(at.join(format!("{name}.json")), file).unwrap();
    }
    std::fs::create_dir_all(dir.path().join("tile")).unwrap();
    std::fs::write(dir.path().join("tile/shelf"), "color pink\n").unwrap();

    let browser = &Browser::of(&sam);
    let home = format!("svrngs.localhost:{}", sam.api_addr().port());
    let own = "Sec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\n";
    let path = format!("/v1/lends?namespace={NS}");
    let listed = ask(browser, "GET", &home, &path, own, "").await.json();
    let worn: BTreeMap<_, _> = (listed["lent"].as_array().unwrap().iter())
        .map(|l| {
            (
                l["name"].as_str().unwrap().to_owned(),
                l.get("tile").cloned(),
            )
        })
        .collect();
    let shelf =
        serde_json::json!({ "color": "pink", "line": "from the program", "title": "record shop" });
    assert_eq!(worn.get("shelf"), Some(&Some(shelf)), "{listed:#}");
    for none in ["gone", "html", "broke", "moved", "big", "silent", "held"] {
        assert_eq!(worn.get(none), Some(&None), "{none} wears none: {listed:#}");
    }
    assert_eq!(worn.get("away"), None, "away isn't listed: {listed:#}");
    for (name, (port, heads)) in &asked_of {
        let heads = heads.lock().unwrap();
        let asked: Vec<_> = (heads.iter())
            .filter(|h| h.starts_with("GET /.well-known/svrngs-tile "))
            .collect();
        if ["held", "away"].contains(name) {
            assert!(
                asked.is_empty(),
                "{name}'s program is never asked: {asked:?}"
            );
            continue;
        }
        assert_eq!(asked.len(), 1, "{name}'s program was asked once: {asked:?}");
        let lines: Vec<_> = (asked[0].trim_end().lines().skip(1))
            .map(str::to_ascii_lowercase)
            .collect();
        let host = format!("host: 127.0.0.1:{port}");
        assert_eq!(lines, [host], "{name} was asked as nobody");
    }
    sam.net().close().await;
}

/// **A member's list that is drawn wears its lender's tiles; one only read
/// asks no program** (door.rs `DRAWN_ROUTE`, `lends`; node.rs
/// `ask_lends`; the tile looks security read, L5): Sam lends shelf, whose
/// program says its look. Alex's home page's list of the group's lends
/// asks Sam's computer at `/lends?drawn`, and shelf wears its tile there,
/// its program asked once. Alex's computer then lists what Sam lends for
/// itself (`Node::lends`), as an app's reads and an open ask it: shelf
/// wears none there, and its program is asked no more. Planted, each
/// watched failing: door.rs `lends` wearing tiles for every ask;
/// `ask_lends` asking `/lends` whatever the list.
#[tokio::test]
async fn a_member_s_drawn_list_wears_the_lender_s_tiles_and_a_read_asks_no_program() {
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, sam) = super::alex_lets_sam_in(alex_dir.path(), sam_dir.path()).await;
    tokio::time::timeout(timing::HANG_GUARD, sam.round())
        .await
        .expect("Sam's computer hears it lets Sam in, inside the hang guard");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let says = "line from the program\n";
    let reply = format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{says}", says.len());
    let heads = tile_stand_in(listener, Some(reply));
    on_wire::forward(&sam, port);
    let at = lend::lends_dir(sam_dir.path());
    std::fs::create_dir_all(&at).unwrap();
    let body = serde_json::json!({ "port": port, "kind": "k", "groups": [NS] });
    std::fs::write(at.join("shelf.json"), svrngs_node::node::approving(&body)).unwrap();
    let asked = || {
        let heads = heads.lock().unwrap();
        (heads.iter())
            .filter(|h| h.starts_with("GET /.well-known/svrngs-tile "))
            .count()
    };

    let browser = &Browser::of(&alex);
    let home = format!("svrngs.localhost:{}", alex.api_addr().port());
    let own = "Sec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\n";
    let path = format!("/v1/lends?namespace={NS}");
    let listed = ask(browser, "GET", &home, &path, own, "").await.json();
    let shelf = (listed["lent"].as_array().unwrap().iter())
        .find(|l| l["name"] == "shelf" && l["person"] == "sam")
        .unwrap_or_else(|| panic!("Sam's shelf is listed: {listed:#}"));
    let worn = serde_json::json!({ "line": "from the program" });
    assert_eq!(shelf["tile"], worn, "drawn, it wears its tile");
    assert_eq!(asked(), 1, "its program was asked once");

    let read = alex.lends().await;
    let shelf = (read.lent.iter())
        .find(|l| l.offered.name.as_str() == "shelf")
        .expect("Sam's shelf, read");
    assert_eq!(shelf.offered.tile, None, "read, it wears none");
    assert_eq!(asked(), 1, "and its program was asked no more");
    alex.net().close().await;
    sam.net().close().await;
}

/// **A lend lent to many groups is asked its look once a page asks what
/// each lends** (surface.rs `lends_each`; SN3 of the tile looks small
/// security read): Sam lends shelf to house and attic, whose program says
/// a line. His home page asks `/v1/lends/each` for both: each group's list
/// has shelf wearing the line, and its program was asked once, never once
/// a group. Planted, watched failing: `told` wearing this computer's lends
/// for each group in turn.
#[tokio::test]
async fn a_lend_in_many_groups_is_asked_its_look_once_for_all_of_them() {
    let dir = tempfile::tempdir().unwrap();
    let sam = on_wire::start(2, dir.path()).await;
    let people = [(Person::parse("sam").unwrap(), vec![actor_of(&signing(2))])];
    let seed = Roster::new(people.into_iter().collect());
    for group in [NS, "attic"] {
        sam.rail().set_seed(group, &seed).unwrap();
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let says = "line from the program\n";
    let reply = format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{says}", says.len());
    let heads = tile_stand_in(listener, Some(reply));
    on_wire::forward(&sam, port);
    let at = lend::lends_dir(dir.path());
    std::fs::create_dir_all(&at).unwrap();
    let body = serde_json::json!({ "port": port, "kind": "k", "groups": [NS, "attic"] });
    std::fs::write(at.join("shelf.json"), svrngs_node::node::approving(&body)).unwrap();

    let browser = &Browser::of(&sam);
    let home = format!("svrngs.localhost:{}", sam.api_addr().port());
    let own = "Sec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\n";
    let path = format!("/v1/lends/each?namespaces={NS},attic");
    let each = ask(browser, "GET", &home, &path, own, "").await.json();
    for group in [NS, "attic"] {
        let shelf = (each[group]["lent"].as_array().unwrap().iter())
            .find(|l| l["name"] == "shelf")
            .unwrap_or_else(|| panic!("{group} lists shelf: {each:#}"));
        let worn = serde_json::json!({ "line": "from the program" });
        assert_eq!(shelf["tile"], worn, "{group}: {each:#}");
    }
    let asked = (heads.lock().unwrap().iter())
        .filter(|h| h.starts_with("GET /.well-known/svrngs-tile "))
        .count();
    assert_eq!(asked, 1, "its program was asked once for both groups");
    sam.net().close().await;
}

/// **A lend is renamed in its file, and nothing else there is lost**
/// (home.rs `change`, door/tile.rs `retitle`; SN4 and SN5 of the tile looks
/// small security read): Sam renames shelf on its row, `POST /lent`. Its
/// file, a script's, its first line led by a byte-order mark and saying a
/// title, keeps the script's line and says the new title once, trimmed,
/// and `/lent` reads it back. A title past 32 characters, and one holding
/// a joiner, is refused in words that say what to change, the file as it
/// was; an empty one takes the title away, the script's line kept. A file
/// that isn't UTF-8, and a symlink a script keeps there, are refused and
/// left as they were; a lend Sam doesn't declare is answered 404, nothing
/// written. Planted, each watched failing: `retitle` not holding a title
/// to `words`; `retitle` keeping a line led by a byte-order mark;
/// `written` reading a file that isn't UTF-8 as empty; `written` following
/// a symlink; an empty title written as a `title` line.
#[tokio::test]
async fn a_lend_is_renamed_in_its_file_and_nothing_else_there_is_lost() {
    let dir = tempfile::tempdir().unwrap();
    let sam = on_wire::start(2, dir.path()).await;
    let at = lend::lends_dir(dir.path());
    std::fs::create_dir_all(&at).unwrap();
    let body = serde_json::json!({ "port": 9, "kind": "k", "groups": [NS] });
    std::fs::write(at.join("shelf.json"), svrngs_node::node::approving(&body)).unwrap();
    let shelf = lend::LendName::parse("shelf").unwrap();
    let file = lend::tile_path(dir.path(), &shelf);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "\u{feff}title old shop\nline from a script\n").unwrap();

    let browser = &Browser::of(&sam);
    let home = format!("svrngs.localhost:{}", sam.api_addr().port());
    let own = "Sec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\n";
    // A change is posted by the home page itself, its Origin said.
    let posted = format!("{own}Origin: http://{home}\r\n");
    let rename = async |lend: &str, title: &str| {
        let to = serde_json::json!({ "lend": lend, "to": { "title": title } });
        ask(browser, "POST", &home, "/lent", &posted, &to.to_string()).await
    };
    let kept = || std::fs::read(&file).unwrap();
    let renamed = rename("shelf", "  record shop ").await;
    assert_eq!(renamed.status, 204, "{}", renamed.body);
    let titled = b"line from a script\ntitle record shop\n".to_vec();
    assert_eq!(kept(), titled, "the script's line kept, one title");
    let listed = ask(browser, "GET", &home, "/lent", own, "").await.json();
    let read = serde_json::json!({ "line": "from a script", "title": "record shop" });
    assert_eq!(listed["lent"][0]["tile"], read, "{listed:#}");

    let refused = [
        ("a".repeat(33), "at most 32 characters"),
        ("👩\u{200d}💻 lab".to_string(), "a joined emoji"),
    ];
    for (title, says) in refused {
        let refused = rename("shelf", &title).await;
        assert_eq!(refused.status, 400, "{title}: {}", refused.body);
        assert!(refused.body.contains(says), "{title}: {}", refused.body);
        assert_eq!(kept(), titled, "{title}: the file as it was");
    }
    let emptied = rename("shelf", "").await;
    assert_eq!(emptied.status, 204, "{}", emptied.body);
    assert_eq!(kept(), b"line from a script\n", "its title taken away");

    std::fs::write(&file, b"line \xff\ntitle old shop\n").unwrap();
    let unread = rename("shelf", "record shop").await;
    assert_eq!(unread.status, 400, "{}", unread.body);
    assert!(
        unread.body.contains("isn’t a file of text"),
        "{}",
        unread.body
    );
    assert_eq!(
        kept(),
        b"line \xff\ntitle old shop\n",
        "not UTF-8, left as it was"
    );
    #[cfg(unix)]
    {
        let script = dir.path().join("now-playing");
        std::fs::write(&script, "line kept by a script\n").unwrap();
        std::fs::remove_file(&file).unwrap();
        std::os::unix::fs::symlink(&script, &file).unwrap();
        let linked = rename("shelf", "record shop").await;
        assert_eq!(linked.status, 400, "{}", linked.body);
        let still = std::fs::symlink_metadata(&file).unwrap();
        assert!(still.file_type().is_symlink(), "the script's link left");
        let said = std::fs::read_to_string(&script).unwrap();
        assert_eq!(
            said, "line kept by a script\n",
            "what it links to, as it was"
        );
    }
    let none = rename("pad", "record shop").await;
    assert_eq!(none.status, 404, "{}", none.body);
    let pad = lend::LendName::parse("pad").unwrap();
    assert!(
        !lend::tile_path(dir.path(), &pad).exists(),
        "nothing written"
    );
    sam.net().close().await;
}
