// SPDX-License-Identifier: Apache-2.0
//! What a write that rests on a turn or a value does beside another writer of it, which the suite
//! cannot see: a connection of the tests writes the turn or the value, as a pull or a keep does,
//! and holds its transaction open while the store's write waits on it. A step that opens a turn
//! read as none, a pull over the turn it read and a keep over the value it read each then find
//! that it moved, and write nothing over it. And a step held by the tests between its two flights,
//! while a pull or a keep of what it rests on is made on another handle: of the two, the one that
//! comes second is told what the first moved, as it is where they come one after the other.

use std::sync::Arc;

use kernel::shape::ledger::{Generation, Id, Name, Signal, Time};
use munus_store_postgres::Postgres;
use store::{
    Beside, By, Commit, Keep, Kept, Keys, Ledger, Moved, Step, Turn, TurnBy, TurnOver, ValueOver,
};

use crate::factory::{connected, named, opened, quoted, runtime, waiting};
use crate::fixture::{fact, head, home, name, step};

/// Returns the turn `t` of the registration `r` at its first incarnation, written as `written`.
fn turn(written: &str) -> Turn {
    Turn {
        registration: Id("r".to_owned()),
        incarnation: Generation(1),
        name: name("t"),
        open: true,
        fetched: Vec::new(),
        written: written.as_bytes().to_vec(),
    }
}

/// Returns the key of [`turn`].
fn key() -> (Id, Generation, Name) {
    (Id("r".to_owned()), Generation(1), name("t"))
}

/// Returns the bytes of the turn the space holds under [`key`], if any.
async fn standing<S: Ledger>(store: &S) -> Vec<Vec<u8>> {
    let (registration, incarnation, named) = key();
    let by = TurnBy::Key(registration, incarnation, named);
    let found = store.turns(&home(), by).await.unwrap().turns;
    found.into_iter().map(|turn| turn.written).collect()
}

/// A step that opens a turn read as none waits for another writer that opens it beside it, and is
/// then told the turn moved, writing nothing over it.
///
/// Scenario: an empty store; a connection of the tests writes the turn `t` of `r` as `theirs`, as
/// a pull that opens it does, and holds its transaction open; a step on the empty head that writes
/// that turn as `ours`, read as none, is committed meanwhile, and the other write then committed
/// (§4.6, §10).
///
/// Expected behavior:
/// - the step waits on the turn;
/// - once the other write is committed, the step is told the turn moved;
/// - the turn reads `theirs`, and nothing of the step is written.
#[test]
fn a_step_that_opens_a_turn_never_writes_over_one_another_writer_opened_beside_it() {
    runtime().block_on(async {
        let admin = connected().await;
        let (_place, store) = opened("opened turn").await;
        let schema = quoted(&named("opened turn", 0));
        admin.batch_execute("BEGIN").await.unwrap();
        let opening = format!(
            "INSERT INTO {schema}.turn (space, registration, incarnation, name, open, written)
             VALUES ('a', 'r', 1, 't', true, 'theirs')"
        );
        admin.query_typed(&opening, &[]).await.unwrap();
        let mut writing = step(0, &["writes"]);
        writing.turns = vec![TurnOver {
            turn: turn("ours"),
            read: None,
        }];
        let store = Arc::new(store);
        let behind = Arc::clone(&store);
        let committing = tokio::spawn(async move { behind.commit(writing).await });

        let waited = waiting(&named("opened turn", 0), 1).await;
        admin.batch_execute("COMMIT").await.unwrap();
        let answer = committing.await.unwrap();
        let turns = standing(&*store).await;
        let read = store
            .read(&home(), By::Entries(vec![Id("writes".to_owned())]))
            .await
            .unwrap();

        assert!(waited);
        assert_eq!(
            answer,
            Ok(Commit::Moved(Moved::Turn {
                changed: vec![key()]
            }))
        );
        assert_eq!(turns, [b"theirs".to_vec()]);
        assert_eq!((read.head, read.rows), (head(0), Vec::new()));
    });
}

