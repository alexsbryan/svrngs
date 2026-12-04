//! Who keeps each app: give's one fold (svrn-docs rings/current/GIVE.md §7,
//! §7a decision 2). The keeper program folds it to know whether to lend an
//! app; the carried page folds it to say who keeps one, and to offer a
//! takeover when the keeper is gone (GIVE.md §3 scenes 4 and 5). Two implementations would be two
//! deciders (AGENTS.md 8), so this one is built twice: linked by the keeper
//! program, and to plain JavaScript for the page (apps/give/build.sh).
//!
//! It reads give's own acts, `give/<kind>` with the prefix taken off, in the
//! record's order, as `GET /svrngs/acts` gives them to the page and the
//! keeper program reads them from `/v1/rail/log`:
//!
//! - `ready {cannot?, stops?, rules?}`: the computer that wrote it can keep
//!   apps (it has Podman and the keeper program). Any computer of any
//!   member may say it (who may keep is the operator's to answer, CHARTER;
//!   any member until then). Its latest says whether its program stops an
//!   app with a copy (`stops`), and the rules its fold reads by
//!   ([`RULES`]), which a program from before either never says.
//! - `started {app, card, agreed?}`: the writer's computer keeps an app
//!   nobody keeps, from fresh state.
//! - `moved {app, card, over, from, sum}`: the computer that keeps it, on
//!   a yes to an offer, hands it to the computer offered, which starts from
//!   the snapshot `from` once its copy there sums to `sum`. Every move is a
//!   person's yes (CHARTER), so a move with none counts nowhere.
//! - `taken {app, card, over, from, sum, agreed?}`: the writer's computer
//!   keeps it from the copy `from`, once its copy there sums to `sum`: the
//!   keeper gone, a copy that did not start, or a copy as a computer had it
//!   started instead. It is a person's yes, as every takeover is. Over a
//!   keeper that runs, it stands only for one of those three: the keeper
//!   answered last [`GONE`] or more before the act's own time, said its copy
//!   did not start, or `from` is a copy as a computer had it.
//! - `copied {app, card, over, from, sum}`: the writer's computer took a
//!   copy of the app's state, kept by the act `over`, into the group's
//!   folder at `from`. Over the keeping that stands, it is the keeper's own
//!   copy, and its answer that it is still there; over any other, it is the
//!   state a computer had after another took the app over, kept apart as
//!   that computer had it (`had`), never merged (GIVE.md §3 scene 5), and
//!   only from the computer that kept it by `over`.
//!
//! Those two rules hold once every computer that can keep says its program
//! reads by them (`ready`'s `rules`): a program from before them folds a
//! takeover or a copy they refuse as standing, and starts, stops or lends by
//! that, so until then the fold reads both as it did, and every keeper
//! program reads the group's record alike.
//! - `failed {app, over}`: the computer that keeps it says the copy it
//!   started from did not start, so the copy before it is offered.
//! - `offered {app, over, to}`: the person whose computer keeps it offers
//!   it to the computer `to` (GIVE.md §3 scene 3, "Move it to…").
//! - `accepted {app, offer, agreed?}` and `declined {app, offer}`: the
//!   person of that computer says yes or no to the offer, a yes with their
//!   own answer to the card's asks, since a game's terms bind whoever runs
//!   it. A no leaves everything as it was.
//! - `stop_asked {app, over}`: the person whose computer keeps it asks it
//!   stopped with a copy (docs/APP_ACCESS_AND_STOP.md B): the keeping is
//!   then stop pending, and nothing moves, takes or starts it until its
//!   computer has stopped it. A waiting offer of it is over.
//! - `stop_begun`, `stop_failed {step, why}` and `stopped {card, from,
//!   sum}`, each `{app, over, stop}`: the computer that keeps it, and no
//!   other, says it began the stop the act `stop` asked, that a step of it
//!   failed (the stop still pending), or that it is stopped, unlent, and
//!   its last copy kept at `from`. A stopped app starts again only by a
//!   `taken` from exactly that copy, a person's explicit act.
//!
//! A `moved` is a copy too, the keeper's last. Each of the keeper's copies
//! stands while it is among that computer's newest [`KEEP`]; one that did
//! not start never stands again. What a takeover starts from now is `next`:
//! the newest copy standing, or, once a copy did not start, the newest
//! before it. Whether the keeper is gone needs a clock, so it is asked
//! with one: `now`, and [`GONE`].
//!
//! Each of `started`, `moved` and `taken` names the keeping it follows,
//! `over` (none for a start), so two at once stand by admission order: the first follows the
//! keeping there was, and the later follows one that is gone (`stale`).
//! `card` is the card's version and `from` the snapshot each starts from.
//! An act refused is said with why, never dropped (AGENTS.md 1), and each
//! caller traces it.

use std::collections::BTreeMap;

use serde_json::{Value, json};

/// How often the computer that keeps an app snapshots its state into the
/// group's folder, in seconds: minutes apart, as the operator conceded
/// (CHARTER, "snapshots are minutes apart, plus one at each clean stop").
/// Five minutes loses at most that much play to a computer that goes away,
/// and writes twelve copies an hour for the folder to carry, of which
/// [`KEEP`] stay. Here, beside the fold, because the keeper program takes
/// its copies this often and the page reads them.
pub const EVERY: u64 = 5 * 60;

