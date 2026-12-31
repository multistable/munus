// SPDX-License-Identifier: Apache-2.0
//! The owner's lines of §6.7 through the machine: a limit for a pair the owner raises lets the
//! 21st message land, where the default refuses it; a line set lower refuses the next send at
//! once; a name §6.7 does not hold refused `undeclared` with the nearest names; a limit by another
//! principal than the owner refused; a line the host's settings set refused by hand,
//! `limit_chartered`, where one they leave out lands; and a start's limits made to stand, kept,
//! changed and named, as a start's roles are. The wire's list of the lines an owner sets and the
//! kernel's guards are held together both ways.

use kernel::acts::Stated;
use kernel::acts::rule::{Limited as Named, Rule};
use kernel::rules::guards::{self, Guard};
use kernel::shape::ledger::Time;
use kernel::shape::machine::Values;
use kernel::shape::rules::{Bound, Line as KernelLine};
use munus_machine::speak::{Change, Extra, Limited, Line, LineChanged};
use munus_machine::{Admission, Failed, Standing};
use wire::{Act, Text};

use crate::space::{World, agent, answered, declare, made, name, principal, register, send};

/// The owner's limit setting each of `lines`, a name and its bound, in their order.
fn limit(lines: &[(&str, Bound)]) -> Stated {
    Stated::Rule(Rule::Limit {
        lines: (lines.iter())
            .map(|(line, bound)| Named::Line {
                name: name(line),
                line: KernelLine {
                    bound: bound.clone(),
                },
            })
            .collect(),
    })
}

/// A count of `count` in a window of `seconds`.
const fn per(count: u32, seconds: u64) -> Bound {
    Bound::PerWindow {
        count,
        window: Time(seconds),
    }
}

/// A space with the lines at their defaults, `agent` declared, and ana and bo in their seats.
fn seated(name: &str) -> World {
    let mut world = World::new(name, Standing::defaults());
    for (who, stated) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(
            matches!(world.act(who, None, stated), Ok(Admission::Landed { .. })),
            "{who}'s act did not land"
        );
    }
    world
}

/// The code and the rule a refused act carries, where it was refused.
fn refused(came: &Result<Admission, Failed>) -> Option<(String, Option<String>)> {
    match came {
        Ok(Admission::Refused { verdict, .. }) => verdict.act.as_ref().err().map(|refusal| {
            (
                refusal.code.0.clone(),
                refusal.rule.clone().map(|rule| rule.0),
            )
        }),
        _ => None,
    }
}

/// ana's `count` messages to bo, each its own, in one minute; what the last came to.
fn sends(world: &mut World, count: u32) -> Vec<Result<Admission, Failed>> {
    (1..=count)
        .map(|k| {
            world.act(
                "ana",
                Some(agent("ana")),
                send(agent("bo"), &format!("message {k}")),
            )
        })
        .collect()
}

/// With the owner's limit for a pair at 100 a day, the 21st message between two parties lands;
/// with the default's 20, it is refused `pair`.
///
/// Scenario: two spaces with the lines at their defaults, `agent` declared and ana and bo in
/// their seats; in each, the owner raises the rate and the burst to 100, and in the first also
/// the limit for a pair to 100 in a day; then ana sends bo 21 messages, each its own.
///
/// Expected behavior:
/// - both limits land;
/// - in the first, every message lands;
/// - in the second, the first 20 land and the 21st is refused `pair`, under `limit for a pair`.
#[test]
fn with_the_owner_s_limit_for_a_pair_the_21st_message_lands_and_with_none_it_is_refused() {
    let mut raised = seated("limits-raised");
    let mut default = seated("limits-default");
    let wide = [("rate", per(100, 3_600)), ("burst", per(100, 60))];
    let mut pair = wide.to_vec();
    pair.push(("limit for a pair", per(100, 86_400)));

    let set = [
        raised.act("owner", None, limit(&pair)),
        default.act("owner", None, limit(&wide)),
    ];
    let lands = sends(&mut raised, 21);
    let stops = sends(&mut default, 21);

    assert!(
        set.iter()
            .all(|came| matches!(came, Ok(Admission::Landed { .. }))),
        "{set:?}"
    );
    assert!(
        lands
            .iter()
            .all(|came| matches!(came, Ok(Admission::Landed { .. }))),
        "{lands:?}"
    );
    assert!(
        stops[..20]
            .iter()
            .all(|came| matches!(came, Ok(Admission::Landed { .. }))),
        "{stops:?}"
    );
    assert_eq!(
        refused(&stops[20]),
        Some(("pair".to_owned(), Some("limit for a pair".to_owned())))
    );
}

