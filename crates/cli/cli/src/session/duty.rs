// SPDX-License-Identifier: Apache-2.0
//! The runtime's duty before an attend, kept in the session's file between its calls, as the
//! wire's words at a pull's `tasks` say it: before it attends a turn in which a pull went
//! unanswered, or in which it took again a task a pull of the turn named, it pulls again in that
//! turn, naming each such task it still holds, a take whose answer was lost counting as held, and
//! no other. A pull owes what it names until an answer meets the duty for each task it named;
//! what the session holds is what its turn's pulls name ([`Session::named`]), so a task an
//! answered pull leaves out, one refused `not_held` alone, and one answered, refused or released
//! is owed no more. The duty is met where nothing owed is still held, or once the turn has ended.

use wire::{AgentSeat, Pull, Reason, Refusal, Signal, Signalled, Text};

use super::Stopped;
use super::act::{Credential, called, calling, joined};
use super::file::{Change, Session, Sessions};
use crate::{Error, World};

impl Session {
    /// Keeps that a pull of `tasks` into the open turn is about to be sent: until an answer, it
    /// owes each.
    pub fn pulling(&mut self, tasks: &[String]) {
        joined(&mut self.pulled, tasks);
        joined(&mut self.owed, tasks);
    }

    /// Keeps that a pull of `tasks` was answered, or refused `not_held` for the one it named: the
    /// duty is met for each.
    pub fn answered_pull(&mut self, tasks: &[String]) {
        self.owed.retain(|task| !tasks.contains(task));
    }

    /// Keeps that the session took `task`, or may have, its answer lost: it holds it again, and
    /// owes a pull of it where a pull of the open turn named it.
    pub fn took(&mut self, task: &str) {
        let task = [task.to_owned()];
        if self.pulled.contains(&task[0]) {
            joined(&mut self.owed, &task);
        }
        joined(&mut self.taken, &task);
        joined(&mut self.named, &task);
    }

    /// Keeps that the session ended `task` or gave it back, by its own answer, refusal or release: it
    /// holds it no more, owes no pull of it, and the open turn's attend reports nothing of it. Taken
    /// again, it is printed again before the turn is attended.
    pub fn gave_up(&mut self, task: &str) {
        self.named.retain(|one| one != task);
        self.shown.retain(|one| one != task);
        self.owed.retain(|one| one != task);
    }

    /// Returns the tasks the session owes a pull in the open turn before it attends it: each it
    /// still holds of those owed, in the order first named.
    #[must_use]
    pub fn owed(&self) -> Vec<String> {
        (self.owed.iter())
            .filter(|task| self.named.contains(task))
            .cloned()
            .collect()
    }

    /// Closes the open turn that its attend ended: of what it held, only the tasks the attend
    /// ended, `ended`, are held no more; every other stays named, for the next turn's pull
    /// ([`Session::ended`]).
    pub fn attended(&mut self, ended: &[String]) {
        self.named.retain(|task| !ended.contains(task));
        self.ended();
    }

    /// Keeps that a leaf printed `printed` to the agent: what the turn's attend may end through
    /// the cursor, and nothing else.
    pub fn printed(&mut self, printed: &[String]) {
        joined(&mut self.shown, printed);
    }

    /// Keeps that the pull leaf printed a pull's answer, which lists `listed`, where its line
    /// named the task `asked` or none: of those, each the session holds, the one the line named,
    /// and each that a pull of the turn named, that is still owed and that the session never took,
    /// counts as printed. The plane lists each task the turn fetched that its seat holds still, so
    /// one the session answered, refused or gave back may be listed where another has taken it
    /// since at that seat: it is not this turn's to end.
    ///
    /// A task still owed and not held is one a door took for the session, or one the session gave
    /// up and then asked for by name; that the session took it once tells the second. The file
    /// cannot tell two others: a task a door took that the session gave up and then asked for by
    /// name is counted, though another may hold it; and one the session took and gave up, that a
    /// door then took for it, is not, and stays held.
    pub fn pulled_to_print(&mut self, listed: &[String], asked: Option<&str>) {
        let printed: Vec<String> = (listed.iter())
            .filter(|task| {
                self.named.contains(task)
                    || (self.owed.contains(task) && !self.taken.contains(task))
                    || asked == Some(task.as_str())
            })
            .cloned()
            .collect();
        self.printed(&printed);
    }

