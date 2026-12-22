// SPDX-License-Identifier: Apache-2.0
//! The front's calls to munus: each made by a client of the session's seat, got anew for the
//! call, on a thread of its own, since the client blocks. A held call is answered at a drain's
//! start or at its credential's end, and a call refused `busy` says when to come again; neither is
//! a failure here, and the caller waits as it is told.

use std::sync::Arc;
use std::time::Duration;

use cli::front::Fronting;
use client::{Class, Distrust, Failure, Transport, Withheld};
use serde_json::{Value, json};
use wire::{
    Act, ActName, AgentSeat, BODY_BOUND, Card, MadeAs, Open, Position, Pull, Purpose, Read, Reason,
    Receipt, Refusal, Seen, Signal, Signalled, Text, Thing, Under, Waited,
};

/// How a call to munus came to nothing.
#[derive(Debug)]
pub(crate) enum Missed {
    /// munus refused it, or would have, as this says: the same call would come to the same now.
    Refused(Box<Refusal>),
    /// No answer came, munus failed at the call (a 5xx), it asked to be called later, or the client
    /// would not trust it with the token: the call may be made again, under its same id, after
    /// this long; and why, which the front says once.
    Later(Duration, Away),
    /// The front could not make the call: its session, in words.
    Unmade(String),
    /// munus did not take the session's credential, or none could be got, or a newer start at the
    /// seat replaced the front (`superseded`): what no wait mends, as munus or the session refused
    /// it.
    Ended(Box<Refusal>),
}

/// Why a call to munus came to nothing for now, which a certificate renewed or a name that
/// answers privately again mends outside the front, as an answer that comes again does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Away {
    /// No answer came, munus failed at the call, or it asked to be called later.
    Unreached,
    /// The client would not trust munus with the token, `server_untrusted`: its cause.
    Untrusted(&'static str),
}

/// What a refusal of munus's says of an act on a task the front carries, or of a wait on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Says {
    /// The task, or the seat, is not held here now: it ended, waits for a holder again, or is
    /// another's.
    NotHeld,
    /// The turn the act names is no longer one of the seat's.
    NoTurn,
    /// A limit that passes with time holds the message back.
    Limited,
    /// munus has an act under this one's id already, and it is not the same: an id made of what the
    /// act says is that act's, made in another turn.
    Recorded,
    /// Anything else: the same act would be refused again.
    ForGood,
}

/// Returns what `refusal` says.
pub(crate) const fn says(refusal: &Refusal) -> Says {
    match refusal.reason() {
        Open::Known(
            Reason::Closed
            | Reason::NotHolder
            | Reason::NotCustodian
            | Reason::NotHeld
            | Reason::Superseded,
        ) => Says::NotHeld,
        Open::Known(Reason::TurnEnded | Reason::NoSuchTurn) => Says::NoTurn,
        Open::Known(Reason::Burst | Reason::Rate | Reason::Pair) => Says::Limited,
        Open::Known(Reason::IdConflict) => Says::Recorded,
        Open::Known(_) | Open::Unknown(_) => Says::ForGood,
    }
}