/// A line set lower refuses the next send at once, the tasks already open staying open; set
/// higher again, a send lands.
///
/// Scenario: the default space; ana sends bo 5 messages; the owner sets the limit for a pair to 3
/// in a day; ana sends a 6th; the owner sets it to 10; ana sends a 7th.
///
/// Expected behavior:
/// - the 5 land, and both limits land;
/// - the 6th is refused `pair`: the line is read at the send, not at the limit;
/// - the 7th lands;
/// - the ledger holds every task the 5 opened, and no entry ended one.
#[test]
fn a_line_set_lower_refuses_the_next_send_and_ends_no_task() {
    let mut world = seated("limits-lower");
    let five = sends(&mut world, 5);
    let lower = world.act(
        "owner",
        None,
        limit(&[("limit for a pair", per(3, 86_400))]),
    );
    let sixth = world.act("ana", Some(agent("ana")), send(agent("bo"), "sixth"));
    let higher = world.act(
        "owner",
        None,
        limit(&[("limit for a pair", per(10, 86_400))]),
    );
    let seventh = world.act("ana", Some(agent("ana")), send(agent("bo"), "seventh"));

    assert!(
        five.iter()
            .chain([&lower, &higher])
            .all(|came| matches!(came, Ok(Admission::Landed { .. }))),
        "{five:?} {lower:?} {higher:?}"
    );
    assert_eq!(
        refused(&sixth),
        Some(("pair".to_owned(), Some("limit for a pair".to_owned())))
    );
    assert!(
        matches!(seventh, Ok(Admission::Landed { .. })),
        "{seventh:?}"
    );
    let acts: Vec<String> = (world.ledger().iter())
        .map(|entry| format!("{:?}", entry.act))
        .collect();
    assert!(
        !acts
            .iter()
            .any(|act| act.contains("Cancel") || act.contains("Answer")),
        "{acts:?}"
    );
}

/// A limit that names what §6.7 does not hold is refused `undeclared` with the nearest names; a
/// limit by another principal than the owner, made as the owner, lands nothing.
///
/// Scenario: the default space; the owner's limit naming `limit per pair`; then bo's limit, made
/// as the owner, setting the limit for a pair.
///
/// Expected behavior:
/// - the first is refused `undeclared`, its nearest names `limit for a pair` first;
/// - the second is refused, and the ledger holds neither.
#[test]
fn a_name_spec_does_not_hold_and_a_limit_by_another_than_the_owner_are_refused() {
    let mut world = seated("limits-refused");
    let before = world.ledger().len();
    let misspelt = world.act(
        "owner",
        None,
        Stated::Rule(Rule::Limit {
            lines: vec![Named::Unread(name("limit per pair"))],
        }),
    );
    let by_bo = world.act("bo", None, limit(&[("limit for a pair", per(100, 86_400))]));

    let nearest = match &misspelt {
        Ok(Admission::Refused { verdict, .. }) => verdict.act.as_ref().err().map(|refusal| {
            (
                refusal.code.0.clone(),
                match &refusal.values {
                    Values::Nearest(names) => names.first().map(|first| first.0.clone()),
                    Values::None
                    | Values::Missed {
                        address: _,
                        nearest: _,
                    }
                    | Values::Address(_)
                    | Values::Most(_)
                    | Values::Unattended {
                        address: _,
                        count: _,
                    }
                    | Values::Recorded(_)
                    | Values::Left(_)
                    | Values::Holders(_)
                    | Values::Past { line: _, until: _ }
                    | Values::State(_) => None,
                },
            )
        }),
        _ => None,
    };
    assert_eq!(
        nearest,
        Some(("undeclared".to_owned(), Some("limit for a pair".to_owned())))
    );
    assert!(refused(&by_bo).is_some(), "{by_bo:?}");
    assert_eq!(world.ledger().len(), before);
}

