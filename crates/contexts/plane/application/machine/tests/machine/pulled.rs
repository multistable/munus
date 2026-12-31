// SPDX-License-Identifier: Apache-2.0
//! Each way a pull through the machine can go besides keeping its turn at once: its keep failed
//! or its answer lost and the pull made again, the turn moved under it by another pull, refused;
//! what followed on a pull's way, which lands in one step with its turn; and a cursor, which counts
//! for the task it names alone. Each journey's test names the invariants it holds, in the kit's
//! words.

use kernel::acts::{Asking, Stated};
use kernel::admit::pull::Fetch;
use kernel::project::{Seen, Thing};
use kernel::saying::ask::{Ask, Member};
use kernel::saying::parent::Said;
use kernel::saying::task;
use kernel::saying::turn::Pull;
use kernel::shape::act::Act;
use kernel::shape::ask::{Decider, Heard, Round, Stop, Verdict, kind};
use kernel::shape::envelope::Declared;
use kernel::shape::ledger::{
    Amount, Digest, Entry, Generation, Id, Meter, Name, Outcome, Revision, Signal, Signalled, Time,
};
use kernel::shape::machine::Reaction;
use kernel::shape::parties::{Author, Credential, Plane};
use kernel::shape::saying::{ClosingRule, SetDefault};
use kernel::shape::turn::{Fetched, Turn};
use munus_machine::{Admission, Failed, spell};
use store::{Beside, Error};
use store_suite::Point as Lost;

use crate::moving::Point;
use crate::showing::{id, landed, pulled, read_task, read_turn, sent};
use crate::space::{World, agent, answer, answered, principal, send, space, take};

/// What a turn fetched, as each task and the revision its pull saw.
fn fetched(turn: &Turn) -> Vec<(String, u64)> {
    kernel::saying::turn::fetched(turn)
        .iter()
        .map(
            |Fetched {
                 task,
                 revision,
                 time: _,
             }| (task.0.clone(), revision.0),
        )
        .collect()
}

/// A pull whose keep failed, or whose answer was lost, is made again, finds the same turn, and
/// shows the task once.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: `ana` sends to `agent/bo`, and `bo` takes the task; `bo` pulls it into `work` with
/// the store's answer to the keep lost after the keep, and pulls again; then pulls once more with
/// the keep failing before the store sees it, and again; then answers the task.
///
/// Expected behavior:
/// - each faulted pull is answered unsure, with the store's `Unavailable`;
/// - each pull made again keeps the turn: `work`, open, which fetched the task once, at the
///   revision the first pull saw;
/// - none takes a revision: the ledger reads as it did after the take;
/// - the turns that fetched the task are that one alone: one showing;
/// - the answer lands, and `ana` reads the task closed.
#[test]
fn a_pull_whose_keep_failed_or_whose_answer_was_lost_is_made_again_and_shows_the_task_once() {
    let (mut world, registration) = sent("a pull made again");
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    let before = world.ledger();
    let pull = || world.pull("bo", agent("bo"), "work", &["task-1"]);

    world.machine.store().inner().arm(Lost::BeforeTheAnswer);
    let lost = pull();
    let again = pulled(pull());
    world.machine.store().inner().arm(Lost::BeforeTheCommit);
    let failed = pull();
    let once_more = pulled(pull());
    let after = world.ledger();
    let shown = world.shown("task-1");
    let (turn_read, open) = read_turn(&world, &registration);
    landed(world.act("bo", Some(agent("bo")), answer("task-1")));
    let (_, position, _) = read_task(&world, "ana");

    let unsure = Err(Failed::Unsure(Error::Unavailable));
    assert_eq!((lost, failed), (unsure.clone(), unsure));
    assert_eq!(fetched(&again), [("task-1".to_owned(), 5)]);
    assert_eq!((&once_more, &turn_read, open), (&again, &again, true));
    assert_eq!(after, before);
    assert_eq!(shown, [again]);
    assert_eq!(position, kernel::saying::task::Position::Closed);
}

