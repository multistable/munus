// SPDX-License-Identifier: Apache-2.0
//! A pull and a cursor, heard through their deciders (§4.6), and a release of a task (§4.4,
//! §4.5): what each keeps or records, and each refusal and check not built.

use munus_kernel::acts::{Releasing, Stated, Taking};
use munus_kernel::admit::cursor::Sight;
use munus_kernel::admit::pull::Fetch;
use munus_kernel::saying::task;
use munus_kernel::saying::turn::{self, Pull, Show};
use munus_kernel::seats::end;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::{Heard, NotBuilt};
use munus_kernel::shape::envelope::Declared;
use munus_kernel::shape::ledger::{
    Digest, Effect, Entry, Fact, Generation, Id, Outcome, Revision, Signalled, Time,
};
use munus_kernel::shape::machine::{Reaction, Refusal};
use munus_kernel::shape::parties::{Author, Credential, Plane, Runtime};
use munus_kernel::shape::seats::{Ending, Hold, Holder, Live, Region, Seat, Token};
use munus_kernel::shape::task::{Changed, Custodian, Taken, Task, Waiting};
use munus_kernel::shape::turn::{Item, Served, Turn};

use crate::saying::acts::{AGENTS, by, one, refusal, send, sent, words};
use crate::saying::world::World;

use crate::talk::{name, principal, seat, space};

mod custodies;
mod news;
mod pulls;

/// `who`'s pull of the turn `named` at its own agent's seat, made as that seat, fetching `fetch`.
fn pull(who: &str, named: &str, fetch: &[&str]) -> Pull {
    Pull {
        credential: Credential(who.to_owned()),
        seat: seat("agent", who),
        at: seat("agent", who),
        turn: name(named),
        fetch: fetch.iter().map(|id| Id((*id).to_owned())).collect(),
    }
}

/// The code a heard signal was refused with, or none.
fn code(heard: &Result<Heard, NotBuilt>) -> Option<String> {
    match heard {
        Ok(Heard {
            kept: Err(Refusal { code, .. }),
            ..
        }) => Some(code.0.clone()),
        Ok(_) | Err(_) => None,
    }
}

/// A pull opens a turn under its registration and incarnation, fetching what its runtime holds,
/// adds to it while it is open, and is refused in §8.1's order.
///
/// Scenario: ana sends `x` and `y` to bo, who takes both (§4.6). bo pulls `u` naming nothing; cy
/// pulls `u` at `agent/bo`, which it does not attend, naming nothing and then `task-1`; bo pulls
/// `u` fetching `task-1` and a task it does not hold; then `u` fetching `task-1`; then `u` again
/// fetching both. bo attends `u` with nothing shown, and pulls `u` again. Apart, an hour after a
/// pull of `w`, bo pulls `w`.
///
/// Expected behavior:
/// - naming nothing is refused `fetch_unnamed`, cy's too, before the seat it pulls at is looked
///   at; cy's pull of `task-1` `not_holder`, and a task not held `not_held`, which keeps no turn;
/// - the pull of `task-1` keeps the turn `u`, open, under bo's registration at incarnation 1,
///   fetching `task-1`; the next adds `task-2` and not `task-1` again;
/// - after the attend, and past `w`'s hour, a pull of the turn is refused `turn_ended`.
#[test]
fn a_pull_opens_and_adds_to_a_turn_and_is_refused_in_order() {
    let mut world = World::new(&AGENTS, &[]);
    for content in ["x", "y"] {
        let mut stated = send(&seat("agent", "bo"), Vec::new());
        stated.content = munus_kernel::shape::ledger::Digest(content.to_owned());
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    }
    for id in ["task-1", "task-2"] {
        world.must(
            "bo",
            Some(seat("agent", "bo")),
            Stated::Take(Taking::Task(Id(id.to_owned()))),
        );
    }
    assert_eq!(
        code(&world.signal::<Fetch>(&pull("bo", "u", &[]))),
        Some("fetch_unnamed".to_owned())
    );
    let mut stranger = pull("cy", "u", &[]);
    stranger.seat = seat("agent", "bo");
    stranger.at = seat("agent", "bo");
    assert_eq!(
        code(&world.signal::<Fetch>(&stranger)),
        Some("fetch_unnamed".to_owned())
    );
    stranger.fetch = vec![one()];
    assert_eq!(
        code(&world.signal::<Fetch>(&stranger)),
        Some("not_holder".to_owned())
    );
    assert_eq!(
        code(&world.signal::<Fetch>(&pull("bo", "u", &["task-1", "task-9"]))),
        Some("not_held".to_owned())
    );
    assert!(world.state.turns.is_empty());
    world
        .signal::<Fetch>(&pull("bo", "u", &["task-1"]))
        .unwrap();
    world
        .signal::<Fetch>(&pull("bo", "u", &["task-1", "task-2"]))
        .unwrap();
    let key = (Id("hold-2".to_owned()), Generation(1), name("u"));
    let fetched: Vec<Id> = world.state.turns.get(&key).map_or_default(|found| {
        turn::fetched(found)
            .iter()
            .map(|fetched| fetched.task.clone())
            .collect()
    });
    assert_eq!(fetched, [Id("task-1".to_owned()), Id("task-2".to_owned())]);
    assert!(matches!(world.state.turns.get(&key), Some(Turn::Open(_))));
    by(&mut world, "bo", Stated::Attend(name("u")))
        .unwrap()
        .unwrap();
    assert_eq!(
        code(&world.signal::<Fetch>(&pull("bo", "u", &["task-1"]))),
        Some("turn_ended".to_owned())
    );
    world
        .signal::<Fetch>(&pull("bo", "w", &["task-2"]))
        .unwrap();
    world.now = Time(60 * 60);
    assert_eq!(
        code(&world.signal::<Fetch>(&pull("bo", "w", &["task-2"]))),
        Some("turn_ended".to_owned())
    );
}