/// A limit that sets a line the host's settings set is refused `limit_chartered`, naming the
/// line, and writes nothing; one that sets a line they leave out lands; one under an id the host's
/// charter makes lands.
///
/// Scenario: through a machine whose settings set `rate`, the owner's limit setting `burst` and
/// `rate`, then one setting `burst` alone, then one setting `rate` under the id
/// `charter:<64 digits>:limit:rate:0`.
///
/// Expected behavior:
/// - the first is refused `limit_chartered`, naming `rate`;
/// - the second and the third land.
#[test]
fn a_line_the_charter_sets_is_refused_by_hand_and_one_it_leaves_out_lands() {
    let world = World::new("limits-chartered", Standing::defaults());
    let machine = world.restarted().limiting(vec![name("rate")]);
    let admitted = |id: &str, stated: Stated| {
        answered(machine.admit(
            &principal("owner"),
            &made("owner", None, id, stated),
            b"content",
        ))
    };

    let both = admitted(
        "l1",
        limit(&[("burst", per(20, 60)), ("rate", per(60, 3_600))]),
    );
    let burst = admitted("l2", limit(&[("burst", per(20, 60))]));
    let own = admitted(
        &format!("charter:{}:limit:rate:0", "a".repeat(64)),
        limit(&[("rate", per(60, 3_600))]),
    );

    match &both {
        Ok(Admission::LimitChartered { line }) => assert_eq!(line, &name("rate")),
        other => panic!("{other:?}"),
    }
    assert!(matches!(burst, Ok(Admission::Landed { .. })), "{burst:?}");
    assert!(matches!(own, Ok(Admission::Landed { .. })), "{own:?}");
}

/// The text `words`.
fn text(words: &str) -> Text {
    Text::new(words).unwrap()
}

/// The line `name` at `value`, as a charter sets it, with its `rule`.
fn line(name: &str, value: &str) -> (Line, Act) {
    let act = format!(
        r#"{{"id":"charter","act":"rule","as":"owner","declared":[["limit",[["{name}","{value}"]]]]}}"#
    );
    (
        Line {
            name: text(name),
            value: text(value),
        },
        serde_json::from_str(&act).unwrap(),
    )
}

/// What the machine makes of the charter of digest `digit`'s, setting `lines`.
fn limited(world: &World, digit: &str, lines: &[(Line, Act)]) -> Limited {
    let (said, rules): (Vec<Line>, Vec<Act>) = lines.iter().cloned().unzip();
    let digest = format!("sha256:{}", digit.repeat(64));
    answered(world.machine.limited(&digest, &said, &rules)).unwrap()
}

/// The change to `name` at `value` that the charter of digest `digit`'s made at `revision`.
fn changed(name: &str, value: &str, change: Change, digit: &str, revision: u64) -> LineChanged {
    LineChanged {
        line: line(name, value).0,
        change,
        id: text(&format!(
            "charter:{}:limit:{name}:{revision}",
            digit.repeat(64)
        )),
    }
}

/// A start's limits stand, each by its `rule`, and a second start writes nothing; a changed
/// value is set anew; a line the settings leave out is kept and named; a line set by hand before
/// the settings named it becomes the charter's.
///
/// Scenario: an empty space; the charter `a` setting the limit for a pair to `200/24h` and the
/// rate to `120/1h`; `a` again; the charter `b` setting the limit for a pair to `300/24h` and
/// leaving the rate out; the owner's limit setting the burst to `20/1m` by hand; then the charter
/// `c` setting the burst to `30/1m` and the limit for a pair as `b` does.
///
/// Expected behavior:
/// - `a` declares both lines, read at revision 0, and names no extra;
/// - `a` again changes nothing and writes no entry;
/// - `b` amends the limit for a pair at the revision it read, and names the rate, `120/1h`, kept;
/// - `c` amends the burst, the hand's, and names the rate kept.
#[test]
fn a_start_s_limits_stand_are_kept_changed_and_named() {
    let mut world = World::new("limits-start", Standing::defaults());
    let a = [line("limit for a pair", "200/24h"), line("rate", "120/1h")];

    let first = limited(&world, "a", &a);
    let entries = world.ledger().len();
    let again = limited(&world, "a", &a);
    let unchanged = world.ledger().len();
    let b = limited(&world, "b", &[line("limit for a pair", "300/24h")]);
    let hand = world.act("owner", None, limit(&[("burst", per(20, 60))]));
    let c = limited(
        &world,
        "c",
        &[line("burst", "30/1m"), line("limit for a pair", "300/24h")],
    );

    assert_eq!(
        first,
        Limited::Stood {
            changed: vec![
                changed("limit for a pair", "200/24h", Change::Declared, "a", 0),
                changed("rate", "120/1h", Change::Declared, "a", 0),
            ],
            extra: Extra::Named(Vec::new()),
        }
    );
    assert_eq!(
        (entries, again),
        (
            2,
            Limited::Stood {
                changed: Vec::new(),
                extra: Extra::Named(Vec::new())
            }
        )
    );
    assert_eq!(unchanged, entries);
    let kept = line("rate", "120/1h").0;
    assert_eq!(
        b,
        Limited::Stood {
            changed: vec![changed(
                "limit for a pair",
                "300/24h",
                Change::Amended,
                "b",
                2
            )],
            extra: Extra::Named(vec![kept.clone()]),
        }
    );
    assert!(matches!(hand, Ok(Admission::Landed { .. })), "{hand:?}");
    assert_eq!(
        c,
        Limited::Stood {
            changed: vec![changed("burst", "30/1m", Change::Amended, "c", 4)],
            extra: Extra::Named(vec![kept]),
        }
    );
}

