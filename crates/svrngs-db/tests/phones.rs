//! A phone's write (APP_STATE.md §4 "Phones"; MAGNETS_BUILD S2): prepared by a computer keeping none, signed by the
//! phone's signer, applied as carried.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use svrngs_core::pass::{Label, Pass};
use svrngs_core::set::site;
use svrngs_db::{Asked, Binds, Db, Seq, Set, SigningKey, States, Took};

use set::change::{self, Value as Sql};
// The phone's signer, the page's file compiled here, formatted by its own
// crate's rustfmt.toml.
#[path = "../../../web/src/set.rs"]
#[allow(dead_code)]
#[rustfmt::skip]
mod set;

const SCHEMA: &str = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT, col TEXT DEFAULT 'todo');\n\
    CREATE TABLE seats (row INTEGER NOT NULL, seat INTEGER NOT NULL, who TEXT, PRIMARY KEY (seat, row));\n\
    CREATE TABLE claims (person_key TEXT NOT NULL, item TEXT NOT NULL, note TEXT, PRIMARY KEY (person_key, item)) STRICT;\n";

/// The board's database on the computer of the key `[key; 32]`, in a
/// directory of its own.
fn board(key: u8) -> (tempfile::TempDir, Arc<Db>) {
    let dir = tempfile::tempdir().unwrap();
    let states = States::new(dir.path(), SigningKey::from_bytes(&[key; 32]));
    (dir, states.open("g", "board", Some(SCHEMA)).unwrap())
}

/// The keys every copy here binds: every test key's.
fn bound() -> Binds {
    let keys = (0..=255).map(|n| svrngs_core::actor_of(&SigningKey::from_bytes(&[n; 32])));
    Binds::new(keys.map(|k| (k.clone(), k, false)), 4 << 20)
}

/// Bo's phone: its key, `[7; 32]`, and its device.
fn bo() -> (SigningKey, String) {
    let key = SigningKey::from_bytes(&[7; 32]);
    let device = svrngs_core::actor_of(&key);
    (key, device)
}

/// Bo's open's approver, `[8; 32]`.
fn approver() -> SigningKey {
    SigningKey::from_bytes(&[8; 32])
}

/// The pass Bo's phone signed for his open of Board in `g`, naming its
/// approver, lapsing at `until`, as hand.js signs one (web/src/lib.rs
/// `pass`).
fn pass_until(until: i64) -> Pass {
    let (app, approver) = (Label::carried("board", "g"), svrngs_core::actor_of(&approver()));
    Pass::approvable(&bo().0, &"h".repeat(64), (app, vec![]), until, Some(approver))
}

/// Bo's phone's signer's store: its id, and the seq it last signed at each
/// computer, its home there, as web/sign.js keeps them in one record.
#[derive(Default)]
struct Store {
    id: [u8; 16],
    counts: BTreeMap<String, u64>,
}

thread_local! {
    /// Bo's phone's signer's store in this test, its id `[7; 16]` until a
    /// test clears it.
    static STORE: RefCell<Store> = RefCell::new(Store { id: [7; 16], ..Store::default() });
}

/// What Bo's phone's signer is asked for `ops`, per a prepare's `answer`, under his open's pass, stamped 1,000, at the
/// place it picks.
fn asked(ops: &Value, answer: &Value) -> set::Asked {
    let text = |f: &str| answer[f].as_str().unwrap().to_owned();
    let (group, app, ops) = ("g".into(), "board".into(), ops.clone());
    let (store, seq) = STORE.with_borrow(|s| (s.id, s.counts.get(&text("by")).copied().unwrap_or(0) + 1));
    set::Asked {
        group,
        app,
        ops,
        prepared: text("prepared"),
        by: text("by"),
        sig: text("sig"),
        pass: pass_until(2_000_000_000).encode(),
        ts: 1_000,
        store,
        seq,
    }
}

/// The set Bo's phone's signer makes for `asked`, signed by its open's approver, as base64 postcard; or its words for
/// why not.
fn signed(asked: &set::Asked) -> Result<String, String> {
    let label = Label::carried("board", "g").to_string();
    let (message, set, _) = set::signed(&label, asked)?.ok_or("no set: it changes nothing")?;
    STORE.with_borrow_mut(|s| s.counts.insert(asked.by.clone(), asked.seq));
    Ok(set::sealed(&set, &svrngs_core::sign_message(&approver(), &message)).unwrap())
}