/// A pull waits for another writer of the turn it read, and is then told it moved, writing nothing
/// over it.
///
/// Scenario: a step opens the turn `t` of `r` as `first`; a connection of the tests writes it as
/// `theirs`, as a step or a pull does, and holds its transaction open; a pull of it as `ours`,
/// over `first`, is made meanwhile, and the other write then committed (§4.6).
///
/// Expected behavior:
/// - the pull waits on the turn;
/// - once the other write is committed, the pull says the turn moved;
/// - the turn reads `theirs`.
#[test]
fn a_pull_never_keeps_its_turn_over_another_writer_s_beside_it() {
    runtime().block_on(async {
        let admin = connected().await;
        let (_place, store) = opened("pulled turn").await;
        let schema = quoted(&named("pulled turn", 0));
        let mut opening = step(0, &["opens"]);
        opening.turns = vec![TurnOver {
            turn: turn("first"),
            read: None,
        }];
        store.commit(opening).await.unwrap();
        admin.batch_execute("BEGIN").await.unwrap();
        let moving = format!("UPDATE {schema}.turn SET written = 'theirs'");
        admin.query_typed(&moving, &[]).await.unwrap();
        let store = Arc::new(store);
        let behind = Arc::clone(&store);
        let pulling = tokio::spawn(async move {
            behind
                .pull(&home(), turn("ours"), Some(b"first".as_slice()))
                .await
        });

        let waited = waiting(&named("pulled turn", 0), 1).await;
        admin.batch_execute("COMMIT").await.unwrap();
        let answer = pulling.await.unwrap();
        let turns = standing(&*store).await;

        assert!(waited);
        assert_eq!(answer, Ok(Keep::Moved));
        assert_eq!(turns, [b"theirs".to_vec()]);
    });
}

/// A keep over the value it read waits for another writer of that value, and is then told it
/// moved, writing nothing over it.
///
/// Scenario: a cursor's value about `f` is kept as `first`; a connection of the tests changes it
/// to `theirs`, as a keep does, and holds its transaction open; a keep of `ours` over `first` is
/// made meanwhile, and the change then committed (§1.3).
///
/// Expected behavior:
/// - the keep waits on the value;
/// - once the change is committed, the keep says the value moved;
/// - the value reads `theirs`.
#[test]
fn a_keep_over_a_value_never_writes_over_another_writer_s_beside_it() {
    runtime().block_on(async {
        let admin = connected().await;
        let (_place, store) = opened("kept over").await;
        let schema = quoted(&named("kept over", 0));
        let f = Id("f".to_owned());
        let kept = |value: &str| Kept {
            at: Time(5),
            value: value.as_bytes().to_vec(),
            due: None,
        };
        store
            .keep(&home(), Signal::Cursor, &f, kept("first"), head(0))
            .await
            .unwrap();
        admin.batch_execute("BEGIN").await.unwrap();
        let changed = format!("UPDATE {schema}.signal SET value = 'theirs'");
        admin.query_typed(&changed, &[]).await.unwrap();
        let store = Arc::new(store);
        let behind = Arc::clone(&store);
        let keeping = tokio::spawn(async move {
            let over = (Signal::Cursor, &f);
            let read = Some(b"first".as_slice());
            behind
                .keep_over(&home(), over, kept("ours"), head(0), read)
                .await
        });

        let waited = waiting(&named("kept over", 0), 1).await;
        admin.batch_execute("COMMIT").await.unwrap();
        let answer = keeping.await.unwrap();
        let value = store
            .signal(&home(), Signal::Cursor, &Id("f".to_owned()))
            .await
            .unwrap()
            .map(|kept| kept.value);

        assert!(waited);
        assert_eq!(answer, Ok(Keep::Moved));
        assert_eq!(value, Some(b"theirs".to_vec()));
    });
}

/// Returns the heartbeat that came at `at`, its bytes `t` and that time, stating that its hold
/// falls due at `due`.
fn beat(at: u64, due: u64) -> Kept {
    Kept {
        at: Time(at),
        value: format!("t{at}").into_bytes(),
        due: Some(Time(due)),
    }
}

/// Makes the hold `h`, due at 100, at (1, 1), with its heartbeat at 10 kept where `read` is that
/// heartbeat's bytes, and none where it is none; and returns the step that ends `h` at (1, 2),
/// resting on the heartbeat as `read` says.
pub async fn ending(store: &Postgres, read: Option<&[u8]>) -> Step {
    let h = Id("h".to_owned());
    let mut making = step(0, &["make"]);
    making.facts = vec![fact(
        "h",
        "live",
        Keys {
            due: Some(Time(100)),
            ..Keys::default()
        },
    )];
    store.commit(making).await.unwrap();
    if read.is_some() {
        let (space, first) = (home(), beat(10, 100));
        let kept = store.keep(&space, Signal::Heartbeat, &h, first, head(1));
        kept.await.unwrap();
    }
    let mut ending = step(1, &["end"]);
    ending.values = vec![ValueOver {
        signal: Signal::Heartbeat,
        about: h,
        read: read.map(<[u8]>::to_vec),
    }];
    ending.facts = vec![fact("h", "ended", Keys::default())];
    ending
}

/// Keeps the heartbeat at 20 about `h`, due at 200, decided at (1, 1), over the one `read` names.
pub async fn kept_over(store: &Postgres, read: Option<&[u8]>) -> Result<Keep, store::Error> {
    let h = Id("h".to_owned());
    let over = (Signal::Heartbeat, &h);
    store
        .keep_over(&home(), over, beat(20, 200), head(1), read)
        .await
}

