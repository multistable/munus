// SPDX-License-Identifier: Apache-2.0
//! The kernel's keys of a fact against the driver's answers, over the floor: each vector of
//! `spec/passed.txt` replayed on the kernel's driver, and at each step each question the kernel
//! asked of the holds a store finds by the keys it keeps (`Holders`, `Held`, `Overlapping`)
//! answered again from the keys `kernel::ledger::keys::of` gives each fact of the space the step
//! was decided over, and put beside the driver's answer.
//!
//! A count (`Measure`, `Without`) is not answered again here: the driver counts by those same keys
//! and the kernel's own count (`answer::counted`, `ledger::measure::counted`), so a second count
//! would check nothing. The vectors hold it, with the kernel's tests of the count and the
//! replayer's tests of a waiting act's count and of a cancel of a message with copies.
//!
//! The floor is replayed in [`PARTS`] parts, each a test of its own in `parts`, so that each is
//! timed alone: the shares that `replay::floor::shares` gives by the vectors' sizes, each about one
//! share of the time, a vector too long to share standing alone. Each vector is in one part.

mod parts;

use std::collections::BTreeMap;

use kernel::seats::region::{covers, overlaps};
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Id, Keys};
use kernel::shape::parties::Party;
use kernel::shape::seats::Hold;
use replay::driver::{Built, Driver, Fault, Observation};
use replay::floor;
use replay::form::{self, Query};
use replay::kernel::answer::{Transcript, counted, facts};
use replay::kernel::{Kernel, KernelDriver};
use replay::replay::{Replayed, vector};
use serde_json::{Map, Value};

/// The facts of a space as the keys find them: each with its id, the hold it is where it is one,
/// and its keys.
#[derive(Debug)]
struct Keyed {
    /// Each fact's id, its hold, and its keys.
    facts: Vec<(Id, Option<Hold>, Keys)>,
}

impl Keyed {
    /// The facts of `space` with the keys the kernel gives each, with what they need of the
    /// state: a hold's role, by its region, and a task's message.
    fn new(space: &Kernel) -> Self {
        let facts = counted::keyed(space)
            .map(|(id, fact, keys)| (id.clone(), facts::as_hold(fact).cloned(), keys))
            .collect();
        Self { facts }
    }
}

/// The kernel's driver, which answers each question a store answers from keys a second time from
/// the keys of the facts of the space it was asked of, and keeps each difference.
#[derive(Debug)]
struct Agreeing {
    /// The kernel's own driver.
    driver: KernelDriver,
    /// What the driver answered of each space it made, which listens.
    transcript: Transcript,
    /// The keys of the space the reads since the last step were asked of, once one asked.
    keyed: Option<Keyed>,
    /// How many questions of each kind were answered both ways.
    asked: BTreeMap<&'static str, usize>,
    /// Each difference, in words.
    differences: Vec<String>,
}

impl Agreeing {
    /// Puts the keys' answer to each question of `asked` beside the driver's, from `keyed`.
    fn agree(&mut self, keyed: &Keyed, asked: &[(Question, Answers)]) {
        for (question, answers) in asked {
            let Some((name, by_keys, by_driver)) = both(keyed, question, answers) else {
                continue;
            };
            *self.asked.entry(name).or_default() += 1;
            if by_keys != by_driver {
                self.differences.push(format!(
                    "{question:?}: the keys answer {by_keys:?}, the driver {by_driver:?}"
                ));
            }
        }
    }
}

impl Driver for Agreeing {
    type State = Kernel;

    fn new(&mut self, settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
        self.keyed = None;
        Ok(match self.driver.new(settings)? {
            Built::Answered(mut space) => {
                space.transcript = self.transcript.clone();
                Built::Answered(space)
            }
            Built::NotBuilt(what) => Built::NotBuilt(what),
        })
    }

    fn step(
        &mut self,
        space: Kernel,
        input: &Map<String, Value>,
    ) -> Result<Built<(Kernel, Observation)>, Fault> {
        let keyed = self.keyed.take().unwrap_or_else(|| Keyed::new(&space));
        let taken = self.driver.step(space, input);
        self.agree(&keyed, &self.transcript.take());
        taken
    }

    fn read(&mut self, space: &Kernel, query: &Query) -> Result<Built<Value>, Fault> {
        let seen = self.driver.read(space, query);
        let keyed = self.keyed.take().unwrap_or_else(|| Keyed::new(space));
        self.agree(&keyed, &self.transcript.take());
        self.keyed = Some(keyed);
        seen
    }
}

/// Whether a hold is live.
const fn live(hold: &Hold) -> bool {
    match hold {
        Hold::Live(_) => true,
        Hold::Ended(_) => false,
    }
}