/// `ops`, prepared on `db` for Bo's phone and signed there.
fn prepared(db: &Db, ops: &Value) -> String {
    signed(&asked(ops, &db.prepare(ops, (&bo().1, &bound())).unwrap())).unwrap()
}

/// `card` inserted, as [`prepared`].
fn card(db: &Db, card: &str) -> String {
    prepared(
        db,
        &json!([{ "insert": "cards", "row": { "id": card, "title": card } }]),
    )
}

/// `set` carried to `db` as its route takes one, `{carry}`: how it ended.
fn carry(db: &Db, set: &str) -> Took {
    let Ok(Asked::Carry(set)) = svrngs_db::asked(&json!({ "carry": set })) else {
        panic!("{set} is no carry")
    };
    db.carry(set, &bound()).unwrap()
}

/// The site of the carried `set`.
fn site_of(set: &str) -> [u8; 16] {
    let set: Set = postcard::from_bytes(&STANDARD.decode(set).unwrap()).unwrap();
    site("g", "board", set.head.device.as_str(), &set.head.nonce)
}

/// Every row of `cards`, by id.
fn cards(db: &Db) -> Value {
    json!(db.read("SELECT id, title FROM cards ORDER BY id", &[]).unwrap())["rows"].clone()
}

/// **A computer prepares a phone's write and keeps none of it** (§4 "Phones" step 1), spending no version. Plant: the
/// prepare committing its transaction.
#[test]
fn a_computer_prepares_a_phone_s_write_and_keeps_none_of_it() {
    let (_dir, db) = board(1);
    let milk = json!([{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }]);
    assert_eq!(db.write(&milk, &bound()).unwrap().1.map(|s| s.get()), Some(1));
    let ops = json!([
        { "update": "cards", "key": { "id": "c1" }, "set": { "title": "eggs" } },
        { "insert": "cards", "row": { "id": "c2", "title": "jam" } },
    ]);
    let answer = db.prepare(&ops, (&bo().1, &bound())).unwrap();
    let (text, by, sig) = (answer["prepared"].as_str().unwrap(), &answer["by"], &answer["sig"]);
    assert_eq!(by, &json!(svrngs_core::actor_of(&SigningKey::from_bytes(&[1; 32]))));
    let message = svrngs_core::set::prepared("g", "board", text);
    assert!(svrngs_core::verify_hex(
        by.as_str().unwrap(),
        &message,
        sig.as_str().unwrap()
    ));
    let prepared: Value = serde_json::from_str(text).unwrap();
    assert_eq!(prepared["ops"], ops);
    assert_eq!(
        prepared["keys"],
        json!({ "cards": ["id"], "claims": ["person_key", "item"], "seats": ["seat", "row"] })
    );
    assert_eq!(prepared["count"], 2);
    assert_eq!(
        prepared["stands"],
        json!([{ "id": "c1", "title": "milk", "col": null }, null]),
        "as they stood"
    );
    assert!(
        prepared.get("seq").is_none() && prepared.get("epoch").is_none(),
        "no place: the phone's signer picks it"
    );
    assert_eq!(prepared["schema"].as_str().unwrap().len(), 44, "a hash, in base64");
    assert_eq!(
        cards(&db),
        json!([{ "id": "c1", "title": "milk" }]),
        "nothing of it kept"
    );
    let tea = json!([{ "insert": "cards", "row": { "id": "c3", "title": "tea" } }]);
    assert_eq!(
        db.write(&tea, &bound()).unwrap().1.map(|s| s.get()),
        Some(2),
        "no version spent"
    );
}