/// What munus did with a card the front stated.
#[derive(Debug)]
pub(crate) enum Carded {
    /// It kept it.
    Kept,
    /// It refused it, for good: its refusal, whole.
    Refused(Box<Refusal>),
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
            call(&client, &space).map_err(|failure| missed(failure.class()))
        })
        .await;
        ran.map_err(|fault| Missed::Unmade(fault.to_string()))?
    }

    /// Makes the act `name` under the id `id`, stating `declared`, with `content`, under the hold
    /// the front's start was answered with, which munus refuses once a newer start replaced it.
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
        let hold = Text::new(&self.start.hold);
        let mut under = Under::new(hold.map_err(|fault| Missed::Unmade(fault.to_string()))?);
        under.incarnation.clone_from(&self.start.incarnation);
        act.under = Some(under);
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
                // A class a later client adds is the caller's to read.
                #[expect(clippy::match_same_arms, reason = "the wildcard stands alone, so that clippy names this match when the client adds a member")]
                _ => Err(failure),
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
        let read = self.of(task)?;
        self.called(move |client, space| {
            client.wait_changed(space, &read, seconds.min(HELD), (joined, position))
        })
        .await
    }

    /// Waits on `task`, whoever holds it, until it has ended, held until then or for `HELD`
    /// seconds, and returns the answer: `ended`, `not_ended`, or `nothing` where the seat is shown
    /// no such task.
    pub(crate) async fn ended(&self, task: &str) -> Result<Waited, Missed> {
        let read = self.of(task)?;
        self.called(move |client, space| client.wait(space, &read, HELD))
            .await
    }

    /// Returns the read of `task`, as the seat makes it.
    fn of(&self, task: &str) -> Result<Read, Missed> {
        let seat = self.seat()?.seat;
        let task = Text::new(task).map_err(|fault| Missed::Unmade(fault.to_string()))?;
        Ok(Read::new(MadeAs::Seat(seat), Thing::Task(task)))
    }
}

/// Returns the pair `["task", task]`, as an act names its task.
pub(crate) fn task_pair(task: &str) -> Value {
    json!(["task", task])
}

/// Returns how a call that failed as `class` missed: a refusal, or an act the client withheld as one munus refuses, as
/// final, `superseded` as what ends the front; a call munus failed at or refused `busy`, that no
/// answer came to, or that the client would not trust munus with, as one to make again after a
/// second.
fn missed(class: &Class) -> Missed {
    let later = Missed::Later(Duration::from_secs(1), Away::Unreached);
    match class {
        // The client has waited what each `Retry-After` asked already, and come to the end of its
        // attempts: the front comes again after a second more.
        Class::Refused(problem) => match problem.refusal().reason() {
            // No wait changes it, though its status is a 5xx: of a take it says that the seat
            // holds the task already, of any other act that munus does not do it.
            Open::Known(Reason::NotBuilt) => Missed::Refused(Box::new(problem.refusal().clone())),
            Open::Known(Reason::Busy | Reason::Unavailable) => later,
            Open::Known(Reason::Superseded) => Missed::Ended(Box::new(problem.refusal().clone())),
            Open::Known(_) | Open::Unknown(_) if problem.status() >= 500 => later,
            Open::Known(_) | Open::Unknown(_) => {
                Missed::Refused(Box::new(problem.refusal().clone()))
            }
        },
        Class::Unauthenticated => Missed::Ended(Box::new(Refusal::unauthenticated())),
        Class::Transport(Transport::Untrusted { cause }) => match cause {
            Distrust::Certificate => untrusted("certificate"),
            Distrust::Handshake => untrusted("handshake"),
            // A cause a later client adds names none the wire knows: made again after a second.
            _ => later,
        },
        Class::Transport(_) | Class::NotTheShape { .. } => later,
        Class::Withheld(withheld) => withheld_as(withheld),
        // A class a later client adds: made again after a second.
        #[expect(
            clippy::match_same_arms,
            reason = "the wildcard stands alone, so that clippy names this match when the client adds a member"
        )]
        _ => later,
    }
}

/// Returns the call the client would not trust munus with, for `cause`, as one to make again after
/// a second.
const fn untrusted(cause: &'static str) -> Missed {
    Missed::Later(Duration::from_secs(1), Away::Untrusted(cause))
}