/// The name of `question`'s kind, and its answer from `keyed` and from the driver's `answers`,
/// where it is one a store answers from the keys it keeps.
fn both(
    keyed: &Keyed,
    question: &Question,
    answers: &Answers,
) -> Option<(&'static str, Vec<Hold>, Vec<Hold>)> {
    let holds = |found: &Vec<Hold>| sorted(found.iter());
    let found = |keep: &dyn Fn(&Hold, &Keys) -> bool| {
        sorted(
            keyed
                .facts
                .iter()
                .filter_map(|(_, hold, keys)| hold.as_ref().filter(|hold| keep(hold, keys))),
        )
    };
    if let Question::Holders(seat) = question {
        let by_keys = found(&|hold, keys| {
            live(hold) && keys.regions.iter().any(|region| covers(region, seat))
        });
        let by_driver = answers.get::<kind::Holders>(seat).map(holds)?;
        return Some(("Holders", by_keys, by_driver));
    }
    if let Question::Held(seat) = question {
        let party = Party::Seat(seat.clone());
        let by_keys = found(&|hold, keys| live(hold) && keys.parties.contains(&party));
        let by_driver = answers.get::<kind::Held>(seat).map(holds)?;
        return Some(("Held", by_keys, by_driver));
    }
    if let Question::Overlapping(at) = question {
        let by_keys = found(&|_, keys| keys.regions.iter().any(|region| overlaps(region, at)));
        let by_driver = answers.get::<kind::Overlapping>(at).map(holds)?;
        return Some(("Overlapping", by_keys, by_driver));
    }
    None
}

/// The holds `found`, in the order of their ids, as the facts are kept.
fn sorted<'a>(found: impl Iterator<Item = &'a Hold>) -> Vec<Hold> {
    let mut holds: Vec<Hold> = found.cloned().collect();
    holds.sort_by(|a, b| id_of(a).cmp(id_of(b)));
    holds
}

/// A hold's id.
const fn id_of(hold: &Hold) -> &Id {
    match hold {
        Hold::Live(live) => &live.id,
        Hold::Ended(ended) => &ended.id,
    }
}

/// The floor's file, joined to the crate's folder by a written path, as each file these tests read
/// is, of the file or of the folder that holds it, so that `verify` sees that they read it.
fn floor_file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/passed.txt")
}

/// The folder of the kit's vectors, joined as [`floor_file`] says.
fn vectors() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/vectors")
}

/// How many parts the floor is replayed in, each in a test of its own, so that each takes a share
/// of the time.
const PARTS: usize = 32;

/// What a part of the floor came to: the vectors that did not pass, each answer from the keys
/// that was not the driver's, and whether any question was answered both ways.
#[derive(Debug, PartialEq, Eq)]
struct Agreed {
    /// The names of the vectors that did not pass.
    failed: Vec<String>,
    /// Each difference, in words.
    differences: Vec<String>,
    /// Whether any question was answered both ways.
    asked: bool,
}

/// A part in which every vector passed, the keys answered each question as the driver did, and
/// some question was asked.
const AGREED: Agreed = Agreed {
    failed: Vec::new(),
    differences: Vec::new(),
    asked: true,
};

/// The floor's names, in its order, each with its vector's weight, as `floor::weight` gives it.
fn weighed() -> Vec<(String, usize)> {
    let floor = std::fs::read_to_string(floor_file()).unwrap_or_default();
    (floor::names(&floor).into_iter())
        .map(|(_, name)| {
            let path = vectors().join(format!("{name}.jsonl"));
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            (name, floor::weight(&text))
        })
        .collect()
}

/// Replays the vectors of the floor's share `part` of [`PARTS`], as `floor::shares` gives them,
/// on the agreeing driver, and says what it came to.
fn agree_over(part: usize) -> Agreed {
    let share = (floor::shares(&weighed(), PARTS).into_iter())
        .nth(part)
        .unwrap_or_default();
    let mut agreeing = Agreeing {
        driver: KernelDriver,
        transcript: Transcript::listening(),
        keyed: None,
        asked: BTreeMap::new(),
        differences: Vec::new(),
    };
    let mut failed = Vec::new();
    for name in share {
        let path = vectors().join(format!("{name}.jsonl"));
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let replayed = form::read(&text).map(|read| vector(&mut agreeing, &read));
        if !matches!(replayed, Ok(Replayed::Passed { .. })) {
            failed.push(name);
        }
    }
    Agreed {
        failed,
        differences: agreeing.differences,
        asked: agreeing.asked.values().sum::<usize>() > 0,
    }
}

/// The parts hold every vector of the floor, each once, and none is empty.
///
/// Scenario: the floor's names, each with its vector's weight, in [`PARTS`] shares as
/// `floor::shares` gives them.
///
/// Expected behavior:
/// - there are [`PARTS`] shares, none empty;
/// - together they hold each name of the floor once, and no other.
#[test]
fn the_parts_hold_each_vector_of_the_floor_once() {
    let weighed = weighed();
    let shares = floor::shares(&weighed, PARTS);
    let mut held: Vec<&String> = shares.iter().flatten().collect();
    let mut named: Vec<&String> = weighed.iter().map(|(name, _)| name).collect();
    held.sort();
    named.sort();

    assert_eq!(shares.len(), PARTS);
    assert!(shares.iter().all(|share| !share.is_empty()));
    assert!(named.len() > 1_000, "{}", named.len());
    assert_eq!(held, named);
}

/// The floor's longest vector, whose replay alone takes longer than any other part, is a part of
/// its own, so that no test replays it and others in one test's time.
///
/// Scenario: the floor's names, each with its vector's weight, in [`PARTS`] shares as
/// `floor::shares` gives them.
///
/// Expected behavior:
/// - the first share holds `test_door`'s vector of an unanswered key tried again up to an hour
///   apart, 2,977 steps long, and nothing else.
#[test]
fn the_floor_s_longest_vector_is_a_part_of_its_own() {
    let shares = floor::shares(&weighed(), PARTS);

    let longest =
        "test_door__test_an_unanswered_key_is_tried_again_after_a_minute_doubling_to_an_hour";
    assert_eq!(shares.first(), Some(&vec![longest.to_owned()]));
}