/// A pull of a task at the line of showings sets it aside in its own step, telling its sender and
/// the scope's owner, and fetches the pull's other tasks as it would.
///
/// Scenario: ana sends `x` to bo, who takes it; three of bo's turns fetch it and end unfinished,
/// an hour passing after them; ana sends `y` to bo, who takes it as `task-2`; bo pulls `d`
/// fetching both (§4.5, §4.6).
///
/// Expected behavior:
/// - the pull keeps the turn `d`, which fetched `task-2` alone;
/// - what followed on its way is one entry, the plane's `set aside` of `task-1`, at the revision
///   after the one the pull saw, due at its time, under the id of the task's first set-aside;
/// - `task-1` is back with the plane, set aside, its custody ended as taken back;
/// - its `aside` is served to ana's seat, then to the scope's `owner` seat, and nothing else is.
#[test]
fn a_pull_of_a_task_at_the_line_of_showings_sets_it_aside_and_fetches_the_others() {
    let mut world = sent(&seat("agent", "bo"));
    let take = |id: &str| Stated::Take(Taking::Task(Id(id.to_owned())));
    world.must("bo", Some(seat("agent", "bo")), take("task-1"));
    for named in ["a", "b", "c"] {
        world
            .signal::<Fetch>(&pull("bo", named, &["task-1"]))
            .unwrap();
    }
    world.now = Time(60 * 60);
    let mut later = send(&seat("agent", "bo"), Vec::new());
    later.content = Digest("y".to_owned());
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(later));
    world.must("bo", Some(seat("agent", "bo")), take("task-2"));
    let saw = world
        .state
        .entries
        .last()
        .map_or(0, |entry| entry.revision.0);

    let heard = world
        .signal::<Fetch>(&pull("bo", "d", &["task-1", "task-2"]))
        .unwrap();

    let Ok(Some(Signalled::Pull { turn: kept, .. })) = &heard.kept else {
        panic!("the pull kept no turn: {heard:?}");
    };
    let fetched: Vec<&Id> = (turn::fetched(kept).iter())
        .map(|fetched| &fetched.task)
        .collect();
    assert_eq!(fetched, [&Id("task-2".to_owned())]);
    let id = Id("set aside:task-1:1:1".to_owned());
    let entry = Entry {
        generation: Generation(1),
        revision: Revision(saw + 1),
        time: Time(60 * 60),
        author: Author::Plane(Plane),
        act: Act::Reaction(Reaction::SetAside),
        declared: Declared::default(),
        digest: Digest(id.0.clone()),
        id,
        outcome: Outcome::Applied { due: Time(60 * 60) },
        effects: vec![Effect::from(one())],
    };
    assert_eq!(heard.due, [entry]);
    let [Fact::Task(Task::Waiting(waiting))] = &heard.facts[..] else {
        panic!("the pull moved {:?}", heard.facts);
    };
    let changed = waiting.history.formers.last().map(|former| former.changed);
    assert_eq!(
        (waiting.aside, changed),
        (Some(Time(60 * 60)), Some(Changed::TakenBack))
    );
    let owner = Seat {
        space: space(),
        role: name("owner"),
        point: space().0,
    };
    let told = [seat("agent", "ana"), owner].map(|seat| Served {
        seat,
        word: Item::Aside,
        fact: one(),
    });
    assert_eq!(heard.heads, told);
}

