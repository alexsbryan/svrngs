// SPDX-License-Identifier: AGPL-3.0-or-later
//! One ask of a lend through this computer's door, said once as it begins
//! and once as it ends: the [`Event`] the kept totals are counted from
//! ([`super::usage`]), made where the door already holds its facts.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::SystemTime;

use super::usage::Usage;

/// An ask of a lend, as it began or as it ended.
#[derive(Clone, Debug)]
pub(crate) struct Event {
    /// When the ask began, on its end too.
    pub(super) at: SystemTime,
    pub(super) lend: String,
    pub(super) state: State,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum State {
    Began,
    /// How it ended, and the bytes of the request's body and the answer's.
    Ended {
        outcome: Outcome,
        received: u64,
        out: u64,
    },
}

/// How an ask ended (AGENTS 9).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Outcome {
    /// An answer was carried, the service's or svrngs's in its place when
    /// the service did not answer, with this status.
    Answered { status: u16 },
    /// No answer was carried: the asker left first, or the door ended it.
    Cut,
}

/// One ask from begun to ended: said as it begins ([`Ask::began`]), and as
/// this drops, with how it ended and what it carried.
pub(crate) struct Ask {
    usage: Usage,
    event: Event,
    /// How it ends: cut, unless an answer is carried.
    pub(super) outcome: Outcome,
    /// The request's body, counted as its own task reads it.
    pub(super) asked: Arc<AtomicU64>,
    /// The answer's body, as far as it was carried.
    pub(super) answered: u64,
}

impl Ask {
    /// An ask of `lend`, begun now, and said so.
    #[expect(
        clippy::disallowed_methods,
        reason = "the door's clock: when an ask began"
    )]
    pub(super) fn began(usage: &Usage, lend: String) -> Self {
        let event = Event {
            at: SystemTime::now(),
            lend,
            state: State::Began,
        };
        usage.said(&event);
        Self {
            usage: usage.clone(),
            event,
            outcome: Outcome::Cut,
            asked: Arc::default(),
            answered: 0,
        }
    }
}

impl Drop for Ask {
    fn drop(&mut self) {
        let (received, out) = (self.asked.load(Ordering::Relaxed), self.answered);
        let outcome = self.outcome;
        self.event.state = State::Ended {
            outcome,
            received,
            out,
        };
        self.usage.said(&self.event);
    }
}
