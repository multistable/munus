// SPDX-License-Identifier: Apache-2.0
//! How an entry's author, what an act stated, its act's word, a refusal's values and a set's
//! read are written in the kit's words.

use kernel::shape::act::Act;
use kernel::shape::ask::Verdict;
use kernel::shape::envelope::{Declared, Said};
use kernel::shape::ledger::{
    Amount, Digest, Entry, Generation, Id, Name, Outcome, Revision, Space, Time,
};
use kernel::shape::machine::{Reaction, Values};
use kernel::shape::parties::{Author, Capacity, Principal};
use kernel::shape::seats::{Holder, Seat};
use serde_json::json;

use super::{act, author, observation, said, values};

/// Returns the seat of `role` at `point`, in the kit's space.
fn seat(role: &str, point: &str) -> Seat {
    Seat {
        space: Space(Name("kit".to_owned())),
        role: Name(role.to_owned()),
        point: Name(point.to_owned()),
    }
}

/// Returns the verdict of an act that recorded `entry` alone: no fact, so its effects are empty,
/// and nothing that fell due or follows.
fn alone(entry: Entry) -> Verdict {
    Verdict {
        act: Ok(entry),
        receipt: None,
        due: Vec::new(),
        facts: Vec::new(),
        heads: Vec::new(),
        measures: Vec::new(),
        budgets: Vec::new(),
        landed: None,
        follows: Vec::new(),
        turns: Vec::new(),
        signals: Vec::new(),
        worked: None,
        doors: Vec::new(),
        ended: Vec::new(),
        retried: false,
    }
}

/// An author's capacity is written as it was named: a hold or a grant by its id, a seat as
/// `<role>/<point>`.
///
/// Scenario: bo, acting as `agent/bo`, in four capacities: none; the hold `hold-5`; the seat
/// `team/x`; and the grant `grant-1` (§1.1, §2).
///
/// Expected behavior:
/// - each is written with bo as its principal and `agent/bo` as its seat;
/// - its capacity is `null`, `hold-5`, `team/x` and `grant-1`.
#[test]
fn an_author_s_capacity_is_written_as_it_was_named() {
    let by = |capacity: Option<Capacity>| {
        author(&Author::Principal {
            principal: Principal(Name("bo".to_owned())),
            seat: seat("agent", "bo"),
            capacity,
            chain: Vec::new(),
        })
    };
    let written = |capacity| json!({"principal": "bo", "seat": "agent/bo", "capacity": capacity});

    assert_eq!(by(None), written(json!(null)));
    assert_eq!(
        by(Some(Capacity::Hold(Id("hold-5".to_owned())))),
        written(json!("hold-5"))
    );
    assert_eq!(
        by(Some(Capacity::Seat(seat("team", "x")))),
        written(json!("team/x"))
    );
    assert_eq!(
        by(Some(Capacity::Grant(Id("grant-1".to_owned())))),
        written(json!("grant-1"))
    );
}

/// Each kind of a refusal's values is written under the kit's key for it, and nothing is written
/// for none or for no nearest name.
///
/// Scenario: the values a refusal carries beside its code (§8.1, §13): none; no nearest name;
/// the nearest names `agent` and `agents`; the id `task-1` recorded under the act's id; 10 left
/// of a budget; who holds a full seat's places, in this order: the seat `agent/cy`, holding a
/// binding, the principal ana, holding a registration, and the seat `agent/bo`; and how a plan
/// stopped waiting, `expired` (§5).
///
/// Expected behavior:
/// - none, and no nearest name, write nothing;
/// - the others write `nearest`, `recorded`, `left`, `holders` and `state`, with the names, the
///   id, the number and the word;
/// - the holders are written in the order given, a seat as `<role>/<point>` and a principal by
///   its name: `agent/cy`, `ana`, `agent/bo`.
#[test]
fn each_kind_of_a_refusal_s_values_is_written_under_its_key() {
    let names = |listed: &[&str]| listed.iter().map(|name| Name((*name).to_owned())).collect();

    assert_eq!(values(&Values::None), None);
    assert_eq!(values(&Values::Nearest(Vec::new())), None);
    assert_eq!(
        values(&Values::Nearest(names(&["agent", "agents"]))),
        Some(("nearest", json!(["agent", "agents"])))
    );
    assert_eq!(
        values(&Values::Recorded(Id("task-1".to_owned()))),
        Some(("recorded", json!("task-1")))
    );
    assert_eq!(values(&Values::Left(Amount(10))), Some(("left", json!(10))));
    assert_eq!(
        values(&Values::Holders(vec![
            Holder::Seat(seat("agent", "cy")),
            Holder::Principal(Principal(Name("ana".to_owned()))),
            Holder::Seat(seat("agent", "bo")),
        ])),
        Some(("holders", json!(["agent/cy", "ana", "agent/bo"])))
    );
    assert_eq!(
        values(&Values::State(Name("expired".to_owned()))),
        Some(("state", json!("expired")))
    );
}

