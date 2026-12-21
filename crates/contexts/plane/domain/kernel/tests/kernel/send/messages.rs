// SPDX-License-Identifier: Apache-2.0
//! The guards on messages that count what is said (§6.7, §8.1): the rate and the burst, which
//! count what one principal says, once for each party it reaches, and the limit for a pair, which
//! counts the exchanges between the seat an act is made as and the party it is sent to, in either
//! direction. A message counts when its act is admitted, gated or not; an answer counts against
//! none of them. Each is met after repeats and before the caps, in that order, by a send, an ask,
//! an addition to an ask, a joined message and an amendment's message.

use munus_kernel::acts::{Answering, Asking, Stated, Taking};
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::ask::{Addition, Answer, Member};
use munus_kernel::saying::send::Send;
use munus_kernel::shape::ledger::{Appended, Digest, Grouped, Id, Measure, Outcome, Time};
use munus_kernel::shape::machine::{Refusal, Values};
use munus_kernel::shape::parties::Party;
use munus_kernel::shape::rules::Clause;
use munus_kernel::shape::saying::ClosingRule;

use crate::saying::acts::{AGENTS, by, send};
use crate::saying::joined::about;
use crate::saying::world::{Came, World};
use crate::send::ask::{asking, members, stated};
use crate::send::selection::{repeated, ruled, seats, selected};
use crate::talk::{kinds, line, lined, name, per, principal, seat};

/// A space of the agents ana, bo, cy and di, ana and bo binding `review/space`, two places, under
/// `lines`.
fn world(lines: Vec<Clause>) -> World {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    world.lines = lines;
    world
}

/// A send of `content` to the agent `to`.
fn to(point: &str, content: &str) -> Stated {
    Stated::Send(Send {
        content: Digest(content.to_owned()),
        ..send(&seat("agent", point), Vec::new())
    })
}

/// A send of `content` to `review/space`, in `copies` copies.
fn copied(content: &str, copies: u32) -> Stated {
    Stated::Send(Send {
        content: Digest(content.to_owned()),
        copies,
        ..send(&seat("review", "space"), Vec::new())
    })
}

/// What a message said by `who`, reaching `reach` parties, appends: `reach` to its principal's
/// group of the rate and of the burst, and 1 to each pair of `pairs`, two seats in their order.
pub(crate) fn said(who: &str, reach: i64, pairs: &[(&str, &str)]) -> Vec<Appended> {
    let measure = |guard: &str| Measure { name: name(guard) };
    let party = |path: &str| {
        let (role, point) = path.split_once('/').unwrap();
        Grouped::Party(Party::Seat(seat(role, point)))
    };
    let mut appended: Vec<Appended> = ["rate", "burst"]
        .into_iter()
        .map(|guard| Appended {
            measure: measure(guard),
            group: vec![Grouped::Principal(principal(who))],
            amount: reach,
        })
        .collect();
    appended.extend(pairs.iter().map(|(one, other)| Appended {
        measure: measure("limit for a pair"),
        group: vec![party(one), party(other)],
        amount: 1,
    }));
    appended
}

/// The refusal of a message past the guard `guard`, with its code, at its line of `count` in
/// `window` seconds, which admits the message from `until`, where a wait does.
pub(crate) fn past(guard: &str, (count, window): (u32, u64), until: Option<u64>) -> Refusal {
    let code = if guard == "limit for a pair" {
        "pair"
    } else {
        guard
    };
    Refusal {
        values: Values::Past {
            line: per(count, window),
            until: until.map(Time),
        },
        ..ruled(code, guard)
    }
}

/// Returns whether an act came to be admitted.
fn admitted(came: &Came) -> bool {
    matches!(came, Ok(Ok(_)))
}

