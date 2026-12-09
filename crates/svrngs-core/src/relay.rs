// SPDX-License-Identifier: AGPL-3.0-or-later
//! A relay URL as every browser reaches it (u4-9; DESIGN §8): WebKit refuses n0's root-dotted hosts (REVIEW_FINDINGS
//! #52), so all pass [`dotless`].

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use url::Host;
pub use url::{ParseError, Url};

/// A relay as written (link, record or told), read dotless, or its [`ParseError`]: the one reading; svrngs-node's
/// `relay::parse` wraps it (#131).
pub fn parse(raw: &str) -> Result<Url, ParseError> {
    let parsed = raw.parse::<Url>().map(dotless);
    if let Err(e) = &parsed {
        tracing::debug!(target: "relay", raw, error = %e, "relay: refused — not a URL");
    }
    parsed
}

/// `url` with its host's trailing dot dropped, else `url` unchanged: a
/// host that is an address, or a domain written without one.
pub fn dotless(mut url: Url) -> Url {
    let Some(Host::Domain(host)) = url.host() else {
        tracing::debug!(target: "relay", %url, "relay: not a domain — kept as written");
        return url;
    };
    let Some(bare) = host.strip_suffix('.').filter(|h| !h.is_empty()) else {
        tracing::debug!(target: "relay", %url, "relay: no trailing dot — kept as written");
        return url;
    };
    let bare = String::from(bare);
    match url.set_host(Some(&bare)) {
        Ok(()) => tracing::debug!(target: "relay", %url, "relay: the host's trailing dot dropped"),
        // Unreachable for a domain that parsed with the dot; kept as
        // written, said, rather than guessed at.
        Err(e) => {
            tracing::debug!(target: "relay", %url, error = %e, "relay: the host without its dot did not parse — kept as written")
        }
    }
    url
}

/// Where a group meets (GROUP_RELAYS.md §7): its keeper's relays, the build's, then n0's, ordered by [`Meeting::decide`].
///
/// ```compile_fail
/// // A meeting by hand, its tiers left to `of`, does not compile.
/// let _ = svrngs_core::relay::Meeting { own: Default::default(), build: Default::default(), emergency: Default::default() };
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meeting {
    own: BTreeSet<Url>,
    build: BTreeSet<Url>,
    emergency: BTreeSet<Url>,
}

/// Which tier a computer meets its groups at (relay fallbacks;
/// n0-emergency): a closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    /// Its groups' own relays alone: an own HTTPS relay precedes the build's while it answers, and otherwise the
    /// build's fallback is not answering.
    Own,
    /// The build's fallback alone: it answers, so a browser holding only
    /// the published page's policy reaches this computer through it.
    Fallback,
    /// n0's public relays alone: neither the build's nor a group's own answers, so this is the emergency below ours
    /// (RELAY_COMMONS 2).
    Emergency,
    /// The build's too: no group it holds names one of its own.
    Unowned,
}

/// Which of ours answered at the last ask, as [`Meeting::decide`] reads
/// it: a closed set, since n0's comes in only while none of ours answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The tier that comes first: a group's own HTTPS relay when a group
    /// names one, else the build's fallback.
    First,
    /// Not the first, but the other of ours: the build's behind an own
    /// HTTPS relay, or a group's plain-HTTP own behind the build's.
    Second,
    /// None of ours.
    Neither,
}

impl Meeting {
    /// Own, build and emergency tiers, dotless; a build or emergency relay is never a group's own (svrn-docs
    /// rings/demo/runs/relay-fallbacks/2026-11-02).
    pub fn of(own: impl IntoIterator<Item = Url>, build: &[Url], emergency: &[Url]) -> Self {
        let build: BTreeSet<Url> = build.iter().cloned().map(dotless).collect();
        let emergency: BTreeSet<Url> = emergency.iter().cloned().map(dotless).collect();
        let own: BTreeSet<Url> = own
            .into_iter()
            .map(dotless)
            .filter(|r| !build.contains(r) && !emergency.contains(r))
            .collect();
        let meeting = Self {
            own,
            build,
            emergency,
        };
        tracing::debug!(target: "relay", own = ?meeting.own, build = ?meeting.build, emergency = ?meeting.emergency, "relay: where a group meets, its own relays as one tier, the build's as the second, n0's behind it as the third");
        meeting
    }

