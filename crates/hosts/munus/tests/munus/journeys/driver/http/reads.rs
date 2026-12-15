// SPDX-License-Identifier: Apache-2.0
//! The driver's reads through a running munus: the endings served at an agent's address, what the
//! answer that ended a task says, the words that a task was set aside, the tasks that wait at an
//! address and whether a task waits, each a read made as the agent's own seat and answered from what
//! the server wrote.
//!
//! The words served to the space's owner are read as the owner, of the owner's head, made as
//! `"owner"`, as a client of the wire reads them. It never reads around the server. A host test of
//! the owner's reads reads a task, and waits for no time, made as the owner too.

use kit::{Address, Agent, Answer, Ending, Remark, Remarks, Task};
use serde_json::{Value, json};
use wire::{Open, Seen, Waited};

use super::calls::{failed, then, unopened};
use super::{Http, OWNER, SPACE, at, text};
use crate::journeys::driver::paired::heard::{ending, said};
use crate::journeys::driver::paired::said::{remarked, remarks};

impl Http {
    /// Each ending of `task` served at `agent`'s address, read from its head, then the task.
    pub(super) fn endings_read(&self, agent: &Agent, task: &Task) -> Answer<Vec<Ending>> {
        let seat = at(&agent.0);
        then(
            self.head(&agent.0, &seat, wire::Item::Ending, task),
            |served| {
                if served == 0 {
                    return Answer::Done(Vec::new());
                }
                then(self.seen_as(agent, &json!({"task": task.0})), |seen| {
                    let ended = if let Seen::Task(task) = &seen {
                        ending(task)
                    } else {
                        None
                    };
                    ended.map_or_else(
                        || Answer::Failed(format!("a task served as ended read as {seen:?}")),
                        |ending| Answer::Done(vec![ending; served]),
                    )
                })
            },
        )
    }

    /// Says `remark` on `task` as `from` to `to`, a send about the task.
    pub(super) fn say_over(
        &mut self,
        from: &Agent,
        task: &Task,
        to: &Agent,
        remark: &Remark,
    ) -> Answer<()> {
        let Some(served) = &self.served else {
            return unopened();
        };
        let line = remarked(from, task, to, remark, served.now);
        self.unit(&from.0, &line)
    }

    /// What `agent` reads of what was said on `task` since it was sent: the task, then each message
    /// that it names as joined.
    pub(super) fn remarks_over(&self, agent: &Agent, task: &Task) -> Answer<Remarks> {
        then(self.seen_as(agent, &json!({"task": task.0})), |seen| {
            let Seen::Task(task) = &seen else {
                return Answer::Failed(format!("a task read as {seen:?}"));
            };
            let mut texts = Vec::new();
            for message in &task.joined_messages {
                let read = then(self.seen_as(agent, &json!({"message": message})), |seen| {
                    said(&seen).map_or_else(
                        || Answer::Failed(format!("a remark read as {seen:?}")),
                        Answer::Done,
                    )
                });
                match read {
                    Answer::Done(text) => texts.push(text),
                    other @ (Answer::Refused(_)
                    | Answer::Unsure
                    | Answer::Failed(_)
                    | Answer::NotBuilt(_)) => {
                        return then(other, |_| Answer::Failed("no remark".to_owned()));
                    }
                }
            }
            Answer::Done(remarks(task, texts))
        })
    }

    /// What the answer that ended `task` says, read as `sender`: the task, then the message that it
    /// names as its answer.
    pub(super) fn answer_said(&self, sender: &Agent, task: &Task) -> Answer<Option<String>> {
        then(self.seen_as(sender, &json!({"task": task.0})), |seen| {
            let Seen::Task(task) = &seen else {
                return Answer::Failed(format!("a task read as {seen:?}"));
            };
            let Some(answer) = &task.answer else {
                return Answer::Done(None);
            };
            then(self.seen_as(sender, &json!({"message": answer})), |seen| {
                said(&seen).map_or_else(
                    || Answer::Failed(format!("an answer read as {seen:?}")),
                    |said| Answer::Done(Some(said)),
                )
            })
        })
    }

    /// How many times `to` was served word that `task` was set aside: an agent's head read as its
    /// own seat, the owner's as the owner.
    pub(super) fn asides_read(&self, to: &Address, task: &Task) -> Answer<usize> {
        match to {
            Address::Agent(agent) => self.head(&agent.0, &at(&agent.0), wire::Item::Aside, task),
            Address::Owner => self.head(OWNER, &format!("owner/{SPACE}"), wire::Item::Aside, task),
        }
    }

    /// What `of`, as the wire writes it, reads as, made as the space's owner.
    pub(in crate::journeys::driver) fn seen_as_owner(&self, of: &Value) -> Answer<Seen> {
        self.read(OWNER, &json!({"as": OWNER, "of": of}))
    }

    /// What a wait for no time on `of`, as the wire writes it, made as the space's owner, is
    /// answered: whether what it names has ended, read at once.
    pub(in crate::journeys::driver) fn waited_as_owner(&self, of: &Value) -> Answer<Waited> {
        let read: wire::Read = match serde_json::from_value(json!({"as": OWNER, "of": of})) {
            Ok(read) => read,
            Err(said) => return Answer::Failed(format!("no read of the wire: {said}")),
        };
        let Some(served) = &self.served else {
            return unopened();
        };
        (served.client(OWNER).wait(&text(SPACE), &read, 0))
            .map_or_else(|failure| failed(&failure), Answer::Done)
    }

    /// How many tasks wait at `agent`'s address: its seat's unattended and gated.
    pub(super) fn waiting_read(&self, agent: &Agent) -> Answer<usize> {
        then(
            self.seen_as(agent, &json!({"seat": at(&agent.0)})),
            |seen| {
                let waiting = if let Seen::Seat(seat) = &seen {
                    usize::try_from(seat.unattended.get().saturating_add(seat.gated.get())).ok()
                } else {
                    None
                };
                waiting.map_or_else(
                    || Answer::Failed(format!("a seat read as {seen:?}")),
                    Answer::Done,
                )
            },
        )
    }

    /// Whether `task`, read by `sender`, waits unattended; nothing there does not.
    pub(super) fn waits_read(&self, sender: &Agent, task: &Task) -> Answer<bool> {
        then(self.seen_as(sender, &json!({"task": task.0})), |seen| {
            if let Seen::Task(task) = &seen {
                Answer::Done(task.unattended)
            } else if let Seen::Nothing(_) = &seen {
                Answer::Done(false)
            } else {
                Answer::Failed(format!("a task read as {seen:?}"))
            }
        })
    }

    /// Reads `thing` as `agent`'s own seat.
    fn seen_as(&self, agent: &Agent, thing: &Value) -> Answer<Seen> {
        let read = json!({"as": {"seat": at(&agent.0)}, "of": thing});
        self.read(&agent.0, &read)
    }

    /// Counts the items `word` of `task` on the head of `seat`, read by `who`: as the owner where
    /// `who` is the owner, else as `seat`.
    fn head(&self, who: &str, seat: &str, word: wire::Item, task: &Task) -> Answer<usize> {
        let made_as = if who == OWNER {
            json!(OWNER)
        } else {
            json!({"seat": seat})
        };
        let read = json!({"as": made_as, "of": {"head": seat}});
        then(self.read(who, &read), |seen| {
            let Seen::Head(head) = &seen else {
                return Answer::Failed(format!("a head read as {seen:?}"));
            };
            Answer::Done(
                (head.items.iter())
                    .filter(|item| item.word == Open::Known(word) && item.fact.as_str() == task.0)
                    .count(),
            )
        })
    }
}
