// SPDX-License-Identifier: Apache-2.0
//! The machine speaks the wire for wakes (§8.4, rule 7): a card's two flags, what runs at its door
//! woken on each arrival, when a send asks, or never, and the one pair the kernel's card cannot
//! say, arrivals that wake a runtime that may not be woken, stopped as not built; and a send's
//! receipt, which says the wake it decided in each shape of the specification's `{receipt}` row. A
//! card with words, kept while another machine on the store writes, brings due what that one put off.

use std::collections::BTreeMap;

use kernel::shape::ledger::Time;
use kernel::shape::rules::{Bound, Line, Share};
use munus_machine::{Acted, Failed, Standing};
use wire::Signal;

use super::signals::{ANA, BO, RULE, kept, signalled};
use super::{act, spoken, who};
use crate::courier::wakes::passed;
use crate::moving::Point;
use crate::space::{World, answered, lines, name};

/// Carl's registration, which begins `hold-3`.
const CARL: &str =
    r#"{"id":"c1","act":"take","as":{"seat":"agent/carl"},"declared":["agent/carl"]}"#;
/// Dan's registration, which begins `hold-4`.
const DAN: &str = r#"{"id":"d1","act":"take","as":{"seat":"agent/dan"},"declared":["agent/dan"]}"#;

/// The lines of a world: `repeats`, then `count` wakes at an address a day, a fold of 900 seconds,
/// and a share of one half.
fn wakes(count: u32) -> Vec<Standing> {
    let line = |guard: &str, bound| Standing {
        guard: name(guard),
        line: Line { bound },
    };
    lines()
        .into_iter()
        .chain([
            line("wakes", Bound::Count(count)),
            line("fold", Bound::Length(Time(900))),
            line("wakes share", Bound::Share(Share::new(1, 2).unwrap())),
        ])
        .collect()
}

/// A space of `standing`, each act made through the wire: the owner declared `agent`, and bo,
/// ana, carl and dan registered, in that order.
fn registered(place: &str, standing: Vec<Standing>) -> World {
    let world = World::new(place, standing);
    for (by, line) in [
        ("owner", RULE),
        ("bo", BO),
        ("ana", ANA),
        ("carl", CARL),
        ("dan", DAN),
    ] {
        assert!(spoken(&world, by, line).is_ok(), "{line}");
    }
    world
}

/// The card of bo's registration, `hold-1`, stating `flags`, as the wire writes it.
fn card(flags: &str) -> String {
    format!(r#"{{"card":{{"registration":"hold-1"{flags}}}}}"#)
}

/// Whether a send asks for a wake.
#[derive(Clone, Copy)]
enum Asks {
    /// It asks for one, by `"wake": true`.
    Wake,
    /// It does not ask.
    Nothing,
}

/// The wake that the receipt of `by`'s send to `to`, under `id`, says, as the wire spells it; the
/// send asking for a wake where `asks` says so.
fn decided(world: &World, (by, id): (&str, &str), to: &str, asks: Asks) -> Option<String> {
    let wake = match asks {
        Asks::Wake => r#","wake":true"#,
        Asks::Nothing => "",
    };
    let line = format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/{by}"}},"declared":["agent/{to}"],"content":"{id}"{wake}}}"#
    );
    match spoken(world, by, &line) {
        Ok(Acted::Receipt(receipt)) => receipt
            .wake
            .map(|wake| serde_json::to_string(&wake).unwrap()),
        other => panic!("the send came to {other:?}"),
    }
}