/// The rate refuses a message past its line in its window, and a message said before the window
/// no longer counts; a refused act counts nothing.
///
/// Scenario: under the rate's line of 2 a minute alone, ana sends `a` to bo and `b` to cy at 0,
/// `c` to di at 30, and `d` to di at 60, when `a` and `b` were said a minute before (§6.7: "30
/// messages in the last hour, a 31st refused", the window less than its length before).
///
/// Expected behavior:
/// - `a` and `b` are admitted, and `a`'s verdict appends 1 to ana's rate and burst and 1 to the pair
///   of `agent/ana` and `agent/bo`;
/// - `c` is refused `rate`, under the guard `rate`;
/// - `d` is admitted: `a` and `b` are out of the window, and `c`, refused, never counted.
#[test]
fn the_rate_refuses_a_message_past_its_line_in_its_window_and_a_refused_one_counts_nothing() {
    let mut world = world(vec![lined("rate", per(2, 60))]);

    let a = by(&mut world, "ana", to("bo", "a"));
    let b = by(&mut world, "ana", to("cy", "b"));
    world.now = Time(30);
    let c = by(&mut world, "ana", to("di", "c"));
    world.now = Time(60);
    let d = by(&mut world, "ana", to("di", "d"));

    match &a {
        Ok(Ok(verdict)) => assert_eq!(
            verdict.measures,
            said("ana", 1, &[("agent/ana", "agent/bo")])
        ),
        other => panic!("not admitted: {other:?}"),
    }
    assert!(admitted(&b), "{b:?}");
    assert_eq!(c, Ok(Err(past("rate", (2, 60), Some(60)))));
    assert!(admitted(&d), "{d:?}");
}

/// A refusal by the rate says its line, and from when the guard that refused admits the message:
/// read from what its author's own principal said, and never from another party's messages.
///
/// Scenario: under the rate's line of 2 a minute alone, ana sends to bo at 0 and 20, and cy, another
/// principal, to bo at 10 and 25; ana sends to di at 30 (§6.7, §8.3).
///
/// Expected behavior:
/// - ana's send at 30 is refused `rate` at its line, admitted from 60, when her own first leaves the
///   window; counting cy's would have said 80.
#[test]
fn a_refusal_says_from_when_its_guard_admits_reading_no_other_party_s_messages() {
    let mut rated = world(vec![lined("rate", per(2, 60))]);
    let at = |world: &mut World, (time, who, point): (u64, &str, &str)| {
        world.now = Time(time);
        by(world, who, to(point, &format!("{who} at {time}")))
    };

    for said in [
        (0, "ana", "bo"),
        (10, "cy", "bo"),
        (20, "ana", "bo"),
        (25, "cy", "bo"),
    ] {
        assert!(admitted(&at(&mut rated, said)), "{said:?}");
    }
    let rate = at(&mut rated, (30, "ana", "di"));

    assert_eq!(rate, Ok(Err(past("rate", (2, 60), Some(60)))));
}

/// A pair's refusal says its line and no second, though a send its author may not read is in its
/// window, whether the send it refuses is to one seat or to a selection: when the window frees
/// would tell when the other party made it.
///
/// Scenario: under a pair's line of 1 a day alone, and a charter that gates a send on cy's
/// approval, bo sends to ana at 100, then, in another world, at 4321; each waits gated, which ana
/// may not read while it waits (§8.3). With the gate gone, ana sends to bo at 5000 (§6.7: a gated
/// message counts when it is admitted), then to a selection of bo and di, which counts in two
/// pairs, bo's full.
///
/// Expected behavior:
/// - each of bo's sends is admitted gated;
/// - ana's send, and then her selection, are each refused `pair` at its line, with no `until` in
///   either world: a second would have been 86500 or 90721, a day after bo's gated send.
#[test]
fn a_pair_s_refusal_says_no_second_with_a_gated_send_its_author_may_not_read_in_its_window() {
    for made in [100, 4_321] {
        let mut world = world(vec![lined("limit for a pair", per(1, 86_400))]);
        world.charter = vec![crate::time::waits::gating(&["cy"])];
        world.now = Time(made);
        let gated = by(&mut world, "bo", to("ana", "gated"));
        world.charter = Vec::new();
        world.now = Time(5_000);
        let refused = by(&mut world, "ana", to("bo", "hello"));
        let selection = by(
            &mut world,
            "ana",
            selected(&seats(&["bo", "di"]), None, 0, None),
        );

        let outcome = match &gated {
            Ok(Ok(verdict)) => verdict.act.as_ref().map(|entry| entry.outcome).ok(),
            Ok(Err(_)) | Err(_) => None,
        };
        assert_eq!(outcome, Some(Outcome::Gated), "{gated:?}");
        for refused in [refused, selection] {
            assert_eq!(
                refused,
                Ok(Err(past("limit for a pair", (1, 86_400), None))),
                "{made}"
            );
        }
    }
}

