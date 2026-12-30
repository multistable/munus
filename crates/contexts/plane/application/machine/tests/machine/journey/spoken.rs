// SPDX-License-Identifier: Apache-2.0
//! The machine speaks the wire: each act of the first fleet's journeys, as the wire
//! carries it, lands as the kernel's act it reads as does, and is answered in the wire's words;
//! what an act is made as, each form an act states, and what stops as not built, in
//! `spoken/forms.rs`; the refusals, carrying their reason and their rule, and a retry under an
//! id, in `spoken/refused.rs`; and a fix followed as an agent follows it, in
//! `spoken/followed.rs`. Its signals, reads and waits are answered as the kernel's in
//! `spoken/signals.rs`, `spoken/reads.rs` and `spoken/waits.rs`, what a shown message says in
//! `spoken/content.rs`, and what a pull shows again of a task that moved since in
//! `spoken/moved.rs`; an agent's sessions, through them all, in `spoken/lived.rs`,
//! and walks drawn from a seed in `spoken/walk.rs`; what a runtime owes before it attends, kept, in
//! `spoken/owed.rs`; the hold a runtime says it acts under, in `spoken/refused/under.rs`; a card's flags and the wake a receipt says, in `spoken/wakes.rs`, and the read of
//! an address's card, in `spoken/reads/cards.rs`; the addresses a receipt says nobody holds, in
//! `spoken/reads/unheld.rs`; and a send that names its parent, in `spoken/parents.rs`. Each call as
//! a driving adapter makes it, through `Speak` alone, is in `spoken/speaks.rs`.

mod census;
mod content;
mod followed;
mod forms;
mod lived;
mod moved;
mod owed;
mod parents;
mod reads;
mod refused;
mod regions;
mod signals;
mod speaks;
mod waits;
mod wakes;
mod walk;

use std::collections::BTreeMap;

use kernel::acts::{Canceling, Made, Releasing, Stated};
use kernel::saying::on::{Refuse, Report};
use kernel::seats::end::Release;
use kernel::shape::ledger::{Digest, Id, Name, Outcome, Time};
use kernel::shape::machine::Referred;
use kernel::shape::parties::Credential;
use kernel::shape::seats::Seat;
use munus_machine::{Acted, Admission, Failed};
use wire::{Act, ActOutcome, Fact, FactKind, Open, Receipt, Text};

use crate::space::{
    World, agent, answer, answered, attend, declare, lines, principal, register, space, take,
};

/// The act a line of the wire carries, read, and written back byte for byte.
pub fn act(line: &str) -> Act {
    let act: Act = serde_json::from_str(line).unwrap();
    assert_eq!(serde_json::to_string(&act).unwrap(), line);
    act
}

/// The principal named `who`, as the wire's text.
pub fn who(who: &str) -> Text {
    Text::new(who).unwrap()
}

/// What the machine answers the act `line` carries, made by `by`, through `world`'s machine.
pub fn spoken(world: &World, by: &str, line: &str) -> Result<Acted, Failed> {
    answered(world.machine.act(&who(by), &BTreeMap::new(), &act(line)))
}

/// Admits by hand, through `world`'s machine, the kernel's act that `line` is read as: `stated`
/// by `by`, as `seat`, under the line's id and with its digest and its content's bytes.
pub fn by_hand(
    world: &World,
    by: &str,
    seat: Option<Seat>,
    line: &str,
    stated: Stated,
) -> Result<Admission, Failed> {
    let act = act(line);
    let content = (act.content.as_ref())
        .map_or_else(Vec::new, |content| serde_json::to_vec(content).unwrap());
    let made = Made {
        credential: Credential(by.to_owned()),
        space: space(),
        seat,
        capacity: None,
        under: None,
        id: Id(act.id.as_str().to_owned()),
        digest: Digest(act.digest().unwrap().as_str().to_owned()),
        stated,
    };
    answered(world.machine.admit(&principal(by), &made, &content))
}

/// A send to `to` of the content `line` carries, with the deadline `deadline`, as the kernel
/// states it.
pub fn send(to: Seat, line: &str, deadline: Option<u64>) -> Stated {
    let act = act(line);
    let content = act.content.unwrap().digest().unwrap();
    let mut stated = crate::space::send(to, content.as_str());
    if let Stated::Send(send) = &mut stated {
        send.deadline = deadline.map(Time);
    }
    stated
}

