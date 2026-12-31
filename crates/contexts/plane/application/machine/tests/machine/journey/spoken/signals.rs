// SPDX-License-Identifier: Apache-2.0
//! The machine speaks the wire for signals: a pull, answered every task its turn has fetched and still holds, each
//! with its message as the puller reads it, at the seat its `at` names or the one it is made as;
//! a cursor, answered the position munus holds, or none; what each is made as; and a refusal.
//! Each is made in one space through the wire and in another as the kernel's signal, over the
//! same acts, and the two compared.

use kernel::admit::pull::Fetch;
use kernel::saying::turn::{self, Pull};
use kernel::shape::ask::Heard as Decided;
use kernel::shape::ledger::{Id, Name, Signal as Kind, Signalled as KernelKept};
use kernel::shape::parties::Credential;
use kernel::shape::turn::Head;
use munus_machine::{Case, Failed, Heard, Refuses, Worded, spell};
use store::Beside;
use store_suite::Point as Lost;
use wire::{Refusal, Signal, Signalled};

use super::spoken;
use crate::showing::read_task;
use crate::space::{World, agent, answered, declare_for, lines, principal, register, space};

/// The owner's `rule` of the role `agent`.
pub const RULE: &str = r#"{"id":"o1","act":"rule","as":"owner","declared":["agent",["eligible","any"],["scope","key"]]}"#;
/// Bo's registration, which begins `hold-1`.
pub const BO: &str = r#"{"id":"b1","act":"take","as":{"seat":"agent/bo"},"declared":["agent/bo"]}"#;
/// Ana's registration, which begins `hold-2`.
pub const ANA: &str =
    r#"{"id":"n1","act":"take","as":{"seat":"agent/ana"},"declared":["agent/ana"]}"#;
/// Ana's send to `agent/bo`, which opens `task-1`.
const FIRST: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#;
/// Ana's second send to `agent/bo`, which opens `task-2`.
const SECOND: &str = r#"{"id":"a2","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"a report, please"}"#;
/// Bo's take of `task-1`.
const TAKE_1: &str =
    r#"{"id":"b2","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;
/// Bo's take of `task-2`.
const TAKE_2: &str =
    r#"{"id":"b3","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-2"]]}"#;

/// A space where, each act made through the wire, the owner declared `agent`, bo and ana
/// registered, ana sent bo `task-1` and `task-2`, and bo took both.
pub fn taken(place: &str) -> World {
    let world = World::new(place, lines());
    for (by, line) in [
        ("owner", RULE),
        ("bo", BO),
        ("ana", ANA),
        ("ana", FIRST),
        ("ana", SECOND),
        ("bo", TAKE_1),
        ("bo", TAKE_2),
    ] {
        assert!(spoken(&world, by, line).is_ok(), "{line}");
    }
    world
}

/// What the machine answers the signal `line` carries, made by `by`, through `world`'s machine;
/// the line read, and written back byte for byte.
pub fn signalled(world: &World, by: &str, line: &str) -> Result<Heard, Failed> {
    let signal: Signal = serde_json::from_str(line).unwrap();
    assert_eq!(serde_json::to_string(&signal).unwrap(), line);
    answered(world.machine.heard(&super::who(by), &signal))
}

/// The line of what munus kept of a signal; a failure names what the signal came to.
pub fn kept(heard: Result<Heard, Failed>) -> String {
    match heard {
        Ok(Heard::Kept(kept)) => {
            let line = serde_json::to_string(&kept).unwrap();
            assert_eq!(serde_json::from_str::<Signalled>(&line).unwrap(), kept);
            line
        }
        other => panic!("the signal kept nothing: {other:?}"),
    }
}