/// **Every prepare is signed and checked, a no-op too** (invariants-2026-11-22/ ch. 4): an empty insert is refused, not
/// lost. Plant: no-op skips checks.
#[test]
fn every_prepare_is_signed_and_checked_one_that_changes_nothing_too() {
    let (_dir, ana) = board(1);
    let milk = json!([{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }]);
    ana.write(&milk, &bound()).unwrap();
    let same = json!([{ "update": "cards", "key": { "id": "c1" }, "set": { "title": "milk" } }]);
    let answer = ana.prepare(&same, (&bo().1, &bound())).unwrap();
    let label = Label::carried("board", "g").to_string();
    let text: Value = serde_json::from_str(answer["prepared"].as_str().unwrap()).unwrap();
    let rows: Vec<change::Change> =
        postcard::from_bytes(&STANDARD.decode(text["changes"].as_str().unwrap()).unwrap()).unwrap();
    assert!(rows.is_empty(), "no change row");
    assert_eq!(text["count"], json!(1), "its count");
    assert_eq!(
        set::signed(&label, &asked(&same, &answer)),
        Ok(None),
        "checked, and no set"
    );

    // An insert whose rows came back empty, signed as Ana's computer signs.
    let jam = json!([{ "insert": "cards", "row": { "id": "c2", "title": "jam" } }]);
    let mut lost = text.clone();
    lost["ops"] = jam.clone();
    lost["stands"] = json!([null]);
    let lost = lost.to_string();
    let sig = svrngs_core::sign_message(
        &SigningKey::from_bytes(&[1; 32]),
        &svrngs_core::set::prepared("g", "board", &lost),
    );
    let refused = set::signed(
        &label,
        &set::Asked {
            prepared: lost,
            sig,
            ..asked(&jam, &answer)
        },
    );
    let words = "This phone didn’t sign board’s write, since the computer left out a change it asked for. Try again, or open it through another computer.";
    assert_eq!(refused, Err(words.into()), "every effect missing");
}

/// **A phone signs only what its page asked** (§4 "Phones" step 2; W3): each lie a computer could tell is refused
/// whole. Plants: no-op or value unread.
#[test]
fn a_phone_signs_only_what_its_page_asked() {
    let (_dir, ana) = board(1);
    let both = json!([
        { "insert": "cards", "row": { "id": "c1", "title": "milk" } },
        { "insert": "cards", "row": { "id": "c3", "title": "tea" } },
    ]);
    ana.write(&both, &bound()).unwrap();
    let ops = json!([
        { "update": "cards", "key": { "id": "c1" }, "set": { "title": "eggs" } },
        { "insert": "cards", "row": { "id": "c2", "title": "jam" } },
        { "delete": "cards", "key": { "id": "c3" } },
        { "update": "cards", "key": { "id": "c1" }, "set": { "col": null } },
    ]);
    let answer = ana.prepare(&ops, (&bo().1, &bound())).unwrap();
    let honest = asked(&ops, &answer);
    let set = signed(&honest).expect("the batch as its page asked it");
    assert_eq!(carry(&ana, &set), Took::Taken);
    assert_eq!(
        cards(&ana),
        json!([{ "id": "c1", "title": "eggs" }, { "id": "c2", "title": "jam" }])
    );

    // A computer's lie, signed as Ana's computer signs a prepare: its text
    // with its changes rewritten by `lie`.
    let lied = |lie: &dyn Fn(&mut Vec<change::Change>)| {
        let mut text: Value = serde_json::from_str(&honest.prepared).unwrap();
        let bytes = STANDARD.decode(text["changes"].as_str().unwrap()).unwrap();
        let mut rows: Vec<change::Change> = postcard::from_bytes(&bytes).unwrap();
        lie(&mut rows);
        text["changes"] = STANDARD.encode(postcard::to_allocvec(&rows).unwrap()).into();
        let text = text.to_string();
        let sig = svrngs_core::sign_message(
            &SigningKey::from_bytes(&[1; 32]),
            &svrngs_core::set::prepared("g", "board", &text),
        );
        signed(&set::Asked {
            prepared: text,
            sig,
            ..asked(&ops, &answer)
        })
    };
    let jam = |c: &change::Change| c.val == Sql::Text("jam".into());
    let missing = lied(&|rows| {
        let pk = rows.iter().find(|c| jam(c)).unwrap().pk.clone();
        rows.retain(|c| c.pk != pk);
    });
    let words = "This phone didn’t sign board’s write, since the computer left out a change it asked for. Try again, or open it through another computer.";
    assert_eq!(missing, Err(words.into()), "one effect deliberately missing");
    let ham = lied(&|rows| {
        rows.iter_mut()
            .filter(|c| jam(c))
            .for_each(|c| c.val = Sql::Text("ham".into()))
    });
    assert!(
        ham.unwrap_err().contains("a change it didn’t ask for"),
        "a value the page didn't ask"
    );
    let other = signed(&set::Asked {
        ops: json!([ops[0]]),
        ..asked(&ops, &answer)
    });
    assert!(other.unwrap_err().contains("other ops than it asked"));
    let unsigned = signed(&set::Asked {
        by: bo().1,
        ..asked(&ops, &answer)
    });
    assert!(unsigned.unwrap_err().contains("isn’t a computer’s prepare"));
    let elsewhere = set::signed(&Label::carried("magnets", "g").to_string(), &honest);
    assert!(
        elsewhere.unwrap_err().contains("isn’t a computer’s prepare"),
        "another app's page"
    );
}