/// Returns the heartbeat about `h` and the bytes of `h`, as the store holds them.
pub async fn found(store: &Postgres) -> (Option<Vec<u8>>, Vec<Vec<u8>>) {
    let h = Id("h".to_owned());
    let value = store.signal(&home(), Signal::Heartbeat, &h).await.unwrap();
    let read = store.read(&home(), By::Facts(vec![h])).await.unwrap();
    let rows = read.rows.into_iter().map(|row| row.written).collect();
    (value.map(|kept| kept.value), rows)
}

/// A step that ends a hold resting on its heartbeat, and a keep of a later heartbeat decided before
/// the end, one after the other: the second is told what the first moved, in either order, and
/// whether the step read the heartbeat or none.
///
/// Scenario: for a heartbeat about `h` read at 10 and one read as none, each in a store of its own
/// in each order: `h` made, due at 100; a step that ends it at (1, 2), resting on the heartbeat as
/// read; and a keep of the heartbeat at 20, over the one read, decided at (1, 1) and stating 200
/// (§1.3, §3.2).
///
/// Expected behavior:
/// - where the step comes first, it lands, and the keep is told `h` moved: the heartbeat stays as
///   read;
/// - where the keep comes first, it is kept, and the step is told the heartbeat about `h` changed:
///   `h` stays live.
#[test]
fn a_step_that_ends_a_hold_and_a_keep_of_its_heartbeat_one_after_the_other_never_both_land() {
    runtime().block_on(async {
        let mut answers = Vec::new();
        for (n, read) in [Some(&b"t10"[..]), None].into_iter().enumerate() {
            let (_first, store) = opened(&format!("serial step {n}")).await;
            let step = ending(&store, read).await;
            let committed = store.commit(step).await;
            let kept = kept_over(&store, read).await;
            answers.push((committed, kept, found(&store).await));
            let (_second, store) = opened(&format!("serial keep {n}")).await;
            let step = ending(&store, read).await;
            let kept = kept_over(&store, read).await;
            let committed = store.commit(step).await;
            answers.push((committed, kept, found(&store).await));
        }

        let changed = Commit::Moved(Moved::Signal {
            changed: vec![(Signal::Heartbeat, Id("h".to_owned()))],
        });
        let ended = vec![b"ended".to_vec()];
        let live = vec![b"live".to_vec()];
        assert_eq!(
            answers,
            [
                (
                    Ok(Commit::Landed(head(2))),
                    Ok(Keep::Moved),
                    (Some(b"t10".to_vec()), ended.clone())
                ),
                (
                    Ok(changed.clone()),
                    Ok(Keep::Kept),
                    (Some(b"t20".to_vec()), live.clone())
                ),
                (Ok(Commit::Landed(head(2))), Ok(Keep::Moved), (None, ended)),
                (Ok(changed), Ok(Keep::Kept), (Some(b"t20".to_vec()), live)),
            ]
        );
    });
}

/// Holds what a step and a keep made at once came to.
struct Raced {
    /// Whether the step and then the keep came to wait.
    waited: bool,
    /// What the step answered.
    committed: Result<Commit, store::Error>,
    /// What the keep answered.
    kept: Result<Keep, store::Error>,
    /// The heartbeat about `h` and the bytes of `h` the store then holds.
    held: (Option<Vec<u8>>, Vec<Vec<u8>>),
}

/// Holds the step that ends `h`, resting on its heartbeat as `read` says, between its two flights,
/// by a connection of the tests that takes the table of content first; makes the keep of the
/// heartbeat at 20 over `read` on another handle meanwhile; and lets the step go once both wait.
async fn raced(word: &str, read: Option<&'static [u8]>) -> Raced {
    let admin = connected().await;
    let (place, store) = opened(word).await;
    let beside = place.open().await.unwrap();
    let schema = named(word, 0);
    let step = ending(&store, read).await;
    admin.batch_execute("BEGIN").await.unwrap();
    let held = format!("LOCK TABLE {}.content IN EXCLUSIVE MODE", quoted(&schema));
    admin.batch_execute(&held).await.unwrap();
    let store = Arc::new(store);
    let behind = Arc::clone(&store);
    let committing = tokio::spawn(async move { behind.commit(step).await });
    let paused = waiting(&schema, 1).await;
    let keeping = tokio::spawn(async move { kept_over(&beside, read).await });
    let blocked = waiting(&schema, 2).await;
    admin.batch_execute("COMMIT").await.unwrap();
    let committed = committing.await.unwrap();
    let kept = keeping.await.unwrap();
    Raced {
        waited: paused && blocked,
        committed,
        kept,
        held: found(&store).await,
    }
}