/// How many of its own snapshots of an app a computer leaves in the
/// folder: the newest, the one before it for when the newest does not
/// start (GIVE.md §3 scene 4), and one more for a second failure. Older
/// ones are removed, so the folder every member holds stays bounded.
pub const KEEP: usize = 3;

/// How long the computer that keeps an app may go without answering, in
/// seconds, before the page offers to keep it elsewhere: three of its
/// copies missed. One missed copy is a computer asleep for a few minutes
/// or a copy slow to write; three is fifteen minutes of a group's game
/// gone, and still short of a person giving up on it (GIVE.md §3 scene 4).
pub const GONE: u64 = 3 * EVERY;

/// The rules this fold reads by, which a keeper program says in its
/// `ready`: 1, a takeover of a keeper that runs, and a copy as a computer
/// had it, each held to what the page offers (`taken`, `copied`, above).
pub const RULES: u64 = 1;

/// How an app came to its keeper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Started,
    Moved,
    Taken,
}

impl How {
    fn as_str(self) -> &'static str {
        match self {
            How::Started => "started",
            How::Moved => "moved",
            How::Taken => "taken",
        }
    }
}

/// An offer of an app to another computer, and its answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub act: String,
    /// The key of the computer it is offered to, and that computer's person.
    pub to: String,
    pub person: String,
    pub person_key: String,
    pub since: i64,
    pub answer: Answer,
    /// Whether that person said yes to the card's asks with their yes.
    pub agreed: bool,
}

/// What the person an offer names has said to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Waiting,
    Yes,
    No,
}

impl Answer {
    fn as_str(self) -> &'static str {
        match self {
            Answer::Waiting => "waiting",
            Answer::Yes => "yes",
            Answer::No => "no",
        }
    }
}

/// Who keeps one app now, and from what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keeping {
    /// The key of the computer that keeps it.
    pub keeper: String,
    pub person: String,
    pub person_key: String,
    /// The act that made it the keeper.
    pub act: String,
    pub how: How,
    /// The snapshot it starts from, a path in the group's folder; none for
    /// fresh state.
    pub from: Option<String>,
    /// What the snapshot's files sum to, for a move: the keeper starts from
    /// it only once its copy there sums the same.
    pub sum: Option<String>,
    /// The card's version it runs.
    pub card: String,
    /// Whether whoever keeps it said yes to the card's asks.
    pub agreed: bool,
    pub since: i64,
    /// The last offer of it to another computer, while this keeping lasts.
    pub offer: Option<Offer>,
    /// When the computer that keeps it last said anything of it: this
    /// keeping's act, a copy, or that its copy did not start.
    pub answered: i64,
    /// That the copy it started from did not start, as its computer said.
    pub failed: Option<Failed>,
    pub state: State,
}

impl Keeping {
    /// Whether the computer that keeps it has gone [`GONE`] without
    /// answering, at `now` in seconds: only while it runs, since a stop
    /// asked or done is no keeper gone, and nothing takes it over.
    pub fn gone(&self, now: i64) -> bool {
        self.state == State::Running && now.saturating_sub(self.answered) >= GONE as i64
    }
}

/// Whether a kept app runs for its group, or its person asked it stopped
/// with a copy (docs/APP_ACCESS_AND_STOP.md B4). No keeping is never kept,
/// never stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Running,
    /// Asked; its computer has not said it is stopped.
    StopPending(Stop),
    /// Its computer stopped it and kept this copy, its last, to start again
    /// from.
    Stopped(Stop, Copy),
}

impl State {
    fn as_str(&self) -> &'static str {
        match self {
            State::Running => "running",
            State::StopPending(_) => "stop_pending",
            State::Stopped(..) => "stopped",
        }
    }

    /// Why nothing offers, answers, moves or takes a keeping stopping or
    /// stopped; none while it runs.
    fn refusal(&self) -> Option<Refusal> {
        match self {
            State::Running => None,
            State::StopPending(s) => Some(Refusal::Stopping { stop: s.act.clone() }),
            State::Stopped(s, _) => Some(Refusal::Stopped { stop: s.act.clone() }),
        }
    }
}

/// A person's stop of a kept app, and what its computer has said of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    /// The `stop_asked` act, and its writer.
    pub act: String,
    pub person: String,
    pub person_key: String,
    pub since: i64,
    /// The computer's `stop_begun`, once it said it began.
    pub begun: Option<String>,
    /// The latest step it said failed.
    pub failed: Option<StopFailed>,
}

/// A step of a stop that failed, as the computer that keeps the app said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopFailed {
    pub act: String,
    pub step: StopStep,
    pub why: String,
    pub since: i64,
}

/// The steps of a stop that can fail, in their order
/// (docs/APP_ACCESS_AND_STOP.md §4): unlending it, stopping it, keeping
/// its last copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopStep {
    Unlend,
    Stop,
    Copy,
}

impl StopStep {
    pub fn as_str(self) -> &'static str {
        match self {
            StopStep::Unlend => "unlend",
            StopStep::Stop => "stop",
            StopStep::Copy => "copy",
        }
    }

    fn parse(step: &str) -> Option<StopStep> {
        [StopStep::Unlend, StopStep::Stop, StopStep::Copy]
            .into_iter()
            .find(|s| s.as_str() == step)
    }
}