/// With the defaults, a selection of more than ten addresses is refused by the burst, and one of
/// ten is not.
///
/// Scenario: under the default lines of the guards on messages, the rate's 30 an hour, the burst's
/// 10 a minute and a pair's 20 a day, ana sends to a selection of eleven seats, then to one of ten
/// (§4.7, §6.7: "a selection of 11, refused (`burst`)").
///
/// Expected behavior:
/// - the selection of eleven is refused `burst`, under the guard `burst`;
/// - the selection of ten is admitted, appending 10 to ana's rate and burst and 1 to her pair with
///   each address.
#[test]
fn with_the_defaults_a_selection_of_eleven_is_refused_by_the_burst_and_one_of_ten_is_not() {
    let mut world = world(["rate", "burst", "limit for a pair"].map(line).to_vec());
    let points: Vec<String> = (0..11).map(|n| format!("s{n:02}")).collect();
    let all: Vec<&str> = points.iter().map(String::as_str).collect();

    let eleven = by(&mut world, "ana", selected(&seats(&all), None, 0, None));
    let ten = by(
        &mut world,
        "ana",
        selected(&seats(&all[..10]), None, 0, None),
    );

    assert_eq!(eleven, Ok(Err(past("burst", (10, 60), None))));
    let pairs: Vec<(String, String)> = all[..10]
        .iter()
        .map(|point| ("agent/ana".to_owned(), format!("agent/{point}")))
        .collect();
    let pairs: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(one, other)| (one.as_str(), other.as_str()))
        .collect();
    match &ten {
        Ok(Ok(verdict)) => assert_eq!(verdict.measures, said("ana", 10, &pairs)),
        other => panic!("not admitted: {other:?}"),
    }
}

/// The rate and the burst count each copy; the limit for a pair counts copies to one seat once.
///
/// Scenario: under the rate's line of 2 an hour alone, ana sends `a` to `review/space` in two
/// copies, then `b` to bo. Apart, under a pair's line of 1 a day alone, ana sends `a` to
/// `review/space` in two copies, then `b` to it (§6.7: "a limit for a pair of 1, 3 copies to one
/// seat, then another send: the copies count once; the next send refused (`pair`)"; the seat has
/// two places).
///
/// Expected behavior:
/// - under the rate, the copies are admitted, and `b` is refused `rate`;
/// - under the pair's line, the copies are admitted, appending 1 to the pair, and `b` is refused
///   `pair`, under the guard `limit for a pair`.
#[test]
fn the_rate_counts_each_copy_and_a_pair_counts_copies_to_one_seat_once() {
    let mut rated = world(vec![lined("rate", per(2, 3_600))]);
    let mut paired = world(vec![lined("limit for a pair", per(1, 86_400))]);

    let copies = by(&mut rated, "ana", copied("a", 2));
    let after = by(&mut rated, "ana", to("bo", "b"));
    let paired_copies = by(&mut paired, "ana", copied("a", 2));
    let next = by(&mut paired, "ana", copied("b", 1));

    assert!(admitted(&copies), "{copies:?}");
    assert_eq!(after, Ok(Err(past("rate", (2, 3_600), Some(3_600)))));
    match &paired_copies {
        Ok(Ok(verdict)) => assert_eq!(
            verdict.measures,
            said("ana", 2, &[("agent/ana", "review/space")])
        ),
        other => panic!("not admitted: {other:?}"),
    }
    assert_eq!(next, Ok(Err(past("limit for a pair", (1, 86_400), None))));
}

