// SPDX-License-Identifier: Apache-2.0
//! The scripted agent: it takes the seat `agent/kit` and acts on each task by the prefix of the id
//! the kit gave its message, as the kit's scenario files say (`scenarios/core_operations.feature`
//! at the pinned commit). It speaks munus's wire through munus's client, and no A2A type.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use client::{Client, Server};
use serde_json::{Value, json};
use wire::{Act, AgentSeat, MadeAs, Pull, Read, Seen, Signal, Signalled, Text, Thing};

use crate::ending::Ending;

/// The seat the agent takes, whose card the kit reads.
pub const SEAT: &str = "agent/kit";

/// The space the agent serves.
pub const SPACE: &str = "dev";

/// What the agent does with a task, by its message's prefix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Move {
    /// Answers it with this content, which completes it.
    Answer(Value),
    /// Asks its sender a question, which leaves it waiting for the reply.
    Ask(Value),
    /// Refuses it, `declined`.
    Reject,
    /// Takes it on, which a stream says as `working`, then answers it with this content.
    Work(Value),
    /// Takes it on, and answers it with this content only once [`LONG`] has passed, so that a
    /// client can subscribe to it while it runs.
    WorkLong(Value),
}

/// How long a task the kit means to subscribe to runs before it is answered: past twice the kit's
/// own wait for a stream's event.
pub const LONG: Duration = Duration::from_secs(12);

/// Whether a task's message is the one that opened it, or a reply joined to a task the agent asked
/// about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    /// The message that opened the task.
    Opening,
    /// A reply to the agent's question, joined to the task.
    Reply,
}

