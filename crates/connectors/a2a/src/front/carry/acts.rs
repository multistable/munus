// SPDX-License-Identifier: Apache-2.0
//! The carry's acts at munus. Each has an id of its own, made from the task and what it says, so
//! that one made again, after no answer or after a restart, is the same act. One munus fails at is
//! made again until munus answers it. One it refuses since the task is not held here is read
//! against the task as it stands: munus has its end, which ends the carry; or the task waits at
//! munus again, released there or its hold ended, and is taken again and gone on with. And one it
//! refuses for good is dropped: the task ends without the word, and is never released, so that the
//! agent is not asked for the work again.

use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{Value, json};
use wire::{ActName, MessageSeen, Open, Position, Refusal, Seen, TaskSeen, Text, Thing, Waited};

use super::super::munus::{Away, HELD, Missed, Says, says, task_pair};
use super::super::take::{Took, took};
use super::super::{Fronted, said};
use super::becomes::{End, untaken};
use super::{Carry, LONGEST, Stop};

/// What munus did with an act it answered: it took it, or refused it as it stands.
type Done<T> = Result<T, Box<Refusal>>;

/// Makes `call` to munus until munus answers it, waiting what it asks between: a held call cut at a
/// drain or at its credential's end is made again, as is one munus failed at, never a failure.
pub(super) async fn again<T, F: Future<Output = Result<T, Missed>>>(
    front: &Fronted,
    call: impl Fn() -> F,
) -> Result<Done<T>, Stop> {
    let mut tries = 0_u32;
    loop {
        let (pause, why) = match call().await {
            Ok(answer) => {
                front.back();
                return Ok(Ok(answer));
            }
            Err(Missed::Refused(refusal)) => {
                front.back();
                return Ok(Err(refusal));
            }
            Err(Missed::Ended(refusal)) => {
                front.end(refusal);
                return Err(Stop::FrontEnds);
            }
            Err(Missed::Later(pause, why)) => (pause, why),
            Err(Missed::Unmade(why)) => {
                front.fault(&why);
                (Duration::ZERO, Away::Unreached)
            }
        };
        tries = tries.saturating_add(1);
        (front.away(pause, tries, why).await).map_err(|_| Stop::FrontEnds)?;
    }
}