/// A computer's word that the copy it started from did not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    pub act: String,
    pub since: i64,
}

/// A copy of an app's state in the group's folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    /// The act that names it: a `copied`, or a `moved`.
    pub act: String,
    /// The computer that took it, and its person.
    pub computer: String,
    pub person: String,
    pub person_key: String,
    pub from: String,
    pub sum: String,
    pub card: String,
    pub since: i64,
    /// Taken after another computer took the app over: the state its
    /// computer had, kept apart.
    pub had: bool,
    /// A keeper started from it, and it did not start.
    pub failed: bool,
}

/// A computer that said it can keep apps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Computer {
    pub person: String,
    pub person_key: String,
    pub since: i64,
    /// Whether its latest `ready` says its program stops an app with a
    /// copy: a program from before that cannot carry out a stop, so none
    /// is asked of it, and it starts no stopped app again.
    pub stops: bool,
    /// The [`RULES`] its latest `ready` says its program folds by; none
    /// said, 0.
    pub rules: u64,
}

/// Why an act counts nowhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Voided,
    /// A correction counts through the act it voids, which the record marks.
    Correction {
        corrects: String,
    },
    NotGives {
        kind: String,
    },
    Missing {
        field: &'static str,
        kind: String,
    },
    /// The writer, or the computer a move names, never said it can keep.
    CannotKeep {
        computer: String,
    },
    /// It followed a keeping that is not the one there was.
    Stale {
        kept: Option<String>,
        over: Option<String>,
    },
    /// A move, a copy over the keeping that stands, or a word that it did
    /// not start, from a computer that does not keep the app.
    NotTheKeeper {
        writer: String,
        keeper: String,
    },
    /// An offer from a person other than the one whose computer keeps it.
    NotYours {
        writer: String,
        keeper: String,
    },
    /// An offer to the computer that keeps it.
    KeptThere {
        computer: String,
    },
    /// An offer while one said yes to stands: the app is moving.
    Moving {
        offer: String,
    },
    /// An answer to an offer that is not the one waiting.
    NotOffered {
        answers: String,
        waiting: Option<String>,
    },
    /// An answer from a person other than the one the offer names.
    NotAsked {
        writer: String,
        asked: String,
    },
    /// A move that follows no yes to an offer.
    NoYes,
    /// A stop asked by a person other than the one whose computer keeps it.
    NotYoursToStop {
        writer: String,
        keeper: String,
    },
    /// Anything but its computer's word on it, while a stop is pending.
    Stopping {
        stop: String,
    },
    /// Anything but a start again from its copy, once stopped.
    Stopped {
        stop: String,
    },
    /// A start again of a stopped app from another copy than its last.
    NotTheCopy {
        copy: String,
    },
    /// A stop of an app whose computer's program can't carry one out, or a
    /// start again on such a computer.
    OldProgram {
        computer: String,
    },
    /// A computer's word on a stop that is not the one pending.
    NotThatStop {
        names: String,
        pending: Option<String>,
    },
    /// A stop step not among [`StopStep`]'s.
    UnknownStep {
        step: String,
    },
    /// A takeover of a keeper that runs, answered within [`GONE`] of it,
    /// whose copy started, from a copy that is not one as a computer had it.
    Answering {
        keeper: String,
        answered: i64,
    },
    /// A copy as a computer had it, from a computer that never kept the
    /// app by the act it names.
    NeverKept {
        writer: String,
        over: String,
    },
}

/// An act the fold refused, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub act: String,
    pub app: Option<String>,
    pub refusal: Refusal,
}

