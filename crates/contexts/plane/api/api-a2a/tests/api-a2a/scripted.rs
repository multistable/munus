// SPDX-License-Identifier: Apache-2.0
//! A scripted machine: it shows each thing a test gave it to the one seat the test gave it for, and
//! nothing to anyone else; answers each act and each wait as the test gave, in turn; and keeps what
//! it was asked and by whom. A task read with its messages is what it shows of the task, then of
//! each message such a read names, as one call.

use std::collections::{BTreeMap, VecDeque};
use std::future::{Future, pending, ready};
use std::sync::Mutex;

use machine::{
    Acted, Awaited, Failed, Heard, Naming, SentTask, Speak, TaskWithMessages, TasksSent,
};
use serde_json::json;
use wire::{Act, CardSeen, MadeAs, NothingSeen, Read, Receipt, Refusal, Seen, Signal, Text, Thing};
use wire::{MessageSeen, Natural, Open, Position, Until, Waited};

/// A machine that shows what it is given.
#[derive(Debug, Default)]
pub struct Scripted {
    /// What each read is shown, by its seat and the thing it names, as the wire writes the two.
    shown: BTreeMap<String, Seen>,
    /// The card of each address that has one.
    cards: BTreeMap<String, CardSeen>,
    /// What it fails every call with, where it does.
    failed: Option<Failed>,
    /// What each act is answered, in turn, by its id, or by its word where no id was given one.
    acts: Mutex<BTreeMap<String, VecDeque<Result<Acted, Failed>>>>,
    /// What each wait is answered, in turn, by the task it names.
    waits: Mutex<BTreeMap<String, VecDeque<Waited>>>,
    /// The tasks each wait on which is held, never answered.
    holds: Vec<String>,
    /// What each read of a task with its messages is answered, in turn, by the task it names, before
    /// what it shows: once they are spent, it reads what it shows.
    reads: Mutex<BTreeMap<String, VecDeque<TaskWithMessages>>>,
    /// What each read of a task as it changes is answered, in turn, by the task it names; once
    /// they are spent, it is held, never answered.
    changes: Mutex<BTreeMap<String, VecDeque<Option<TaskWithMessages>>>>,
    /// The revision of the head a task is read at.
    head: u64,
    /// Each call it was asked: the principal, then the read or the address.
    asked: Mutex<Vec<(String, String)>>,
}

impl Scripted {
    /// The same machine, showing `seen`, a line of the wire, to `seat`'s read of `thing`, a line too.
    pub fn showing(mut self, seat: &str, thing: &str, seen: &str) -> Self {
        let seen = serde_json::from_str(seen).unwrap();
        self.shown.insert(format!("{seat} {thing}"), seen);
        self
    }

    /// The same machine, the address `seat` having the card `card`, a line of the wire.
    pub fn carding(mut self, seat: &str, card: &str) -> Self {
        let card = serde_json::from_str(card).unwrap();
        self.cards.insert(seat.to_owned(), card);
        self
    }

    /// The same machine, answering the act `key` names, by its id or its word, with each of
    /// `answers` in turn, the last again once they are spent.
    pub fn acting(self, key: &str, answers: Vec<Acted>) -> Self {
        let answers = answers.into_iter().map(Ok).collect();
        self.acts.lock().unwrap().insert(key.to_owned(), answers);
        self
    }

    /// The same machine, failing the act `key` names with `failed`, after the answers it has for it.
    pub fn failing_act(self, key: &str, failed: Failed) -> Self {
        (self.acts.lock().unwrap().entry(key.to_owned()))
            .or_default()
            .push_back(Err(failed));
        self
    }

    /// The same machine, holding each wait on the task `task` and never answering it.
    pub fn holding(mut self, task: &str) -> Self {
        self.holds.push(task.to_owned());
        self
    }

    /// The same machine, answering each read of the task `task` with its messages with each of
    /// `answers` in turn, then as it shows the task.
    pub fn reading(self, task: &str, answers: Vec<TaskWithMessages>) -> Self {
        self.reads
            .lock()
            .unwrap()
            .insert(task.to_owned(), answers.into());
        self
    }

