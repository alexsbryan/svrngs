// SPDX-License-Identifier: AGPL-3.0-or-later
//! What this computer's door is doing, said as it happens: each ask of a
//! lend it carries, another computer's of this one or this one's of
//! another, once as it begins and once as it ends; and each ask of this
//! computer it refuses before carrying it, once. An [`Event`] says who,
//! which lend, when, how much and how it ended, never what: it has no
//! field for a path, a header or a body, so none can leak. The kept totals
//! are counted from the same events ([`super::usage`]). The events are
//! kept nowhere: a program of this computer's that listens ([`router`])
//! hears those made from then on.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use axum::response::{IntoResponse, Response};
use serde::Serialize;
use tokio::sync::broadcast::{self, error::RecvError};

use super::usage::Usage;
use super::{LendRefusal, PersonKey};
use crate::iroh::Via;

/// How many events a listener may be behind: past it the oldest are gone,
/// and it is told how many ([`heard`]). An app's page opening is tens of
/// asks, two events each, so this is a hundred asks said between two reads;
/// held whole it is some tens of kilobytes.
pub(super) const KEPT: usize = 256;

/// The other person of an ask, as the door knows them: the group their key
/// stands in here, their name there, and their person's key
/// ([`PersonKey::resolved`]).
pub(crate) type Known = (String, crate::Person, PersonKey);

/// An ask of a lend, as it began or as it ended: a line of JSON to a
/// listener.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Event {
    /// One number for the events of one ask.
    id: u64,
    /// When the ask began, on its end too.
    #[serde(serialize_with = "rfc3339")]
    pub(super) at: SystemTime,
    pub(super) direction: Direction,
    /// None when no group held here names their key.
    person: Option<Who>,
    #[serde(skip_serializing_if = "Option::is_none")]
    group: Option<String>,
    /// The lend's name here; of an ask this computer sends, its label,
    /// which is all this computer asks it by.
    pub(super) lend: String,
    #[serde(flatten)]
    pub(super) state: State,
    path: Path,
}

#[derive(Clone, Debug, Serialize)]
struct Who {
    name: crate::Person,
    key: PersonKey,
}

/// Whose ask it is (AGENTS 9).
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Direction {
    AskedOfYou,
    YouAsked,
}

/// How an ask reached this computer, as iroh reads its connection's
/// selected path as the ask is made ([`Feed::ask`]); unknown where none
/// is read, as of an ask this computer sends: never guessed.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Path {
    Direct,
    Relayed,
    Unknown,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub(crate) enum State {
    Began,
    /// How it ended; the bytes of the bodies this computer received and
    /// sent; and how long the door carried it.
    Ended {
        #[serde(flatten)]
        outcome: Outcome,
        #[serde(rename = "in")]
        received: u64,
        out: u64,
        ms: u64,
    },
}

/// How an ask ended (AGENTS 9).
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub(crate) enum Outcome {
    /// An answer's head was carried, with this status: the service's, or
    /// the other computer's door's.
    Answered { status: u16 },
    /// This computer's door answered in the lend's place, by this kind.
    Refused { refusal: LendRefusal },
    /// It ended with no answer: its asker left first.
    Cut,
    /// The other computer was not reached ([`crate::iroh::Unsent::kind`]).
    Unreached { why: &'static str },
}

/// `at` in UTC to the millisecond, as RFC 3339 writes it.
fn rfc3339<S: serde::Serializer>(at: &SystemTime, to: S) -> Result<S::Ok, S::Error> {
    let at = chrono::DateTime::<chrono::Utc>::from(*at);
    to.serialize_str(&at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
}

/// Where the door says its asks: to the kept totals, and to whoever
/// listens now.
#[derive(Clone)]
pub(crate) struct Feed {
    pub(super) usage: Usage,
    live: broadcast::Sender<Event>,
    next: Arc<AtomicU64>,
}

impl Feed {
    pub(super) fn new(usage: Usage) -> Self {
        let (live, next) = (broadcast::channel(KEPT).0, Arc::default());
        Self { usage, live, next }
    }

    /// An ask of `lend`, made now and said to no one yet, which came by
    /// `via` if another computer's: said begun once its carrier begins
    /// ([`Ask::begun`]), and ended as it drops.
    #[expect(
        clippy::disallowed_methods,
        reason = "the door's clock: when an ask began"
    )]
    pub(crate) fn ask(
        &self,
        direction: Direction,
        who: Option<Known>,
        lend: String,
        via: Option<&Via>,
    ) -> Ask {
        let (group, person) = who
            .map(|(group, name, key)| (group, Who { name, key }))
            .unzip();
        let path = match via.and_then(Via::observe) {
            Some(seen) if seen.relay.is_some() => Path::Relayed,
            Some(seen) if seen.addr.is_some() => Path::Direct,
            _ => Path::Unknown,
        };
        let event = Event {
            id: self.next.fetch_add(1, Ordering::Relaxed),
            at: SystemTime::now(),
            direction,
            person,
            group,
            lend,
            state: State::Began,
            path,
        };
        Ask {
            feed: self.clone(),
            event,
            begun: None,
            outcome: Outcome::Cut,
            asked: Arc::default(),
            answered: Arc::default(),
        }
    }

    /// When the door first judged `lend`, its own, held as it is, as kept.
    pub(crate) async fn first_judged_held(&self, lend: crate::lend::LendName) -> Option<i64> {
        self.usage.first_judged_held(lend).await
    }

    /// `event`, a lend's state, kept where it changed ([`crate::events`]).
    pub(crate) fn kept(&self, event: crate::events::Event) {
        self.usage.changed(event);
    }

    /// `event` to the totals, if this computer's door carried another's
    /// ask, and to whoever listens now, waiting on neither: a listener that
    /// is behind loses the oldest, and no listener is no fault.
    fn say(&self, event: &Event, carried: bool) {
        tracing::debug!(target: "feed", ?event, carried, listening = self.live.receiver_count(), "feed: an ask said, counted in the kept totals if this computer's door carried it for another");
        if carried && matches!(event.direction, Direction::AskedOfYou) {
            self.usage.said(event);
        }
        let _ = self.live.send(event.clone());
    }
}

