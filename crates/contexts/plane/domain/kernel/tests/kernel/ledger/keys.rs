// SPDX-License-Identifier: Apache-2.0
//! The keys a fact is found by (§1.2, §1.4): each fact of a send at each state it passes
//! through, from the take of its seats to its end, and a fact of each other kind and case,
//! each against its whole keys.

use munus_kernel::acts::{Releasing, Stated, Taking};
use munus_kernel::ledger::keys::{self, With};
use munus_kernel::rules::guards;
use munus_kernel::saying::on::Report;
use munus_kernel::saying::task;
use munus_kernel::seats::declare;
use munus_kernel::seats::end::Release;
use munus_kernel::seats::read;
use munus_kernel::seats::region;
use munus_kernel::shape::act;
use munus_kernel::shape::ledger::{Counts, Digest, Fact, Grouped, Id, Keys, Measure, Name, Time};
use munus_kernel::shape::parties::Party;
use munus_kernel::shape::saying::{self, ClosingRule, Rest};
use munus_kernel::shape::seats::{
    Ended, Ending, Hold, Holder, Lapse, Offer, Offeree, Offering, Region, Seat,
};
use munus_kernel::shape::task::{Gated, Task};

use crate::saying::acts::sets::under;
use crate::saying::acts::{by, one, sent};
use crate::saying::world::World;
use crate::talk::{agent, declaration, gated, name, principal, registration, seat};

/// Fourteen days: the deadline a send that states none gives its task (§4.2).
const FORTNIGHT: Time = Time(14 * 24 * 60 * 60);

/// The keys of the fact `id` of `world`, given what they need of the state: a hold's role, by its
/// region, and a task's message.
fn keyed(world: &World, id: &str) -> Keys {
    let fact = world
        .state
        .facts
        .get(&Id(id.to_owned()))
        .unwrap_or_else(|| panic!("no fact {id}"));
    let role = match fact {
        Fact::Hold(hold) => world.state.roles.get(region::of(read::held(hold).1).1),
        Fact::Role(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    };
    let message =
        task::of(fact).and_then(|found| match world.state.facts.get(task::message(found)) {
            Some(Fact::Message(message)) => Some(message),
            Some(
                Fact::Role(_)
                | Fact::Hold(_)
                | Fact::Task(_)
                | Fact::Gated(_)
                | Fact::Offer(_)
                | Fact::Set(_)
                | Fact::Clause(_)
                | Fact::PlanIndex(_)
                | Fact::Wakes(_),
            )
            | None => None,
        });
    keys::of(fact, &With { role, message })
}

/// The party `agent/<who>`.
fn party(who: &str) -> Party {
    Party::Seat(seat("agent", who))
}

/// The region of `seat` alone.
const fn at(seat: Seat) -> Region {
    Region::Seat(seat)
}

/// The id `text`.
fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// What a task to `to` sent by `by` counts in `name`: at its address, and at its address and its
/// sender's principal, `task` once, since `since`.
fn count(name: &str, to: &Party, by: &str, task: &str, since: u64) -> Vec<Counts> {
    let at = |group: Vec<Grouped>| Counts {
        measure: Measure {
            name: Name(name.to_owned()),
        },
        group,
        once: id(task),
        since: Time(since),
    };
    vec![
        at(vec![Grouped::Party(to.clone())]),
        at(vec![
            Grouped::Party(to.clone()),
            Grouped::Principal(principal(by)),
        ]),
    ]
}

/// What a message of `x` from `from` to `to`, about nothing, counts in `repeats`, `once` once,
/// since `since`.
fn repeat(from: &Seat, to: &Seat, once: &str, since: u64) -> Counts {
    Counts {
        measure: guards::repeats(),
        group: guards::group(from, to, &Digest("x".to_owned()), None),
        once: id(once),
        since: Time(since),
    }
}

/// Keys of `parties`, `regions`, `due` and `counts`.
const fn keys_of(
    parties: Vec<Party>,
    regions: Vec<Region>,
    due: Option<Time>,
    counts: Vec<Counts>,
) -> Keys {
    Keys {
        parties,
        regions,
        within: Vec::new(),
        due,
        counts,
    }
}

/// `keys`, found within the seat `seat`, as a waiting task is (§8.4).
fn within(seat: &Seat, keys: Keys) -> Keys {
    Keys {
        within: vec![at(seat.clone())],
        ..keys
    }
}

/// Whether the fact `id` of `world` is a hold that has ended.
fn ended(world: &World, id: &Id) -> bool {
    match world.state.facts.get(id) {
        Some(Fact::Hold(hold)) => match hold {
            Hold::Ended(_) => true,
            Hold::Live(_) => false,
        },
        Some(
            Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_),
        )
        | None => false,
    }
}

