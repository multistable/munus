// SPDX-License-Identifier: Apache-2.0
//! The scripted agent: it takes the seat `agent/kit` and acts on each task by the prefix of the id
//! the kit gave its message, as the kit's scenario files say (`scenarios/core_operations.feature`
//! at the pinned commit). It speaks munus's wire through munus's client, and no A2A type.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use client::{Client, Server};
use serde_json::{Value, json};
use wire::{Act, AgentSeat, MadeAs, Pull, Read, Seen, Signal, Signalled, Text, Thing};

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
}

/// Returns what the agent does with a message whose act's id is `act`, the kit's `messageId`; a
/// message joined to a task it asked about, `joined`, completes it. An id of no prefix the
/// scenarios name completes the task, as the kit's own agents do by default.
#[must_use]
pub fn scripted(act: &str, joined: bool) -> Move {
    let complete = || Move::Answer(json!("Hello from TCK"));
    if joined {
        return complete();
    }
    let prefixes: [(&str, fn() -> Move); 7] = [
        ("tck-artifact-text", || {
            Move::Answer(json!({ "parts": [{ "text": "Generated text content" }] }))
        }),
        ("tck-artifact-file-url", || {
            Move::Answer(json!({ "parts": [{ "url": "https://example.com/output.txt", "filename": "output.txt", "mediaType": "text/plain" }] }))
        }),
        ("tck-artifact-file", || {
            Move::Answer(json!({ "parts": [{ "raw": "ZmlsZSBjb250ZW50", "filename": "output.txt", "mediaType": "text/plain" }] }))
        }),
        ("tck-artifact-data", || {
            Move::Answer(json!({ "parts": [{ "data": { "key": "value", "count": 42 } }] }))
        }),
        ("tck-message-response", || {
            Move::Answer(json!("Direct message response"))
        }),
        ("tck-input-required", || {
            Move::Ask(json!("Input required"))
        }),
        ("tck-reject-task", || Move::Reject),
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
    /// The words of what could not be made.
    pub fn new(api: &str, token: &str) -> Result<Self, String> {
        let server: Server = api.parse().map_err(|error| format!("{error:?}"))?;
        let principal = text("kit")?;
        let seat = text(SEAT)?;
        let client = Client::new(server, token, &principal)
            .map_err(|error| format!("{error:?}"))?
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
    /// The words of the refusal or the failure.
    pub fn register(&mut self) -> Result<(), String> {
        let seat = self.seat.as_str().to_owned();
        self.act(&json!({ "act": "take", "as": { "seat": seat }, "declared": [seat] }))
    }

    /// Takes each task waiting at the seat, and watches each it asked about for a reply; pulls
    /// those into a turn, acts on each, and ends the turn; until `stop` is set.
    ///
    /// # Errors
    ///
    /// The words of the first call that failed.
    pub fn serve(&mut self, stop: &AtomicBool) -> Result<(), String> {
        let mut turns = 0_u64;
        let mut asked: BTreeMap<String, usize> = BTreeMap::new();
        while !stop.load(Ordering::SeqCst) {
            let mut todo: Vec<String> = Vec::new();
            for task in self.waiting()? {
                let seat = self.seat.as_str().to_owned();
                let taken = self.act(&json!({ "act": "take", "as": { "seat": seat }, "declared": [["task", task]] }));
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
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            turns += 1;
            let turn = text(&format!("kit-turn-{turns}"))?;
            let tasks = todo.iter().map(|task| text(task)).collect::<Result<_, _>>()?;
            let pull = Pull::new(AgentSeat::new(self.seat.clone()), turn, tasks);
            let Ok(Signalled::Pull(kept)) = self.client.signal(&self.space, &Signal::Pull(pull)) else {
                // A task the kit ended meanwhile, as by a cancel, is no longer held: the next
                // round pulls what is.
                continue;
            };
            for shown in &kept.shown {
                let task = shown.task.as_str();
                let act = shown.message.act.as_ref().map_or("", Text::as_str);
                let joined = replied.iter().any(|replied| replied == task);
                let at = shown.message.at.as_ref().map_or(0, |at| at.get());
                let author = shown.message.author.as_str().to_owned();
                let step = scripted(act, joined);
                let _ = self.on(task, &step, (&author, at));
                if matches!(step, Move::Ask(_)) {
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
    fn waiting(&self) -> Result<Vec<String>, String> {
        let read = Read::new(MadeAs::Seat(self.seat.clone()), Thing::Seat(self.seat.clone()));
        match self.client.read(&self.space, &read).map_err(|failure| format!("{failure:?}"))? {
            Seen::Seat(seat) => Ok(seat.waiting.iter().map(|task| task.as_str().to_owned()).collect()),
            _ => Ok(Vec::new()),
        }
    }

    /// Returns how many messages joined `task`, and whether it has ended; none where the seat is
    /// not shown it.
    fn task(&self, task: &str) -> Result<Option<(usize, bool)>, String> {
        let read = Read::new(MadeAs::Seat(self.seat.clone()), Thing::Task(text(task)?));
        match self.client.read(&self.space, &read) {
            Ok(Seen::Task(seen)) => Ok(Some((seen.joined_messages.len(), seen.ending.is_some()))),
            Ok(_) | Err(_) => Ok(None),
        }
    }

    /// Makes `step` on `task`, whose message `author` said at `at`.
    fn on(&mut self, task: &str, step: &Move, (author, at): (&str, u64)) -> Result<(), String> {
        let seat = self.seat.as_str().to_owned();
        let line = match step {
            Move::Answer(content) => json!({ "act": "answer", "as": { "seat": seat }, "declared": [["task", task]], "content": content }),
            Move::Ask(content) => json!({
                "act": "send",
                "as": { "seat": seat },
                "declared": [author, ["about", ["task", task]], ["reply_by", (at + 3_600).to_string()]],
                "content": content
            }),
            Move::Reject => json!({ "act": "refuse", "as": { "seat": seat }, "declared": [["reason", "declined"], ["task", task]] }),
        };
        self.act(&line)
    }

    /// Makes the act `line` states, under an id of the agent's own.
    fn act(&mut self, line: &Value) -> Result<(), String> {
        self.made += 1;
        let mut line = line.clone();
        line["id"] = json!(format!("kit-act-{}", self.made));
        let act: Act = serde_json::from_value(line).map_err(|error| error.to_string())?;
        self.client
            .act(&self.space, &act)
            .map(|_| ())
            .map_err(|failure| format!("{failure:?}"))
    }
}

/// Returns `words` as a text of the wire.
fn text(words: &str) -> Result<Text, String> {
    Text::new(words).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Move, scripted};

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
            scripted("tck-artifact-file-url-1", false),
            Move::Answer(json!({ "parts": [{ "url": "https://example.com/output.txt", "filename": "output.txt", "mediaType": "text/plain" }] }))
        );
        assert!(matches!(scripted("tck-artifact-file-1", false), Move::Answer(content) if content["parts"][0]["raw"].is_string()));
        assert_eq!(scripted("tck-input-required-9", false), Move::Ask(json!("Input required")));
        assert_eq!(scripted("tck-reject-task-9", false), Move::Reject);
        assert_eq!(scripted("tck-anything-9", false), Move::Answer(json!("Hello from TCK")));
        assert_eq!(scripted("tck-input-required-9", true), Move::Answer(json!("Hello from TCK")));
    }
}
