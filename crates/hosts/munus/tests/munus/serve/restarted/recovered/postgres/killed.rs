// SPDX-License-Identifier: Apache-2.0
//! An apply of `munus restore` on Postgres cut short after each of its steps that write, over the
//! seven anchors of the program's own table of kills, as the state each cut leaves: the store and
//! the anchor built through the ports, then the built program started on them. The order of the
//! steps is the one apply's, which the table in process holds; here, the start on Postgres judges
//! each state as it judges a directory's, but that a store that has served beside an anchor that
//! lacks its space is refused `anchor_unmatched`.

use std::path::Path;

use anchor_file::FileAnchor;
use kernel::shape::ledger::{Generation, Name, Revision, Space};
use serde_json::Value;
use store::{Advance, Anchor as _, Anchored, Backed, Count, Era, Operator as _};
use store_postgres::{Connect, Postgres, Schema};
use tokio::runtime::Runtime;

use super::super::super::restored::Kept;
use super::{served, served_again};
use crate::serve::postgres::sql::Database;
use crate::serve::postgres::{emptied, folders, migrated, named, settings};
use crate::serve::running::{Running, act, dev};

/// Returns a runtime of one thread, its timers and its sockets on.
fn runtime() -> Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// Returns `bytes`, a backup's, to be read once.
fn given(bytes: &[u8]) -> Kept {
    Kept {
        bytes: bytes.to_vec(),
        read: false,
    }
}

/// Returns the bytes of a backup of `store`, taken through its port.
fn backup(runtime: &Runtime, store: &Postgres) -> Vec<u8> {
    let mut kept = Kept::default();
    runtime.block_on(store.backup(&mut kept)).unwrap();
    kept.bytes
}

/// What each row is built from: the tests' database at the address `url`; a copy of a store at
/// its third generation, which holds three tasks, and what the store's read of it gives; and a
/// backup of the same store served on after the copy, at the era 2.
struct Base {
    /// The address of the tests' database.
    url: String,
    /// The copy.
    copy: Vec<u8>,
    /// What the store's read of the copy gives: its heads and its counts.
    needs: Backed,
    /// The store served on after the copy.
    stored: Vec<u8>,
}

/// Returns the base the rows are built from: a schema migrated and served by the built program,
/// then restored through its port at the eras 1 and 2, each from its own backup, each start then
/// recording the restore while ana takes her seat again and sends; the copy taken; and one more
/// start where ana sends, then the store backed up.
fn based(database: &Database, runtime: &Runtime) -> Base {
    let schema = named("killed");
    emptied(database, &schema);
    let (folder, data) = folders("killed");
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    served(&folder);
    let opened = runtime.block_on(async {
        let place = Schema::served(&Connect::new(&url), &schema).await.unwrap();
        place.open().await.unwrap()
    });
    for era in 1..=2 {
        let own = backup(runtime, &opened);
        runtime
            .block_on(opened.restore(&mut given(&own), Era(era)))
            .unwrap();
        let n = 1 + u32::try_from(era).unwrap();
        assert!(served_again(&folder, n).is_some(), "the era {era}");
    }
    let copy = backup(runtime, &opened);
    assert!(served_again(&folder, 5).is_some());
    let stored = backup(runtime, &opened);
    let needs = runtime.block_on(opened.backed(&mut given(&copy))).unwrap();
    Base {
        url,
        copy,
        needs,
        stored,
    }
}

/// The seven anchors, by name, as the table in process names them.
const ANCHORS: [&str; 7] = [
    "absent",
    "empty",
    "a charter's alone",
    "behind in a count alone",
    "behind in a generation",
    "ahead in every value",
    "lacking a space",
];

