// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

type On = (String, LendName, Option<LendName>);
const ID: Id<On> = |o| (&o.0, &o.1, o.2.as_ref());

fn on(key: &str, name: &str, part_of: Option<&str>) -> On {
    let name = LendName::parse(name).unwrap();
    (
        key.into(),
        name,
        part_of.map(|m| LendName::parse(m).unwrap()),
    )
}

/// **Stop takes a set whole (GIVE §6.1 #5)**, from play.json alone, so while its lender is away too. Planted: Off by
/// name alone.
#[test]
fn off_by_a_main_s_name_takes_its_set_and_nothing_else() {
    let had = [
        on("bo", "valheim", None),
        on("bo", "valheim-2457", Some("valheim")),
        on("bo", "minecraft", None),
        on("cy", "valheim", None),
    ];
    let off = Turn::Off("bo".into(), LendName::parse("valheim").unwrap());
    let left = off.made(&had, ID).unwrap();
    assert_eq!(left, [had[2].clone(), had[3].clone()]);
    let one = Turn::Off("bo".into(), LendName::parse("valheim-2457").unwrap());
    assert_eq!(
        one.made(&had, ID).unwrap().len(),
        3,
        "a companion off goes alone"
    );
}
