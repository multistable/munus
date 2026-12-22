// SPDX-License-Identifier: Apache-2.0
//! The driver's calls through the client: an act, sent again through its retry where an earlier
//! call of the same bytes was left unsure; a signal; a read; and a move of the held clock. Each is
//! written as the wire's JSON and read back into the wire's shapes, and what the client failed is
//! answered in the kit's words.

use client::{Class, Failure};
use kit::{Answer, Refusal};
use serde_json::Value;
use wire::{Advance, Natural, Problem, Receipt, Seen, Signalled};

use super::{Http, Made, NOT_BUILT, OWNER, REFUSED, SPACE, text};
use crate::journeys::driver::unread::Unread;

impl Http {
    /// Sends the act that `line` writes as `who`, which `says` in the kit's words, through a fault
    /// where one is armed. An act that says what an act sent before under the same principal and
    /// id said is that act sent again, byte for byte: through the client's retry of it where its
    /// call was left unsure, else as it was first sent. Any other is made from `line`, as an act
    /// never sent. A send's bytes name its deadline, which moves with the clock, so what an act
    /// says, and not its bytes, tells a send made again from a new one.
    pub(super) fn act(&mut self, who: &str, line: &Value, says: &str) -> Answer<Receipt> {
        let made: wire::Act = match serde_json::from_value(line.clone()) {
            Ok(act) => act,
            Err(said) => return Answer::Failed(format!("no act of the wire: {said}")),
        };
        let fault = self.armed.take();
        let Some(served) = &self.served else {
            return unopened();
        };
        let key = (who.to_owned(), made.id.as_str().to_owned());
        let again = (self.sent.get(&key)).filter(|sent| sent.says == says);
        let (act, retry) =
            again.map_or((made, None), |sent| (sent.act.clone(), sent.retry.clone()));
        if let Some(fault) = fault {
            served.relay.arm(fault);
        }
        let client = served.client(who);
        let came = match &retry {
            Some(retry) => client.again(retry),
            None => client.act(&text(SPACE), &act),
        };
        let first = Made {
            says: says.to_owned(),
            act,
            retry: None,
        };
        let sent = self.sent.entry(key).or_insert(first);
        if sent.says == says {
            match &came {
                Ok(_) => {}
                Err(failure) => sent.retry = failure.retry().cloned().or(retry),
            }
        }
        if let Ok(receipt) = &came {
            self.unread.push(Unread::outcome(receipt));
        }
        came.map_or_else(|failure| failed(&failure), Answer::Done)
    }

    /// Sends the act that `line` writes as `who`, and answers it with nothing.
    pub(super) fn unit(&mut self, who: &str, line: &Value) -> Answer<()> {
        then(self.act(who, line, &line.to_string()), |_| Answer::Done(()))
    }

    /// Sends the signal that `line` writes as `who`, through a fault where one is armed.
    pub(super) fn signal(&mut self, who: &str, line: &Value) -> Answer<Signalled> {
        let signal: wire::Signal = match serde_json::from_value(line.clone()) {
            Ok(signal) => signal,
            Err(said) => return Answer::Failed(format!("no signal of the wire: {said}")),
        };
        let fault = self.armed.take();
        let Some(served) = &self.served else {
            return unopened();
        };
        if let Some(fault) = fault {
            served.relay.arm(fault);
        }
        let came = served.client(who).signal(&text(SPACE), &signal);
        came.map_or_else(|failure| failed(&failure), Answer::Done)
    }

    /// Reads what `line` writes as `who`.
    pub(super) fn read(&self, who: &str, line: &Value) -> Answer<Seen> {
        let read: wire::Read = match serde_json::from_value(line.clone()) {
            Ok(read) => read,
            Err(said) => return Answer::Failed(format!("no read of the wire: {said}")),
        };
        let Some(served) = &self.served else {
            return unopened();
        };
        (served.client(who).read(&text(SPACE), &read))
            .map_or_else(|failure| failed(&failure), Answer::Done)
    }

    /// Moves the held clock to `to`, and answers the time it then holds, once the courier's loop
    /// has passed at it.
    pub(super) fn moved(&mut self, to: u64) -> Answer<u64> {
        let Some(served) = &mut self.served else {
            return unopened();
        };
        match served.client(OWNER).clock(&Advance::new(Natural::from(to))) {
            Ok(advanced) => {
                served.now = advanced.now.get();
                Answer::Done(served.now)
            }
            Err(failure) => failed(&failure),
        }
    }
}