/// A pull decided on a turn that another pull moved before its keep is decided again, and the
/// turn keeps what both fetched.
///
/// Holds `shown-before-done`.
///
/// Scenario: `ana` sends two tasks to `agent/bo`, and `bo` takes both; as `bo` pulls the first
/// into `work`, another machine on the same store pulls the second into `work` between the first
/// pull's conversation and its keep.
///
/// Expected behavior:
/// - the first pull keeps the turn, decided again over the one the other pull kept: `work` fetched
///   the second task and then the first, each once, at the revision both pulls saw;
/// - the turns that fetched each task are that one.
#[test]
fn a_pull_on_a_turn_another_pull_moved_is_decided_again_and_the_turn_keeps_both_tasks() {
    let (mut world, registration) = sent("a pull moved");
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "and this?")));
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    landed(world.act("bo", Some(agent("bo")), take("task-2")));
    let another = world.another();
    world.machine.store().arm(Point::Keep, move || {
        let second = Pull {
            credential: Credential("bo".to_owned()),
            seat: agent("bo"),
            at: agent("bo"),
            turn: Name("work".to_owned()),
            fetch: vec![id("task-2")],
        };
        let kept = answered(another.signal::<Fetch>(&principal("bo"), &second));
        assert!(kept.is_ok(), "{kept:?}");
    });

    let kept = pulled(world.pull("bo", agent("bo"), "work", &["task-1"]));
    let (turn_read, _) = read_turn(&world, &registration);

    let both = [("task-2".to_owned(), 7), ("task-1".to_owned(), 7)];
    assert_eq!((fetched(&kept), &turn_read), (both.to_vec(), &kept));
    assert_eq!(world.shown("task-1"), std::slice::from_ref(&kept));
    assert_eq!(world.shown("task-2"), [kept]);
}

/// A refused pull keeps no turn and takes no revision.
///
/// Holds `shown-before-done`.
///
/// Scenario: `ana` sends to `agent/bo`; `bo` pulls the task into `work` before he takes it, which
/// a pull may not do: a signal lands no take (§4.4, §4.6).
///
/// Expected behavior:
/// - the pull is refused `not_held`, and keeps nothing;
/// - the ledger reads as it did before it;
/// - `bo` reads no turn `work`, and the turns that fetched the task are none.
#[test]
fn a_refused_pull_keeps_no_turn_and_takes_no_revision() {
    let (world, registration) = sent("a pull refused");
    let before = world.ledger();

    let refused = world.pull("bo", agent("bo"), "work", &["task-1"]);
    let thing = Thing::Turn(registration, Generation(1), Name("work".to_owned()));

    let code = refused.map(|heard| heard.kept.map_err(|refusal| refusal.code.0));
    assert_eq!(code, Ok(Err("not_held".to_owned())));
    assert_eq!(world.ledger(), before);
    assert_eq!(world.read("bo", agent("bo"), thing), Ok(Seen::Nothing));
    assert_eq!(world.shown("task-1"), Vec::new());
}

/// A decider of a pull that also records one entry of the plane's as falling due on its way, with
/// no fact: so that where a pull's turn lands beside what followed it is seen.
struct Followed;

impl Decider for Followed {
    type Happened = Pull;
    type Output = Heard;

    fn reads(pull: &Pull, now: Time, round: &mut Round<'_>) {
        Fetch::reads(pull, now, round);
        round.read::<kind::Revision>(());
    }

    fn checks(pull: &Pull, now: Time, round: &mut Round<'_>) -> Result<Heard, Stop> {
        let mut heard = Fetch::checks(pull, now, round)?;
        let at = round.need::<kind::Revision>(())?;
        heard.due.push(Entry {
            generation: at.generation,
            revision: Revision(at.revision.0 + 1),
            time: now,
            author: Author::Plane(Plane),
            act: Act::Reaction(Reaction::End),
            declared: Declared::default(),
            id: id(&format!("followed at {}", at.revision.0)),
            digest: Digest("followed".to_owned()),
            outcome: Outcome::Applied { due: now },
            effects: Vec::new(),
        });
        Ok(heard)
    }
}

