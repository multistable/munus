// SPDX-License-Identifier: Apache-2.0
//! A scripted machine: it answers each call with a fixed value of the wire, holds a wait where it
//! is told to, takes as long over an act as it is told to, answers readiness as it is told to and
//! counts each time it is asked, and tells the test what it was asked, by whom, and what the seam
//! asserted.

use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use machine::{Acted, Awaited, Failed, Health, Heard, Metrics, Speak, TaskWithMessages, TasksSent};
use tokio::sync::Notify;
use wire::{Act, CardSeen, Natural, Position, Read, Refusal, Seen, Signal, Text, Until, Waited};

use crate::served::SPACE;

/// One call the scripted machine was asked: what it was, by whom, and its value as JSON.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// `act`, `heard`, `viewed` or `waited`.
    pub call: &'static str,
    /// The principal the call was made by.
    pub principal: String,
    /// The attributes the seam asserted for it, which only an act carries.
    pub asserted: BTreeMap<String, String>,
    /// The act, signal or read, written as JSON; for a wait, then ` for ` and its seconds, or
    /// ` for none`, and ` until asked` where it waits until asked.
    pub value: String,
}

/// The waits a scripted machine holds: how many it holds now, how many were let go before they
/// were answered, and what answers those it holds.
#[derive(Debug, Default)]
pub struct Waits {
    /// How many it holds now.
    pub held: AtomicUsize,
    /// How many were let go, dropped before they were answered.
    pub let_go: AtomicUsize,
    /// What answers every wait held, once notified.
    pub answer: Notify,
}

/// One wait the scripted machine holds, until it is answered or dropped.
struct Holding<'a> {
    /// The waits it is among.
    waits: &'a Waits,
    /// Whether it was answered.
    answered: bool,
}

impl<'a> Holding<'a> {
    /// Holds one more wait among `waits`.
    fn new(waits: &'a Waits) -> Self {
        waits.held.fetch_add(1, Ordering::SeqCst);
        Self {
            waits,
            answered: false,
        }
    }
}