/// What the driver answers for a call the client failed: a stop as not built, 501, is not built;
/// a plane's refusal, 409, is refused, with its reason and its rule; no whole answer, or a failure
/// that leaves an act unsure, is unsure; anything else failed, in the client's words.
pub(super) fn failed<T>(failure: &Failure) -> Answer<T> {
    match failure.class() {
        Class::Refused(problem) if problem.status() == NOT_BUILT => {
            Answer::NotBuilt(format!("the server answered 501: {}", said(problem)))
        }
        Class::Refused(problem) if problem.status() == REFUSED => Answer::Refused(refusal(problem)),
        Class::Transport(_) => Answer::Unsure,
        Class::Refused(_) if failure.retry().is_some() => Answer::Unsure,
        Class::Refused(_)
        | Class::Unauthenticated
        | Class::NotTheShape { .. }
        | Class::Withheld(_) => Answer::Failed(failure.to_string()),
        // A class a later client adds fails the test, which does not know it.
        _ => panic!(
            "the client failed with a class this driver does not know: {:?}",
            failure.class()
        ),
    }
}

/// What a problem says: its title, and its details where it carries any.
fn said(problem: &Problem) -> String {
    let details = problem.refusal().details();
    if details.is_empty() {
        problem.refusal().message().to_owned()
    } else {
        format!(
            "{} {}",
            problem.refusal().message(),
            Value::Object(details.clone())
        )
    }
}

/// The kit's refusal of a plane's `problem`: its reason, and the rule that refused.
fn refusal(problem: &Problem) -> Refusal {
    let reason = serde_json::to_value(problem.refusal().reason()).unwrap_or_default();
    Refusal {
        code: reason
            .as_str()
            .map_or_else(|| reason.to_string(), str::to_owned),
        rule: problem.rule().map(|rule| rule.as_str().to_owned()),
    }
}

/// An answer that was not done, as one of another type.
pub(super) fn unanswered<T: core::fmt::Debug, U>(answer: Answer<T>) -> Answer<U> {
    match answer {
        Answer::Done(done) => Answer::Failed(format!("{done:?} was done")),
        Answer::Refused(refusal) => Answer::Refused(refusal),
        Answer::Unsure => Answer::Unsure,
        Answer::Failed(what) => Answer::Failed(what),
        Answer::NotBuilt(what) => Answer::NotBuilt(what),
    }
}

/// Returns what `done` makes of what a call gave, where it was done; else the call's answer, as one
/// of another type.
pub(super) fn then<T: core::fmt::Debug, U>(
    answer: Answer<T>,
    done: impl FnOnce(T) -> Answer<U>,
) -> Answer<U> {
    match answer {
        Answer::Done(value) => done(value),
        other @ (Answer::Refused(_) | Answer::Unsure | Answer::Failed(_) | Answer::NotBuilt(_)) => {
            unanswered(other)
        }
    }
}

/// What the driver answers for a call before it opened a space.
pub(super) fn unopened<T>() -> Answer<T> {
    Answer::Failed("the driver has opened no space".to_owned())
}

/// An act whose call was left unsure is sent again through the client's retry of it, byte for
/// byte, and never made anew.
///
/// Scenario: through a running munus, `ana` and `bo` register; `ana`'s send to `bo`, open for an
/// hour, meets a fault that loses its answer after it landed. The held clock moves a minute on,
/// so a send made anew would name a deadline a minute later, and `ana` sends again under the same
/// id; `bo`'s seat is read.
///
/// Expected behavior:
/// - the first send is unsure;
/// - the send again is done, naming a task, since the server answers the retry as the act it
///   recorded;
/// - one task waits at `bo`.
#[test]
fn an_act_left_unsure_is_sent_again_byte_for_byte_and_never_made_anew() {
    use kit::Driver as _;

    let mut driver = Http::default();
    let (ana, bo) = (kit::Agent::named("ana"), kit::Agent::named("bo"));
    kit::journey::opened(&mut driver, &ana, &bo).unwrap();
    let said = kit::Said {
        to: bo.clone(),
        text: "status?".to_owned(),
        within: 3_600,
        id: "ana-1".to_owned(),
    };

    assert_eq!(driver.arm(kit::Fault::LoseTheNextAnswer), Answer::Done(()));
    let first = driver.send(&ana, &said);
    assert_eq!(driver.advance(60), Answer::Done(()));
    let again = driver.send(&ana, &said);

    assert_eq!(first, Answer::Unsure);
    assert!(matches!(again, Answer::Done(_)), "{again:?}");
    assert_eq!(driver.waiting(&bo), Answer::Done(1));
}

