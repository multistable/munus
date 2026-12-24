// SPDX-License-Identifier: Apache-2.0
//! The kept form of each key, held to a literal, so that a change of the form is seen as one.

use crate::Error;
use kernel::shape::ledger::{Digest, Generation, Grouped, Id, Name, Signal, Space};
use kernel::shape::parties::{Author, Capacity, Party, Plane, Principal, Selection};
use kernel::shape::rules::{Compartment, Enactment, Installation, Scope};
use kernel::shape::seats::{Region, Seat};
use kernel::shape::turn::Item;

use super::{
    author, entry_author, group, item, item_of, natural, number, party, region, role, rule, seat,
    signal, space, summed,
};

/// Returns the space of the given name.
fn named(name: &str) -> Space {
    Space(Name(name.to_owned()))
}

/// Returns the seat of a role at a point, in space `a`.
fn at(role: &str, point: &str) -> Seat {
    Seat {
        space: named("a"),
        role: Name(role.to_owned()),
        point: Name(point.to_owned()),
    }
}

/// Returns the principal `p` acting as the seat given, in the capacity and under the chain
/// given.
fn principal(seat: Seat, capacity: Option<Capacity>, chain: Vec<Generation>) -> Author {
    Author::Principal {
        principal: Principal(Name("p".to_owned())),
        seat,
        capacity,
        chain,
    }
}

/// A space and a seat are kept as these literals.
///
/// Scenario: the space `a`, and the seat of the role `agent` at the point `x/é` in it, whose
/// last character takes two bytes.
///
/// Expected behavior:
/// - the space is kept as its name, `a`;
/// - the seat is kept as `1:a5:agent4:x/é`: each text by its length in bytes.
#[test]
fn a_space_and_a_seat_are_kept_as_these_literals() {
    let a = named("a");

    let kept = (space(&a), seat(&at("agent", "x/é")));

    assert_eq!(kept, ("a", "1:a5:agent4:x/é".to_owned()));
}

/// An author is kept as the principal and its seat, whatever its capacity and chain, or the
/// plane.
///
/// Scenario: the principal `p` at the seat of `agent` at `p`, with no capacity and no chain; the
/// same in the capacity of another seat under a chain of one hold (§9, clause 3); and the plane.
///
/// Expected behavior:
/// - the first two are both kept as `principal(1:p1:a5:agent1:p)`;
/// - the plane is kept as `plane()`.
#[test]
fn an_author_is_kept_as_the_principal_and_its_seat_whatever_its_capacity_and_chain_or_the_plane() {
    let plain = principal(at("agent", "p"), None, Vec::new());
    let held = principal(
        at("agent", "p"),
        Some(Capacity::Seat(at("lock", "x"))),
        vec![Generation(3)],
    );

    let kept = [author(&plain), author(&held), author(&Author::Plane(Plane))];

    assert_eq!(
        kept,
        [
            "principal(1:p1:a5:agent1:p)",
            "principal(1:p1:a5:agent1:p)",
            "plane()"
        ]
    );
}

/// The scope's owner is kept as its principal, apart from the same principal at a seat.
///
/// Scenario: the principal `p` as the scope's owner, and `p` at the seat of `agent` at `p`.
///
/// Expected behavior:
/// - the owner is kept as `owner(1:p)`, and the principal at the seat as
///   `principal(1:p1:a5:agent1:p)`: two authors, kept apart.
#[test]
fn the_scope_s_owner_is_kept_as_its_principal_apart_from_the_same_principal_at_a_seat() {
    let owner = Author::Owner(Principal(Name("p".to_owned())));
    let at_seat = principal(at("agent", "p"), None, Vec::new());

    let kept = [author(&owner), author(&at_seat)];

    assert_eq!(kept, ["owner(1:p)", "principal(1:p1:a5:agent1:p)"]);
}