/// **A phone reads a write-form value as its computer does** (form.rs `value`): a BLOB is `{base64}` alone. Plant: the
/// phone's own looser reader.
#[test]
fn a_phone_reads_a_value_as_its_computer_does() {
    let (_dir, ana) = board(1);
    let blob = |v: Value| json!([{ "insert": "cards", "row": { "id": "b", "title": v } }]);
    let one = blob(json!({ "base64": "AQ==" }));
    let two = blob(json!({ "base64": "AQ==", "also": 1 }));
    let refused = ana.prepare(&two, (&bo().1, &bound()));
    assert!(matches!(refused, Err(svrngs_db::Refused::Form(_))), "{refused:?}");
    let answer = ana.prepare(&one, (&bo().1, &bound())).unwrap();
    signed(&asked(&one, &answer)).expect("a BLOB as the write form writes one");
    // Her prepare of the BLOB, its ops `two`, signed as her computer signs one.
    let mut text: Value = serde_json::from_str(answer["prepared"].as_str().unwrap()).unwrap();
    text["ops"] = two.clone();
    let text = text.to_string();
    let ana_s = SigningKey::from_bytes(&[1; 32]);
    let sig = svrngs_core::sign_message(&ana_s, &svrngs_core::set::prepared("g", "board", &text));
    let read = signed(&set::Asked {
        ops: two.clone(),
        prepared: text,
        sig,
        ..asked(&one, &answer)
    });
    assert!(
        read.unwrap_err().contains("other ops than it asked"),
        "a value no computer would write"
    );
}

/// **A phone's set is applied as carried, never moving a mark past a gap** (§4 "Phones" step 3). Plants: carry ignores
/// bindings; a retry taken as a twin.
#[test]
fn a_phone_s_set_is_applied_as_carried_never_past_a_gap() {
    let ((_a, ana), (_b, ben)) = (board(1), board(2));
    let milk = card(&ana, "milk");
    assert_eq!(carry(&ana, &milk), Took::Taken);
    let jam = card(&ana, "jam");
    assert_eq!(carry(&ben, &jam), Took::Taken);
    assert_eq!(cards(&ben), json!([{ "id": "jam", "title": "jam" }]));
    let (ask, bo) = (ben.ask().unwrap(), site_of(&milk));
    assert_eq!(ask.marks.get(&bo), None, "no mark past the gap");
    assert!(ask.haves.contains(&(bo, Seq::new(2).unwrap())), "counted above it");
    assert_eq!(carry(&ben, &milk), Took::Taken);
    assert_eq!(ben.ask().unwrap().marks[&bo].get(), 2, "the gap filled");
    assert_eq!(carry(&ben, &milk), Took::Held, "a retry's same bytes, held");
    assert_eq!(cards(&ben).as_array().unwrap().len(), 2);
}

/// **A computer switch after apply, before reply, leaves one set at that seq** (APP_STATE §11 W3), for an honest
/// signer. Plant: a retry taken as a twin.
#[test]
fn a_switch_of_computers_after_apply_ends_with_one_set_at_that_seq() {
    let ((_a, ana), (_b, ben)) = (board(1), board(2));
    let milk = card(&ana, "milk");
    assert_eq!(carry(&ana, &milk), Took::Taken, "applied; its answer lost");
    assert_eq!(
        carry(&ben, &milk),
        Took::Taken,
        "the same bytes, through Ben's computer"
    );
    for (from, to) in [(&ana, &ben), (&ben, &ana), (&ana, &ben)] {
        to.ingest(&from.missing(&to.ask().unwrap(), 4 << 20).unwrap(), &bound(), None)
            .unwrap();
    }
    for db in [&ana, &ben] {
        let ask = db.ask().unwrap();
        assert_eq!(
            cards(db),
            json!([{ "id": "milk", "title": "milk" }]),
            "the write present"
        );
        assert_eq!(ask.marks[&site_of(&milk)].get(), 1);
        assert!(ask.twins.is_empty(), "one set at that seq: {:?}", ask.twins);
        assert_eq!(carry(db, &milk), Took::Held);
    }
}

/// The board on the computer of `[key; 32]` made synced, as the computer
/// that carries its schema makes it, so its copy is an established one.
fn root(key: u8) -> (tempfile::TempDir, Arc<Db>) {
    let dir = tempfile::tempdir().unwrap();
    let states = States::new(dir.path(), SigningKey::from_bytes(&[key; 32]));
    (dir, states.carry("g", "board", SCHEMA).unwrap())
}

