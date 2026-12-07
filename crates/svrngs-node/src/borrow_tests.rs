// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::iroh::PublicKey;
use crate::link::client_link;
use crate::SigningKey;

fn issuer() -> PublicKey {
    let key = SigningKey::from_bytes(&[1u8; 32]);
    PublicKey::from_bytes(&key.verifying_key().to_bytes()).unwrap()
}

fn film_club() -> Borrow {
    let relay = svrngs_core::relay::parse("https://relay.example.org").unwrap();
    Borrow {
        token: crate::invite::draw(issuer(), vec![relay]),
        lend: LendName::parse("model").unwrap(),
        from: "Elm Street Library".into(),
        to: "Film Club & Friends".into(),
    }
}

/// A borrow link decodes back to its token, its lend's label and the two
/// names, and says what it is before its token.
#[test]
fn a_borrow_link_reads_back_to_its_lend_and_its_two_names() {
    let made = film_club();
    let link = made.encode();
    eprintln!("a borrow link, {} characters: {link}", link.len());
    assert!(link.starts_with("svrngs://borrow/"), "{link}");
    assert_eq!(Borrow::parse(&link), Some(made.clone()));
    assert_eq!(Borrow::parse(&format!("  {link}\n")), Some(made));
}

/// A group's link is no borrow link, and a borrow link cut short, naming
/// nobody, or naming a name twice reads as none.
#[test]
fn only_a_whole_borrow_link_reads_as_one() {
    let link = film_club().encode();
    let group = client_link(&film_club().token);
    let (token, _) = link.split_once('?').unwrap();
    for not in [
        group.clone(),
        token.to_string(),
        link.replace("to=Film", "to=%0AFilm"),
        link.replace("from=Elm+Street+Library", "from=+"),
        format!("{link}&to=Waller+Block"),
        format!("{link}&as=ada"),
        link.replace("lend=model", "lend=no+lend"),
    ] {
        assert_eq!(Borrow::parse(&not), None, "{not}");
    }
    assert!(joining(&group).is_ok());
}

/// Each kind of link given to join is told for what it is: a borrow link
/// and a guest's by what they are for, and a group's joins.
#[test]
fn a_borrow_link_or_a_guests_given_to_join_is_told_what_it_is() {
    let made = film_club();
    let said = joining(&made.encode()).unwrap_err().unwrap();
    assert_eq!(said, "That link says it lends model to “Film Club & Friends” from “Elm Street Library”. It does not join a group.");
    let visit = format!("https://group.example.org/#visit={}", made.token.encode());
    let said = joining(&visit).unwrap_err().unwrap();
    assert!(said.starts_with("That link is for a visit"), "{said}");
    assert_eq!(joining("svrngs://join/cut"), Err(None));
    // A short address goes to the home page, which looks it up (plant: its arm taken out, so it reads as cut).
    let said = joining("https://join.svrnme.sh/acorn-basil-robin-0042")
        .unwrap_err()
        .unwrap();
    assert!(
        said.starts_with("That’s a short address. Run `svrngs open`"),
        "{said}"
    );
}

/// A link's names are read as names (svrngs_core::Name) and hide or reverse no text. Plant: `said` as it was, any text
/// without a control, took all four.
#[test]
fn a_links_names_are_names_and_hide_nothing() {
    let link = film_club().encode();
    let long = "L".repeat(65);
    for hidden in [
        long.as_str(),
        "Elm\u{202e}yrarbiL",
        "Elm\u{200b}Street",
        "Elm\u{2066}Street",
    ] {
        let named = form_urlencoded::byte_serialize(hidden.as_bytes()).collect::<String>();
        let not = link.replace("from=Elm+Street+Library", &format!("from={named}"));
        assert_eq!(Borrow::parse(&not), None, "{hidden:?}");
        assert!(!said(hidden), "{hidden:?}");
    }
    assert!(said(&"L".repeat(64)) && said("Elm Street Library"));
}

/// A kept link that does not read back is a fault, never taken for no link. Plant: `kept` as it was, which answered
/// none for both.
#[test]
fn a_kept_link_that_does_not_read_back_is_said() {
    let (root, made) = (tempfile::tempdir().unwrap(), film_club());
    assert!(kept(root.path(), &made.label()).unwrap().is_none());
    assert!(keep(root.path(), &made).unwrap());
    assert_eq!(
        kept(root.path(), &made.label()).unwrap(),
        Some(made.clone())
    );
    let file = root.path().join(KEPT).join(made.label().as_str());
    std::fs::write(&file, &made.encode()[..40]).unwrap();
    assert!(kept(root.path(), &made.label()).is_err());
}
