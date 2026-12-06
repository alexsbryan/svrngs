// SPDX-License-Identifier: AGPL-3.0-or-later
//! Where this computer meets its groups, in relay tiers (GROUP_RELAYS.md §7; RELAY_COMMONS 1, 2): a group's own HTTPS,
//! the build's, then n0's.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use svrngs_core::relay::{Answer, Meeting, Tier, Url};

use crate::iroh::RelayUrl;
use crate::node::Host;

/// How often svrngs asks the build's fallback: half iroh's 20-26 s re-check (iroh-1.0.2 socket.rs:2004), so a tier is
/// decided before iroh's next report.
pub const ASKED_EVERY: Duration = Duration::from_secs(10);

/// One relay's time to answer: iroh's `PROBES_TIMEOUT` (iroh-1.0.2 net_report/defaults.rs:23), so a relay svrngs calls
/// silent iroh would too.
pub const ANSWERS_WITHIN: Duration = Duration::from_secs(3);

/// Time to be registered at the build's fallback per ask: iroh's `NET_REPORT_TIMEOUT` (iroh-1.0.2 lib.rs:292), which
/// iroh advises waiting `online` for.
pub const REGISTERED_WITHIN: Duration = Duration::from_secs(iroh::NET_REPORT_TIMEOUT);

/// Unregistered asks in a row before the build's tier is left: a loss under 25 s is kept, past iroh's 16 s relay redial
/// cap (actor.rs:353). Review F2.
pub const LEFT_AFTER: u32 = 3;

/// Most asks a move to the build's tier is held off after one never registered (5 min); it doubles and resets on
/// registering, so a captive portal waits.
pub const HELD_AT_MOST: u32 = 30;

/// Why this computer meets a group the backup way, as the home page says it: a closed set, one per state the page has
/// words for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Away {
    /// The group's own HTTPS relay is not answering, so the build's fallback is the way in until it answers again
    /// (self-host).
    Unanswered,
    /// The group names no relay a phone may take (a page cannot use plain HTTP; self-host), so the build's is the way
    /// in while it answers.
    Fallback,
    /// Neither the build's nor a group's own answers: n0's public relays,
    /// the emergency behind ours.
    Emergency,
}

/// What this endpoint holds: where its groups meet ([`Host::refresh`]), the tier, relays, which of ours answered, and
/// relays `new` or `join` asked for.
#[derive(Debug, Clone)]
pub(crate) struct Held {
    meeting: Meeting,
    tier: Tier,
    /// The relays this endpoint is given now, as [`Host::decide`] holds
    /// them: what a test of the emergency reads, the meeting's three tiers
    /// apart from it.
    pub(crate) relays: BTreeSet<Url>,
    answers: Answer,
    pub(crate) asked: BTreeSet<Url>,
}

impl Held {
    /// What an endpoint built for `meeting`'s groups and the relays
    /// `asked` holds, the tier that comes first taken to answer until the
    /// first ask.
    pub(crate) fn built(meeting: Meeting, asked: BTreeSet<Url>) -> (Self, BTreeSet<Url>) {
        let (tier, relays) = meeting.decide(Answer::First);
        let held = Self {
            meeting,
            tier,
            relays: relays.clone(),
            answers: Answer::First,
            asked,
        };
        (held, relays)
    }
}

impl Host {
    /// Rereads where every held group meets, joined with relays `new` or `join` asked for. Read at a round's start and
    /// as a group is kept, never on an ask.
    pub(crate) fn refresh(&self) {
        let groups = self.rail.namespaces().inspect_err(|e| tracing::warn!(target: "tiers", error = %e, "tiers: the groups held cannot be listed, so this computer meets at the relays asked, else the build's"));
        let groups = groups.unwrap_or_default();
        self.held.send_modify(|h| {
            h.meeting = everywhere(&self.rail, &groups, &self.build, &self.emergency, &h.asked);
        });
    }