impl Drop for Holding<'_> {
    fn drop(&mut self) {
        self.waits.held.fetch_sub(1, Ordering::SeqCst);
        if !self.answered {
            self.waits.let_go.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// How a scripted machine answers readiness: what it answers, after how long, and how many times
/// it was asked.
#[derive(Debug, Default)]
pub struct Readiness {
    /// What it answers: ready where it holds none, else the failure it holds.
    pub failed: Mutex<Option<Failed>>,
    /// How long it takes to answer.
    pub takes: Mutex<Duration>,
    /// How many times it was asked.
    pub asked: AtomicUsize,
}

/// A machine that answers each call with a fixed value, and keeps what it was asked.
#[derive(Debug)]
pub struct Scripted {
    /// What an act is answered.
    pub acted: Result<Acted, Failed>,
    /// What a signal is answered.
    pub heard: Result<Heard, Failed>,
    /// What a read is answered.
    pub viewed: Result<Seen, Failed>,
    /// What a wait is answered: at once, or once [`Waits::answer`] is notified, where it holds.
    pub waited: Result<Awaited, Failed>,
    /// Whether a wait is held until [`Waits::answer`] is notified, or answered at once.
    pub holds: bool,
    /// The waits it holds.
    pub waits: Waits,
    /// How long it takes over an act before it answers.
    pub acting: Duration,
    /// How it answers readiness.
    pub readiness: Readiness,
    /// Each call asked, in order.
    pub asked: Mutex<Vec<Asked>>,
    /// How it answers a read of the space's health.
    pub health: Result<Option<Health>, Failed>,
    /// How it answers a read of the operator's metrics.
    pub metrics: Result<Option<Metrics>, Failed>,
}

impl Scripted {
    /// A machine that answers every call `failed`, a wait among them.
    pub fn failing(failed: &Failed) -> Self {
        Self::answering(
            Err(failed.clone()),
            Err(failed.clone()),
            Err(failed.clone()),
        )
        .waiting(Err(failed.clone()), Holds::AtOnce)
    }

    /// A machine that answers an act `acted`, a signal `heard` and a read `viewed`.
    pub fn answering(
        acted: Result<Acted, Failed>,
        heard: Result<Heard, Failed>,
        viewed: Result<Seen, Failed>,
    ) -> Self {
        Self {
            acted,
            heard,
            viewed,
            waited: Ok(Awaited::Answered(Waited::Nothing)),
            holds: false,
            waits: Waits::default(),
            acting: Duration::ZERO,
            readiness: Readiness::default(),
            asked: Mutex::new(Vec::new()),
            health: Err(Failed::NotBuilt(
                "the scripted machine reads no space's health".to_owned(),
            )),
            metrics: Err(Failed::NotBuilt(
                "the scripted machine reads no space's metrics".to_owned(),
            )),
        }
    }

    /// The same machine, answering a read of the space's health `health`: none, as for a
    /// principal that is not the space's owner.
    pub fn healthy(self, health: Option<Health>) -> Self {
        Self {
            health: Ok(health),
            ..self
        }
    }

    /// The same machine, answering a read of the operator's metrics `metrics`: none, as for a
    /// principal that is not the space's owner.
    pub fn measured(self, metrics: Option<Metrics>) -> Self {
        Self {
            metrics: Ok(metrics),
            ..self
        }
    }

    /// The same machine, taking `acting` over each act before it answers.
    pub fn acting(self, acting: Duration) -> Self {
        Self { acting, ..self }
    }

    /// The same machine, answering a wait `waited`, at once or, where it `holds`, once notified.
    pub fn waiting(self, waited: Result<Waited, Failed>, holds: Holds) -> Self {
        Self {
            waited: waited.map(Awaited::Answered),
            holds: holds == Holds::Held,
            ..self
        }
    }

    /// The same machine, refusing every wait `refusal`, at once.
    pub fn refusing_waits(self, refusal: Refusal) -> Self {
        Self {
            waited: Ok(Awaited::Refused(Box::new(refusal))),
            holds: false,
            ..self
        }
    }

    /// Each call asked so far.
    pub fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }

    /// Keeps that it was asked `call` by `principal`, for which the seam asserted `asserted`, of
    /// `value`.
    fn ask(
        &self,
        call: &'static str,
        principal: &Text,
        asserted: &BTreeMap<String, String>,
        value: String,
    ) {
        self.asked.lock().unwrap().push(Asked {
            call,
            principal: principal.as_str().to_owned(),
            asserted: asserted.clone(),
            value,
        });
    }
}

impl Speak for Scripted {
    fn serves_named(&self, space: &Text) -> bool {
        space.as_str() == SPACE
    }

    fn act(
        &self,
        principal: &Text,
        asserted: &BTreeMap<String, String>,
        act: &Act,
    ) -> impl Future<Output = Result<Acted, Failed>> + Send {
        self.ask(
            "act",
            principal,
            asserted,
            serde_json::to_string(act).unwrap(),
        );
        let (acted, acting) = (self.acted.clone(), self.acting);
        async move {
            if !acting.is_zero() {
                tokio::time::sleep(acting).await;
            }
            acted
        }
    }

    fn heard(
        &self,
        principal: &Text,
        signal: &Signal,
    ) -> impl Future<Output = Result<Heard, Failed>> + Send {
        self.ask(
            "heard",
            principal,
            &BTreeMap::new(),
            serde_json::to_string(signal).unwrap(),
        );
        ready(self.heard.clone())
    }

    fn health(
        &self,
        principal: &Text,
    ) -> impl Future<Output = Result<Option<Health>, Failed>> + Send {
        self.ask("health", principal, &BTreeMap::new(), String::new());
        ready(self.health.clone())
    }

    fn metrics(
        &self,
        principal: &Text,
    ) -> impl Future<Output = Result<Option<Metrics>, Failed>> + Send {
        self.ask("metrics", principal, &BTreeMap::new(), String::new());
        ready(self.metrics.clone())
    }

    fn viewed(
        &self,
        principal: &Text,
        read: &Read,
    ) -> impl Future<Output = Result<Seen, Failed>> + Send {
        self.ask(
            "viewed",
            principal,
            &BTreeMap::new(),
            serde_json::to_string(read).unwrap(),
        );
        ready(self.viewed.clone())
    }

    fn task_with_messages(
        &self,
        principal: &Text,
        read: &Read,
        newest: usize,
    ) -> impl Future<Output = Result<Option<TaskWithMessages>, Failed>> + Send {
        let value = format!("{} with {newest}", serde_json::to_string(read).unwrap());
        self.ask("task_with_messages", principal, &BTreeMap::new(), value);
        ready(Err(Failed::NotBuilt(
            "the API reads no task with its messages".to_owned(),
        )))
    }

    fn tasks_with_messages(
        &self,
        principal: &Text,
        read: &Read,
        (ids, newest): (&[Text], usize),
    ) -> impl Future<Output = Result<Vec<Option<TaskWithMessages>>, Failed>> + Send {
        let value = format!(
            "{} {} newest {newest}",
            serde_json::to_string(read).unwrap(),
            ids.len()
        );
        self.ask("tasks_with_messages", principal, &BTreeMap::new(), value);
        ready(Err(Failed::NotBuilt(
            "the HTTP API reads no tasks with their messages".to_owned(),
        )))
    }

    fn tasks_sent(
        &self,
        principal: &Text,
        read: &Read,
        _: machine::Naming,
    ) -> impl Future<Output = Result<TasksSent, Failed>> + Send {
        let value = serde_json::to_string(read).unwrap();
        self.ask("tasks_sent", principal, &BTreeMap::new(), value);
        ready(Err(Failed::NotBuilt(
            "the HTTP API reads no tasks sent".to_owned(),
        )))
    }

    fn task_changes(
        &self,
        principal: &Text,
        read: &Read,
        (placed, after, seconds): (usize, Natural, u64),
    ) -> impl Future<Output = Result<Option<TaskWithMessages>, Failed>> + Send {
        let value = format!(
            "{} after {placed} and {} for {seconds}",
            serde_json::to_string(read).unwrap(),
            after.get()
        );
        self.ask("task_changes", principal, &BTreeMap::new(), value);
        ready(Err(Failed::NotBuilt(
            "the API reads no task as it changes".to_owned(),
        )))
    }

    fn waited_until(
        &self,
        principal: &Text,
        read: &Read,
        (seconds, until): (Option<u64>, Until),
    ) -> impl Future<Output = Result<Awaited, Failed>> + Send {
        let length = seconds.map_or_else(|| "none".to_owned(), |seconds| seconds.to_string());
        let until = if until == Until::Asked {
            " until asked"
        } else {
            ""
        };
        let value = format!(
            "{} for {length}{until}",
            serde_json::to_string(read).unwrap()
        );
        self.ask("waited", principal, &BTreeMap::new(), value);
        let holding = Holding::new(&self.waits);
        async move {
            let mut holding = holding;
            // A wait of no length is a read, answered at once, as the machine answers it.
            if self.holds && seconds != Some(0) {
                self.waits.answer.notified().await;
            }
            holding.answered = true;
            self.waited.clone()
        }
    }

    fn changed_since(
        &self,
        principal: &Text,
        read: &Read,
        (joined, position, seconds): (usize, Position, Option<u64>),
    ) -> impl Future<Output = Result<Awaited, Failed>> + Send {
        let length = seconds.map_or_else(|| "none".to_owned(), |seconds| seconds.to_string());
        let value = format!(
            "{} past {joined} joined and {} for {length}",
            serde_json::to_string(read).unwrap(),
            serde_json::to_string(&position).unwrap()
        );
        self.ask("changed_since", principal, &BTreeMap::new(), value);
        let holding = Holding::new(&self.waits);
        async move {
            let mut holding = holding;
            // A wait of no length is a read, answered at once, as the machine answers it.
            if self.holds && seconds != Some(0) {
                self.waits.answer.notified().await;
            }
            holding.answered = true;
            self.waited.clone()
        }
    }

    fn carded(&self, _: &Text) -> impl Future<Output = Result<Option<CardSeen>, Failed>> + Send {
        ready(Ok(None))
    }

    fn ready(&self) -> impl Future<Output = Result<(), Failed>> + Send {
        self.readiness.asked.fetch_add(1, Ordering::SeqCst);
        let failed = self.readiness.failed.lock().unwrap().clone();
        let takes = *self.readiness.takes.lock().unwrap();
        async move {
            if !takes.is_zero() {
                tokio::time::sleep(takes).await;
            }
            failed.map_or(Ok(()), Err)
        }
    }
}

/// Whether a scripted machine holds a wait until it is told to answer it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    /// It answers at once.
    AtOnce,
    /// It holds the wait until [`Waits::answer`] is notified.
    Held,
}