/// An entry's author is kept with its place among its act's entries: alone at the first, as an
/// author is, and with the place after it at each later one, apart from every author's form.
///
/// Scenario: the principal `p` at the seat of `agent` at `p`, kept for entries at the places 0, 1
/// and 12 among one act's entries; and the plane at place 0 (§9, clause 3).
///
/// Expected behavior:
/// - place 0 is kept as the author is, `principal(1:p1:a5:agent1:p)`, and the plane as `plane()`;
/// - places 1 and 12 are kept as that form with `1` and `12` after it.
#[test]
fn an_entry_s_author_is_kept_with_its_place_among_its_act_s_entries() {
    let p = principal(at("agent", "p"), None, Vec::new());

    let kept = [
        entry_author(&p, 0),
        entry_author(&p, 1),
        entry_author(&p, 12),
        entry_author(&Author::Plane(Plane), 0),
    ];

    assert_eq!(
        kept,
        [
            "principal(1:p1:a5:agent1:p)",
            "principal(1:p1:a5:agent1:p)1",
            "principal(1:p1:a5:agent1:p)12",
            "plane()"
        ]
    );
}

/// Each member of a party is kept as its literal.
///
/// Scenario: a party of each member: a seat; a selection of two seats with its digest; a scope
/// of each of its four members, the installation, a space, a compartment and an enactment; and
/// the plane.
///
/// Expected behavior:
/// - each is kept as the literal beside it, its member's word with its fields in brackets, the
///   selection's being how many seats it holds and its digest.
#[test]
fn each_member_of_a_party_is_kept_as_its_literal() {
    let parties = [
        Party::Seat(at("agent", "x")),
        Party::Selection(Selection {
            seats: vec![at("agent", "x"), at("agent", "y")],
            digest: Digest("d1".to_owned()),
        }),
        Party::Scope(Scope::Installation(Installation(Name("i".to_owned())))),
        Party::Scope(Scope::Space(named("a"))),
        Party::Scope(Scope::Compartment(Compartment {
            space: named("a"),
            name: Name("c".to_owned()),
        })),
        Party::Scope(Scope::Enactment(Enactment {
            space: named("a"),
            protocol: Name("review".to_owned()),
            key: Name("k".to_owned()),
        })),
        Party::Plane(Plane),
    ];

    let kept = parties.each_ref().map(party);

    assert_eq!(
        kept,
        [
            "seat(1:a5:agent1:x)",
            "selection(1:22:d1)",
            "scope(installation(1:i))",
            "scope(space(1:a))",
            "scope(compartment(1:a1:c))",
            "scope(enactment(1:a6:review1:k))",
            "plane()"
        ]
    );
}

/// A selection is kept as how many seats it holds and its digest, never its seats, which the
/// digest freezes: so a key by a selection stays short at any size, is the same for the same
/// selection, and differs for another digest.
///
/// Scenario: a selection of 10,000 seats, each at a point of 60 characters, under the digest
/// `sha256:` and 64 `a`; the same again; and the same seats under the digest of 64 `b` (§2, §4.7).
///
/// Expected behavior:
/// - the first is kept in fewer than 100 bytes;
/// - the second is kept as the first;
/// - the third is kept otherwise.
#[test]
fn a_selection_is_kept_as_its_count_and_its_digest_at_any_size() {
    let seats: Vec<Seat> = (0..10_000)
        .map(|n| {
            at(
                "agent",
                &format!("deals/{n:05}/{}", "a-long-name-".repeat(4)),
            )
        })
        .collect();
    let under = |digest: &str| {
        party(&Party::Selection(Selection {
            seats: seats.clone(),
            digest: Digest(format!("sha256:{}", digest.repeat(64))),
        }))
    };

    let (first, again, other) = (under("a"), under("a"), under("b"));

    assert!(first.len() < 100, "{} bytes", first.len());
    assert_eq!(again, first);
    assert_ne!(other, first);
}

