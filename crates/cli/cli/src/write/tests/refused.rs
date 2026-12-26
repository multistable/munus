// SPDX-License-Identifier: Apache-2.0
//! A front that ends in a refusal while its log's stream is held shut, as a pipe nobody reads is.

use std::io::Write;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use serde_json::{Map, Value, json};
use wire::{Outcome, Output, Refusal, Text};

use super::super::log::WRITTEN;
use super::super::{Log, Streams, fronted};
use crate::command::Noting;
use crate::serve::{Event, Failed, Failure, FrontReady, Logs, Why};
use crate::session::front::{Front, Fronting, started};
use crate::{Answered, Colour, Error, Form, Settings, World, tree};

/// The longest a test waits for a front to have ended, or for its log's writer to hold a write:
/// ten times the log's own bound, so that a busy machine does not meet it.
const WITHIN: Duration = Duration::from_secs(10);

/// How long the log's stream stays shut once its writer holds a line, where the end writes nothing
/// meanwhile: time for an end that does not wait for its log to have written.
const SHUT: Duration = Duration::from_millis(300);

/// What a test's streams hold, and a word each time it moves.
#[derive(Clone, Default)]
struct Both(Arc<(Mutex<Written>, Condvar)>);

/// What was written to the log's stream and by the end, in the one order it was written in.
#[derive(Default)]
struct Written {
    /// Every byte.
    bytes: Vec<u8>,
    /// What the log's stream does with a write.
    stream: Stream,
    /// Whether the end wrote.
    ended: bool,
    /// Whether the log's writer has let its stream go, as it does once it has ended.
    let_go: bool,
    /// The front's log, which threads of its own hold still as it ends.
    log: Option<Arc<dyn Logs>>,
}

/// What the log's stream does with a write.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stream {
    /// It takes it.
    #[default]
    Open,
    /// It holds the next one until it opens.
    Shut,
    /// It holds one, the log's writer waiting on it.
    Holding,
}

impl Both {
    /// Returns what they hold, locked.
    fn written(&self) -> MutexGuard<'_, Written> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes what they hold by `change`, and says so.
    fn change(&self, change: impl FnOnce(&mut Written)) {
        change(&mut self.written());
        self.0.1.notify_all();
    }

    /// Waits until `come` of what they hold, for `within` at most, and returns whether it came.
    fn until(&self, within: Duration, come: impl Fn(&Written) -> bool) -> bool {
        let (written, _timed) = (self.0.1)
            .wait_timeout_while(self.written(), within, |written| !come(written))
            .unwrap_or_else(PoisonError::into_inner);
        come(&written)
    }

    /// Returns everything written so far.
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.written().bytes).into_owned()
    }
}

/// The log's stream: a write to it while it is shut is held until it opens.
struct Logged(Both);

