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
//!
//! The driver's transcript keeps only the questions of the kinds compared here ([`compared`]),
//! since a replay asks many more of other kinds; a test holds that it keeps each of those it is
//! asked, and each that [`both`] answers again. Beside it, the driver counts each question its
//! deciders asked, where it answers them, and each part holds that the questions compared of each
//! kind are those asked, take by take (`tally`), so that a question the comparison never sees,
//! sees twice or sees at another take fails a part (`whole`). The count and the transcript share
//! one listener, so each space a step hands back must still carry the driver's own (`made`).

mod made;
mod parts;
mod tally;
mod whole;

use kernel::seats::region::{covers, overlaps};
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Id, Keys};
use kernel::shape::parties::Party;
use kernel::shape::seats::Hold;
use made::{AS_MADE, Made, Took};
use replay::driver::{Built, Driver, Fault, Observation};
use replay::floor;
use replay::form::{self, Query};
use replay::kernel::answer::{Kinds, Questioned, Transcript, counted, facts};
use replay::kernel::{Kernel, KernelDriver};
use replay::replay::{Replayed, vector};
use serde_json::{Map, Value};
use tally::{Tallies, Variants};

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
    /// How it was made: as [`AS_MADE`] makes it, but in the tests that hold that a fault between
    /// the driver and the comparison fails a part.
    made: Made,
    /// What [`Made::alter`] held back from the last take.
    held: Questioned,
    /// The vector it replays, by its name.
    vector: String,
    /// How many steps of the vector it has taken.
    steps: usize,
    /// Whether a space of the vector no longer carries its listener.
    deaf: bool,
    /// Each vector whose space stopped carrying its listener, and after which step, in words.
    unheard: Vec<String>,
    /// Each kind the keys answer again, by its name and its variant.
    variants: Variants,
    /// How many questions of each kind were asked, and answered both ways.
    tallies: Tallies,
    /// Each difference, in words.
    differences: Vec<String>,
}

impl Agreeing {
    /// The agreeing driver, made as `made` says.
    fn made(made: Made) -> Self {
        Self {
            driver: KernelDriver,
            transcript: Transcript::listening(made.kinds),
            keyed: None,
            made,
            held: Questioned::new(),
            vector: String::new(),
            steps: 0,
            deaf: false,
            unheard: Vec::new(),
            variants: tally::variants(),
            tallies: Tallies::new(),
            differences: Vec::new(),
        }
    }
}

impl Driver for Agreeing {
    type State = Kernel;

    fn new(&mut self, settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
        (self.keyed, self.steps, self.deaf) = (None, 0, false);
        Ok(listened(self.driver.new(settings)?, &self.transcript))
    }

    fn step(
        &mut self,
        space: Kernel,
        input: &Map<String, Value>,
    ) -> Result<Built<(Kernel, Observation)>, Fault> {
        let keyed = self.keyed.take().unwrap_or_else(|| Keyed::new(&space));
        let mut taken = self.driver.step(space, input);
        self.take(&keyed, Took::Step);
        self.handed(&mut taken);
        taken
    }

    fn read(&mut self, space: &Kernel, query: &Query) -> Result<Built<Value>, Fault> {
        let seen = self.driver.read(space, query);
        let keyed = self.keyed.take().unwrap_or_else(|| Keyed::new(space));
        self.take(&keyed, Took::Read);
        self.keyed = Some(keyed);
        seen
    }
}

/// The space that `built` made, listened to by `transcript`.
fn listened(built: Built<Kernel>, transcript: &Transcript) -> Built<Kernel> {
    match built {
        Built::Answered(mut space) => {
            space.transcript = transcript.clone();
            Built::Answered(space)
        }
        Built::NotBuilt(what) => Built::NotBuilt(what),
    }
}

/// The name of `question`'s kind, where it is one that a store answers from the keys it keeps:
/// the one list of the kinds that [`both`] answers again and the agreeing driver listens to.
const fn compared(question: &Question) -> Option<&'static str> {
    if matches!(question, Question::Holders(_)) {
        Some("Holders")
    } else if matches!(question, Question::Held(_)) {
        Some("Held")
    } else if matches!(question, Question::Overlapping(_)) {
        Some("Overlapping")
    } else {
        None
    }
}