/// A line that cannot stand refuses the charter at that line, the lines before it standing: a
/// name §6.7 does not hold, with the nearest names, and a line no owner sets yet.
///
/// Scenario: an empty space; the charter `a` setting the rate to `120/1h`, then `limit per pair`;
/// then the charter `b` setting `turns` to `2h`.
///
/// Expected behavior:
/// - `a` is refused at `limit per pair`, `undeclared`, the nearest line `limit for a pair`;
/// - the rate stands: the ledger holds its one entry;
/// - `b` is refused at `turns`, a line no owner sets yet.
#[test]
fn a_line_that_cannot_stand_refuses_the_charter_at_it() {
    let world = World::new("limits-refused-start", Standing::defaults());

    let a = limited(
        &world,
        "a",
        &[line("rate", "120/1h"), line("limit per pair", "200/24h")],
    );
    let entries = world.ledger().len();
    let b = limited(&world, "b", &[line("turns", "2h")]);

    assert_eq!(
        a,
        Limited::Refused {
            line: text("limit per pair"),
            cause: text("undeclared: the nearest lines are `limit for a pair`"),
        }
    );
    assert_eq!(entries, 1);
    assert_eq!(
        b,
        Limited::Refused {
            line: text("turns"),
            cause: text(
                "not built: `turns` is a line that no owner sets yet: `showings` and `releases` stand at 3 and 12, and nothing enforces the others, by the clock or the spend on wakes"
            ),
        }
    );
}

/// The wire's list of the lines an owner sets and the kernel's guards agree both ways: each line
/// the wire lists the kernel admits at a value of the wire's form for it, and each guard the
/// kernel holds outside the list is one the wire names as no owner sets yet, which the kernel
/// refuses as no admission reads it.
///
/// Scenario: for each of `wire::LINES`, the owner's limit setting it at an example of its form;
/// for each of the kernel's guards not in `wire::LINES`, a limit setting it at a count.
///
/// Expected behavior:
/// - each of the first lands, and the form of its value is the kernel's shape for its guard;
/// - each guard outside the list is in `wire::UNENFORCED_LINES`, and its limit stops as not built;
/// - the two lists hold every guard of the kernel between them, once.
#[test]
fn the_wire_s_lines_and_the_kernel_s_guards_agree_both_ways() {
    let mut world = World::new("limits-lists", Standing::defaults());
    let example = |form: wire::LineForm| match form {
        wire::LineForm::Count => "7",
        wire::LineForm::PerWindow => "7/1h",
        wire::LineForm::Length => "7m",
        wire::LineForm::Share => "1/3",
        _ => panic!("no example of a value in {form:?}"),
    };
    let shape = |form: wire::LineForm| match form {
        wire::LineForm::Count => guards::Shape::Count,
        wire::LineForm::PerWindow => guards::Shape::PerWindow,
        wire::LineForm::Length => guards::Shape::Length,
        wire::LineForm::Share => guards::Shape::Share,
        _ => panic!("no shape of the kernel's for {form:?}"),
    };

    for &(line, form) in wire::LINES {
        let guard = Guard::named(line).unwrap_or_else(|| panic!("{line}"));
        assert_eq!(guards::shape(guard), Some(shape(form)), "{line}");
        let value = wire::LineValue::read(example(form)).unwrap();
        let bound = match value {
            wire::LineValue::Count(count) => Bound::Count(count),
            wire::LineValue::PerWindow { count, window } => per(count, window),
            wire::LineValue::Length(seconds) => Bound::Length(Time(seconds)),
            wire::LineValue::Share { parts, of } => {
                Bound::Share(kernel::shape::rules::Share::new(parts, of).unwrap())
            }
            _ => panic!("no bound of the kernel's for {value:?}"),
        };
        let came = world.act("owner", None, limit(&[(line, bound)]));
        assert!(
            matches!(came, Ok(Admission::Landed { .. })),
            "{line}: {came:?}"
        );
    }
    let outside: Vec<&str> = guards::names()
        .filter(|name| !wire::LINES.iter().any(|(line, _)| line == name))
        .collect();
    assert_eq!(outside, wire::UNENFORCED_LINES);
    for line in outside {
        let came = world.act("owner", None, limit(&[(line, Bound::Count(1))]));
        assert!(matches!(came, Err(Failed::NotBuilt(_))), "{line}: {came:?}");
    }
    assert_eq!(
        guards::names().count(),
        wire::LINES.len() + wire::UNENFORCED_LINES.len()
    );
}