/// The device of the key `[key; 32]`.
fn device(key: u8) -> svrngs_db::Device {
    svrngs_db::Device::parse(&svrngs_core::actor_of(&SigningKey::from_bytes(&[key; 32]))).unwrap()
}

/// `to` takes `from`'s full call, as the round has it from `from`'s
/// computer.
fn call(from: &Db, (to, by): (&Db, u8)) {
    let call = from.missing(&to.ask().unwrap(), 4 << 20).unwrap();
    to.ingest(&call, &bound(), Some(&device(by))).unwrap();
}

/// **A phone's site is vouched for by its home** (sync-simplify-2026-11-22/ ch. 4), so a pruned gap closes. Plant: the
/// word trusted from its device only.
#[test]
fn a_phone_s_site_is_vouched_for_by_its_home() {
    let ((_a, ana), (_b, ben)) = (root(1), root(2));
    ana.write(
        &json!([{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }]),
        &bound(),
    )
    .unwrap();
    let mut nonce = [0; 16];
    let mut versions = Vec::new();
    for title in ["eggs", "jam"] {
        let set = prepared(
            &ana,
            &json!([{ "update": "cards", "key": { "id": "c1" }, "set": { "title": title } }]),
        );
        nonce = postcard::from_bytes::<Set>(&STANDARD.decode(&set).unwrap())
            .unwrap()
            .head
            .nonce;
        assert_eq!(carry(&ana, &set), Took::Taken);
        versions.push(set);
    }
    let jam = json!([{ "id": "c1", "title": "jam" }]);
    assert_eq!(cards(&ana), jam);
    call(&ana, (&ben, 1));
    let (ask, bo) = (ben.ask().unwrap(), site("g", "board", &bo().1, &nonce));
    assert_eq!(cards(&ben), jam, "the second set alone, the first outranked");
    assert_eq!(
        ask.marks.get(&bo).map(|m| m.get()),
        Some(2),
        "the gap closed on the home's call"
    );
    assert!(ask.haves.is_empty(), "nothing kept above a gap: {:?}", ask.haves);
    for db in [&ana, &ben] {
        assert_eq!(
            carry(db, &versions[0]),
            Took::Unconfirmed,
            "an old mark is not a receipt"
        );
        assert_eq!(carry(db, &versions[1]), Took::Held, "the surviving signature is known");
        assert_eq!(cards(db), jam, "a retry cannot undo the newer value");
    }

    let set = prepared(
        &ana,
        &json!([{ "update": "cards", "key": { "id": "c1" }, "set": { "title": "tea" } }]),
    );
    let mut moved: Set = postcard::from_bytes(&STANDARD.decode(&set).unwrap()).unwrap();
    moved.phone.as_mut().unwrap().home = device(2);
    let moved = STANDARD.encode(postcard::to_allocvec(&moved).unwrap());
    assert_eq!(
        carry(&ben, &moved),
        Took::NotItsDevice,
        "a home its nonce isn't derived from"
    );
}

/// **A phone's signer picks each place: none left unfilled, none signed twice** (invariants ch. 5). Plant: wire.rs
/// `nonce` from the home alone (a twin).
#[test]
fn a_phone_s_signer_picks_each_place_so_none_is_left_unfilled_or_signed_twice() {
    let (_dir, ana) = board(1);
    let card = |card: &str| json!([{ "insert": "cards", "row": { "id": card, "title": card } }]);
    let [milk, _closed, jam] =
        ["milk", "tea", "jam"].map(|c| (card(c), ana.prepare(&card(c), (&bo().1, &bound())).unwrap()));
    let jam = signed(&asked(&jam.0, &jam.1)).unwrap();
    let milk = signed(&asked(&milk.0, &milk.1)).unwrap();
    let seq = |set: &str| {
        postcard::from_bytes::<Set>(&STANDARD.decode(set).unwrap())
            .unwrap()
            .head
            .seq
            .get()
    };
    assert_eq!((seq(&jam), seq(&milk)), (1, 2), "in the order signed");
    assert_eq!(carry(&ana, &milk), Took::Taken);
    assert_eq!(carry(&ana, &jam), Took::Taken);
    let (ask, site) = (ana.ask().unwrap(), site_of(&jam));
    assert_eq!(ask.marks.get(&site).map(|m| m.get()), Some(2));
    assert!(ask.haves.is_empty(), "no place left unfilled: {:?}", ask.haves);

    STORE.with_borrow_mut(|s| {
        *s = Store {
            id: [9; 16],
            ..Store::default()
        }
    });
    let pie = card("pie");
    let pie = signed(&asked(&pie, &ana.prepare(&pie, (&bo().1, &bound())).unwrap())).unwrap();
    assert_eq!(seq(&pie), 1, "the cleared store's first");
    assert_ne!(site_of(&pie), site, "a site of its own");
    assert_eq!(carry(&ana, &pie), Took::Taken, "no twin");
    assert_eq!(cards(&ana).as_array().unwrap().len(), 3);
}