/// What followed on a pull's way lands in one step with the pull's turn: both, or neither.
///
/// Holds `nothing-lost`.
///
/// Scenario: for each way the store's next commit is lost, before the store takes it and after,
/// before its answer: `ana` sends to `agent/bo`, and `bo` takes the task; `bo` pulls it into
/// `work` through a decider that records one entry of the plane's as falling due on its way, the
/// commit lost; then pulls so again.
///
/// Expected behavior:
/// - the first is answered unsure; where the store never took it, no turn is kept and the ledger
///   reads as it did before; where its answer was lost, the turn is kept and the entry that
///   followed is the ledger's last: the two land together or not at all;
/// - the second is answered, one turn has fetched the task, and the entry it records is the
///   ledger's last.
#[test]
fn what_followed_on_a_pull_s_way_lands_in_one_step_with_its_turn() {
    for lost_at in [Lost::BeforeTheCommit, Lost::BeforeTheAnswer] {
        let (mut world, _) = sent(&format!("followed {lost_at:?}"));
        landed(world.act("bo", Some(agent("bo")), take("task-1")));
        let before = world.ledger();
        let revision = before.last().map_or(0, |entry| entry.revision.0);
        let pull = Pull {
            credential: Credential("bo".to_owned()),
            seat: agent("bo"),
            at: agent("bo"),
            turn: Name("work".to_owned()),
            fetch: vec![id("task-1")],
        };
        let hear = || answered(world.machine.signal::<Followed>(&principal("bo"), &pull));

        world.machine.store().inner().arm(lost_at);
        let lost = hear();
        let kept = world.shown("task-1").len();
        let between = world.ledger();
        let again = hear();
        let newest = world.ledger().last().map(|entry| entry.id.0.clone());

        assert_eq!(lost, Err(Failed::Unsure(Error::Unavailable)), "{lost_at:?}");
        let landed_first = lost_at == Lost::BeforeTheAnswer;
        let first = between.last().map(|entry| entry.id.0.clone());
        let followed = |at: u64| Some(format!("followed at {at}"));
        assert_eq!(kept, usize::from(landed_first), "{lost_at:?}");
        if landed_first {
            assert_eq!(first, followed(revision), "{lost_at:?}");
        } else {
            assert_eq!(between, before, "{lost_at:?}");
        }
        assert!(again.is_ok(), "{lost_at:?}: {again:?}");
        assert_eq!(world.shown("task-1").len(), 1, "{lost_at:?}");
        let second = if landed_first { revision + 1 } else { revision };
        assert_eq!(newest, followed(second), "{lost_at:?}");
    }
}

/// A cursor counts for the task it names alone, and moves no position on the seat's head.
///
/// Holds `shown-before-done`.
///
/// Scenario: `ana` sends two tasks to `agent/bo`, and `bo` takes both; `bo` reports the second as
/// shown, and then the first, which is before it on the head (§4.6).
///
/// Expected behavior:
/// - each is heard as of its own task, with no position shown at the seat;
/// - what is kept after the first of the two is of the second task alone, its first custody; after
///   both, of each;
/// - nothing is kept of the seat.
#[test]
fn a_cursor_counts_for_the_task_it_names_and_moves_no_position() {
    let (mut world, _) = sent("a cursor for one task");
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "and this?")));
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    landed(world.act("bo", Some(agent("bo")), take("task-2")));

    let kept = |about: Id| {
        let work = space();
        let read = world.machine.store().signal(&work, Signal::Cursor, &about);
        answered(read).unwrap().map(|kept| kept.value)
    };
    let of = |task: &str| {
        kept(spell::shown::task(&id(task))).map(|value| spell::shown::read_custody(&value).unwrap())
    };

    let second = world.show("bo", "task-2");
    let after_one = (of("task-1"), of("task-2"));
    let first = world.show("bo", "task-1");
    let after_both = (of("task-1"), of("task-2"));
    let of_the_seat = kept(spell::shown::seat(&agent("bo")));

    let heard = [second, first].map(|heard| match heard.unwrap().kept {
        Ok(Some(Signalled::Cursor { task, place, .. })) => (task, place),
        other => panic!("a cursor kept {other:?}"),
    });
    let counted = Some((Generation(1), 0));
    assert_eq!(heard, [(id("task-2"), None), (id("task-1"), None)]);
    assert_eq!(after_one, (None, counted));
    assert_eq!(after_both, (counted, counted));
    assert_eq!(of_the_seat, None);
}

