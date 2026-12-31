// SPDX-License-Identifier: Apache-2.0
//! The paired driver's signals and reads: a pull, a cursor, and the reads of endings, of what the
//! answer that ended a task says, of the words that a task was set aside, of a seat's waiting tasks
//! and of whether a task waits, each made in both spaces and compared.

use std::fmt::Debug;

use kernel::admit::cursor::Sight;
use kernel::admit::pull::{self, Fetch};
use kernel::project::{Seen, Thing};
use kernel::saying::turn::{self, Pull, Show};
use kernel::shape::ledger::{Id, Name, Signalled};
use kernel::shape::parties::Credential;
use kernel::shape::seats::Hold;
use kernel::shape::turn::Turn;
use kit::{Address, Agent, Answer, Completion, Driver, Ending, Refusal, Shown, Task};
use machine::{Failed, Heard};
use serde_json::{Value, json};
use wire::Open;

use super::{Paired, ShownAs, at, kit_refusal, machine_of, text};
use crate::journeys::driver::space::{OWNER, owner_at};
use crate::journeys::driver::unread::Unread;
use crate::journeys::driver::{answered, failed, principal, refused, seat};

impl Paired {
    /// Pulls in both spaces, comparing what the wire shows with what the turn in process holds, and
    /// answers the tasks the wire shows.
    pub(super) fn pulled(
        &mut self,
        agent: &Agent,
        name: &str,
        tasks: &[Task],
    ) -> Answer<Vec<Shown>> {
        let pull = Pull {
            credential: Credential(agent.0.clone()),
            seat: seat(&agent.0),
            at: seat(&agent.0),
            turn: Name(name.to_owned()),
            fetch: tasks.iter().map(|task| Id(task.0.clone())).collect(),
        };
        let by = principal(&agent.0);
        let came = machine_of(&self.kernel).signal::<Fetch>(&by, &pull);
        let kernel = match answered(came).map(|heard| heard.kept) {
            Ok(Ok(Some(Signalled::Pull {
                registration, turn, ..
            }))) => self.held(agent, &registration, &turn),
            Ok(kept @ Err(_)) => refused(&kept),
            Ok(Ok(other)) => Answer::Failed(format!("a pull kept {other:?}")),
            Err(error) => failed(error),
        };
        let ids: Vec<&str> = tasks.iter().map(|task| task.0.as_str()).collect();
        let line = json!({"pull": {"as": {"seat": at(&agent.0)}, "turn": name, "tasks": ids}});
        let signal: wire::Signal = serde_json::from_value(line).unwrap();
        let wired = answered(machine_of(&self.wired).heard(&text(&agent.0), &signal));
        let came: Answer<Vec<ShownAs>> = match wired {
            Ok(Heard::Kept(wire::Signalled::Pull(kept))) => Answer::Done(
                (kept.shown.iter())
                    .map(|shown| {
                        let kind = shown
                            .message
                            .kind
                            .as_ref()
                            .map(|kind| kind.as_str().to_owned());
                        let author = shown.message.author.as_str().to_owned();
                        let said = shown.message.text.as_ref().map(|text| text.value().clone());
                        (shown.task.as_str().to_owned(), author, kind, said)
                    })
                    .collect(),
            ),
            Ok(Heard::Refused { refusal, rule }) => {
                Answer::Refused(kit_refusal(&refusal, rule.as_ref()))
            }
            Ok(other) => Answer::Failed(format!("a pull kept {other:?}")),
            Err(error) => failed(error),
        };
        self.compare(("pull", "pull"), &kernel, &came);
        match came {
            Answer::Done(shown) => Answer::Done(
                (shown.into_iter())
                    .map(|(task, _, _, said)| Shown {
                        task: Task(task),
                        text: said.and_then(|said| said.as_str().map(str::to_owned)),
                    })
                    .collect(),
            ),
            other @ (Answer::Refused(_)
            | Answer::Unsure
            | Answer::Failed(_)
            | Answer::NotBuilt(_)) => unanswered(&other),
        }
    }