/// Arms `world`'s store to let another machine land an owner's limit before every read, so that
/// the head moves under each conversation of more than one read: writers going on elsewhere.
fn moved_before_every_read(world: &World) {
    let another = world.another();
    let made = std::sync::atomic::AtomicU32::new(0);
    world.machine.store().arm_every(0, move || {
        let n = made.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let line = made_line(&format!("elsewhere-{n}"), n % 50 + 1);
        let landed = answered(another.admit(&principal("owner"), &line, b"\"elsewhere\""));
        assert!(matches!(landed, Ok(Admission::Landed { .. })), "{landed:?}");
    });
}

/// The owner's limit setting `hops` to `count`, under the id `id`.
fn made_line(id: &str, count: u32) -> kernel::acts::Made {
    crate::space::made("owner", None, id, limit(&[("hops", Bound::Count(count))]))
}

/// A start whose head moves before every read still makes its lines stand, and goes on where it
/// cannot read the lines it leaves out, saying why and naming none; where the store does not
/// answer, a line it sets refuses it, and the start that sets none goes on.
///
/// Scenario: the charter `b` setting the rate to `120/1h`, applied once; then the space's store
/// lets another machine land an owner's limit on `hops` before every read, so that no act could
/// land and no read of more than one fact stands; the charter `a` setting no line; then `b`
/// again; then, the writer stopped and the store's time failing for its next many calls, the
/// charter `c` setting the burst to `20/1m`, and the charter `d` setting no line.
///
/// Expected behavior:
/// - `b` first declares the rate;
/// - `a` stands, changing nothing, and its extras are unread, the store's words of a head that
///   kept moving;
/// - `b` again stands, its line read by itself, changing nothing, and its extras are unread;
/// - `c` is refused at `burst`, the store's failure;
/// - `d` stands, changing nothing, its extras unread.
#[test]
fn a_moving_head_never_refuses_a_start_and_a_store_away_refuses_a_line() {
    let world = World::new("limits-moving", Standing::defaults());
    let set = limited(&world, "b", &[line("rate", "120/1h")]);
    moved_before_every_read(&world);

    let a = limited(&world, "a", &[]);
    let b = limited(&world, "b", &[line("rate", "120/1h")]);
    world.machine.store().disarm_every();
    world.machine.store().fail_times(100_000);
    let c = limited(&world, "c", &[line("burst", "20/1m")]);
    let d = limited(&world, "d", &[]);

    let unread = |limited: &Limited| match limited {
        Limited::Stood {
            extra: Extra::Unread(cause),
            ..
        } => cause.as_str().starts_with("the store failed"),
        Limited::Stood { .. } | Limited::Refused { .. } => false,
    };
    assert!(unread(&a), "{a:?}");
    assert!(matches!(&a, Limited::Stood { changed, .. } if changed.is_empty()));
    assert!(
        matches!(&set, Limited::Stood { changed, .. } if changed.len() == 1),
        "{set:?}"
    );
    assert!(unread(&b), "{b:?}");
    assert!(matches!(&b, Limited::Stood { changed, .. } if changed.is_empty()));
    assert!(
        matches!(&c, Limited::Refused { line, cause } if line.as_str() == "burst" && cause.as_str().starts_with("the store failed")),
        "{c:?}"
    );
    assert!(unread(&d), "{d:?}");
}