/// A pull by bo into `turn`, fetching `fetch`, as the wire writes it.
pub fn pulling(turn: &str, fetch: &[&str]) -> String {
    let fetch = fetch.join(r#"",""#);
    format!(r#"{{"pull":{{"as":{{"seat":"agent/bo"}},"turn":"{turn}","tasks":["{fetch}"]}}}}"#)
}

/// A cursor of `task` made as `seat`, as the wire writes it.
pub fn reporting(seat: &str, task: &str) -> String {
    format!(r#"{{"cursor":{{"as":{{"seat":"{seat}"}},"task":"{task}"}}}}"#)
}

/// The kernel's pull by `who`, as its own seat and at the seat `agent/<at>`, into `turn`,
/// fetching `fetch`.
fn pull_at(world: &World, who: &str, at: &str, turn: &str, fetch: &[&str]) -> Decided {
    let pull = Pull {
        credential: Credential(who.to_owned()),
        seat: agent(who),
        at: agent(at),
        turn: Name(turn.to_owned()),
        fetch: fetch.iter().map(|id| Id((*id).to_owned())).collect(),
    };
    answered(world.machine.signal::<Fetch>(&principal(who), &pull)).unwrap()
}

/// The tasks the turn a pull kept has fetched, in its order; a failure names what it kept.
fn fetched(decided: &Decided) -> Vec<String> {
    match &decided.kept {
        Ok(Some(KernelKept::Pull { turn: kept, .. })) => (turn::fetched(kept).iter())
            .map(|fetched| fetched.task.0.clone())
            .collect(),
        other => panic!("the pull kept no turn: {other:?}"),
    }
}

/// A pull's answer, of the turn `u`, showing each task of `tasks`, each with its message, the one of
/// the task's own number, which ana's act of that number said to bo at 0, with what it says.
pub fn showing(tasks: &[&str]) -> String {
    let text = |task: &str| match task {
        "task-1" => "status?",
        "task-2" => "a report, please",
        _ => "by noon?",
    };
    let shown: Vec<String> = (tasks.iter())
        .map(|task| {
            let text = text(task);
            let n = task.trim_start_matches("task-");
            format!(
                r#"{{"task":"{task}","message":{{"author":"agent/ana","text":"{text}","id":"message-{n}","act":"a{n}","principal":"ana","to":"agent/bo","thread":"message-{n}","at":"0"}}}}"#
            )
        })
        .collect();
    format!(r#"{{"pull":{{"turn":"u","shown":[{}]}}}}"#, shown.join(","))
}

/// A pull in the wire's words shows every task its turn has fetched and still holds, in the head's
/// order, each with its message, whatever a cursor has reported as shown, and keeps the turn the
/// kernel's pull keeps.
///
/// Scenario: two spaces, each where, through the wire, ana sent bo `task-1` and `task-2` and bo
/// took both. In one, through the wire and as `{"seat":"agent/bo"}`, bo pulls into the turn `u`
/// `task-2`, then `task-1`; reports a cursor of `task-1` and pulls both again; then one of
/// `task-2`, and pulls both again. In the other, bo makes the same signals as the kernel's.
///
/// Expected behavior:
/// - the first pull shows `task-2`, and each after it both, the one it did not name too, `task-1`
///   first as the head served them: after the cursor of `task-1`, and after that of `task-2`;
/// - each task shown comes with its message, said as `agent/ana`, of no kind, and what it says,
///   its send's content, written as the wire writes it;
/// - the kernel's turn has fetched `task-2`, then `task-2` and `task-1`, and no more after;
/// - the turns kept that fetched each task, and the two ledgers, are the same in both spaces.
#[test]
fn a_pull_shows_every_task_its_turn_has_fetched_whatever_a_cursor_has_reported() {
    let wired = taken("signals-pull-wire");
    let kernel = taken("signals-pull-kernel");
    let fetches: [&[&str]; 4] = [
        &["task-2"],
        &["task-1"],
        &["task-2", "task-1"],
        &["task-1", "task-2"],
    ];
    let cursors = [None, Some("task-1"), Some("task-2"), None];

    let mut answers = Vec::new();
    let mut turns = Vec::new();
    for (fetch, cursor) in fetches.into_iter().zip(cursors) {
        answers.push(kept(signalled(&wired, "bo", &pulling("u", fetch))));
        turns.push(fetched(&pull_at(&kernel, "bo", "bo", "u", fetch)));
        if let Some(task) = cursor {
            kept(signalled(&wired, "bo", &reporting("agent/bo", task)));
            kernel.show("bo", task).unwrap();
        }
    }

    assert_eq!(
        answers,
        [
            showing(&["task-2"]),
            showing(&["task-1", "task-2"]),
            showing(&["task-1", "task-2"]),
            showing(&["task-1", "task-2"])
        ]
    );
    let both = || vec!["task-2", "task-1"];
    assert_eq!(turns, [vec!["task-2"], both(), both(), both()]);
    for task in ["task-1", "task-2"] {
        assert_eq!(wired.shown(task), kernel.shown(task), "{task}");
    }
    assert_eq!(wired.ledger(), kernel.ledger());
}

/// A pull whose answer was lost shows the same tasks when it is made again, and counts no second
/// showing.
///
/// Scenario: a space where bo took `task-1` and `task-2`, for each way an answer is lost: on its
/// way to the client, the machine having given it; and on its way from the store, the turn kept
/// (the suite's `BeforeTheAnswer`). Bo pulls `task-1` into `u` through the wire, its answer never
/// reaching him, then makes the same pull again, twice; then the turn's hour passes with no
/// `attend`.
///
/// Expected behavior:
/// - the pull the store lost the answer of is unsure, and the other was answered;
/// - the pull made again shows `task-1` with its message, the same both times;
/// - one turn has fetched `task-1`, once;
/// - `task-1` reads no showing in a row while the turn is open, and one once its hour has passed,
///   as many as one pull leaves.
#[test]
fn a_pull_made_again_after_its_answer_was_lost_shows_the_same_and_counts_one_showing() {
    for (place, lost) in [
        ("signals-lost-to-the-client", None),
        ("signals-lost-by-the-store", Some(Lost::BeforeTheAnswer)),
    ] {
        let world = taken(place);
        if let Some(point) = lost {
            world.machine.store().inner().arm(point);
        }
        let pull = pulling("u", &["task-1"]);

        let never_received = signalled(&world, "bo", &pull);
        let again = kept(signalled(&world, "bo", &pull));
        let once_more = kept(signalled(&world, "bo", &pull));
        let turns = world.shown("task-1");
        let (_, _, while_open) = read_task(&world, "bo");
        world.at(3_600);
        let (_, _, past_its_hour) = read_task(&world, "bo");

        assert_eq!(
            matches!(never_received, Err(Failed::Unsure(_))),
            lost.is_some(),
            "{place}: {never_received:?}"
        );
        assert_eq!(
            [again, once_more],
            [showing(&["task-1"]), showing(&["task-1"])]
        );
        let fetches: Vec<usize> = turns.iter().map(|kept| turn::fetched(kept).len()).collect();
        assert_eq!(fetches, [1], "{place}");
        assert_eq!((while_open, past_its_hour), (0, 1), "{place}");
    }
}

/// A pull's `at` names the seat its tasks are at, and one that names none is at the seat it is
/// made as.
///
/// Scenario: two spaces where bo took `task-1` and `task-2`. In one, bo pulls through the wire
/// into `u` with `at` `agent/bo`, his own seat, fetching `task-1`; into `v` with no `at`,
/// fetching `task-1`; into `w` with `at` `agent/ana`, where neither task is; and into `x` with
/// `at` `desk`, a seat not written `<role>/<key>`. In the other, the first three as the kernel's.
///
/// Expected behavior:
/// - the pulls at `agent/bo`, named or not, each show `task-1`, as the kernel's keep it;
/// - the pull at `agent/ana` is refused `not_held`, by no guard, as the kernel's pull at that seat
///   is;
/// - the pull at `desk` stops as a refusal worded `malformed`, in the case of a form, saying how
///   a seat is written in `at`;
/// - no turn named `w` fetched anything, and the two ledgers are the same.
#[test]
fn a_pull_s_at_names_the_seat_its_tasks_are_at_and_none_is_the_seat_it_is_made_as() {
    let wired = taken("signals-at-wire");
    let kernel = taken("signals-at-kernel");
    let at = |turn: &str, at: Option<&str>| {
        let at = at.map_or_else(String::new, |at| format!(r#""at":"{at}","#));
        format!(
            r#"{{"pull":{{"as":{{"seat":"agent/bo"}},{at}"turn":"{turn}","tasks":["task-1"]}}}}"#
        )
    };

    let named = kept(signalled(&wired, "bo", &at("u", Some("agent/bo"))));
    let unnamed = kept(signalled(&wired, "bo", &at("v", None)));
    let elsewhere = signalled(&wired, "bo", &at("w", Some("agent/ana")));
    let unwritten = signalled(&wired, "bo", &at("x", Some("desk")));
    let in_process = [
        fetched(&pull_at(&kernel, "bo", "bo", "u", &["task-1"])),
        fetched(&pull_at(&kernel, "bo", "bo", "v", &["task-1"])),
    ];
    let refused = pull_at(&kernel, "bo", "ana", "w", &["task-1"]);

    let shows =
        |turn: &str| showing(&["task-1"]).replace(r#""turn":"u""#, &format!(r#""turn":"{turn}""#));
    assert_eq!((named, unnamed), (shows("u"), shows("v")));
    assert_eq!(in_process, [vec!["task-1"], vec!["task-1"]]);
    assert_eq!(
        refused.kept.map_err(|refusal| refusal.code.0),
        Err("not_held".to_owned())
    );
    assert_eq!(
        elsewhere,
        Ok(Heard::Refused {
            refusal: Refusal::not_held(),
            rule: None
        })
    );
    assert_eq!(
        unwritten,
        Err(Failed::Refuses(Refuses {
            case: Case::Form,
            words: "a seat in `at` is written `<role>/<key>`, which `desk` is not".to_owned(),
            worded: Worded::Malformed
        }))
    );
    let named_w = |turns: Vec<kernel::shape::turn::Turn>| {
        turns
            .iter()
            .filter(|kept| turn::key(kept).2 == Name("w".to_owned()))
            .count()
    };
    assert_eq!(named_w(wired.shown("task-1")), 0);
    assert_eq!(wired.ledger(), kernel.ledger());
}

/// A pull and a cursor are made as an agent's seat: `"owner"` is refused at the door, a seat
/// whose text is `owner` is a seat, and a seat its principal does not attend keeps nothing.
///
/// Scenario: a space where bo took `task-1` and `task-2`. Bo signals through the wire a pull into
/// `u` and a cursor of `task-1`, each made as `"owner"`; each made as `{"seat":"owner"}`; a pull
/// made as `{"seat":"agent/ana"}`, a seat he does not attend; then he pulls `task-1` into `u` as
/// his own seat, and reports a cursor of it made as `{"seat":"agent/ana"}`, then as his own.
///
/// Expected behavior:
/// - the pull and the cursor made as `"owner"` are refused by the wire's reader, saying that only
///   a runtime at an agent's seat signals;
/// - each made as `{"seat":"owner"}` is read as the seat `owner`, and stops as a refusal worded
///   `malformed`, in the case of a form, saying how a seat is written in `as`;
/// - the pull made as `agent/ana` is refused `not_holder`, by no guard;
/// - the cursor made as `agent/ana` stops as not built, naming both seats, and keeps nothing:
///   munus holds no position for bo's registration at `agent/bo` after it;
/// - the cursor made as his own seat is kept, through the head's first item.
#[test]
fn a_pull_and_a_cursor_are_made_as_an_agent_s_seat() {
    let world = taken("signals-as");
    let owner = [
        r#"{"pull":{"as":"owner","turn":"u","tasks":["task-1"]}}"#,
        r#"{"cursor":{"as":"owner","task":"task-1"}}"#,
    ];
    let refused: Vec<String> = (owner.iter())
        .map(|line| {
            serde_json::from_str::<Signal>(line)
                .unwrap_err()
                .to_string()
        })
        .collect();
    let a_seat_named_owner = [
        signalled(
            &world,
            "bo",
            r#"{"pull":{"as":{"seat":"owner"},"turn":"u","tasks":["task-1"]}}"#,
        ),
        signalled(
            &world,
            "bo",
            r#"{"cursor":{"as":{"seat":"owner"},"task":"task-1"}}"#,
        ),
    ];
    let not_attended = signalled(
        &world,
        "bo",
        r#"{"pull":{"as":{"seat":"agent/ana"},"turn":"u","tasks":["task-1"]}}"#,
    );
    kept(signalled(
        &world,
        "bo",
        r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"u","tasks":["task-1"]}}"#,
    ));
    let as_ana = signalled(
        &world,
        "bo",
        r#"{"cursor":{"as":{"seat":"agent/ana"},"task":"task-1"}}"#,
    );
    let about = spell::shown::task(&Id("task-1".to_owned()));
    let held = answered(world.machine.store().signal(&space(), Kind::Cursor, &about)).unwrap();
    let as_bo = kept(signalled(
        &world,
        "bo",
        r#"{"cursor":{"as":{"seat":"agent/bo"},"task":"task-1"}}"#,
    ));

    for words in &refused {
        assert!(
            words.contains("never as `\"owner\"`: only a runtime at an agent's seat signals"),
            "{words}"
        );
    }
    let unwritten = || {
        Err(Failed::Refuses(Refuses {
            case: Case::Form,
            words: "a seat in `as` is written `<role>/<key>`, which `owner` is not".to_owned(),
            worded: Worded::Malformed,
        }))
    };
    assert_eq!(a_seat_named_owner, [unwritten(), unwritten()]);
    let not_holder = Heard::Refused {
        refusal: Refusal::not_holder(),
        rule: None,
    };
    assert_eq!(not_attended, Ok(not_holder));
    assert_eq!(
        as_ana,
        Err(Failed::NotBuilt(
            "a cursor made as `agent/ana` of a task at `agent/bo`: a cursor is kept at the seat \
             its task is at, and made as that seat"
                .to_owned()
        ))
    );
    assert_eq!(held, None);
    assert_eq!(as_bo, r#"{"cursor":{"kept":"0","task":"task-1"}}"#);
}

/// A cursor for a task answers the task and the position shown at its seat, which it does not move,
/// and neither where the plane keeps nothing of it, as the kernel's cursor does.
///
/// Scenario: two spaces where bo took `task-1` and `task-2` and pulled `task-1` into `u`. In one,
/// through the wire: bo reports a cursor of `task-2` as `{"seat":"agent/bo"}`, and one of
/// `task-9`, which names nothing; ana, as `{"seat":"agent/ana"}`, a cursor of `task-1`, which she
/// does not hold; and bo one of `task-1`, and the same again. In the other, the same five as the
/// kernel's.
///
/// Expected behavior:
/// - each of bo's of a task he holds is answered the task, with `kept` `0`, since no news was
///   reported as shown at `agent/bo`, and the kernel's names no position there;
/// - the cursor of `task-9` and ana's are answered `{"cursor":{}}`, as the kernel keeps nothing of
///   either.
#[test]
fn a_cursor_answers_its_task_and_the_position_shown_at_its_seat_or_neither() {
    let wired = taken("signals-cursor-wire");
    let kernel = taken("signals-cursor-kernel");
    let pull = r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"u","tasks":["task-1"]}}"#;
    kept(signalled(&wired, "bo", pull));
    kernel.pull("bo", agent("bo"), "u", &["task-1"]).unwrap();
    let second = kept(signalled(&wired, "bo", &reporting("agent/bo", "task-2")));
    let unknown = kept(signalled(&wired, "bo", &reporting("agent/bo", "task-9")));
    let anas = kept(signalled(&wired, "ana", &reporting("agent/ana", "task-1")));
    let first = kept(signalled(&wired, "bo", &reporting("agent/bo", "task-1")));
    let again = kept(signalled(&wired, "bo", &reporting("agent/bo", "task-1")));
    let cursors = [
        ("bo", "task-2"),
        ("bo", "task-9"),
        ("ana", "task-1"),
        ("bo", "task-1"),
        ("bo", "task-1"),
    ];
    let in_process: Vec<Option<(String, Option<Head>)>> = cursors
        .iter()
        .map(|(who, task)| match kernel.show(who, task).unwrap().kept {
            Ok(Some(KernelKept::Cursor { task, place, .. })) => Some((task.0, place)),
            Ok(None) => None,
            other => panic!("a cursor kept {other:?}"),
        })
        .collect();

    let of = |task: &str| Some((task.to_owned(), None));
    assert_eq!(second, r#"{"cursor":{"kept":"0","task":"task-2"}}"#);
    assert_eq!(first, r#"{"cursor":{"kept":"0","task":"task-1"}}"#);
    assert_eq!(again, first);
    assert_eq!(
        in_process,
        [of("task-2"), None, None, of("task-1"), of("task-1")]
    );
    assert_eq!(
        (unknown, anas),
        (r#"{"cursor":{}}"#.to_owned(), r#"{"cursor":{}}"#.to_owned())
    );
}

/// A pull of a turn that has ended is answered its refusal, `turn_ended`, as the kernel's pull is
/// refused, and keeps nothing.
///
/// Scenario: two spaces where bo took `task-1` and `task-2`, pulled `task-1` into `u` and attended
/// `u`, each through the wire. Bo pulls `task-2` into `u` again: through the wire in one, as the
/// kernel's in the other.
///
/// Expected behavior:
/// - the wire's pull is answered the refusal `turn_ended`, naming no rule;
/// - the kernel's is refused `turn_ended`;
/// - the two ledgers are the same, and no turn fetched `task-2`.
#[test]
fn a_pull_of_a_turn_that_has_ended_is_answered_its_refusal() {
    let wired = taken("signals-ended-wire");
    let kernel = taken("signals-ended-kernel");
    let attend = r#"{"id":"b9","act":"attend","as":{"seat":"agent/bo"},"declared":["u"]}"#;
    for world in [&wired, &kernel] {
        kept(signalled(
            world,
            "bo",
            r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"u","tasks":["task-1"]}}"#,
        ));
        assert!(spoken(world, "bo", attend).is_ok());
    }

    let again = signalled(
        &wired,
        "bo",
        r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"u","tasks":["task-2"]}}"#,
    );
    let decided = pull_at(&kernel, "bo", "bo", "u", &["task-2"]);

    assert_eq!(
        again,
        Ok(Heard::Refused {
            refusal: Refusal::turn_ended(),
            rule: None
        })
    );
    assert_eq!(
        decided.kept.map_err(|refusal| refusal.code.0),
        Err("turn_ended".to_owned())
    );
    assert_eq!(wired.ledger(), kernel.ledger());
    assert_eq!(wired.shown("task-2"), Vec::new());
}

/// A pull naming a task its puller is shown nothing of is the kernel's to refuse, and keeps
/// nothing.
///
/// Scenario: two spaces where bo took `task-1` and `task-2`. Bo pulls into `u` `task-9`, which
/// names nothing, and `task-1`: through the wire, as `{"seat":"agent/bo"}`, in one, and as the
/// kernel's in the other.
///
/// Expected behavior:
/// - the kernel's pull is refused `not_held`;
/// - the wire's is refused `not_held` too, by no guard, and not answered by the read of `task-9`;
/// - no turn fetched `task-1`, and the two ledgers are the same.
#[test]
fn a_pull_of_a_task_its_puller_is_shown_nothing_of_is_the_kernel_s_to_refuse() {
    let wired = taken("signals-nothing-wire");
    let kernel = taken("signals-nothing-kernel");
    let line = r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"u","tasks":["task-9","task-1"]}}"#;

    let through = signalled(&wired, "bo", line);
    let decided = pull_at(&kernel, "bo", "bo", "u", &["task-9", "task-1"]);

    assert_eq!(
        decided.kept.map_err(|refusal| refusal.code.0),
        Err("not_held".to_owned())
    );
    assert_eq!(
        through,
        Ok(Heard::Refused {
            refusal: Refusal::not_held(),
            rule: None
        })
    );
    assert_eq!(wired.shown("task-1"), Vec::new());
    assert_eq!(wired.ledger(), kernel.ledger());
}

/// A signal brings nothing up to date: refused or stopped, it writes nothing, where an act refused
/// at the same time records first what had fallen due.
///
/// Scenario: through the machine, where the owner declared `agent` with holds that end 100 after
/// their take, and bo and ana registered at 0; at 200, when both holds have ended and no entry yet
/// says so, bo pulls `task-1` into `u` as `{"seat":"agent/ana"}`; pulls a task that names nothing as
/// his own seat; reports a cursor of it; and then attends `u`, an act.
///
/// Expected behavior:
/// - the pull made as ana's seat is refused `not_holder`, the other pull is not answered a list,
///   and the cursor is answered no position;
/// - after the three, the ledger holds the three entries before them and nothing else;
/// - the attend, refused too, leaves the plane's end of bo's hold after them.
#[test]
fn a_signal_refused_or_stopped_writes_nothing_where_an_act_records_what_fell_due() {
    let mut world = World::new("signals-owed", lines());
    for (who, stated) in [
        ("owner", declare_for(Some(100))),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(world.act(who, None, stated).is_ok(), "{who}");
    }
    world.at(200);
    let as_ana = pulling("u", &["task-1"]).replace("agent/bo", "agent/ana");

    let refused = signalled(&world, "bo", &as_ana);
    let of_nothing = signalled(&world, "bo", &pulling("u", &["task-9"]));
    let cursor = kept(signalled(&world, "bo", &reporting("agent/bo", "task-9")));
    let after_the_signals = world.ledger().len();
    let attend = r#"{"id":"b1","act":"attend","as":{"seat":"agent/bo"},"declared":["u"]}"#;
    let attended = spoken(&world, "bo", attend);

    let not_holder = Refusal::not_holder();
    assert!(
        matches!(&refused, Ok(Heard::Refused { refusal, rule: None }) if *refusal == not_holder),
        "{refused:?}"
    );
    assert!(!matches!(of_nothing, Ok(Heard::Kept(_))), "{of_nothing:?}");
    assert_eq!(cursor, r#"{"cursor":{}}"#);
    assert_eq!(after_the_signals, 3);
    assert!(
        matches!(&attended, Ok(munus_machine::Acted::Refused { refusal, .. }) if *refusal == not_holder),
        "{attended:?}"
    );
    let ledger = world.ledger();
    assert_eq!(ledger.len(), 4);
    assert_eq!(ledger[3].id, Id("end:hold-1:1".to_owned()));
}
