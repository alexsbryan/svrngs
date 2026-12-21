//! The lender's terms from `x-svrngs-terms`, and whether a start may go now: facts read fresh each check; a missing
//! one blocks.

use serde::Deserialize;

/// What svrngs tells the adapter of its lender's terms for the lend: the allowances and conditions as set.
#[derive(Debug, Default, Deserialize)]
pub struct Terms {
    #[serde(default)]
    pub allowances: Vec<Allowance>,
    #[serde(default)]
    pub conditions: Vec<Condition>,
}

#[derive(Debug, Deserialize)]
pub struct Allowance {
    pub measure: serde_json::Value,
    pub per_person: u64,
    #[serde(default)]
    pub period: u32,
}

#[derive(Debug, Deserialize)]
pub struct Condition {
    pub reading: String,
    pub bound: Bound,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bound {
    AtLeast(u64),
    MoreThan(u64),
}

/// The readings this adapter can take, by the names it declares.
pub const IDLE: &str = "model.idle_seconds";
pub const MEMORY: &str = "memory.available_bytes";

impl Terms {
    /// The allowance of `unit` this adapter counts, if its lender set one: its limit and period.
    pub fn allowance(&self, unit: &str) -> Option<(u64, u32)> {
        let ours = |a: &&Allowance| a.measure == serde_json::json!({ "service": unit });
        self.allowances.iter().find(ours).map(|a| (a.per_person, a.period))
    }
}

/// The facts read now: whether the owner is using the model, how long since they last did, and the host's memory.
#[derive(Debug, Clone, Copy)]
pub struct Facts {
    pub owner_active: bool,
    pub idle_seconds: Option<u64>,
    pub memory: Option<u64>,
}

/// Why a start waits: said to the person, never with the reading itself (HOUSE_ACCESS_RIGOR "Start with").
#[derive(Debug, PartialEq, Eq)]
pub enum Waits {
    OwnerActive,
    /// Not idle long enough: how many seconds more.
    Idle(u64),
    Memory,
    /// A reading this adapter can't take, or couldn't now.
    Unknown(String),
}

/// Whether a start may go ahead under `conditions` with `facts`: every condition holds, or the first that doesn't.
pub fn may_start(conditions: &[Condition], facts: Facts) -> Result<(), Waits> {
    for c in conditions {
        let fact = match c.reading.as_str() {
            IDLE if facts.owner_active => return Err(Waits::OwnerActive),
            IDLE => facts.idle_seconds,
            MEMORY => facts.memory,
            other => return Err(Waits::Unknown(other.to_string())),
        };
        let Some(fact) = fact else {
            return Err(Waits::Unknown(c.reading.clone()));
        };
        let holds = match c.bound {
            Bound::AtLeast(n) => fact >= n,
            Bound::MoreThan(n) => fact > n,
        };
        match (holds, c.reading.as_str(), c.bound) {
            (true, ..) => {}
            (false, IDLE, Bound::AtLeast(n)) => return Err(Waits::Idle(n - fact)),
            (false, IDLE, Bound::MoreThan(n)) => return Err(Waits::Idle(n + 1 - fact)),
            (false, ..) => return Err(Waits::Memory),
        }
    }
    Ok(())
}

impl Waits {
    pub fn words(&self) -> String {
        match self {
            Waits::OwnerActive => {
                "Its lender is using the model now; it starts others' requests once they stop.".into()
            }
            Waits::Idle(more) => format!("Its lender used the model recently; try again in {more} seconds."),
            Waits::Memory => "Its computer doesn't have the memory free for it now; try again later.".into(),
            Waits::Unknown(reading) => format!("It can't read {reading} now, so it starts nothing; try again later."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The demo's terms: 900 s idle at least, more than 8 GB free (HOUSE_ACCESS_RIGOR §2).
    fn demo() -> Vec<Condition> {
        let terms = serde_json::json!({ "conditions": [
            { "reading": IDLE, "bound": { "at_least": 900 } }, { "reading": MEMORY, "bound": { "more_than": 8_000_000_000u64 } } ] });
        serde_json::from_value::<Terms>(terms).unwrap().conditions
    }

    fn facts(idle: Option<u64>, memory: Option<u64>) -> Facts {
        Facts {
            owner_active: false,
            idle_seconds: idle,
            memory,
        }
    }

    /// The edges the demo names, each alone. Planted: `>` for at least; `>=` for more than.
    #[test]
    fn idle_and_memory_hold_at_their_exact_edges() {
        let free = Some(8_000_000_001);
        assert_eq!(
            may_start(&demo(), facts(Some(899), free)),
            Err(Waits::Idle(1)),
            "899 idle seconds blocks"
        );
        assert_eq!(may_start(&demo(), facts(Some(900), free)), Ok(()), "900 permits");
        assert_eq!(
            may_start(&demo(), facts(Some(900), Some(8_000_000_000))),
            Err(Waits::Memory),
            "exactly 8 GB blocks"
        );
        assert_eq!(may_start(&demo(), facts(Some(900), free)), Ok(()), "just above passes");
    }

    /// An active owner, a stale or missing reading, or one this adapter can't take, blocks a start.
    #[test]
    fn an_active_owner_or_a_missing_reading_blocks() {
        let free = Some(9_000_000_000);
        let active = Facts {
            owner_active: true,
            idle_seconds: Some(10_000),
            memory: free,
        };
        assert_eq!(may_start(&demo(), active), Err(Waits::OwnerActive));
        assert_eq!(
            may_start(&demo(), facts(Some(10_000), None)),
            Err(Waits::Unknown(MEMORY.into()))
        );
        assert_eq!(may_start(&demo(), facts(None, free)), Err(Waits::Unknown(IDLE.into())));
        let other = serde_json::json!({ "conditions": [{ "reading": "gpu.temperature", "bound": { "at_least": 1 } }] });
        let other = serde_json::from_value::<Terms>(other).unwrap().conditions;
        assert_eq!(
            may_start(&other, facts(Some(10_000), free)),
            Err(Waits::Unknown("gpu.temperature".into()))
        );
    }

    /// The allowance of the unit this adapter counts is found by its measure; another's is not this adapter's.
    #[test]
    fn its_allowance_is_found_by_its_unit() {
        let terms = serde_json::json!({ "allowances": [
            { "measure": "http-body-out", "per_person": 1, "reset": "explicit" },
            { "measure": { "service": "tokens" }, "per_person": 100_000, "reset": "explicit", "period": 2 } ] });
        let terms: Terms = serde_json::from_value(terms).unwrap();
        assert_eq!(terms.allowance("tokens"), Some((100_000, 2)));
        assert_eq!(terms.allowance("words"), None);
    }
}
