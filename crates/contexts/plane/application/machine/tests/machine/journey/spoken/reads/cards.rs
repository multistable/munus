// SPDX-License-Identifier: Apache-2.0
//! An address's card, read through the machine (§12): what the runtime that serves the address says
//! of itself, shown to whoever asks and whatever the read is made as, and nothing alike where no one
//! card is the address's.

use kernel::acts::Stated;
use kernel::acts::rule::Rule;
use kernel::shape::ledger::{Id, Signal as Kind};
use kernel::shape::seats::{Card, Places, Waking};
use munus_machine::{Case, Failed, Refuses, Speak, Worded, spell};
use store::Beside;
use wire::{CardSeen, Text};

use super::super::signals::{kept, signalled};
use super::super::{spoken, who};
use super::{read, viewed};
use crate::space::{World, answered, declare, lines, space};

/// The owner's rule of `review`, whose seats match by prefix and whose holds have no lease.
const REVIEW: &str = r#"{"id":"o2","act":"rule","as":"owner","declared":["review",["eligible","any"],["lease","none"],["match","prefix"],["scope","key"]]}"#;

/// A take of the seat `seat`, under the id `id`.
fn taking(id: &str, seat: &str) -> String {
    format!(r#"{{"id":"{id}","act":"take","as":{{"seat":"{seat}"}},"declared":["{seat}"]}}"#)
}

/// A space where `agent`, two of whose registrations may cover one seat, and `review`, matched by
/// prefix, are declared, and each of `takes`, a principal and the seat it takes, has landed: the
/// first began `hold-1`.
fn registered(place: &str, takes: &[(&str, &str)]) -> World {
    let mut world = World::new(place, lines());
    let Stated::Rule(Rule::Role { name, declaration }) = declare() else {
        panic!("a role's declaration");
    };
    let places = Some(Places {
        lower: 1,
        upper: Some(2),
    });
    let declaration = kernel::seats::declare::Declaration {
        places,
        ..declaration
    };
    let ruled = world.act(
        "owner",
        None,
        Stated::Rule(Rule::Role { name, declaration }),
    );
    assert!(ruled.is_ok(), "{ruled:?}");
    assert!(spoken(&world, "owner", REVIEW).is_ok());
    for (n, (by, seat)) in takes.iter().enumerate() {
        let took = spoken(&world, by, &taking(&format!("t{n}"), seat));
        assert!(took.is_ok(), "{seat}: {took:?}");
    }
    world
}

/// Gives the registration `hold-<n>` of `by` a card that says `says`, each a field after its
/// registration, and returns what munus answered it kept.
fn carded(world: &World, (by, n): (&str, u32), says: &str) -> String {
    let line = format!(r#"{{"card":{{"registration":"hold-{n}"{says}}}}}"#);
    kept(signalled(world, by, &line))
}

/// What `by` sees of the card of `seat`, read as `agent/<by>`.
fn card_of(world: &World, by: &str, seat: &str) -> Result<Option<String>, Failed> {
    viewed(world, by, &read(by, &format!(r#"{{"card":"{seat}"}}"#)))
}

/// The card of the registration that serves an address is read by anyone, a prefix's registration
/// serving every key under it, and it is all the card says but whose it is.
///
/// Scenario: bo at `agent/bo` gives a card with every field; a runtime at `review/cases`, whose
/// role matches by prefix, gives one with a summary. Ana, who holds no seat at all, reads both as
/// `agent/ana`, and the second at `review/cases/case-1`; the owner reads the first as `owner`; and
/// it is read through `Speak` as no one (§3.1, §12).
///
/// Expected behavior:
/// - each is seen whole, with no registration and no principal;
/// - the card at `review/cases/case-1` is the one at `review/cases`;
/// - the owner's read and the one made as no one see what ana sees.
#[test]
fn the_card_of_the_registration_that_serves_an_address_is_read_by_anyone() {
    let world = registered("cards-read", &[("bo", "agent/bo"), ("run", "review/cases")]);
    let says = r#""name":"Sums","summary":"Answers sums.","version":"2","skills":[{"id":"sums","summary":"Adds."}],"accepts":["text/plain"],"gives":["text/plain"]"#;
    let flags = r#""wait":"60","repeat_safe":true,"shared_state":true,"wakeable":true,"arrivals_wake":true"#;
    carded(&world, ("bo", 1), &format!(",{flags},{says}"));
    carded(&world, ("run", 2), r#","summary":"Reviews cases.""#);

    let bo = card_of(&world, "ana", "agent/bo");
    let cases = card_of(&world, "ana", "review/cases");
    let case = card_of(&world, "ana", "review/cases/case-1");
    let owner = viewed(
        &world,
        "owner",
        r#"{"as":"owner","of":{"card":"agent/bo"}}"#,
    );
    let no_one = answered(Speak::carded(
        &world.machine,
        &Text::new("agent/bo").unwrap(),
    ));

    let due = format!(r#"{{"card":{{{says},{flags}}}}}"#);
    assert_eq!(bo, Ok(Some(due.clone())));
    let reviews = r#"{"card":{"summary":"Reviews cases."}}"#.to_owned();
    assert_eq!(cases, Ok(Some(reviews.clone())));
    assert_eq!(case, Ok(Some(reviews)));
    assert_eq!(owner, bo);
    let no_one = wire::Seen::Card(no_one.unwrap().unwrap());
    assert_eq!(serde_json::to_string(&no_one).unwrap(), due);
}

/// An address with no one card reads as nothing, and the same nothing whatever the cause, so that
/// the answer never says which.
///
/// Scenario: cy at `agent/cy`, who gave no card; bo and di, two principals, both at
/// `agent/shared`, a pool, each with a card; `agent/no-one`, which nobody holds; and
/// `desk/7`, of a role never declared (§3.4, §12).
///
/// Expected behavior:
/// - each of the four reads as nothing, where the API answers `{"nothing":{}}`;
/// - bo's own card is still read at `agent/bo`, which he serves alone.
#[test]
fn an_address_with_no_one_card_reads_as_nothing_whatever_the_cause() {
    let takes = [
        ("cy", "agent/cy"),
        ("bo", "agent/shared"),
        ("di", "agent/shared"),
        ("bo", "agent/bo"),
    ];
    let world = registered("cards-none", &takes);
    carded(&world, ("bo", 2), r#","name":"Bo""#);
    carded(&world, ("di", 3), r#","name":"Di""#);
    carded(&world, ("bo", 4), r#","name":"Bo""#);

    let none = ["agent/cy", "agent/shared", "agent/no-one", "desk/7"]
        .map(|seat| card_of(&world, "ana", seat));
    let through = answered(Speak::viewed(
        &world.machine,
        &who("ana"),
        &serde_json::from_str(&read("ana", r#"{"card":"agent/shared"}"#)).unwrap(),
    ));

    assert_eq!(none, [const { Ok(None) }; 4]);
    assert_eq!(through, Ok(wire::Seen::Nothing(wire::NothingSeen::new())));
    let own = r#"{"card":{"name":"Bo"}}"#.to_owned();
    assert_eq!(card_of(&world, "ana", "agent/bo"), Ok(Some(own)));
}

/// A card given again stands in place of the one before, whole, and is answered as it now stands,
/// so that one that leaves out `wakeable` says so where it is given; one that says nothing is still
/// a card.
///
/// Scenario: bo gives a card with a name, a summary and that he may be woken; then one with a
/// version alone; then one that says nothing (§12).
///
/// Expected behavior:
/// - each answer is the card as it now stands, with its registration, and nothing of the one
///   before: the second has no `wakeable`;
/// - each read sees the last card whole, nothing of the one before;
/// - the last is a card seen with no field, and not nothing.
#[test]
fn a_card_given_again_stands_in_place_of_the_one_before() {
    let world = registered("cards-again", &[("bo", "agent/bo")]);

    let each = [
        r#","wakeable":true,"name":"Bo","summary":"Answers.""#,
        r#","version":"3""#,
        "",
    ]
    .map(|says| {
        let said = carded(&world, ("bo", 1), says);
        (said, card_of(&world, "ana", "agent/bo").unwrap().unwrap())
    });

    assert_eq!(
        each.clone().map(|(said, _)| said),
        [
            r#"{"card":{"registration":"hold-1","name":"Bo","summary":"Answers.","wakeable":true}}"#,
            r#"{"card":{"registration":"hold-1","version":"3"}}"#,
            r#"{"card":{"registration":"hold-1"}}"#,
        ]
    );
    assert_eq!(
        each.map(|(_, read)| read),
        [
            r#"{"card":{"name":"Bo","summary":"Answers.","wakeable":true}}"#,
            r#"{"card":{"version":"3"}}"#,
            r#"{"card":{}}"#,
        ]
    );
    let bare = answered(Speak::carded(&world.machine, &who("agent/bo")));
    assert_eq!(bare, Ok(Some(CardSeen::default())));
}

/// A card that says nothing of what its address is for is kept in the bytes a card was kept in
/// before a card said any of it, so that a store written so reads as before; one that says
/// something is kept beside its words.
///
/// Scenario: bo gives a card that says only that he may be woken; then the same card with a name
/// (§8.4, §12).
///
/// Expected behavior:
/// - the first is kept as the plane's `card` writes it, the form `spell/spelling-<n>.txt` pins
///   for a card, and not as a card beside words;
/// - the second is kept as a card beside the words `{"name":"Bo"}`.
#[test]
fn a_card_that_says_nothing_new_keeps_the_bytes_it_had() {
    let world = registered("cards-bytes", &[("bo", "agent/bo")]);
    let held = |world: &World| {
        let about = Id("hold-1".to_owned());
        let kept = answered(world.machine.store().signal(&space(), Kind::Card, &about));
        kept.unwrap().unwrap().value
    };
    let card = Card {
        repeat_safe: false,
        shared_state: false,
        wait: None,
        waking: Waking::WhenAsked,
    };

    carded(&world, ("bo", 1), r#","wakeable":true"#);
    let plain = held(&world);
    carded(&world, ("bo", 1), r#","wakeable":true,"name":"Bo""#);
    let worded = held(&world);

    assert_eq!(plain, spell::door::card(&card));
    assert_eq!(worded, spell::door::carded(&card, r#"{"name":"Bo"}"#));
}

/// What is no read of an address's card stops, naming what it is: worded `malformed` where the
/// seat is not written as one, and as not built otherwise.
///
/// Scenario: a read of the card of `bo`, no seat; a read in the capacity of a hold; and a wait on
/// the card of `agent/bo` (§1.3, §2).
///
/// Expected behavior:
/// - the first says how a seat is written in `of`, as a refusal worded `malformed` in the case of
///   a form; the second that no read names a capacity, and the third what a wait names, as not
///   built.
#[test]
fn a_card_is_read_of_a_seat_in_no_capacity_and_never_waited_on() {
    let world = registered("cards-stops", &[("bo", "agent/bo")]);
    let capacity =
        r#"{"as":{"seat":"agent/ana"},"capacity":{"seat":"agent/bo"},"of":{"card":"agent/bo"}}"#;
    let wait = serde_json::from_str(&read("ana", r#"{"card":"agent/bo"}"#)).unwrap();

    let stopped = [
        card_of(&world, "ana", "bo").map(|_| ()),
        viewed(&world, "ana", capacity).map(|_| ()),
        answered(world.machine.waited(&who("ana"), &wait, Some(0))).map(|_| ()),
    ];

    let not_built = |what: &str| Err(Failed::NotBuilt(what.to_owned()));
    assert_eq!(
        stopped,
        [
            Err(Failed::Refuses(Refuses {
                case: Case::Form,
                words: "a seat in `of` is written `<role>/<key>`, which `bo` is not".to_owned(),
                worded: Worded::Malformed
            })),
            not_built("the machine reads no read from the wire that names a capacity"),
            not_built(
                "a wait names a message, a task or a set (§1.3), and never an address's card"
            ),
        ]
    );
}