impl Refused {
    /// The refusal's name, for a caller that acts on one (the page, on its
    /// own start refused as `cannot_keep`).
    pub fn code(&self) -> &'static str {
        match self.refusal {
            Refusal::Voided => "voided",
            Refusal::Correction { .. } => "correction",
            Refusal::NotGives { .. } => "not_give_s",
            Refusal::Missing { .. } => "missing",
            Refusal::CannotKeep { .. } => "cannot_keep",
            Refusal::Stale { .. } => "stale",
            Refusal::NotTheKeeper { .. } => "not_the_keeper",
            Refusal::NotYours { .. } => "not_yours",
            Refusal::KeptThere { .. } => "kept_there",
            Refusal::Moving { .. } => "moving",
            Refusal::NotOffered { .. } => "not_offered",
            Refusal::NotAsked { .. } => "not_asked",
            Refusal::NoYes => "no_yes",
            Refusal::NotYoursToStop { .. } => "not_yours",
            Refusal::Stopping { .. } => "stopping",
            Refusal::Stopped { .. } => "stopped",
            Refusal::NotTheCopy { .. } => "not_the_copy",
            Refusal::OldProgram { .. } => "old_program",
            Refusal::NotThatStop { .. } => "not_that_stop",
            Refusal::UnknownStep { .. } => "unknown_step",
            Refusal::Answering { .. } => "answering",
            Refusal::NeverKept { .. } => "never_kept",
        }
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (act, app) = (&self.act, self.app.as_deref().unwrap_or_default());
        match &self.refusal {
            Refusal::Voided => write!(f, "{act} was voided, so it counts nowhere"),
            Refusal::Correction { corrects } => {
                write!(f, "{act} corrects {corrects}, and counts through the act it voids")
            }
            Refusal::NotGives { kind } => write!(f, "{act} is of kind {kind}, which give does not read"),
            Refusal::Missing { field, kind } => write!(f, "{act} names no {field}, which a {kind} act needs"),
            Refusal::CannotKeep { computer } => write!(
                f,
                "{computer} has not said it can keep apps: it has no Podman or no keeper program"
            ),
            Refusal::Stale { kept, over } => {
                let kept = kept.as_ref().map_or("by nobody".into(), |k| format!("since {k}"));
                let over = over.as_deref().unwrap_or("nothing");
                write!(f, "{app} was kept {kept} when {act} followed {over}")
            }
            Refusal::NotTheKeeper { writer, keeper } => write!(
                f,
                "{act} of {app} was written by {writer}, and {keeper} keeps it: only the computer that keeps an app moves it, copies it, or says it did not start"
            ),
            Refusal::NotYours { writer, keeper } => {
                write!(
                    f,
                    "{writer} offered {app}, which {keeper}’s computer keeps: only {keeper} offers it"
                )
            }
            Refusal::KeptThere { computer } => write!(f, "{act} offers {app} to {computer}, which keeps it"),
            Refusal::Moving { offer } => write!(f, "{app} is moving already: {offer} was said yes to"),
            Refusal::NotOffered { answers, waiting } => {
                let waiting = waiting.as_deref().unwrap_or("none");
                write!(
                    f,
                    "{act} answers {answers}, and the offer of {app} waiting is {waiting}"
                )
            }
            Refusal::NotAsked { writer, asked } => write!(
                f,
                "{writer} answered an offer of {app} to {asked}’s computer: only {asked} answers it"
            ),
            Refusal::NoYes => write!(
                f,
                "{act} moves {app} without a yes from the person of the computer it goes to"
            ),
            Refusal::NotYoursToStop { writer, keeper } => write!(
                f,
                "{writer} asked to stop {app}, which {keeper}’s computer keeps: only {keeper} stops it"
            ),
            Refusal::Stopping { stop } => write!(f, "{app} is stopping: {stop} asked it"),
            Refusal::Stopped { stop } => write!(
                f,
                "{app} is stopped, as {stop} asked: only a start again from its last copy follows"
            ),
            Refusal::NotTheCopy { copy } => write!(
                f,
                "{act} starts {app} again from another copy than {copy}, the one kept as it stopped"
            ),
            Refusal::OldProgram { computer } => write!(
                f,
                "{computer}’s Give program has not said it stops an app with a copy: it needs updating"
            ),
            Refusal::NotThatStop { names, pending } => {
                let pending = pending.as_deref().unwrap_or("none");
                write!(
                    f,
                    "{act} answers the stop {names}, and the stop of {app} pending is {pending}"
                )
            }
            Refusal::UnknownStep { step } => write!(f, "{act} names the step {step}, which a stop has not"),
            Refusal::Answering { keeper, answered } => write!(
                f,
                "{act} takes {app} over from {keeper}, which answered at {answered}, less than {GONE} s before: a takeover follows a keeper gone that long, a copy that did not start, or a copy as a computer had it"
            ),
            Refusal::NeverKept { writer, over } => write!(
                f,
                "{act} is a copy of {app} as {writer} had it, and {writer} never kept it by {over}: only the computer that kept it so copies it as it had it"
            ),
        }
    }
}

/// What the fold says: who keeps each app, which computers can keep, and
/// every act it refused, in the record's order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept {
    pub apps: BTreeMap<String, Keeping>,
    pub can_keep: BTreeMap<String, Computer>,
    /// Each app's copies, in the record's order.
    pub copies: BTreeMap<String, Vec<Copy>>,
    pub refused: Vec<Refused>,
    /// Every keeping that stood, by its act: the computer it named.
    keepers: BTreeMap<String, String>,
}

/// Give's acts, in the record's order, folded.
pub fn fold(ops: &[Value]) -> Kept {
    let mut kept = Kept::default();
    for op in ops {
        if let Err(refused) = step(&mut kept, op) {
            kept.refused.push(refused);
        }
    }
    kept
}

