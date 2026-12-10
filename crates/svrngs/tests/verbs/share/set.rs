// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use svrngs_node::lend::{self, LendName};

/// **A set is its own act (GIVE §6.1 #7)**: `--with` joins, its review saying who gains it; a re-share keeps it;
/// `--with none` leaves.
#[tokio::test]
async fn share_with_joins_a_set_and_a_re_share_keeps_it() {
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let mut lender = Lender::of(&sam, "y");
    lender.answers = Some(answering(11, (4321, 77), "valheim_server", None));
    let dir = sam.dir.path();
    let read = |n: &str| {
        lend::read(dir, &LendName::parse(n).unwrap())
            .unwrap()
            .unwrap()
    };
    let valheim = [
        "2456",
        "--udp",
        "--program",
        "valheim",
        "--group",
        "Lab",
        "--limit",
        "4",
    ];
    shares(&lender, &valheim).await.unwrap();
    let query = [
        "2457",
        "--udp",
        "--program",
        "valheim",
        "--name",
        "valheim-query",
    ];
    shares(&lender, &query).await.unwrap();
    let joining = [&query[..], &["--with", "valheim"]].concat();
    let plan = shares(&lender, &[&joining[..], &["--plan"]].concat())
        .await
        .unwrap();
    let said = "valheim-query was for nobody yet; bundled with valheim, it is for Lab, 4 at once.";
    assert!(plan.starts_with(said), "{plan}");
    shares(&lender, &joining).await.unwrap();
    let joined = read("valheim-query");
    assert_eq!(
        joined.terms.part_of.as_ref().map(LendName::as_str),
        Some("valheim")
    );
    assert_eq!(
        (joined.terms.limit, joined.terms.audience.clone()),
        (read("valheim").terms.limit, read("valheim").terms.audience)
    );

    shares(&lender, &query)
        .await
        .expect("shared again with no --with");
    assert!(
        read("valheim-query").terms.part_of.is_some(),
        "a re-share keeps its set"
    );
    shares(&lender, &["2458", "--udp", "--with", "valheim"])
        .await
        .unwrap();
    let unnamed = read("valheim-2458");
    assert_eq!(
        (unnamed.kind.as_str(), unnamed.terms.part_of.is_some()),
        ("valheim", true),
        "named for its main and port"
    );

    let leaving = ["2458", "--udp", "--with", "none"];
    let left = shares(&lender, &[&leaving[..], &["--plan"]].concat())
        .await
        .unwrap();
    assert!(
        left.starts_with("valheim-2458 leaves valheim's bundle, still for Lab."),
        "{left}"
    );
    shares(&lender, &leaving).await.unwrap();
    let alone = read("valheim-2458");
    assert_eq!(
        (alone.terms.part_of, alone.terms.limit),
        (None, NonZeroU16::new(4)),
        "its main's terms, copied"
    );
}

/// **Leaving keeps what the page's leave keeps (GIVE §6.1 #7)**: `--with none` and Unbundle are one `lend::regroup`.
#[tokio::test]
async fn share_with_none_keeps_what_the_pages_leave_keeps() {
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let mut lender = Lender::of(&sam, "y");
    lender.answers = Some(answering(11, (4321, 77), "valheim_server", None));
    let dir = sam.dir.path();
    let name = |n: &str| LendName::parse(n).unwrap();
    let main = [
        "2456",
        "--udp",
        "--program",
        "valheim",
        "--group",
        "Lab",
        "--limit",
        "4",
    ];
    shares(&lender, &main).await.unwrap();
    // Set as the page's ticks set them, terms no flag of a UDP share gives.
    lend::mutate(dir, &name("valheim"), |l| {
        l.terms.for_programs = true;
        l.terms.upload = Some(lend::Upload::from_mbit(
            std::num::NonZeroU32::new(8).unwrap(),
        ));
    })
    .unwrap();
    for port in ["2457", "2458"] {
        shares(&lender, &[port, "--udp", "--with", "valheim"])
            .await
            .unwrap();
    }
    lend::regroup(dir, &name("valheim-2457"), None).unwrap();
    let limited = shares(
        &lender,
        &["2458", "--udp", "--with", "none", "--limit", "2"],
    )
    .await;
    let words = limited.unwrap_err().to_string();
    assert!(
        words.starts_with("valheim-2458 is bundled with valheim, which decides"),
        "{words}"
    );
    shares(&lender, &["2458", "--udp", "--with", "none"])
        .await
        .unwrap();
    let terms = |n: &str| {
        let t = lend::read(dir, &name(n)).unwrap().unwrap().terms;
        (
            t.part_of,
            t.audience,
            t.limit,
            t.upload,
            t.for_programs,
            t.links,
            t.source,
        )
    };
    assert_eq!(
        terms("valheim-2458"),
        terms("valheim-2457"),
        "the CLI's leave copies what the page's does"
    );
    assert!(terms("valheim-2458").4, "for programs, as its main was");
}

