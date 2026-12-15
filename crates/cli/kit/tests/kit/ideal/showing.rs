// SPDX-License-Identifier: Apache-2.0
//! The showing in the driver in memory: a take moves custody, which stays with the agent when a
//! new session of it starts; a pull fetches held tasks into an open turn of its session, each
//! once, and shows what the turn fetched, in the order of the head, with what was said, but sets
//! aside, in place of fetching it, a task that three turns in a row fetched, in the order of the
//! pulls, and that ended unfinished, their sessions ended before them or their hour run out,
//! telling its sender and the owner, as a twelfth release sets one aside; a cursor passes a held
//! task and every task before it at its address, whichever session reported it; an attend ends
//! its session's turn and completes each task the turn fetched that a cursor passed and no answer
//! took on; an answer completes its task, and one made again under its id is the one act, as a
//! remark on it is, the recipient's question waiting until the sender's next. Each
//! answer is read from what it holds, but where a flaw says otherwise; a fault armed falls on a
//! pull's keep or an answer's write.

use munus_kit::{
    Address, Agent, Answer, Completion, Ending, Fault, Refusal, Remark, Remarks, Shown, Task,
};

use super::{Flaw, Ideal, Kept};

/// A turn of an agent's runtime: whose, which of its sessions opened it, its name, when its first
/// pull opened it, what it fetched, and when its runtime attended it, where it did.
pub struct Turned {
    agent: Agent,
    session: usize,
    name: String,
    opened: u64,
    fetched: Vec<Task>,
    attended: Option<u64>,
}

/// How long a turn stays open from its first pull, in seconds, where no attend ends it: an hour.
const HOUR: u64 = 3_600;

/// How many turns in a row that fetched a task and ended unfinished set it aside: the line of
/// showings.
const SHOWINGS: usize = 3;

/// How many releases set a task aside: the line of releases.
const RELEASES: usize = 12;

/// A refusal with `code`, and no rule.
fn refusal<T>(code: &str) -> Answer<T> {
    Answer::Refused(Refusal {
        code: code.to_owned(),
        rule: None,
    })
}

impl Ideal {
    /// The open task `task` that `agent`'s runtime holds.
    fn held(&mut self, agent: &Agent, task: &Task) -> Option<&mut Kept> {
        self.tasks.iter_mut().find(|kept| {
            kept.task == *task && kept.ending.is_none() && kept.custodian.as_ref() == Some(agent)
        })
    }

    /// Which of `agent`'s sessions is the one at its address: how many have started there.
    fn session(&self, agent: &Agent) -> usize {
        self.agents.iter().filter(|held| *held == agent).count()
    }

    /// Where the turn `name` of `agent`'s session stands among the turns, where it was opened.
    fn turn(&self, agent: &Agent, name: &str) -> Option<usize> {
        let session = self.session(agent);
        self.turns.iter().position(|turn| {
            turn.agent == *agent
                && turn.name == name
                && (turn.session == session || self.flaw == Flaw::TurnsOutliveTheirSession)
        })
    }

    /// Whether a cursor that `agent`'s runtime reported, in any of its sessions, has passed `task`:
    /// shown through it, or through a task sent to the same address after it.
    fn passed(&self, agent: &Agent, task: &Task) -> bool {
        let place = |task: &Task| self.tasks.iter().position(|kept| kept.task == *task);
        (self.cursors.iter()).any(|(by, through)| {
            by == agent && place(task).is_some_and(|at| place(through) >= Some(at))
        })
    }

    /// Whether `turn` has ended: by its attend, or by its hour.
    fn ended(&self, turn: &Turned) -> bool {
        turn.attended.is_some() || self.now >= turn.opened + HOUR
    }

    /// Whether `turn` ended unfinished: not attended, its session ended or its hour run out.
    fn unfinished(&self, turn: &Turned) -> bool {
        turn.attended.is_none()
            && (self.now >= turn.opened + HOUR || turn.session < self.session(&turn.agent))
    }