/// **A phone's prepare refuses an owned row not its person's, as a write does** (APP_STATE §4), before signing. Plant:
/// the prepare judging no owned row.
#[test]
fn a_phone_s_prepare_refuses_another_s_owned_row() {
    let (_dir, ana) = board(1);
    let claim = |person: &str| json!([{ "insert": "claims", "row": { "person_key": person, "item": "ice" } }]);
    let anas = svrngs_core::actor_of(&SigningKey::from_bytes(&[1; 32]));
    let refused = ana.prepare(&claim(&anas), (&bo().1, &bound()));
    assert_eq!(refused.unwrap_err(), svrngs_db::Refused::NotYours("claims".into()));
    let set = prepared(&ana, &claim(&bo().1));
    assert_eq!(carry(&ana, &set), Took::Taken, "his own row, taken at apply");
}

/// **A phone's set holds only under its open's pass** (HOLDER_APPROVAL §2 rule 4). Plants in `Phoned::signer`: pass
/// signature, app, lapse, signer unread.
#[test]
fn a_phone_s_set_holds_only_under_its_open_s_pass() {
    let (_dir, ana) = board(1);
    let ops = json!([{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }]);
    let answer = ana.prepare(&ops, (&bo().1, &bound())).unwrap();
    let refused = |asked: set::Asked| signed(&asked).unwrap_err();
    let holds = "This phone didn’t sign board’s write, since its open’s pass doesn’t hold. Try again, or open it through another computer.";
    let mut forged = pass_until(2_000_000_000);
    forged.person = svrngs_core::actor_of(&SigningKey::from_bytes(&[9; 32]));
    let pass = forged.encode();
    assert_eq!(
        refused(set::Asked {
            pass,
            ..asked(&ops, &answer)
        }),
        holds,
        "a pass its person didn't sign"
    );
    let (magnets, approver) = (Label::carried("magnets", "g"), svrngs_core::actor_of(&approver()));
    let other = Pass::approvable(
        &bo().0,
        &"h".repeat(64),
        (magnets, vec![]),
        2_000_000_000,
        Some(approver),
    );
    let pass = other.encode();
    assert_eq!(
        refused(set::Asked {
            pass,
            ..asked(&ops, &answer)
        }),
        holds,
        "another app's pass"
    );
    let late = set::Asked {
        ts: 2_000_000_001,
        ..asked(&ops, &answer)
    };
    assert_eq!(refused(late), holds, "a stamp past its lapse");

    let label = Label::carried("board", "g").to_string();
    let (message, set, _) = set::signed(&label, &asked(&ops, &answer)).unwrap().unwrap();
    let by_device = set::sealed(&set, &svrngs_core::sign_message(&bo().0, &message)).unwrap();
    assert_eq!(
        carry(&ana, &by_device),
        Took::NotItsDevice,
        "signed by his device, not its approver"
    );
    assert_eq!(carry(&ana, &signed(&asked(&ops, &answer)).unwrap()), Took::Taken);
}

/// **A phone signs a write as its ops leave the rows, in order** (W1: 1 in 5 honest writes refused). Plants
/// (web/src/set.rs): update as insert; no check.
#[test]
fn a_phone_signs_a_write_as_its_ops_leave_the_rows() {
    let (_dir, ana) = board(1);
    ana.write(
        &json!([{ "insert": "cards", "row": { "id": "c3", "title": "tea" } }]),
        &bound(),
    )
    .unwrap();
    let ops = json!([
        { "update": "cards", "key": { "id": "c9" }, "set": { "title": "nobody" } },
        { "insert": "cards", "row": { "id": "c1", "title": "milk" } },
        { "update": "cards", "key": { "id": "c1" }, "set": { "title": "eggs" } },
        { "delete": "cards", "key": { "id": "c3" } },
        { "insert": "cards", "row": { "id": "c3", "title": "jam" } },
        { "update": "cards", "key": { "id": "c3" }, "set": { "col": "a" } },
        { "update": "cards", "key": { "id": "c3" }, "set": { "col": "b" } },
    ]);
    let set = prepared(&ana, &ops);
    assert_eq!(carry(&ana, &set), Took::Taken);
    let all = json!(ana.read("SELECT id, title, col FROM cards ORDER BY id", &[]).unwrap())["rows"].clone();
    assert_eq!(
        all,
        json!([{ "id": "c1", "title": "eggs", "col": null }, { "id": "c3", "title": "jam", "col": "b" }])
    );
}