/// **No chains (GIVE §6.1 #7)**: a main missing or a companion, a main joining another set, a companion's own groups,
/// a long name: refused.
#[tokio::test]
async fn share_with_refuses_what_would_make_no_set_or_a_chain() {
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let mut lender = Lender::of(&sam, "y");
    lender.answers = Some(answering(11, (4321, 77), "valheim_server", None));
    shares(
        &lender,
        &["2456", "--udp", "--program", "valheim", "--group", "Lab"],
    )
    .await
    .unwrap();
    shares(&lender, &["2457", "--udp", "--with", "valheim"])
        .await
        .unwrap();
    shares(
        &lender,
        &["3000", "--udp", "--program", "other", "--group", "Lab"],
    )
    .await
    .unwrap();
    let refused = async |args: &[&str]| shares(&lender, args).await.unwrap_err().to_string();
    let words = refused(&["2459", "--udp", "--with", "nothing"]).await;
    assert_eq!(words, "nothing is lent here by the name nothing, so nothing can bundle with it: lend it first, then run this again");
    let words = refused(&["2459", "--udp", "--with", "valheim-2457"]).await;
    assert_eq!(
        words,
        "valheim-2457 is in valheim's bundle itself, and a bundle has one lead: add --with valheim instead"
    );
    let words = refused(&["2456", "--udp", "--program", "valheim", "--with", "other"]).await;
    assert!(
        words.starts_with("valheim has valheim-2457 bundled with it, and a bundle has one lead"),
        "{words}"
    );
    let words = refused(&["2459", "--udp", "--with", "valheim", "--group", "Lab"]).await;
    assert!(
        words
            .starts_with("valheim-2459 is bundled with valheim, which decides its groups and limit: change them on valheim"),
        "{words}"
    );
    let long = "v".repeat(62);
    shares(
        &lender,
        &[
            "4000",
            "--udp",
            "--program",
            "valheim",
            "--name",
            &long,
            "--group",
            "Lab",
        ],
    )
    .await
    .unwrap();
    let words = refused(&["4001", "--udp", "--with", &long]).await;
    assert!(
        words.ends_with(
            "is longer than a lend's name may be (64 letters): give this one a shorter --name"
        ),
        "{words}"
    );
    let words = refused(&["3000", "--udp", "--program", "other", "--with", "none"]).await;
    assert_eq!(
        words,
        "other isn't bundled with another lend, so there is nothing to unbundle"
    );
}

/// **Approval and unsharing go per set (GIVE §6.1 #8)**; a token is refused on a set, a companion unshared goes
/// alone.
#[tokio::test]
async fn approve_and_unshare_of_a_main_take_its_set() {
    let wire = Wire::default();
    let (sam, _held) = sams_lab(&wire).await;
    let mut lender = Lender::of(&sam, "y");
    lender.answers = Some(answering(11, (4321, 77), "valheim_server", None));
    let dir = sam.dir.path();
    let lent = |n: &str| lend::read(dir, &LendName::parse(n).unwrap()).unwrap();
    shares(
        &lender,
        &["2456", "--udp", "--program", "valheim", "--group", "Lab"],
    )
    .await
    .unwrap();
    shares(&lender, &["2457", "--udp", "--with", "valheim"])
        .await
        .unwrap();
    shares(&lender, &["2458", "--udp", "--with", "valheim"])
        .await
        .unwrap();
    let token = says(&lender, &["approve", "valheim", "--token", "t"])
        .await
        .unwrap_err()
        .to_string();
    assert!(token.starts_with("--token and --pid each name one port's program, and valheim's bundle holds valheim-2457, valheim-2458 too"), "{token}");
    lender.terminal = true;
    let approved = says(&lender, &["approve", "valheim"]).await.unwrap();
    for name in ["valheim", "valheim-2457", "valheim-2458"] {
        assert!(
            approved.contains(&format!("{name} is kept to valheim_server")),
            "{approved}"
        );
    }
    let keep = says(&lender, &["keep", "2457", "--", "valheim_server"])
        .await
        .unwrap_err()
        .to_string();
    assert!(keep.starts_with("valheim-2457 is bundled with valheim, so it runs as valheim does: `svrngs keep 2456 -- <command>`"), "{keep}");
    says(&lender, &["unshare", "valheim-2458"]).await.unwrap();
    assert!(
        lent("valheim-2458").is_none() && lent("valheim").is_some(),
        "a companion goes alone"
    );
    says(&lender, &["unshare", "valheim"]).await.unwrap();
    assert!(
        lent("valheim").is_none() && lent("valheim-2457").is_none(),
        "a main takes its set"
    );
}