/// The limit for a pair counts the exchanges between two seats in either direction, and no other
/// pair.
///
/// Scenario: under a pair's line of 1 a day alone, ana sends `a` to bo; bo sends `b` to ana; bo
/// sends `c` to cy (§6.7: "in either direction").
///
/// Expected behavior:
/// - ana's is admitted;
/// - bo's to ana is refused `pair`: it is the same pair;
/// - bo's to cy is admitted: another pair.
#[test]
fn a_pair_counts_its_exchanges_in_either_direction_and_no_other_pair() {
    let mut world = world(vec![lined("limit for a pair", per(1, 86_400))]);

    let first = by(&mut world, "ana", to("bo", "a"));
    let back = by(&mut world, "bo", to("ana", "b"));
    let other = by(&mut world, "bo", to("cy", "c"));

    assert!(admitted(&first), "{first:?}");
    assert_eq!(back, Ok(Err(past("limit for a pair", (1, 86_400), None))));
    assert!(admitted(&other), "{other:?}");
}

/// The guards on messages come after repeats, in the order the rate, the burst, the limit for a
/// pair, each refusing alone.
///
/// Scenario: in four spaces, each with the repeats guard's line, ana sends `a` to bo, then: `a` to
/// bo again, under lines of 1 of the rate, the burst and a pair; `b` to bo under the same lines;
/// `b` to bo under the burst's and a pair's; and `b` to bo under a pair's alone (§8.1: "the guards
/// on messages, repeats, the rate, the burst and the limit for a pair, in that order").
///
/// Expected behavior:
/// - the same message again is refused `repeat`, naming `agent/bo`, of a count of 1;
/// - the next is refused `rate`, then `burst`, then `pair`, as the earlier lines are dropped.
#[test]
fn the_guards_on_messages_come_after_repeats_in_the_order_rate_burst_pair() {
    let rate = lined("rate", per(1, 3_600));
    let burst = lined("burst", per(1, 60));
    let pair = lined("limit for a pair", per(1, 86_400));
    let after = |lines: Vec<Clause>, content: &str| {
        let mut all = vec![line("repeats")];
        all.extend(lines);
        let mut world = world(all);
        world.must("ana", Some(seat("agent", "ana")), to("bo", "a"));
        by(&mut world, "ana", to("bo", content))
    };

    let refused = [
        after(vec![rate.clone(), burst.clone(), pair.clone()], "a"),
        after(vec![rate, burst.clone(), pair.clone()], "b"),
        after(vec![burst, pair.clone()], "b"),
        after(vec![pair], "b"),
    ];

    assert_eq!(
        refused,
        [
            Ok(Err(repeated(seat("agent", "bo"), 1))),
            Ok(Err(past("rate", (1, 3_600), Some(3_600)))),
            Ok(Err(past("burst", (1, 60), Some(60)))),
            Ok(Err(past("limit for a pair", (1, 86_400), None))),
        ]
    );
}