    /// Closes the open turn, which the plane says has ended: nothing is open, shown, pulled or
    /// owed after it, and the tasks it held stay held, for the next turn's pull.
    pub fn ended(&mut self) {
        self.open = None;
        self.shown.clear();
        self.pulled.clear();
        self.owed.clear();
    }
}

/// Pulls `tasks` into the turn `turn` through `session`, and keeps what came of it in the file: a
/// task it named and the answer leaves out, or that is refused `not_held` alone, is no longer
/// named or owed. It shows nothing: a task counts as shown once a leaf prints it
/// ([`Session::printed`]).
pub(super) fn pull(
    world: &World,
    sessions: &Sessions,
    session: &Session,
    credential: &Credential,
    turn: &str,
    tasks: &[String],
) -> Result<Signalled, Stopped> {
    let pull = Pull::new(
        AgentSeat::new(Text::new(&session.seat)?),
        Text::new(turn)?,
        (tasks.iter().map(|task| Text::new(task))).collect::<Result<_, _>>()?,
    );
    sessions.amend(&session.key, world.random(), |kept| kept.pulling(tasks))?;
    let came = called(
        &session.server,
        calling(world, session, credential, |call| {
            world.plane().signal(call, &Signal::Pull(pull.clone()))
        })?,
    );
    let shown: Vec<String> = match &came {
        Ok(signalled @ Signalled::Pull(_)) => listed(signalled),
        Err(Stopped::Refused(refusal)) if is(refusal, Reason::NotHeld) && tasks.len() == 1 => {
            Vec::new()
        }
        Ok(_) => return Err(Stopped::Fault(Error::Plane)),
        Err(_) => return came,
    };
    sessions.change(&session.key, world.random(), |found| {
        let Some(mut kept) = found else {
            return Ok((Change::Keep, ()));
        };
        kept.named
            .retain(|task| !tasks.contains(task) || shown.contains(task));
        kept.answered_pull(tasks);
        Ok((Change::Write(Box::new(kept)), ()))
    })?;
    came
}

/// Returns the ids of the tasks a pull's answer lists.
pub(super) fn listed(signalled: &Signalled) -> Vec<String> {
    match signalled {
        Signalled::Pull(kept) => (kept.shown.iter())
            .map(|shown| shown.task.as_str().to_owned())
            .collect(),
        Signalled::Cursor(_) | Signalled::Unknown(..) | _ => Vec::new(),
    }
}

/// Returns whether `refusal` is for `reason`.
pub(super) fn is(refusal: &Refusal, reason: Reason) -> bool {
    *refusal.reason() == wire::Open::Known(reason)
}

#[cfg(test)]
mod tests {
    use super::Session;

    /// A call of a session's, in its open turn, for the table of what it owes.
    enum Step {
        /// A pull of the tasks named, and what it came to.
        Pulled(&'static [&'static str], Came),
        /// A take of the task named, done or unsure.
        Took(&'static str),
        /// An answer of the task named, done.
        Answered(&'static str),
    }

    /// What a pull came to.
    enum Came {
        /// Answered, listing these.
        Listed(&'static [&'static str]),
        /// Its answer lost.
        Unanswered,
        /// Refused, the turn ended.
        TurnEnded,
        /// Refused, a task not held.
        NotHeld,
        /// Refused otherwise, or failed.
        Other,
    }

    /// Returns a session that holds `t1` and `t2` and has pulled nothing, its turn open, as its
    /// file would hold it.
    fn holding() -> Session {
        let file = serde_json::json!({
            "format": 1, "key": "bo", "server": "http://127.0.0.1:7117", "space": "dev",
            "data": "data", "principal": "bo", "seat": "agent/bo", "hold": "hold-1",
            "turn": {
                "nonce": "0123456789abcdef", "count": 1, "open": "0123456789abcdef-1",
                "named": ["t1", "t2"]
            },
            "unsure": []
        });
        Session::read(&file).expect("a session's file")
    }

