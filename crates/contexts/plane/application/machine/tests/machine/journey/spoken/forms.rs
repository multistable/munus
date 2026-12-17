// SPDX-License-Identifier: Apache-2.0
//! What an act the wire carries is read as: what it is made as, a seat or the owner, and a
//! registration's take; each form an act of the journeys states, and each the wire publishes;
//! what the machine does not read, which stops as not built in its own words and writes nothing;
//! and an act the wire's reader refuses, made without it, refused as the reader refuses it.

use std::collections::BTreeMap;

use kernel::acts::rule::Rule;
use kernel::acts::{Canceling, Made, Releasing, Stated, Taking};
use kernel::saying::on::{Refuse, Report};
use kernel::saying::parent::Said as Turned;
use kernel::seats::declare::Declaration;
use kernel::seats::end::Release;
use kernel::seats::take::Take;
use kernel::shape::ledger::{Digest, Id};
use kernel::shape::parties::{Author, Credential};
use kernel::shape::seats::Seat;
use munus_machine::{Acted, Failed, speak};
use serde_json::{Value, json};
use wire::{Act, ActName, Content, MadeAs, Refusal, Text};

use super::{act, send, spoken, who};
use crate::space::{
    World, agent, answer, answered, attend, declare, lines, name, principal, register, space, take,
};

/// What the act `line` carries, made by `by`, is read as.
fn read(by: &str, line: &str) -> Result<Made, Failed> {
    speak::made(&space(), &who(by), &act(line))
}

/// The kernel's act `stated` by `by`, as `seat`, under the id and digest of the act `line` carries.
fn expected(by: &str, seat: Option<Seat>, line: &str, stated: Stated) -> Made {
    let act = act(line);
    Made {
        credential: Credential(by.to_owned()),
        space: space(),
        seat,
        capacity: None,
        id: Id(act.id.as_str().to_owned()),
        digest: Digest(act.digest().unwrap().as_str().to_owned()),
        stated,
    }
}

/// What an act the wire carries comes to when it is read.
type Came = Result<Made, Failed>;

/// Reads each line of `forms` as its act's maker, the owner where it is made as `"owner"` and bo
/// otherwise; returns what each is read as, beside the kernel's act that states what it is paired
/// with, made as bo's seat or as no seat for the owner's, under the line's id and digest.
fn read_and_expected(forms: Vec<(&str, Stated)>) -> (Vec<Came>, Vec<Came>) {
    (forms.into_iter())
        .map(|(line, stated)| {
            let (by, seat) = if line.contains(r#""as":"owner""#) {
                ("owner", None)
            } else {
                ("bo", Some(agent("bo")))
            };
            (read(by, line), Ok(expected(by, seat, line, stated)))
        })
        .unzip()
}

/// The seat of the role `lock` at `point`.
fn lock(point: &str) -> Seat {
    Seat {
        space: space(),
        role: name("lock"),
        point: name(point),
    }
}