/// One act folded into `kept`, or why it counts nowhere.
fn step(kept: &mut Kept, op: &Value) -> Result<(), Refused> {
    let text = |v: &Value| v.as_str().map(String::from);
    let act = text(&op["id"]).unwrap_or_default();
    let payload = &op["payload"];
    let app = text(&payload["app"]);
    let bare = |refusal| Refused {
        act: act.clone(),
        app: None,
        refusal,
    };
    let refuse = |refusal| Refused {
        app: app.clone(),
        ..bare(refusal)
    };
    if op["voided"] == true {
        return Err(bare(Refusal::Voided));
    }
    if let Some(corrects) = text(&op["corrects"]) {
        return Err(bare(Refusal::Correction { corrects }));
    }
    let (writer, kind) = (text(&op["actor"]).unwrap_or_default(), payload["kind"].as_str());
    let at = op["ts_unix"].as_i64().unwrap_or_default();
    let person = (
        text(&op["person"]).unwrap_or_default(),
        text(&op["person_key"]).unwrap_or_default(),
    );
    let (how, kind) = match kind {
        Some("ready") => {
            let (stops, rules) = (payload["stops"] == true, payload["rules"].as_u64().unwrap_or_default());
            let (person, person_key) = person;
            let computer = Computer {
                person,
                person_key,
                since: at,
                stops,
                rules,
            };
            // The first says since when; the latest, what its program does.
            (kept.can_keep.entry(writer))
                .and_modify(|c| (c.stops, c.rules) = (stops, rules))
                .or_insert(computer);
            return Ok(());
        }
        Some("stop_asked") => {
            return stop_asked(kept, (&act, at), payload, person).map_err(refuse);
        }
        Some(kind @ ("stop_begun" | "stop_failed" | "stopped")) => {
            return stop_said(kept, (&act, kind, at), payload, writer).map_err(refuse);
        }
        Some(kind @ ("offered" | "accepted" | "declined")) => {
            let app = need(payload, "app", kind).map_err(refuse)?;
            return offer(kept, (&act, kind, at), (&app, payload), person).map_err(refuse);
        }
        Some(kind @ ("copied" | "failed")) => {
            return copied(kept, (&act, kind, at), payload, writer).map_err(refuse);
        }
        Some("started") => (How::Started, "started"),
        Some("moved") => (How::Moved, "moved"),
        Some("taken") => (How::Taken, "taken"),
        other => {
            let kind = other.unwrap_or_default().to_string();
            return Err(bare(Refusal::NotGives { kind }));
        }
    };
    let needs = |field: &'static str| {
        text(&payload[field]).ok_or_else(|| {
            refuse(Refusal::Missing {
                field,
                kind: kind.into(),
            })
        })
    };
    let app = needs("app")?;
    let card = needs("card")?;
    let over = text(&payload["over"]);
    let (from, sum) = match how {
        How::Started => (None, None),
        How::Moved | How::Taken => (Some(needs("from")?), Some(needs("sum")?)),
    };
    let now = kept.apps.get(&app);
    if now.map(|k| &k.act) != over.as_ref() {
        let kept = now.map(|k| k.act.clone());
        return Err(refuse(Refusal::Stale { kept, over }));
    }
    // A stopped app starts again only by a take from its last copy, on a
    // computer whose program says it stops apps; nothing follows a stop
    // pending but its computer's word on it.
    match now.map(|k| &k.state) {
        Some(State::Stopped(_, copy)) if how == How::Taken => {
            let same = (from.as_ref(), sum.as_ref(), &card) == (Some(&copy.from), Some(&copy.sum), &copy.card);
            if !same {
                return Err(refuse(Refusal::NotTheCopy { copy: copy.act.clone() }));
            }
            if kept.can_keep.get(&writer).is_some_and(|c| !c.stops) {
                return Err(refuse(Refusal::OldProgram { computer: writer }));
            }
        }
        Some(state) => {
            if let Some(why) = state.refusal() {
                return Err(refuse(why));
            }
        }
        None => {}
    }
    // A takeover of a keeper that runs follows one of the page's three
    // offers, judged at the act's own time: the fold has no clock.
    let had = |c: &&Copy| (Some(&c.from), Some(&c.sum), &c.card) == (from.as_ref(), sum.as_ref(), &card);
    if let (How::Taken, Some(k)) = (how, now)
        && k.state == State::Running
        && !k.gone(at)
        && k.failed.is_none()
        && !kept.had(&app).iter().any(had)
        && kept.read_by(1)
    {
        let (keeper, answered) = (k.keeper.clone(), k.answered);
        return Err(refuse(Refusal::Answering { keeper, answered }));
    }
    let (mut to, mut agreed) = (writer.clone(), payload["agreed"] == true);
    if let (How::Moved, Some(now)) = (how, now) {
        if now.keeper != writer {
            let keeper = now.keeper.clone();
            return Err(refuse(Refusal::NotTheKeeper { writer, keeper }));
        }
        // Where it goes, and its keeper's answer to the card's asks, are the yes's.
        let yes = (now.offer.as_ref()).filter(|o| o.answer == Answer::Yes);
        let yes = yes.ok_or_else(|| refuse(Refusal::NoYes))?;
        (to, agreed) = (yes.to.clone(), yes.agreed);
    }
    let computer = (kept.can_keep.get(&to)).ok_or_else(|| refuse(Refusal::CannotKeep { computer: to.clone() }))?;
    if let (How::Moved, Some(now)) = (how, now) {
        // The keeper's last copy, which the next keeper starts from.
        let copy = Copy {
            act: act.clone(),
            computer: now.keeper.clone(),
            person: now.person.clone(),
            person_key: now.person_key.clone(),
            from: from.clone().unwrap_or_default(),
            sum: sum.clone().unwrap_or_default(),
            card: card.clone(),
            since: at,
            had: false,
            failed: false,
        };
        kept.copies.entry(app.clone()).or_default().push(copy);
    }
    let keeping = Keeping {
        keeper: to,
        person: computer.person.clone(),
        person_key: computer.person_key.clone(),
        act,
        how,
        from,
        sum,
        card,
        agreed,
        since: at,
        offer: None,
        answered: at,
        failed: None,
        state: State::Running,
    };
    kept.keepers.insert(keeping.act.clone(), keeping.keeper.clone());
    kept.apps.insert(app, keeping);
    Ok(())
}

