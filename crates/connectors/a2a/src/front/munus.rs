// SPDX-License-Identifier: Apache-2.0
//! The front's calls to munus: each made by a client of the session's seat, got anew for the
//! call, on a thread of its own, since the client blocks. A held call is answered at a drain's
//! start or at its credential's end, and a call refused `busy` says when to come again; neither is
//! a failure here, and the caller waits as it is told.

use std::sync::Arc;
use std::time::Duration;

use cli::front::Fronting;
use client::{Class, Failure};
use serde_json::{Value, json};
use wire::{
    Act, ActName, AgentSeat, Card, MadeAs, Open, Position, Pull, Purpose, Read, Reason, Receipt,
    Seen, Signal, Signalled, Text, Thing, Waited,
};

/// How a call to munus came to nothing.
#[derive(Debug)]
pub(crate) enum Missed {
    /// munus refused it, for this reason, with what munus said: final for the act.
    Refused(Reason, String),
    /// No answer came, or munus asked to be called later: the call may be made again after this
    /// long.
    Later(Duration),
    /// The front could not make the call: its session, in words.
    Unmade(String),
    /// munus did not take the session's credential, or none could be got: what no wait mends,
    /// as munus or the session refused it.
    Ended(Box<wire::Refusal>),
}

/// What munus did with a card the front stated.
#[derive(Debug)]
pub(crate) enum Carded {
    /// It kept it.
    Kept,
    /// It refused it, for good: its refusal, whole.
    Refused(Box<wire::Refusal>),
    /// Nothing answered: it may be stated again.
    Unanswered,
}

/// How long the statement of the card is tried before it comes to nothing, so that whoever starts
/// a front hears within ten seconds that munus does not answer, one that takes a call and never
/// answers it among them.
const STATED_WITHIN: Duration = Duration::from_secs(8);

/// The longest a held wait on munus is: five minutes, munus's own ceiling.
pub(crate) const HELD: u16 = 300;

/// The front's way to munus.
#[derive(Clone)]
pub(crate) struct Munus {
    /// The start, which makes each client.
    start: Arc<Fronting>,
}

impl Munus {
    /// Returns the way to munus that `start` makes clients for.
    pub(crate) const fn new(start: Arc<Fronting>) -> Self {
        Self { start }
    }

    /// Returns the seat attended, as a signal is made as it.
    fn seat(&self) -> Result<AgentSeat, Missed> {
        Text::new(&self.start.seat)
            .map(AgentSeat::new)
            .map_err(|fault| Missed::Unmade(fault.to_string()))
    }

    /// Runs `call` with a client of the seat and its space, on a thread of its own.
    async fn called<T: Send + 'static>(
        &self,
        call: impl FnOnce(&client::Client, &Text) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, Missed> {
        let start = Arc::clone(&self.start);
        let ran = tokio::task::spawn_blocking(move || {
            let (client, space) = start.munus().map_err(Missed::Ended)?;
            call(&client, &space).map_err(|failure| missed(&failure))
        })
        .await;
        ran.map_err(|fault| Missed::Unmade(fault.to_string()))?
    }

    /// Makes the act `name` under the id `id`, stating `declared`, with `content`.
    pub(crate) async fn act(
        &self,
        (name, id): (ActName, &str),
        declared: Vec<Value>,
        content: Option<Value>,
    ) -> Result<Receipt, Missed> {
        let mut act = Act::new(
            Text::new(id).map_err(|fault| Missed::Unmade(fault.to_string()))?,
            name,
            MadeAs::Seat(self.seat()?.seat),
        );
        act.declared = declared;
        act.content = content.map(wire::Content::new);
        self.called(move |client, space| client.act(space, &act))
            .await
    }

    /// Waits on the seat, held until a task waits there for a holder or `HELD` seconds pass, and
    /// returns the tasks that wait.
    pub(crate) async fn waiting(&self) -> Result<Vec<String>, Missed> {
        let seat = self.seat()?.seat;
        let read = Read::new(MadeAs::Seat(seat.clone()), Thing::Seat(seat));
        let waited = self
            .called(move |client, space| client.wait(space, &read, HELD))
            .await?;
        Ok((waited.seen().iter())
            .filter_map(|seen| {
                if let Seen::Seat(seat) = seen {
                    Some(seat.waiting.iter().map(|task| task.as_str().to_owned()))
                } else {
                    None
                }
            })
            .flatten()
            .collect())
    }