/// An act made as a seat is made as that seat; one made as the owner, as no seat; and a
/// registration's take, made as the seat it takes, as no seat, keyed under the seat taken.
///
/// Scenario: acts as the wire carries them, each read as the kernel's act in the space `work`: bo's
/// send made as `{"seat":"agent/bo"}`; the owner's `rule` made as `"owner"`; bo's take of
/// `agent/bo` made as `{"seat":"agent/bo"}`, a registration in his own name (§3.3); bo's take of
/// `lock/r` made as `{"seat":"agent/bo"}`, a binding taken as his seat; and the owner's take of
/// `agent/bo` made as `"owner"`.
///
/// Expected behavior:
/// - the send is made as the seat `agent/bo`, and its author is bo at that seat;
/// - the rule is made as no seat, and its author is the owner acting with no seat;
/// - the registration is made as no seat, and is keyed and authored under the seat it takes;
/// - the take of `lock/r` is made as `agent/bo`, the seat its `as` names;
/// - the owner's take of a seat stops as not built, saying a take of a seat is made as the seat it
///   takes.
#[test]
fn an_act_is_made_as_the_seat_or_the_owner_its_as_names_and_a_registration_as_the_seat_it_takes() {
    let to_ana = r#"{"id":"s1","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana"],"content":"hi"}"#;
    let ruled = r#"{"id":"o1","act":"rule","as":"owner","declared":["agent"]}"#;
    let registered = r#"{"id":"r1","act":"take","as":{"seat":"agent/bo"},"declared":["agent/bo"]}"#;
    let bound = r#"{"id":"r2","act":"take","as":{"seat":"agent/bo"},"declared":["lock/r"]}"#;
    let owned = r#"{"id":"r3","act":"take","as":"owner","declared":["agent/bo"]}"#;
    let bo = principal("bo");

    let send = read("bo", to_ana).unwrap();
    let rule = read("owner", ruled).unwrap();
    let registration = read("bo", registered).unwrap();

    assert_eq!(
        send,
        expected(
            "bo",
            Some(agent("bo")),
            to_ana,
            super::send(agent("ana"), to_ana, None)
        )
    );
    assert!(matches!(send.author(&bo), Author::Principal { seat, .. } if seat == agent("bo")));
    let declared = Stated::Rule(Rule::Role {
        name: name("agent"),
        declaration: Declaration {
            keys: None,
            eligible: None,
            places: None,
            carries: Vec::new(),
            lease: None,
            term: None,
            delay: None,
            matching: None,
            keepalive: None,
        },
    });
    assert_eq!(rule, expected("owner", None, ruled, declared));
    assert_eq!(
        rule.author(&principal("owner")),
        Author::Owner(principal("owner"))
    );
    assert_eq!(
        registration,
        expected("bo", None, registered, register("bo"))
    );
    assert_eq!(
        registration.key(&bo),
        (bo.clone(), Some(agent("bo")), Id("r1".to_owned()))
    );
    assert!(
        matches!(registration.author(&bo), Author::Principal { seat, .. } if seat == agent("bo"))
    );
    let binding = Stated::Take(Taking::Seat(Take {
        seat: lock("r"),
        incarnation: None,
    }));
    assert_eq!(
        read("bo", bound),
        Ok(expected("bo", Some(agent("bo")), bound, binding))
    );
    assert_eq!(
        read("owner", owned),
        Err(Failed::NotBuilt(
            r#"a take of a seat is made as the seat it takes, `{"seat":"<role>/<key>"}`, never as `owner`"#
                .to_owned()
        ))
    );
}

/// A take of another seat of the role of the seat it is made as is made as that seat, never as a
/// registration.
///
/// Scenario: in a space with the journey's lines, the owner's `rule` of `agent`, whose seats are
/// keys, and bo's registration land; then bo takes `agent/ana`, another seat of his seat's role,
/// made as `{"seat":"agent/bo"}`, as the wire carries it.
///
/// Expected behavior:
/// - it is read as a take of `agent/ana` made as the seat `agent/bo`, keyed and authored under
///   `agent/bo`, not the seat it takes;
/// - through the machine, the plane refuses it `not_eligible`, a seat of a role whose seats are
///   keys being taken by a registration alone (§3.1, §3.2), the wire's reason of that name, by no
///   guard;
/// - the ledger holds the two entries before it, and nothing else.
#[test]
fn a_take_of_another_seat_of_its_seat_s_role_is_made_as_its_seat_never_as_a_registration() {
    let mut world = World::new("spoken-another-seat", lines());
    world.act("owner", None, declare()).unwrap();
    world.act("bo", None, register("bo")).unwrap();
    let line = r#"{"id":"r4","act":"take","as":{"seat":"agent/bo"},"declared":["agent/ana"]}"#;
    let bo = principal("bo");

    let made = read("bo", line).unwrap();
    let came = spoken(&world, "bo", line);

    assert_eq!(
        made,
        expected("bo", Some(agent("bo")), line, register("ana"))
    );
    assert_eq!(
        made.key(&bo),
        (bo.clone(), Some(agent("bo")), Id("r4".to_owned()))
    );
    assert!(matches!(made.author(&bo), Author::Principal { seat, .. } if seat == agent("bo")));
    assert_eq!(
        came,
        Ok(Acted::Refused {
            refusal: wire::Refusal::not_eligible(),
            rule: None
        })
    );
    assert_eq!(world.ledger().len(), 2);
}