    /// The one decision applied (§7): the endpoint given the tier's relays and relieved of the rest, by which of ours
    /// `answers` (else the last ask's).
    pub(crate) async fn decide(&self, answers: Option<Answer>) {
        let (mut add, mut drop, mut was) = (Vec::new(), Vec::new(), Tier::Own);
        self.held.send_modify(|held| {
            let answers = answers.unwrap_or(held.answers);
            let (tier, relays) = held.meeting.decide(answers);
            add.extend(relays.difference(&held.relays).cloned());
            drop.extend(held.relays.difference(&relays).cloned());
            was = held.tier;
            (held.tier, held.relays, held.answers) = (tier, relays, answers);
        });
        let tier = self.held.borrow().tier;
        if tier != was {
            tracing::debug!(target: "tiers", from = ?was, to = ?tier, "tiers: this computer meets its groups at another tier now");
        }
        let add: Vec<_> = add.into_iter().map(RelayUrl::from).collect();
        let drop: Vec<_> = drop.into_iter().map(RelayUrl::from).collect();
        tracing::debug!(target: "tiers", ?add, ?drop, ?tier, "tiers: relays given to this computer's endpoint, and taken from it");
        self.transport.relays(add, drop).await;
    }

    /// Relays `new --relay` or a joined link asks for, held as a group's own before the group is kept. Asking what a
    /// link is for holds none.
    pub async fn meet_at(&self, own: &[Url]) {
        self.held
            .send_modify(|held| held.asked.extend(own.iter().cloned()));
        self.refresh();
        self.decide(None).await;
    }

    /// Asks the first tier each [`ASKED_EVERY`]: at it, whether registered (review F1), left after [`LEFT_AFTER`]
    /// misses (F2); not at it, whether it answers.
    pub(crate) async fn check(self: Arc<Self>) {
        let (mut every, mut misses, mut reached) = (tokio::time::interval(ASKED_EVERY), 0, false);
        let (mut wait, mut held_for) = (0, 0);
        loop {
            every.tick().await;
            let Held { meeting, tier, .. } = self.held.borrow().clone();
            let (first, _, first_is_own) = tiers(&meeting);
            let at_first = if first_is_own {
                tier == Tier::Own
            } else {
                matches!(tier, Tier::Fallback | Tier::Unowned)
            };
            let holding = !at_first && held_for > 0;
            if holding {
                held_for -= 1;
                tracing::debug!(target: "tiers", misses, wait, left = held_for, "tiers: the tier that comes first not asked — a move there registered nowhere, so moves are held off");
            }
            let ask = !at_first && !holding;
            // With no first tier there is nothing to answer: the groups' own tier stands, and a group asked for next
            // starts at the build's until an ask says so.
            let answered = first.is_empty()
                || match at_first {
                    true => self.registered(&first).await,
                    false => ask && any_answers(&*self.transport, &first).await,
                };
            misses = if answered { 0 } else { misses + 1 };
            // A move to the first tier that never registered holds the next
            // off, twice as long each time; a registration ends the hold.
            if at_first && !answered && !reached {
                wait = (wait * 2).clamp(1, HELD_AT_MOST);
                held_for = wait;
            } else if at_first && answered {
                wait = 0;
            }
            // Kept only once reached: a reached tier lost for a moment is held; one never reached, or left by a
            // person's press during this ask, is left at once.
            let pressed = self.held.borrow().tier != tier;
            let kept = !pressed && at_first && !answered && reached && misses < LEFT_AFTER;
            reached = at_first && (answered || kept);
            tracing::debug!(target: "tiers", first = first.len(), ?tier, answered, misses, reached, pressed, kept, wait, "tiers: whether the tier that comes first answers, at it whether this endpoint is registered there; a miss short of LEFT_AFTER in a row keeps one this computer reached");
            let answer = self.second(answered || kept, &meeting).await;
            // An answer is about the meeting asked; a `new` or `join` during the ask changes it, so it is not decided
            // on (crates/svrngs/tests/new_relay.rs).
            if self.held.borrow().meeting != meeting {
                tracing::debug!(target: "tiers", ?answer, "tiers: the meeting changed while its tiers were asked, so this answer decides nothing and the next ask starts afresh");
                (misses, reached, wait, held_for) = (0, false, 0, 0);
                continue;
            }
            self.decide(Some(answer)).await;
        }
    }