/// Returns how a call the client `withheld` missed: an act munus would refuse as refused; one the
/// client would not send in clear to a server at a public address as one to make again; one the
/// front never makes as not made.
fn withheld_as(withheld: &Withheld) -> Missed {
    let refused = |text: &str, refusal: fn(&Text) -> Refusal| {
        Text::new(text).map_or_else(
            |fault| Missed::Unmade(fault.to_string()),
            |text| Missed::Refused(Box::new(refusal(&text))),
        )
    };
    match withheld {
        Withheld::TooLarge => refused(&BODY_BOUND.to_string(), Refusal::too_large),
        Withheld::Unreadable { .. } => refused("the act", Refusal::malformed),
        Withheld::InClear => untrusted("in_clear"),
        Withheld::AnotherServer | Withheld::AnotherPrincipal | Withheld::TooLong => {
            Missed::Unmade(withheld.to_string())
        }
        // A reason a later client adds: withheld, so nothing was sent, and not made here.
        _ => Missed::Unmade(withheld.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use client::{Class, Distrust, Transport, Withheld};
    use wire::{Reason, Refusal, Text};

    use super::{Away, Missed, Says, missed, says, withheld_as};

    /// Each refusal of an act says one of five things of it, and one munus's program does not know
    /// is for good, never one to wait out.
    ///
    /// Scenario: the refusals `closed`, `not_holder`, `turn_ended`, `burst`, `id_conflict`,
    /// `malformed` and `not_built`.
    ///
    /// Expected behavior:
    /// - not held, not held, no turn, limited, recorded, for good, for good.
    #[test]
    fn a_refusal_says_whether_the_act_may_be_made_again() {
        let said = [
            Refusal::closed(),
            Refusal::not_holder(),
            Refusal::turn_ended(),
            Refusal::burst(),
            Refusal::id_conflict(None),
            Refusal::malformed(&Text::new("the act").unwrap()),
            Refusal::not_built(&Text::new("the act").unwrap()),
        ];

        assert_eq!(
            said.each_ref().map(says),
            [
                Says::NotHeld,
                Says::NotHeld,
                Says::NoTurn,
                Says::Limited,
                Says::Recorded,
                Says::ForGood,
                Says::ForGood
            ]
        );
    }

    /// An act the client withholds, since munus would refuse it, is refused: waiting mends neither
    /// its size nor its shape.
    ///
    /// Scenario: an act withheld as too large; one withheld as unreadable.
    ///
    /// Expected behavior:
    /// - refused `too_large`; refused `malformed`.
    #[test]
    fn an_act_withheld_is_refused_never_made_again() {
        let unreadable = Withheld::Unreadable {
            said: "a whole number past the wire's".to_owned(),
        };

        let reasons = [Withheld::TooLarge, unreadable].map(|withheld| {
            let Missed::Refused(refusal) = withheld_as(&withheld) else {
                panic!("{withheld:?} is not refused");
            };
            refusal.reason().clone()
        });

        assert_eq!(
            reasons,
            [
                wire::Open::Known(Reason::TooLarge),
                wire::Open::Known(Reason::Malformed)
            ]
        );
    }

    /// A call the client withholds as it would go in clear to a public address is made again
    /// later, as one munus is not trusted with: a name that answers privately again mends it
    /// outside the front.
    ///
    /// Scenario: a call withheld `InClear`.
    ///
    /// Expected behavior:
    /// - again after a second, munus untrusted, its cause `in_clear`.
    #[test]
    fn a_call_withheld_in_clear_is_made_again_later() {
        let missed = withheld_as(&Withheld::InClear);

        let Missed::Later(after, why) = missed else {
            panic!("{missed:?} is not made again");
        };
        assert_eq!(
            (after, why),
            (Duration::from_secs(1), Away::Untrusted("in_clear"))
        );
    }

    /// A call the client would not trust munus with is made again later, its cause kept to be
    /// said: a certificate renewed, or a server that speaks TLS again, mends it outside the front.
    ///
    /// Scenario: calls that failed `Untrusted`, of the cause `certificate`, then `handshake`.
    ///
    /// Expected behavior:
    /// - each again after a second, munus untrusted for its cause.
    #[test]
    fn a_call_munus_is_not_trusted_with_is_made_again_later() {
        let causes = [Distrust::Certificate, Distrust::Handshake];

        let came =
            causes.map(
                |cause| match missed(&Class::Transport(Transport::Untrusted { cause })) {
                    Missed::Later(after, why) => Some((after, why)),
                    Missed::Refused(_) | Missed::Unmade(_) | Missed::Ended(_) => None,
                },
            );

        let again = |cause| Some((Duration::from_secs(1), Away::Untrusted(cause)));
        assert_eq!(came, [again("certificate"), again("handshake")]);
    }
}