/// Whether `question` is of a kind that [`compared`] names: the kinds the agreeing driver listens
/// to.
const fn by_keys(question: &Question) -> bool {
    compared(question).is_some()
}

/// Whether a hold is live.
const fn live(hold: &Hold) -> bool {
    match hold {
        Hold::Live(_) => true,
        Hold::Ended(_) => false,
    }
}

/// The name of `question`'s kind, and its answer from `keyed` and from the driver's `answers`,
/// where [`compared`] names its kind.
fn both(
    keyed: &Keyed,
    question: &Question,
    answers: &Answers,
) -> Option<(&'static str, Vec<Hold>, Vec<Hold>)> {
    let name = compared(question)?;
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
        return Some((name, by_keys, by_driver));
    }
    if let Question::Held(seat) = question {
        let party = Party::Seat(seat.clone());
        let by_keys = found(&|hold, keys| live(hold) && keys.parties.contains(&party));
        let by_driver = answers.get::<kind::Held>(seat).map(holds)?;
        return Some((name, by_keys, by_driver));
    }
    if let Question::Overlapping(at) = question {
        let by_keys = found(&|_, keys| keys.regions.iter().any(|region| overlaps(region, at)));
        let by_driver = answers.get::<kind::Overlapping>(at).map(holds)?;
        return Some((name, by_keys, by_driver));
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
/// that was not the driver's, each kind whose questions compared were not those asked, each
/// vector whose space stopped carrying the driver's listener, and whether any question was
/// answered both ways.
#[derive(Debug, PartialEq, Eq)]
struct Agreed {
    /// The names of the vectors that did not pass.
    failed: Vec<String>,
    /// Each difference, in words.
    differences: Vec<String>,
    /// Each kind whose questions compared were not those asked, in words (`tally::miscounted`).
    miscounted: Vec<String>,
    /// Each vector whose space stopped carrying the driver's listener, in words.
    unheard: Vec<String>,
    /// Whether any question was answered both ways.
    asked: bool,
}

/// A part in which every vector passed, the keys answered each question as the driver did, each
/// question asked of their kinds was compared once, each space carried the driver's listener, and
/// some question was asked.
const AGREED: Agreed = Agreed {
    failed: Vec::new(),
    differences: Vec::new(),
    miscounted: Vec::new(),
    unheard: Vec::new(),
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
    replayed(&share, AS_MADE).0
}

/// Replays the vectors `names` on the agreeing driver made as `made` says, and says what it came
/// to, with how many questions of each kind were asked and compared.
fn replayed(names: &[impl AsRef<str>], made: Made) -> (Agreed, Tallies) {
    let mut agreeing = Agreeing::made(made);
    let mut failed = Vec::new();
    for name in names {
        let name = name.as_ref();
        name.clone_into(&mut agreeing.vector);
        let path = vectors().join(format!("{name}.jsonl"));
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let replayed = form::read(&text).map(|read| vector(&mut agreeing, &read));
        if !matches!(replayed, Ok(Replayed::Passed { .. })) {
            failed.push(name.to_owned());
        }
    }
    let agreed = Agreed {
        failed,
        differences: agreeing.differences,
        miscounted: tally::miscounted(&agreeing.tallies),
        unheard: agreeing.unheard,
        asked: agreeing.tallies.values().any(|tally| tally.compared > 0),
    };
    (agreed, agreeing.tallies)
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

/// The floor's heaviest vector, whose replay alone takes longer than any other part, is a part of
/// its own, so that no test replays it and others in one test's time.
///
/// Scenario: the floor's names, each with its vector's weight, in [`PARTS`] shares as
/// `floor::shares` gives them.
///
/// Expected behavior:
/// - the first share holds the vector that weighs the most, and nothing else.
#[test]
fn the_floor_s_heaviest_vector_is_a_part_of_its_own() {
    let weighed = weighed();
    let shares = floor::shares(&weighed, PARTS);
    let heaviest = weighed.iter().max_by_key(|(_, weight)| *weight);

    assert_eq!(
        shares.first(),
        heaviest.map(|(name, _)| vec![name.clone()]).as_ref()
    );
}

/// The kernel's driver, which keeps each question its transcript was given, in order.
#[derive(Debug)]
struct Hearing {
    /// The kernel's own driver.
    driver: KernelDriver,
    /// What the driver answered of each space it made, to the kinds it listens to.
    transcript: Transcript,
    /// Each question the transcript was given, with its answer, in order.
    heard: Questioned,
}

impl Driver for Hearing {
    type State = Kernel;

    fn new(&mut self, settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
        Ok(listened(self.driver.new(settings)?, &self.transcript))
    }

    fn step(
        &mut self,
        space: Kernel,
        input: &Map<String, Value>,
    ) -> Result<Built<(Kernel, Observation)>, Fault> {
        let taken = self.driver.step(space, input);
        self.heard.extend(self.transcript.take());
        taken
    }

    fn read(&mut self, space: &Kernel, query: &Query) -> Result<Built<Value>, Fault> {
        let seen = self.driver.read(space, query);
        self.heard.extend(self.transcript.take());
        seen
    }
}

/// Three vectors of the floor that between them ask each kind of [`by_keys`]: `Holders` and
/// `Overlapping` in each, and `Held` in the first two.
const HEARD: [&str; 3] = [
    "test_default_guards__test_members_added_to_an_ask_count_against_the_burst_when_added",
    "test_what_the_text_states__test_an_answer_to_an_ask_is_made_as_a_member_seat_the_answerer_attends",
    "test_seats__test_a_replica_that_presents_the_live_incarnation_joins_it_and_fences_nobody",
];

/// Replays each vector of [`HEARD`] on the kernel's driver, listened to for `kinds`, and returns
/// each question the transcript was given, with its answer, in order; each vector must pass.
fn heard(kinds: Kinds) -> Questioned {
    let mut hearing = Hearing {
        driver: KernelDriver,
        transcript: Transcript::listening(kinds),
        heard: Vec::new(),
    };
    for name in HEARD {
        let path = vectors().join(format!("{name}.jsonl"));
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let replayed = form::read(&text).map(|read| vector(&mut hearing, &read));
        assert!(matches!(replayed, Ok(Replayed::Passed { .. })), "{name}");
    }
    hearing.heard
}

/// A listener of the kinds the keys answer is given each question of them that a listener of
/// every kind is given, in order, and no other: each that [`both`] answers again, and no other.
///
/// Scenario: the three vectors of [`HEARD`], replayed once on a driver listened to for every kind
/// of question and once on one listened to for the kinds of [`by_keys`]; the kinds it must hear,
/// `Holders`, `Held` and `Overlapping`, are named again here, apart from [`compared`].
///
/// Expected behavior:
/// - each vector passes both times;
/// - the questions of every kind that are `Holders`, `Held` or `Overlapping` hold each of the
///   three;
/// - the listener of the keys' kinds is given exactly those, each with its answer, in their order;
/// - it is given exactly the questions of every kind that [`both`] answers again, so that a kind
///   answered there and not kept, or kept and not answered there, fails here.
#[test]
fn a_listener_of_the_kinds_the_keys_answer_is_given_each_question_of_them_in_order() {
    let every = heard(|_| true);
    let named = heard(by_keys);

    let nothing = Keyed { facts: Vec::new() };
    let answered: Questioned = (every.iter())
        .filter(|(question, answers)| both(&nothing, question, answers).is_some())
        .cloned()
        .collect();
    let expected: Questioned = (every.into_iter())
        .filter(|(question, _)| {
            matches!(
                question,
                Question::Holders(_) | Question::Held(_) | Question::Overlapping(_)
            )
        })
        .collect();
    let holds = |of: fn(&Question) -> bool| expected.iter().any(|(question, _)| of(question));
    assert!(holds(|question| matches!(question, Question::Holders(_))));
    assert!(holds(|question| matches!(question, Question::Held(_))));
    assert!(holds(|question| matches!(
        question,
        Question::Overlapping(_)
    )));
    assert!(
        named == expected,
        "{} heard, {} expected",
        named.len(),
        expected.len()
    );
    assert!(
        named == answered,
        "{} heard, {} answered again",
        named.len(),
        answered.len()
    );
}
