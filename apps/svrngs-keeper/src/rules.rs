//! A program's rules: what its person lets it take of this computer. A
//! closed set of three, each absent until its person sets it, kept beside
//! the card as `rules.json` (kept.rs `rules_of`) and changed by one command
//! (`svrngs-keeper rules`). With nothing set a program is behind its
//! person's own work and bounded by nothing else: whatever already owns a
//! resource decides, and Keeper keeps no meter of its own.
//!
//! Pure: text in, a value or a refusal out. A [`Rules`] cannot hold zero
//! cores, an empty size or a word that is not a rule: each is refused where
//! it is read, the command's words and the file's alike.

use std::fmt;
use std::num::{NonZeroU32, NonZeroU64};

use serde::{Deserialize, Serialize};

use crate::card::{Card, bytes};

/// Its person first: whether the program steps back for its person's own
/// work on the processor and the disk, and goes first when memory runs
/// short (unit.rs `settings`, runtime.rs `slice`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum First {
    /// What every program is given, with nothing said.
    #[default]
    On,
    /// It competes evenly with its person's own work, by their choice.
    Off,
}

impl First {
    fn is_default(&self) -> bool {
        *self == First::On
    }

    pub fn as_str(self) -> &'static str {
        match self {
            First::On => "on",
            First::Off => "off",
        }
    }
}

/// The most cores a program may use: tenths of a core, never none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cores(NonZeroU32);

impl Cores {
    /// `2`, `0.5`, `1.5`: a number above zero, with at most one decimal.
    pub fn parse(text: &str) -> Result<Cores, Refusal> {
        let (whole, tenth) = text.split_once('.').unwrap_or((text, "0"));
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let tenths = (digits(whole) && digits(tenth) && tenth.len() == 1)
            .then(|| {
                whole
                    .parse::<u32>()
                    .ok()?
                    .checked_mul(10)?
                    .checked_add(tenth.parse().ok()?)
            })
            .flatten()
            // The most `percent` can say.
            .filter(|t| t.checked_mul(10).is_some());
        tenths
            .and_then(NonZeroU32::new)
            .map(Cores)
            .ok_or_else(|| Refusal::Cores(text.into()))
    }

    /// As systemd's `CPUQuota=` counts: 100 is one core.
    pub fn percent(self) -> u32 {
        self.0.get() * 10
    }
}

/// As Podman's `--cpus` and [`Cores::parse`] read it: `2`, `0.5`.
impl fmt::Display for Cores {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.0.get() / 10, self.0.get() % 10) {
            (whole, 0) => write!(f, "{whole}"),
            (whole, tenth) => write!(f, "{whole}.{tenth}"),
        }
    }
}

/// A number in the file: `2`, `0.5`.
impl Serialize for Cores {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self.0.get() % 10 {
            0 => to.serialize_u32(self.0.get() / 10),
            _ => to.serialize_f64(f64::from(self.0.get()) / 10.0),
        }
    }
}

/// Read by the one parser, from the number as it was written.
impl<'de> Deserialize<'de> for Cores {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Cores, D::Error> {
        let number = serde_json::Number::deserialize(from)?;
        Cores::parse(&number.to_string()).map_err(serde::de::Error::custom)
    }
}

/// The most memory a program may hold: bytes, never none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Memory(NonZeroU64);

impl Memory {
    /// What compose's `mem_limit` takes, by the card's own reader
    /// (card.rs `bytes`): `512m`, `2g`, `1024k`, `1073741824`.
    pub fn parse(text: &str) -> Result<Memory, Refusal> {
        let read = bytes(&serde_yaml::Value::String(text.into()), "memory").ok();
        read.and_then(NonZeroU64::new)
            .map(Memory)
            .ok_or_else(|| Refusal::Memory(text.into()))
    }

    pub fn bytes(self) -> u64 {
        self.0.get()
    }
}

