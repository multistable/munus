// SPDX-License-Identifier: Apache-2.0
//! What a stop still says of what landed, on a store in memory and a log that keeps what it is
//! told, with a runtime of one thread, which runs the loop only while the test waits on it; and
//! how a failure of the loop is said.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use cli::Error;
use cli::serve::{Clock, Event, Failed as Said, Failure, Logs};
use kernel::shape::ledger::{Name, Space};
use kernel::shape::parties::Principal;
use machine::{Acted, Failed, Machine, Setting};
use store::Error as Unstored;
use wire::{Act, Text};

use super::super::clock::Hands;
use super::super::kept;
use super::super::repeats::Repeats;
use super::super::seam::Seam;
use super::{Telling, stalled};

/// A log that keeps every event it is told.
#[derive(Default)]
struct Kept(Mutex<Vec<Event>>);

impl Kept {
    /// Returns the revision of each act it was told of.
    fn revisions(&self) -> Vec<u64> {
        let told = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        (told.iter())
            .filter_map(|event| {
                let Event::ActLanded(landed) = event else {
                    return None;
                };
                Some(landed.revision)
            })
            .collect()
    }
}

impl Logs for Kept {
    fn event(&self, event: &Event) -> Result<(), Error> {
        (self.0.lock().unwrap_or_else(PoisonError::into_inner)).push(event.clone());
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
    let before = log.revisions();
    telling.ended(&runtime, Duration::from_secs(1));

    assert_eq!(before, Vec::<u64>::new());
    assert_eq!(log.revisions(), [2, 3]);
}

/// A failure of the loop that tells the log what lands is said by a name of its own, not the
/// follower's, naming its space.
///
/// Scenario: the store fails the loop in `dev`, unavailable.
///
/// Expected behavior:
/// - the log is told, asserted whole, `teller.failed` in `dev`, of the store, with the store's
///   words.
#[test]
fn a_failure_of_the_telling_is_said_as_its_own() {
    let log = Arc::new(Kept::default());
    let repeats = Repeats::new(Arc::clone(&log) as Arc<dyn Logs>);

    stalled(&repeats, "dev", &Failed::Store(Unstored::Unavailable));

    let said = Said {
        space: "dev".to_owned(),
        kind: Failure::Store,
        note: Unstored::Unavailable.to_string(),
        repeated: 0,
    };
    assert_eq!(*log.0.lock().unwrap(), [Event::TellerFailed(said)]);
}