    /// Every own and build relay, once: what a link may carry. The emergency is held only while neither answers.
    pub fn relays(&self) -> impl Iterator<Item = &Url> {
        self.own.union(&self.build)
    }

    /// Where a member is dialled from a computer met at `tier`: own and build, and n0's at the emergency, where a member
    /// may be too (RELAY_COMMONS 2).
    pub fn dialled(&self, tier: Tier) -> impl Iterator<Item = &Url> {
        let n0 = (tier == Tier::Emergency).then_some(&self.emergency);
        tracing::debug!(target: "relay", ?tier, n0 = n0.is_some(), "relay: a member dialled at every own and build relay, and at n0's while this computer meets there");
        self.relays().chain(n0.into_iter().flatten())
    }

    /// The group's own tier: the relays svrngs asks whether they answer.
    pub fn own(&self) -> &BTreeSet<Url> {
        &self.own
    }

    /// Own-tier relays a page may take: HTTPS only, as an https page refuses plain HTTP (DESIGN §3); these precede the
    /// build's, plain-HTTP ones follow.
    pub fn own_https(&self) -> BTreeSet<Url> {
        let over_https = |r: &&Url| r.scheme() == "https";
        self.own.iter().filter(over_https).cloned().collect()
    }

    /// The build's tier: the fallback svrngs asks whether it answers, since
    /// it is the one a browser may reach (§7's correction).
    pub fn build(&self) -> &BTreeSet<Url> {
        &self.build
    }

    /// Where a computer of both groups meets: each tier joined.
    pub fn join(mut self, other: Meeting) -> Self {
        self.own.extend(other.own);
        self.build.extend(other.build);
        self.emergency.extend(other.emergency);
        self
    }

    /// The one decision (§7; n0-emergency; self-host): tier and endpoint relays from which `answers`: own HTTPS, then
    /// build, then own, then n0's emergency.
    pub fn decide(&self, answers: Answer) -> (Tier, BTreeSet<Url>) {
        let browsable = self.own_https();
        let first = answers == Answer::First;
        // A group naming none of its own has no second of ours: n0's.
        let to_n0 = answers == Answer::Neither || self.own.is_empty();
        let tier = match (
            self.build.is_empty(),
            self.own.is_empty(),
            !browsable.is_empty(),
        ) {
            (true, true, _) => Tier::Unowned,
            (true, false, _) => Tier::Own,
            _ if !first && to_n0 && !self.emergency.is_empty() => Tier::Emergency,
            (false, true, _) => Tier::Unowned,
            (false, false, true) if first => Tier::Own,
            (false, false, true) => Tier::Fallback,
            (false, false, false) if first => Tier::Fallback,
            (false, false, false) => Tier::Own,
        };
        let held = match tier {
            Tier::Own if !browsable.is_empty() && !self.build.is_empty() => browsable,
            Tier::Own => self.own.clone(),
            Tier::Emergency => self.emergency.clone(),
            _ => self.build.clone(),
        };
        tracing::debug!(target: "relay", ?tier, ?answers, held = held.len(), "relay: the tier a computer meets its groups at — a group's own HTTPS relay while it answers, else the build's fallback while it answers, else the group's own, else, while neither answers, n0's; the build's whatever answers when a group names none of its own");
        (tier, held)
    }

    /// A link's at most two relays: the issuer's home if met there, else own then build; beside it the build's first,
    /// so https pages keep a fallback (F2).
    pub fn carried(&self, home: Option<&Url>) -> Vec<Url> {
        let home = home.filter(|h| self.relays().any(|r| r == *h));
        let first = home.or(self.own.first()).or(self.build.first());
        let at_build = first.is_some_and(|f| self.build.contains(f));
        let beside = (if at_build { &self.own } else { &self.build }).first();
        let carried: Vec<&Url> = first.into_iter().chain(beside).collect();
        tracing::debug!(target: "relay", ?carried, at_build, "relay: a link carries the issuer's home first, else the group's own, and beside it the build's first, else the group's own");
        carried.into_iter().cloned().collect()
    }
}

#[cfg(test)]
#[path = "relay_tests.rs"]
mod tests;