/// `answer` with its text and change rows rewritten by `lie` and re-signed as Ana's: a bad-faith computer between a
/// phone and its group.
fn forged(answer: &Value, lie: &dyn Fn(&mut Value, &mut Vec<change::Change>)) -> Value {
    let mut text: Value = serde_json::from_str(answer["prepared"].as_str().unwrap()).unwrap();
    let mut rows: Vec<change::Change> =
        postcard::from_bytes(&STANDARD.decode(text["changes"].as_str().unwrap()).unwrap()).unwrap();
    lie(&mut text, &mut rows);
    text["changes"] = STANDARD.encode(postcard::to_allocvec(&rows).unwrap()).into();
    let text = text.to_string();
    let sig = svrngs_core::sign_message(
        &SigningKey::from_bytes(&[1; 32]),
        &svrngs_core::set::prepared("g", "board", &text),
    );
    json!({ "prepared": text, "by": answer["by"], "sig": sig })
}

/// **Every effect a phone signs follows from its own ops** (security-review-2026-11-23/, H1). Plants: the review's P1
/// and P2, signed and taken.
#[test]
fn every_effect_a_phone_signs_follows_from_its_own_ops() {
    let (_dir, ana) = board(1);
    let mine = bo().1;
    ana.write(
        &json!([{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }]),
        &bound(),
    )
    .unwrap();
    let claim = json!([{ "insert": "claims", "row": { "person_key": mine, "item": "ice", "note": "a bag" } }]);
    assert_eq!(carry(&ana, &prepared(&ana, &claim)), Took::Taken);
    let card = json!([{ "update": "cards", "key": { "id": "c1" }, "set": { "title": "eggs" } }]);
    let note = json!([{ "update": "claims", "key": { "person_key": mine, "item": "ice" }, "set": { "note": "two" } }]);
    let past = |c: &mut change::Change| c.col_version = (1 << 52) + 1;
    type Lie = Box<dyn Fn(&mut Value, &mut Vec<change::Change>)>;
    let lies: [(&str, Lie); 4] = [
        (
            "its delete",
            Box::new(|text, rows| {
                text["stands"] = json!([null]);
                (rows[0].cid, rows[0].cl, rows[0].col_version) = ("-1".into(), 2, 2);
            }),
        ),
        (
            "a column it doesn't name",
            Box::new(|text, rows| {
                text["stands"][0]["col"] = json!("EVIL");
                let (table, pk, seq) = (rows[0].table.clone(), rows[0].pk.clone(), rows[0].seq + 1);
                let val = Sql::Text("EVIL".into());
                rows.push(change::Change {
                    table,
                    pk,
                    cid: "col".into(),
                    val,
                    col_version: 1 << 53,
                    cl: 1,
                    seq,
                });
            }),
        ),
        ("a causal length that deletes", Box::new(|_, rows| rows[0].cl = 2)),
        ("a version past a phone's", Box::new(move |_, rows| past(&mut rows[0]))),
    ];
    let mut signed_anyway = Vec::new();
    for (ops, row) in [(&card, "a shared card"), (&note, "his own claim")] {
        let answer = ana.prepare(ops, (&mine, &bound())).unwrap();
        for (lie, how) in &lies {
            let signed = signed(&asked(ops, &forged(&answer, how.as_ref())));
            if !signed.as_ref().is_err_and(|e| e.contains("a change it didn’t ask for")) {
                signed_anyway.push(format!("{lie}, on {row}"));
            }
        }
        assert_eq!(carry(&ana, &signed(&asked(ops, &answer)).unwrap()), Took::Taken);
    }
    assert!(signed_anyway.is_empty(), "signed: {signed_anyway:?}");
    let all = json!(ana.read("SELECT id, title, col FROM cards", &[]).unwrap())["rows"].clone();
    assert_eq!(all, json!([{ "id": "c1", "title": "eggs", "col": null }]));
    let notes = json!(ana.read("SELECT note FROM claims", &[]).unwrap())["rows"].clone();
    assert_eq!(notes, json!([{ "note": "two" }]));
}