/// Returns the advance that makes the anchor `name` of [`ANCHORS`] from a new one, none for the
/// absent anchor, given what the copy `needs`: its head's revision and its counts.
fn anchoring(name: &str, needs: &Backed) -> Option<Advance> {
    let dev = Space(Name("dev".to_owned()));
    let revision = needs.heads.first().map_or(0, |(_, head)| head.revision.0);
    let counted = |by: u64| -> Vec<Count> {
        (needs.made.iter())
            .map(|count| Count {
                next: count.next + by,
                ..count.clone()
            })
            .collect()
    };
    let advance = |era, generation, issued, counts| Advance {
        era: (era > 0).then_some(Era(era)),
        generations: vec![(dev.clone(), Generation(generation))],
        counts,
        issued: vec![(dev.clone(), Revision(issued))],
    };
    match name {
        "absent" => None,
        "empty" => Some(Advance::default()),
        "a charter's alone" => Some(advance(0, 1, 64, Vec::new())),
        "behind in a count alone" => {
            let mut counts = counted(10);
            if let Some(task) = (counts.iter_mut()).find(|count| count.kind.0 == "task") {
                task.next = 1;
            }
            Some(advance(4, 3, revision + 64, counts))
        }
        "behind in a generation" => Some(advance(2, 1, revision + 64, counted(10))),
        "ahead in every value" => Some(advance(3, 5, revision + 640, counted(100))),
        _ => Some(Advance {
            era: Some(Era(2)),
            generations: vec![(Space(Name("other".to_owned())), Generation(1))],
            counts: Vec::new(),
            issued: vec![(Space(Name("other".to_owned())), Revision(64))],
        }),
    }
}

/// Returns the advance that raises each value `held` holds less of than the copy `needs`: its
/// counts and its head's revision as the highest issued, and, where `generations` says so, its
/// head's generation; each value it names only where the anchor holds less, as the restore's rule
/// says.
fn raising(held: &Anchored, needs: &Backed, generations: Generations) -> Advance {
    let mut advance = Advance::default();
    for (space, head) in &needs.heads {
        let generation = held.generations.get(space).map_or(0, |held| held.0);
        if generations == Generations::Raised && generation < head.generation.0 {
            advance.generations.push((space.clone(), head.generation));
        }
        let issued = held.issued.get(space).map_or(0, |held| held.0);
        if issued < head.revision.0 {
            advance.issued.push((space.clone(), head.revision));
        }
    }
    for count in &needs.made {
        let key = (count.space.clone(), count.kind.clone());
        if held.counts.get(&key).copied().unwrap_or(0) < count.next {
            advance.counts.push(count.clone());
        }
    }
    advance
}

/// Whether a raise names the generations too, as the apply's last step does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Generations {
    /// It leaves them as they stand: the step 4.
    Left,
    /// It raises them too: the step 6.
    Raised,
}

/// The step of an apply a cut follows, of those that write.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Cut {
    /// The counts and revisions issued raised, where the anchor holds anything: the step 4.
    Raised,
    /// The port's restore landed: the step 5.
    Restored,
    /// The anchor made where none stood and every value raised, the apply's end: the step 6.
    Whole,
}

/// What a start on a row's state did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    /// It served past every id the copy holds: ana's take and send landed, the send opening a task
    /// past the copy's three.
    Serves,
    /// It refused `anchor_unmatched`.
    Unmatched,
    /// It refused `anchor_behind`.
    Behind,
    /// It refused `era_behind`.
    EraBehind,
}

/// Builds in the schema `schema` and the data directory `data` the state an apply of `base`'s copy
/// leaves when cut after `cut`, the anchor `name` beside the store as it stood before.
fn built(base: &Base, runtime: &Runtime, (schema, data): (&str, &Path), (name, cut): (&str, Cut)) {
    let store = runtime.block_on(async {
        Schema::new(&base.url, schema)
            .await
            .unwrap()
            .open()
            .await
            .unwrap()
    });
    runtime
        .block_on(store.restore(&mut given(&base.stored), Era(2)))
        .unwrap();
    std::fs::create_dir_all(data).unwrap();
    let at = data.join("anchor");
    let mut anchor = anchoring(name, &base.needs).map(|advance| {
        let anchor = FileAnchor::new(&at).unwrap();
        runtime.block_on(anchor.advance(advance)).unwrap();
        anchor
    });
    let held = |anchor: &FileAnchor| runtime.block_on(anchor.read()).unwrap();
    if let Some(anchor) = &anchor {
        let before = held(anchor);
        if before != Anchored::default() {
            let raise = raising(&before, &base.needs, Generations::Left);
            runtime.block_on(anchor.advance(raise)).unwrap();
        }
    }
    if cut >= Cut::Restored {
        let era = anchor
            .as_ref()
            .map_or(0, |anchor| held(anchor).era.0)
            .max(2)
            + 1;
        runtime
            .block_on(store.restore(&mut given(&base.copy), Era(era)))
            .unwrap();
    }
    if cut == Cut::Whole {
        let anchor = anchor.get_or_insert_with(|| FileAnchor::new(&at).unwrap());
        let raise = raising(&held(anchor), &base.needs, Generations::Raised);
        runtime.block_on(anchor.advance(raise)).unwrap();
    }
}