/// What a refusal of a send to several addresses names beside §13's values is not written, and
/// the nearest names of an address whose role is not declared are written as a missed name's.
///
/// Scenario: the values of an undeclared address, with nearest names and with none; of an address
/// named twice; of the line on a selection's size; of the first of two addresses that hold an
/// unattended copy.
///
/// Expected behavior:
/// - the undeclared address writes `nearest`, with its names, and nothing where none is near, as
///   a missed name does;
/// - the address named twice, the line and the address with its count write nothing.
#[test]
fn what_a_refusal_of_a_send_to_several_addresses_names_is_written_as_section_13_observes() {
    let names = |listed: &[&str]| listed.iter().map(|name| Name((*name).to_owned())).collect();
    let missed = |nearest| Values::Missed {
        address: Box::new(seat("agnet", "bo")),
        nearest,
    };

    assert_eq!(
        values(&missed(names(&["agent"]))),
        Some(("nearest", json!(["agent"])))
    );
    assert_eq!(values(&missed(Vec::new())), None);
    assert_eq!(
        values(&Values::Address(Box::new(seat("agent", "bo")))),
        None
    );
    assert_eq!(values(&Values::Most(2)), None);
    assert_eq!(
        values(&Values::Unattended {
            address: Box::new(seat("agent", "bo")),
            count: 2,
        }),
        None
    );
}

/// What an act stated is written as the kit writes it: a name and a number bare, a seat as
/// `<role>/<point>`.
///
/// Scenario: four things an act may state (§1.1): the name `cost`, the number 29, the number -3,
/// since a budget on a send may be below zero and is not refused for it (§1.5), and the seat
/// `agent/bo`.
///
/// Expected behavior:
/// - they are written as the string `cost`, the number 29, the number -3 with its sign and the
///   string `agent/bo`.
#[test]
fn what_an_act_stated_is_written_as_the_kit_writes_it() {
    assert_eq!(said(&Said::Name(Name("cost".to_owned()))), json!("cost"));
    assert_eq!(said(&Said::Number(29)), json!(29));
    assert_eq!(said(&Said::Number(-3)), json!(-3));
    assert_eq!(said(&Said::Seat(seat("agent", "bo"))), json!("agent/bo"));
}

/// A selection's seats are written as the list of them in their order, and its digest bare.
///
/// Scenario: what a send to a selection states (§1.1, §4.7): the list of `agent/cy` and
/// `agent/bo`, in that order, and the selection's digest `selection:agent/cy,agent/bo`.
///
/// Expected behavior:
/// - the seats are written as `["agent/cy", "agent/bo"]`;
/// - the digest is written as the string `selection:agent/cy,agent/bo`.
#[test]
fn a_selection_s_seats_are_written_as_their_list_and_its_digest_bare() {
    let seats = vec![seat("agent", "cy"), seat("agent", "bo")];
    let digest = kernel::shape::ledger::Digest("selection:agent/cy,agent/bo".to_owned());

    let (written, frozen) = (said(&Said::Seats(seats)), said(&Said::Digest(digest)));

    assert_eq!(written, json!(["agent/cy", "agent/bo"]));
    assert_eq!(frozen, json!("selection:agent/cy,agent/bo"));
}

/// A reaction's entry is written with the reaction's word of §8.2.
///
/// Scenario: the plane's entries of three reactions that the thin path makes none of: an `end`,
/// a `take back` and an `overrun` (§8.2).
///
/// Expected behavior:
/// - their acts are written `end`, `take back` and `overrun`.
#[test]
fn a_reaction_s_entry_is_written_with_its_word() {
    assert_eq!(act(Act::Reaction(Reaction::End)), "end");
    assert_eq!(act(Act::Reaction(Reaction::TakeBack)), "take back");
    assert_eq!(act(Act::Reaction(Reaction::Overrun)), "overrun");
}