/// Each fact of a send is keyed at each state it passes through, whole.
///
/// Scenario: four principals register their agents' seats, of a role with no lease and no term,
/// and ana and bo bind `review/space` as their agents' seats; ana sends `x` to bo at 0, with no
/// deadline stated; bo takes `task-1` at 50 and completes it at 60; then ana releases its hold of
/// `review/space` (§3.3, §4.2, §6.7).
///
/// Expected behavior:
/// - a registration is keyed by its region alone: its holder is a principal, no party;
/// - a binding by its holder's seat and its region, and after its release by its holder's seat
///   alone;
/// - no hold falls due, its role stating no lease and no term;
/// - `message-1` by ana's and bo's seats, and nothing else;
/// - `task-1`, waiting and then taken, by ana's and bo's seats, due at its fortnight's deadline,
///   counting in `unattended` at bo and at bo and ana's principal, itself once, and in `repeats`
///   from ana to bo, `message-1` once, each since 0, when it started, and not since 50, when it
///   was taken; and, waiting, found within bo's seat (§8.4);
/// - `task-1` completed by its parties alone: no due time and no count.
#[test]
fn each_fact_of_a_send_is_keyed_at_each_state_it_passes_through_whole() {
    let mut world = sent(&seat("agent", "bo"));
    let owed = vec![party("ana"), party("bo")];
    let open = keys_of(
        owed.clone(),
        Vec::new(),
        Some(FORTNIGHT),
        [
            count("unattended", &party("bo"), "ana", "task-1", 0),
            vec![repeat(
                &seat("agent", "ana"),
                &seat("agent", "bo"),
                "message-1",
                0,
            )],
        ]
        .concat(),
    );

    let registered = keyed(&world, "hold-1");
    let bound = keyed(&world, "hold-5");
    let message = keyed(&world, "message-1");
    let waiting = keyed(&world, "task-1");
    world.now = Time(50);
    let take = by(&mut world, "bo", Stated::Take(Taking::Task(one())));
    let taken = keyed(&world, "task-1");
    world.now = Time(60);
    let completion = Stated::Report(Report {
        task: one(),
        completion: true,
    });
    let completed = by(&mut world, "bo", completion);
    let closed = keyed(&world, "task-1");
    let release = Stated::Release(Releasing::Hold(Release { hold: id("hold-5") }));
    let let_go = by(&mut world, "ana", release);
    let released = keyed(&world, "hold-5");

    assert!(matches!(take, Ok(Ok(_))), "{take:?}");
    assert!(matches!(completed, Ok(Ok(_))), "{completed:?}");
    assert!(matches!(let_go, Ok(Ok(_))), "{let_go:?}");
    assert!(ended(&world, &id("hold-5")));
    assert_eq!(
        registered,
        keys_of(Vec::new(), vec![at(seat("agent", "ana"))], None, Vec::new())
    );
    assert_eq!(
        bound,
        keys_of(
            vec![party("ana")],
            vec![at(seat("review", "space"))],
            None,
            Vec::new()
        )
    );
    assert_eq!(message, keys_of(owed.clone(), Vec::new(), None, Vec::new()));
    assert_eq!(
        waiting,
        Keys {
            within: vec![at(seat("agent", "bo"))],
            ..open.clone()
        }
    );
    assert_eq!(taken, open);
    assert_eq!(closed, keys_of(owed, Vec::new(), None, Vec::new()));
    assert_eq!(
        released,
        keys_of(vec![party("ana")], Vec::new(), None, Vec::new())
    );
}