impl Write for Logged {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.change(|written| {
            if written.stream == Stream::Shut {
                written.stream = Stream::Holding;
            }
        });
        let open =
            (self.0.0.1).wait_while(self.0.written(), |written| written.stream != Stream::Open);
        open.unwrap_or_else(PoisonError::into_inner)
            .bytes
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for Logged {
    fn drop(&mut self) {
        self.0.change(|written| written.let_go = true);
    }
}

/// A stream the end writes to, never held, so that what is written too early is seen before what
/// the log holds.
struct Ending(Both);

impl Write for Ending {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.change(|written| {
            written.ended = true;
            written.bytes.extend_from_slice(bytes);
        });
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// How far a front came before munus refused it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Came {
    /// It had said that it is ready.
    Ready,
    /// It had not.
    Starting,
}

/// A front that munus stops taking the credential of: it says it is ready where it came to be,
/// shuts its log's stream, says of `t1` and of `t2` that it could not give them back, and ends in
/// munus's refusal.
struct Refused {
    /// How far it came.
    came: Came,
    /// Its streams.
    streams: Both,
}

impl Front for Refused {
    fn front(&self, _: &Fronting, log: Arc<dyn Logs>, _: Arc<Noting>) -> Result<Why, Error> {
        if self.came == Came::Ready {
            log.event(&ready())?;
        }
        self.streams.change(|written| written.stream = Stream::Shut);
        for task in ["t1", "t2"] {
            log.event(&ungiven(task))?;
        }
        self.streams.change(|written| written.log = Some(log));
        Err(Error::Unfronted(Box::new(Refusal::unauthenticated())))
    }
}

/// Returns `front.ready` of an agent at `agent/bo`.
fn ready() -> Event {
    Event::FrontReady(FrontReady {
        card: "Translator".to_owned(),
        binding: "JSONRPC".to_owned(),
        seat: "agent/bo".to_owned(),
        at_once: 4,
    })
}

/// Returns `front.failed` of `task`, which the front could not give back.
fn ungiven(task: &str) -> Event {
    Event::FrontFailed(Failed {
        space: "agent/bo".to_owned(),
        kind: Failure::Unsure,
        note: format!("{task}: not given back"),
        repeated: 0,
    })
}

/// Returns a start of `munus front`, which the fronts of these tests read nothing of.
fn start() -> Fronting {
    let front = json!({
        "card": "https://agents.example/card", "key": "bo", "seat": "agent/bo", "hold": "hold-1",
        "server": "http://munus.example", "space": "dev", "state": "front.state", "allow": [],
        "at_once": 4
    });
    let outcome = Outcome::Result {
        args: Map::new(),
        result: json!({ "front": front }),
    };
    let output = Output::new(Text::new("front").unwrap(), outcome, Vec::new()).unwrap();
    started(&Answered::new(output, Form::Json), &World::none())
        .unwrap()
        .unwrap()
}

/// Runs a front that `came` so far before munus refused it, on a thread of its own, in `form`, its
/// log waiting `bound` for a line that is waited for; and returns its streams, and the exit status
/// it will return.
fn refused(came: Came, form: Form, bound: Duration) -> (Both, Receiver<u8>) {
    let streams = Both::default();
    let (tell, told) = channel();
    let writes = streams.clone();
    let _front = thread::spawn(move || {
        let tree = tree().unwrap();
        let mut line =
            "front https://agents.example/card --role agent --state front.state".to_owned();
        if form == Form::Human {
            line.push_str(" --human");
        }
        let words: Vec<String> = line.split(' ').map(str::to_owned).collect();
        let log = Log::new(form, (Box::new(Logged(writes.clone())), Colour::Off)).waiting(bound);
        let front = Refused {
            came,
            streams: writes.clone(),
        };
        let (mut out, mut err) = (Ending(writes.clone()), Ending(writes));
        let status = fronted(
            (&front, &start(), log),
            (Ok(&tree), &words, &Settings::default()),
            &mut Streams::new((&mut out, Colour::Off), (&mut err, Colour::Off)),
        );
        tell.send(status)
    });
    (streams, told)
}

/// A front that ends in a refusal writes every line its log held before it, and none after it, in
/// each form, so that the refusal is the last line and none is lost as the program ends.
///
/// Scenario: in the form of JSON, then in the readable one, a front says it is ready, then says of
/// two tasks that it could not give them back, while its log's stream is shut: the writer holds
/// the first, the log the second. It ends in munus's refusal of its credential. The stream opens
/// once the end has written, or 300 ms on where it waits; and once the end is over, a thread of
/// the front's says the same of a third task.
///
/// Expected behavior:
/// - in JSON, the lines are `front.ready`, the two failures, the note, then the refusal
///   `unauthenticated`, and nothing else;
/// - in the readable form, the second failure stands before the note, which the refusal follows;
/// - each exits 5, the class of the refusal, its log's writer ended, though the log is held still.
#[test]
fn a_front_s_refusal_is_written_after_every_line_its_log_held() {
    let [json, human] = [Form::Json, Form::Human].map(|form| {
        let (streams, told) = refused(Came::Ready, form, WITHIN);
        let holding = streams.until(WITHIN, |written| written.stream == Stream::Holding);
        let _early = streams.until(SHUT, |written| written.ended);
        streams.change(|written| written.stream = Stream::Open);
        let status = told.recv_timeout(WITHIN).ok();
        let log = streams.written().log.take().unwrap();
        log.event(&ungiven("t3")).unwrap();
        let over = streams.until(WITHIN, |written| written.let_go);
        let text = streams.text();
        assert_eq!((holding, status, over), (true, Some(5), true), "{text}");
        text
    });

    let lines: Vec<&str> = json.lines().collect();
    let held = [ready(), ungiven("t1"), ungiven("t2")].map(|event| event.line().unwrap());
    assert_eq!(lines.len(), 5, "{json}");
    assert_eq!(lines[..3], held, "{json}");
    assert!(lines[3].starts_with("note: "), "{json}");
    let last: Value = serde_json::from_str(lines[4]).unwrap();
    assert_eq!(last["error"]["reason"], "unauthenticated", "{json}");
    let failure = human.find("t2: not given back");
    let note = human.find("note: `munus front` was refused");
    assert!(failure.is_some() && failure < note, "{human}");
}

/// A front that ends in a refusal while nobody reads its log ends all the same, its status alone
/// saying that the log was cut, as at a stop: the refusal, written to the same stream, would wait
/// on it for ever.
///
/// Scenario: the same front, its log's stream never opened again.
///
/// Expected behavior:
/// - it ends within ten seconds, 1;
/// - `front.ready` is all that was written.
#[test]
fn a_front_s_refusal_leaves_a_log_nobody_reads_after_its_bound() {
    let (streams, told) = refused(Came::Ready, Form::Json, WRITTEN);

    let status = told.recv_timeout(WITHIN).ok();

    assert_eq!(status, Some(1), "{}", streams.text());
    assert_eq!(streams.text(), format!("{}\n", ready().line().unwrap()));
}

/// A start refused before its front was ready writes its one refusal alone, at once: nothing its
/// log was told is written, as nothing is before `front.ready`.
///
/// Scenario: a front that never says it is ready says the same of its two tasks, its log's stream
/// shut, and ends in munus's refusal.
///
/// Expected behavior:
/// - it ends with the refusal's class, 5, though the stream stays shut;
/// - the note and the refusal are all that was written.
#[test]
fn a_start_refused_before_it_is_ready_writes_its_refusal_alone() {
    let (streams, told) = refused(Came::Starting, Form::Json, WRITTEN);

    let status = told.recv_timeout(WITHIN).ok();

    let text = streams.text();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!((status, lines.len()), (Some(5), 2), "{text}");
    assert!(lines[0].starts_with("note: "), "{text}");
    let refusal: Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(refusal["error"]["reason"], "unauthenticated", "{text}");
}
