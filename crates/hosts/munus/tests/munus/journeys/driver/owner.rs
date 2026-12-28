// SPDX-License-Identifier: Apache-2.0
//! The space's owner reads and waits as no seat, in process and through a running munus: it reads
//! a task set aside at the grade of the envelope, the grade a task's stakeholders always see; its
//! wait on the task has not ended while it is set aside, which is no ending, and has once its
//! deadline ends it (§4.5); and its wait on the task's message, which as no seat it does not see,
//! is answered nothing (§8.3). In process the reads and waits go through the machine as the wire
//! carries them; through a running munus, through the client.

use kit::{Agent, Answer, Driver, Said};
use machine::Awaited;
use serde_json::{Value, json};
use wire::{Seen, Text, Waited};

use super::http::Http;
use super::space::OWNER;
use super::{InProcess, answered, failed};

/// How many releases meet the line of releases, by default.
const RELEASES: usize = 12;

/// How long the task may stay open, in seconds.
const WITHIN: u64 = 3_600;

/// What the owner was answered, each as the wire writes it: its read of the task set aside, its
/// wait on the task then, its wait on the task's message, and its wait on the task once its
/// deadline passed.
type Owned = [Answer<Value>; 4];

/// The reads and waits made as the space's owner, through a driver of one tier.
trait AsOwner: Driver {
    /// What `of` reads as, made as the owner.
    fn seen(&self, of: &Value) -> Answer<Seen>;

    /// What a wait for no time on `of`, made as the owner, is answered.
    fn waited(&self, of: &Value) -> Answer<Waited>;
}

impl AsOwner for InProcess {
    fn seen(&self, of: &Value) -> Answer<Seen> {
        let read = owner_read(of);
        match self.opened() {
            Ok(opened) => match answered(opened.machine.viewed(&owner(), &read)) {
                Ok(seen) => Answer::Done(
                    seen.unwrap_or_else(|| serde_json::from_value(json!({"nothing": {}})).unwrap()),
                ),
                Err(error) => failed(error),
            },
            Err(answer) => answer,
        }
    }

    fn waited(&self, of: &Value) -> Answer<Waited> {
        let read = owner_read(of);
        match self.opened() {
            Ok(opened) => match answered(opened.machine.waited(&owner(), &read, Some(0))) {
                Ok(Awaited::Answered(waited)) => Answer::Done(waited),
                Ok(Awaited::Refused(refusal)) => Answer::Failed(format!("refused: {refusal:?}")),
                Err(failure) => failed(failure),
            },
            Err(answer) => answer,
        }
    }
}

impl AsOwner for Http {
    fn seen(&self, of: &Value) -> Answer<Seen> {
        self.seen_as_owner(of)
    }

    fn waited(&self, of: &Value) -> Answer<Waited> {
        self.waited_as_owner(of)
    }
}

/// The space's owner, as the wire names a principal.
fn owner() -> Text {
    Text::new(OWNER).unwrap()
}

/// The read of `of` made as the owner, as the wire carries it.
fn owner_read(of: &Value) -> wire::Read {
    serde_json::from_value(json!({"as": "owner", "of": of})).unwrap()
}

/// What `answer` holds, as `write` writes it.
fn written<T>(answer: Answer<T>, write: impl FnOnce(&T) -> Value) -> Answer<Value> {
    match answer {
        Answer::Done(value) => Answer::Done(write(&value)),
        Answer::Refused(refusal) => Answer::Refused(refusal),
        Answer::Unsure => Answer::Unsure,
        Answer::Failed(what) => Answer::Failed(what),
        Answer::NotBuilt(what) => Answer::NotBuilt(what),
    }
}

/// What a read answered, as the wire writes it.
fn seen(answer: Answer<Seen>) -> Answer<Value> {
    written(answer, |seen| serde_json::to_value(seen).unwrap())
}

/// What a wait answered, as the wire writes it.
fn waited(answer: Answer<Waited>) -> Answer<Value> {
    written(answer, |waited| serde_json::to_value(waited).unwrap())
}