    /// Whether `task` has met its line of showings: as many turns in a row fetched it and ended
    /// unfinished since the last that fetched it and was attended, in the order of the pulls that
    /// fetched it, but where a flaw counts in the order the turns ended. Never, where the flaw
    /// keeps no line.
    fn at_the_line(&self, task: &Task) -> bool {
        let mut turns: Vec<&Turned> = (self.fetches.iter())
            .filter(|(_, fetched)| fetched == task)
            .map(|(at, _)| &self.turns[*at])
            .collect();
        if self.flaw == Flaw::CountsByWhenTurnsEnded {
            let ends = |turn: &&Turned| (turn.attended).unwrap_or(self.now.min(turn.opened + HOUR));
            turns.sort_by_key(ends);
        }
        let (counted, kept) = (
            self.flaw == Flaw::CountsFinishedTurns,
            self.flaw == Flaw::FinishedTurnKeepsTheCount,
        );
        let showings = turns.into_iter().fold(0, |showings, turn| {
            let finished = turn.attended.is_some();
            if finished && kept {
                showings
            } else if finished && !counted {
                0
            } else if finished || self.unfinished(turn) {
                showings + 1
            } else {
                showings
            }
        });
        showings >= SHOWINGS && self.flaw != Flaw::ShownAFourthTime
    }

    /// Sets `task` aside: takes it back from its custodian, and tells its sender and the owner,
    /// each once, but where a flaw tells another or forgets the task.
    fn set_aside(&mut self, task: &Task) {
        let flaw = self.flaw;
        let Some(kept) = self.tasks.iter_mut().find(|kept| kept.task == *task) else {
            return;
        };
        kept.custodian = None;
        let mut told = vec![Address::Agent(kept.sender.clone()), Address::Owner];
        if flaw == Flaw::SenderNotTold {
            told.retain(|at| *at == Address::Owner);
        }
        if flaw == Flaw::OwnerNotTold {
            told.retain(|at| *at != Address::Owner);
        }
        if flaw == Flaw::AgentToldToo {
            told.push(Address::Agent(kept.to.clone()));
        }
        self.asides
            .extend(told.into_iter().map(|at| (at, task.clone())));
        if flaw == Flaw::ForgetsWhatItSetsAside {
            self.tasks.retain(|kept| kept.task != *task);
        }
    }

    /// How many words that `task` was set aside it served to `at`.
    pub(super) fn told_aside(&self, at: &Address, task: &Task) -> usize {
        let last = (self.tasks.last()).map(|kept| Address::Agent(kept.sender.clone()));
        let at = match (self.flaw, at) {
            (Flaw::OwnerReadAtTheLastSender, Address::Owner) => last.as_ref().unwrap_or(at),
            (Flaw::OwnerReadAtTheLastSender, _) if Some(at) == last.as_ref() => &Address::Owner,
            _ => at,
        };
        let asides = self.asides.iter();
        asides
            .filter(|(to, aside)| (to, aside) == (at, task))
            .count()
    }

    /// Takes the open task `task`, addressed to `agent`, into its runtime's custody.
    pub(super) fn take_task(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        let flaw = self.flaw;
        let Some(kept) = (self.tasks.iter_mut())
            .find(|kept| kept.task == *task && kept.to == *agent && kept.ending.is_none())
        else {
            return refusal("not_owed");
        };
        kept.custodian = Some(agent.clone());
        if flaw == Flaw::TakenIsDone {
            kept.ending = Some(Ending::Completed(Completion::Attention));
        }
        Answer::Done(())
    }

    /// Pulls `tasks` into `agent`'s turn `name`, and answers what the turn has fetched, each task
    /// with what was said; refused where the turn has ended or a task is not held.
    pub(super) fn pull_turn(
        &mut self,
        agent: &Agent,
        name: &str,
        tasks: &[Task],
    ) -> Answer<Vec<Shown>> {
        let answer = self.pulled(agent, name, tasks);
        if self.flaw == Flaw::PullFromMemory {
            return Answer::Done(self.showing(tasks));
        }
        answer
    }