    /// Reports a cursor in both spaces, comparing the position each holds after it, and answers
    /// the wired space's.
    pub(super) fn shown_through(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        let show = Show {
            credential: Credential(agent.0.clone()),
            task: Id(task.0.clone()),
        };
        let kernel =
            match answered(machine_of(&self.kernel).signal::<Sight>(&principal(&agent.0), &show)) {
                Ok(heard) => match heard.kept {
                    Ok(Some(Signalled::Cursor { place, .. })) => {
                        Answer::Done(Some(place.unwrap_or_default().0))
                    }
                    Ok(None) => Answer::Done(None),
                    Ok(Some(other)) => Answer::Failed(format!("a cursor kept {other:?}")),
                    Err(refusal) => Answer::Refused(Refusal {
                        code: refusal.code.0,
                        rule: refusal.rule.map(|rule| rule.0),
                    }),
                },
                Err(error) => failed(error),
            };
        let line = json!({"cursor": {"as": {"seat": at(&agent.0)}, "task": task.0}});
        let signal: wire::Signal = serde_json::from_value(line).unwrap();
        let wired = match answered(machine_of(&self.wired).heard(&text(&agent.0), &signal)) {
            Ok(Heard::Kept(wire::Signalled::Cursor(kept))) => {
                Answer::Done(kept.kept.map(|kept| kept.get()))
            }
            Ok(Heard::Refused { refusal, rule }) => {
                Answer::Refused(kit_refusal(&refusal, rule.as_ref()))
            }
            Ok(other) => Answer::Failed(format!("a cursor kept {other:?}")),
            Err(error) => failed(error),
        };
        self.compare(("cursor", "cursor"), &kernel, &wired);
        if let Answer::Done(kept) = &wired {
            self.unread(Unread::Kept(*kept));
        }
        match wired {
            Answer::Done(_) => Answer::Done(()),
            other @ (Answer::Refused(_)
            | Answer::Unsure
            | Answer::Failed(_)
            | Answer::NotBuilt(_)) => unanswered(&other),
        }
    }

    /// Reads the endings served in both spaces, and answers the wired space's.
    pub(super) fn endings_both(&mut self, agent: &Agent, task: &Task) -> Answer<Vec<Ending>> {
        let kernel = self.kernel.endings(agent, task);
        let wired = self.endings_seen(agent, task);
        self.compare(("endings", "endings"), &kernel, &wired);
        wired
    }

    /// Reads what the answer that ended `task` says in both spaces, and answers the wired space's:
    /// the task, then the message that it names as its answer. An act is made in process with the
    /// bytes of the wire's content, so what the kernel's says is read back from them as JSON.
    pub(super) fn answer_both(&mut self, sender: &Agent, task: &Task) -> Answer<Option<String>> {
        let kernel = match self.kernel.answer_read(sender, task) {
            Answer::Done(said) => {
                Answer::Done(said.and_then(|said| serde_json::from_str(&said).ok()))
            }
            other @ (Answer::Refused(_)
            | Answer::Unsure
            | Answer::Failed(_)
            | Answer::NotBuilt(_)) => other,
        };
        let answer = match self.viewed(sender, &json!({"task": task.0})) {
            Ok(Some(wire::Seen::Task(seen))) => Ok(seen.answer),
            Ok(other) => Err(Answer::Failed(format!("a task read as {other:?}"))),
            Err(error) => Err(failed(error)),
        };
        let wired = match answer {
            Ok(Some(answer)) => match self.viewed(sender, &json!({"message": answer})) {
                Ok(Some(seen)) => said(&seen).map_or_else(
                    || Answer::Failed(format!("an answer read as {seen:?}")),
                    |said| Answer::Done(Some(said)),
                ),
                Ok(None) => Answer::Done(None),
                Err(error) => failed(error),
            },
            Ok(None) => Answer::Done(None),
            Err(answer) => answer,
        };
        self.compare(("answer", "answer"), &kernel, &wired);
        wired
    }

