// SPDX-License-Identifier: Apache-2.0
//! The restore of a data directory, in process, on a volume in memory ([`Volume`]): an apply
//! killed after each of its steps over seven anchors, and what the next start then does; and the
//! refusals of the plan, each provoked.

mod raised;
mod refused;
mod unfinished;
mod unledgered;
mod volume;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use cli::serve::{FILE, Restore, Restored, Serve, Token};
use cli::{Error, Unstarted};
use kernel::shape::ledger::{Generation, Name, Revision, Space};
use kernel::shape::parties::Principal;
use machine::{Acted, Machine, Setting};
use serde_json::{Map, Value, json};
use store::{Advance, Anchor, By, Count, Era, Ledger as _, Operator, Sink};
use store_embedded::Embedded;
use tokio::runtime::Runtime;
use wire::{Act, Text};

use super::super::clock::Hands;
use super::super::kept::{self, ANCHOR, Disk as _, LEDGER};
use super::super::{made, opened};
use super::{Applying, Read};
use volume::{Shared, Volume};

/// Returns the path of the data directory a test names `name`: a path of the volume's, which
/// names no other test's, since a store read where none stands is named for its directory.
fn data(name: &str) -> PathBuf {
    Path::new("restore").join(name)
}

/// Returns a runtime of one thread.
fn runtime() -> Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// A start of `munus serve --data` on a directory, served in process: its runtime and machine,
/// and the place its store is kept at, which the machine needs while it stands.
struct Started {
    /// The runtime it runs on.
    runtime: Runtime,
    /// The machine, its space made, the store judged against its anchor.
    machine: Machine<Embedded<Hands>, Shared>,
    /// Where the store is kept.
    _place: Box<dyn Send>,
}

/// Returns the start of the space `dev` on the data directory `data` of `volume`, as
/// `munus serve --data` starts it up to its listening, or why it does not start.
fn started(volume: &Volume, data: &Path) -> Result<Started, Error> {
    let args: Map<String, Value> =
        serde_json::from_value(json!({ "data": data.to_str().unwrap() })).unwrap();
    let token = Token::made()?;
    let start = Serve::read(&args, |_| Ok(token)).unwrap();
    let runtime = runtime();
    let kept = kept::directory(volume, data, FILE, Hands::System);
    let (place, anchor, lock) = runtime.block_on(kept)?;
    let (store, _courier, place) = opened(&start, place)?;
    let setting = Setting::new(
        Space(Name(start.space().to_owned())),
        Principal(Name(start.owner().to_owned())),
    );
    let machine = Machine::new(store, anchor, setting);
    made(&runtime, &start, &machine, None)?;
    drop(lock);
    Ok(Started {
        runtime,
        machine,
        _place: place,
    })
}

impl Started {
    /// Returns what the machine answers `who`'s act `line`.
    fn acted(&self, who: &str, line: &str) -> Acted {
        let act: Act = serde_json::from_str(line).unwrap();
        let principal = Text::new(who).unwrap();
        let asserted = BTreeMap::new();
        let acted = self.machine.act(&principal, &asserted, &act);
        self.runtime.block_on(acted).unwrap()
    }

    /// Returns the number of the task that ana's send `n` to bo opened, none where it was not
    /// admitted or opened none.
    fn sent(&self, n: u32) -> Option<u64> {
        let line = format!(
            r#"{{"id":"a{n}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{n}"}}"#
        );
        let Acted::Receipt(receipt) = self.acted("ana", &line) else {
            return None;
        };
        let task = receipt
            .opened
            .first()?
            .fact
            .as_str()
            .strip_prefix("task-")?;
        task.parse().ok()
    }

    /// Returns the generation and the revision of the head of the space `dev`.
    fn head(&self) -> (u64, u64) {
        let dev = Space(Name("dev".to_owned()));
        let read = self.machine.store().read(&dev, By::Facts(Vec::new()));
        let head = self.runtime.block_on(read).unwrap().head;
        (head.generation.0, head.revision.0)
    }

