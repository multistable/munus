// SPDX-License-Identifier: Apache-2.0
//! The form in which every decider is asked, and the test of the number of rounds each takes.
//!
//! `converse` plays the caller: it answers every question a call names from a table that
//! holds every answer, adds them to what is known, and calls again from the start, counting
//! the rounds. A decider's test holds the questions of each round, so that a read left out of
//! its first half, which its checks still find one round later, is seen.
//!
//! `Example` is the example of the form and nothing more: it reads what an act's admission
//! reads first and returns it, and decides nothing.

use munus_kernel::shape::ask::{
    Answers, Asked, Decider, Fault, Question, Round, Stop, Written, decide, kind,
};
use munus_kernel::shape::ledger::{Entry, Id, Name, Space, Time};
use munus_kernel::shape::parties::{Attributes, Chain, Credential, Principal};
use munus_kernel::shape::rules::{Epoch, Scope};
use munus_kernel::shape::seats::{Role, Seat};

/// The most rounds a conversation makes before the test fails.
const ROUNDS: usize = 16;

/// Calls `D` until it returns its output, answering each round's questions from `world`;
/// returns the output and the questions of each round.
fn converse<D: Decider>(
    happened: &D::Happened,
    now: Time,
    world: &Answers,
) -> (D::Output, Vec<Vec<Question>>) {
    let mut known = Answers::default();
    let mut rounds = Vec::new();
    for _ in 0..ROUNDS {
        match decide::<D>(happened, now, &known).unwrap() {
            Asked::Output(output) => return (output, rounds),
            Asked::Questions(questions) => {
                for question in &questions {
                    assert!(
                        known.fill(question, world),
                        "the world holds no answer to {question:?}"
                    );
                }
                rounds.push(questions);
            }
            Asked::NotBuilt(what) => panic!("it met a check it has not built: {}", what.0),
            Asked::Missed(missed) => {
                panic!("it met a lookup that missed: {}", missed.stop.0)
            }
        }
    }
    panic!("no output after {ROUNDS} rounds: {rounds:?}")
}