/// Returns what a start on the settings in `folder` does: serves past the copy's three tasks, or
/// refuses by one of the reasons [`Next`] names; and fails where it serves but ana's acts do not
/// land past the copy, or it refuses by another reason.
fn next(folder: &Path) -> Next {
    let mut start = Running::start_in(folder, &["--config", "munus.toml"]);
    if start.ready().is_some() {
        let again = act(
            r#"{"id":"k-ana","act":"take","as":{"seat":"agent/ana"},"declared":["agent/ana"]}"#,
        );
        start.client("ana").act(&dev(), &again).unwrap();
        let sent = act(
            r#"{"id":"k9","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"9"}"#,
        );
        let receipt = start.client("ana").act(&dev(), &sent).unwrap();
        let task = (receipt.opened.first()).and_then(|opened| {
            opened
                .fact
                .as_str()
                .strip_prefix("task-")?
                .parse::<u64>()
                .ok()
        });
        assert!(task > Some(3), "{}: {task:?}", folder.display());
        assert!(start.signalled("TERM").is_some(), "{}", start.err());
        return Next::Serves;
    }
    start.ended();
    let printed = start.out_once(|_| false);
    let refusal: Value = serde_json::from_str(printed.trim_end()).unwrap();
    match refusal["error"]["reason"].as_str() {
        Some("anchor_unmatched") => Next::Unmatched,
        Some("anchor_behind") => Next::Behind,
        Some("era_behind") => Next::EraBehind,
        _ => panic!("{}: {refusal}", folder.display()),
    }
}

/// An apply on Postgres cut short after any of its steps that write, over any of seven anchors,
/// leaves a store and an anchor that no start serves wrongly: each start refuses, or serves past
/// every id the copy holds; and an apply let run to its end is served after every one of them.
///
/// Scenario: a schema served to its third generation, a copy of it then, and the store served on
/// (`based`). For each anchor of [`ANCHORS`], made in `store.data` from what the copy needs, beside
/// a store at the era 2 that a backup of the served store makes, in a schema and a data directory
/// of its own, and for each of the steps 4 (the counts and revisions issued raised where the
/// anchor holds anything), 5 (the copy restored through the port at the era past the store's and
/// the anchor's) and 6 (the anchor made where none stood and every value raised): the state that
/// step leaves is built through the ports, and the built program started on it. Each item says
/// what the start does after the steps 4, 5 and 6, in order.
///
/// Expected behavior:
/// - absent: `anchor_unmatched`, `anchor_unmatched`, serves;
/// - empty: `anchor_unmatched`, `anchor_unmatched`, serves;
/// - a charter's alone: `anchor_behind`, `anchor_behind`, serves;
/// - behind in a count alone, at the era 4: `era_behind`, serves, serves;
/// - behind in a generation: `anchor_behind`, `anchor_behind`, serves;
/// - ahead in every value, at the era 3: `era_behind`, serves, serves;
/// - lacking a space: `anchor_unmatched`, `anchor_unmatched`, serves;
/// - wherever a start serves, ana's take and send land, the send opening a task past the copy's
///   three.
#[test]
fn each_cut_of_an_apply_on_postgres_leaves_a_state_no_start_serves_wrongly() {
    use Next::{Behind, EraBehind, Serves, Unmatched};

    let database = Database::tests();
    let runtime = runtime();
    let base = based(&database, &runtime);
    let mut found = Vec::new();
    for (index, name) in ANCHORS.iter().enumerate() {
        let mut row = Vec::new();
        for cut in [Cut::Raised, Cut::Restored, Cut::Whole] {
            let word = format!("killed_{index}_{}", cut as u8);
            let schema = named(&word);
            emptied(&database, &schema);
            let (folder, data) = folders(&word);
            built(&base, &runtime, (&schema, &data), (name, cut));
            settings(&folder, &data, (&base.url, &schema, None), "");
            row.push(next(&folder));
        }
        found.push((*name, row));
    }

    assert_eq!(
        found,
        [
            ("absent", vec![Unmatched, Unmatched, Serves]),
            ("empty", vec![Unmatched, Unmatched, Serves]),
            ("a charter's alone", vec![Behind, Behind, Serves]),
            ("behind in a count alone", vec![EraBehind, Serves, Serves]),
            ("behind in a generation", vec![Behind, Behind, Serves]),
            ("ahead in every value", vec![EraBehind, Serves, Serves]),
            ("lacking a space", vec![Unmatched, Unmatched, Serves]),
        ]
    );
}