/// A prefix of the kit's ids, and the move it asks for.
type Scenario = (&'static str, fn() -> Move);

/// Returns what the agent does with a message whose act's id is `act`, the kit's `messageId`, as
/// it `came`: a reply completes its task. An id of no prefix the scenarios name completes the
/// task, as the kit's own agents do by default.
#[must_use]
pub fn scripted(act: &str, came: Came) -> Move {
    let complete = || Move::Answer(json!("Hello from TCK"));
    if came == Came::Reply {
        return complete();
    }
    let prefixes: [Scenario; 14] = [
        ("tck-artifact-text", || {
            Move::Answer(json!({ "parts": [{ "text": "Generated text content" }] }))
        }),
        ("tck-artifact-file-url", || {
            Move::Answer(
                json!({ "parts": [{ "url": "https://example.com/output.txt", "filename": "output.txt", "mediaType": "text/plain" }] }),
            )
        }),
        ("tck-artifact-file", || {
            Move::Answer(
                json!({ "parts": [{ "raw": "ZmlsZSBjb250ZW50", "filename": "output.txt", "mediaType": "text/plain" }] }),
            )
        }),
        ("tck-artifact-data", || {
            Move::Answer(json!({ "parts": [{ "data": { "key": "value", "count": 42 } }] }))
        }),
        ("tck-message-response", || {
            Move::Answer(json!("Direct message response"))
        }),
        ("tck-input-required", || Move::Ask(json!("Input required"))),
        ("tck-reject-task", || Move::Reject),
        ("tck-stream-001", || {
            Move::Work(json!("Stream hello from TCK"))
        }),
        ("tck-stream-002", || Move::Answer(json!("Stream complete"))),
        ("tck-stream-003", || {
            Move::Work(json!("Stream task lifecycle"))
        }),
        ("tck-stream-ordering-001", || {
            Move::Work(json!("Ordered output"))
        }),
        ("tck-stream-artifact-text", || {
            Move::Work(json!("Streamed text content"))
        }),
        ("tck-stream-artifact-file", || {
            Move::Work(
                json!({ "parts": [{ "raw": "ZmlsZSBjb250ZW50", "filename": "output.txt", "mediaType": "text/plain" }] }),
            )
        }),
        ("test-resubscribe-message-id", || {
            Move::WorkLong(json!("Done"))
        }),
    ];
    prefixes
        .iter()
        .find(|(prefix, _)| act.starts_with(prefix))
        .map_or_else(complete, |(_, made)| made())
}

/// The agent: a client of the server seated at [`SEAT`].
pub struct Agent {
    client: Client,
    space: Text,
    seat: Text,
    made: u64,
}

impl Agent {
    /// Returns the agent of the server at `api`, calling with the development token `token`.
    ///
    /// # Errors
    ///
    /// What could not be made.
    pub fn new(api: &str, token: &str) -> Result<Self, Ending> {
        let server: Server =
            (api.parse()).map_err(|error| Ending::Machine(format!("{error:?}")))?;
        let principal = text("kit")?;
        let seat = text(SEAT)?;
        let client = Client::new(server, token, &principal)
            .map_err(|error| Ending::Machine(format!("{error:?}")))?
            .seated(AgentSeat::new(seat.clone()));
        Ok(Self {
            client,
            space: text(SPACE)?,
            seat,
            made: 0,
        })
    }

    /// Takes the seat.
    ///
    /// # Errors
    ///
    /// How munus refused the act or failed it.
    pub fn register(&mut self) -> Result<(), Ending> {
        let seat = self.seat.as_str().to_owned();
        self.act(&json!({ "act": "take", "as": { "seat": seat }, "declared": [seat] }))
    }

    /// Takes each task waiting at the seat, and watches each it asked about for a reply; pulls
    /// those into a turn, acts on each, and ends the turn; until `stop` is set.
    ///
    /// # Errors
    ///
    /// How munus failed the first read of the seat that it failed.
    pub fn serve(&mut self, stop: &AtomicBool) -> Result<(), Ending> {
        let mut turns = 0_u64;
        let mut asked: BTreeMap<String, usize> = BTreeMap::new();
        let mut long: Vec<(String, Instant, Value)> = Vec::new();
        while !stop.load(Ordering::SeqCst) {
            let (due, later): (Vec<_>, Vec<_>) = long
                .drain(..)
                .partition(|(_, since, _)| since.elapsed() >= LONG);
            long = later;
            for (task, _, content) in due {
                let seat = self.seat.as_str().to_owned();
                let _ = self.act(&json!({ "act": "answer", "as": { "seat": seat }, "declared": [["task", task]], "content": content }));
            }
            let mut todo: Vec<String> = Vec::new();
            for task in self.waiting()? {
                let seat = self.seat.as_str().to_owned();
                let taken = self.act(
                    &json!({ "act": "take", "as": { "seat": seat }, "declared": [["task", task]] }),
                );
                if taken.is_ok() {
                    todo.push(task);
                }
            }
            let mut replied = Vec::new();
            for (task, joined) in &asked {
                match self.task(task)? {
                    Some((count, false)) if count > *joined => replied.push(task.clone()),
                    Some((_, false)) => {}
                    Some((_, true)) | None => replied.push(task.clone()),
                }
            }
            for task in &replied {
                asked.remove(task);
            }
            todo.extend(replied.iter().cloned());
            if todo.is_empty() {
                pause();
                continue;
            }
            turns += 1;
            let turn = text(&format!("kit-turn-{turns}"))?;
            let tasks = todo
                .iter()
                .map(|task| text(task))
                .collect::<Result<_, _>>()?;
            let pull = Pull::new(AgentSeat::new(self.seat.clone()), turn, tasks);
            let Ok(Signalled::Pull(kept)) = self.client.signal(&self.space, &Signal::Pull(pull))
            else {
                // A task the kit ended meanwhile, as by a cancel, is no longer held: the next
                // round pulls what is.
                continue;
            };
            for shown in &kept.shown {
                let task = shown.task.as_str();
                let act = shown.message.act.as_ref().map_or("", Text::as_str);
                let came = if replied.iter().any(|one| one == task) {
                    Came::Reply
                } else {
                    Came::Opening
                };
                let at = shown.message.at.as_ref().map_or(0, wire::Natural::get);
                let author = shown.message.author.as_str().to_owned();
                let scripted_move = scripted(act, came);
                let _ = self.on(task, &scripted_move, (&author, at));
                if let Move::WorkLong(content) = &scripted_move {
                    long.push((task.to_owned(), now(), content.clone()));
                }
                if matches!(scripted_move, Move::Ask(_)) {
                    let count = self.task(task)?.map_or(0, |(count, _)| count);
                    asked.insert(task.to_owned(), count);
                }
            }
            let seat = self.seat.as_str().to_owned();
            let _ = self.act(&json!({ "act": "attend", "as": { "seat": seat }, "declared": [kept.turn.as_str()] }));
        }
        Ok(())
    }

    /// Returns the tasks waiting at the seat.
    fn waiting(&self) -> Result<Vec<String>, Ending> {
        let read = Read::new(
            MadeAs::Seat(self.seat.clone()),
            Thing::Seat(self.seat.clone()),
        );
        let seen = self
            .client
            .read(&self.space, &read)
            .map_err(|failure| Ending::failing(failure.class(), &failure))?;
        if let Seen::Seat(seat) = seen {
            Ok(seat
                .waiting
                .iter()
                .map(|task| task.as_str().to_owned())
                .collect())
        } else {
            Err(Ending::Stopped(format!(
                "a read of the agent's seat answered {seen:?}"
            )))
        }
    }

    /// Returns how many messages joined `task`, and whether it has ended; none where the seat is
    /// not shown it.
    fn task(&self, task: &str) -> Result<Option<(usize, bool)>, Ending> {
        let read = Read::new(MadeAs::Seat(self.seat.clone()), Thing::Task(text(task)?));
        match self.client.read(&self.space, &read) {
            Ok(Seen::Task(seen)) => Ok(Some((seen.joined_messages.len(), seen.ending.is_some()))),
            Ok(_) | Err(_) => Ok(None),
        }
    }

    /// Makes `step` on `task`, whose message `author` said at `at`.
    fn on(&mut self, task: &str, step: &Move, (author, at): (&str, u64)) -> Result<(), Ending> {
        let seat = self.seat.as_str().to_owned();
        let line = match step {
            Move::Answer(content) => {
                json!({ "act": "answer", "as": { "seat": seat }, "declared": [["task", task]], "content": content })
            }
            Move::Ask(content) => json!({
                "act": "send",
                "as": { "seat": seat },
                "declared": [author, ["about", ["task", task]], ["reply_by", (at + 3_600).to_string()]],
                "content": content
            }),
            Move::Reject => {
                json!({ "act": "refuse", "as": { "seat": seat }, "declared": [["reason", "declined"], ["task", task]] })
            }
            Move::Work(content) => {
                self.act(&json!({ "act": "report", "as": { "seat": seat }, "declared": [["task", task]] }))?;
                json!({ "act": "answer", "as": { "seat": seat }, "declared": [["task", task]], "content": content })
            }
            Move::WorkLong(_) => {
                json!({ "act": "report", "as": { "seat": seat }, "declared": [["task", task]] })
            }
        };
        self.act(&line)
    }

    /// Makes the act `line` states, under an id of the agent's own.
    fn act(&mut self, line: &Value) -> Result<(), Ending> {
        self.made += 1;
        let mut line = line.clone();
        if let Some(object) = line.as_object_mut() {
            object.insert("id".to_owned(), json!(format!("kit-act-{}", self.made)));
        }
        let act: Act =
            serde_json::from_value(line).map_err(|error| Ending::Machine(error.to_string()))?;
        self.client
            .act(&self.space, &act)
            .map(|_| ())
            .map_err(|failure| Ending::failing(failure.class(), &failure))
    }
}

/// Waits a moment before the agent reads the seat again: the agent has no bell, and reads.
#[expect(
    clippy::disallowed_methods,
    reason = "the scripted agent reads its seat again after a pause, a tool's loop with no clock to take"
)]
fn pause() {
    std::thread::sleep(Duration::from_millis(50));
}