/// Another act sent under the id of an act still unsure goes as an act of its own, never as the
/// retry of the first.
///
/// Scenario: through a running munus, `ana` and `bo` register; `ana`'s send to `bo` meets a fault
/// that loses its answer after it landed, so the send is still unsure. `ana` then sends `bo` other
/// text under the same id; `bo`'s seat is read.
///
/// Expected behavior:
/// - the first send is unsure;
/// - the other send is refused `id_conflict`, naming no rule: it was sent as itself, and the
///   server holds another act under the id;
/// - one task waits at `bo`, the first send's.
#[test]
fn another_act_under_the_id_of_an_unsure_act_goes_as_itself_never_as_the_first_s_retry() {
    use kit::Driver as _;

    let mut driver = Http::default();
    let (ana, bo) = (kit::Agent::named("ana"), kit::Agent::named("bo"));
    kit::journey::opened(&mut driver, &ana, &bo).unwrap();
    let said = kit::Said {
        to: bo.clone(),
        text: "status?".to_owned(),
        within: 3_600,
        id: "ana-1".to_owned(),
    };
    let other = kit::Said {
        text: "and now?".to_owned(),
        ..said.clone()
    };

    assert_eq!(driver.arm(kit::Fault::LoseTheNextAnswer), Answer::Done(()));
    let first = driver.send(&ana, &said);
    let sent = driver.send(&ana, &other);

    assert_eq!(first, Answer::Unsure);
    let conflict = Refusal {
        code: "id_conflict".to_owned(),
        rule: None,
    };
    assert_eq!(sent, Answer::Refused(conflict));
    assert_eq!(driver.waiting(&bo), Answer::Done(1));
}

/// A cursor answers the position munus holds at the seat: the position of the task it was shown
/// through, or the one already held where that is further on.
///
/// Scenario: through a running munus, `ana` tells `bo` three things, and `bo`'s runtime takes the
/// three and pulls them into the turn `work`. It reports the cursor shown through the first, then
/// through the third, then through the first again.
///
/// Expected behavior:
/// - the pull shows the three, in the order told;
/// - each cursor is done;
/// - the first answers the position `1`, the first task's on `bo`'s head; the second `3`, the
///   third task's; and the third `3` again, since a cursor behind the position held leaves it.
#[test]
fn a_cursor_answers_the_position_held_and_never_moves_it_back() {
    use kit::Driver as _;

    let mut driver = Http::default();
    let (ana, bo, first) = kit::journey::sent(&mut driver, "one", 3_600).unwrap();
    let mut tasks = vec![first];
    for (text, id) in [("two", "ana-2"), ("three", "ana-3")] {
        let said = kit::Said {
            to: bo.clone(),
            text: text.to_owned(),
            within: 3_600,
            id: id.to_owned(),
        };
        let Answer::Done(kit::Sent { task }) = driver.send(&ana, &said) else {
            panic!("a send was not done");
        };
        tasks.push(task);
    }
    for task in &tasks {
        assert_eq!(driver.take(&bo, task), Answer::Done(()));
    }
    let pulled = driver.pull(&bo, "work", &tasks);
    let before = driver.unread().len();

    let cursors = [&tasks[0], &tasks[2], &tasks[0]].map(|task| driver.cursor(&bo, task));

    let Answer::Done(shown) = pulled else {
        panic!("the pull answered {pulled:?}");
    };
    let shown: Vec<kit::Task> = shown.into_iter().map(|shown| shown.task).collect();
    assert_eq!(shown, tasks);
    assert_eq!(
        cursors,
        [Answer::Done(()), Answer::Done(()), Answer::Done(())]
    );
    let kept: Vec<Unread> = driver.unread()[before..].to_vec();
    assert_eq!(kept, [1, 3, 3].map(|position| Unread::Kept(Some(position))));
}