// Fixture evidence only. No claim that a converged group can bind one key to two people.
#[test]
fn an_exact_phone_retry_reports_the_retained_disposition() {
    let ((_a, ana), (_b, ben), (dir, cy)) = (board(1), board(2), board(3));
    let who = bo().1;
    let ops = json!([{ "insert":"claims", "row":{"person_key":who,"item":"ice"} }]);
    let encoded = prepared(&ana, &ops);
    let Ok(Asked::Carry(line)) = svrngs_db::asked(&json!({"carry":encoded})) else {
        panic!()
    };
    let missing = Binds::new([], 4 << 20);
    let other = svrngs_core::actor_of(&SigningKey::from_bytes(&[1; 32]));
    let different = Binds::new(
        [(who.clone(), other.clone(), false), (other.clone(), other, false)],
        4 << 20,
    );
    let same = bound();
    let apply = |db: &Db, binds: &Binds| db.carry(line.clone(), binds).unwrap();
    assert_eq!(apply(&ana, &same), Took::Taken);
    assert_eq!(apply(&ana, &same), Took::Held);
    assert_eq!(apply(&ben, &missing), Took::NotYet);
    assert_eq!(apply(&ben, &same), Took::Taken);
    assert_eq!(apply(&cy, &different), Took::Refused);
    assert_eq!(
        apply(&cy, &different),
        Took::Refused,
        "exact retry preserves the refusal"
    );
    assert_eq!(apply(&cy, &missing), Took::Refused, "proof survives missing evidence");

    let ops = json!([{ "insert":"cards", "row":{"id":"c1","title":"milk"} }]);
    let mut asked = asked(&ops, &ana.prepare(&ops, (&who, &same)).unwrap());
    asked.seq = line.head.seq.get();
    let twin = signed(&asked).unwrap();
    let Ok(Asked::Carry(twin)) = svrngs_db::asked(&json!({"carry":twin})) else {
        panic!()
    };
    assert_eq!(cy.carry(twin.clone(), &different).unwrap(), Took::Unconfirmed);
    let synced = svrngs_db::Call {
        sets: vec![twin.clone()],
        ..Default::default()
    };
    assert_eq!(cy.ingest(&synced, &different, None).unwrap()[0].1, Took::Twin);
    drop(cy);
    let cy = States::new(dir.path(), SigningKey::from_bytes(&[3; 32]))
        .open("g", "board", None)
        .unwrap();
    assert_eq!(cy.carry(twin, &different).unwrap(), Took::Held, "this twin was applied");
    assert_eq!(
        apply(&cy, &different),
        Took::Refused,
        "the twin did not change the refusal"
    );
    assert_eq!(cards(&cy), json!([{ "id": "c1", "title": "milk" }]));
    let claims = |db: &Db| json!(db.read("SELECT item FROM claims", &[]).unwrap())["rows"].clone();
    assert_eq!(claims(&ana), json!([{ "item": "ice" }]));
    assert_eq!(claims(&ben), claims(&ana));
    assert_eq!(claims(&cy), json!([]));
}

#[test]
fn a_phone_set_waits_for_schema_before_confirming() {
    let (home, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let wide = SCHEMA.replace("col TEXT DEFAULT 'todo'", "col TEXT");
    let ana = States::new(home.path(), SigningKey::from_bytes(&[1; 32]))
        .open("g", "board", Some(&wide))
        .unwrap();
    let states = States::new(other.path(), SigningKey::from_bytes(&[2; 32]));
    let narrow = wide.replace(", col TEXT", "");
    let ben = states.open("g", "board", Some(&narrow)).unwrap();
    let set = prepared(&ana, &json!([{ "insert":"cards", "row":{"id":"ice","col":"done"} }]));
    assert_eq!(carry(&ben, &set), Took::NotYet);
    assert!(ben.ask().unwrap().marks.is_empty());
    states.widen(&ben, &wide).unwrap();
    assert_eq!(carry(&ben, &set), Took::Taken);
    assert_eq!(carry(&ben, &set), Took::Held);
    assert_eq!(
        json!(ben.read("SELECT col FROM cards", &[]).unwrap())["rows"],
        json!([{ "col": "done" }])
    );
}
