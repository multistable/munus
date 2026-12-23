// SPDX-License-Identifier: Apache-2.0
//! A file a release before this one wrote, moved forward at its opening: each task it holds still
//! waiting is found within its seat, where a door opened over it reads what waits (§8.4); and
//! opened as it stands, for a copy, it is refused and stays as it was.

use kernel::shape::ledger::{Id, Name, Space};
use kernel::shape::seats::{Region, Seat};
use munus_store_embedded::File;
use rusqlite::Connection;
use store::{By, Fact, Keys, Ledger};

use crate::factory::{Backward, drive};
use crate::files::{path, remove};
use crate::fixture::{at, one, space};

/// The values the plane's spelling 1 wrote, pinned beside the plane's own reader of them.
const FIRST: &str =
    include_str!("../../../../application/machine/tests/machine/spell/spelling-1.txt");

/// Returns the fact `id` of the pinned waiting task's bytes, set aside at `aside` or not, with the
/// keys a release before this one gave it: none that finds it within a region.
fn pinned(id: &str, aside: Option<u64>) -> Fact {
    let line = FIRST
        .lines()
        .find(|line| line.contains(r#""task":{"Waiting""#))
        .unwrap();
    let set = aside.map_or_else(|| "null".to_owned(), |at| at.to_string());
    Fact {
        id: Id(id.to_owned()),
        made: true,
        written: line
            .replace(r#""aside":18"#, &format!(r#""aside":{set}"#))
            .into_bytes(),
        keys: Keys::default(),
    }
}

/// Returns the ids a read of the store on `file` finds within the pinned task's seat, and within
/// the prefix of its role at that point, as doors at each read what waits under them.
fn within(file: &File<Backward>) -> [Vec<String>; 2] {
    let (work, agent) = (Space(Name("work".to_owned())), Name("agent".to_owned()));
    let regions = [
        Region::Seat(Seat {
            space: work.clone(),
            role: agent.clone(),
            point: Name("bo".to_owned()),
        }),
        Region::Prefix {
            space: work,
            role: agent,
            prefix: Name("bo".to_owned()),
        },
    ];
    let store = file.open().unwrap();
    regions.map(|region| {
        let read = drive(store.read(&space(), By::Region(region))).unwrap();
        read.rows.into_iter().map(|row| row.id.0).collect()
    })
}

/// Returns the version a file's schema is at, read by a connection of the test's own.
fn version(file: &std::path::Path) -> i64 {
    Connection::open(file)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap()
}

/// A file at the version before the store's is moved forward when it is opened: each task still
/// waiting, and not set aside, is found within its seat, once, and the version records it.
///
/// Scenario: a store on a file holds, from one step, two tasks as spelling 1 wrote them from the
/// pinned bytes, keyed as a release before this one keyed them, with nothing within a region: one
/// waiting and one set aside at 18; a connection of the test's own sets the file back to version
/// 12, the store's before, which differs from it in no table. The store is opened again, twice.
///
/// Expected behavior:
/// - before, a read within the tasks' seat, or the prefix at that point, finds nothing, and the file
///   is at version 12;
/// - after the first opening, each read finds the waiting task alone, and the file is at 13;
/// - after the second, each finds it once, as before.
#[test]
fn a_file_at_the_version_before_finds_each_task_still_waiting_within_its_seat_once_opened() {
    let file = path("forward.db");
    remove(&file);
    let made = File::new(&file, Backward::default()).unwrap();
    let mut written = one(at(0, 0), at(1, 1), 1, "sent");
    written.facts = vec![pinned("waiting", None), pinned("aside", Some(18))];
    drive(made.open().unwrap().commit(written)).unwrap();
    let unfound = within(&made);
    drop(made);
    Connection::open(&file)
        .unwrap()
        .pragma_update(None, "user_version", 12)
        .unwrap();
    let before = (unfound, version(&file));

    let opened = File::at(&file, Backward::default()).unwrap();
    let first = (within(&opened), version(&file));
    let again = within(&File::at(&file, Backward::default()).unwrap());

    let waiting = || ["waiting".to_owned()].to_vec();
    assert_eq!(before, ([Vec::new(), Vec::new()], 12));
    assert_eq!(first, ([waiting(), waiting()], 13));
    assert_eq!(again, [waiting(), waiting()]);
    drop(opened);
    remove(&file);
}

/// An opening as it stands, a copy's, moves nothing forward: it refuses a file at the version
/// before the store's and leaves it there, and opens one at the store's.
///
/// Scenario: a store on a file holds one step; a connection of the test's own sets the file back
/// to version 12, the store's before. It is opened as it stands; then set to 13 and opened as it
/// stands again.
///
/// Expected behavior:
/// - at 12, the opening is refused as a file at version 12 where the store reads 13, and the
///   file is still at 12;
/// - at 13, the opening goes through and a handle on it reads the step's fact.
#[test]
fn an_opening_as_it_stands_refuses_a_file_at_the_version_before_and_moves_nothing() {
    let file = path("standing.db");
    remove(&file);
    let made = File::new(&file, Backward::default()).unwrap();
    drive(
        made.open()
            .unwrap()
            .commit(one(at(0, 0), at(1, 1), 1, "sent")),
    )
    .unwrap();
    drop(made);
    let set = |to: i64| {
        Connection::open(&file)
            .unwrap()
            .pragma_update(None, "user_version", to)
            .unwrap();
    };
    set(12);

    let refused = File::standing(&file, Backward::default()).map(drop);
    let kept = version(&file);
    set(13);
    let opened = File::standing(&file, Backward::default()).unwrap();
    let read = drive(opened.open().unwrap().read(&space(), By::Facts(Vec::new()))).unwrap();

    assert!(
        matches!(
            refused,
            Err(munus_store_embedded::Unopened::Version {
                holds: 12,
                reads: 13
            })
        ),
        "{refused:?}"
    );
    assert_eq!(kept, 12);
    assert_ne!(read.head.revision.0, 0);
    drop(opened);
    remove(&file);
}
