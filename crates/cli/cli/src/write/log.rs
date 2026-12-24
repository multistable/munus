// SPDX-License-Identifier: Apache-2.0
//! A development server's log, which the one writer prints once the server listens: each event
//! held for a thread of the log's own, which alone writes the stream, so that no teller waits on
//! it ([`super::queue`] says what is held and in what order).

use std::io::Write;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::queue::{Next, Queue};
use crate::render;
use crate::serve::{Event, Logs};
use crate::{Colour, Error, Form, Unstarted};

/// A development server's log: each event one line on standard output in the
/// line's form, or its rendering, made from that line's value alone and
/// written whole by a thread of the log's own, so that whoever tells it, the
/// server's loops and calls among them, never waits on the stream. A failure
/// goes to standard output too: the log is one run of lines.
///
/// What is told is held for the writer, at most [`Log::HELD`] lines: a line
/// the log has no room for is dropped and counted, and the count
/// written as `log.dropped` where its lines would have stood. Nothing is
/// written before `server.ready`, which is written first, and its teller waits
/// up to a second for it, so that a stream that cannot be written stops a
/// server whose port nobody would learn; `server.stopped` is written last,
/// after everything held, its teller waiting up to a second too, and then
/// leaving whatever the writer could not write, so that a standard output
/// nobody reads never keeps the program from ending. A front's log is the same,
/// with `front.ready` and `front.stopped`; where the front ends in a refusal, the
/// log is ended before it, with no line of its own, in the same bound.
pub struct Log {
    /// The form every event is written in.
    form: Form,
    /// Whether a rendering carries colour.
    colour: Colour,
    /// What the log and its writer's thread share.
    shared: Arc<Shared>,
    /// The stream, standard output in the program, until the log opens and its writer's thread
    /// takes it.
    out: Mutex<Option<Box<dyn Write + Send>>>,
    /// How long a line that is waited for may take to be written: [`WRITTEN`], in the program.
    within: Duration,
}

/// How long a teller of `server.ready` or `server.stopped`, or whoever ends a front's log before a
/// refusal, waits for the writer to have written it: past it, a server serves with its ready line
/// still to write, and a program that stopped ends with its last lines unwritten.
pub(super) const WRITTEN: Duration = Duration::from_secs(1);

/// What a log and its writer's thread share: what is held, and a word each time it moves.
struct Shared {
    /// What is held and what came of the two lines that are awaited.
    state: Mutex<State>,
    /// Told whenever something is held, the log is let go, or an awaited line is written.
    moved: Condvar,
}

/// What a log holds, and what came of writing the lines its tellers await.
#[derive(Default)]
struct State {
    /// The lines held for the writer.
    queue: Queue,
    /// What writing `server.ready` came to, once the writer wrote it.
    ready: Option<Result<(), Error>>,
    /// What writing `server.stopped` came to, once the writer wrote it and ended.
    stopped: Option<Result<(), Error>>,
    /// Whether the log was let go, so that a writer with nothing more to write ends.
    gone: bool,
}

impl Log {
    /// The most lines a log holds for its writer: one told while it holds as many is dropped,
    /// and counted in `log.dropped`.
    pub const HELD: usize = super::queue::HELD;

    /// Returns the log that writes each event to `out` in `form`, a rendering with its colour.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_cli::serve::{Event, Logs as _, Why};
    ///
    /// let log = munus_cli::Log::new(munus_cli::Form::Human, (Box::new(std::io::sink()), munus_cli::Colour::Off));
    /// log.event(&Event::Stopped(Why::Terminated))?;
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub fn new(form: Form, out: (Box<dyn Write + Send>, Colour)) -> Self {
        Self {
            form,
            colour: out.1,
            shared: Arc::new(Shared {
                state: Mutex::new(State::default()),
                moved: Condvar::new(),
            }),
            out: Mutex::new(Some(out.0)),
            within: WRITTEN,
        }
    }

    /// Returns the log, waiting `within` for a line that is waited for: a test that is about the
    /// order of the lines gives it longer than a busy machine can hold a thread back.
    #[cfg(test)]
    pub(super) fn waiting(mut self, within: Duration) -> Self {
        self.within = within;
        self
    }

    /// Returns the state the log shares with its writer, locked.
    fn state(&self) -> MutexGuard<'_, State> {
        self.shared
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds `line` by `hold`, then starts the writer's thread where it has not started.
    fn opened(&self, hold: impl FnOnce(&mut Queue)) -> Result<(), Error> {
        hold(&mut self.state().queue);
        self.shared.moved.notify_all();
        let taken = self
            .out
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(out) = taken {
            let (shared, form, colour) = (Arc::clone(&self.shared), self.form, self.colour);
            std::thread::Builder::new()
                .name("log".to_owned())
                .spawn(move || writing(&shared, out, (form, colour)))
                .map_err(|_| Error::Unstarted(Unstarted::Unrun))?;
        }
        Ok(())
    }

    /// Holds `line` as the log's last, and waits up to [`WRITTEN`] for the writer to have written
    /// it, after every line held, and ended.
    fn last(&self, line: String) -> Result<(), Error> {
        self.opened(|queue| queue.stopped(line))?;
        self.awaited(|state| state.stopped.take(), Err(Error::Unread))
    }