/// A hold of a role with a term falls due at its term's end while it is live, and keeps its
/// region after a lapse, whatever its role's `delay`, and after no other ending.
///
/// Scenario: ana's registration of `agent/ana`, taken at 0, of a role whose term is 100 and
/// which states no `delay`; then the same hold ended at 70 by each of the five lapses (`lease`,
/// `term`, `revoke`, `source` and `restore`), by a release and by a hand to bo's seat; and the
/// same five lapses under the role declared again with a `delay` of 30 (§3.2; §3.3, rules 2
/// and 4).
///
/// Expected behavior:
/// - live, it is keyed by its region, due at 100;
/// - ended by any of the five lapses, by its region, due at no time, with or without a `delay`:
///   a delay holds a take back, and moves no due time of the hold;
/// - released or handed, by nothing: a principal is no party, and it keeps no region.
#[test]
fn a_hold_is_due_while_live_and_keeps_its_region_after_every_lapse_and_no_other_ending() {
    let mut termed = declaration();
    termed.term = Some(Time(100));
    let role = declare::role(name("agent"), &termed, principal("owner")).unwrap();
    let mut delayed = termed.clone();
    delayed.delay = Some(Time(30));
    let delaying = declare::role(name("agent"), &delayed, principal("owner")).unwrap();
    let live = registration("ana", &seat("agent", "ana"), 3);
    let region = vec![at(seat("agent", "ana"))];
    let ending = |ending: Ending| {
        Fact::Hold(Hold::Ended(Ended {
            id: live.id.clone(),
            holder: live.holder.clone(),
            region: live.region.clone(),
            units: live.units,
            generation: live.generation,
            ended: Time(70),
            ending,
        }))
    };
    let with = With {
        role: Some(&role),
        message: None,
    };

    let keyed_live = keys::of(&Fact::Hold(Hold::Live(live.clone())), &with);
    let five = [
        Lapse::Lease,
        Lapse::Term,
        Lapse::Revoke,
        Lapse::Source,
        Lapse::Restore,
    ];
    let lapsed: Vec<Keys> = five
        .into_iter()
        .map(|lapse| keys::of(&ending(Ending::Lapse(lapse)), &with))
        .collect();
    let with_delay = With {
        role: Some(&delaying),
        message: None,
    };
    let delayed_lapses: Vec<Keys> = five
        .into_iter()
        .map(|lapse| keys::of(&ending(Ending::Lapse(lapse)), &with_delay))
        .collect();
    let released = keys::of(&ending(Ending::Release), &with);
    let handed = keys::of(
        &ending(Ending::Hand(Holder::Seat(seat("agent", "bo")))),
        &with,
    );

    assert_eq!((role.delay, delaying.delay), (None, Some(Time(30))));
    assert_eq!(
        keyed_live,
        keys_of(Vec::new(), region.clone(), Some(Time(100)), Vec::new())
    );
    assert_eq!(
        lapsed,
        vec![keys_of(Vec::new(), region.clone(), None, Vec::new()); 5]
    );
    assert_eq!(
        delayed_lapses,
        vec![keys_of(Vec::new(), region, None, Vec::new()); 5]
    );
    assert_eq!(released, Keys::default());
    assert_eq!(handed, Keys::default());
}