    /// Reads in both spaces how many times `to` was told that `task` was set aside, and answers the
    /// wired space's: an agent's head through the wire made as its seat, the owner seat's made as
    /// `"owner"`.
    pub(super) fn asides_both(&mut self, to: &Address, task: &Task) -> Answer<usize> {
        let kernel = self.kernel.asides(to, task);
        let seen = match to {
            Address::Agent(agent) => self.viewed(agent, &json!({"head": at(&agent.0)})),
            Address::Owner => self.viewed_as_owner(&json!({"head": owner_at()})),
        };
        let wired = match seen {
            Ok(Some(wire::Seen::Head(head))) => Answer::Done(
                (head.items.iter())
                    .filter(|item| {
                        item.word == Open::Known(wire::Item::Aside) && item.fact.as_str() == task.0
                    })
                    .count(),
            ),
            Ok(other) => Answer::Failed(format!("a head read as {other:?}")),
            Err(error) => failed(error),
        };
        self.compare(("asides", "asides"), &kernel, &wired);
        wired
    }

    /// Reads a seat's waiting tasks in both spaces, and answers the wired space's.
    pub(super) fn waiting_both(&mut self, agent: &Agent) -> Answer<usize> {
        let kernel = self.kernel.waiting(agent);
        let wired = match self.viewed(agent, &json!({"seat": at(&agent.0)})) {
            Ok(Some(wire::Seen::Seat(seen))) => {
                usize::try_from(seen.unattended.get().saturating_add(seen.gated.get())).map_or_else(
                    |_| Answer::Failed(format!("a seat read as {seen:?}")),
                    Answer::Done,
                )
            }
            Ok(other) => Answer::Failed(format!("a seat read as {other:?}")),
            Err(error) => failed(error),
        };
        self.compare(("waiting", "waiting"), &kernel, &wired);
        wired
    }

    /// Reads whether a task waits in both spaces, and answers the wired space's.
    pub(super) fn waits_both(&mut self, sender: &Agent, task: &Task) -> Answer<bool> {
        let kernel = self.kernel.waits(sender, task);
        let wired = match self.viewed(sender, &json!({"task": task.0})) {
            Ok(Some(wire::Seen::Task(seen))) => Answer::Done(seen.unattended),
            Ok(None) => Answer::Done(false),
            Ok(other) => Answer::Failed(format!("a task read as {other:?}")),
            Err(error) => failed(error),
        };
        self.compare(("waits", "waits"), &kernel, &wired);
        wired
    }

    /// What the wire is to show of `kept`, a turn of `agent`'s `registration` in process: each task
    /// it fetched that the kernel says the registration holds (`pull::held`), as the machine reads
    /// the hold and the task, in the kernel's order of the head the machine reads
    /// (`turn::in_head_order`); with its message said as its sender's seat, of no kind, saying the
    /// text its sender sent.
    fn held(&self, agent: &Agent, registration: &Id, kept: &Turn) -> Answer<Vec<ShownAs>> {
        let read = |thing| self.kernel.read(agent, thing);
        let hold = match read(Thing::Hold(registration.clone())) {
            Ok(Seen::Hold {
                hold: Hold::Live(live),
                ..
            }) => live,
            Ok(other) => return Answer::Failed(format!("a registration read as {other:?}")),
            Err(answer) => return answer,
        };
        let head = match read(Thing::Head(seat(&agent.0))) {
            Ok(Seen::Head(head)) => head,
            Ok(other) => return Answer::Failed(format!("a head read as {other:?}")),
            Err(answer) => return answer,
        };
        let mut tasks = Vec::new();
        for fetched in turn::fetched(kept) {
            match read(Thing::Task(fetched.task.clone())) {
                Ok(Seen::Task { task, .. }) => {
                    let by = principal(&agent.0);
                    if pull::held(&task, &seat(&agent.0), &by, &hold) {
                        tasks.push(fetched.task.clone());
                    }
                }
                Ok(other) => return Answer::Failed(format!("a task read as {other:?}")),
                Err(answer) => return answer,
            }
        }
        let shown = turn::in_head_order(&tasks, |id| id, &head).into_iter();
        Answer::Done(
            shown
                .map(|task| {
                    let (sender, said) = self.senders.get(&task.0).cloned().unwrap_or_default();
                    (task.0.clone(), at(&sender), None, Some(Value::String(said)))
                })
                .collect(),
        )
    }