impl Carry<'_> {
    /// Makes `call` on the task at munus, as [`again`]; refused since the task is not held here, it
    /// takes the task again and makes the call once more, the same. Whether it waits for a holder its
    /// take says: a task with a question open reads so whether or not it waits.
    async fn munus<T, F: Future<Output = Result<T, Missed>>>(
        &self,
        call: impl Fn() -> F,
    ) -> Result<Done<T>, Stop> {
        let mut taken = false;
        loop {
            match again(self.front, &call).await? {
                Err(refusal) if says(&refusal) == Says::NotHeld => {
                    self.seen().await?;
                    if taken {
                        return Err(Stop::Lost);
                    }
                    self.take().await?;
                    taken = true;
                }
                answered => return Ok(answered),
            }
        }
    }

    /// Returns the task as munus has it.
    ///
    /// # Errors
    ///
    /// [`Stop::Closed`] where it has ended; [`Stop::Lost`] where it waits for nobody here: set
    /// aside, at a cap, or not the front's to read.
    async fn seen(&self) -> Result<TaskSeen, Stop> {
        let front = self.front;
        let of = Text::new(self.task).map_err(|_| Stop::Lost)?;
        let read = again(front, || front.munus.read(Thing::Task(of.clone()))).await?;
        let Ok(Some(Seen::Task(seen))) = read else {
            return Err(Stop::Lost);
        };
        if seen.ending.is_some() {
            return Err(Stop::Closed);
        }
        match seen.position {
            Open::Known(Position::Closed) => Err(Stop::Closed),
            Open::Known(Position::SetAside | Position::Gated) => Err(Stop::Lost),
            Open::Known(_) | Open::Unknown(_) => Ok(seen),
        }
    }

    /// Returns the task as munus has it, held here: taken again where it waits for a holder.
    ///
    /// # Errors
    ///
    /// As [`Carry::seen`], and [`Stop::Lost`] where it waits still.
    pub(super) async fn held(&self) -> Result<TaskSeen, Stop> {
        let seen = self.seen().await?;
        if seen.position != Open::Known(Position::Waiting) {
            return Ok(seen);
        }
        self.take().await?;
        let seen = self.seen().await?;
        if seen.position == Open::Known(Position::Waiting) {
            return Err(Stop::Lost);
        }
        Ok(seen)
    }

    /// Takes the task at the seat again. One the seat's own wait took meanwhile is refused here, and
    /// held all the same; one another holds is refused too, as the next act on it says.
    async fn take(&self) -> Result<(), Stop> {
        match took(self.front, self.task).await {
            Took::Taken | Took::NotOurs => Ok(()),
            Took::Unknown => Err(Stop::FrontEnds),
        }
    }

    /// Pulls the task in a turn of its own, so that each task held at the agent is shown and ended
    /// apart and each message on it names its turn, and returns the message the pull shows. The
    /// turn is new at each pull: one that has ended takes no other.
    pub(super) async fn pulled(&mut self) -> Result<Done<Option<MessageSeen>>, Stop> {
        self.sent.turn = self.front.decided(self.task, "turn");
        let (front, turn) = (self.front, &self.sent.turn);
        self.munus(|| front.munus.pulled(turn, self.task)).await
    }

    /// Makes the act `name` on the task, under `id`.
    async fn act(
        &self,
        (name, id): (ActName, &str),
        declared: &[Value],
        content: Option<&Value>,
    ) -> Result<Done<()>, Stop> {
        let front = self.front;
        let made = self
            .munus(|| (front.munus).act((name, id), declared.to_vec(), content.cloned()))
            .await?;
        Ok(made.map(|_| ()))
    }

    /// Returns the task as munus has it, held here as [`Carry::held`] has it, and taken on: the
    /// agent has it, so it is reported where the seat has not taken it on yet. One released and
    /// taken again between its report and the read after it reads taken once more, and is reported
    /// again: no wait is held on a task that only the front's own report would change.
    pub(super) async fn taken_on(&self) -> Result<TaskSeen, Stop> {
        loop {
            let seen = self.held().await?;
            let taken = seen.position == Open::Known(Position::Taken);
            if !taken || self.unreported.load(Ordering::SeqCst) {
                return Ok(seen);
            }
            self.report().await?;
        }
    }

    /// Reports the task. A report munus refuses is not made again: the task goes on without it.
    async fn report(&self) -> Result<(), Stop> {
        if self.unreported.load(Ordering::SeqCst) {
            return Ok(());
        }
        // A task released and taken again is reported anew, so each report is an act of its own.
        let id = self.front.decided(self.task, "report");
        let act = (ActName::Report, id.as_str());
        if let Err(refusal) = self.act(act, &[task_pair(self.task)], None).await? {
            self.front.untaken(self.task, "its report", &refusal);
            self.unreported.store(true, Ordering::SeqCst);
        }
        Ok(())
    }

    /// Says `content` to the sender of the task, `seen`, about it, with `more` declared, under an id
    /// made from the task, `of`, what is said and how many messages were sent on before it: the same
    /// words of the same `of` there are one act. The turn it names is the task's; where that is over,
    /// the task is pulled in another. So an act munus has under that id is these words, said by a
    /// start that had another turn, its state file lost since: they are said, and not again.
    pub(super) async fn say(
        &mut self,
        seen: &TaskSeen,
        (of, content): (&str, &Value),
        more: Option<Value>,
    ) -> Result<Done<()>, Stop> {
        let to = (seen.from.as_ref()).map_or_default(|from| from.as_str().to_owned());
        let what = json!([of, self.sent.relayed.len(), content]).to_string();
        let digest = said::opaque(&self.front.start.space, (self.task, &what));
        let id = format!("front-{}-send-{digest}", self.task);
        let mut turned = false;
        loop {
            let mut declared = vec![json!(to), json!(["about", ["task", self.task]])];
            declared.extend(more.clone());
            declared.push(json!(["turn", self.sent.turn]));
            match self
                .act((ActName::Send, &id), &declared, Some(content))
                .await?
            {
                Err(refusal) if says(&refusal) == Says::NoTurn && !turned => {
                    let _shown = self.pulled().await?;
                    self.keep(None);
                    turned = true;
                }
                Err(refusal) if says(&refusal) == Says::Recorded => return Ok(Ok(())),
                answered => return Ok(answered),
            }
        }
    }

    /// Waits on the task as its holder, for at most `pause`, until it changes past what `seen` has,
    /// and returns the pause after it, as [`grown`] has it. A task in a position this build does not
    /// know is not waited on, since a wait names the position it waits past, and one that named
    /// another would be answered at once: the carry pauses in its place.
    pub(super) async fn waited(&self, seen: &TaskSeen, pause: Duration) -> Result<Duration, Stop> {
        let Open::Known(position) = seen.position else {
            (self.front.paused(pause).await).map_err(|_| Stop::FrontEnds)?;
            return Ok(grown(pause, &Waited::Nothing));
        };
        let joined = seen.joined_messages.len();
        let seconds = u16::try_from(pause.as_secs().max(1)).unwrap_or(HELD);
        let front = self.front;
        let waited = self
            .munus(|| front.munus.changed(self.task, (joined, position), seconds))
            .await?;
        match waited {
            Ok(waited) => Ok(grown(pause, &waited)),
            Err(refusal) => {
                front.untaken(self.task, "its wait", &refusal);
                (front.paused(pause).await).map_err(|_| Stop::FrontEnds)?;
                Ok(grown(pause, &Waited::Nothing))
            }
        }
    }

    /// Makes the task's `end` at munus, and forgets it: the agent's answer, or its refusal with
    /// the last word said before it. An answer munus does not take makes the task refused, with
    /// words that say so; a last word it does not take is dropped.
    ///
    /// # Errors
    ///
    /// [`Stop::Left`] where munus does not take the refusal either: made again it would meet the
    /// same, so the task is left to its deadline.
    pub(super) async fn end(&mut self, end: End) -> Result<(), Stop> {
        let on = [task_pair(self.task)];
        let (reason, word) = match end {
            End::Answers(content) => {
                let id = format!("front-{}-answer", self.task);
                let act = (ActName::Answer, id.as_str());
                match self.act(act, &on, Some(&content)).await? {
                    Ok(()) => {
                        self.forget().await;
                        return Ok(());
                    }
                    Err(refusal) => {
                        self.front
                            .untaken(self.task, "the agent's answer", &refusal);
                        // Refused for good, it is not made again: a later carry makes the refusal.
                        self.unsettled();
                        ("failed", Some(json!(untaken("its answer", &refusal))))
                    }
                }
            }
            End::Refuses(reason, word) => (reason, word),
        };
        if let Some(word) = word {
            let seen = self.held().await?;
            if let Err(refusal) = self.say(&seen, ("word", &word), None).await? {
                self.front.untaken(self.task, "its last word", &refusal);
                // Refused for good, it is not said again: a later carry makes the refusal alone.
                self.unsettled();
            }
        }
        // The reason is in the id, as what an act says is: a refusal of another reason, made after
        // a start that lost the answer to this one, is another act, which munus refuses as the
        // task's custodian no longer, the task ended.
        let id = format!("front-{}-refuse-{reason}", self.task);
        let declared = [json!(["reason", reason]), task_pair(self.task)];
        let act = (ActName::Refuse, id.as_str());
        if let Err(refusal) = self.act(act, &declared, None).await? {
            self.front.untaken(self.task, "its refusal", &refusal);
            return Err(Stop::Left);
        }
        self.forget().await;
        Ok(())
    }

    /// Drops what the agent said as it settled the task at once, where it did, from the state file
    /// too, since munus refused it for good. The task stays there, so that the agent is never sent
    /// it again.
    fn unsettled(&mut self) {
        if self.sent.settled.take().is_some() {
            self.left();
        }
    }

    /// Forgets the task in the state file, and ends its turn at munus, whoever made its end.
    pub(super) async fn forget(&self) {
        let written = self.front.state.change(|state| {
            state.tasks.remove(self.task);
        });
        self.front.kept(self.task, written);
        self.attended().await;
    }

    /// Ends the task's turn at munus, so that the seat holds no turn open for a task the front is
    /// done with, or no longer has. It completes no task the front does not hold.
    pub(super) async fn attended(&self) {
        if self.sent.turn.is_empty() {
            return;
        }
        let front = self.front;
        let id = front.decided(self.task, "attend");
        let turn = [json!(self.sent.turn)];
        let act = (ActName::Attend, id.as_str());
        let _attended = again(front, || front.munus.act(act, turn.to_vec(), None)).await;
    }
}

