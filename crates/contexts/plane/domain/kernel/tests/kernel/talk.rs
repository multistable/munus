// SPDX-License-Identifier: Apache-2.0
//! The caller of a decider, for the tests of the deciders, and the world of answers they are
//! asked in: one space, `work`, whose owner is `owner`, with a role `agent` whose seats are its
//! keys.

use munus_kernel::acts::{Made, Stated};
use munus_kernel::rules::guards::{self, Guard};
use munus_kernel::seats::declare::{self, Declaration};
use munus_kernel::shape::act::{self, Act};
use munus_kernel::shape::ask::{
    Answers, Asked, Decider, NotBuilt, Question, Verdict, decide, kind,
};
use munus_kernel::shape::ledger::{
    Bookmark, Digest, Fact, Generation, Grouped, Id, Measure, Name, Revision, Space, Time,
};
use munus_kernel::shape::parties::{Attributes, Author, Chain, Credential, Party, Principal};
use munus_kernel::shape::rules::{
    Bound, Clause, Layer, Line, Modal, Reads, RolloutState, Scope, Share,
};
use munus_kernel::shape::seats::{Eligible, Hold, Holder, Live, Region, Role, Seat, Token};
use munus_kernel::shape::task::Stamp;

/// The most rounds a conversation makes before the test fails.
const ROUNDS: usize = 16;

/// Calls `D` until it returns its output or stops as not built, answering each round's
/// questions from `world`, in which no wake is owed where it does not say what is; returns what it
/// gave and the questions of each round.
pub fn converse<D: Decider>(
    happened: &D::Happened,
    world: &Answers,
) -> (Result<D::Output, NotBuilt>, Vec<Vec<Question>>) {
    let mut known = Answers::default();
    let mut rounds = Vec::new();
    for _ in 0..ROUNDS {
        match decide::<D>(happened, Time(0), &known).unwrap() {
            Asked::Output(output) => return (Ok(output), rounds),
            Asked::NotBuilt(what) => return (Err(what), rounds),
            Asked::Missed(missed) => return (Err(missed.stop), rounds),
            Asked::Questions(questions) => {
                for question in &questions {
                    if known.fill(question, world) {
                        continue;
                    }
                    let Question::Waking(region) = question else {
                        panic!("the world holds no answer to {question:?}");
                    };
                    known.put::<kind::Waking>(region.clone(), Vec::new());
                }
                rounds.push(questions);
            }
        }
    }
    panic!("no output after {ROUNDS} rounds: {rounds:?}")
}