/// An entry's pairs follow what it stated bare, in the order of their names, each value as it was
/// said.
///
/// Scenario: the entry of a cost's record (§1.1, §1.5) that states `cost` bare, and names, in this
/// order, its meter `money`, its amount 29 and who recorded it, `custodian`.
///
/// Expected behavior:
/// - its `declared` is `cost`, then `[amount, 29]`, `[by, custodian]` and `[meter, money]`, the
///   amount a number.
#[test]
fn an_entry_s_pairs_follow_its_bare_part_in_the_order_of_their_names() {
    let name = |text: &str| Name(text.to_owned());
    let entry = Entry {
        generation: Generation(1),
        revision: Revision(9),
        time: Time(0),
        author: Author::Principal {
            principal: Principal(name("bo")),
            seat: seat("agent", "bo"),
            capacity: None,
            chain: Vec::new(),
        },
        act: Act::Witness,
        declared: Declared {
            said: vec![Said::Name(name("cost"))],
            fields: vec![
                (name("meter"), Said::Name(name("money"))),
                (name("amount"), Said::Number(29)),
                (name("by"), Said::Name(name("custodian"))),
            ],
            budgets: Vec::new(),
        },
        id: Id("act-9".to_owned()),
        digest: Digest("d".to_owned()),
        outcome: Outcome::Admitted,
        effects: Vec::new(),
    };
    let verdict = alone(entry);

    let observed = observation(&verdict).unwrap();

    assert_eq!(
        observed
            .entries
            .first()
            .and_then(|entry| entry.get("declared")),
        Some(&json!([
            "cost",
            ["amount", 29],
            ["by", "custodian"],
            ["meter", "money"]
        ]))
    );
}

/// An observation lists a verdict's entries in the order what fell due, the take it lands, the
/// act's own entry and what follows it, and a reaction's entry says when it was due and its id.
///
/// Scenario: a verdict whose every entry stands at time 9: the plane's `end`, which it holds as
/// due at 12, fell due at revision 1; its act lands bo's `take` at revision 2; its own `refuse`
/// stands at revision 3; and the plane's `overrun`, applied after it fell due at time 5, under the
/// id `overrun-1`, follows at revision 4 (§1.1, §8.2, §8.4, rule 3). The observation writes the
/// numbers each entry holds, and judges no order between them, which is the ledger's (P8): so
/// a `due` after its `time` and one before it are each written as held.
///
/// Expected behavior:
/// - its entries are written at revisions 1, 2, 3 and 4, as `end`, `take`, `refuse` and
///   `overrun`;
/// - the `overrun` is written by `plane`, `applied`, at time 9, with `due` 5 and `id`
///   `overrun-1`;
/// - the `end` is written with `due` 12;
/// - the `take` is written by bo, at time 9, with no `due` and no `id`.
#[test]
fn an_observation_lists_the_entries_in_the_order_due_landed_act_and_what_follows() {
    let at = |revision: u64, author: Author, act: Act, outcome: Outcome| Entry {
        generation: Generation(1),
        revision: Revision(revision),
        time: Time(9),
        author,
        act,
        declared: Declared::default(),
        id: Id(format!("{}-1", super::act(act).replace(' ', "-"))),
        digest: Digest("d".to_owned()),
        outcome,
        effects: Vec::new(),
    };
    let bo = Author::Principal {
        principal: Principal(Name("bo".to_owned())),
        seat: seat("agent", "bo"),
        capacity: None,
        chain: Vec::new(),
    };
    let plane = Author::Plane(kernel::shape::parties::Plane);
    let applied = |due| Outcome::Applied { due: Time(due) };
    let verdict = Verdict {
        due: vec![at(
            1,
            plane.clone(),
            Act::Reaction(Reaction::End),
            applied(12),
        )],
        landed: Some(at(2, bo.clone(), Act::Take, Outcome::Admitted)),
        act: Ok(at(3, bo, Act::Refuse, Outcome::Admitted)),
        follows: vec![at(4, plane, Act::Reaction(Reaction::Overrun), applied(5))],
        receipt: None,
        heads: Vec::new(),
        turns: Vec::new(),
        signals: Vec::new(),
        worked: None,
        facts: Vec::new(),
        budgets: Vec::new(),
        measures: Vec::new(),
        doors: Vec::new(),
        ended: Vec::new(),
        retried: false,
    };

    let observed = observation(&verdict).unwrap();

    let field = |entry: &serde_json::Value, key: &str| entry.get(key).cloned();
    assert_eq!(
        observed
            .entries
            .iter()
            .map(|entry| (field(entry, "revision"), field(entry, "act")))
            .collect::<Vec<_>>(),
        [
            (Some(json!(1)), Some(json!("end"))),
            (Some(json!(2)), Some(json!("take"))),
            (Some(json!(3)), Some(json!("refuse"))),
            (Some(json!(4)), Some(json!("overrun"))),
        ]
    );
    assert_eq!(
        observed.entries.get(3),
        Some(&json!({
            "generation": 1, "revision": 4, "time": 9, "author": "plane", "act": "overrun",
            "declared": [], "outcome": "applied", "effects": [], "due": 5, "id": "overrun-1",
        }))
    );
    assert_eq!(
        observed.entries.first().and_then(|entry| entry.get("due")),
        Some(&json!(12))
    );
    assert_eq!(
        observed.entries.get(1),
        Some(&json!({
            "generation": 1, "revision": 2, "time": 9,
            "author": {"principal": "bo", "seat": "agent/bo", "capacity": null},
            "act": "take", "declared": [], "outcome": "admitted", "effects": [],
        }))
    );
}