/// A `copied` or a `failed` of an app, folded: `act` being the act's id,
/// kind and time, and `writer` the computer that wrote it.
fn copied(kept: &mut Kept, (act, kind, at): (&str, &str, i64), payload: &Value, writer: String) -> Result<(), Refusal> {
    let text = |field| need(payload, field, kind);
    let (app, over) = (text("app")?, text("over")?);
    // A copy as a computer had it is that computer's, of a keeping it had.
    let kept_by_writer = kept.keepers.get(&over) == Some(&writer) || !kept.read_by(1);
    let Some(keeping) = kept.apps.get_mut(&app) else {
        return Err(Refusal::Stale {
            kept: None,
            over: Some(over),
        });
    };
    let stands = over == keeping.act;
    if stands && writer != keeping.keeper {
        let keeper = keeping.keeper.clone();
        return Err(Refusal::NotTheKeeper { writer, keeper });
    }
    if !stands && kind == "copied" && !kept_by_writer {
        return Err(Refusal::NeverKept { writer, over });
    }
    let copies = kept.copies.entry(app).or_default();
    if kind == "failed" {
        if !stands {
            let kept = Some(keeping.act.clone());
            return Err(Refusal::Stale { kept, over: Some(over) });
        }
        keeping.failed = Some(Failed {
            act: act.into(),
            since: at,
        });
        keeping.answered = at;
        let from = keeping.from.as_ref();
        copies
            .iter_mut()
            .filter(|c| Some(&c.from) == from)
            .for_each(|c| c.failed = true);
        return Ok(());
    }
    let (from, sum, card) = (text("from")?, text("sum")?, text("card")?);
    // The writer's person, as it said it can keep; a copy's writer kept
    // the app once, so it did.
    let (person, person_key) = (kept.can_keep.get(&writer))
        .map(|c| (c.person.clone(), c.person_key.clone()))
        .unwrap_or_default();
    if stands {
        keeping.answered = at;
    }
    copies.push(Copy {
        act: act.into(),
        computer: writer,
        person,
        person_key,
        from,
        sum,
        card,
        since: at,
        had: !stands,
        failed: false,
    });
    Ok(())
}

/// `field` of `payload`, which an act of `kind` needs.
fn need(payload: &Value, field: &'static str, kind: &str) -> Result<String, Refusal> {
    payload[field].as_str().map(String::from).ok_or(Refusal::Missing {
        field,
        kind: kind.into(),
    })
}

/// An offer of `app`, or an answer to one, folded into its keeping: `act`
/// being the act's id, kind and time, and `person` its writer's name and
/// key. Who may write each is a person, not a computer: a page says "your
/// computer" by its person's key, and a write reaches the record only from
/// that person's own computer (crates/svrngs-node/src/carried.rs `acts`).
fn offer(
    kept: &mut Kept,
    (act, kind, at): (&str, &str, i64),
    (app, payload): (&str, &Value),
    (writer, writer_key): (String, String),
) -> Result<(), Refusal> {
    let text = |field| need(payload, field, kind);
    let Some(keeping) = kept.apps.get_mut(app) else {
        let over = text(if kind == "offered" { "over" } else { "offer" }).ok();
        return Err(Refusal::Stale { kept: None, over });
    };
    if let Some(why) = keeping.state.refusal() {
        return Err(why);
    }
    if kind == "offered" {
        let (over, to) = (text("over")?, text("to")?);
        if over != keeping.act {
            let kept = Some(keeping.act.clone());
            return Err(Refusal::Stale { kept, over: Some(over) });
        }
        if writer_key != keeping.person_key {
            let keeper = keeping.person.clone();
            return Err(Refusal::NotYours { writer, keeper });
        }
        if to == keeping.keeper {
            return Err(Refusal::KeptThere { computer: to });
        }
        if let Some(yes) = keeping.offer.as_ref().filter(|o| o.answer == Answer::Yes) {
            return Err(Refusal::Moving { offer: yes.act.clone() });
        }
        let computer = kept
            .can_keep
            .get(&to)
            .ok_or(Refusal::CannotKeep { computer: to.clone() })?;
        keeping.offer = Some(Offer {
            act: act.into(),
            to,
            person: computer.person.clone(),
            person_key: computer.person_key.clone(),
            since: at,
            answer: Answer::Waiting,
            agreed: false,
        });
        return Ok(());
    }
    let answers = text("offer")?;
    let waiting = keeping.offer.as_mut().filter(|o| o.answer == Answer::Waiting);
    let Some(offer) = waiting.filter(|o| o.act == answers) else {
        let waiting = (keeping.offer.as_ref()).filter(|o| o.answer == Answer::Waiting);
        let waiting = waiting.map(|o| o.act.clone());
        return Err(Refusal::NotOffered { answers, waiting });
    };
    if writer_key != offer.person_key {
        let asked = offer.person.clone();
        return Err(Refusal::NotAsked { writer, asked });
    }
    (offer.answer, offer.agreed) = match kind {
        "accepted" => (Answer::Yes, payload["agreed"] == true),
        _ => (Answer::No, false),
    };
    Ok(())
}

