// SPDX-License-Identifier: Apache-2.0
//! P1, P10 and P14 held on walks of one role drawn from a seed, and the two takes of a last place
//! searched in both orders.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Releasing, Stated, Taking};
use munus_kernel::seats::declare::{self, Declaration};
use munus_kernel::seats::end::Release;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::Verdict;
use munus_kernel::shape::ledger::{Generation, Time};
use munus_kernel::shape::machine::Values;
use munus_kernel::shape::seats::{
    Breaks, Eligible, Holder, Lease, Match, Places, Region, Role, Seat,
};

use crate::ledger::seeded::Seeded;
use crate::seats::laws::holds;
use crate::seats::properties::{p1, p10, p14};
use crate::seats::walk::{Walk, agent};
use crate::talk::{principal, seat};

/// How many walks, and how many moves each makes.
const WALKS: u64 = 200;
const MOVES: usize = 40;

/// The principals that act on a walk.
const WHO: [&str; 3] = ["ana", "bo", "cy"];

/// The points a take names.
const POINTS: [&str; 3] = ["a", "a/x", "b"];

/// Every seat a hold on a walk can cover, a point under each taken one among them.
fn universe() -> Vec<Seat> {
    ["a", "a/x", "a/y", "a/x/z", "b", "b/x", "c"]
        .into_iter()
        .map(|point| seat("agent", point))
        .collect()
}

/// Returns the role `agent` drawn from `seeded`: its places, its match, who may take it, its
/// lease and term, kept alive by no heartbeat, and its delay.
fn drawn(seeded: &mut Seeded) -> Role {
    let upper = 1 + u32::try_from(seeded.below(3)).unwrap_or_default();
    let matching = [Match::Exact, Match::Prefix][usize::from(seeded.below(2) == 1)];
    let eligible = match seeded.below(3) {
        0 => Eligible::Any,
        1 => Eligible::Principals(vec![principal("ana"), principal("bo")]),
        _ => Eligible::Declarer,
    };
    let lease = (seeded.below(2) == 1).then_some(Lease {
        silence: Time(6),
        breaks: Breaks::Work,
    });
    let declaration = Declaration {
        keys: Some(true),
        eligible: Some(eligible),
        places: Some(Places {
            lower: 1,
            upper: Some(upper),
        }),
        lease,
        term: (seeded.below(2) == 1).then_some(Time(15)),
        delay: (seeded.below(2) == 1).then_some(Time(3)),
        matching: Some(matching),
        keepalive: Some(false),
        ..Declaration::default()
    };
    let declarer = WHO[usize::try_from(seeded.below(3)).unwrap_or_default()];
    declare::role(agent(), &declaration, principal(declarer)).unwrap()
}

/// What one walk did, counted over every walk so that the cases each property judges are known
/// to be reached.
#[derive(Default)]
struct Reached {
    landed: usize,
    full: usize,
    not_eligible: usize,
    started: usize,
    lapsed: usize,
    released: usize,
    amended: usize,
}

impl Reached {
    /// Counts what `verdict`, of `stated`, did.
    fn count(&mut self, stated: &Stated, verdict: &Verdict) {
        self.lapsed += verdict.due.len();
        let code = verdict
            .act
            .as_ref()
            .err()
            .map(|refusal| refusal.code.0.as_str());
        match (stated, code) {
            (Stated::Take(Taking::Seat(take)), None) => {
                self.landed += 1;
                self.started += usize::from(take.incarnation.is_none() && verdict.facts.len() == 1);
            }
            (Stated::Take(_), Some("full")) => self.full += 1,
            (Stated::Take(_), Some("not_eligible")) => self.not_eligible += 1,
            (Stated::Release(_), None) => self.released += 1,
            (Stated::Rule(_), None) => self.amended += 1,
            (Stated::Take(_) | Stated::Release(_) | Stated::Rule(_), Some(_))
            | (Stated::Take(Taking::Task(_) | Taking::Amendment(_)), None)
            | (
                Stated::Send(_)
                | Stated::Ask(_)
                | Stated::Revoke(_)
                | Stated::Report(_)
                | Stated::Answer(_)
                | Stated::Refuse(_)
                | Stated::Cancel(_)
                | Stated::Amend(_)
                | Stated::Attend(_)
                | Stated::Witness(_)
                | Stated::Assign(_)
                | Stated::Apply(_),
                _,
            ) => {}
        }
    }
}