/// The kind of each question, round by round, as one line a round.
fn kinds(rounds: &[Vec<Question>]) -> Vec<String> {
    rounds
        .iter()
        .map(|round| {
            round
                .iter()
                .map(|question| {
                    let named = format!("{question:?}");
                    named.split('(').next().unwrap_or_default().to_owned()
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

/// What the example is asked about: an act's credential, the seat it is made as, its id, and
/// the role of the seat it would take.
struct Asking {
    credential: Credential,
    seat: Seat,
    id: Id,
    role: Name,
}

/// What the example returns: what it read, as it read it.
#[derive(Debug, PartialEq, Eq)]
struct Read(
    Principal,
    Option<Entry>,
    Option<Chain>,
    Option<Role>,
    Vec<Epoch>,
);

/// A read writes nothing.
impl Written for Read {
    fn noted(self) -> Result<Self, Fault> {
        Ok(self)
    }
}

/// The example of the form. It decides nothing.
struct Example;

impl Example {
    /// The scope whose epochs it reads.
    fn scope(asking: &Asking) -> Scope {
        Scope::Space(asking.seat.space.clone())
    }
}

impl Decider for Example {
    type Happened = Asking;
    type Output = Read;

    fn reads(asking: &Asking, _now: Time, round: &mut Round<'_>) {
        let Some((principal, _)) = round.read::<kind::Principal>(asking.credential.clone()) else {
            return;
        };
        // §8.1, step 2: once the principal is known, the entry under the act's id, and
        // nothing else.
        let entry = (
            principal.clone(),
            Some(asking.seat.clone()),
            asking.id.clone(),
        );
        if round.read::<kind::Entry>(entry).is_none() {
            return;
        }
        round.read::<kind::Chain>((principal.clone(), asking.seat.clone(), None));
        round.read::<kind::Role>(asking.role.clone());
        round.read::<kind::Epochs>(Self::scope(asking));
    }

    fn checks(asking: &Asking, _now: Time, round: &mut Round<'_>) -> Result<Read, Stop> {
        let (principal, _) = round.need::<kind::Principal>(asking.credential.clone())?;
        let entry = round.need::<kind::Entry>((
            principal.clone(),
            Some(asking.seat.clone()),
            asking.id.clone(),
        ))?;
        let chain = round.need::<kind::Chain>((principal.clone(), asking.seat.clone(), None))?;
        let role = round.need::<kind::Role>(asking.role.clone())?;
        let epochs = round.need::<kind::Epochs>(Self::scope(asking))?;
        Ok(Read(
            principal.clone(),
            entry.clone(),
            chain.clone(),
            role.clone(),
            epochs.clone(),
        ))
    }
}

/// The example with one read left out of its first half, the epochs, and the same checks.
struct LeftOut;

impl Decider for LeftOut {
    type Happened = Asking;
    type Output = Read;

    fn reads(asking: &Asking, _now: Time, round: &mut Round<'_>) {
        let Some((principal, _)) = round.read::<kind::Principal>(asking.credential.clone()) else {
            return;
        };
        let entry = (
            principal.clone(),
            Some(asking.seat.clone()),
            asking.id.clone(),
        );
        if round.read::<kind::Entry>(entry).is_none() {
            return;
        }
        round.read::<kind::Chain>((principal.clone(), asking.seat.clone(), None));
        round.read::<kind::Role>(asking.role.clone());
    }

    fn checks(asking: &Asking, now: Time, round: &mut Round<'_>) -> Result<Read, Stop> {
        Example::checks(asking, now, round)
    }
}

fn name(text: &str) -> Name {
    Name(text.to_owned())
}

fn asking() -> Asking {
    Asking {
        credential: Credential("ana's".to_owned()),
        seat: Seat {
            space: Space(name("work")),
            role: name("agent"),
            point: name("ana"),
        },
        id: Id("a1".to_owned()),
        role: name("review"),
    }
}

/// Every answer the example could ask for: ana, no entry under the id yet, no chain, no
/// declared role, no epoch.
fn world(asking: &Asking) -> Answers {
    let ana = Principal(name("ana"));
    let mut world = Answers::default();
    world.put::<kind::Principal>(asking.credential.clone(), (ana.clone(), Attributes::new()));
    world.put::<kind::Entry>(
        (ana.clone(), Some(asking.seat.clone()), asking.id.clone()),
        None,
    );
    world.put::<kind::Chain>((ana, asking.seat.clone(), None), None);
    world.put::<kind::Role>(asking.role.clone(), None);
    world.put::<kind::Epochs>(Example::scope(asking), Vec::new());
    world
}

/// The example reads the principal, then the entry alone, then the rest in one round.
///
/// Scenario: the example of the form, a decider that reads what an act's admission reads
/// first and decides nothing, asked at time 0 about ana's credential, the seat of the
/// role `agent` at the point `ana` in the space `work`, the id `a1` and the role `review`; its
/// questions answered round by round from a world that holds ana as the principal, no entry
/// under the id, no chain, no declared role and no epoch.
///
/// Expected behavior:
/// - every question it names is one the world answers, and it returns its output within 16
///   rounds;
/// - the questions of its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Role`
///   and `Epochs` together;
/// - the principal it read is ana;
/// - the entry, the chain and the role it read are none, and it read no epoch.
#[test]
fn the_example_reads_the_principal_then_the_entry_alone_then_the_rest_in_one_round() {
    let asking = asking();

    let (read, rounds) = converse::<Example>(&asking, Time(0), &world(&asking));

    assert_eq!(kinds(&rounds), ["Principal", "Entry", "Chain Role Epochs"]);
    assert_eq!(read.0, Principal(name("ana")));
    assert_eq!(
        (read.1, read.2, read.3, read.4),
        (None, None, None, Vec::new())
    );
}

/// A read left out of a decider's first half costs a round, which the count of rounds sees.
///
/// Scenario: two deciders asked the same at time 0 and answered from the same world: the
/// example of the form, and the same example with the read of the epochs left out of its
/// first half, its checks unchanged.
///
/// Expected behavior:
/// - every question either names is one the world answers, and each returns its output within
///   16 rounds;
/// - the two reach the same output;
/// - the questions of the one with a read left out are, by kind, `Principal`, then `Entry`,
///   then `Chain` and `Role`, then `Epochs` alone;
/// - the example takes 3 rounds, and the one with a read left out 4.
#[test]
fn a_read_left_out_of_the_first_half_costs_a_round_that_the_count_sees() {
    let asking = asking();
    let world = world(&asking);

    let (whole, rounds) = converse::<Example>(&asking, Time(0), &world);
    let (left_out, more) = converse::<LeftOut>(&asking, Time(0), &world);

    assert_eq!(whole, left_out, "the checks reach the same output");
    assert_eq!(kinds(&more), ["Principal", "Entry", "Chain Role", "Epochs"]);
    assert_eq!((rounds.len(), more.len()), (3, 4));
}

/// A call with every answer already known names no question.
///
/// Scenario: the example of the form, called once at time 0 with every answer of its world
/// already known.
///
/// Expected behavior:
/// - it returns its output.
#[test]
fn a_call_with_every_answer_known_names_no_question() {
    let asking = asking();

    let answered = decide::<Example>(&asking, Time(0), &world(&asking)).unwrap();

    assert!(matches!(answered, Asked::Output(_)), "{answered:?}");
}