/// The bindings a signal at a seat that parties hold may be made under are tried with the one of
/// exactly that seat first, then in the order they were taken, and only bindings count.
///
/// Scenario: the live holds of `review/space` (§4.6, §3.1): a binding of the prefix `review/`
/// taken first, a binding of exactly `review/space` taken next, a registration taken before both,
/// a later binding of exactly the seat, and a binding that ended.
///
/// Expected behavior:
/// - the bindings come in the order: the first of exactly the seat, the later one of exactly the
///   seat, then the prefix's; the registration and the ended hold are left out.
#[test]
fn the_bindings_at_a_seat_that_parties_hold_are_tried_exact_first_then_by_when_each_was_taken() {
    let space = munus_kernel::shape::ledger::Space(name("space"));
    let live = |id: &str, holder: Holder, region: Region, taken: u64| Live {
        id: Id(id.to_owned()),
        holder,
        region,
        units: 1,
        limit: None,
        generation: Generation(1),
        token: Token {
            generation: Generation(1),
            revision: None,
        },
        began: Time(0),
        taken: Revision(taken),
        renewed: Time(0),
        source: None,
    };
    let by = |who: &str| Holder::Seat(seat("agent", who));
    let exact = || Region::Seat(seat("review", "space"));
    let prefix = Region::Prefix {
        space,
        role: name("review"),
        prefix: name(""),
    };
    let ended = live("ended", by("ana"), exact(), 0);
    let holds = [
        Hold::Live(live("prefix", by("ana"), prefix, 2)),
        Hold::Live(live("exact", by("bo"), exact(), 3)),
        Hold::Live(live(
            "registration",
            Holder::Principal(principal("cy")),
            exact(),
            1,
        )),
        Hold::Live(live("later", by("cy"), exact(), 5)),
        end::ended(&ended, Time(1), Ending::Release),
    ];

    let tried: Vec<&str> = turn::holders(&holds, &seat("review", "space"))
        .iter()
        .map(|binding| binding.id.0.as_str())
        .collect();

    assert_eq!(tried, ["exact", "later", "prefix"]);
}

/// Under a role that matches by prefix, the binding taken of exactly a seat that parties hold is
/// tried first, before a wider one taken earlier.
///
/// Scenario: the live holds of `review/a/x` (§4.6, §3.1), of a role that matches by prefix: a
/// binding of the prefix `a` taken first, and a binding taken of `review/a/x`, which covers it and
/// every seat under it, taken next.
///
/// Expected behavior:
/// - the binding taken of `review/a/x` comes first, then the prefix's.
#[test]
fn a_binding_taken_of_exactly_a_seat_under_a_prefix_is_tried_first() {
    let space = crate::talk::space();
    let prefixed = |id: &str, prefix: &str, taken: u64| {
        Hold::Live(Live {
            id: Id(id.to_owned()),
            holder: Holder::Seat(seat("agent", "bo")),
            region: Region::Prefix {
                space: space.clone(),
                role: name("review"),
                prefix: name(prefix),
            },
            units: 1,
            limit: None,
            generation: Generation(1),
            token: Token {
                generation: Generation(1),
                revision: None,
            },
            began: Time(0),
            taken: Revision(taken),
            renewed: Time(0),
            source: None,
        })
    };
    let holds = [prefixed("wider", "a", 2), prefixed("exact", "a/x", 3)];

    let tried: Vec<&str> = turn::holders(&holds, &seat("review", "a/x"))
        .iter()
        .map(|binding| binding.id.0.as_str())
        .collect();

    assert_eq!(tried, ["exact", "wider"]);
}