/// A measure's group is kept as its count and its values in their order.
///
/// Scenario: the values a measure is grouped by, in the kernel's terms (§1.4, §6.7): a group of
/// a seat and a content's digest, the same two in the other order, a group of what a message is
/// about and of none, a group of the principal `ana`, and a group of no value.
///
/// Expected behavior:
/// - the first is `2*party(seat(1:a5:agent1:x))digest(1:d)`, the second the same values the
///   other way round;
/// - the third is `2*about(1:t)about()`;
/// - the principal's is `1*principal(3:ana)`;
/// - the group of no value is `0*`.
#[test]
fn a_measure_s_group_is_kept_as_its_count_and_its_values_in_their_order() {
    let x = Grouped::Party(Party::Seat(at("agent", "x")));
    let d = Grouped::Digest(Digest("d".to_owned()));
    let about = [
        Grouped::About(Some(Id("t".to_owned()))),
        Grouped::About(None),
    ];

    let ana = Grouped::Principal(Principal(Name("ana".to_owned())));

    let kept = [
        group(&[x.clone(), d.clone()]),
        group(&[d, x]),
        group(&about),
        group(&[ana]),
        group(&[]),
    ];

    assert_eq!(
        kept,
        [
            "2*party(seat(1:a5:agent1:x))digest(1:d)",
            "2*digest(1:d)party(seat(1:a5:agent1:x))",
            "2*about(1:t)about()",
            "1*principal(3:ana)",
            "0*"
        ]
    );
}

/// A number past what a store's integer holds is too large, and one below zero does not read back.
///
/// Scenario: the largest number a store's integer holds, 2^63 - 1, and the one after it, kept;
/// and 7 and -1, read back.
///
/// Expected behavior:
/// - the largest is kept as itself, and the one after answers `too_large`;
/// - 7 reads back as 7, and -1 answers `unreadable`.
#[test]
fn a_number_past_what_a_store_s_integer_holds_is_too_large_and_one_below_zero_does_not_read_back() {
    let largest = u64::try_from(i64::MAX).unwrap();

    let kept = (number(largest), number(largest + 1));
    let read = (natural(7), natural(-1));

    assert_eq!(kept, (Ok(i64::MAX), Err(Error::TooLarge)));
    assert_eq!(read, (Ok(7), Err(Error::Unreadable)));
}

/// A region's role is kept as its space and its name, so a role of another space is another role.
///
/// Scenario: the role `lock` of the space `a`, the same role of the space `b`, and the role `ock`
/// of the space `al`, whose two texts run together as the first's do (§3.1).
///
/// Expected behavior:
/// - each is kept as its space's text and its name's, each with its length: `1:a4:lock`,
///   `1:b4:lock` and `2:al3:ock`.
#[test]
fn a_region_s_role_is_kept_as_its_space_and_its_name() {
    let lock = Name("lock".to_owned());

    let kept = [
        role(&named("a"), &lock),
        role(&named("b"), &lock),
        role(&named("al"), &Name("ock".to_owned())),
    ];

    assert_eq!(kept, ["1:a4:lock", "1:b4:lock", "2:al3:ock"]);
}

/// A signal is kept as its word, and a refusal's rule as `rule(…)` or `none()`.
///
/// Scenario: each of the five signals (§1.3), and a refusal's rule named `places`, named `none`,
/// and none.
///
/// Expected behavior:
/// - the signals are `heartbeat`, `progress`, `cursor`, `pull` and `wait`;
/// - the rules are `rule(6:places)`, `rule(4:none)` and `none()`.
#[test]
fn a_signal_is_kept_as_its_word_and_a_refusal_s_rule_as_rule_or_none() {
    let signals = [
        Signal::Heartbeat,
        Signal::Progress,
        Signal::Cursor,
        Signal::Pull,
        Signal::Wait,
    ];
    let (places, none) = (Name("places".to_owned()), Name("none".to_owned()));

    let words = signals.map(signal);
    let rules = [rule(Some(&places)), rule(Some(&none)), rule(None)];

    assert_eq!(words, ["heartbeat", "progress", "cursor", "pull", "wait"]);
    assert_eq!(rules, ["rule(6:places)", "rule(4:none)", "none()"]);
}