    /// Has `who` take their seat again, under an id of its own: what an agent does after a
    /// restore. Returns whether it landed.
    fn taken(&self, who: &str, again: u32) -> bool {
        let line = format!(
            r#"{{"id":"t-{who}-{again}","act":"take","as":{{"seat":"agent/{who}"}},"declared":["agent/{who}"]}}"#
        );
        matches!(self.acted(who, &line), Acted::Receipt(_))
    }
}

/// Returns a handle on the store in `data` of `volume`, opened as it stands.
fn standing(volume: &Volume, data: &Path) -> Embedded<Hands> {
    let place = volume.ledger_standing(&data.join(LEDGER), Hands::System);
    place.unwrap().open().unwrap()
}

/// Returns the bytes of a backup of the store in `data` of `volume`, taken through its port.
fn backup(volume: &Volume, data: &Path) -> Vec<u8> {
    let store = standing(volume, data);
    let mut copy = Kept(Vec::new());
    runtime().block_on(store.backup(&mut copy)).unwrap();
    copy.0
}

/// A backup's bytes, kept as they are written.
struct Kept(Vec<u8>);

impl Sink for Kept {
    fn write(&mut self, chunk: &[u8]) -> impl Future<Output = Result<(), store::Error>> + Send {
        self.0.extend_from_slice(chunk);
        std::future::ready(Ok(()))
    }
}

/// Restores in `data` of `volume` its own backup `copy` through the store's port at `era`, the
/// anchor left as it stands, as an operator would by hand.
fn put_back(volume: &Volume, data: &Path, copy: &[u8], era: u64) {
    let store = standing(volume, data);
    let mut bytes = super::Bytes::of(copy);
    runtime()
        .block_on(store.restore(&mut bytes, Era(era)))
        .unwrap();
}

/// What the scenario of the kills is served from: a directory that served, a copy of it taken at
/// its third generation, and the same directory served on after the copy.
struct Served {
    /// The volume the directory is on.
    volume: Volume,
    /// The directory, served on after the copy.
    data: PathBuf,
    /// The copy's bytes.
    copy: Vec<u8>,
    /// The highest task the copy holds.
    tasks: u64,
}

/// Returns a directory `name` on a volume of its own, places named for `word`, served to its
/// third generation, its copy and what the copy holds: the owner declares `agent`, ana and bo
/// register, and ana sends bo `1`; the store is restored through its port at the eras 1 then 2,
/// each from its own backup, each start then recording the restore, and ana takes her seat again
/// and sends `2` after each; the copy is taken; and ana takes her seat again and sends `5` and
/// `6`.
fn served(name: &str, word: &str) -> Served {
    let volume = Volume::new(word, None);
    let data = data(name);
    let start = started(&volume, &data).unwrap();
    let rule = r#"{"id":"o1","act":"rule","as":"owner","declared":["agent",["eligible","any"],["scope","key"]]}"#;
    assert!(matches!(start.acted("owner", rule), Acted::Receipt(_)));
    for who in ["ana", "bo"] {
        assert!(start.taken(who, 0), "{who}");
    }
    assert_eq!(start.sent(1), Some(1));
    drop(start);
    for era in 1..=2 {
        let own = backup(&volume, &data);
        put_back(&volume, &data, &own, era);
        let start = started(&volume, &data).unwrap();
        assert!(start.taken("ana", u32::try_from(era).unwrap()));
        assert!(start.sent(1 + u32::try_from(era).unwrap()).is_some());
    }
    let copy = backup(&volume, &data);
    let start = started(&volume, &data).unwrap();
    assert!(start.taken("ana", 3));
    let after = [start.sent(5), start.sent(6)];
    assert!(after.iter().all(Option::is_some), "{after:?}");
    drop(start);
    Served {
        volume,
        data,
        copy,
        tasks: 3,
    }
}