    /// The same machine, answering each read of the task `task` as it changes with each of
    /// `answers` in turn, and holding the reads after them.
    pub fn changing(self, task: &str, answers: Vec<Option<TaskWithMessages>>) -> Self {
        self.changes
            .lock()
            .unwrap()
            .insert(task.to_owned(), answers.into());
        self
    }

    /// The same machine, answering each wait on the task `task` with each of `answers` in turn, the
    /// last again once they are spent.
    pub fn waiting(self, task: &str, answers: Vec<Waited>) -> Self {
        self.waits
            .lock()
            .unwrap()
            .insert(task.to_owned(), answers.into());
        self
    }

    /// A machine that fails every call with `failed`.
    pub fn failing(failed: Failed) -> Self {
        Self {
            failed: Some(failed),
            ..Self::default()
        }
    }

    /// Each call it was asked so far: the principal, then the read or the address.
    pub fn asked(&self) -> Vec<(String, String)> {
        self.asked.lock().unwrap().clone()
    }

    /// What a read of the task `read` names with its newest `newest` messages is answered: what was
    /// scripted for it, in turn, then what it shows.
    fn with_messages(
        &self,
        read: &Read,
        newest: usize,
    ) -> Result<Option<TaskWithMessages>, Failed> {
        let task = serde_json::to_value(&read.of).unwrap()["task"]
            .as_str()
            .map(str::to_owned);
        let scripted = task.and_then(|task| self.reads.lock().unwrap().get_mut(&task)?.pop_front());
        {
            if scripted.is_some() {
                return Ok(scripted);
            }
            let MadeAs::Seat(seat) = &read.made_as else {
                return never();
            };
            let shown = |thing: &Thing| {
                let thing = serde_json::to_string(thing).unwrap();
                self.shown.get(&format!("{} {thing}", seat.as_str()))
            };
            let Some(Seen::Task(task)) = shown(&read.of) else {
                return Ok(None);
            };
            let joined = &task.joined_messages;
            let from = joined.len().saturating_sub(newest);
            let named = (joined.iter().enumerate())
                .filter(|(n, id)| *n >= from || Some(*id) == task.answer.as_ref())
                .map(|(_, id)| id);
            let messages: Vec<MessageSeen> = (task.message.iter().chain(named))
                .filter_map(|id| match shown(&Thing::Message(id.clone())) {
                    Some(Seen::Message(message)) => Some(message.clone()),
                    Some(_) | None => None,
                })
                .collect();
            let at = Natural::from(self.head);
            let said_at = (messages.iter())
                .filter_map(|message| message.id.clone())
                .map(|id| (id, at.clone()))
                .collect();
            Ok(Some(TaskWithMessages {
                positions: match &task.position {
                    Open::Known(position) => vec![(at.clone(), *position)],
                    Open::Unknown(_) => Vec::new(),
                },
                taken_on: task.taken_on_at.clone(),
                task: task.clone(),
                messages,
                at,
                said_at,
            }))
        }
    }

    /// Keeps that `principal` asked it `what`, and fails where it does.
    fn ask(&self, principal: &str, what: String) -> Result<(), Failed> {
        let mut asked = self.asked.lock().unwrap();
        asked.push((principal.to_owned(), what));
        self.failed.clone().map_or(Ok(()), Err)
    }
}

/// The failure of a call the edge never makes.
fn never<T>() -> Result<T, Failed> {
    Err(Failed::Fault(
        "the edge made a call it never makes".to_owned(),
    ))
}

impl Speak for Scripted {
    fn serves_named(&self, space: &Text) -> bool {
        space.as_str() == "dev"
    }