/// An ask counts once for each member of its expected set against the rate, and once against its
/// pair with the seat it is to; an addition counts each member it adds.
///
/// Scenario: under the rate's line of 2 an hour alone, ana asks bo expecting cy, di and ed; then
/// expecting cy and di; then adds bo to that ask. Apart, under a pair's line of 1 a day alone, ana
/// asks bo expecting cy and di, then sends `a` to bo (§4.7, §6.7: "each member of an ask's expected
/// set, a member added later when it is added").
///
/// Expected behavior:
/// - the ask of three is refused `rate`; the ask of two is admitted, appending 2 to the rate and 1
///   to the pair of `agent/ana` and `agent/bo`; the addition is refused `rate`;
/// - under the pair's line, the ask is admitted and the send to bo refused `pair`.
#[test]
fn an_ask_counts_each_expected_member_against_the_rate_and_once_against_its_pair() {
    let ask = |points: &[&str]| {
        stated(asking(
            &seat("agent", "bo"),
            &members(points),
            ClosingRule::One,
        ))
    };
    let mut rated = world(vec![lined("rate", per(2, 3_600))]);
    let mut paired = world(vec![lined("limit for a pair", per(1, 86_400))]);

    let three = by(&mut rated, "ana", ask(&["cy", "di", "ed"]));
    let two = by(&mut rated, "ana", ask(&["cy", "di"]));
    let added = by(
        &mut rated,
        "ana",
        Stated::Ask(Asking::Addition(Addition {
            set: Id("set-1".to_owned()),
            members: vec![Member::Seat(seat("agent", "bo"))],
        })),
    );
    let asked = by(&mut paired, "ana", ask(&["cy", "di"]));
    let sent = by(&mut paired, "ana", to("bo", "a"));

    assert_eq!(three, Ok(Err(past("rate", (2, 3_600), None))));
    match &two {
        Ok(Ok(verdict)) => assert_eq!(
            verdict.measures,
            said("ana", 2, &[("agent/ana", "agent/bo")])
        ),
        other => panic!("not admitted: {other:?}"),
    }
    assert_eq!(added, Ok(Err(past("rate", (2, 3_600), Some(3_600)))));
    assert!(admitted(&asked), "{asked:?}");
    assert_eq!(sent, Ok(Err(past("limit for a pair", (1, 86_400), None))));
}

/// An addition counts once against the pair of the asker's seat with itself, and an ask meets the
/// limit for a pair as a send does; an addition admitted appends each member it adds to the rate
/// and the burst, and one to that pair.
///
/// Scenario: under a pair's line of 1 a day alone, ana asks bo expecting cy, sends `a` to her own
/// seat, then adds di to her ask. Apart, under the same line, ana sends `a` to bo, then asks bo
/// expecting cy. Apart, with no line, ana asks bo expecting cy and adds di (§4.7, §6.7; the
/// reference model's `add_to_ask`, which counts the pair of the asker's seat and itself).
///
/// Expected behavior:
/// - the first ask and the send to her own seat are admitted, and the addition is refused `pair`;
/// - the ask after the send to bo is refused `pair`;
/// - with no line, the addition appends 1 to ana's rate and burst and 1 to the pair of `agent/ana`
///   and itself, grouped by that one seat.
#[test]
fn an_addition_counts_the_asker_s_seat_paired_with_itself_and_an_ask_meets_its_pair() {
    let pair = || world(vec![lined("limit for a pair", per(1, 86_400))]);
    let ask = || {
        stated(asking(
            &seat("agent", "bo"),
            &members(&["cy"]),
            ClosingRule::One,
        ))
    };
    let add = || {
        Stated::Ask(Asking::Addition(Addition {
            set: Id("set-1".to_owned()),
            members: vec![Member::Seat(seat("agent", "di"))],
        }))
    };
    let mut adding = pair();
    let mut asking_after = pair();
    let mut unlined = world(Vec::new());

    let asked = by(&mut adding, "ana", ask());
    let to_herself = by(&mut adding, "ana", to("ana", "a"));
    let added = by(&mut adding, "ana", add());
    asking_after.must("ana", Some(seat("agent", "ana")), to("bo", "a"));
    let after = by(&mut asking_after, "ana", ask());
    unlined.must("ana", Some(seat("agent", "ana")), ask());
    let appended = by(&mut unlined, "ana", add());

    assert!(admitted(&asked), "{asked:?}");
    assert!(admitted(&to_herself), "{to_herself:?}");
    let a_day = past("limit for a pair", (1, 86_400), None);
    assert_eq!(added, Ok(Err(a_day.clone())));
    assert_eq!(after, Ok(Err(a_day)));
    let mut herself = said("ana", 1, &[]);
    herself.push(Appended {
        measure: Measure {
            name: name("limit for a pair"),
        },
        group: vec![Grouped::Party(Party::Seat(seat("agent", "ana")))],
        amount: 1,
    });
    match &appended {
        Ok(Ok(verdict)) => assert_eq!(verdict.measures, herself),
        other => panic!("not admitted: {other:?}"),
    }
}