/// Returns the pause after `pause`, whose wait on the task came to `waited`: the same where munus
/// cut it short, the task changed there, since the agent's task was not left alone for it; twice
/// as long, and [`LONGEST`] at most, where it ran its length, came to nothing, or to an answer
/// this build does not know.
fn grown(pause: Duration, waited: &Waited) -> Duration {
    let cut_short = matches!(
        waited,
        Waited::Changed(_) | Waited::Ended(_) | Waited::Asked(_) | Waited::Waiting(_)
    );
    if cut_short {
        pause
    } else {
        (pause * 2).min(LONGEST)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use wire::Waited;

    use super::grown;

    /// The pause between two reads of the agent's task grows with each wait on munus that ran its
    /// length, and stays where munus cut the wait short.
    ///
    /// Scenario: a pause of a second, whose wait munus answered `changed`, then `not_ended`; and
    /// one of twenty seconds, whose wait answered `not_ended`.
    ///
    /// Expected behavior:
    /// - the second's pause stays a second after `changed`, and is two after `not_ended`;
    /// - the twenty seconds' pause is thirty, the longest, after `not_ended`.
    #[test]
    fn a_pause_munus_cut_short_does_not_grow() {
        let second = Duration::from_secs(1);

        let changed = grown(second, &Waited::Changed(Vec::new()));
        let whole = grown(second, &Waited::NotEnded(Vec::new()));
        let longest = grown(Duration::from_secs(20), &Waited::NotEnded(Vec::new()));

        assert_eq!(changed, second);
        assert_eq!(whole, Duration::from_secs(2));
        assert_eq!(longest, Duration::from_secs(30));
    }
}