/// The space where `bo` has two turns open at `agent/bo`: `one`, which fetched `task-1`, and `two`,
/// which fetched `task-2`, each a task `ana` sent him and he took.
fn two_open(name: &str) -> World {
    let (mut world, _) = sent(name);
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "and this?")));
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    landed(world.act("bo", Some(agent("bo")), take("task-2")));
    pulled(world.pull("bo", agent("bo"), "one", &["task-1"]));
    pulled(world.pull("bo", agent("bo"), "two", &["task-2"]));
    world
}

/// A send of `content` to `agent/ana` that says `turn` of its turn.
fn saying(turn: Option<Said>, content: &str) -> Stated {
    let mut said = send(agent("ana"), content);
    if let Stated::Send(stated) = &mut said {
        stated.turn = turn;
    }
    said
}

/// The code the kernel refused an act with; a failure names what the act came to.
fn refused(came: Result<Admission, Failed>) -> String {
    match came {
        Ok(Admission::Refused { verdict, .. }) => match verdict.act {
            Err(refusal) => refusal.code.0,
            Ok(entry) => panic!("a refused act left an entry: {entry:?}"),
        },
        other => panic!("the act was not refused: {other:?}"),
    }
}

/// The parent of each task a send's verdict opened, as its envelope's source names it (§10).
fn parents(verdict: &Verdict) -> Vec<Option<Id>> {
    (verdict.facts.iter())
        .filter_map(task::of)
        .map(|opened| task::envelope(opened).source.parent.clone())
        .collect()
}

/// A send that names one of two turns open at its seat goes by that turn, whichever it is.
///
/// Holds `loops-are-cut-off`, by the parent a send takes from its turn, which the guard on hops
/// counts.
///
/// Scenario: `bo` has the turns `one`, which fetched `task-1`, and `two`, which fetched `task-2`,
/// open at `agent/bo`; he sends to `agent/ana` naming `one`, and again naming `two` (§10).
///
/// Expected behavior:
/// - each lands, its task's parent the task the turn it names fetched: `task-1`, then `task-2`.
#[test]
fn a_send_among_two_open_turns_goes_by_the_one_it_names() {
    let mut world = two_open("a send names one of two");

    let opened = ["one", "two"].map(|turn| {
        let said = saying(Some(Said::Turn(Name(turn.to_owned()))), turn);
        parents(&landed(world.act("bo", Some(agent("bo")), said)))
    });

    assert_eq!(opened, [[Some(id("task-1"))], [Some(id("task-2"))]]);
}

/// A send that says nothing of its turn while two are open at its seat is refused `turn_unnamed`,
/// as it is while one is.
///
/// Holds `loops-are-cut-off`: no send leaves the guard on hops by saying nothing.
///
/// Scenario: `bo` has the turns `one` and `two` open at `agent/bo`, and sends to `agent/ana` saying
/// nothing of his turn (§10).
///
/// Expected behavior:
/// - the send is refused `turn_unnamed`, and the ledger reads as before it.
#[test]
fn a_send_that_says_nothing_of_two_open_turns_is_refused_turn_unnamed() {
    let mut world = two_open("a send names none of two");
    let before = world.ledger();

    let unnamed = refused(world.act("bo", Some(agent("bo")), saying(None, "done?")));

    assert_eq!(unnamed, "turn_unnamed");
    assert_eq!(world.ledger(), before);
}

/// A send that says it is under no turn has no parent, though two turns are open at its seat.
///
/// Holds `nothing-lost`.
///
/// Scenario: `bo` has the turns `one` and `two` open at `agent/bo`, and sends to `agent/ana` saying
/// `turn: none` (§10).
///
/// Expected behavior:
/// - the send lands and opens one task, which has no parent.
#[test]
fn a_send_that_says_no_turn_among_two_open_has_no_parent() {
    let mut world = two_open("a send under none of two");

    let under_none = landed(world.act("bo", Some(agent("bo")), saying(Some(Said::None), "done?")));

    assert_eq!(parents(&under_none), [None]);
}