/// Makes one move of `walk` drawn from `seeded`: a take, a release, an amendment of the role's
/// places, or a wait.
fn step(walk: &mut Walk, seeded: &mut Seeded) -> Option<(Stated, Verdict)> {
    walk.wait(seeded.below(3));
    let who = WHO[usize::try_from(seeded.below(3)).unwrap_or_default()];
    let stated = match seeded.below(10) {
        0..=5 => {
            let point = POINTS[usize::try_from(seeded.below(3)).unwrap_or_default()];
            let incarnation = match seeded.below(4) {
                0 => Some(Generation(1)),
                1 => Some(Generation(2)),
                _ => None,
            };
            let stated = Stated::Take(Taking::Seat(Take {
                seat: seat("agent", point),
                incarnation,
            }));
            return walk
                .act(who, None, stated.clone())
                .map(|verdict| (stated, verdict));
        }
        6 | 7 => {
            let live = walk.live();
            let index = usize::try_from(seeded.below(u64::try_from(live.len()).ok()?)).ok()?;
            let hold = live.get(index)?;
            let (Holder::Principal(holder), point) = (&hold.holder, point(&hold.region)) else {
                return None;
            };
            let by = if seeded.below(4) == 0 {
                who
            } else {
                holder.0.0.as_str()
            }
            .to_owned();
            let stated = Stated::Release(Releasing::Hold(Release {
                hold: hold.id.clone(),
            }));
            let at = Some(seat("agent", &point));
            return walk
                .act(&by, at, stated.clone())
                .map(|verdict| (stated, verdict));
        }
        8 => Stated::Rule(Rule::Role {
            name: agent(),
            declaration: Declaration {
                places: Some(Places {
                    lower: 1,
                    upper: Some(1 + u32::try_from(seeded.below(3)).unwrap_or_default()),
                }),
                ..Declaration::default()
            },
        }),
        _ => {
            walk.wait(1 + seeded.below(5));
            return None;
        }
    };
    walk.act("owner", None, stated.clone())
        .map(|verdict| (stated, verdict))
}

/// The point a release is made as for a hold of `region`: its seat's, or its prefix.
fn point(region: &Region) -> String {
    match region {
        Region::Seat(seat) => seat.point.0.clone(),
        Region::Prefix {
            space: _,
            role: _,
            prefix,
        } => prefix.0.clone(),
        Region::Interval {
            space: _,
            role: _,
            within,
            from,
            to: _,
        } => format!("{}/{from}", within.0),
        Region::All { space: _, role: _ } => String::new(),
    }
}

/// On a walk of one role, no seat holds more than its places, no token of one place runs back,
/// and every holder was eligible when it took its hold.
///
/// Scenario: 200 walks of 40 moves, each drawn from its seed: the role `agent` drawn with one to
/// three places, matched exactly or by prefix, eligible to any principal, to ana and bo, or to
/// its declarer, with or without a lease of 6 and a term of 15, and with or without a delay of 3;
/// each move a take of `a`, `a/x` or `b` by ana, bo or cy, presenting no incarnation or one of
/// two, a release by the holder or another, the owner's amendment of the role's places, or a wait
/// (§3.2; §3.3; §8.1, step 4; §11, P1, P10, P14).
///
/// Expected behavior:
/// - after every move, P1, P10 and P14 hold;
/// - over all walks, takes land, are refused `full` and `not_eligible`, start a registration
///   again, holds lapse on a take's way, releases land and the role's places are amended.
#[test]
fn on_a_walk_no_seat_is_over_its_places_no_token_runs_back_and_every_holder_was_eligible() {
    let universe = universe();
    let mut reached = Reached::default();
    for seed in 0..WALKS {
        let mut seeded = Seeded::new(seed);
        let mut walk = Walk::new(drawn(&mut seeded));
        for _ in 0..MOVES {
            if let Some((stated, verdict)) = step(&mut walk, &mut seeded) {
                reached.count(&stated, &verdict);
            }
            let held = p1(&walk.state, &universe)
                .and_then(|()| p10(&walk.run))
                .and_then(|()| p14(&walk.run));
            assert_eq!(held, Ok(()), "seed {seed}");
        }
    }
    let Reached {
        landed,
        full,
        not_eligible,
        started,
        lapsed,
        released,
        amended,
    } = reached;
    for (what, count) in [
        ("landed", landed),
        ("full", full),
        ("not_eligible", not_eligible),
        ("started", started),
        ("lapsed", lapsed),
        ("released", released),
        ("amended", amended),
    ] {
        assert!(count > 0, "no walk reached {what}");
    }
}