/// An act whose own entry is the plane's was admitted, and what it recorded is the plane's: an
/// apply whose plan's pass failed records only the plane's `end` of the plan, applied (§5, §13).
///
/// Scenario: a verdict whose act holds the plane's `end`, applied and due at 0, at revision 7.
///
/// Expected behavior:
/// - the observation's outcome is `admitted`;
/// - its one entry is the `end`, written by `plane`, `applied`, with `due` 0.
#[test]
fn an_act_whose_own_entry_is_the_planes_is_observed_admitted() {
    let end = Entry {
        generation: Generation(1),
        revision: Revision(7),
        time: Time(0),
        author: Author::Plane(kernel::shape::parties::Plane),
        act: Act::Reaction(Reaction::End),
        declared: Declared::default(),
        id: Id("end-1".to_owned()),
        digest: Digest("d".to_owned()),
        outcome: Outcome::Applied { due: Time(0) },
        effects: Vec::new(),
    };
    let verdict = alone(end);

    let observed = observation(&verdict).unwrap();

    assert_eq!(observed.outcome, "admitted");
    assert_eq!(
        observed.entries,
        [json!({
            "generation": 1, "revision": 7, "time": 0, "author": "plane", "act": "end",
            "declared": [], "outcome": "applied", "effects": [], "due": 0, "id": "end-1",
        })]
    );
}

/// A task's read says its custodian at a seat that parties hold by the principal that took it, and
/// its releases, redrives, joined messages, the turn its send named, its offer and its showings as
/// its history and the read hold them.
///
/// Scenario: a task at `review/space` that p1, attending `agent/k1`, took, whose history holds 2
/// releases, 1 redrive, one joined message, the turn `u` and an offer of 500, read as `working`,
/// attended, with 3 showings (§4.5, §13).
///
/// Expected behavior:
/// - its custodian is written `p1`, the principal, and not the seat's point;
/// - it is written with 2 releases, 1 redrive, 1 joined, the turn `u`, the offer 500 and 3
///   showings, `working`.
#[test]
fn a_task_s_read_writes_its_custodian_at_a_seat_and_its_history() {
    use kernel::saying::send::{self, Addressed, Send, Sent};
    use kernel::shape::task::{Custodian, Custody, Milestones, Task, Working};
    let opened = send::opened(
        &Send {
            to: Addressed::Seat(seat("review", "space")),
            content: Digest("x".to_owned()),
            deadline: None,
            expires: None,
            budget: Vec::new(),
            turn: None,
            parent: None,
            about: None,
            context: None,
            reply_by: None,
            copies: 1,
            set: None,
            wake: false,
            plan: false,
        },
        &seat("review", "space"),
        Sent {
            act: Id("act-1".to_owned()),
            author: Author::Plane(kernel::shape::parties::Plane),
            sender: seat("agent", "ana"),
            message: Id("message-1".to_owned()),
            task: Id("task-1".to_owned()),
            budgets: Vec::new(),
            parent: None,
            stamp: kernel::shape::task::Stamp::default(),
            set: None,
        },
        Time(0),
    );
    let Task::Waiting(waiting) = opened.task else {
        panic!("no task waiting");
    };
    let mut history = waiting.history;
    history.releases = 2;
    history.redrives = 1;
    history.joined = vec![Id("message-2".to_owned())];
    history.turn = Some(Name("u".to_owned()));
    history.offer = Some(Time(500));
    let working = Task::Working(Working {
        id: waiting.id,
        envelope: waiting.envelope,
        message: waiting.message,
        to: waiting.to,
        custody: Custody {
            custodian: Custodian::Seat {
                seat: seat("agent", "k1"),
                principal: Principal(Name("p1".to_owned())),
            },
            source: Id("hold-5".to_owned()),
            milestones: Milestones::default(),
        },
        taken_on: Time(0),
        history,
    });

    let read = super::task_read(
        &working,
        (kernel::saying::task::Position::Working, false, 3),
    );

    let field = |key: &str| read.get(key).cloned();
    assert_eq!(field("custodian"), Some(json!("p1")));
    assert_eq!(
        [
            "releases", "redrives", "joined", "turn", "offer", "showings", "position"
        ]
        .map(field),
        [
            Some(json!(2)),
            Some(json!(1)),
            Some(json!(1)),
            Some(json!("u")),
            Some(json!(500)),
            Some(json!(3)),
            Some(json!("working")),
        ]
    );
}