/// An ask counts its expected members against the rate, and not its escalation.
///
/// Scenario: under the rate's line of 2 an hour alone, ana asks bo expecting cy and di, with the
/// escalation `agent/ana` (§4.7, §6.7: "each member of an ask's expected set").
///
/// Expected behavior:
/// - the ask is admitted, appending 2 to ana's rate and burst and 1 to the pair of `agent/ana` and
///   `agent/bo`: had its escalation counted, it would be past the line.
#[test]
fn an_ask_counts_its_expected_members_and_not_its_escalation() {
    let mut world = world(vec![lined("rate", per(2, 3_600))]);
    let mut ask = asking(
        &seat("agent", "bo"),
        &members(&["cy", "di"]),
        ClosingRule::One,
    );
    ask.escalation = members(&["ana"]);

    let asked = by(&mut world, "ana", stated(ask));

    match &asked {
        Ok(Ok(verdict)) => assert_eq!(
            verdict.measures,
            said("ana", 2, &[("agent/ana", "agent/bo")])
        ),
        other => panic!("not admitted: {other:?}"),
    }
}

/// An amendment admitted appends what its message says: one to its sender's rate and burst, and
/// one to the pair of its seat and the task's address.
///
/// Scenario: with no line, ana sends `x` to bo, opening `task-1`, then amends its deadline to a
/// later one (§6.7; §7: an amendment leaves a message).
///
/// Expected behavior:
/// - the amendment is admitted, appending 1 to ana's rate and burst and 1 to the pair of
///   `agent/ana` and `agent/bo`.
#[test]
fn an_amendment_admitted_appends_what_its_message_says() {
    let mut world = world(Vec::new());
    world.must("ana", Some(seat("agent", "ana")), to("bo", "x"));

    let amended = by(
        &mut world,
        "ana",
        Stated::Amend(Amend {
            task: Id("task-1".to_owned()),
            deadline: Time(9_999_999),
        }),
    );

    match &amended {
        Ok(Ok(verdict)) => assert_eq!(
            verdict.measures,
            said("ana", 1, &[("agent/ana", "agent/bo")])
        ),
        other => panic!("not admitted: {other:?}"),
    }
}

/// An answer counts against none of the guards on messages.
///
/// Scenario: under the rate's line of 1 an hour alone, ana asks bo expecting cy; cy answers; then
/// cy sends `a` to di (§6.7: "an answer counts against none of them").
///
/// Expected behavior:
/// - the ask, the answer and cy's send are each admitted: had the answer counted, cy's send would
///   be past the line.
#[test]
fn an_answer_counts_against_none_of_the_guards_on_messages() {
    let mut world = world(vec![lined("rate", per(1, 3_600))]);
    let ask = stated(asking(
        &seat("agent", "bo"),
        &members(&["cy"]),
        ClosingRule::One,
    ));

    let asked = by(&mut world, "ana", ask);
    let answered = by(
        &mut world,
        "cy",
        Stated::Answer(Answering::Set(Answer {
            set: Id("set-1".to_owned()),
            kind: name("answer"),
        })),
    );
    let sent = by(&mut world, "cy", to("di", "a"));

    for came in [&asked, &answered, &sent] {
        assert!(admitted(came), "{came:?}");
    }
}