/// A cursor counts for the task it names alone and moves no position on the head; one of a task its
/// author does not hold keeps nothing.
///
/// Scenario: ana sends `x` and `y` to bo, who takes both (§4.6). bo's cursor names `task-2`, then
/// `task-1`; cy's cursor names `task-1`.
///
/// Expected behavior:
/// - after bo's first, `task-2` alone is kept as shown, under its first custody;
/// - after his second, each of the two is;
/// - no position is kept of `agent/bo`, whose news nobody reported;
/// - cy's is heard and keeps nothing.
#[test]
fn a_cursor_counts_for_the_task_it_names_alone_and_moves_no_position() {
    let mut world = World::new(&AGENTS, &[]);
    for content in ["x", "y"] {
        let mut stated = send(&seat("agent", "bo"), Vec::new());
        stated.content = munus_kernel::shape::ledger::Digest(content.to_owned());
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    }
    for id in ["task-1", "task-2"] {
        world.must(
            "bo",
            Some(seat("agent", "bo")),
            Stated::Take(Taking::Task(Id(id.to_owned()))),
        );
    }
    let show = |who: &str, task: &str| Show {
        credential: Credential(who.to_owned()),
        task: Id(task.to_owned()),
    };

    let heard = world.signal::<Sight>(&show("bo", "task-2")).unwrap();
    let after_one = world.state.reported.clone();
    world.signal::<Sight>(&show("bo", "task-1")).unwrap();
    let after_both = world.state.reported.clone();
    let cys = world.signal::<Sight>(&show("cy", "task-1"));

    let [first, second] = ["task-1", "task-2"].map(|id| (Id(id.to_owned()), 0));
    assert!(matches!(
        heard.kept,
        Ok(Some(Signalled::Cursor { place: None, .. }))
    ));
    assert_eq!(after_one, [second.clone()].into());
    assert_eq!(after_both, [first, second].into());
    assert!(world.state.places.is_empty());
    assert_eq!(cys.map(|heard| heard.kept), Ok(Ok(None)));
    assert_eq!(world.state.reported, after_both);
}

/// A release gives a task back to its seat, counted once towards the line of releases, landing
/// the take first for a holder of its seat; a stranger's is refused, and the twelfth sets the task
/// aside in the step that records it, telling its sender and the scope's owner.
///
/// Scenario: ana sends `x` to bo; bo releases it without taking it; cy releases it (§4.4, §4.5).
/// Then the task is put as released 10 times, and bo takes it and releases it, twice.
///
/// Expected behavior:
/// - bo's release records `take` then `release`, and the task is waiting, its releases 1, its
///   custody a former one that ended `released`;
/// - cy's release is refused `not_custodian`;
/// - the eleventh release records its `release` alone, tells no one, and the task waits;
/// - the twelfth release records its `release`, then the plane's `set aside` following it (§8.2),
///   with nothing due before it;
/// - the task is set aside, and its `aside` is served to ana's seat, then to the scope's `owner`
///   seat, and nothing else is.
#[test]
fn a_release_gives_a_task_back_and_counts_towards_its_line() {
    let mut world = sent(&seat("agent", "bo"));
    let release = || Stated::Release(Releasing::Task(one()));
    let released = by(&mut world, "bo", release());
    assert_eq!(
        words(&released)
            .iter()
            .map(|(act, _)| *act)
            .collect::<Vec<_>>(),
        [Act::Take, Act::Release]
    );
    let found = world.task(&one()).cloned().unwrap();
    assert_eq!(task::position(&found), task::Position::Waiting);
    let history = task::history(&found);
    assert_eq!(history.releases, 1);
    assert_eq!(
        history.formers.last().map(|former| former.changed),
        Some(Changed::Released)
    );
    assert_eq!(
        by(&mut world, "cy", release()),
        Ok(Err(refusal("not_custodian")))
    );
    if let Some(munus_kernel::shape::ledger::Fact::Task(Task::Waiting(Waiting {
        history, ..
    }))) = world.state.facts.get_mut(&one())
    {
        history.releases = 10;
    }
    let take = || Stated::Take(Taking::Task(one()));
    world.must("bo", Some(seat("agent", "bo")), take());
    let eleventh = by(&mut world, "bo", release());
    assert_eq!(
        words(&eleventh)
            .iter()
            .map(|(act, _)| *act)
            .collect::<Vec<_>>(),
        [Act::Release]
    );
    assert!(matches!(&eleventh, Ok(Ok(verdict)) if verdict.heads.is_empty()));
    let found = world.task(&one()).cloned().unwrap();
    assert_eq!(task::position(&found), task::Position::Waiting);
    world.must("bo", Some(seat("agent", "bo")), take());
    let twelfth = by(&mut world, "bo", release());

    let acts: Vec<Act> = words(&twelfth).iter().map(|(act, _)| *act).collect();
    assert_eq!(acts, [Act::Release, Act::Reaction(Reaction::SetAside)]);
    let Ok(Ok(verdict)) = &twelfth else {
        panic!("the twelfth release came to {twelfth:?}");
    };
    assert_eq!((verdict.due.len(), verdict.follows.len()), (0, 1));
    let found = world.task(&one()).cloned().unwrap();
    assert_eq!(task::position(&found), task::Position::SetAside);
    let owner = Seat {
        space: space(),
        role: name("owner"),
        point: space().0,
    };
    let told = [seat("agent", "ana"), owner].map(|seat| Served {
        seat,
        word: Item::Aside,
        fact: one(),
    });
    assert_eq!(verdict.heads, told);
}

