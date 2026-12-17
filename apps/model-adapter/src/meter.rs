//! Each person's tokens in a durable journal (G's meter rules): a hold synced before work, counted at its maximum
//! until closed once.

use std::collections::BTreeMap;
use std::io::Write;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Line {
    Hold { hold: u64, account: String, maximum: u64 },
    Close { close: u64, actual: u64 },
}

pub struct Meter {
    journal: std::fs::File,
    /// Each hold: its account, maximum and, once closed, what it used.
    holds: BTreeMap<u64, (String, u64, Option<u64>)>,
}

impl Meter {
    /// The journal replayed, or refused if a record is bad, unknown or twice; a torn last line, never acknowledged,
    /// is cut off.
    pub fn open(path: &std::path::Path) -> std::io::Result<Self> {
        let bad = |why: String| std::io::Error::new(std::io::ErrorKind::InvalidData, why);
        let mut text = match std::fs::read(path) {
            Ok(bytes) => String::from_utf8(bytes).map_err(|e| bad(format!("the journal is not text: {e}")))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        if let Some(cut) = text.rfind('\n').map(|n| n + 1).or(Some(0)).filter(|n| *n < text.len()) {
            eprintln!(
                "model-adapter: the journal's last line was never finished; it is cut off: {:?}",
                &text[cut..]
            );
            std::fs::OpenOptions::new()
                .write(true)
                .open(path)?
                .set_len(cut as u64)?;
            text.truncate(cut);
        }
        let mut holds = BTreeMap::new();
        for (n, line) in text.lines().enumerate() {
            let line: Line = serde_json::from_str(line).map_err(|e| bad(format!("journal line {}: {e}", n + 1)))?;
            let fits = match line {
                Line::Hold { hold, account, maximum } => holds.insert(hold, (account, maximum, None)).is_none(),
                Line::Close { close, actual } => match holds.get_mut(&close) {
                    Some(h) if h.2.is_none() && actual <= h.1 => {
                        h.2 = Some(actual);
                        true
                    }
                    _ => false,
                },
            };
            if !fits {
                return Err(bad(format!(
                    "journal line {} names a hold unknown, closed, or held twice",
                    n + 1
                )));
            }
        }
        let journal = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Self { journal, holds })
    }

    fn write(&mut self, line: &Line) -> std::io::Result<()> {
        writeln!(self.journal, "{}", serde_json::to_string(line).expect("a line is JSON"))?;
        self.journal.sync_data()
    }

    /// What `account` has spent or holds now, each open hold at its maximum.
    pub fn used(&self, account: &str) -> u64 {
        let mine = self.holds.values().filter(|h| h.0 == account);
        mine.map(|(_, maximum, actual)| actual.unwrap_or(*maximum)).sum()
    }

    /// A hold of exactly `want` on `account` under `limit`, or none when it does not fit: never a smaller one.
    pub fn reserve(&mut self, account: &str, limit: u64, want: u64) -> std::io::Result<Option<u64>> {
        if want == 0 || want > limit.saturating_sub(self.used(account)) {
            return Ok(None);
        }
        let hold = self.holds.keys().next_back().map_or(1, |h| h + 1);
        self.write(&Line::Hold {
            hold,
            account: account.into(),
            maximum: want,
        })?;
        self.holds.insert(hold, (account.into(), want, None));
        Ok(Some(hold))
    }

    /// `hold` closed at what it used, once, freeing the rest: false when unknown, closed already or `used` is over it,
    /// which leaves it as it was.
    pub fn close(&mut self, hold: u64, used: u64) -> std::io::Result<bool> {
        match self.holds.get(&hold) {
            Some((_, maximum, None)) if used <= *maximum => {}
            _ => return Ok(false),
        }
        self.write(&Line::Close {
            close: hold,
            actual: used,
        })?;
        self.holds.entry(hold).and_modify(|h| h.2 = Some(used));
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::Meter;

    /// APP_CONTRACT "Measured use"'s test for tokens, on the durable journal. Planted: an open hold counted as 0.
    #[test]
    fn the_shared_allowance_test_holds_for_tokens_across_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tokens.jsonl");
        let mut meter = Meter::open(&path).unwrap();
        let first = meter.reserve("kim", 100, 70).unwrap().expect("70 of 100");
        assert_eq!(
            meter.reserve("kim", 100, 31).unwrap(),
            None,
            "another device fails at 31"
        );
        let second = meter.reserve("kim", 100, 30).unwrap().expect("and fits at 30");
        assert!(meter.close(first, 50).unwrap());
        assert!(!meter.close(first, 0).unwrap(), "a second close frees nothing");
        assert_eq!(meter.reserve("kim", 100, 21).unwrap(), None, "exactly 20 free");
        let cancelled = meter.reserve("kim", 100, 20).unwrap().unwrap();
        assert!(meter.close(cancelled, 0).unwrap(), "cancelled before use");
        assert!(
            !meter.close(second, 31).unwrap(),
            "over its hold: refused, left as it was"
        );
        assert!(
            meter.reserve("bo", 100, 100).unwrap().is_some(),
            "Bo's balance is his own"
        );
        // The second receipt lost; restarted, its 30 stay held.
        drop(meter);
        let mut meter = Meter::open(&path).unwrap();
        assert_eq!(meter.used("kim"), 80, "50 spent and 30 held");
        assert_eq!(meter.reserve("kim", 100, 21).unwrap(), None);
        assert!(meter.reserve("kim", 100, 20).unwrap().is_some());
        // Overfitting check 3: 70 held, none spent; the limit lowered from 100 to 99.
        meter.reserve("jo", 100, 70).unwrap().unwrap();
        assert_eq!(meter.reserve("jo", 99, 30).unwrap(), None, "30 fails under 99");
        assert!(meter.reserve("jo", 99, 29).unwrap().is_some(), "29 fits");
    }
}

#[cfg(test)]
mod replay {
    use super::Meter;

    /// A torn last line is cut off and the next hold appended whole; a bad earlier record fails closed. Planted:
    /// replay skipping bad lines.
    #[test]
    fn a_torn_last_record_is_cut_and_a_bad_one_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tokens.jsonl");
        let mut meter = Meter::open(&path).unwrap();
        meter.reserve("kim", 100, 40).unwrap().unwrap();
        drop(meter);
        let mut torn = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        std::io::Write::write_all(&mut torn, br#"{"hold":2,"acc"#).unwrap();
        drop(torn);
        let mut meter = Meter::open(&path).expect("a torn last line is cut, not fatal");
        assert_eq!(meter.used("kim"), 40);
        meter.reserve("kim", 100, 50).unwrap().unwrap();
        drop(meter);
        assert_eq!(
            Meter::open(&path).unwrap().used("kim"),
            90,
            "the hold after the cut reads back whole"
        );
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("garbage\n{text}")).unwrap();
        assert!(Meter::open(&path).is_err(), "a malformed record fails closed");
        std::fs::write(&path, format!("{text}{}\n", r#"{"close":9,"actual":1}"#)).unwrap();
        assert!(Meter::open(&path).is_err(), "a close of a hold unknown fails closed");
    }
}