/// A keep of a heartbeat decided before its hold ended waits for the step under way that ends it
/// resting on the heartbeat it read, and is then told the hold moved.
///
/// Scenario: `h` made, due at 100, and its heartbeat at 10 kept; a step that ends `h` resting on
/// that heartbeat, held by a connection of the tests between its two flights; a keep of the
/// heartbeat at 20 over it, decided at (1, 1) and stating 200, made on another handle meanwhile;
/// the step then let go (§1.3, §3.2).
///
/// Expected behavior:
/// - the step and then the keep wait;
/// - the step lands, and the keep is told `h` moved, as it is where it comes second;
/// - the heartbeat stays at 10, and `h` reads `ended`.
#[test]
fn a_keep_of_a_heartbeat_beside_a_step_that_ends_its_hold_resting_on_it_is_told_it_moved() {
    runtime().block_on(async {
        let raced = raced("raced beat", Some(b"t10")).await;

        assert!(raced.waited);
        assert_eq!(raced.committed, Ok(Commit::Landed(head(2))));
        assert_eq!(raced.kept, Ok(Keep::Moved));
        let ended = vec![b"ended".to_vec()];
        assert_eq!(raced.held, (Some(b"t10".to_vec()), ended));
    });
}

/// A first heartbeat decided before its hold ended waits for the step under way that ends it
/// resting on no heartbeat, and is then told the hold moved: what was read as none is held too.
///
/// Scenario: `h` made, due at 100, with no heartbeat; a step that ends `h` resting on none, held
/// by a connection of the tests between its two flights; a keep of the heartbeat at 20 over none,
/// decided at (1, 1) and stating 200, made on another handle meanwhile; the step then let go
/// (§1.3, §3.2).
///
/// Expected behavior:
/// - the step and then the keep wait;
/// - the step lands, and the keep is told `h` moved;
/// - no heartbeat stands, and `h` reads `ended`.
#[test]
fn a_first_heartbeat_beside_a_step_that_ends_its_hold_resting_on_none_is_told_it_moved() {
    runtime().block_on(async {
        let raced = raced("raced none", None).await;

        assert!(raced.waited);
        assert_eq!(raced.committed, Ok(Commit::Landed(head(2))));
        assert_eq!(raced.kept, Ok(Keep::Moved));
        assert_eq!(raced.held, (None, vec![b"ended".to_vec()]));
    });
}

/// A pull of a turn waits for the step under way that moves it over the same turn, and is then
/// told it moved, writing nothing over it.
///
/// Scenario: a step opens the turn `t` of `r` as `first`; a step that writes it as `ours` over
/// `first`, held by a connection of the tests between its two flights; a pull of it as `theirs`
/// over `first`, made on another handle meanwhile; the step then let go (§4.6).
///
/// Expected behavior:
/// - the step and then the pull wait;
/// - the step lands, and the pull is told the turn moved;
/// - the turn reads `ours`.
#[test]
fn a_pull_beside_a_step_that_moves_the_turn_it_read_is_told_it_moved() {
    runtime().block_on(async {
        let admin = connected().await;
        let (place, store) = opened("raced turn").await;
        let beside = place.open().await.unwrap();
        let schema = named("raced turn", 0);
        let mut opening = step(0, &["opens"]);
        opening.turns = vec![TurnOver {
            turn: turn("first"),
            read: None,
        }];
        store.commit(opening).await.unwrap();
        let mut moving = step(1, &["moves"]);
        moving.turns = vec![TurnOver {
            turn: turn("ours"),
            read: Some(b"first".to_vec()),
        }];
        admin.batch_execute("BEGIN").await.unwrap();
        let held = format!("LOCK TABLE {}.content IN EXCLUSIVE MODE", quoted(&schema));
        admin.batch_execute(&held).await.unwrap();
        let store = Arc::new(store);
        let behind = Arc::clone(&store);
        let committing = tokio::spawn(async move { behind.commit(moving).await });

        let paused = waiting(&schema, 1).await;
        let read = Some(b"first".as_slice());
        let pulling = tokio::spawn(async move { beside.pull(&home(), turn("theirs"), read).await });
        let blocked = waiting(&schema, 2).await;
        admin.batch_execute("COMMIT").await.unwrap();
        let committed = committing.await.unwrap();
        let pulled = pulling.await.unwrap();
        let turns = standing(&*store).await;

        assert!(paused && blocked);
        assert_eq!(committed, Ok(Commit::Landed(head(2))));
        assert_eq!(pulled, Ok(Keep::Moved));
        assert_eq!(turns, [b"ours".to_vec()]);
    });
}