    /// Pulls `task` in the turn `turn`, and returns its message as the pull shows it.
    pub(crate) async fn pulled(
        &self,
        turn: &str,
        task: &str,
    ) -> Result<Option<wire::MessageSeen>, Missed> {
        let seat = self.seat()?;
        let named = |text: &str| Text::new(text).map_err(|fault| Missed::Unmade(fault.to_string()));
        let pull = Signal::Pull(Pull::new(seat, named(turn)?, vec![named(task)?]));
        let signalled = self
            .called(move |client, space| client.signal(space, &pull))
            .await?;
        let Signalled::Pull(kept) = signalled else {
            return Ok(None);
        };
        Ok((kept.shown.into_iter())
            .find(|shown| shown.task.as_str() == task)
            .map(|shown| shown.message))
    }

    /// States `purpose` as the card of the registration `hold`, in place of the card before it:
    /// reached as a card that says nothing else, never woken. Returns whether munus kept it; its
    /// refusal, whole, where munus refused it for good; or that nothing answered, at most
    /// [`STATED_WITHIN`] after.
    pub(crate) async fn card(&self, hold: &str, purpose: Purpose) -> Result<Carded, Missed> {
        let hold = Text::new(hold).map_err(|fault| Missed::Unmade(fault.to_string()))?;
        let mut card = Card::new(hold, None);
        card.purpose = purpose;
        let signal = Signal::Card(card);
        self.called(move |client, space| {
            let client = client.clone().deadline(STATED_WITHIN);
            let Err(failure) = client.signal(space, &signal) else {
                return Ok(Carded::Kept);
            };
            match failure.class() {
                // A reason this program doesn't know is a refusal too, never one to wait out:
                // the start would try again for ever, and say nothing.
                Class::Refused(problem)
                    if !matches!(
                        problem.refusal().reason(),
                        Open::Known(Reason::Busy | Reason::Unavailable)
                    ) =>
                {
                    Ok(Carded::Refused(Box::new(problem.refusal().clone())))
                }
                Class::Transport(_) => Ok(Carded::Unanswered),
                Class::Refused(_)
                | Class::Unauthenticated
                | Class::NotTheShape { .. }
                | Class::Withheld(_) => Err(failure),
            }
        })
        .await
    }

    /// Reads `of` as the seat, and returns what is seen.
    pub(crate) async fn read(&self, of: Thing) -> Result<Option<Seen>, Missed> {
        let read = Read::new(MadeAs::Seat(self.seat()?.seat), of);
        let seen = self
            .called(move |client, space| client.read(space, &read))
            .await?;
        Ok(Some(seen))
    }

    /// Waits on `task` as its holder, for `seconds` at most, until it changes past `joined`
    /// messages and `position`, and returns the answer: `changed`, `ended` or `not_ended`. munus
    /// ends the hold at its seconds, so that no wait is left held behind its caller.
    pub(crate) async fn changed(
        &self,
        task: &str,
        (joined, position): (usize, Position),
        seconds: u16,
    ) -> Result<Waited, Missed> {
        let seat = self.seat()?.seat;
        let task = Text::new(task).map_err(|fault| Missed::Unmade(fault.to_string()))?;
        let read = Read::new(MadeAs::Seat(seat), Thing::Task(task));
        self.called(move |client, space| {
            client.wait_changed(space, &read, seconds.min(HELD), (joined, position))
        })
        .await
    }
}

/// Returns the pair `["task", task]`, as an act names its task.
pub(crate) fn task_pair(task: &str) -> Value {
    json!(["task", task])
}

/// Returns how `failure` missed: a refusal with its reason, a held call cut or refused `busy` as
/// a call to make again after what it says, or none in reach, again after a second.
fn missed(failure: &Failure) -> Missed {
    match failure.class() {
        Class::Refused(problem) => match problem.refusal().reason() {
            // The client has waited what each `Retry-After` asked already, and come to the end
            // of its attempts: the front comes again after a second more.
            Open::Known(Reason::Busy | Reason::Unavailable) | Open::Unknown(_) => {
                Missed::Later(Duration::from_secs(1))
            }
            Open::Known(reason) => Missed::Refused(
                *reason,
                serde_json::Value::Object(problem.refusal().details().clone()).to_string(),
            ),
        },
        Class::Unauthenticated => Missed::Ended(Box::new(wire::Refusal::unauthenticated())),
        Class::Transport(_) | Class::NotTheShape { .. } | Class::Withheld(_) => {
            Missed::Later(Duration::from_secs(1))
        }
    }
}