/// Each form of a `rule`, a `take` and a `send` the journeys state is read as the kernel states it.
///
/// Scenario: one act of the wire for each form: the owner's `rule`, made as `"owner"`, declaring
/// `agent` with its eligibility and scope; and, made by bo as `{"seat":"agent/bo"}`, a `take` of a
/// task, a `send` with a deadline and a turn, and one under `turn: none`.
///
/// Expected behavior:
/// - each is read as the kernel's act that states the same, made as bo's seat, or as no seat for
///   the owner's, under the line's id and digest.
#[test]
fn each_form_of_a_rule_a_take_and_a_send_is_read_as_the_kernel_states_it() {
    let turned = |turn: Turned| {
        let mut stated = send(
            agent("ana"),
            r#"{"id":"x","act":"send","as":"owner","declared":[],"content":"hi"}"#,
            Some(90),
        );
        if let Stated::Send(send) = &mut stated {
            send.turn = Some(turn);
        }
        stated
    };
    let forms = vec![
        (
            r#"{"id":"f1","act":"rule","as":"owner","declared":["agent",["eligible","any"],["scope","key"]]}"#,
            declare(),
        ),
        (
            r#"{"id":"f2","act":"take","as":{"seat":"agent/bo"},"declared":[["task","t1"]]}"#,
            take("t1"),
        ),
        (
            r#"{"id":"f3","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana",["deadline","90"],["turn","u"]],"content":"hi"}"#,
            turned(Turned::Turn(name("u"))),
        ),
        (
            r#"{"id":"f4","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana",["deadline","90"],["turn","none"]],"content":"hi"}"#,
            turned(Turned::None),
        ),
    ];

    let (read, expected) = read_and_expected(forms);

    assert_eq!(read, expected);
}

/// Each form of an act on a task or a hold the journeys state is read as the kernel states it.
///
/// Scenario: one act of the wire for each form, each made by bo as `{"seat":"agent/bo"}`: an
/// `answer`, an `attend`, a `cancel`; a `release` of a hold and one of a task; a `report`, and a
/// completion `report`; a `refuse` with a reason, and one with none.
///
/// Expected behavior:
/// - each is read as the kernel's act that states the same, made as bo's seat, under the line's
///   id and digest.
#[test]
fn each_form_of_an_act_on_a_task_or_a_hold_is_read_as_the_kernel_states_it() {
    let task = || Id("t1".to_owned());
    let forms = vec![
        (
            r#"{"id":"f5","act":"answer","as":{"seat":"agent/bo"},"declared":[["task","t1"]],"content":"yes"}"#,
            answer("t1"),
        ),
        (
            r#"{"id":"f6","act":"attend","as":{"seat":"agent/bo"},"declared":["u"]}"#,
            attend("u"),
        ),
        (
            r#"{"id":"f7","act":"cancel","as":{"seat":"agent/bo"},"declared":[["task","t1"]]}"#,
            Stated::Cancel(Canceling::Task(task())),
        ),
        (
            r#"{"id":"f8","act":"release","as":{"seat":"agent/bo"},"declared":[["hold","h1"]]}"#,
            Stated::Release(Releasing::Hold(Release {
                hold: Id("h1".to_owned()),
            })),
        ),
        (
            r#"{"id":"f9","act":"release","as":{"seat":"agent/bo"},"declared":[["task","t1"]]}"#,
            Stated::Release(Releasing::Task(task())),
        ),
        (
            r#"{"id":"g1","act":"report","as":{"seat":"agent/bo"},"declared":[["task","t1"]]}"#,
            Stated::Report(Report {
                task: task(),
                completion: false,
            }),
        ),
        (
            r#"{"id":"g2","act":"report","as":{"seat":"agent/bo"},"declared":["completion",["task","t1"]]}"#,
            Stated::Report(Report {
                task: task(),
                completion: true,
            }),
        ),
        (
            r#"{"id":"g3","act":"refuse","as":{"seat":"agent/bo"},"declared":[["reason","gone"],["task","t1"]]}"#,
            Stated::Refuse(Refuse {
                task: task(),
                reason: Some(name("gone")),
            }),
        ),
        (
            r#"{"id":"g4","act":"refuse","as":{"seat":"agent/bo"},"declared":[["task","t1"]]}"#,
            Stated::Refuse(Refuse {
                task: task(),
                reason: None,
            }),
        ),
    ];

    let (read, expected) = read_and_expected(forms);

    assert_eq!(read, expected);
}