    /// Applies `step` to `session` as the pull leaf, a take and an answer keep them.
    fn apply(session: &mut Session, step: Step) {
        let names = |names: &[&str]| -> Vec<String> {
            names.iter().map(|name| (*name).to_owned()).collect()
        };
        match step {
            Step::Pulled(tasks, came) => {
                let tasks = names(tasks);
                session.pulling(&tasks);
                match came {
                    Came::Listed(listed) => {
                        let listed = names(listed);
                        session
                            .named
                            .retain(|task| !tasks.contains(task) || listed.contains(task));
                        session.answered_pull(&tasks);
                    }
                    Came::TurnEnded => session.owed.clear(),
                    Came::NotHeld => {
                        if let [task] = tasks.as_slice() {
                            session.named.retain(|named| named != task);
                            session.answered_pull(&tasks);
                        }
                    }
                    Came::Unanswered | Came::Other => {}
                }
            }
            Step::Took(task) => session.took(task),
            Step::Answered(task) => session.gave_up(task),
        }
    }

    /// The cases of the table of what a session owes: each a few calls, and the tasks owed after.
    fn owing() -> Vec<(Vec<Step>, &'static [&'static str])> {
        let both: &'static [&'static str] = &["t1", "t2"];
        let first: &'static [&'static str] = &["t1"];
        let after = |then: Step, due: &'static [&'static str]| {
            (vec![Step::Pulled(both, Came::Unanswered), then], due)
        };
        vec![
            (vec![Step::Pulled(both, Came::Unanswered)], both),
            after(Step::Pulled(both, Came::Unanswered), both),
            after(Step::Pulled(both, Came::Listed(&[])), &[]),
            after(Step::Pulled(both, Came::TurnEnded), &[]),
            after(Step::Pulled(both, Came::NotHeld), both),
            after(Step::Pulled(both, Came::Other), both),
            after(Step::Pulled(first, Came::NotHeld), &["t2"]),
            after(Step::Pulled(first, Came::Listed(first)), &["t2"]),
            after(Step::Pulled(both, Came::Listed(first)), &[]),
            after(Step::Answered("t1"), &["t2"]),
            (
                vec![Step::Pulled(first, Came::Listed(&[])), Step::Took("t1")],
                first,
            ),
            (
                vec![Step::Pulled(first, Came::NotHeld), Step::Took("t1")],
                first,
            ),
            (vec![Step::Pulled(both, Came::Listed(&[]))], &[]),
            (
                vec![
                    Step::Pulled(first, Came::Listed(first)),
                    Step::Pulled(first, Came::Unanswered),
                ],
                first,
            ),
        ]
    }

    /// What a session owes a pull before it attends its turn follows what its pulls, takes and
    /// answers in that turn came to, kept in its file as the kit's runtime keeps it in memory.
    ///
    /// Scenario: a session that holds `t1` and `t2` and has pulled nothing in its open turn. Each
    /// case is a few of its calls and what each came to: a pull of both unanswered, alone or made
    /// again and unanswered, answered listing neither, refused `turn_ended`, refused `not_held` or
    /// failed; after it, a pull of `t1` alone refused `not_held`, or answered listing `t1`, and a
    /// pull of both answered listing `t1` alone; `t1` answered after the unanswered pull; `t1`
    /// taken again after a pull named it, answered or refused; a pull answered with no pull
    /// unanswered before it; and a pull of `t1` answered listing it, then one of `t1` unanswered.
    ///
    /// Expected behavior:
    /// - an unanswered pull owes `t1` and `t2`, in that order, once, however often it is made;
    /// - a pull of both answered after it, whatever it lists, or one refused `turn_ended`, owes
    ///   nothing; one of both refused `not_held`, or failed, owes both still;
    /// - `t1` refused `not_held` alone, answered, or pulled alone and listed, leaves `t2` alone
    ///   owed: an answered pull meets the duty only for what it named;
    /// - `t1` taken again after a pull of the turn named it is owed, whatever that pull came to;
    /// - an answered pull with none unanswered owes nothing;
    /// - a task an answered pull named and listed is still held, so a pull of it unanswered after
    ///   owes it.
    #[test]
    fn what_a_session_owes_before_it_attends_follows_what_its_pulls_takes_and_answers_came_to() {
        for (number, (steps, due)) in owing().into_iter().enumerate() {
            let mut session = holding();

            for step in steps {
                apply(&mut session, step);
            }

            let due: Vec<String> = due.iter().map(|task| (*task).to_owned()).collect();
            assert_eq!(session.owed(), due, "case {number}");
        }
    }
}