/// As a person wrote it, and as [`Memory::parse`] reads it: `2g`, `512m`,
/// or its bytes where no unit divides it.
impl fmt::Display for Memory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = self.0.get();
        match [(30, "g"), (20, "m"), (10, "k")]
            .into_iter()
            .find(|(shift, _)| n.is_multiple_of(1 << shift))
        {
            Some((shift, unit)) => write!(f, "{}{unit}", n >> shift),
            None => write!(f, "{n}"),
        }
    }
}

/// One program's rules. The file holds only what its person set, and a
/// word it does not know is refused, never skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    #[serde(default, skip_serializing_if = "First::is_default")]
    pub first: First,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cores: Option<Cores>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<Memory>,
}

/// A program's rules as its person types and reads them: each one set, in
/// the word `rules` takes for it (`off`, `0.5`, `64m`). What a page shows
/// of a rule and sends back is this, so the one reader of a core count or
/// a size is the parser here.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Typed {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cores: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory: Option<String>,
}

/// How a program is run here, a closed set: which rules it can be held to
/// depends on what owns its resources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Under {
    /// Directly, as a systemd user unit: all three.
    Unit,
    /// In a pod on Linux, a kept card's or an app given to a group: all
    /// three.
    Pod,
    /// Directly, under launchd on a Mac: none. Measured on a Mac,
    /// 2026-12-03: no nice value handed the processor back (nice 20 kept
    /// 87% of a contended core), and the classes that did held the program
    /// back on an idle machine too (utility got 45% of it, background 14%);
    /// launchd has no quota and no memory limit for one program.
    Agent,
    /// In a pod inside Podman's machine on a Mac: cores and memory bound
    /// the pod there. The machine is a fixed size of its own, with nothing
    /// of its person's to step back for.
    MachinePod,
}

/// One of the three rules, by its name: a closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Rule {
    First,
    Cores,
    Memory,
}

impl Under {
    /// The rules a program run this way can be held to, said in this one
    /// place: [`Rules::changed`] refuses a change of any other, and `list`
    /// gives these with each program it keeps (kept.rs `Row`), so what the
    /// home page offers is what `rules` takes.
    pub fn can(self) -> &'static [Rule] {
        match self {
            Under::Unit | Under::Pod => &[Rule::First, Rule::Cores, Rule::Memory],
            Under::Agent => &[],
            Under::MachinePod => &[Rule::Cores, Rule::Memory],
        }
    }
}

/// What `rules` is asked to change: each rule left alone, set, or (cores
/// and memory) put back to none. `--first on` is the default again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Change {
    pub first: Option<First>,
    pub cores: Option<Option<Cores>>,
    pub memory: Option<Option<Memory>>,
}

impl Change {
    /// From the command's words, each as its person typed it.
    pub fn parse(first: Option<&str>, cores: Option<&str>, memory: Option<&str>) -> Result<Change, Refusal> {
        let first = match first {
            None => None,
            Some("on") => Some(First::On),
            Some("off") => Some(First::Off),
            Some(other) => return Err(Refusal::First(other.into())),
        };
        // A rule's own word, or `none` for no bound at all.
        fn or_none<T>(text: Option<&str>, parse: fn(&str) -> Result<T, Refusal>) -> Result<Option<Option<T>>, Refusal> {
            match text {
                None => Ok(None),
                Some("none") => Ok(Some(None)),
                Some(text) => parse(text).map(|bound| Some(Some(bound))),
            }
        }
        Ok(Change {
            first,
            cores: or_none(cores, Cores::parse)?,
            memory: or_none(memory, Memory::parse)?,
        })
    }

    pub fn is_empty(&self) -> bool {
        *self == Change::default()
    }
}

/// What the person of a program run directly on a Mac can do in place of
/// a rule: said where a rule is refused there, and under its rules.
pub fn aside(name: &str) -> String {
    format!(
        "To have it out of your way while you work: svrngs-keeper stop {name}, and svrngs-keeper start {name} after."
    )
}

