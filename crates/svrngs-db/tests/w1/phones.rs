//! A phone's sets between svrngs-db's copies, by hand, each call and carry held to the reference's bookkeeping
//! (APP_STATE.md §4, "Phones"; §11, W1).

use std::collections::BTreeSet;

use crate::cases::cat;
use crate::change::{ChangeSet, SetId, Site, Val};
use crate::db::{DbCopy, phoned, watched};
use crate::live::named;
use crate::reference;
use crate::replica::{Op, Replica};
use crate::sim::TABLES;
use crate::sync::Variant;
use crate::syncs::Net;

const ANA: usize = 0;
const BEN: usize = 1;
const CY: usize = 2;
const ALL: &[usize] = &[ANA, BEN, CY];

/// Bo's phone, the run's one.
const BO: u8 = 0;

fn placed(pos: i64) -> Vec<Op> {
    vec![Op::insert("magnets", cat(), vec![("pos", Val::Integer(pos))])]
}

fn moved(pos: i64) -> Vec<Op> {
    let set = vec![("pos", Val::Integer(pos))];
    vec![Op::Update {
        table: "magnets",
        key: cat(),
        set,
    }]
}

/// Three computers' copies, each established before any phone writes, so the home's word is tested: an unsynced copy
/// takes a synced member's marks.
fn three() -> (Net<DbCopy>, ChangeSet) {
    let sync = Variant::Vouched.sync().expect("svrngs-db's adoption");
    let mut net = Net::new(sync, 3, &phoned(0, 1));
    let ana = net.write(ANA, &placed(0), "Ana places the cat");
    net.meet(ALL);
    let synced = ALL.iter().all(|&c| net.copies[c].synced());
    assert!(synced, "the case needs every copy established");
    (net, ana)
}

/// Each copy's mark for `site` and what it counts above its marks, by
/// svrngs-db's own ask and by the reference's book, said.
fn marks(net: &Net<DbCopy>, site: Site) -> String {
    let each = ALL.iter().map(|&c| {
        let (marks, haves) = net.copies[c].book();
        let book = &net.books[c];
        let above = |ids: &BTreeSet<SetId>| ids.iter().map(|id| named(*id)).collect::<Vec<_>>();
        format!(
            "{}: svrngs-db's mark {:?} above {:?}, the reference's {:?} above {:?}",
            ["Ana", "Ben", "Cy"][c],
            marks.get(&site),
            above(&haves),
            book.marks().get(&site),
            above(book.above())
        )
    });
    each.collect::<Vec<_>>().join("; ")
}

/// Whether copy `c` keeps the set `id`.
fn keeps(net: &Net<DbCopy>, c: usize, id: SetId) -> bool {
    net.copies[c].kept().iter().any(|s| s.id() == id)
}

/// A phone's site is vouched for by its home only (change 4). Plant: `claimed` trusting the site's device (sync.rs,
/// `from == Some(&device)`).
#[test]
fn a_phone_s_site_is_vouched_for_by_its_home() {
    let ((said, wrong), parted) = watched("a phone's two quick moves".into(), || {
        let (mut net, ana) = three();
        let one = net.phone((BO, ANA), &moved(1), (false, &[ANA]));
        let two = net.phone((BO, ANA), &moved(2), (false, &[ANA]));
        let bo = two.id().0;
        assert_eq!((one.id(), two.id()), ((bo, 1), (bo, 2)), "seqs 1 and 2 of one site");
        assert_eq!(bo.home(), Site::of(1), "Ana's computer, its home");
        let mut said = vec![format!(
            "  Bo's site {}; Ana keeps {:?}",
            named((bo, 0)),
            ids(&net.copies[ANA].kept())
        )];
        let mut wrong = Vec::new();
        if keeps(&net, ANA, one.id()) {
            wrong.push("Ana's copy keeps the first set: the case needs it pruned".to_owned());
        }
        net.call(ANA, BEN);
        said.push(format!("  after Ana calls Ben: {}", marks(&net, bo)));
        net.call(BEN, CY);
        said.push(format!("  after Ben calls Cy: {}", marks(&net, bo)));
        net.meet(ALL);
        said.push(format!("  after the meet: {}", marks(&net, bo)));
        let want = reference::state(TABLES, [&ana, &one, &two]);
        for (c, name) in [(ANA, "Ana's"), (BEN, "Ben's"), (CY, "Cy's")] {
            let (real, haves) = net.copies[c].book();
            let book = &net.books[c];
            if real.get(&bo) != Some(&2) || book.mark(bo) != 2 {
                wrong.push(format!("{name} mark for Bo's site isn't 2"));
            }
            if !haves.is_empty() || !book.above().is_empty() {
                wrong.push(format!("{name} copy keeps sets above a gap"));
            }
            if net.copies[c].state() != want {
                wrong.push(format!("{name} copy is not the reference's"));
            }
        }
        (said.join("\n"), wrong)
    });
    println!("a phone's two quick moves, svrngs-db's copies:\n{said}");
    assert!(wrong.is_empty() && parted.is_empty(), "{wrong:#?}\n{parted:#?}");
}

/// A phone's set past its pass's lapse is dropped by every copy, counted by none (operator's B′). Plant: `self.ts <=
/// pass.until` dropped.
#[test]
fn a_phone_s_set_whose_pass_doesn_t_hold_is_counted_by_none() {
    let ((said, wrong), parted) = watched("a lapsed pass".into(), || {
        let (mut net, ana) = three();
        let lapsed = net.phone((BO, ANA), &moved(1), (true, &[ANA, BEN]));
        let honest = net.phone((BO, ANA), &moved(2), (false, &[ANA]));
        let bo = lapsed.id().0;
        assert!(!lapsed.signed() && honest.signed());
        assert_eq!(
            (lapsed.id(), honest.id()),
            ((bo, 1), (bo, 2)),
            "seqs 1 and 2 of one site"
        );
        net.meet(ALL);
        let said = format!("  after the meet: {}", marks(&net, bo));
        let want = reference::state(TABLES, [&ana, &honest]);
        let mut wrong = Vec::new();
        for (c, name) in [(ANA, "Ana's"), (BEN, "Ben's"), (CY, "Cy's")] {
            let (real, haves) = net.copies[c].book();
            let counted = real.get(&bo).is_some_and(|m| *m >= 1) || haves.contains(&lapsed.id());
            if counted || net.books[c].holds(lapsed.id()) || keeps(&net, c, lapsed.id()) {
                wrong.push(format!("{name} copy keeps or counts the lapsed set"));
            }
            if net.copies[c].state() != want {
                wrong.push(format!("{name} copy is not the reference's"));
            }
        }
        (said, wrong)
    });
    println!("a lapsed pass, svrngs-db's copies:\n{said}");
    assert!(wrong.is_empty() && parted.is_empty(), "{wrong:#?}\n{parted:#?}");
}

fn ids(sets: &[ChangeSet]) -> Vec<String> {
    sets.iter().map(|s| named(s.id())).collect()
}