/// The seven anchors a kill is run over, each by its name, beside a store at the era 2 and a
/// copy of the space `dev` at its third generation that holds three tasks.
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
/// absent anchor, given what the copy needs: its head's revision and its counts.
fn anchoring(name: &str, revision: u64, counts: &[Count]) -> Option<Advance> {
    let dev = Space(Name("dev".to_owned()));
    let counted = |by: i64| -> Vec<Count> {
        (counts.iter())
            .map(|count| Count {
                next: count.next.saturating_add_signed(by),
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

/// Returns a directory served as [`served`] serves one, on a volume of its own named for `word`,
/// its anchor taken away and the anchor `name` made in its place, given what the copy needs: its
/// head's revision and its counts.
fn beside(word: &str, name: &str, revision: u64, counts: &[Count]) -> Served {
    let served = served("killed", word);
    let at = served.data.join(ANCHOR);
    served.volume.removed(&at);
    if let Some(advance) = anchoring(name, revision, counts) {
        let anchor = served.volume.anchor_made(&at).unwrap();
        runtime().block_on(anchor.advance(advance)).unwrap();
    }
    served
}

/// What the next start on a directory did after an apply was killed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    /// It served the directory as a new one, its space holding no entry: what a start does where
    /// neither a ledger nor an anchor stands, before an apply as after one killed before its move.
    Fresh,
    /// It served past every id and revision the copy holds: an agent's take and send landed, the
    /// send opening a task past the copy's.
    Serves,
    /// It refused `store_unopened`.
    Unopened,
    /// It refused `anchor_behind`.
    Behind,
    /// It refused `era_behind`.
    EraBehind,
}

/// Returns what the next start on `served`'s directory does, `tasks` the highest task the copy
/// holds; and fails where it serves but an agent's acts do not land past the copy, or it refuses
/// with another error.
fn next(served: &Served) -> Next {
    let (data, tasks) = (&served.data, served.tasks);
    match started(&served.volume, data) {
        Ok(start) if start.head() == (0, 0) => Next::Fresh,
        Ok(start) => {
            assert!(start.taken("ana", 9), "{}", data.display());
            let task = start.sent(9);
            assert!(
                task.is_some_and(|task| task > tasks),
                "{}: a send opened {task:?}, the copy holds {tasks} tasks",
                data.display()
            );
            Next::Serves
        }
        Err(Error::Unstarted(Unstarted::Unopened | Unstarted::Unmade)) => Next::Unopened,
        Err(Error::Behind(cli::Behind::Anchor { .. })) => Next::Behind,
        Err(Error::Behind(cli::Behind::Era { .. })) => Next::EraBehind,
        Err(error) => panic!("{}: {error:?}", data.display()),
    }
}

/// The step of an apply a kill follows, in the apply's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kill {
    /// The draft of a ledger made, where none stood.
    Drafted,
    /// The counts and revisions issued raised, where the anchor holds anything: the step 4.
    Raised,
    /// The port's restore landed, in the draft where there is one: the step 5.
    Restored,
    /// The draft moved into place, where there is one.
    Placed,
    /// The anchor made where none stood and every value raised, the apply's end: the step 6.
    Whole,
}

/// Runs the apply of `served`'s copy in its directory to the end of the step `last`, as a kill
/// just after it leaves it.
fn killed(served: &Served, last: Kill) {
    let (volume, data, copy) = (&served.volume, &served.data, &served.copy[..]);
    let runtime = runtime();
    let lock = super::locked(volume, &data.join(FILE)).unwrap();
    runtime.block_on(async {
        let plan = Read::of(volume, data, copy).await.unwrap();
        let mut applying = Applying::drafted(volume, data, plan).unwrap();
        if last >= Kill::Raised {
            applying.raised_before().await.unwrap();
        }
        if last >= Kill::Restored {
            applying.restored(copy).await.unwrap();
        }
        if last >= Kill::Placed {
            applying.placed().unwrap();
        }
        if last == Kill::Whole {
            applying.anchored().await.unwrap();
        }
    });
    drop(lock);
}

/// An apply killed after any of its steps, over any of seven anchors, leaves a directory that no
/// start serves wrongly: each start refuses, or serves past every id and revision the copy holds;
/// and an apply let run to its end is served after every one of them.
///
/// Scenario: a directory served to its third generation, a copy of it then, and the directory
/// served on (`served`), each time on a volume of its own. For each anchor of [`ANCHORS`], made in
/// place of the directory's own, beside its store at the era 2, from what the copy needs, and for
/// each of the apply's steps that write, 4 (the counts and revisions issued raised where the
/// anchor holds anything), 5 (the port's restore at the era past the store's and the anchor's)
/// and 6 (the anchor made where none stood and every value raised): the apply is run to the end
/// of that step, and the directory started. Each item says what the start does after the steps
/// 4, 5 and 6, in order.
///
/// Expected behavior:
/// - absent: `store_unopened`, `store_unopened`, serves;
/// - empty: `store_unopened`, `store_unopened`, serves;
/// - a charter's alone: `anchor_behind`, `anchor_behind`, serves;
/// - behind in a count alone, at the era 4, two past the store's: `era_behind`, serves, serves;
/// - behind in a generation: `anchor_behind`, `anchor_behind`, serves;
/// - ahead in every value, at the era 3, one past the store's: `era_behind`, serves, serves;
/// - lacking a space: `store_unopened`, `store_unopened`, serves;
/// - wherever a start serves, ana's take and send land, the send opening a task past the copy's
///   three.
#[test]
fn each_kill_of_an_apply_leaves_a_place_no_start_serves_wrongly() {
    use Next::{Behind, EraBehind, Serves, Unopened};

    let served = served("needs", "kills needs");
    let read = Read::of(&served.volume, &served.data, &served.copy);
    let plan = runtime().block_on(read).unwrap();
    let revision = plan.needs.heads[0].revision;
    let counts = plan.needs.counts.clone();
    drop((plan, served));
    let mut found = Vec::new();
    for name in ANCHORS {
        let mut row = Vec::new();
        for last in [Kill::Raised, Kill::Placed, Kill::Whole] {
            let served = beside(&format!("kills {name} {last:?}"), name, revision, &counts);
            killed(&served, last);
            row.push(next(&served));
        }
        found.push((name, row));
    }

    assert_eq!(
        found,
        [
            ("absent", vec![Unopened, Unopened, Serves]),
            ("empty", vec![Unopened, Unopened, Serves]),
            ("a charter's alone", vec![Behind, Behind, Serves]),
            ("behind in a count alone", vec![EraBehind, Serves, Serves]),
            ("behind in a generation", vec![Behind, Behind, Serves]),
            ("ahead in every value", vec![EraBehind, Serves, Serves]),
            ("lacking a space", vec![Unopened, Unopened, Serves]),
        ]
    );
}

/// An apply whose plan made again passes its check puts the copy back at the era past the later
/// of the store's and the anchor's, and one whose plan does not writes nothing.
///
/// Scenario: the directory of `served`, its anchor as its starts left it, at the era 2; the copy
/// planned, then applied with a check that refuses, then with one that passes.
///
/// Expected behavior:
/// - the plan says the store stands at the era 2 and the restore begins the era 3;
/// - the apply refused by its check answers the plan made again, and the store's era is still 2;
/// - the apply that passes puts back the copy's heads at the era 3, makes no anchor, and the next
///   start serves past the copy's tasks.
#[test]
fn an_apply_restores_only_where_its_check_passes() {
    let served = served("checked", "checked");
    let lock = served.data.join(FILE);
    let plan = super::restored(
        &served.volume,
        &served.data,
        &lock,
        &served.copy,
        Restore::Plan,
    );
    let Ok(Restored::Planned(planned)) = plan else {
        panic!("{plan:?}");
    };
    let refuses = |_: &cli::serve::Planned| false;
    let moved = super::restored(
        &served.volume,
        &served.data,
        &lock,
        &served.copy,
        Restore::Apply(&refuses),
    );
    let passes = |_: &cli::serve::Planned| true;
    let applied = super::restored(
        &served.volume,
        &served.data,
        &lock,
        &served.copy,
        Restore::Apply(&passes),
    );
    let next = next(&served);

    assert_eq!(
        (
            planned.store.as_ref().map(|store| store.era),
            planned.begins
        ),
        (Some(2), 3)
    );
    assert_eq!(moved, Ok(Restored::Moved(planned.clone())));
    let Ok(Restored::Applied(put)) = applied else {
        panic!("{applied:?}");
    };
    assert_eq!(
        (put.store.era, &put.store.heads, put.made),
        (3, &planned.copy, false)
    );
    assert_eq!(next, Next::Serves);
}