/// A person's stop of a kept app, folded: `act` being the act's id and
/// time, `person` its writer's name and key. Only the person whose computer
/// keeps it asks it, as only they offer it, from any of their devices.
fn stop_asked(
    kept: &mut Kept,
    (act, at): (&str, i64),
    payload: &Value,
    (writer, writer_key): (String, String),
) -> Result<(), Refusal> {
    let text = |field| need(payload, field, "stop_asked");
    let (app, over) = (text("app")?, text("over")?);
    let keeping = follows(&mut kept.apps, &app, over)?;
    if writer_key != keeping.person_key {
        let keeper = keeping.person.clone();
        return Err(Refusal::NotYoursToStop { writer, keeper });
    }
    if let Some(why) = keeping.state.refusal() {
        return Err(why);
    }
    if let Some(yes) = keeping.offer.as_ref().filter(|o| o.answer == Answer::Yes) {
        return Err(Refusal::Moving { offer: yes.act.clone() });
    }
    if !kept.can_keep.get(&keeping.keeper).is_some_and(|c| c.stops) {
        let computer = keeping.keeper.clone();
        return Err(Refusal::OldProgram { computer });
    }
    keeping.offer = None;
    keeping.state = State::StopPending(Stop {
        act: act.into(),
        person: writer,
        person_key: writer_key,
        since: at,
        begun: None,
        failed: None,
    });
    Ok(())
}

/// The keeping computer's word on a stop, folded: `stop_begun`,
/// `stop_failed` or `stopped`, `act` being its id, kind and time, and
/// `writer` the computer that wrote it. Only that computer says it, of the
/// keeping that stands and the stop pending, whichever device asked it;
/// one said twice changes nothing.
fn stop_said(
    kept: &mut Kept,
    (act, kind, at): (&str, &str, i64),
    payload: &Value,
    writer: String,
) -> Result<(), Refusal> {
    let text = |field| need(payload, field, kind);
    let (app, over, names) = (text("app")?, text("over")?, text("stop")?);
    let Kept { apps, copies, .. } = kept;
    let keeping = follows(apps, &app, over)?;
    if writer != keeping.keeper {
        let keeper = keeping.keeper.clone();
        return Err(Refusal::NotTheKeeper { writer, keeper });
    }
    let stop = match &mut keeping.state {
        State::StopPending(s) if s.act == names => s,
        State::Stopped(s, _) if s.act == names => return Err(Refusal::Stopped { stop: s.act.clone() }),
        State::StopPending(s) => {
            let pending = Some(s.act.clone());
            return Err(Refusal::NotThatStop { names, pending });
        }
        _ => return Err(Refusal::NotThatStop { names, pending: None }),
    };
    keeping.answered = at;
    match kind {
        "stop_begun" => {
            stop.begun.get_or_insert_with(|| act.into());
        }
        "stop_failed" => {
            let step = text("step")?;
            let step = StopStep::parse(&step).ok_or(Refusal::UnknownStep { step })?;
            stop.failed = Some(StopFailed {
                act: act.into(),
                step,
                why: text("why")?,
                since: at,
            });
        }
        _ => {
            let copy = Copy {
                act: act.into(),
                computer: writer,
                person: keeping.person.clone(),
                person_key: keeping.person_key.clone(),
                from: text("from")?,
                sum: text("sum")?,
                card: text("card")?,
                since: at,
                had: false,
                failed: false,
            };
            let stop = stop.clone();
            copies.entry(app).or_default().push(copy.clone());
            keeping.state = State::Stopped(stop, copy);
        }
    }
    Ok(())
}

/// The keeping of `app` that an act following `over` follows, or why it is stale.
fn follows<'a>(apps: &'a mut BTreeMap<String, Keeping>, app: &str, over: String) -> Result<&'a mut Keeping, Refusal> {
    match apps.get_mut(app) {
        Some(keeping) if keeping.act == over => Ok(keeping),
        keeping => Err(Refusal::Stale {
            kept: keeping.map(|k| k.act.clone()),
            over: Some(over),
        }),
    }
}

impl Kept {
    /// Whether every computer that can keep says its program folds by
    /// [`RULES`] `rules` or later: only then does a rule from those refuse
    /// an act, which a program from before would fold as standing.
    fn read_by(&self, rules: u64) -> bool {
        self.can_keep.values().all(|c| c.rules >= rules)
    }

    /// The copies of `app` that stand: each computer's newest [`KEEP`] of
    /// its own while it kept it, none that did not start, in the record's
    /// order. Copies as a computer had it are [`Kept::had`]'s.
    pub fn standing(&self, app: &str) -> Vec<&Copy> {
        let mut per: BTreeMap<&str, usize> = BTreeMap::new();
        let copies = self.copies.get(app).map_or(&[][..], |c| &c[..]);
        let mut out: Vec<&Copy> = (copies.iter().rev())
            .filter(|c| !c.had)
            .filter(|c| {
                let n = per.entry(&c.computer).or_default();
                *n += 1;
                *n <= KEEP
            })
            .filter(|c| !c.failed)
            .collect();
        out.reverse();
        out
    }