/// A copy under a set falls due at its deadline, which is its set's and which no `amend` moves, so
/// that the courier meets the end of a copy that a close detached; and its set at its deadline
/// while it is open and at no time once it has closed.
///
/// Scenario: ana and bo bind `review/space`; cy sends `x` there in two copies under the line
/// `one`, its deadline 1000; then the same set closed at 500, completed (§4.7).
///
/// Expected behavior:
/// - `task-1` is keyed by cy's and `review/space`'s seats, due at 1000, counting in
///   `unattended` at `review/space` and there at cy's principal, itself once, and in `repeats`
///   from cy there, `message-1` once, each since 0, and found within `review/space`;
/// - `set-1` by cy's seat, due at 1000, counting in nothing;
/// - closed, by cy's seat alone, due at no time.
#[test]
fn a_copy_under_a_set_and_its_set_are_each_due_at_the_set_s_deadline() {
    let world = under(ClosingRule::One, Rest::Cancel);
    let review = Party::Seat(seat("review", "space"));

    let copy = keyed(&world, "task-1");
    let set = keyed(&world, "set-1");
    let closed = match world.state.facts.get(&Id("set-1".to_owned())) {
        Some(Fact::Set(saying::Set::Open(open))) => keys::of(
            &Fact::Set(saying::Set::Closed(saying::Closed {
                id: open.id.clone(),
                root: open.root.clone(),
                sender: open.sender.clone(),
                principal: open.principal.clone(),
                line: open.line,
                rest: open.rest,
                default: open.default,
                deadline: open.deadline,
                of: open.of.clone(),
                tally: open.tally.clone(),
                ended: Time(500),
                ending: saying::Ending::Completed,
            })),
            &With::default(),
        ),
        other => panic!("an open set: {other:?}"),
    };

    assert_eq!(
        copy,
        within(
            &seat("review", "space"),
            keys_of(
                vec![party("cy"), review.clone()],
                Vec::new(),
                Some(Time(1_000)),
                [
                    count("unattended", &review, "cy", "task-1", 0),
                    vec![repeat(
                        &seat("agent", "cy"),
                        &seat("review", "space"),
                        "message-1",
                        0,
                    )],
                ]
                .concat()
            )
        )
    );
    assert_eq!(
        set,
        keys_of(vec![party("cy")], Vec::new(), Some(Time(1_000)), Vec::new())
    );
    assert_eq!(
        closed,
        keys_of(vec![party("cy")], Vec::new(), None, Vec::new())
    );
}

/// A gated act that waits is due at its expiry and counts in `repeats` as itself; once it has
/// passed, neither.
///
/// Scenario: ana's send of `x` to bo, gated and waiting as `gated-1`, admitted at 0 and expiring
/// a day on; then the same act passed at 10 (§5, §6.7).
///
/// Expected behavior:
/// - waiting, it is keyed by ana's and bo's seats, due a day on, counting in `repeats` from ana
///   to bo about nothing, `gated-1` once, since 0;
/// - passed, by the same seats alone.
#[test]
fn a_gated_act_counts_as_itself_while_it_waits_and_not_once_it_has_passed() {
    let waiting = gated("gated-1");
    let passed = match waiting.clone() {
        act::Gated::Waiting(was) => act::Gated::Passed(act::Passed {
            id: was.id,
            act: was.act,
            author: was.author,
            digest: was.digest,
            waits: was.waits,
            expires: was.expires,
            admitted: was.admitted,
            opens: was.opens,
            passed: Time(10),
        }),
        other @ (act::Gated::Passed(_) | act::Gated::Ended(_)) => {
            panic!("a gated act that waits: {other:?}")
        }
    };

    let keyed_waiting = keys::of(&Fact::Gated(waiting), &With::default());
    let keyed_passed = keys::of(&Fact::Gated(passed), &With::default());

    assert_eq!(
        keyed_waiting,
        keys_of(
            vec![party("ana"), party("bo")],
            Vec::new(),
            Some(Time(24 * 60 * 60)),
            vec![repeat(
                &seat("agent", "ana"),
                &seat("agent", "bo"),
                "gated-1",
                0
            )]
        )
    );
    assert_eq!(
        keyed_passed,
        keys_of(
            vec![party("ana"), party("bo")],
            Vec::new(),
            None,
            Vec::new()
        )
    );
}