/// Each kind of region is kept as its literal, exactly, so a prefix and a seat inside it are apart.
///
/// Scenario: the seat `agent/x` of the space `a`; the prefix `x` of the role `agent` there; the
/// interval of the type `room` from 2 up to 10; and every seat of the role.
///
/// Expected behavior:
/// - each is kept as these literals, in this order;
/// - the seat and the prefix of the same text are two keys.
#[test]
fn each_kind_of_region_is_kept_as_its_literal_exactly() {
    let regions = [
        Region::Seat(at("agent", "x")),
        Region::Prefix {
            space: named("a"),
            role: Name("agent".to_owned()),
            prefix: Name("x".to_owned()),
        },
        Region::Interval {
            space: named("a"),
            role: Name("agent".to_owned()),
            within: Name("room".to_owned()),
            from: 2,
            to: 10,
        },
        Region::All {
            space: named("a"),
            role: Name("agent".to_owned()),
        },
    ];

    let kept: Vec<String> = regions.iter().map(region).collect();

    assert_eq!(
        kept,
        [
            "seat(1:a5:agent1:x)",
            "prefix(1:a5:agent1:x)",
            "interval(1:a5:agent4:room1:22:10)",
            "all(1:a5:agent)",
        ]
    );
    assert_ne!(kept.first(), kept.get(1));
}

/// Each word an item is served under is kept as its word in §4.6, and reads back as its item.
///
/// Scenario: every item of the closed list, kept and read back; and a word that is no item's.
///
/// Expected behavior:
/// - each is kept as these words, in the list's order;
/// - each word reads back as the item it was kept from;
/// - a word that is no item's does not read back.
#[test]
fn each_word_an_item_is_served_under_is_kept_as_its_word_and_reads_back() {
    let every = [
        Item::Task,
        Item::Joined,
        Item::Ending,
        Item::Crossing,
        Item::Aside,
        Item::Unreached,
        Item::Ask,
        Item::JudgedGate,
        Item::Unanswered,
        Item::RecordBelowFloor,
        Item::Notice,
    ];

    let kept: Vec<&str> = every.iter().map(|each| item(*each)).collect();
    let read: Vec<Result<Item, Error>> = kept.iter().map(|word| item_of(word)).collect();

    assert_eq!(
        kept,
        [
            "task",
            "joined",
            "ending",
            "crossing",
            "aside",
            "unreached",
            "ask",
            "judged-gate",
            "unanswered",
            "record-below-floor",
            "notice",
        ]
    );
    assert_eq!(read, every.map(Ok));
    assert_eq!(item_of("tasks"), Err(Error::Unreadable));
}

/// The counts of refusals read back are summed by code, in the order of the codes' bytes, and a
/// sum past what a `u64` holds is held at its most.
///
/// Scenario: the rows of one space's counts as a store reads them back for `refusals`, each a code's count by
/// one rule and one author, in no order: three of `full`, which sum past `u64::MAX`; one of
/// `not_found`; and two of `burst`.
///
/// Expected behavior:
/// - `burst` sums to 3 and `full` to `u64::MAX`, and `not_found` is 1;
/// - the codes come in the order of their bytes: `burst`, `full`, `not_found`;
/// - no counts sum to none.
#[test]
fn the_counts_of_refusals_are_summed_by_code_and_a_sum_past_a_u64_is_held_at_its_most() {
    let read = [
        ("not_found", 1),
        ("full", 7),
        ("burst", 1),
        ("full", u64::MAX - 3),
        ("burst", 2),
        ("full", 4),
    ];

    let sums = summed(read.map(|(code, count)| (code.to_owned(), count)));

    let code = |name: &str, count: u64| (Name(name.to_owned()), count);
    assert_eq!(
        sums,
        [
            code("burst", 3),
            code("full", u64::MAX),
            code("not_found", 1)
        ]
    );
    assert_eq!(summed([]), []);
}