/// A set's read writes its ending, detail and reason, its line as `{"n": ..}` and what it counted
/// by name, and its head the ending of each copy served to it, in order.
///
/// Scenario: a set `set-1` of two copies, `task-1` and `task-2`, at `review/space`, sent by cy as
/// `agent/cy` under `majority` with `rest: detach` and the default `escalate`, its deadline 50,
/// closed `refused` after both copies ended and were served to it, having counted bo and then ana,
/// with di's answer late; and the same set under `k_of_n(2)`, open, with nothing served
/// (§4.6, §4.7, §13).
///
/// Expected behavior:
/// - the closed set reads closed, `refused` with the detail `escalate` and the reason `failed`, its
///   line `{"n": "majority"}`, `detach`, `escalate`, no parent, no expected set, its copies, no
///   answers, ana and bo counted in the order of their names, di late, and its deadline;
/// - its head reads the `ending` of `task-1`, then of `task-2`;
/// - the open set reads open, with no ending, detail or reason, and its line `{"n": 2}`.
#[test]
fn a_set_s_read_and_its_head_are_written_in_the_kit_s_words() {
    use kernel::shape::saying::{
        ClosingRule, Counted, Ending, Of, Open, Rest, Set, SetDefault, Tally,
    };
    let tally = Tally {
        served: vec![Id("task-1".to_owned()), Id("task-2".to_owned())],
        counted: Counted::Principals(vec![
            Principal(Name("bo".to_owned())),
            Principal(Name("ana".to_owned())),
        ]),
        late: vec![Principal(Name("di".to_owned()))],
    };
    let open = |line, rest, default, tally| {
        Set::Open(Open {
            id: Id("set-1".to_owned()),
            root: Id("message-1".to_owned()),
            sender: seat("agent", "cy"),
            principal: Principal(Name("cy".to_owned())),
            line,
            rest,
            default,
            deadline: Time(50),
            of: Of::Copies(vec![Id("task-1".to_owned()), Id("task-2".to_owned())]),
            tally,
        })
    };
    let refused = Ending::Refused(SetDefault::Escalate);
    let closed = kernel::saying::set::closed(
        open(
            ClosingRule::Majority,
            Rest::Detach,
            SetDefault::Escalate,
            tally,
        ),
        refused,
        Time(9),
    )
    .unwrap();
    let open = open(
        ClosingRule::KOfN(2),
        Rest::Cancel,
        SetDefault::Stop,
        Tally::default(),
    );

    let read = super::reads::set_read(&closed);
    let head = super::reads::set_head(&closed);
    let opened = super::reads::set_read(&open);

    assert_eq!(
        read,
        json!({"open": false, "ending": "refused", "detail": "escalate", "reason": "failed",
               "line": {"n": "majority"}, "rest": "detach", "default": "escalate",
               "parent": null, "expected": null, "copies": ["task-1", "task-2"], "answers": {},
               "counted": ["ana", "bo"], "late": ["di"], "deadline": 50})
    );
    assert_eq!(
        head,
        json!([{"word": "ending", "fact": "task-1"}, {"word": "ending", "fact": "task-2"}])
    );
    assert_eq!(
        opened,
        json!({"open": true, "ending": null, "detail": null, "reason": null,
               "line": {"n": 2}, "rest": "cancel", "default": "stop",
               "parent": null, "expected": null, "copies": ["task-1", "task-2"], "answers": {},
               "counted": [], "late": [], "deadline": 50})
    );
}