    /// The copy a takeover of `app` starts from now: the newest standing,
    /// or, once the copy its keeper started from did not start, the
    /// newest standing before that one.
    pub fn next(&self, app: &str) -> Option<&Copy> {
        let keeping = self.apps.get(app)?;
        let standing = self.standing(app);
        let Some(_) = keeping.failed else {
            return standing.last().copied();
        };
        let copies = self.copies.get(app)?;
        let at = copies.iter().position(|c| Some(&c.from) == keeping.from.as_ref());
        let before = |c: &&Copy| at.is_none_or(|at| copies[..at].iter().any(|b| b.act == c.act));
        standing.into_iter().rfind(before)
    }

    /// The copies of `app` as a computer had it after another took it over,
    /// in the record's order: every one stands, since nothing is merged and
    /// nothing is thrown away.
    pub fn had(&self, app: &str) -> Vec<&Copy> {
        (self.copies.get(app).into_iter().flatten()).filter(|c| c.had).collect()
    }

    /// The fold as JSON, the shape cases.json holds and the page reads; at
    /// `now`, in seconds, it says whether each keeper is gone.
    pub fn to_json(&self, now: Option<i64>) -> Value {
        let copy = |c: &Copy| {
            json!({
                "act": c.act, "computer": c.computer, "person": c.person, "person_key": c.person_key,
                "from": c.from, "sum": c.sum, "card": c.card, "since": c.since,
            })
        };
        let stop = |s: &Stop, kept: Option<&Copy>| {
            json!({
                "act": s.act, "person": s.person, "person_key": s.person_key, "since": s.since,
                "begun": s.begun,
                "failed": s.failed.as_ref().map(|f| json!({
                    "act": f.act, "step": f.step.as_str(), "why": f.why, "since": f.since,
                })),
                "copy": kept.map(copy),
            })
        };
        let apps: serde_json::Map<_, _> = (self.apps.iter())
            .map(|(app, k)| {
                let k = json!({
                    "keeper": k.keeper, "person": k.person, "person_key": k.person_key,
                    "act": k.act, "how": k.how.as_str(), "from": k.from, "card": k.card,
                    "agreed": k.agreed, "since": k.since, "sum": k.sum,
                    "offer": k.offer.as_ref().map(|o| json!({
                        "act": o.act, "to": o.to, "person": o.person, "person_key": o.person_key,
                        "since": o.since, "answer": o.answer.as_str(), "agreed": o.agreed,
                    })),
                    "answered": k.answered,
                    "state": k.state.as_str(),
                    "stop": match &k.state {
                        State::Running => Value::Null,
                        State::StopPending(s) => stop(s, None),
                        State::Stopped(s, c) => stop(s, Some(c)),
                    },
                    "gone": now.is_some_and(|now| k.gone(now)),
                    "failed": k.failed.as_ref().map(|f| json!({ "act": f.act, "since": f.since })),
                    "next": self.next(app).map(copy),
                    "had": self.had(app).into_iter().map(copy).collect::<Vec<_>>(),
                });
                (app.clone(), k)
            })
            .collect();
        let can_keep: serde_json::Map<_, _> = (self.can_keep.iter())
            .map(|(key, c)| {
                let c = json!({ "person": c.person, "person_key": c.person_key, "since": c.since, "stops": c.stops });
                (key.clone(), c)
            })
            .collect();
        let refused: Vec<_> = (self.refused.iter())
            .map(|r| json!({ "act": r.act, "app": r.app, "refusal": r.code(), "why": r.to_string() }))
            .collect();
        json!({ "apps": apps, "can_keep": can_keep, "refused": refused })
    }
}

/// The JSON boundary both builds answer: `{"ops": [...], "now"?}` in,
/// `{"ok": kept}` or `{"error": why}` out, `now` the asker's clock in
/// seconds, without which no keeper is gone.
pub fn answer(request: &str) -> String {
    let asked: Option<Value> = serde_json::from_str(request).ok();
    let answer = match asked.as_ref().and_then(|a| a["ops"].as_array()) {
        Some(ops) => json!({ "ok": fold(ops).to_json(asked.as_ref().and_then(|a| a["now"].as_i64())) }),
        None => json!({ "error": "a request is {\"ops\": [...]}, the acts in the record's order" }),
    };
    answer.to_string()
}

/// The page's way in, for wasm32 alone: every value an i32, so wasm2js has
/// no i64 to split at the edge, as apps/canon/build/src/lib.rs does it.
/// `give_input(len)` gives where to write a request's UTF-8 bytes,
/// `give_call()` answers it and returns the answer's length, and
/// `give_output()` gives where the answer is (vendor/call.mjs).
#[cfg(target_arch = "wasm32")]
mod page {
    use std::cell::RefCell;

    thread_local! {
        static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
        static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn give_input(len: usize) -> *mut u8 {
        INPUT.with_borrow_mut(|b| {
            *b = vec![0; len];
            b.as_mut_ptr()
        })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn give_call() -> usize {
        let out = INPUT.with_borrow(|b| super::answer(&String::from_utf8_lossy(b)));
        OUTPUT.with_borrow_mut(|o| {
            *o = out.into_bytes();
            o.len()
        })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn give_output() -> *const u8 {
        OUTPUT.with_borrow(|o| o.as_ptr())
    }
}
