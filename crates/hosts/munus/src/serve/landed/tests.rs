// SPDX-License-Identifier: Apache-2.0
//! What a stop still says of what landed, on a store in memory and a log that keeps what it is
//! told, with a runtime of one thread, which runs the loop only while the test waits on it.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use cli::Error;
use cli::serve::{Clock, Event, Logs};
use kernel::shape::ledger::{Name, Space};
use kernel::shape::parties::Principal;
use machine::{Acted, Machine, Setting};
use wire::{Act, Text};

use super::super::clock::Hands;
use super::super::kept;
use super::super::repeats::Repeats;
use super::super::seam::Seam;
use super::Telling;

/// A log that keeps the revision of each act it is told of.
#[derive(Default)]
struct Kept(Mutex<Vec<u64>>);

impl Logs for Kept {
    fn event(&self, event: &Event) -> Result<(), Error> {
        if let Event::ActLanded(landed) = event {
            (self.0.lock().unwrap_or_else(PoisonError::into_inner)).push(landed.revision);
        }
        Ok(())
    }
}

/// A server's stop tells the log what landed after its last line, once, and what had landed when
/// the telling began not at all.
///
/// Scenario: a space in memory where the owner declared `agent`; the telling starts there, on a
/// runtime that runs its loop only while something waits. The owner declares `runner` and
/// `reviewer`, which no loop has told, and the telling is ended as a stop ends it.
///
/// Expected behavior:
/// - before the stop the log was told nothing;
/// - after it the log was told the acts at the revisions 2 and 3, once each.
#[test]
fn a_stop_says_what_landed_after_the_last_line() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let space = Space(Name("dev".to_owned()));
    let seam = Seam::new(std::slice::from_ref(&space), Clock::System);
    let (place, anchor) = kept::memory("landed at a stop", Hands::System).unwrap();
    let setting = Setting::new(space, Principal(Name("owner".to_owned())));
    let machine = Machine::new(place.open().unwrap(), anchor, setting).nudging(seam.clone());
    runtime.block_on(machine.make()).unwrap();
    let machine = Arc::new(machine);
    let declares = |role: &str| {
        let line = format!(
            r#"{{"id":"{role}","act":"rule","as":"owner","declared":["{role}",["eligible","any"],["scope","key"]]}}"#
        );
        let act: Act = serde_json::from_str(&line).unwrap();
        let owner = Text::new("owner").unwrap();
        let acted = runtime.block_on(machine.act(&owner, &BTreeMap::new(), &act));
        assert!(matches!(acted, Ok(Acted::Receipt(_))), "{acted:?}");
    };
    declares("agent");
    let log = Arc::new(Kept::default());
    let logs = Arc::clone(&log) as Arc<dyn Logs>;
    let repeats = Arc::new(Repeats::new(Arc::clone(&logs)));
    let present = runtime.block_on(machine.present()).unwrap();

    let telling = Telling::started(
        &runtime,
        (&machine, present),
        ("dev", &seam),
        (logs, &repeats),
    );
    declares("runner");
    declares("reviewer");
    let before = log.0.lock().unwrap().clone();
    telling.ended(&runtime, Duration::from_secs(1));

    assert_eq!(before, Vec::<u64>::new());
    assert_eq!(*log.0.lock().unwrap(), [2, 3]);
}