    /// Reads `thing`, as the wire writes it, by `agent` as its own seat, through the wire.
    pub(super) fn viewed(
        &self,
        agent: &Agent,
        thing: &Value,
    ) -> Result<Option<wire::Seen>, Failed> {
        let read = json!({"as": {"seat": at(&agent.0)}, "of": thing});
        let read: wire::Read = serde_json::from_value(read).unwrap();
        answered(machine_of(&self.wired).viewed(&text(&agent.0), &read))
    }

    /// Reads `thing`, as the wire writes it, made as the space's owner, through the wire.
    fn viewed_as_owner(&self, thing: &Value) -> Result<Option<wire::Seen>, Failed> {
        let read = json!({"as": OWNER, "of": thing});
        let read: wire::Read = serde_json::from_value(read).unwrap();
        answered(machine_of(&self.wired).viewed(&text(OWNER), &read))
    }

    /// Each ending of `task` that `agent` has been served, read through the wire: its head, then
    /// the task.
    fn endings_seen(&self, agent: &Agent, task: &Task) -> Answer<Vec<Ending>> {
        let served = match self.viewed(agent, &json!({"head": at(&agent.0)})) {
            Ok(Some(wire::Seen::Head(head))) => (head.items.iter())
                .filter(|item| {
                    item.word == Open::Known(wire::Item::Ending) && item.fact.as_str() == task.0
                })
                .count(),
            Ok(other) => return Answer::Failed(format!("a head read as {other:?}")),
            Err(error) => return failed(error),
        };
        if served == 0 {
            return Answer::Done(Vec::new());
        }
        match self.viewed(agent, &json!({"task": task.0})) {
            Ok(Some(wire::Seen::Task(seen))) => match ending(&seen) {
                Some(ending) => Answer::Done(vec![ending; served]),
                None => Answer::Failed(format!("a task served as ended read as {seen:?}")),
            },
            Ok(other) => Answer::Failed(format!("a task served as ended read as {other:?}")),
            Err(error) => failed(error),
        }
    }
}

/// An answer that was not done, as one of another type.
fn unanswered<T: Debug, U>(answer: &Answer<T>) -> Answer<U> {
    match answer {
        Answer::Done(done) => Answer::Failed(format!("{done:?} was done")),
        Answer::Refused(refusal) => Answer::Refused(refusal.clone()),
        Answer::Unsure => Answer::Unsure,
        Answer::Failed(what) => Answer::Failed(what.clone()),
        Answer::NotBuilt(what) => Answer::NotBuilt(what.clone()),
    }
}

/// The text of a message the wire shows; none where it shows no message, or one that says no text.
pub(crate) fn said(seen: &wire::Seen) -> Option<String> {
    let wire::Seen::Message(message) = seen else {
        return None;
    };
    let text = message.text.as_ref()?;
    text.value().as_str().map(str::to_owned)
}

/// The kit's word for how a task the wire shows ended, where it has.
pub(crate) fn ending(seen: &wire::TaskSeen) -> Option<Ending> {
    let known = |ending| seen.ending == Some(Open::Known(ending));
    let detail = |detail| seen.detail == Some(Open::Known(detail));
    if known(wire::Ending::Completed) {
        return [
            (wire::Detail::Answer, Completion::Answer),
            (wire::Detail::Attention, Completion::Attention),
            (wire::Detail::Report, Completion::Report),
        ]
        .into_iter()
        .find(|(word, _)| detail(*word))
        .map(|(_, by)| Ending::Completed(by));
    }
    [
        (wire::Ending::Refused, Ending::Refused),
        (wire::Ending::Canceled, Ending::Canceled),
        (wire::Ending::Expired, Ending::Expired),
    ]
    .into_iter()
    .find(|(word, _)| known(*word))
    .map(|(_, ending)| ending)
}