/// A task at a cap counts in `gated` and in `repeats`, and not in `unattended`; a role is keyed by
/// nothing, and an offer by the seat it offers.
///
/// Scenario: ana sends `x` to bo, and `task-1` is put as waiting at a cap of bo's seat (§4.4,
/// §6.7); the role `agent`; an offer of `agent/bo` to bo (§3.3, rule 1).
///
/// Expected behavior:
/// - the task is keyed by ana's and bo's seats, found within bo's, where a step that frees a place
///   finds it, and, while it sleeps, due at its deadline alone, fourteen days on, since it starts at
///   the courier's step 7 only once room comes for it (§8.2), counting in `gated` at bo and at bo
///   and ana, itself once, and in `repeats` from ana to bo, `message-1` once (§6.7: a message counts
///   for the repeats guard while its task is unattended, a task gated at a cap included), each
///   since 0, and not in `unattended`;
/// - woken at 7, it is due at 7, keyed alike otherwise;
/// - the role by nothing;
/// - the offer by bo's seat alone.
#[test]
fn a_task_at_a_cap_counts_in_gated_and_repeats_a_role_is_keyed_by_nothing_and_an_offer_by_its_seat()
{
    let mut world = sent(&seat("agent", "bo"));
    let at_a_cap = match world.state.facts.get(&one()).cloned() {
        Some(Fact::Task(Task::Waiting(waiting))) => Fact::Task(Task::Gated(Gated {
            id: waiting.id,
            envelope: waiting.envelope,
            message: waiting.message,
            to: waiting.to,
            history: waiting.history,
        })),
        other => panic!("a task that waits: {other:?}"),
    };
    world.state.facts.insert(one(), at_a_cap);
    let offer = Offer {
        to: Offeree::Principal(principal("bo")),
        of: Offering::Seat(seat("agent", "bo")),
    };

    let capped = keyed(&world, "task-1");
    if let Some(Fact::Task(Task::Gated(gated))) = world.state.facts.get_mut(&one()) {
        gated.history.hands.next = Some(Time(7));
    }
    let woken = keyed(&world, "task-1");
    let role = keys::of(&Fact::Role(agent()), &With::default());
    let offered = keys::of(&Fact::Offer(offer), &With::default());

    let asleep = within(
        &seat("agent", "bo"),
        keys_of(
            vec![party("ana"), party("bo")],
            Vec::new(),
            Some(FORTNIGHT),
            [
                count("gated", &party("bo"), "ana", "task-1", 0),
                vec![repeat(
                    &seat("agent", "ana"),
                    &seat("agent", "bo"),
                    "message-1",
                    0,
                )],
            ]
            .concat(),
        ),
    );
    assert_eq!(capped, asleep);
    assert_eq!(
        woken,
        Keys {
            due: Some(Time(7)),
            ..asleep
        }
    );
    assert_eq!(role, Keys::default());
    assert_eq!(
        offered,
        keys_of(vec![party("bo")], Vec::new(), None, Vec::new())
    );
}

/// A task whose clock a question stops falls due at the earlier of its deadline and the
/// question's time to reply, so that the courier meets a reply that never came (§5; §8.2, step 3).
///
/// Scenario: ana sends `x` to bo, `task-1` with the deadline of fourteen days, and a question on it
/// waits since 0 for a reply by 100, and then by a time past the deadline (§4.3).
///
/// Expected behavior:
/// - it is due at 100, and then at its deadline.
#[test]
fn a_task_a_question_stops_is_due_at_the_earlier_of_its_deadline_and_its_time_to_reply() {
    let mut world = sent(&seat("agent", "bo"));
    let mut due = Vec::new();
    for by in [Time(100), Time(FORTNIGHT.0 + 5)] {
        let mut asked = world.task(&one()).cloned().expect("task-1");
        if let Task::Waiting(waiting) = &mut asked {
            waiting.history.pause.reply = Some(munus_kernel::shape::task::Reply {
                since: Time(0),
                by,
                asked: munus_kernel::shape::ledger::Revision(0),
            });
        }
        world.state.facts.insert(one(), Fact::Task(asked));
        due.push(keyed(&world, "task-1").due);
    }

    assert_eq!(due, [Some(Time(100)), Some(FORTNIGHT)]);
}