/// Why a rule was not set, in its person's words.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("--first takes on or off, not {0}")]
    First(String),
    #[error("--cores takes a number above 0, such as 2 or 0.5 (tenths at most), or none; not {0}")]
    Cores(String),
    #[error("--memory takes a size above 0, such as 512m or 2g, or none; not {0}")]
    Memory(String),
    #[error(
        "{name} is run directly on this Mac, and its rules are not available there: macOS has nothing that holds one \
         program back for your own work, or to a number of cores or an amount of memory. Nothing was changed. {}",
        aside(.name)
    )]
    MacNative { name: String },
    #[error(
        "{name} runs inside Podman's machine on this Mac, which has a size of its own and none of your work in it, \
         so there is nothing for it to step back for: --first is not available. Nothing was changed. \
         --cores and --memory can be set."
    )]
    MacFirst { name: String },
    #[error(
        "{service} asks for {asks} of memory in its card (mem_limit), and the most memory set for all of {name} \
         is {most}. Nothing was changed or started. Set at least {asks}: svrngs-keeper rules {name} --memory {asks}"
    )]
    Smaller {
        name: String,
        service: String,
        asks: Memory,
        most: Memory,
    },
}

impl Rules {
    /// The file's text, read whole: an object of rules. Asked first, since
    /// serde reads a list into a struct by position, and `[]` would be the
    /// defaults.
    pub fn read(text: &str) -> Result<Rules, String> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if !value.is_object() {
            return Err(format!("it holds {value}, not rules by name such as {{\"cores\":2}}"));
        }
        serde_json::from_value(value).map_err(|e| e.to_string())
    }

    /// The file's text: only what was set.
    pub fn text(&self) -> String {
        serde_json::to_string(self).expect("rules are JSON") + "\n"
    }

    /// Only what was set, each in its own word ([`Typed`]).
    pub fn typed(&self) -> Typed {
        Typed {
            first: (!self.first.is_default()).then(|| self.first.as_str()),
            cores: self.cores.map(|cores| cores.to_string()),
            memory: self.memory.map(|memory| memory.to_string()),
        }
    }

    /// These rules after `change`, for the program `name` run as `runs`,
    /// or why that way of running cannot be held to it.
    pub fn changed(self, change: &Change, name: &str, runs: Under) -> Result<Rules, Refusal> {
        let can = runs.can();
        let asked = [
            (Rule::First, change.first.is_some()),
            (Rule::Cores, change.cores.is_some()),
            (Rule::Memory, change.memory.is_some()),
        ];
        let cannot = asked.iter().find(|(rule, asked)| *asked && !can.contains(rule));
        // What can take no rule at all is a program run directly on a Mac;
        // what takes some and not this one is a pod in Podman's machine,
        // asked who is first.
        let refused = cannot.map(|_| match can {
            [] => Refusal::MacNative { name: name.into() },
            _ => Refusal::MacFirst { name: name.into() },
        });
        tracing::debug!(
            name,
            ?runs,
            ?change,
            ?can,
            ?refused,
            "rules: whether what runs it can be held to the change"
        );
        if let Some(refused) = refused {
            return Err(refused);
        }
        Ok(Rules {
            first: change.first.unwrap_or(self.first),
            cores: change.cores.unwrap_or(self.cores),
            memory: change.memory.unwrap_or(self.memory),
        })
    }

    /// Whether every service of `card` fits in the most memory set for the
    /// whole program: a service that asks for more could never have it.
    pub fn fits(&self, name: &str, card: &Card) -> Result<(), Refusal> {
        let Some(most) = self.memory else { return Ok(()) };
        let over = card.services.iter().find_map(|s| {
            let asks = Memory(NonZeroU64::new(s.memory?)?);
            (asks > most).then(|| (s.name.clone(), asks))
        });
        tracing::debug!(name, %most, ?over, "rules: whether each service fits in the most memory set");
        match over {
            None => Ok(()),
            Some((service, asks)) => Err(Refusal::Smaller {
                name: name.into(),
                service,
                asks,
                most,
            }),
        }
    }
}

#[cfg(test)]
#[path = "rules/tests.rs"]
mod tests;