/// An ask among two turns open at its seat meets the same table as a send: naming one, it goes on
/// to its later checks, and saying nothing, it is refused `turn_unnamed`.
///
/// Holds `loops-are-cut-off`: no ask leaves the guard on hops by saying nothing.
///
/// Scenario: `bo` has the turns `one` and `two` open at `agent/bo`; he asks `agent/ana`, expecting
/// her answer alone and stating a budget, which an ask cannot carry and its last check refuses,
/// naming `two`; and again saying nothing of his turn (§4.7, §8.1, §10).
///
/// Expected behavior:
/// - the ask that names `two` is refused `budget_without_task`, past the table of turns;
/// - the ask that says nothing is refused `turn_unnamed`;
/// - the ledger reads as before them.
#[test]
fn an_ask_among_two_open_turns_is_decided_by_what_it_says_of_its_turn() {
    let mut world = two_open("an ask among two");
    let before = world.ledger();
    let mut asked = |turn: Option<Said>| {
        let ask = Stated::Ask(Asking::Ask(Ask {
            to: agent("ana"),
            content: Digest("ready?".to_owned()),
            expected: vec![Member::Seat(agent("ana"))],
            escalation: Vec::new(),
            line: ClosingRule::One,
            deadline: None,
            default: SetDefault::Stop,
            turn,
            budget: vec![(Meter(Name("money".to_owned())), Amount(1))],
        }));
        refused(world.act("bo", Some(agent("bo")), ask))
    };

    let named = asked(Some(Said::Turn(Name("two".to_owned()))));
    let unnamed = asked(None);

    assert_eq!(
        (named.as_str(), unnamed.as_str()),
        ("budget_without_task", "turn_unnamed")
    );
    assert_eq!(world.ledger(), before);
}

/// A send as a seat whose registration has a turn open there names it or is refused, takes the
/// task the turn fetched as its parent, and once the turn's hour has passed says nothing of it and
/// has no parent.
///
/// Holds `loops-are-cut-off`, by the parent a send takes from its turn, which the guard on hops
/// counts.
///
/// Scenario: `ana` sends to `agent/bo`, and `bo` takes the task and pulls it into the turn `work`;
/// `bo` sends to `agent/ana` saying nothing of his turn, then naming `work`; the clock passes the
/// turn's hour, with no `attend`, and `bo` sends again saying nothing (§10).
///
/// Expected behavior:
/// - the send that says nothing while `work` is open is refused `turn_unnamed`;
/// - the send that names `work` lands, its task's parent the task `work` fetched;
/// - past the hour the turn is open no longer, and the send that says nothing lands with no
///   parent.
#[test]
fn a_send_takes_its_parent_from_the_turn_open_at_its_seat_and_none_past_its_hour() {
    let (mut world, _) = sent("a send under a turn");
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    pulled(world.pull("bo", agent("bo"), "work", &["task-1"]));
    let under = |turn: Option<&str>, content: &str| {
        let mut said = send(agent("ana"), content);
        if let Stated::Send(stated) = &mut said {
            stated.turn = turn.map(|name| Said::Turn(Name(name.to_owned())));
        }
        said
    };

    let unnamed = world.act("bo", Some(agent("bo")), under(None, "done?"));
    let named = landed(world.act("bo", Some(agent("bo")), under(Some("work"), "done?")));
    world.at(3_600);
    let later = landed(world.act("bo", Some(agent("bo")), under(None, "later?")));

    let code = match unnamed {
        Ok(munus_machine::Admission::Refused { verdict, .. }) => {
            verdict.act.err().map(|refused| refused.code.0)
        }
        other => panic!("the send was not refused: {other:?}"),
    };
    assert_eq!(code, Some("turn_unnamed".to_owned()));
    assert_eq!((parent(&named), parent(&later)), (Some(id("task-1")), None));
}

/// The parent of the task a send's verdict opened, as its envelope's source names it (§10).
fn parent(verdict: &kernel::shape::ask::Verdict) -> Option<Id> {
    use kernel::shape::ledger::Fact;
    use kernel::shape::task::Task;
    verdict.facts.iter().find_map(|fact| match fact {
        Fact::Task(Task::Waiting(task)) => Some(task.envelope.source.parent.clone()),
        Fact::Task(Task::Gated(_) | Task::Taken(_) | Task::Working(_) | Task::Closed(_))
        | Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Message(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    })?
}
