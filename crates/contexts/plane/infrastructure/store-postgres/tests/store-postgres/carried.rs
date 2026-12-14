// SPDX-License-Identifier: Apache-2.0
//! What a write that rests on a turn or a value does beside another writer of it, which the suite
//! cannot see: a connection of the tests writes the turn or the value, as a pull or a keep does,
//! and holds its transaction open while the store's write waits on it. A step that opens a turn
//! read as none, a pull over the turn it read and a keep over the value it read each then find
//! that it moved, and write nothing over it.

use std::sync::Arc;

use kernel::shape::ledger::{Generation, Id, Name, Signal, Time};
use store::{Beside, By, Commit, Keep, Kept, Ledger, Moved, Turn, TurnBy, TurnOver};

use crate::factory::{connected, named, opened, quoted, runtime, waiting};
use crate::fixture::{head, home, name, step};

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
            .read(&home(), By::Entry(Id("writes".to_owned())))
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
