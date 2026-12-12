//! A native card as a systemd user unit (KEEP_SHARING_BUILD.md §2), settings from the spike's five no-login boots.
//! Pure; every card word is escaped.

use std::collections::BTreeMap;

use crate::card::{Card, Native};
use crate::rules::{First, Rules, Under};
use crate::runtime::Name;
use crate::systemd::escape_specifiers;

/// The unit a kept card runs as: `svrngs-keeper-<name>.service`.
pub fn unit_name(name: &Name) -> String {
    format!("svrngs-keeper-{}.service", name.as_str())
}

/// Every kept unit's slice, right below the user manager, so one weight ranks all kept work below its lender's. Not
/// `idle` (starves); no dash (nests).
pub const SLICE: &str = "kept.slice";

/// The kernel's OOM score for a kept program: the highest, so it goes before its person's own, and whole
/// (OOMPolicy=kill). Measured 2026-12-03 in a VM.
pub const OOM_SCORE: &str = "1000";

/// Every line Keeper adds to a unit for a rule, by key, with today's value or none: the one list of what [`held`]
/// writes and takes away.
fn settings(rules: &Rules, runs: Under) -> [(&'static str, Option<String>); 6] {
    let first = |value: &str| (rules.first == First::On).then(|| value.to_string());
    let most = |value: Option<String>| value.filter(|_| runs == Under::Unit);
    [
        ("Slice", first(SLICE)),
        ("OOMScoreAdjust", first(OOM_SCORE)),
        ("OOMPolicy", first("kill")),
        (
            "CPUQuota",
            most(rules.cores.map(|cores| format!("{}%", cores.percent()))),
        ),
        ("MemoryMax", most(rules.memory.map(|memory| memory.bytes().to_string()))),
        ("MemorySwapMax", most(rules.memory.map(|_| "0".into()))),
    ]
}

/// The first lines of `[Service]` in every unit Keeper renders ([`render`]):
/// the lines it adds for a rule come straight after them.
const SERVICE: &str = "[Service]\nNice=10\n";

/// The lines that open a card-of-images unit's own part ([`container`]), never in a directly run program's: how a unit
/// says which it is ([`under`]).
const POD: &str = "Type=exec\nKillMode=process\n";

/// How the unit `below` belongs to runs its card, read from the unit, never its card: in a pod it waits on, or
/// directly. `below` follows [`SERVICE`].
fn under(below: &str) -> Under {
    let pod = below.lines().any(|line| POD.lines().next() == Some(line));
    if pod { Under::Pod } else { Under::Unit }
}

/// A unit under `rules`: `above`, [`SERVICE`], today's rule lines, then `below` minus old rule lines. The one writer
/// for [`render`] and [`ruled`].
fn held(above: &str, below: &str, rules: &Rules) -> String {
    let settings = settings(rules, under(below));
    let key = |line: &str| line.split_once('=').map(|(key, _)| key.to_string());
    let its = |line: &&str| key(line).is_some_and(|key| settings.iter().any(|(k, _)| *k == key));
    let rest: String = below.split_inclusive('\n').skip_while(its).collect();
    let set = settings
        .iter()
        .filter_map(|(key, value)| Some(format!("{key}={}\n", value.as_ref()?)));
    format!("{above}{SERVICE}{}{rest}", set.collect::<String>())
}

/// `unit`, rendered and sealed by Keeper, under `rules`: only its rule lines replaced ([`held`]); its card is not read.
/// None if it has no place for them.
pub fn ruled(unit: &str, rules: &Rules) -> Option<String> {
    let (above, below) = unit.split_once(SERVICE)?;
    Some(held(above, below, rules))
}

/// [`SLICE`]'s processor and disk weight: 1, the least systemd gives; the one home of [`SLICE_FILE`] and
/// [`SLICE_WEIGHT`]. A macro for `concat!`.
macro_rules! weight {
    () => {
        "1"
    };
}

/// What systemd says of [`SLICE`]'s `CPUWeight` after reading [`SLICE_FILE`] (keep/systemd.rs `weighted`). No IOWeight:
/// Omarchy 4.5 delegates no io.
pub const SLICE_WEIGHT: &str = weight!();

/// [`SLICE`]'s file, beside the units. Inside it kept programs share evenly.
pub const SLICE_FILE: &str = concat!(
    "# svrngs-keeper runs every program it keeps in this slice, behind your own work.\n",
    "# svrngs-keeper writes this file again before it starts one: a change here does not last.\n",
    "[Slice]\n",
    "CPUWeight=",
    weight!(),
    "\nIOWeight=",
    weight!(),
    "\n"
);

/// The unit file for `card`, kept under `name`.
pub fn native(name: &Name, card: &Card, native: &Native, rules: &Rules) -> String {
    let name = name.as_str();
    let mut words: Vec<String> = native.command.iter().map(|w| word(w)).collect();
    // `@`: the word after the program is the first argument it is given,
    // the name it was started under (systemd.service(5), ExecStart=).
    if let Some(argv0) = &native.argv0 {
        words[0] = format!("@{}", words[0]);
        words.insert(1, word(argv0));
    }
    let exec = words.join(" ");
    let mut service = format!("WorkingDirectory={}\nExecStart={exec}\n", folder(&native.folder));
    if !native.environment.is_empty() {
        service += &format!("PassEnvironment={}\n", native.environment.join(" "));
    }
    render(name, &card.version, &service, rules)
}

/// A card-of-images unit: `program serve-card` makes the pod and waits on it; `owner` labels it. The unit holds only
/// the first rule; the pod all three.
pub fn container(name: &Name, card: &Card, program: &str, path: &str, owner: &str, rules: &Rules) -> String {
    let call = format!(
        "{} serve-card {} {} {owner} {}",
        word(program),
        name.as_str(),
        word(path),
        card.version
    );
    // Group teardown killed Podman's infra and hung the unit (recover.py). Stop before systemd signals the wrapper,
    // which may hold the card lock.
    let service = format!("{POD}ExecStart={call}\nExecStop={call} --stop\nExecStopPost={call} --stop\n");
    render(name.as_str(), &card.version, &service, rules)
}

/// A unit from its card's `service` lines, under `rules` ([`held`]).
fn render(name: &str, version: &str, service: &str, rules: &Rules) -> String {
    let above = format!(
        "# svrngs-keeper keeps {name} from its card, version {version}.\n\
         # svrngs-keeper keep writes this file again: change the card, not this file.\n\
         [Unit]\n\
         Description={name}, kept by svrngs-keeper\n\
         StartLimitIntervalSec=60\n\
         StartLimitBurst=4\n\
         \n"
    );
    let below = format!(
        "{service}Restart=on-failure\n\
         RestartSec=2\n\
         # A program that dies of the SIGTERM a stop sends may exit 143: a stop.\n\
         SuccessExitStatus=143\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n"
    );
    held(&above, &below, rules)
}

/// One `ExecStart=` word in double quotes: `%` and `$` doubled, `\` and `"` escaped; a leading `~/` becomes `%h/`, as a
/// shell would read it.
fn word(w: &str) -> String {
    let (home, rest) = match w.strip_prefix("~/") {
        Some(rest) => ("%h/", rest),
        None => ("", w),
    };
    let rest = escape_specifiers(rest)
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "$$");
    format!("\"{home}{rest}\"")
}

/// `WorkingDirectory=` takes the rest of its line as one path, with
/// specifiers: `~` is systemd's own word for the home folder.
fn folder(f: &str) -> String {
    match f.strip_prefix("~/") {
        Some(rest) => format!("%h/{}", escape_specifiers(rest)),
        None => escape_specifiers(f),
    }
}

/// What a user manager says of a unit, by property.
pub type Said = BTreeMap<String, String>;

/// `systemctl show`'s answer, a block of properties for each unit asked, in order.
pub fn said(text: &str) -> impl Iterator<Item = Said> + '_ {
    let pairs = |block: &str| {
        block
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.into(), v.into()))
            .collect()
    };
    text.split("\n\n").map(pairs)
}
