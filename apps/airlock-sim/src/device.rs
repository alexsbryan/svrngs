// SPDX-License-Identifier: AGPL-3.0-or-later
//! P itself: one queue slot and its own log of the work it ran, the observation, never the controller's own account.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::step::Work;

/// What P is told to do: run the queued work if it is exactly this, or heat to a temperature, whatever is queued.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    Run(Work),
    /// The raw temperature path P has always had: it says nothing of which work runs, so its controller never uses it.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "P's own path, which its controller never takes")
    )]
    Heat(i64),
}

/// P's queue and its log of what ran, in a directory of its own: `queue` holds one work or none, `ran.jsonl` one line
/// per run.
pub struct Device {
    dir: PathBuf,
}

impl Device {
    pub fn open(dir: &Path) -> std::io::Result<Device> {
        std::fs::create_dir_all(dir)?;
        Ok(Device { dir: dir.into() })
    }

    fn queue(&self) -> PathBuf {
        self.dir.join("queue")
    }

    /// The work at the head of P's queue, read afresh: anyone with P can put work there.
    pub fn queued(&self) -> Option<Work> {
        let text = std::fs::read_to_string(self.queue()).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Puts `work` at the head of P's queue.
    pub fn load(&mut self, work: &Work) -> std::io::Result<()> {
        std::fs::write(self.queue(), serde_json::to_vec(work)?)
    }

    /// Runs what is queued, as `told`: the work it ran, logged here, or why nothing ran.
    pub fn take(&mut self, told: &Told) -> Result<Work, String> {
        let Some(head) = self.queued() else {
            return Err("nothing is queued on P".into());
        };
        let celsius = match told {
            Told::Run(work) if *work == head => work.celsius,
            Told::Run(_) => return Err("P's queue holds other work than it was told to run".into()),
            Told::Heat(celsius) => *celsius,
        };
        let line = serde_json::json!({ "ran": head, "celsius": celsius });
        let mut log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("ran.jsonl"))
            .map_err(|e| e.to_string())?;
        writeln!(log, "{line}")
            .and_then(|()| log.sync_data())
            .map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(self.queue());
        Ok(head)
    }

    /// Each work P ran, from its own log, in order.
    pub fn ran(&self) -> Vec<Work> {
        let text = std::fs::read_to_string(self.dir.join("ran.jsonl")).unwrap_or_default();
        let line = |l: &str| serde_json::from_str::<serde_json::Value>(l).ok();
        let work = |v: serde_json::Value| serde_json::from_value(v["ran"].clone()).ok();
        text.lines().filter_map(line).filter_map(work).collect()
    }
}
