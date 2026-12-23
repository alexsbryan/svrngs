//! canon-core JSON in and out, built by apps/house-rules/build.sh to plain JavaScript: a carried page gets no
//! `'wasm-unsafe-eval'` (trust_floor.txt).

use std::cell::RefCell;

use canon_core::{Act, ActKind, Log, Scope, Seat};
use octavia::group::{self, Caution, Learned};
use serde::Deserialize;
use serde_json::{json, Value};

/// canon-cli's scenario runner (`canon replay`), compiled unchanged from the pinned commit `build.sh` unpacks; its
/// `run` and renderers are never called.
#[cfg(feature = "replay")]
#[allow(dead_code, clippy::all)]
#[path = "../../../../target/canon/src/crates/canon-cli/src/replay.rs"]
mod replay;

/// Stubs for what `replay.rs` names in the rest of canon-cli; reaching one means the wrapper called the CLI's path,
/// which it never does, so it stops.
#[cfg(feature = "replay")]
mod cmds {
    pub fn fail(_: impl std::fmt::Display) -> i32 {
        unreachable!("canon-cli's command line: the wrapper never runs it")
    }
    pub fn flag<'a>(_: &'a [String], _: &str) -> Option<&'a str> {
        unreachable!("canon-cli's command line: the wrapper never runs it")
    }
    pub fn has(_: &[String], _: &str) -> bool {
        unreachable!("canon-cli's command line: the wrapper never runs it")
    }
    macro_rules! or_fail {
        ($e:expr) => {
            match $e {
                Ok(v) => v,
                Err(e) => return $crate::cmds::fail(e),
            }
        };
    }
    pub(crate) use or_fail;
    pub fn print_json<T: ?Sized>(_: &T) {
        unreachable!("canon-cli's command line: the wrapper never runs it")
    }
    pub fn positionals(_: &[String]) -> Vec<&str> {
        unreachable!("canon-cli's command line: the wrapper never runs it")
    }
    pub fn dir() -> Result<std::path::PathBuf, String> {
        unreachable!("canon-cli's command line: the wrapper never runs it")
    }
}
#[cfg(feature = "replay")]
mod store {
    pub fn raw(_: &std::path::Path) -> Result<String, String> {
        unreachable!("canon-cli's command line: the wrapper never runs it")
    }
    pub fn materialize(_: &std::path::Path, _: &canon_core::Log) -> std::io::Result<()> {
        unreachable!("canon-cli's command line: the wrapper never runs it")
    }
    #[cfg(test)]
    pub fn file(_: &std::path::Path) -> std::path::PathBuf {
        unreachable!("canon-cli's command line: the wrapper never runs it")
    }
    pub fn now() -> i64 {
        unreachable!("canon-cli's command line: the wrapper never runs it")
    }
    pub fn ignore_local(_: &std::path::Path) {
        unreachable!("canon-cli's command line: the wrapper never runs it")
    }
}
#[cfg(feature = "replay")]
mod wrap {
    pub fn hang(_: &str, _: &str) -> String {
        unreachable!("canon-cli's command line: the wrapper never runs it")
    }
}
#[cfg(feature = "replay")]
mod govern {
    pub(crate) fn rule_from(_: &[String], _: &str) -> Result<canon_core::Rule, String> {
        unreachable!("canon-cli's command line: the wrapper never runs it")
    }
    pub(crate) fn ratify_from(_: &str) -> Result<canon_core::Ratify, String> {
        unreachable!("canon-cli's command line: the wrapper never runs it")
    }
}

/// One question, by `call`. `acts` is canon's wire form, one act per line; `now` is the fold's clock, the last act's
/// time when absent.
#[derive(Deserialize)]
#[serde(tag = "call", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    /// The whole derived state: every rule, proposal and its status.
    Derive { acts: String, now: Option<i64> },
    /// How a scope makes its rules now (`None` is the whole canon).
    Rule {
        acts: String,
        scope: Option<String>,
        now: Option<i64>,
    },
    /// Where a person stands toward governing a scope at `now`.
    Seat {
        acts: String,
        actor: String,
        scope: Option<String>,
        now: Option<i64>,
    },
    /// An act minted by canon, its id content-addressed, in the wire form.
    Act {
        kind: Value,
        ts_unix: i64,
        actor: String,
    },
    /// A house read at octavia's moment from the clock `now` (`state.at`), as the door reads it: its fold, commands room
    /// and each entry as read.
    Group {
        group: String,
        entries: Vec<Value>,
        spans: Value,
        now: i64,
    },
    /// `canon replay <dir> --json`: a scenario over a seed, step by step.
    #[cfg(feature = "replay")]
    Replay { seed: String, scenario: String },
}