/// What a receipt of the journey names: nothing; the hold a registration began; or a task, which
/// a send opened or a take took, with the outcome `admitted` its send was recorded with.
#[derive(Clone, Copy, Debug)]
pub enum Names {
    /// Nothing.
    Nothing,
    /// A hold, by its id, at its first incarnation.
    Hold(&'static str),
    /// A task, by its id.
    Task(&'static str),
}

/// The receipt of the act `line` carries, naming what `names` says.
pub fn receipt(line: &str, names: Names) -> Receipt {
    let mut receipt = Receipt::new(&act(line)).unwrap();
    let fact = |kind, id| vec![Fact::new(kind, Text::new(id).unwrap())];
    match names {
        Names::Nothing => {}
        Names::Hold(id) => {
            receipt.opened = fact(FactKind::Hold, id);
            receipt.incarnation = Some(1.into());
        }
        Names::Task(id) => {
            receipt.opened = fact(FactKind::Task, id);
            receipt.outcome = Some(Open::Known(ActOutcome::Admitted));
        }
    }
    receipt
}

/// The owner's `rule` of the role `agent`, whose seats are keys, any principal eligible.
const O1: &str = r#"{"id":"o1","act":"rule","as":"owner","declared":["agent",["eligible","any"],["scope","key"]]}"#;
/// Bo's registration: a take of `agent/bo`, made as that seat.
const B1: &str = r#"{"id":"b1","act":"take","as":{"seat":"agent/bo"},"declared":["agent/bo"]}"#;
/// Ana's registration.
const N1: &str = r#"{"id":"n1","act":"take","as":{"seat":"agent/ana"},"declared":["agent/ana"]}"#;
/// Ana's first send to `agent/bo`, with a deadline.
const A1: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo",["deadline","7200"]],"content":"status?"}"#;
/// Bo's take of the first task.
const B2: &str =
    r#"{"id":"b2","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;
/// Bo's answer of the first task.
const B3: &str = r#"{"id":"b3","act":"answer","as":{"seat":"agent/bo"},"declared":[["task","task-1"]],"content":"ready"}"#;
/// Ana's second send.
const A2: &str = r#"{"id":"a2","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"a report, please"}"#;
/// Bo's completion `report` of the second task.
const B4: &str = r#"{"id":"b4","act":"report","as":{"seat":"agent/bo"},"declared":["completion",["task","task-2"]]}"#;
/// Ana's third send.
const A3: &str = r#"{"id":"a3","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"can you?"}"#;
/// Bo's `refuse` of the third task, with a reason.
const B5: &str = r#"{"id":"b5","act":"refuse","as":{"seat":"agent/bo"},"declared":[["reason","declined"],["task","task-3"]]}"#;
/// Ana's fourth send.
const A4: &str = r#"{"id":"a4","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"never mind"}"#;
/// Ana's `cancel` of the fourth task.
const A7: &str =
    r#"{"id":"a7","act":"cancel","as":{"seat":"agent/ana"},"declared":[["task","task-4"]]}"#;
/// Ana's fifth send.
const A5: &str = r#"{"id":"a5","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"hold this"}"#;
/// Bo's take of the fifth task.
const B6: &str =
    r#"{"id":"b6","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-5"]]}"#;
/// Bo's `release` of the fifth task.
const B7: &str =
    r#"{"id":"b7","act":"release","as":{"seat":"agent/bo"},"declared":[["task","task-5"]]}"#;
/// Ana's sixth send.
const A6: &str = r#"{"id":"a6","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"look"}"#;
/// Bo's take of the sixth task.
const B8: &str =
    r#"{"id":"b8","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-6"]]}"#;
/// Bo's `attend` of the turn `u`.
const B9: &str = r#"{"id":"b9","act":"attend","as":{"seat":"agent/bo"},"declared":["u"]}"#;
/// Ana's `release` of her registration, by its hold.
const A8: &str =
    r#"{"id":"a8","act":"release","as":{"seat":"agent/ana"},"declared":[["hold","hold-2"]]}"#;

/// One act of the journey: who makes it, the seat the kernel's act is made as, the wire's line,
/// what the kernel's act states, and what its receipt names.
type Step = (&'static str, Option<Seat>, &'static str, Stated, Names);

/// The journey's acts as far as the turn: the owner's rule, two registrations, a send answered,
/// one reported complete, one refused, one canceled, one released, and a sixth taken.
fn before_the_turn() -> Vec<Step> {
    let (bo, ana) = (|| Some(agent("bo")), || Some(agent("ana")));
    let id = |text: &str| Id(text.to_owned());
    let to_bo = |line, deadline| send(agent("bo"), line, deadline);
    vec![
        ("owner", None, O1, declare(), Names::Nothing),
        ("bo", None, B1, register("bo"), Names::Hold("hold-1")),
        ("ana", None, N1, register("ana"), Names::Hold("hold-2")),
        (
            "ana",
            ana(),
            A1,
            to_bo(A1, Some(7200)),
            Names::Task("task-1"),
        ),
        ("bo", bo(), B2, take("task-1"), Names::Task("task-1")),
        ("bo", bo(), B3, answer("task-1"), Names::Nothing),
        ("ana", ana(), A2, to_bo(A2, None), Names::Task("task-2")),
        (
            "bo",
            bo(),
            B4,
            Stated::Report(Report {
                task: id("task-2"),
                completion: true,
            }),
            Names::Nothing,
        ),
        ("ana", ana(), A3, to_bo(A3, None), Names::Task("task-3")),
        (
            "bo",
            bo(),
            B5,
            Stated::Refuse(Refuse {
                task: id("task-3"),
                reason: Some(Name("declined".to_owned())),
            }),
            Names::Nothing,
        ),
        ("ana", ana(), A4, to_bo(A4, None), Names::Task("task-4")),
        (
            "ana",
            ana(),
            A7,
            Stated::Cancel(Canceling::Task(id("task-4"))),
            Names::Nothing,
        ),
        ("ana", ana(), A5, to_bo(A5, None), Names::Task("task-5")),
        ("bo", bo(), B6, take("task-5"), Names::Task("task-5")),
        (
            "bo",
            bo(),
            B7,
            Stated::Release(Releasing::Task(id("task-5"))),
            Names::Nothing,
        ),
        ("ana", ana(), A6, to_bo(A6, None), Names::Task("task-6")),
        ("bo", bo(), B8, take("task-6"), Names::Task("task-6")),
    ]
}

/// The journey's acts after the turn: bo attends it, and ana releases her registration.
fn after_the_turn() -> Vec<Step> {
    let hold = Release {
        hold: Id("hold-2".to_owned()),
    };
    vec![
        ("bo", Some(agent("bo")), B9, attend("u"), Names::Nothing),
        (
            "ana",
            Some(agent("ana")),
            A8,
            Stated::Release(Releasing::Hold(hold)),
            Names::Nothing,
        ),
    ]
}

/// Makes each of `steps` in both worlds: through the wire in `wired`, by hand in `kernel`; and
/// returns, for each, what the wire's act was answered, beside the receipt that names what the
/// kernel's verdict in `kernel` refers to.
fn made_in_both(wired: &World, kernel: &World, steps: Vec<Step>) -> Vec<(Acted, Acted)> {
    (steps.into_iter())
        .map(|(by, seat, line, stated, names)| {
            let spoke = spoken(wired, by, line).unwrap();
            let verdict = match by_hand(kernel, by, seat, line, stated) {
                Ok(Admission::Landed { verdict, .. }) => verdict,
                other => panic!("the kernel's act of {line} did not land: {other:?}"),
            };
            let named = match names {
                Names::Nothing => None,
                Names::Hold(id) => Some((Referred::One(Id(id.to_owned())), None)),
                Names::Task(id) => {
                    Some((Referred::One(Id(id.to_owned())), Some(Outcome::Admitted)))
                }
            };
            let answered = (verdict.receipt).map(|receipt| (receipt.refers, receipt.outcome));
            assert_eq!(answered, named, "{line}");
            (spoke, Acted::Receipt(receipt(line, names)))
        })
        .collect()
}

/// Each act of the first fleet's journeys, in the wire's words, lands as the kernel's act it reads
/// as does, and is answered its receipt.
///
/// Scenario: two spaces on the embedded store in memory, each with the journey's lines. In one,
/// each act is made as the wire carries it, through the machine's `act`; in the other, the kernel's
/// act it stands for is admitted by hand, with the line's id, digest and content. The acts: the
/// owner's `rule` of the role `agent`; bo's, ana's registrations, each a take of the seat it is
/// made as; ana's sends to `agent/bo`, the first with a deadline; bo's take and answer of the first
/// task, his completion `report` of the second and his `refuse` of the third, with a reason; ana's
/// `cancel` of the fourth; bo's take and `release` of the fifth; bo's take of the sixth, his pull
/// of it into the turn `u`, the same signal in both, and his `attend` of `u`; and ana's `release`
/// of her registration, by its hold.
///
/// Expected behavior:
/// - each act's line reads, and is written back byte for byte;
/// - each act lands in both, and the two ledgers read back the same entries, with the same
///   contents kept beside them;
/// - each wire act is answered a receipt that names its id and digest, the fact its kernel
///   verdict refers to, of the kind its act opens (the hold a registration begins, the task a send
///   opens and a take takes), with the outcome `admitted` where the kernel recorded one; and none
///   for an act that opens and holds nothing;
/// - the first send's receipt is written as the wire writes it, and reads back the same.
#[test]
fn each_act_of_the_journeys_in_the_wire_s_words_lands_as_the_kernel_s_act_it_reads_as() {
    let wired = World::new("spoken-wire", lines());
    let kernel = World::new("spoken-kernel", lines());

    let mut answers = made_in_both(&wired, &kernel, before_the_turn());
    for world in [&wired, &kernel] {
        world.pull("bo", agent("bo"), "u", &["task-6"]).unwrap();
    }
    answers.extend(made_in_both(&wired, &kernel, after_the_turn()));

    for (spoke, expected) in &answers {
        assert_eq!(spoke, expected);
    }
    assert_eq!(answers.len(), 19);
    assert_eq!(wired.ledger(), kernel.ledger());
    assert_eq!(wired.contents(), kernel.contents());
    let Acted::Receipt(first) = &answers[3].0 else {
        panic!(
            "the first send was not answered a receipt: {:?}",
            answers[3].0
        );
    };
    let line = serde_json::to_string(first).unwrap();
    assert_eq!(
        line,
        format!(
            r#"{{"id":"a1","digest":"{}","outcome":"admitted","opened":[{{"kind":"task","fact":"task-1"}}]}}"#,
            first.digest.as_str()
        )
    );
    assert_eq!(&serde_json::from_str::<Receipt>(&line).unwrap(), first);
}