    fn act(
        &self,
        principal: &Text,
        _: &BTreeMap<String, String>,
        act: &Act,
    ) -> impl Future<Output = Result<Acted, Failed>> + Send {
        let asked = self.ask(principal.as_str(), serde_json::to_string(act).unwrap());
        let word = serde_json::to_value(&act.act).unwrap();
        let key = [act.id.as_str(), word.as_str().unwrap_or_default()];
        ready(asked.and_then(|()| {
            let mut acts = self.acts.lock().unwrap();
            let named = key.into_iter().find(|key| acts.contains_key(*key));
            let answers = named.and_then(|key| acts.get_mut(key));
            answers.and_then(next).unwrap_or_else(never)
        }))
    }

    fn heard(&self, _: &Text, _: &Signal) -> impl Future<Output = Result<Heard, Failed>> + Send {
        ready(never())
    }

    fn viewed(
        &self,
        principal: &Text,
        read: &Read,
    ) -> impl Future<Output = Result<Seen, Failed>> + Send {
        let asked = self.ask(principal.as_str(), serde_json::to_string(read).unwrap());
        ready(asked.and_then(|()| {
            let MadeAs::Seat(seat) = &read.made_as else {
                return never();
            };
            let thing = serde_json::to_string(&read.of).unwrap();
            let shown = self.shown.get(&format!("{} {thing}", seat.as_str()));
            Ok(shown.map_or_else(|| Seen::Nothing(NothingSeen::new()), Seen::clone))
        }))
    }

    fn task_with_messages(
        &self,
        principal: &Text,
        read: &Read,
        newest: usize,
    ) -> impl Future<Output = Result<Option<TaskWithMessages>, Failed>> + Send {
        let asked = self.ask(principal.as_str(), serde_json::to_string(read).unwrap());
        ready(asked.and_then(|()| self.with_messages(read, newest)))
    }

    fn task_changes(
        &self,
        principal: &Text,
        read: &Read,
        (placed, after, seconds): (usize, Natural, u64),
    ) -> impl Future<Output = Result<Option<TaskWithMessages>, Failed>> + Send {
        let line = serde_json::to_string(read).unwrap();
        let asked = self.ask(
            principal.as_str(),
            format!(
                "changes {line} after {placed} and {} for {seconds}",
                after.get()
            ),
        );
        let task = serde_json::to_value(&read.of).unwrap()["task"]
            .as_str()
            .map(str::to_owned);
        let held = task.as_ref().is_some_and(|task| self.holds.contains(task));
        let answer = asked.map(|()| {
            let mut changes = self.changes.lock().unwrap();
            task.and_then(|task| changes.get_mut(&task)?.pop_front())
        });
        async move {
            match answer {
                Ok(Some(answer)) if !held => Ok(answer),
                Ok(_) => pending().await,
                Err(failed) => Err(failed),
            }
        }
    }

    fn tasks_with_messages(
        &self,
        principal: &Text,
        read: &Read,
        (ids, newest): (&[Text], usize),
    ) -> impl Future<Output = Result<Vec<Option<TaskWithMessages>>, Failed>> + Send {
        let page = format!("page {}", serde_json::to_string(ids).unwrap());
        let asked = self.ask(principal.as_str(), page);
        ready(asked.and_then(|()| {
            (ids.iter())
                .map(|id| {
                    let one = Read::new(read.made_as.clone(), Thing::Task(id.clone()));
                    self.with_messages(&one, newest)
                })
                .collect()
        }))
    }