/// Has `ana` tell `bo` one thing, and `bo`'s runtime take it and release it, twelve times, so that
/// the twelfth release sets it aside; then the owner reads it, waits on it and on its message, and,
/// once the clock has passed its deadline and the courier with it, waits on it again.
fn owned(driver: &mut impl AsOwner) -> Owned {
    let (ana, bo) = (Agent::named("ana"), Agent::named("bo"));
    kit::journey::opened(driver, &ana, &bo).unwrap();
    let said = Said {
        to: bo.clone(),
        text: "the build is red".to_owned(),
        within: WITHIN,
        id: "ana-1".to_owned(),
    };
    let Answer::Done(kit::Sent { task }) = driver.send(&ana, &said) else {
        panic!("the send was not done");
    };
    for released in 0..RELEASES {
        assert_eq!(driver.take(&bo, &task), Answer::Done(()), "take {released}");
        assert_eq!(
            driver.release(&bo, &task),
            Answer::Done(()),
            "release {released}"
        );
    }
    let of_the_task = json!({"task": task.0});
    let read = seen(driver.seen(&of_the_task));
    let set_aside = waited(driver.waited(&of_the_task));
    let message = waited(driver.waited(&json!({"message": "message-1"})));
    assert_eq!(driver.advance(WITHIN), Answer::Done(()));
    assert_eq!(driver.courier(), Answer::Done(()));
    let expired = waited(driver.waited(&of_the_task));
    [read, set_aside, message, expired]
}

/// The owner reads a task set aside at the grade of the envelope, and its wait on it ends at its
/// ending and not at the set-aside, in process and through a running munus; its wait on the
/// message is answered nothing.
///
/// Scenario: in process, through the machine as the wire carries each call, and through a running
/// munus: `ana` tells `bo` one thing, open for an hour; `bo`'s runtime takes it and releases it
/// twelve times, so that it is set aside (§4.5). The space's owner, as `"owner"`, reads the task,
/// waits on it for no time, and waits on its message, `message-1`, for no time; the clock moves an
/// hour, the courier passes, and the owner waits on the task again.
///
/// Expected behavior:
/// - in each tier alike, the owner reads the task `set_aside`, unattended, as its sender would,
///   with the id of its message and `bo`'s twelve custodies of it, each `released`;
/// - its wait on it is answered `not_ended`, seeing it `set_aside`: set aside is no ending;
/// - its wait on the message is answered `nothing`: as no seat it sees no message;
/// - once the deadline has passed, its wait on the task is answered `ended`, seeing it closed,
///   `expired`.
#[test]
fn the_owner_reads_a_task_set_aside_and_its_wait_ends_at_the_task_s_ending() {
    let inside = owned(&mut InProcess::named("owner-reads"));
    let over = owned(&mut Http::default());

    for owned in [inside, over] {
        let Answer::Done(read) = &owned[0] else {
            panic!("the owner read {:?}", owned[0]);
        };
        // The two tiers' clocks start apart, and each moves only as the driver moves it.
        let opened = read["task"]["opened_at"].as_str().unwrap();
        let due_at = (opened.parse::<u64>().unwrap() + WITHIN).to_string();
        let released = json!({"seat": "agent/bo", "taken_at": opened, "ended": "released",
            "ended_at": opened});
        let custodies = vec![released; 12];
        let set_aside = json!({"task": {"position": "set_aside", "unattended": true,
            "message": "message-1", "from": "agent/ana", "to": "agent/bo", "opened_at": opened,
            "deadline": due_at, "custodies": custodies}});
        let expired = json!({"task": {"position": "closed", "ending": "expired",
            "unattended": false, "message": "message-1", "from": "agent/ana", "to": "agent/bo",
            "opened_at": opened, "ended_at": due_at, "deadline": due_at,
            "custodies": custodies}});
        let due = [
            Answer::Done(set_aside.clone()),
            Answer::Done(json!({"waited": "not_ended", "seen": [set_aside]})),
            Answer::Done(json!({"waited": "nothing", "seen": []})),
            Answer::Done(json!({"waited": "ended", "seen": [expired]})),
        ];
        assert_eq!(owned, due);
    }
}
