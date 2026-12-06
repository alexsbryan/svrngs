//! What a copy does with a change reviving a row whose re-adding set is missing (APP_STATE §8, q9). svrngs keeps N;
//! today's, H and P stay as variants.

/// A copy's rule for that moment. `Rule::default()` is the one svrngs keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rule {
    /// Upstream cr-sqlite, and the fork before its patch (6a59c477). The
    /// reference is the join of every admissible set.
    Today,
    /// N, "a new life starts empty", the rule svrngs keeps: a revived row carries nothing from its earlier life. The
    /// fork's engine changed to match the join.
    #[default]
    NewLifeEmpty,
    /// H: a set is held while a column change past the copy's length lacks its row-level change; held sets are relayed
    /// and judged again at every take.
    WaitForLife,
    /// P, contiguous per device: a set applies once every earlier set of its device is counted. Newcomers adopt the
    /// source's marks (APP_STATE §4).
    Contiguous,
}

impl Rule {
    pub const ALL: [Rule; 4] = [Rule::Today, Rule::NewLifeEmpty, Rule::WaitForLife, Rule::Contiguous];

    /// The rule's name in the brief and the report: today, N, H or P.
    pub fn name(self) -> &'static str {
        match self {
            Rule::Today => "today",
            Rule::NewLifeEmpty => "N",
            Rule::WaitForLife => "H",
            Rule::Contiguous => "P",
        }
    }

    /// A rule by its name, as `W1_RULES` lists them.
    pub fn named(name: &str) -> Rule {
        Rule::ALL
            .into_iter()
            .find(|r| r.name() == name)
            .unwrap_or_else(|| panic!("no rule {name}: today, N, H or P"))
    }
}