    fn tasks_sent(
        &self,
        principal: &Text,
        read: &Read,
        naming: Naming,
    ) -> impl Future<Output = Result<TasksSent, Failed>> + Send {
        let line = serde_json::to_string(read).unwrap();
        let asked = self.ask(
            principal.as_str(),
            format!("{line} named {}", naming == Naming::Conversations),
        );
        ready(asked.and_then(|()| {
            let (MadeAs::Seat(seat), Thing::Seat(to)) = (&read.made_as, &read.of) else {
                return never();
            };
            let mine = format!("{} ", seat.as_str());
            let message = |id: &Text| {
                let thing = serde_json::to_string(&Thing::Message(id.clone())).unwrap();
                match self.shown.get(&format!("{mine}{thing}")) {
                    Some(Seen::Message(message)) => Some(message),
                    Some(_) | None => None,
                }
            };
            let tasks = (self.shown.iter())
                .filter(|(key, _)| key.starts_with(&mine))
                .filter_map(|(key, seen)| {
                    let thing: Thing = serde_json::from_str(key.get(mine.len()..)?).ok()?;
                    if let (Thing::Task(id), Seen::Task(task)) = (thing, seen) {
                        Some((id, task))
                    } else {
                        None
                    }
                })
                .filter(|(_, task)| {
                    task.from.as_ref() == Some(seat) && task.to.as_ref() == Some(to)
                })
                .map(|(id, task)| {
                    let opening = task.message.as_ref().and_then(message);
                    let context = opening
                        .filter(|_| naming == Naming::Conversations)
                        .and_then(|said| said.context.clone().or(said.thread.clone()));
                    let asking = task.position == Open::Known(Position::InputRequired);
                    let asked_at = (task.joined_messages.iter().rev())
                        .filter(|_| asking)
                        .filter_map(message)
                        .find(|said| Some(&said.author) != task.from.as_ref())
                        .and_then(|said| said.at.clone());
                    SentTask {
                        id,
                        task: task.clone(),
                        context,
                        asked_at,
                    }
                })
                .collect();
            Ok(TasksSent {
                at: Natural::from(self.head),
                tasks,
            })
        }))
    }

    fn waited_until(
        &self,
        principal: &Text,
        read: &Read,
        (seconds, until): (Option<u64>, Until),
    ) -> impl Future<Output = Result<Awaited, Failed>> + Send {
        let length = seconds.map_or_else(|| "none".to_owned(), |seconds| seconds.to_string());
        let line = serde_json::to_string(read).unwrap();
        let asked = self.ask(
            principal.as_str(),
            format!("wait {line} for {length} until {}", until.as_str()),
        );
        let task = serde_json::to_value(&read.of).unwrap()["task"]
            .as_str()
            .map(str::to_owned);
        let held = task.as_ref().is_some_and(|task| self.holds.contains(task));
        let answer = asked.and_then(|()| {
            let mut waits = self.waits.lock().unwrap();
            let answers = task.and_then(|task| waits.get_mut(&task));
            answers.and_then(next).map_or_else(never, Ok)
        });
        async move {
            if held {
                pending::<()>().await;
            }
            answer.map(Awaited::Answered)
        }
    }

    fn carded(&self, seat: &Text) -> impl Future<Output = Result<Option<CardSeen>, Failed>> + Send {
        let asked = self.ask("", seat.as_str().to_owned());
        ready(asked.map(|()| self.cards.get(seat.as_str()).cloned()))
    }

    fn ready(&self) -> impl Future<Output = Result<(), Failed>> + Send {
        ready(Ok(()))
    }
}

/// Returns the next of `answers`, keeping the last once it is the only one left.
fn next<T: Clone>(answers: &mut VecDeque<T>) -> Option<T> {
    if answers.len() > 1 {
        answers.pop_front()
    } else {
        answers.front().cloned()
    }
}

/// Returns the receipt of the act `id`, which opened each of `opened`, a kind and an id.
pub fn receipt(id: &str, opened: &[(&str, &str)]) -> Acted {
    let opened: Vec<_> = (opened.iter())
        .map(|(kind, fact)| json!({ "kind": kind, "fact": fact }))
        .collect();
    let digest = format!("sha256:{}", "0".repeat(64));
    let receipt = json!({ "id": id, "digest": digest, "outcome": "admitted", "opened": opened });
    Acted::Receipt(serde_json::from_value::<Receipt>(receipt).unwrap())
}

/// Returns the plane's refusal `refusal`, by no guard.
pub fn refused(refusal: Refusal) -> Acted {
    Acted::Refused {
        refusal,
        rule: None,
    }
}