/// An amendment's message and a joined message each count once against the rate and the burst and
/// against their pair, and refuse past them.
///
/// Scenario: under a pair's line of 2 a day alone, ana sends `x` to bo, opening `task-1`; bo takes
/// it and says about it to ana, a joined message; ana amends its deadline. Apart, under the burst's line of 1 a
/// minute alone, ana sends `x` to bo and amends its deadline (§4.3, §6.7: "joined messages
/// included"; §7: an amendment leaves a message).
///
/// Expected behavior:
/// - the joined message is admitted, appending 1 to bo's rate and burst and to the pair of
///   `agent/ana` and `agent/bo`;
/// - the amendment is refused `pair`, the pair holding the send and the joined message;
/// - under the burst, the amendment is refused `burst`.
#[test]
fn an_amendment_s_message_and_a_joined_message_count_once_and_refuse_past_a_line() {
    let amend = || {
        Stated::Amend(Amend {
            task: Id("task-1".to_owned()),
            deadline: Time(9_999_999),
        })
    };
    let mut paired = world(vec![lined("limit for a pair", per(2, 86_400))]);
    let mut bursting = world(vec![lined("burst", per(1, 60))]);

    paired.must("ana", Some(seat("agent", "ana")), to("bo", "x"));
    paired.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(Id("task-1".to_owned()))),
    );
    let joined = by(
        &mut paired,
        "bo",
        Stated::Send(about(&seat("agent", "ana"), "task-1")),
    );
    let amended = by(&mut paired, "ana", amend());
    bursting.must("ana", Some(seat("agent", "ana")), to("bo", "x"));
    let burst = by(&mut bursting, "ana", amend());

    match &joined {
        Ok(Ok(verdict)) => assert_eq!(
            verdict.measures,
            said("bo", 1, &[("agent/ana", "agent/bo")])
        ),
        other => panic!("not admitted: {other:?}"),
    }
    assert_eq!(
        amended,
        Ok(Err(past("limit for a pair", (2, 86_400), None)))
    );
    assert_eq!(burst, Ok(Err(past("burst", (1, 60), Some(60)))));
}

/// A gated send counts when it is admitted, gated.
///
/// Scenario: under the rate's line of 1 an hour and a charter's clause that gates a send on an
/// approval, ana sends `a` to bo, which waits; then, with the clause gone, she sends `b` to cy
/// (§5, §6.7: "when its act is admitted, gated or not").
///
/// Expected behavior:
/// - the first is admitted, gated;
/// - the second is refused `rate`.
#[test]
fn a_gated_send_counts_when_it_is_admitted() {
    let mut world = world(vec![lined("rate", per(1, 3_600))]);
    world.charter = vec![crate::time::waits::gating(&[])];

    let gated = by(&mut world, "ana", to("bo", "a"));
    world.charter = Vec::new();
    let next = by(&mut world, "ana", to("cy", "b"));

    match &gated {
        Ok(Ok(verdict)) => assert_eq!(
            verdict.act.as_ref().map(|entry| entry.outcome),
            Ok(munus_kernel::shape::ledger::Outcome::Gated)
        ),
        other => panic!("not admitted: {other:?}"),
    }
    assert_eq!(next, Ok(Err(past("rate", (1, 3_600), Some(3_600)))));
}

/// A selection reads the sum of each of its pairs in one round, before it compares any.
///
/// Scenario: under a pair's line of 1 a day alone, ana's send to the selection of `agent/bo`,
/// `agent/cy` and `agent/di`, its rounds as it is decided (§8.1: the reads a decision rests on are
/// named together).
///
/// Expected behavior:
/// - one round asks for the three pairs' sums, `Sum Sum Sum`, and no other round asks for a sum.
#[test]
fn a_selection_reads_the_sum_of_each_of_its_pairs_in_one_round() {
    let world = world(vec![lined("limit for a pair", per(1, 86_400))]);

    let rounds = world.rounds(
        "ana",
        Some(seat("agent", "ana")),
        selected(&seats(&["bo", "cy", "di"]), None, 0, None),
    );

    let sums: Vec<String> = kinds(&rounds)
        .into_iter()
        .filter(|round| round.contains("Sum"))
        .collect();
    assert_eq!(sums, ["Sum Sum Sum"]);
}