/// Of two takes of the last place, in either order, the ledger's order admits the first, and the
/// second is refused `full` exactly where the text counts a seat over its places.
///
/// Scenario: every case of: `agent` of one, two or three places, matched exactly or by prefix;
/// every place but one taken by other principals' registrations of `a`; and ana's take and bo's
/// take, of `a` or `a/x` each, made ana first and bo first (§3.3, rules 1 and 2; §8.1).
///
/// Expected behavior:
/// - the first in the order lands;
/// - the second is refused `full`, naming the first among the holders, where some seat it names
///   would hold more units than the places, counting by the laws' reading of the text the
///   registrations of `a`, the first take and its own; and lands where none would;
/// - P1 holds after each.
#[test]
fn of_two_takes_of_the_last_place_in_either_order_the_first_lands_and_the_second_is_full() {
    let mut cases = Vec::new();
    for upper in 1..=3_u32 {
        for matching in [Match::Exact, Match::Prefix] {
            for pair in [("a", "a"), ("a", "a/x"), ("a/x", "a"), ("a/x", "a/x")] {
                cases.push((upper, matching, [("ana", pair.0), ("bo", pair.1)]));
                cases.push((upper, matching, [("bo", pair.1), ("ana", pair.0)]));
            }
        }
    }
    let universe = universe();

    for (upper, matching, order) in cases {
        let case = format!("{upper} {matching:?} {order:?}");
        let mut walk = Walk::new(
            declare::role(
                agent(),
                &Declaration {
                    keys: Some(true),
                    eligible: Some(Eligible::Any),
                    places: Some(Places {
                        lower: 1,
                        upper: Some(upper),
                    }),
                    matching: Some(matching),
                    ..Declaration::default()
                },
                principal("owner"),
            )
            .unwrap(),
        );
        for filler in 1..upper {
            let filled = taken(&format!("f{filler}"), "a", &mut walk);
            assert_eq!(code(&filled), None, "{case}");
        }
        let first = taken(order[0].0, order[0].1, &mut walk);
        let second = taken(order[1].0, order[1].1, &mut walk);

        let (named, before) = (region(matching, order[1].1), region(matching, order[0].1));
        let fillers = region(matching, "a");
        let over = universe.iter().filter(|one| holds(&named, one)).any(|one| {
            let others = if holds(&fillers, one) { upper - 1 } else { 0 };
            others + u32::from(holds(&before, one)) + 1 > upper
        });
        assert_eq!(code(&first), None, "{case}");
        match &second.act {
            Err(refusal) if over => assert_eq!(
                (
                    refusal.code.0.as_str(),
                    held_by(&refusal.values, order[0].0)
                ),
                ("full", true),
                "{case}"
            ),
            Ok(_) if !over => {}
            Ok(_) | Err(_) => panic!("{case}: {:?}", second.act),
        }
        assert_eq!(p1(&walk.state, &universe), Ok(()), "{case}");
    }
}

/// Whether the holders a refusal names include `who`'s registration.
fn held_by(values: &Values, who: &str) -> bool {
    match values {
        Values::Holders(holders) => holders.contains(&Holder::Principal(principal(who))),
        Values::None
        | Values::Nearest(_)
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
        | Values::Past { line: _, until: _ }
        | Values::State(_) => false,
    }
}

/// Returns the verdict of `who`'s take of `agent/<point>` on `walk`.
fn taken(who: &str, point: &str, walk: &mut Walk) -> Verdict {
    let stated = Stated::Take(Taking::Seat(Take {
        seat: seat("agent", point),
        incarnation: None,
    }));
    walk.act(who, None, stated).unwrap()
}

/// The code of a verdict's refusal, where it is one.
fn code(verdict: &Verdict) -> Option<&str> {
    verdict
        .act
        .as_ref()
        .err()
        .map(|refusal| refusal.code.0.as_str())
}

/// The region a take of `agent/<point>` names under `matching`, by the text (§3.2, `match`).
fn region(matching: Match, point: &str) -> Region {
    match matching {
        Match::Prefix => Region::Prefix {
            space: crate::talk::space(),
            role: agent(),
            prefix: munus_kernel::shape::ledger::Name(point.to_owned()),
        },
        Match::Exact | Match::Interval => Region::Seat(seat("agent", point)),
    }
}