    /// Ends the log with no line of its own, so that what is written to its stream next is the
    /// stream's last: every line held is written first, and none told once it has ended is. A log
    /// that never opened writes nothing, and is left so.
    ///
    /// # Errors
    ///
    /// [`Error::Unread`] where the writer had not written what was held within [`WRITTEN`]: it may
    /// hold the stream still, and whoever writes to it waits as long.
    pub(super) fn ended(&self) -> Result<(), Error> {
        if !self.state().queue.is_open() {
            return Ok(());
        }
        self.last(String::new())
    }

    /// Waits up to [`WRITTEN`] for what `came` takes from the state, and returns it; `late` where
    /// the writer has not written it by then.
    fn awaited(
        &self,
        came: impl Fn(&mut State) -> Option<Result<(), Error>>,
        late: Result<(), Error>,
    ) -> Result<(), Error> {
        let mut came_to = None;
        let (_state, _waited) = self
            .shared
            .moved
            .wait_timeout_while(self.state(), self.within, |state| {
                came_to = came(state);
                came_to.is_none()
            })
            .unwrap_or_else(PoisonError::into_inner);
        came_to.unwrap_or(late)
    }
}

impl Logs for Log {
    /// Holds `event` for the writer, and returns at once, but for `server.ready`, `front.ready`,
    /// `server.stopped` and `front.stopped`, whose teller waits up to a second for them to be written.
    fn event(&self, event: &Event) -> Result<(), Error> {
        let line = logged(event, self.form, self.colour)?;
        match event {
            Event::Ready(_) | Event::FrontReady(_) => {
                self.opened(|queue| queue.ready(line))?;
                self.awaited(|state| state.ready.take(), Ok(()))
            }
            Event::Stopped(_) | Event::FrontStopped(_) => self.last(line),
            Event::RestoreRecorded(_)
            | Event::CharterApplied(_)
            | Event::CharterExtra(_)
            | Event::LimitApplied(_)
            | Event::LimitExtra(_)
            | Event::LimitsUnread(_)
            | Event::IssuerUnchecked(_)
            | Event::CourierFailed(_)
            | Event::CourierHeld(_)
            | Event::FollowerFailed(_)
            | Event::TellerFailed(_)
            | Event::BellRefused(_)
            | Event::BellUnanswered(_)
            | Event::WakeRefused(_)
            | Event::CallFailed(_)
            | Event::CallerUnseated(_)
            | Event::FrontFailed(_)
            | Event::FrontThrough(_)
            | Event::ActLanded(_)
            | Event::ActRefused(_)
            | Event::TaskEnded(_)
            | Event::Dropped(_) => {
                let _held = self.state().queue.told(line);
                self.shared.moved.notify_all();
                Ok(())
            }
        }
    }

    /// Returns how many lines told it has dropped since it was made, for want of room.
    fn dropped(&self) -> u64 {
        self.state().queue.lost()
    }
}

impl Drop for Log {
    fn drop(&mut self) {
        self.state().gone = true;
        self.shared.moved.notify_all();
    }
}

/// Writes to `out`, in `form` with its colour, what `shared` holds, as it is held, until it has
/// written `server.stopped`, or the log was let go and nothing is left; and says what came of
/// writing `server.ready` and `server.stopped`. A line told that cannot be written has no reader
/// left, and the server goes on.
fn writing(shared: &Shared, mut out: Box<dyn Write + Send>, (form, colour): (Form, Colour)) {
    while let Some(next) = taken(shared) {
        let came = match &next {
            Next::Ready(line) | Next::Told(line) | Next::Stopped(line) => put(&mut *out, line),
            Next::Dropped(lines) => {
                logged(&Event::Dropped(*lines), form, colour).and_then(|line| put(&mut *out, &line))
            }
        };
        let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
        let ended = match next {
            Next::Ready(_) => {
                state.ready = Some(came);
                false
            }
            Next::Stopped(_) => {
                state.stopped = Some(came);
                true
            }
            Next::Told(_) | Next::Dropped(_) => false,
        };
        drop(state);
        shared.moved.notify_all();
        if ended {
            return;
        }
    }
}

/// Returns what `shared` holds to write next, waiting until it holds something; none once the
/// log was let go and holds nothing to write.
fn taken(shared: &Shared) -> Option<Next> {
    let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
    loop {
        if let Some(next) = state.queue.next() {
            return Some(next);
        }
        if state.gone {
            return None;
        }
        state = shared
            .moved
            .wait(state)
            .unwrap_or_else(PoisonError::into_inner);
    }
}

/// Writes `line` to `out`, whole, and flushes it.
fn put(out: &mut dyn Write, line: &str) -> Result<(), Error> {
    out.write_all(line.as_bytes())?;
    out.flush()?;
    Ok(())
}

/// Returns what the log writes of `event` in `form`: its line and its end, or its rendering.
///
/// # Errors
///
/// [`Error::Json`] when the event did not become its line, a fault of the program.
fn logged(event: &Event, form: Form, colour: Colour) -> Result<String, Error> {
    let line = event.line()?;
    match form {
        Form::Json => Ok(format!("{line}\n")),
        Form::Human => {
            let serde_json::Value::Object(value) = serde_json::from_str(&line)? else {
                return Err(Error::Json);
            };
            render::event(&value, colour)
        }
    }
}