    /// The home page's button (KEEP_GOING_AT_HOME 7): asks the first tier now and, if silent, leaves at once; says
    /// stayed, moved or backup once registered.
    pub(crate) async fn check_now(&self) -> &'static str {
        let meeting = self.held.borrow().meeting.clone();
        let (first, _, first_is_own) = tiers(&meeting);
        let answered = first.is_empty() || any_answers(&*self.transport, &first).await;
        let answer = self.second(answered, &meeting).await;
        self.decide((!answered).then_some(answer)).await;
        let (tier, held) = meeting.decide(answer);
        let moved = !answered && self.registered(&held).await;
        tracing::debug!(target: "tiers", answered, moved, first_is_own, ?tier, "tiers: a person asked now whether the tier that comes first answers, and left it if not");
        match (answered, moved) {
            (true, _) if first_is_own => "stayed-own",
            (true, _) => "stayed",
            (_, true) if tier == Tier::Emergency => "backup",
            (_, true) if first_is_own && !meeting.build().is_empty() => "moved-public",
            (_, true) => "moved",
            _ => "nowhere",
        }
    }

    /// Which of ours answers when the first tier does not: the other, asked once, else neither, and n0's comes in
    /// (RELAY_COMMONS 2); `first` if it did.
    async fn second(&self, first: bool, meeting: &Meeting) -> Answer {
        if first {
            return Answer::First;
        }
        let (_, second, _) = tiers(meeting);
        let answers = !second.is_empty() && any_answers(&*self.transport, &second).await;
        tracing::debug!(target: "tiers", second = second.len(), answers, "tiers: the first tier silent, whether the other of ours answers; n0's only while neither does");
        if answers {
            Answer::Second
        } else {
            Answer::Neither
        }
    }

    /// Whether this endpoint's home relay is one of `relays` and connected, its handshake done, within
    /// [`REGISTERED_WITHIN`] (iroh-1.0.2 endpoint.rs:1384).
    async fn registered(&self, relays: &BTreeSet<Url>) -> bool {
        use n0_future::StreamExt as _;
        let mut homes = self.transport.homes();
        let at = |h: &RelayUrl| relays.contains(&h.clone().into());
        let registered =
            tokio::time::timeout(REGISTERED_WITHIN, homes.any(|homes| homes.iter().any(at))).await;
        tracing::debug!(target: "tiers", ?registered, "tiers: whether this endpoint is registered at the relays asked of");
        registered.unwrap_or(false)
    }

    /// Where a group made here with no relay named meets: where this computer is met now, else its own relays;
    /// `Host::keep_group` leaves the build's out.
    pub fn made_at(&self) -> Vec<Url> {
        let held = self.held.borrow();
        let own = held
            .relays
            .iter()
            .filter(|r| held.meeting.own().contains(*r));
        let at = self
            .home()
            .map_or_else(|| own.cloned().collect(), |h| vec![h]);
        tracing::debug!(target: "tiers", ?at, "tiers: where a group made here meets, where this computer is met now, else the own relays it holds");
        at
    }

    /// This computer's home relay now, if it has reached one.
    pub fn home(&self) -> Option<Url> {
        self.transport
            .addr()
            .relay_urls()
            .next()
            .cloned()
            .map(Into::into)
    }

    /// Why this computer meets `group` the backup way: at the build's fallback (own relay silent, or plain HTTP) or
    /// n0's emergency. `None` otherwise.
    pub(crate) fn at_fallback(&self, group: &str) -> Option<Away> {
        let (home, tier) = (self.home(), self.held.borrow().tier);
        let meeting = self.meeting(group);
        let own = meeting.own().clone();
        let away = home.as_ref().is_some_and(|h| match tier {
            Tier::Emergency => true,
            Tier::Fallback => !own.is_empty() && !own.contains(h),
            _ => false,
        });
        let away = away.then(|| match tier {
            Tier::Emergency => Away::Emergency,
            _ if meeting.own_https().is_empty() => Away::Fallback,
            _ => Away::Unanswered,
        });
        tracing::debug!(target: "tiers", group, home = ?home.as_ref().map(Url::as_str), ?tier, ?away, "tiers: why this computer meets the group the backup way, as the home page is told");
        away
    }

    /// Says each move of this computer's home until the node stops; the record hears at the next round's start
    /// ([`Self::say_relay`]), not here.
    pub(crate) async fn moved(self: Arc<Self>) {
        use n0_future::StreamExt as _;
        let mut addrs = self.transport.addrs();
        let mut home = None;
        while let Some(addr) = addrs.next().await {
            let now = addr.relay_urls().next().cloned().map(Url::from);
            if now == home {
                continue;
            }
            let held = self.rail.namespaces().unwrap_or_default();
            let fallback: Vec<&String> = held
                .iter()
                .filter(|g| self.at_fallback(g).is_some())
                .collect();
            tracing::debug!(target: "tiers", from = ?home.as_ref().map(Url::as_str), to = ?now.as_ref().map(Url::as_str), ?fallback, "tiers: this computer meets its groups at another relay now, the groups it meets at their fallback named");
            home = now;
        }
    }
}