/// One ask, said ended as this drops, with how it ended and what it
/// carried: at once, for one the door refuses before carrying it, which is
/// so said once and counted in no total, as it never was.
pub(crate) struct Ask {
    feed: Feed,
    event: Event,
    /// Since when the door has carried it; never, for one refused first.
    begun: Option<Instant>,
    /// How it ends: cut, unless its carrier says otherwise.
    pub(crate) outcome: Outcome,
    /// The bytes of the request's body and of the answer's, each counted
    /// by the task that carries it.
    pub(crate) asked: Arc<AtomicU64>,
    pub(crate) answered: Arc<AtomicU64>,
}

impl Ask {
    /// The door carries it from now, and says so.
    pub(crate) fn begun(mut self) -> Self {
        self.begun = Some(super::now());
        self.feed.say(&self.event, true);
        self
    }
}

impl Drop for Ask {
    fn drop(&mut self) {
        let asked = self.asked.load(Ordering::Relaxed);
        let answered = self.answered.load(Ordering::Relaxed);
        // In and out are this computer's: what it is asked comes in, and
        // what it asks goes out.
        let (received, out) = match self.event.direction {
            Direction::AskedOfYou => (asked, answered),
            Direction::YouAsked => (answered, asked),
        };
        let (outcome, begun) = (self.outcome, self.begun);
        let ms = begun.map_or(0, |at| at.elapsed().as_millis() as u64);
        self.event.state = State::Ended {
            outcome,
            received,
            out,
            ms,
        };
        self.feed.say(&self.event, begun.is_some());
    }
}

/// `GET /v1/activity`: each event said from now on, a line of JSON each,
/// as it is said; a listener that fell behind is told how many it missed,
/// `{"missed":14}`, in their place. Asked as every route it is merged
/// beside is: as the person, and never by a page ([`crate::api::router`]).
pub(super) async fn heard(axum::extract::State(feed): axum::extract::State<Feed>) -> Response {
    let lines = n0_future::stream::unfold(feed.live.subscribe(), |mut live| async move {
        let line = match live.recv().await {
            Ok(event) => serde_json::to_string(&event).expect("an event is plain data, so JSON"),
            Err(RecvError::Lagged(missed)) => {
                tracing::debug!(target: "feed", missed, "feed: a listener fell behind, and is told how many events it missed");
                format!(r#"{{"missed":{missed}}}"#)
            }
            // The door is gone, and its feed with it.
            Err(RecvError::Closed) => return None,
        };
        Some((Ok::<_, std::convert::Infallible>(line + "\n"), live))
    });
    let kind = [(axum::http::header::CONTENT_TYPE, "application/x-ndjson")];
    (kind, axum::body::Body::from_stream(lines)).into_response()
}

pub(crate) fn router(feed: Feed) -> axum::Router {
    let heard = axum::routing::get(heard);
    axum::Router::new()
        .route("/v1/activity", heard)
        .with_state(feed)
}