/// Answer one request: `{"ok": …}` or `{"error": "…"}`, never a default.
pub fn respond(request: &[u8]) -> String {
    let answer = serde_json::from_slice::<Request>(request)
        .map_err(|e| format!("not a request canon reads: {e}"))
        .and_then(answer);
    match answer {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "error": e }),
    }
    .to_string()
}

fn answer(r: Request) -> Result<Value, String> {
    let fold = |acts: &str, now: Option<i64>| {
        let log = Log::parse(acts).map_err(|e| e.to_string())?;
        Ok::<_, String>(match now {
            Some(t) => log.derive_at(t),
            None => log.derive(),
        })
    };
    let scope = |s: Option<String>| match s {
        None => Ok(None),
        Some(s) => Scope::new(&s)
            .map(Some)
            .ok_or_else(|| format!("`{s}` is not a scope")),
    };
    match r {
        Request::Derive { acts, now } => to_json(&fold(&acts, now)?),
        Request::Rule {
            acts,
            scope: s,
            now,
        } => {
            let canon = fold(&acts, now)?;
            let s = scope(s)?;
            let at = now.unwrap_or(i64::MAX);
            let rule = canon.ratification_for_at(s.as_ref(), at);
            Ok(json!({
                "rule": to_json(rule)?,
                "name": rule.name(),
                "prose": rule.prose(),
                "governs": to_json(&canon.governs_at(s.as_ref(), at))?,
            }))
        }
        Request::Seat {
            acts,
            actor,
            scope: s,
            now,
        } => {
            let canon = fold(&acts, now)?;
            let seat = canon.seat(&actor, scope(s)?.as_ref(), now.unwrap_or(i64::MAX));
            Ok(json!(match seat {
                Seat::Held => "held",
                Seat::Open => "open",
                Seat::Lacking => "lacking",
            }))
        }
        Request::Act {
            kind,
            ts_unix,
            actor,
        } => {
            let kind: ActKind = serde_json::from_value(kind).map_err(|e| e.to_string())?;
            let line = Log::from_acts(vec![Act::new(kind, ts_unix, actor)]).render();
            Ok(json!(line))
        }
        Request::Group {
            group: name,
            entries,
            spans,
            now,
        } => {
            let record = house_rules_reader::record(&name, entries, spans)?;
            let at = group::judged_at([&record], now);
            let (state, _) = group::fold(&record, at, &Learned::default(), Caution::Light);
            let room = match group::room(&state) {
                Ok(room) => {
                    json!({ "adopted": room.is_some(), "approvals": room.unwrap_or_default() })
                }
                Err(reason) => json!({ "unread": house_rules_reader::why(reason) }),
            };
            Ok(json!({ "state": state, "room": room }))
        }
        #[cfg(feature = "replay")]
        Request::Replay { seed, scenario } => {
            let run = replay::run_scenario(&seed, &scenario, None, None)?;
            // As `canon replay --json` collects it (replay.rs `run`).
            let out: serde_json::Map<String, Value> = run
                .steps
                .iter()
                .map(|s| (s.name.clone(), s.result.clone()))
                .collect();
            Ok(Value::Object(out))
        }
    }
}

fn to_json(v: &impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Room for a request of `len` bytes; the page writes it there.
#[no_mangle]
pub extern "C" fn canon_input(len: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|b| {
        *b = vec![0; len];
        b.as_mut_ptr()
    })
}

/// Answer the request written at `canon_input`; the answer's length.
#[no_mangle]
pub extern "C" fn canon_call() -> usize {
    let out = INPUT.with_borrow(|b| respond(b));
    OUTPUT.with_borrow_mut(|o| {
        *o = out.into_bytes();
        o.len()
    })
}

/// Where the last answer is.
#[no_mangle]
pub extern "C" fn canon_output() -> *const u8 {
    OUTPUT.with_borrow(|o| o.as_ptr())
}
