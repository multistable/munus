// SPDX-License-Identifier: Apache-2.0
//! What a front that has ended says of what its own end cut short: nothing. The case is forced, never
//! left to a race: the test runs its own binary again as the program (`Holding`), whose front is
//! the program's own, and whose log holds the task that tells its first failure where it stands
//! until the front has ended, then lets it go on over a runtime that is gone.

use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ::a2a::front::Fronts;
use cli::front::{Front, Fronting};
use cli::serve::{
    Asked, Backed, Backing, Event, Logs, Migrated, Migrating, Postgres, Restore, Restored,
    Restoring, Serve, Server, Serving, Stored, Why,
};
use cli::{Error, Noting, SystemClock};
use serde_json::{Value, json};

use super::agent::{Agent, Ids};
use super::place::{CARRIED, Place};

/// The variable that has this test's binary be the program: the words of its line, one a line.
const LINE: &str = "MUNUS_TEST_LINE";

/// The program's own front, its log one that holds the first failure told ([`Held`]) until the
/// front has ended; it returns once nothing of the front is left to tell the log anything.
struct Holding;

impl Front for Holding {
    fn front(
        &self,
        start: &Fronting,
        log: Arc<dyn Logs>,
        noting: Arc<Noting>,
    ) -> Result<Why, Error> {
        let (free, freed) = channel();
        let (last, all_gone) = channel();
        let held = Held {
            log,
            freed: Mutex::new(Some(freed)),
            _last: last,
        };
        let ended = Fronts.front(start, Arc::new(held), noting);
        drop(free);
        let _gone = all_gone.recv();
        ended
    }
}

/// The program's log, which holds whoever tells it the first failure until it is freed.
struct Held {
    /// The log.
    log: Arc<dyn Logs>,
    /// What frees the first failure's teller, by being dropped; none once one was held.
    freed: Mutex<Option<Receiver<()>>>,
    /// Dropped with the last that could tell the log anything.
    _last: Sender<()>,
}

impl Logs for Held {
    fn event(&self, event: &Event) -> Result<(), Error> {
        self.log.event(event)?;
        if matches!(event, Event::FrontFailed(_)) {
            let first = (self.freed.lock())
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            let _freed = first.map(|freed| freed.recv());
        }
        Ok(())
    }
}

/// What the program is composed with in place of a server, which a line of `front` never starts.
struct Unserved;

impl Server for Unserved {
    fn start(&self, _: &Serve, _: Arc<dyn Logs>) -> Result<Box<dyn Serving>, Error> {
        Err(Error::Thread)
    }
}

impl Migrating for Unserved {
    fn migrate(&self, _: &Postgres, _: Asked) -> Result<Migrated, Error> {
        Err(Error::Thread)
    }
}

impl Backing for Unserved {
    fn backup(&self, _: Stored<'_>, _: &mut (dyn Write + Send)) -> Result<Backed, Error> {
        Err(Error::Thread)
    }
}

impl Restoring for Unserved {
    fn restore(
        &self,
        _: Stored<'_>,
        _: &Path,
        _: &[u8],
        _: Restore<'_>,
    ) -> Result<Restored, Error> {
        Err(Error::Thread)
    }
}

/// A front that has ended says nothing of what its end cut short: a task it still carried, whose
/// calls fail since the program is ending, tells no failure of the agent's or of munus's, so that
/// the refusal that ended the front follows only what was true while it ran.
///
/// Scenario: the agent is out of reach as ana sends `slow`; while the front tells its log so, the
/// registration its session is kept under is released by hand, which ends the front; and the task's
/// carry goes on only once the front has ended.
///
/// Expected behavior:
/// - the front writes `front.ready`, the one failure told while it ran, that the agent is out of
///   reach for ana's task, then its last line, munus's refusal, `not_holder`, and nothing else.
#[test]
fn a_front_that_has_ended_tells_no_failure_that_its_end_caused() {
    if let Some(line) = std::env::var_os(LINE) {
        let line = line.into_string().unwrap();
        let words = line.lines().map(Into::into);
        let _code = cli::main(
            "0.0.0",
            words,
            |name| std::env::var_os(name),
            &SystemClock,
            &Unserved,
            &Holding,
        );
        return;
    }
    let place = Place::made("ended");
    let agent = Agent::start(Ids::Forgotten);
    let name = "front::ended::a_front_that_has_ended_tells_no_failure_that_its_end_caused";
    let mut program = Command::new(std::env::current_exe().unwrap());
    program.args(["--exact", name, "--nocapture", "--quiet"]);
    let mut front = place.front_by(program, LINE, &agent);
    let ready = (front.out).until_quiet(|text| text.contains("front.ready"), CARRIED);
    agent.down.store(true, std::sync::atomic::Ordering::SeqCst);
    let task = place.send("ana", "d1", &json!("slow"), &[]);
    let told = (front.out).until_quiet(|text| text.contains("front.failed"), CARRIED);

    place.acted(
        "bo",
        ("release", "d2"),
        &json!(["hold", place.registration()]),
    );
    let status = front.exited(Duration::from_secs(10));

    let written = front.written();
    assert!(ready && told && status.is_some(), "{written}");
    let lines: Vec<Value> = (front.out.text().lines())
        .filter_map(|line| serde_json::from_str(line).ok())
        .filter(Value::is_object)
        .collect();
    let said: Vec<&Value> = (lines.iter())
        .map(|line| line.get("event").unwrap_or(&line["error"]["reason"]))
        .collect();
    assert_eq!(
        said,
        ["front.ready", "front.failed", "not_holder"],
        "{written}"
    );
    let unreached = format!("{task}: unreached: ");
    let note = lines[1]["note"].as_str().unwrap_or_default();
    assert!(note.starts_with(&unreached), "{written}");
}