/// Returns the clock's instant, from which a long task's answer is timed.
#[expect(
    clippy::disallowed_methods,
    reason = "the scripted agent times its one long task, a tool's loop with no clock to take"
)]
fn now() -> Instant {
    Instant::now()
}

/// Returns `words` as a text of the wire.
fn text(words: &str) -> Result<Text, Ending> {
    Text::new(words).map_err(|error| Ending::Machine(error.to_string()))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Came, Move, scripted};

    /// Each prefix of the kit's scenarios is given its move.
    ///
    /// Scenario: a message id of each prefix the kit's scenarios name, with the kit's session
    /// suffix; one of no prefix; and a message joined to a task asked about.
    ///
    /// Expected behavior:
    /// - each artifact's prefix answers with its part, a file's URL before a file;
    /// - input required asks, reject refuses, and any other completes the task;
    /// - a joined message completes the task, whatever its prefix.
    #[test]
    fn each_prefix_is_given_its_move() {
        assert_eq!(
            scripted("tck-artifact-file-url-1", Came::Opening),
            Move::Answer(
                json!({ "parts": [{ "url": "https://example.com/output.txt", "filename": "output.txt", "mediaType": "text/plain" }] })
            )
        );
        assert!(
            matches!(scripted("tck-artifact-file-1", Came::Opening), Move::Answer(content) if content["parts"][0]["raw"].is_string())
        );
        assert_eq!(
            scripted("tck-input-required-9", Came::Opening),
            Move::Ask(json!("Input required"))
        );
        assert_eq!(scripted("tck-reject-task-9", Came::Opening), Move::Reject);
        assert_eq!(
            scripted("tck-anything-9", Came::Opening),
            Move::Answer(json!("Hello from TCK"))
        );
        assert_eq!(
            scripted("tck-input-required-9", Came::Reply),
            Move::Answer(json!("Hello from TCK"))
        );
    }
}