/// A card's two flags say what runs at its door woken on each arrival, when a send asks, or
/// never, and a send's receipt says the wake each decides; a card that says arrivals wake a
/// runtime that may not be woken is not built.
///
/// Scenario: in four spaces of 12 wakes a day, bo's card says, as the wire carries it: `wakeable` and
/// `arrivals_wake`; `wakeable` alone; neither; and `arrivals_wake` alone (§8.4, rule 7: a wake is
/// owed "where the receiver's card declares that arrivals wake it; and then only where the card
/// says that the receiver may be woken"). In each of the first three, ana sends bo a task asking
/// for no wake, then one asking for one, a fold apart.
///
/// Expected behavior:
/// - arrivals and wakeable: each send is granted a wake;
/// - wakeable alone: the quiet send owes none, and the one that asks is granted one;
/// - neither: the quiet send owes none, and the one that asks is deferred by the card;
/// - arrivals alone: the card is not built, in words that name it.
#[test]
fn a_card_s_flags_say_whether_arrivals_or_asks_wake_its_runtime() {
    let flags = [
        r#","wakeable":true,"arrivals_wake":true"#,
        r#","wakeable":true"#,
        "",
    ];
    let mut each = Vec::new();
    for (n, flags) in flags.into_iter().enumerate() {
        let world = registered(&format!("wakes-card-{n}"), wakes(12));
        kept(signalled(&world, "bo", &card(flags)));
        let quiet = decided(&world, ("ana", "a1"), "bo", Asks::Nothing);
        world.at(900);
        let asked = decided(&world, ("ana", "a2"), "bo", Asks::Wake);
        each.push((quiet, asked));
    }
    let world = registered("wakes-card-neither-way", wakes(12));
    let unsaid = signalled(&world, "bo", &card(r#","arrivals_wake":true"#));

    let granted = Some(r#"{"decision":"granted"}"#.to_owned());
    let by_card = Some(r#"{"decision":"deferred","why":"card"}"#.to_owned());
    assert_eq!(
        each,
        [
            (granted.clone(), granted.clone()),
            (None, granted),
            (None, by_card),
        ]
    );
    let Err(Failed::NotBuilt(words)) = unsaid else {
        panic!("the card came to {unsaid:?}");
    };
    assert!(words.contains("may not be woken"), "{words}");
}

/// A send's receipt says the wake it decided, in each shape of the specification's `{receipt}`
/// row that a send to one seat gives: granted, folded by the fold, and deferred by the share, the
/// guard and the card.
///
/// Scenario: 2 wakes at an address a day, a fold of 900 seconds and a share of one half; bo's
/// card says it may be woken, and carl has none. Bo's door is open, and answers each call `ok` at once;
/// the courier passes after each send. Each send asks for a wake: ana's to bo at 0 and at 10, and
/// again at 900; carl's to bo at 900; dan's to bo at 1800; and ana's to carl at 1800 (§13, `{receipt}`
/// `wake`; §6.7, the row `wakes`).
///
/// Expected behavior:
/// - ana's at 0 is granted, with no reason;
/// - ana's at 10 is folded, by the fold;
/// - ana's at 900 is deferred by the share, her second of the day's 2 past her half;
/// - carl's at 900 is granted, his first;
/// - dan's at 1800 is deferred by the guard, the address's third of the day;
/// - ana's to carl is deferred by the card, which carl never sent.
#[test]
fn a_send_s_receipt_says_its_wake_in_each_shape_the_specification_gives() {
    let world = registered("wakes-receipts", wakes(2));
    kept(signalled(&world, "bo", &card(r#","wakeable":true"#)));
    let door = r#"{"door":{"registration":"hold-1","url":"http://door.example/bell"}}"#;
    kept(signalled(&world, "bo", door));

    let mut said = Vec::new();
    for (now, by, id, to) in [
        (0, "ana", "a1", "bo"),
        (10, "ana", "a2", "bo"),
        (900, "ana", "a3", "bo"),
        (900, "carl", "c2", "bo"),
        (1800, "dan", "d2", "bo"),
        (1800, "ana", "a4", "carl"),
    ] {
        world.at(now);
        said.push(decided(&world, (by, id), to, Asks::Wake).unwrap_or_default());
        passed(&world.machine);
    }

    assert_eq!(
        said,
        [
            r#"{"decision":"granted"}"#,
            r#"{"decision":"folded","why":"fold"}"#,
            r#"{"decision":"deferred","why":"share"}"#,
            r#"{"decision":"granted"}"#,
            r#"{"decision":"deferred","why":"guard"}"#,
            r#"{"decision":"deferred","why":"card"}"#,
        ]
    );
}

/// What a card says its address is for changes nothing the plane decides by the card: the same wakes
/// are owed, deferred and called.
///
/// Scenario: six spaces of 12 wakes a day, two for each of a card that says `wakeable` and
/// `arrivals_wake`, `wakeable` alone, and neither; the second of each pair also says a name, a
/// summary and a skill. In each, bo opens his door, ana sends him a task asking for no wake, then
/// one asking for one, a fold apart, and the courier passes after each (§8.4, rule 7; §12).
///
/// Expected behavior:
/// - in each pair the two receipts say the same wake, and each pass calls the door as often;
/// - of the three, the first is called twice, the second once, and the third never.
#[test]
fn what_a_card_says_changes_nothing_it_decides() {
    let says = r#","name":"Bo","summary":"Answers.","skills":[{"id":"any","summary":"Anything."}]"#;
    let door = r#"{"door":{"registration":"hold-1","url":"http://door.example/bell"}}"#;
    let mut each = Vec::new();
    for (n, flags) in [
        r#","wakeable":true,"arrivals_wake":true"#,
        r#","wakeable":true"#,
        "",
    ]
    .into_iter()
    .enumerate()
    {
        let came = ["", says].map(|says| {
            let place = format!("wakes-says-{n}-{}", says.len());
            let world = registered(&place, wakes(12));
            kept(signalled(&world, "bo", &card(&format!("{flags}{says}"))));
            kept(signalled(&world, "bo", door));
            [(0, "a1", Asks::Nothing), (900, "a2", Asks::Wake)].map(|(now, id, asks)| {
                world.at(now);
                let wake = decided(&world, ("ana", id), "bo", asks);
                (wake, world.react().unwrap().calls().len())
            })
        });
        assert_eq!(came[0], came[1], "{flags}");
        each.push(came[1].iter().map(|(_, calls)| calls).sum::<usize>());
    }

    assert_eq!(each, [2, 1, 0]);
}

/// A wake owed, and put off by a card that says no, between the reads and the keep of a card that says
/// what its address is for, is brought due by that card.
///
/// Holds `nothing-lost`.
///
/// Scenario: bo's door is open and his card says he may be woken; he says so again at 0, with a
/// summary, and before that card reads the one that stands, another machine on the same store lands
/// ana's send to him, which asks for a wake, keeps a card of his that says he may not be woken, and
/// passes; then the courier passes at 0.
///
/// Expected behavior:
/// - the send lands, and the pass between calls nothing;
/// - the pass at 0 calls bo's door.
#[test]
fn a_wake_put_off_between_the_reads_and_the_keep_of_a_card_with_words_is_called_under_it() {
    let world = registered("wakes-raced-says", wakes(12));
    kept(signalled(&world, "bo", &card(r#","wakeable":true"#)));
    let door = r#"{"door":{"registration":"hold-1","url":"http://door.example/bell"}}"#;
    kept(signalled(&world, "bo", door));
    let another = world.another();
    let (told, heard) = std::sync::mpsc::channel();
    world.machine.store().arm(Point::Signal, move || {
        let line = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"are you there?","wake":true}"#;
        let sent = answered(another.act(&who("ana"), &BTreeMap::new(), &act(line)));
        assert!(matches!(sent, Ok(Acted::Receipt(_))), "{sent:?}");
        let no: Signal = serde_json::from_str(&card("")).unwrap();
        kept(answered(another.heard(&who("bo"), &no)));
        told.send(answered(another.react()).unwrap()).unwrap();
    });

    let says = r#","wakeable":true,"summary":"Answers.""#;
    kept(signalled(&world, "bo", &card(says)));
    let between = heard.recv().unwrap();
    let pass = world.react().unwrap();

    assert_eq!(between.calls(), [], "{between:?}");
    assert_eq!(pass.calls().len(), 1, "{pass:?}");
}