    /// Each of `tasks`, with what was said.
    fn showing(&mut self, tasks: &[Task]) -> Vec<Shown> {
        let shown = (tasks.iter())
            .map(|task| Shown {
                task: task.clone(),
                text: (self.tasks.iter())
                    .find(|kept| kept.task == *task)
                    .filter(|_| self.flaw != Flaw::SaysItOnce || !self.said.contains(task))
                    .map(|kept| kept.text.clone()),
            })
            .collect();
        self.said.extend_from_slice(tasks);
        shown
    }

    /// The pull, as it is kept.
    fn pulled(&mut self, agent: &Agent, name: &str, tasks: &[Task]) -> Answer<Vec<Shown>> {
        let turn = self.turn(agent, name);
        if turn.is_some_and(|at| self.ended(&self.turns[at])) {
            return refusal("turn_ended");
        }
        if !tasks.iter().all(|task| self.held(agent, task).is_some()) {
            return refusal("not_held");
        }
        let line = tasks.iter().any(|task| self.at_the_line(task));
        if line && self.flaw == Flaw::PullStopsWholeAtTheLine {
            return Answer::NotBuilt("a pull of a task at its line of showings".to_owned());
        }
        let all = tasks.iter().all(|task| self.at_the_line(task));
        if all && self.flaw == Flaw::RefusesAPullAllAtTheLine {
            return refusal("not_held");
        }
        let armed = self.armed.take();
        if armed == Some(Fault::FailTheNextCommit) {
            return Answer::Unsure;
        }
        let (session, now) = (self.session(agent), self.now);
        let at = turn.unwrap_or_else(|| {
            self.turns.push(Turned {
                agent: agent.clone(),
                session,
                name: name.to_owned(),
                opened: now,
                fetched: Vec::new(),
                attended: None,
            });
            self.turns.len() - 1
        });
        let fetch = if self.flaw == Flaw::PullFetchesTheFirstAlone {
            tasks.get(..1).unwrap_or(tasks)
        } else {
            tasks
        };
        let mut set_aside = 0;
        for task in fetch {
            let before = self.turns[at].fetched.contains(task);
            let one = self.flaw == Flaw::SetsAsideOneAPull && set_aside > 0;
            if !before && self.at_the_line(task) && !one {
                self.set_aside(task);
                set_aside += 1;
                continue;
            }
            if !before {
                self.fetches.push((at, task.clone()));
            }
            if !before || self.flaw == Flaw::PullCountedTwice {
                self.turns[at].fetched.push(task.clone());
            }
            if self.flaw == Flaw::ShownIsDone
                && let Some(kept) = self.held(agent, task)
            {
                kept.ending = Some(Ending::Completed(Completion::Attention));
            }
        }
        if armed == Some(Fault::LoseTheNextAnswer) {
            return Answer::Unsure;
        }
        let mut shows = self.turns[at].fetched.clone();
        shows.sort_by_key(|task| self.tasks.iter().position(|kept| kept.task == *task));
        if self.flaw == Flaw::PullLeavesOutWhatACursorPassed {
            shows.retain(|task| !self.passed(agent, task));
        }
        Answer::Done(self.showing(&shows))
    }

    /// Keeps a cursor of `agent`'s runtime shown through `task`, where it holds it; keeps nothing
    /// otherwise.
    pub(super) fn cursor_at(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        if self.flaw != Flaw::CursorKeepsNothing && self.held(agent, task).is_some() {
            self.cursors.push((agent.clone(), task.clone()));
        }
        if self.flaw == Flaw::CursorIsDone
            && let Some(kept) = self.held(agent, task)
        {
            kept.ending = Some(Ending::Completed(Completion::Attention));
        }
        Answer::Done(())
    }