/// A pull fetching a task at its seat that another runtime holds is refused `not_held`.
///
/// Scenario: ana sends `x` to bo, who takes it (§4.6); the task's custody is then put as cy's
/// runtime at `agent/bo`; bo pulls `u` fetching it.
///
/// Expected behavior:
/// - the pull is refused `not_held`, and no turn is kept.
#[test]
fn a_pull_of_a_task_another_runtime_holds_is_refused_not_held() {
    let mut world = sent(&seat("agent", "bo"));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    if let Some(Fact::Task(Task::Taken(Taken { custody, .. }))) = world.state.facts.get_mut(&one())
    {
        custody.custodian = Custodian::Runtime(Runtime {
            principal: principal("cy"),
            seat: seat("agent", "bo"),
            incarnation: Generation(1),
        });
    }

    let heard = world.signal::<Fetch>(&pull("bo", "u", &["task-1"]));

    assert_eq!(code(&heard), Some("not_held".to_owned()));
    assert!(world.state.turns.is_empty());
}

/// A cursor of a task at a seat that parties hold counts for it where its author's agent's seat
/// holds the task there; another holder's keeps nothing.
///
/// Scenario: ana sends `x` to `review/space`, which ana and bo each hold by a binding of their
/// agent's seat, and bo takes it as `agent/bo` (§4.4, §4.6). ana's cursor shows the task, then
/// bo's.
///
/// Expected behavior:
/// - ana's is heard and keeps nothing;
/// - bo's keeps the task as shown, under its first custody, and nothing of any seat.
#[test]
fn a_cursor_of_a_task_at_a_seat_that_parties_hold_counts_for_the_agent_s_seat_that_holds_it() {
    let mut world = sent(&seat("review", "space"));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    let show = |who: &str| Show {
        credential: Credential(who.to_owned()),
        task: one(),
    };

    let other = world.signal::<Sight>(&show("ana")).unwrap();
    let kept = world.state.reported.clone();
    world.signal::<Sight>(&show("bo")).unwrap();

    assert_eq!(other.kept, Ok(None));
    assert!(kept.is_empty());
    assert_eq!(world.state.reported, [(one(), 0)].into());
    assert!(world.state.places.is_empty());
}

/// A cursor of a task at a seat its author attends but does not hold keeps nothing.
///
/// Scenario: ana sends `x` to bo, who does not take it (§4.6); bo's cursor shows the task.
///
/// Expected behavior:
/// - the cursor is heard and keeps nothing, and no cursor is kept for bo.
#[test]
fn a_cursor_of_a_task_its_author_does_not_hold_keeps_nothing() {
    let mut world = sent(&seat("agent", "bo"));

    let heard = world.signal::<Sight>(&Show {
        credential: Credential("bo".to_owned()),
        task: one(),
    });

    assert_eq!(heard.map(|heard| heard.kept), Ok(Ok(None)));
    assert!(world.state.reported.is_empty());
}

/// A pull fetches only a task at the seat it pulls at: a task at a seat that parties hold, which
/// its puller took on as the agent's seat it pulls at, is not held there, as the model refuses it.
///
/// Scenario: ana sends `x` to `review/space`, which bo holds as `agent/bo`; bo takes it as
/// `agent/bo`, so its custodian is that agent's seat; bo pulls `u` at `agent/bo` fetching it
/// (§4.6).
///
/// Expected behavior:
/// - the pull is refused `not_held`, and no turn is kept.
#[test]
fn a_pull_of_a_task_at_another_seat_its_puller_took_as_the_seat_it_pulls_at_is_not_held() {
    let mut world = sent(&seat("review", "space"));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );

    let heard = world.signal::<Fetch>(&pull("bo", "u", &["task-1"]));

    assert_eq!(code(&heard), Some("not_held".to_owned()));
    assert!(world.state.turns.is_empty());
}
