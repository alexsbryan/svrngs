// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

/// `valheim` lent to the house and trips, 4 at once, on UDP 2456; `valheim-2457` going with it on UDP 2457.
fn set(root: &Path) -> (Lend, Lend) {
    let mut main = lend("valheim", 2456);
    main.source = Source::Raw(Raw::Udp, NonZeroU16::new(2456).unwrap());
    main.terms.audience = Audience::Selected(vec!["house".into(), "trip".into()]);
    main.terms.limit = NonZeroU16::new(4);
    main.terms.refused.clear();
    let mut companion = lend("valheim-2457", 2457);
    companion.source = Source::Raw(Raw::Udp, NonZeroU16::new(2457).unwrap());
    companion.terms.part_of = Some(main.name.clone());
    companion.terms.refused.clear();
    declare(root, &main, None).unwrap();
    declare(root, &companion, None).unwrap();
    (main, companion)
}

/// **One decider (GIVE §6.1 #2)**: a companion's file holds none of its set's terms and reads its main's. Planted:
/// `SHARED` emptied.
#[test]
fn a_companion_reads_its_main_s_terms_and_its_file_holds_none() {
    let root = tempfile::tempdir().unwrap();
    let (main, companion) = set(root.path());
    let text = std::fs::read_to_string(lends_dir(root.path()).join("valheim-2457.json")).unwrap();
    // Named here, not read from SHARED, so emptying it fails.
    for shared in [
        "groups",
        "limit",
        "upload_bps",
        "for_programs",
        "links",
        "source",
    ] {
        assert!(
            !text.contains(&format!("\"{shared}\"")),
            "{shared} is its main's: {text}"
        );
    }
    assert!(text.contains("\"part_of\": \"valheim\""), "{text}");
    let through = read(root.path(), &companion.name).unwrap().unwrap();
    let shared = (through.terms.audience.clone(), through.terms.limit);
    assert_eq!(shared, (main.terms.audience.clone(), main.terms.limit));
    assert_eq!(
        through.counted_as(),
        &main.name,
        "counted and held under its main"
    );
    // The names the file leaves out are Terms' own, so a rename can't leave one written.
    let named = fields::fields::<Terms>();
    assert!(
        SHARED.iter().all(|s| named.contains(s)),
        "{SHARED:?} in {named:?}"
    );

    set_audience(root.path(), &companion.name, vec!["house".into()]).unwrap();
    assert!(limit(root.path(), &companion.name, NonZeroU16::new(2), false).is_ok());
    let main = read(root.path(), &main.name).unwrap().unwrap();
    assert_eq!(
        main.terms.audience,
        Audience::Selected(vec!["house".into()]),
        "its groups changed on its main"
    );
    assert_eq!(
        main.terms.limit,
        NonZeroU16::new(2),
        "its limit changed on its main"
    );
    assert_eq!(
        companions(root.path(), &main.name).unwrap(),
        vec![companion.name]
    );
}

/// A companion whose main is gone, or is itself a companion, reaches nobody and stays listed to its lender, so they
/// can unshare it.
#[test]
fn a_companion_with_no_main_reaches_nobody_and_stays_listed() {
    let root = tempfile::tempdir().unwrap();
    let (main, companion) = set(root.path());
    let mut chained = lend("chained", 2458);
    chained.terms.part_of = Some(companion.name.clone());
    declare(root.path(), &chained, None).unwrap();
    let chained = read(root.path(), &chained.name).unwrap().unwrap();
    assert_eq!(
        chained.terms.audience,
        Audience::Selected(Vec::new()),
        "a chain reaches nobody"
    );

    withdraw(root.path(), &main.name).unwrap();
    let alone = read(root.path(), &companion.name).unwrap().unwrap();
    assert!(!alone.reaches("house"), "its main gone, it reaches nobody");
    let listed = all(root.path()).unwrap().into_iter().flatten();
    assert!(
        listed.map(|l| l.name).any(|n| n == companion.name),
        "still its lender's to unshare"
    );
}

/// `stamp` gives a legacy main its groups and leaves its companion's file alone; a program's own port is kept only
/// where it differs from the port lent.
#[test]
fn stamp_skips_a_companion_and_usual_is_kept_only_where_it_differs() {
    let root = tempfile::tempdir().unwrap();
    let (mut main, mut companion) = set(root.path());
    main.terms.audience = Audience::Legacy;
    main.terms.usual = NonZeroU16::new(2456);
    declare(root.path(), &main, None).unwrap();
    let file = lends_dir(root.path()).join("valheim-2457.json");
    let before = std::fs::read_to_string(&file).unwrap();
    stamp(root.path(), &["house".into()]);
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        before,
        "a companion is not stamped"
    );
    let main_text = std::fs::read_to_string(lends_dir(root.path()).join("valheim.json")).unwrap();
    assert!(
        !main_text.contains("usual"),
        "the same as its port: {main_text}"
    );
    companion.terms.usual = NonZeroU16::new(7777);
    declare(root.path(), &companion, None).unwrap();
    assert_eq!(
        read(root.path(), &companion.name).unwrap().unwrap().usual(),
        NonZeroU16::new(7777)
    );
    assert_eq!(
        read(root.path(), &main.name).unwrap().unwrap().usual(),
        NonZeroU16::new(2456)
    );
}