    /// Ends `agent`'s open turn `name`, completing by attention each task it fetched that a cursor
    /// passed and no answer took on.
    pub(super) fn attend_turn(&mut self, agent: &Agent, name: &str) -> Answer<()> {
        let Some(at) = self
            .turn(agent, name)
            .filter(|at| !self.ended(&self.turns[*at]))
        else {
            return refusal("no_such_turn");
        };
        self.turns[at].attended = Some(self.now);
        let ends = if self.flaw == Flaw::AttendEndsWhatACursorPassed {
            self.tasks.iter().map(|kept| kept.task.clone()).collect()
        } else {
            self.turns[at].fetched.clone()
        };
        for task in ends {
            let shown = self.passed(agent, &task) || self.flaw == Flaw::AttendWithoutCursor;
            if let Some(kept) = self.held(agent, &task)
                && shown
                && kept.answers.is_empty()
            {
                kept.ending = Some(Ending::Completed(Completion::Attention));
            }
        }
        Answer::Done(())
    }

    /// Gives `task` back from `agent`'s runtime to its address, a release, and sets it aside where
    /// its releases meet their line; refused where the runtime does not hold it.
    pub(super) fn release_task(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        let early = usize::from(self.flaw == Flaw::ReleasesOneEarly);
        let Some(kept) = self.held(agent, task) else {
            return refusal("not_held");
        };
        kept.custodian = None;
        kept.releases += 1;
        if kept.releases + early >= RELEASES {
            self.set_aside(task);
        }
        Answer::Done(())
    }

    /// Says `remark` on `task` as `from`, one of its two parties: once for its id, and, from the
    /// recipient, as a question where it waits for a reply, which the sender's next remark ends.
    pub(super) fn say_on(&mut self, from: &Agent, task: &Task, remark: &Remark) -> Answer<()> {
        let anew = self.flaw == Flaw::RetriesAsNew;
        let unasked = self.flaw == Flaw::TakesNoQuestion;
        let Some(kept) = (self.tasks.iter_mut())
            .find(|kept| kept.task == *task && (kept.to == *from || kept.sender == *from))
        else {
            return refusal("no_such_fact");
        };
        let made = |(by, id, _): &(Agent, String, String)| by == from && *id == remark.id;
        if !anew && kept.remarks.iter().any(made) {
            return Answer::Done(());
        }
        let armed = self.armed.take();
        if armed == Some(Fault::FailTheNextCommit) {
            return Answer::Unsure;
        }
        kept.asks = kept.to == *from && remark.within.is_some() && !unasked;
        (kept.remarks).push((from.clone(), remark.id.clone(), remark.text.clone()));
        if armed.is_some() {
            Answer::Unsure
        } else {
            Answer::Done(())
        }
    }

    /// Reads what was said on `task` since it was sent.
    pub(super) fn remarks_on(&self, task: &Task) -> Answer<Remarks> {
        let Some(kept) = self.tasks.iter().find(|kept| kept.task == *task) else {
            return refusal("no_such_fact");
        };
        Answer::Done(Remarks {
            waits: kept.asks,
            said: (kept.remarks.iter())
                .map(|(_, _, text)| text.clone())
                .collect(),
        })
    }

    /// Answers `task` as `agent`, saying `text`, under `id`: the one act where that id answered it
    /// before; else the answer completes the open task, refused where it has ended.
    pub(super) fn answer_task(
        &mut self,
        agent: &Agent,
        task: &Task,
        (id, text): (&str, &str),
    ) -> Answer<()> {
        let retried = self.flaw != Flaw::RefusesAnAnswerMadeAgain;
        let over = self.flaw == Flaw::AnswersOverTheFault;
        let Some(kept) =
            (self.tasks.iter_mut()).find(|kept| kept.task == *task && kept.to == *agent)
        else {
            return refusal("not_owed");
        };
        if retried && kept.answers.iter().any(|made| made == id) {
            return Answer::Done(());
        }
        if kept.ending.is_some() {
            return refusal("task_ended");
        }
        match self.armed.take().filter(|_| !over) {
            Some(Fault::FailTheNextCommit) => Answer::Unsure,
            armed @ (Some(Fault::LoseTheNextAnswer) | None) => {
                kept.answers.push(id.to_owned());
                kept.said = Some(text.to_owned());
                kept.ending = Some(Ending::Completed(Completion::Answer));
                if armed.is_some() {
                    Answer::Unsure
                } else {
                    Answer::Done(())
                }
            }
        }
    }
}