/// Where `groups` under `rail` meet, joined with the relays `asked`; with neither, the build's tier alone; `emergency`
/// the third tier ([`behind`]).
pub(crate) fn everywhere(
    rail: &crate::RingRail,
    groups: &[String],
    build: &[Url],
    emergency: &[Url],
    asked: &BTreeSet<Url>,
) -> Meeting {
    let asked = (!asked.is_empty()).then(|| Meeting::of(asked.iter().cloned(), build, emergency));
    let each = groups
        .iter()
        .map(|g| crate::group::meeting(rail, g, build, emergency));
    each.chain(asked)
        .reduce(Meeting::join)
        .unwrap_or_else(|| Meeting::of([], build, emergency))
}

/// n0's public relays, the emergency tier behind the build's (RELAY_COMMONS 1); [`Meeting::decide`] holds none when the
/// build names no relay.
pub(crate) fn behind() -> Vec<Url> {
    crate::relay::n0_relays()
        .urls::<Vec<RelayUrl>>()
        .into_iter()
        .map(Into::into)
        .collect()
}

/// The tiers of ours asked, in order, and whether the first is the group's own: own HTTPS then build's, else build's
/// then own plain HTTP. One decider.
fn tiers(meeting: &Meeting) -> (BTreeSet<Url>, BTreeSet<Url>, bool) {
    let own_https = meeting.own_https();
    match own_https.is_empty() {
        true => (meeting.build().clone(), meeting.own().clone(), false),
        false => (own_https, meeting.build().clone(), true),
    }
}

/// Whether any of `relays` answers `net`'s ask ([`answers`]), all asked
/// at once.
async fn any_answers(net: &dyn crate::iroh::Net, relays: &BTreeSet<Url>) -> bool {
    let asks = relays.iter().map(|r| net.answers(r));
    n0_future::join_all(asks).await.contains(&true)
}

/// Whether `relay` answers within [`ANSWERS_WITHIN`]: plain HTTP by `GET /ping` 200 (iroh-relay http.rs:15); HTTPS by a
/// TCP connect (no TLS client).
#[expect(clippy::disallowed_methods, reason = "dial: a relay")]
pub(crate) async fn answers(relay: &Url) -> bool {
    let host = relay
        .host_str()
        .unwrap_or_default()
        .trim_matches(['[', ']'])
        .to_string();
    let asked = async {
        let mut at =
            tokio::net::TcpStream::connect((host.as_str(), relay.port_or_known_default()?))
                .await
                .ok()?;
        if relay.scheme() != "http" {
            return Some(true);
        }
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        let ask = format!("GET /ping HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
        at.write_all(ask.as_bytes()).await.ok()?;
        let mut said = [0u8; 12];
        at.read_exact(&mut said).await.ok()?;
        Some(said.ends_with(b" 200"))
    };
    let said = tokio::time::timeout(ANSWERS_WITHIN, asked).await;
    tracing::debug!(target: "tiers", %relay, ?said, "tiers: whether a group's own relay answers");
    matches!(said, Ok(Some(true)))
}