/// An act the machine does not read from the wire stops as not built, in its own words, and writes
/// nothing.
///
/// Scenario: through the machine of a space with the journey's lines, the owner's `rule` of the
/// role `agent` and bo's registration land; then bo makes, as `{"seat":"agent/bo"}`, an act of a
/// word this version does not know; a `witness`, which the machine does not read from the wire;
/// a `send` that states no content; one that states a pair it does not read, `copies`; one whose
/// pairs are out of the order of their names; a `take` whose value comes after its pair; a `send`
/// to a seat not written `<role>/<key>`; one whose deadline is not a whole number in a string; a
/// `rule` whose scope is not `key`; the owner's limit that sets `limit for a pair` at a count,
/// where its line takes a count in a window, and one that sets `turns`, which nothing enforces
/// yet; an act that names a capacity; and one that states the generation it read.
///
/// Expected behavior:
/// - each stops as not built, saying what the machine reads: the acts it reads, by word, or the
///   form of the act it reads, the form a line's value takes, or that the line is one nothing
///   enforces yet, or that it reads no act that names a capacity or states a generation;
/// - the ledger holds the two entries that landed before them, and nothing else.
#[test]
fn an_act_the_machine_does_not_read_from_the_wire_stops_as_not_built_in_its_own_words() {
    let mut world = World::new("spoken-unread", lines());
    world.act("owner", None, declare()).unwrap();
    world.act("bo", None, register("bo")).unwrap();
    let send_form = "the machine reads a `send` that states the seat it is to, then `about`, the pair of `task` or `message` and its id, `context`, a text of 1 to 256 characters, never beside `about`, `deadline`, never beside `joins`, `joins`, which is `true`, and `reply_by`, these two beside a task alone, and `turn`, each where it states one, and carries its content, each value before the pairs and the pairs in the order of their names; it reads no other form";
    let read_acts =
        "`rule`, `take`, `send`, `answer`, `attend`, `cancel`, `release`, `report`, `refuse`";
    let stops: [(&str, String); 13] = [
        (r#"{"id":"u1","act":"a_later_act","as":{"seat":"agent/bo"},"declared":[]}"#, "the act `a_later_act` is no act of the wire's version the machine reads".to_owned()),
        (r#"{"id":"u2","act":"witness","as":{"seat":"agent/bo"},"declared":["cost"]}"#, format!("the machine reads no `witness` from the wire; it reads {read_acts}")),
        (r#"{"id":"u3","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana"]}"#, send_form.to_owned()),
        (r#"{"id":"u4","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana",["copies","2"]],"content":"hi"}"#, send_form.to_owned()),
        (r#"{"id":"u5","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana",["turn","u"],["deadline","90"]],"content":"hi"}"#, send_form.to_owned()),
        (r#"{"id":"u6","act":"take","as":{"seat":"agent/bo"},"declared":[["task","t1"],"agent/bo"]}"#, "the machine reads a `take` that states the seat it takes, then `incarnation`, the live one a replica presents, where it states one; or the pair `task` alone, each value before the pairs and the pairs in the order of their names; it reads no other form".to_owned()),
        (r#"{"id":"u7","act":"send","as":{"seat":"agent/bo"},"declared":["ana"],"content":"hi"}"#, "a seat is written `<role>/<key>`, which `ana` is not".to_owned()),
        (r#"{"id":"u8","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana",["deadline","90s"]],"content":"hi"}"#, send_form.to_owned()),
        (r#"{"id":"u9","act":"rule","as":"owner","declared":["agent",["scope","region"]]}"#, "the machine reads a `rule` that states the role it declares, then `eligible`, which is `any` or the list of the principals it admits, `lease`, which is `none`, `match`, which is `exact` or `prefix`, and `scope`, which is `key`, each where it states one; or the pair `limit` alone, a list of pairs of a line of §6.7 and its value, a text in the line's form, in the order the owner sets them, each value before the pairs and the pairs in the order of their names; it reads no other form".to_owned()),
        (r#"{"id":"v3","act":"rule","as":"owner","declared":[["limit",[["limit for a pair","200"]]]]}"#, "`limit for a pair` takes a count in a window, as `20/24h`, which `200` is not".to_owned()),
        (r#"{"id":"v4","act":"rule","as":"owner","declared":[["limit",[["turns","2h"]]]]}"#, "`turns` is a line that nothing enforces yet: one by the clock, or the spend on wakes".to_owned()),
        (r#"{"id":"v1","act":"send","as":{"seat":"agent/bo"},"capacity":{"seat":"lock/r"},"declared":["agent/ana"],"content":"hi"}"#, "the machine reads no act from the wire that names a capacity".to_owned()),
        (r#"{"id":"v2","act":"cancel","as":{"seat":"agent/bo"},"generation":"3","declared":[["task","t1"]]}"#, "the machine reads no act from the wire that states the generation it read".to_owned()),
    ];

    for (line, said) in stops {
        let by = if line.contains(r#""as":"owner""#) {
            "owner"
        } else {
            "bo"
        };
        assert_eq!(
            spoken(&world, by, line),
            Err(Failed::NotBuilt(said)),
            "{line}"
        );
    }
    assert_eq!(world.ledger().len(), 2);
}

/// An act that a driving adapter made, holding a whole number past ±9007199254740991, which the
/// wire's reader refuses and so no line carries, is refused as the reader refuses it, `malformed`,
/// before anything else of it is read, naming the number the reader names first, and writes nothing.
///
/// Scenario: through the machine of a space with the journey's lines, the owner's `rule` of the
/// role `agent` and bo's registration land; then bo makes, each made as an adapter makes an act it
/// read from no line: a send to `agent/ana` whose content holds 9007199254740992 in an object; the
/// same send stating a pair the machine does not read, `copies`; a `cancel` of `t1` stating the
/// pair `amount`, -9223372036854775808, the least of 64 bits, and no content; and a send whose
/// content holds -9007199254740992 and that states 18446744073709551615 beside its seat.
///
/// Expected behavior:
/// - each is refused `malformed`, by no guard, saying what the wire's reader says of the number:
///   9007199254740992, whatever form the act states; -9223372036854775808; and the content's,
///   -9007199254740992, which the reader judges before what the act states;
/// - the ledger holds the two entries that landed before them, and nothing else.
#[test]
fn an_act_made_with_a_number_the_wire_s_reader_refuses_is_refused_as_the_reader_refuses_it() {
    let mut world = World::new("spoken-malformed", lines());
    world.act("owner", None, declare()).unwrap();
    world.act("bo", None, register("bo")).unwrap();
    let made = |word: ActName, declared: Value, content: Option<Value>| {
        let mut act = Act::new(who("m1"), word, MadeAs::Seat(who("agent/bo")));
        act.declared = serde_json::from_value(declared).unwrap();
        act.content = content.map(Content::new);
        act
    };
    let past = json!({ "count": 9_007_199_254_740_992_u64 });
    let acts: [(Act, &str); 4] = [
        (
            made(ActName::Send, json!(["agent/ana"]), Some(past.clone())),
            "9007199254740992",
        ),
        (
            made(
                ActName::Send,
                json!(["agent/ana", ["copies", "2"]]),
                Some(past),
            ),
            "9007199254740992",
        ),
        (
            made(
                ActName::Cancel,
                json!([["amount", i64::MIN], ["task", "t1"]]),
                None,
            ),
            "-9223372036854775808",
        ),
        (
            made(
                ActName::Send,
                json!(["agent/ana", u64::MAX]),
                Some(json!([-9_007_199_254_740_992_i64])),
            ),
            "-9007199254740992",
        ),
    ];

    for (act, number) in acts {
        let said = format!(
            "the number `{number}` is a whole number past ±9007199254740991, which travels as a string"
        );
        let refusal = Refusal::malformed(&Text::new(&said).unwrap());
        let acted = answered(world.machine.act(&who("bo"), &BTreeMap::new(), &act));
        assert_eq!(
            acted,
            Ok(Acted::Refused {
                refusal,
                rule: None
            }),
            "{act:?}"
        );
    }
    assert_eq!(world.ledger().len(), 2);
}

/// An act other than a send that asks for a wake stops as not built, in its own words, where the
/// same act asking none is read; a send that asks for one is read.
///
/// Scenario: bo's `cancel` of `t1`, bo's `take` of `agent/bo` and the owner's `rule` of the role
/// `agent`, each with the wire's `wake: true` and each without it; and bo's send to `agent/ana`
/// asking for a wake (§8.4, rule 7: a send asks for a wake, and no other act does).
///
/// Expected behavior:
/// - each of the three that asks for a wake stops as not built, naming its act and saying that
///   only a send asks for one;
/// - each of them without it is read, and so is the send.
#[test]
fn an_act_other_than_a_send_that_asks_for_a_wake_stops_as_not_built() {
    let acts = [
        (
            "bo",
            "cancel",
            r#""as":{"seat":"agent/bo"},"declared":[["task","t1"]]"#,
        ),
        (
            "bo",
            "take",
            r#""as":{"seat":"agent/bo"},"declared":["agent/bo"]"#,
        ),
        ("owner", "rule", r#""as":"owner","declared":["agent"]"#),
    ];

    for (by, word, rest) in acts {
        let asking = format!(r#"{{"id":"w1","act":"{word}",{rest},"wake":true}}"#);
        let quiet = format!(r#"{{"id":"w2","act":"{word}",{rest}}}"#);
        let stop =
            format!("a wake asked by a `{word}`, where only a send asks for one (§8.4, rule 7)");
        assert_eq!(read(by, &asking), Err(Failed::NotBuilt(stop)), "{asking}");
        assert!(read(by, &quiet).is_ok(), "{quiet}");
    }
    let send = r#"{"id":"w3","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana"],"content":"hi","wake":true}"#;
    assert!(read("bo", send).is_ok(), "{send}");
}

/// Each act's form the wire publishes is the one the machine reads: each example of it is read,
/// and each example of a form it does not read stops as not built, naming that form.
///
/// Scenario: the wire's forms of what an act states, one for each act the machine reads from the
/// wire, each with its form in words, examples of it and examples of forms it does not read; each
/// example read as made by its act's maker, the owner where it is made as `"owner"` and bo
/// otherwise.
///
/// Expected behavior:
/// - each example of a form is read as a kernel's act;
/// - each example of a form not read stops as not built, saying the machine reads the act in the
///   form the wire's words give, and no other;
/// - the forms are nine, one for each act the machine reads.
#[test]
fn each_act_s_form_the_wire_publishes_is_the_one_the_machine_reads() {
    let forms: Vec<Value> = serde_json::from_str(wire::ACT_FORMS).unwrap();
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    let maker = |line: &str| {
        if line.contains(r#""as":"owner""#) {
            "owner"
        } else {
            "bo"
        }
    };

    for form in &forms {
        let (word, words) = (text(&form["act"]), text(&form["form"]));
        let stop = format!(
            "the machine reads a `{word}` that states {words}, each value before the pairs and the pairs in the order of their names; it reads no other form"
        );
        for valid in form["valid"].as_array().unwrap() {
            let line = text(valid);
            assert!(read(maker(&line), &line).is_ok(), "{line}");
        }
        for invalid in form["invalid"].as_array().unwrap() {
            let line = text(&invalid["example"]);
            assert_eq!(
                read(maker(&line), &line),
                Err(Failed::NotBuilt(stop.clone())),
                "{line}"
            );
        }
    }
    assert_eq!(forms.len(), 9);
}