/// The kind of each question, round by round, as one line a round.
pub fn kinds(rounds: &[Vec<Question>]) -> Vec<String> {
    rounds
        .iter()
        .map(|round| {
            round
                .iter()
                .map(|question| {
                    let named = format!("{question:?}");
                    named.split('(').next().unwrap_or_default().to_owned()
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

/// The code and the rule of a verdict's refusal, where it is one.
pub fn refusal(verdict: &Verdict) -> Option<(&str, Option<&str>)> {
    verdict.act.as_ref().err().map(|refused| {
        (
            refused.code.0.as_str(),
            refused.rule.as_ref().map(|rule| rule.0.as_str()),
        )
    })
}

/// The whole verdict of an act refused with `code`, under `rule`, on whose way nothing fell due:
/// no entry, and no fact, budget, measure, head, receipt or signal of its own.
pub fn refused_whole(code: &str, rule: Option<&str>) -> Verdict {
    Verdict {
        due: Vec::new(),
        act: Err(munus_kernel::shape::machine::Refusal {
            code: name(code),
            rule: rule.map(name),
            values: munus_kernel::shape::machine::Values::None,
        }),
        facts: Vec::new(),
        measures: Vec::new(),
        budgets: Vec::new(),
        heads: Vec::new(),
        receipt: None,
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

/// A name.
pub fn name(text: &str) -> Name {
    Name(text.to_owned())
}

/// The space.
pub fn space() -> Space {
    Space(name("work"))
}

/// The space as a scope.
pub fn scope() -> Scope {
    Scope::Space(space())
}

/// The seat of `role` at `point`.
pub fn seat(role: &str, point: &str) -> Seat {
    Seat {
        space: space(),
        role: name(role),
        point: name(point),
    }
}

/// The principal named `who`.
pub fn principal(who: &str) -> Principal {
    Principal(name(who))
}

/// An act by `who`, as `seat`, under the id `id`.
pub fn made(who: &str, seat: Option<Seat>, id: &str, stated: Stated) -> Made {
    Made {
        credential: Credential(who.to_owned()),
        space: space(),
        seat,
        capacity: None,
        under: None,
        id: Id(id.to_owned()),
        digest: Digest(format!("{id}'s")),
        stated,
    }
}

/// A role's declaration of an agent: its seats are its keys, any principal eligible.
pub fn declaration() -> Declaration {
    Declaration {
        keys: Some(true),
        eligible: Some(Eligible::Any),
        places: None,
        carries: Vec::new(),
        lease: None,
        term: None,
        delay: None,
        matching: None,
        keepalive: None,
    }
}

/// The role `agent`, declared by the owner, any principal eligible.
pub fn agent() -> Role {
    declare::role(name("agent"), &declaration(), principal("owner")).unwrap()
}

/// `who`'s live registration of `seat`, made at revision `revision`.
pub fn registration(who: &str, at: &Seat, revision: u64) -> Live {
    Live {
        id: Id(format!("{who}'s hold")),
        holder: Holder::Principal(principal(who)),
        region: Region::Seat(at.clone()),
        units: 1,
        limit: Some(1),
        generation: Generation(1),
        token: Token {
            generation: Generation(1),
            revision: Some(Revision(revision)),
        },
        began: Time(0),
        taken: Revision(revision),
        renewed: Time(0),
        source: None,
    }
}

/// The revision the answers are read at.
pub fn at(revision: u64) -> Bookmark {
    Bookmark {
        generation: Generation(1),
        revision: Revision(revision),
    }
}

/// A clause of the grammar, the line of the guard named `guard` at §6.7's default, with the
/// grammar's effect.
pub fn line(guard: &str) -> Clause {
    let bound = match guard {
        "hops" => Bound::Count(4),
        "unattended" => Bound::Count(20),
        "gated" => Bound::Count(100),
        "selections" => Bound::Count(10_000),
        "rate" => per(30, 3_600),
        "burst" => per(10, 60),
        "limit for a pair" => per(20, 86_400),
        "share" => Bound::Share(Share::new(1, 2).unwrap()),
        _ => Bound::Length(Time(86_400)),
    };
    lined(guard, bound)
}

/// A clause of the grammar, the line of the guard named `guard` at `bound`, with the grammar's
/// effect for that guard, or a refusal where it has none at admission.
pub fn lined(guard: &str, bound: Bound) -> Clause {
    let effect = Guard::named(guard)
        .and_then(guards::effect)
        .unwrap_or(munus_kernel::shape::rules::Effect::Refuse);
    Clause {
        name: name(guard),
        scope: scope(),
        layer: Layer::Grammar,
        modal: Modal::MustNot,
        rollout: RolloutState::Enforce,
        reads: Reads::Line(Line { bound }),
        effect,
    }
}

/// A count over a window of `seconds`.
pub const fn per(count: u32, seconds: u64) -> Bound {
    Bound::PerWindow {
        count,
        window: Time(seconds),
    }
}

/// A world in which each credential of `who` is its principal, and nothing is recorded under
/// the id `id` by any of them as any seat of `seats`, nor as none; and no live hold covers any
/// seat of `seats`, until the test that builds it says one does.
pub fn world(who: &[&str], id: &str, seats: &[Seat]) -> Answers {
    let mut world = Answers::default();
    for at in seats {
        world.put::<kind::Holders>(at.clone(), Vec::new());
    }
    for one in who {
        world.put::<kind::Principal>(
            Credential((*one).to_owned()),
            (principal(one), Attributes::new()),
        );
        world.put::<kind::Entry>((principal(one), None, Id(id.to_owned())), None);
        for at in seats {
            world.put::<kind::Entry>((principal(one), Some(at.clone()), Id(id.to_owned())), None);
        }
    }
    world
}

/// The answers of a world in which `ana`, `bo` and `cy` each hold their agent's seat, the
/// rules in force are `lines`, and `counted` messages already count in ana's group of the
/// repeats guard to bo.
pub fn sending(lines: Vec<Clause>, counted: i64) -> Answers {
    let (ana, bo) = (seat("agent", "ana"), seat("agent", "bo"));
    let mut world = world(&["ana", "bo", "cy"], "s1", &[ana.clone(), bo.clone()]);
    world.put::<kind::Chain>(
        (principal("ana"), ana.clone(), None),
        Some(Chain {
            registration: registration("ana", &ana, 2),
            binding: None,
        }),
    );
    world.put::<kind::Chain>((principal("cy"), ana.clone(), None), None);
    world.put::<kind::Holders>(ana.clone(), vec![Hold::Live(registration("ana", &ana, 2))]);
    world.put::<kind::Role>(name("agent"), Some(agent()));
    world.put::<kind::Rules>((scope(), Act::Send), lines);
    world.put::<kind::Measure>(
        (
            Measure {
                name: name("repeats"),
            },
            vec![
                Grouped::Party(Party::Seat(ana.clone())),
                Grouped::Party(Party::Seat(bo.clone())),
                Grouped::Digest(Digest("x".to_owned())),
                Grouped::About(None),
            ],
            Time(0),
        ),
        counted,
    );
    world.put::<kind::Holders>(
        bo,
        vec![Hold::Live(registration("bo", &seat("agent", "bo"), 3))],
    );
    world.put::<kind::OpenTurn>((Id("ana's hold".to_owned()), ana), None);
    world.put::<kind::Door>(Id("bo's hold".to_owned()), None);
    world.put::<kind::Card>(Id("bo's hold".to_owned()), None);
    world.put::<kind::Keyed>((Id("bo's hold".to_owned()), seat("agent", "bo")), None);
    world.put::<kind::Revision>((), at(5));
    world.put::<kind::Made>((name("message"), 1), Id("message-1".to_owned()));
    world.put::<kind::Made>((name("task"), 1), Id("task-1".to_owned()));
    world
}

/// Returns the id of a hold, live or ended.
pub const fn held(hold: &Hold) -> &Id {
    match hold {
        Hold::Live(live) => &live.id,
        Hold::Ended(ended) => &ended.id,
    }
}

/// Returns the id of the live hold `fact` is, where it is one: the hold a take or a bind made.
pub fn live_hold(fact: &Fact) -> Option<Id> {
    match fact {
        Fact::Hold(Hold::Live(live)) => Some(live.id.clone()),
        Fact::Hold(Hold::Ended(_))
        | Fact::Role(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}

/// Returns ana's send of `x` to bo under the id `s1`, gated on an approval that names no witness,
/// admitted at 0 and waiting under the id `id` the plane made for it, its task's deadline fourteen
/// days on and its expiry one (§5).
pub fn gated(id: &str) -> act::Gated {
    let day = 24 * 60 * 60;
    act::Gated::Waiting(act::Waiting {
        id: Id(id.to_owned()),
        act: Id("s1".to_owned()),
        author: Author::Principal {
            principal: principal("ana"),
            seat: seat("agent", "ana"),
            capacity: None,
            chain: Vec::new(),
        },
        digest: Digest("s1's".to_owned()),
        waits: act::Waits::Approval(Vec::new()),
        expires: Time(day),
        admitted: Time(0),
        opens: act::Opens::Send(act::Send {
            to: seat("agent", "bo"),
            content: Digest("x".to_owned()),
            deadline: Time(14 * day),
            parent: None,
            stamp: Stamp {
                depth: 1,
                nearest: Vec::new(),
            },
            turn: None,
            budgets: Vec::new(),
            wake: false,
        }),
    })
}
