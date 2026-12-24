// SPDX-License-Identifier: Apache-2.0
//! What the store keeps of a step that the suite does not ask: a fact named twice in one step at
//! its last state, every name the kernel can make, kept and found in the order of its bytes; and
//! the read by due time and a signal's move of a due time, held before the store built the
//! courier's group, which holds both now; and a space's refusals summed past what a store's
//! integer holds, which no count reaches.

use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Signal, Space, Time};
use kernel::shape::parties::Party;
use kernel::shape::seats::Region;
use store::{Beside, By, Commit, Courier, Due, Error, Feed, Followers, Kept, Keys, Ledger, Read};

use tokio_postgres::types::{ToSql, Type};

use crate::factory::{connected, named, opened, quoted, runtime};
use crate::fixture::{fact, head, home, name, seat, step};

/// Returns the ids a read found, in its order.
fn ids(read: &Read) -> Vec<&str> {
    read.rows.iter().map(|row| row.id.0.as_str()).collect()
}

/// A fact named twice in one step stands at its last state, found by its last keys alone.
///
/// Scenario: one step names the fact `f` twice: first as `first`, its envelope naming the seat
/// `p1` and covering the seat of `lock` at `x`; then as `last`, naming `p2` and covering the seat at
/// `y`.
///
/// Expected behavior:
/// - the step lands;
/// - `f` reads as `last`;
/// - a read by `p1` and a read by the seat at `x` find nothing, and a read by `p2` and a read by
///   the seat at `y` each find `f`.
#[test]
fn a_fact_named_twice_in_one_step_stands_at_its_last_state_found_by_its_last_keys_alone() {
    runtime().block_on(async {
        let (_place, store) = opened("twice").await;
        let keyed = |party: &str, point: &str| Keys {
            parties: vec![Party::Seat(seat("member", party))],
            regions: vec![Region::Seat(seat("lock", point))],
            within: Vec::new(),
            due: None,
            counts: Vec::new(),
        };
        let mut moves = step(0, &["moves"]);
        moves.facts = vec![
            fact("f", "first", keyed("p1", "x")),
            fact("f", "last", keyed("p2", "y")),
        ];

        let landed = store.commit(moves).await;
        let space = home();
        let read = |by| store.read(&space, by);
        let found = read(By::Facts(vec![Id("f".to_owned())])).await.unwrap();
        let by = [
            read(By::Party(Party::Seat(seat("member", "p1"))))
                .await
                .unwrap(),
            read(By::Region(Region::Seat(seat("lock", "x"))))
                .await
                .unwrap(),
            read(By::Party(Party::Seat(seat("member", "p2"))))
                .await
                .unwrap(),
            read(By::Region(Region::Seat(seat("lock", "y"))))
                .await
                .unwrap(),
        ];

        assert_eq!(landed, Ok(Commit::Landed(head(1))));
        assert_eq!(
            found.rows.first().map(|row| row.written.as_slice()),
            Some(b"last".as_slice())
        );
        assert_eq!(
            by.iter().map(ids).collect::<Vec<_>>(),
            [Vec::<&str>::new(), Vec::new(), vec!["f"], vec!["f"]]
        );
    });
}

/// Every name the kernel can make is kept, and found in the order of its bytes.
///
/// Scenario: one step writes facts under the ids `b`, `a` followed by U+0000, `é`, `Z` and `a`,
/// each naming the seat `w`, and its entry under an id that holds U+0000.
///
/// Expected behavior:
/// - the step lands;
/// - a read by `w` finds the five in the order of their bytes: `Z`, `a`, `a` and U+0000, `b`,
///   `é`;
/// - a read by the entry's id finds it.
#[test]
fn every_name_the_kernel_can_make_is_kept_and_found_in_the_order_of_its_bytes() {
    runtime().block_on(async {
        let (_place, store) = opened("names").await;
        let named = Keys {
            parties: vec![Party::Seat(seat("member", "w"))],
            ..Keys::default()
        };
        let mut many = step(0, &["entry\u{0}id"]);
        many.facts = ["b", "a\u{0}", "é", "Z", "a"]
            .map(|id| fact(id, id, named.clone()))
            .to_vec();

        let landed = store.commit(many).await;
        let party = store
            .read(&home(), By::Party(Party::Seat(seat("member", "w"))))
            .await
            .unwrap();
        let entry = store
            .read(&home(), By::Entries(vec![Id("entry\u{0}id".to_owned())]))
            .await
            .unwrap();

        assert_eq!(landed, Ok(Commit::Landed(head(1))));
        assert_eq!(ids(&party), ["Z", "a", "a\u{0}", "b", "é"]);
        assert_eq!(ids(&entry), ["entry\u{0}id"]);
    });
}

/// Returns the keys of a fact due at `at`, or never.
fn due(at: Option<u64>) -> Keys {
    Keys {
        due: at.map(Time),
        ..Keys::default()
    }
}

/// A read by due time answers the facts of the space due by it, the earliest first.
///
/// Scenario: one step writes the facts `ten`, due at 10, `five`, due at 5, and `never`, due at no
/// time; a step of the space `b` writes `other`, due at 1 (§8.2).
///
/// Expected behavior:
/// - by 4 nothing is due;
/// - by 5, `five`; by 10 and by 100, `five` then `ten`;
/// - `never` and the other space's fact are never answered.
#[test]
fn a_read_by_due_time_answers_the_facts_of_the_space_due_by_it_the_earliest_first() {
    runtime().block_on(async {
        let (_place, store) = opened("due").await;
        let mut written = step(0, &["dues"]);
        written.facts = vec![
            fact("ten", "ten", due(Some(10))),
            fact("five", "five", due(Some(5))),
            fact("never", "never", due(None)),
        ];
        let mut elsewhere = step(0, &["elsewhere"]);
        elsewhere.space = Space(name("b"));
        elsewhere.facts = vec![fact("other", "other", due(Some(1)))];
        store.commit(written).await.unwrap();
        store.commit(elsewhere).await.unwrap();

        let mut found = Vec::new();
        for by in [4, 5, 10, 100] {
            let read = store.read(&home(), By::Due(Time(by))).await.unwrap();
            found.push(ids(&read).join(" "));
        }

        assert_eq!(found, ["", "five", "five ten", "five ten"]);
    });
}

/// A signal moves a fact's due time only where it stands and nothing moved the fact since the
/// signal was decided.
///
/// Scenario: a step writes `f`, due at 10, and `g`, due at no time; heartbeats about `f` are kept,
/// due at 20 and decided at that step, then due at 5 decided at a revision the space does not
/// hold; one about `g`, due at 3; then a second step moves `f`, due at 30, and a heartbeat decided
/// at the first step comes, due at 7 (§8.2; `store::Beside::keep`).
///
/// Expected behavior:
/// - after the first heartbeat `f` is due by 20 and not by 15;
/// - the heartbeat decided at a revision the space does not hold moves nothing, and the one
///   about `g` gives it no due time;
/// - after the second step the late heartbeat moves nothing: `f` is due by 30 and not by 29.
#[test]
fn a_signal_moves_a_fact_s_due_time_only_where_it_stands_and_nothing_moved_it_since() {
    runtime().block_on(async {
        let (_place, store) = opened("moves").await;
        let mut first = step(0, &["first"]);
        first.facts = vec![fact("f", "f", due(Some(10))), fact("g", "g", due(None))];
        store.commit(first).await.unwrap();
        let beat = |about: &str, at: u64, decided: u64| {
            let store = &store;
            let about = Id(about.to_owned());
            async move {
                let kept = Kept {
                    at: Time(at),
                    value: b"beat".to_vec(),
                    due: Some(Time(at)),
                };
                store
                    .keep(&home(), Signal::Heartbeat, &about, kept, head(decided))
                    .await
                    .unwrap();
            }
        };
        let due_by = |by: u64| {
            let store = &store;
            async move {
                let read = store.read(&home(), By::Due(Time(by))).await.unwrap();
                ids(&read).join(" ")
            }
        };

        beat("f", 20, 1).await;
        let moved = [due_by(15).await, due_by(20).await];
        beat("f", 5, 9).await;
        beat("g", 3, 1).await;
        let kept = [due_by(19).await, due_by(20).await];
        let mut second = step(1, &["second"]);
        second.facts = vec![fact("f", "f", due(Some(30)))];
        store.commit(second).await.unwrap();
        beat("f", 7, 1).await;
        let late = [due_by(29).await, due_by(30).await];

        assert_eq!(moved, [String::new(), "f".to_owned()]);
        assert_eq!(kept, [String::new(), "f".to_owned()]);
        assert_eq!(late, [String::new(), "f".to_owned()]);
    });
}

/// What is due and the feed, asked for more items than a `bigint` counts, give every item.
///
/// Scenario: one step writes the facts `f` and `g`, each due at 3, in two entries; what is due by 5
/// and the feed from the empty cursor are each asked for `usize::MAX` items, a limit past what
/// Postgres's `bigint` holds, which the store reads as every item.
///
/// Expected behavior:
/// - what is due gives `f` and `g`, each due at 3;
/// - the feed gives the step's two entries.
#[test]
fn a_limit_past_a_bigint_gives_every_item_due_and_every_entry_fed() {
    runtime().block_on(async {
        let (_place, store) = opened("limits").await;
        let mut written = step(0, &["one", "two"]);
        written.facts = vec![fact("f", "f", due(Some(3))), fact("g", "g", due(Some(3)))];
        store.commit(written).await.unwrap();

        let mut found = store.due(Time(5), None, usize::MAX).await.unwrap();
        found.sort_by(|one, other| one.about.0.cmp(&other.about.0));
        let fed = store.feed(&home(), head(0), usize::MAX).await.unwrap();

        let item = |about: &str| Due {
            space: home(),
            about: Id(about.to_owned()),
            at: Time(3),
        };
        assert_eq!(found, [item("f"), item("g")]);
        let at = match fed {
            Feed::Entries(entries) => entries.iter().map(|entry| entry.at).collect(),
            Feed::TooOld => Vec::new(),
        };
        assert_eq!(at, [head(1), head(2)]);
    });
}

/// A cursor past 2^63 names no entry, so the feed from it is too old, and it is never saved.
///
/// Scenario: a store on a real Postgres whose space holds one step of two entries; the feed is
/// read from cursors whose generation, or revision, is 2^63, which no entry the store keeps can
/// name; a follower saves its cursor at the step's head, then one whose revision is 2^63.
///
/// Expected behavior:
/// - the feed from each cursor past 2^63 says that the cursor is too old, and from the step's
///   first entry gives its second;
/// - the save of the cursor past 2^63 is refused as `too_large`, and the follower's cursor stays at
///   the step's head.
#[test]
fn a_cursor_past_2_63_is_too_old_to_feed_from_and_never_saved() {
    runtime().block_on(async {
        let (_place, store) = opened("cursors").await;
        store.commit(step(0, &["one", "two"])).await.unwrap();
        let past = 1_u64 << 63;
        let at = |generation, revision| Bookmark {
            generation: Generation(generation),
            revision: Revision(revision),
        };
        let follower = name("follower");

        let fed = [
            store.feed(&home(), at(past, 1), 10).await,
            store.feed(&home(), at(1, past), 10).await,
        ];
        let from_first = store.feed(&home(), head(1), 10).await.unwrap();
        store.save(&follower, &home(), head(2)).await.unwrap();
        let saved = store.save(&follower, &home(), at(1, past)).await;
        let kept = store.cursor(&follower, &home()).await;

        assert_eq!(fed, [Ok(Feed::TooOld), Ok(Feed::TooOld)]);
        let given = match from_first {
            Feed::Entries(entries) => entries.iter().map(|entry| entry.at).collect(),
            Feed::TooOld => Vec::new(),
        };
        assert_eq!(given, [head(2)]);
        assert_eq!(saved, Err(Error::TooLarge));
        assert_eq!(kept, Ok(Some(head(2))));
    });
}

/// A space's refusals are summed in the database past what a store's integer holds: a sum past
/// 2^63 reads back exact, and one past what a `u64` holds reads back at its most.
///
/// Scenario: the tests' own connection writes, in the home space, three rows of `full` at
/// 2^63 - 1 each and two of `not_found` at 2^62 each, by rules and authors of their own; no count
/// reaches such numbers, and the store sums them in one statement.
///
/// Expected behavior:
/// - `full` reads `u64::MAX`, its sum past it held there;
/// - `not_found` reads 2^63, a sum no `bigint` holds, exact;
/// - the codes come in the order of their bytes.
#[test]
fn a_space_s_refusals_summed_past_a_store_s_integer_read_back_exact_and_held_at_a_u64_s_most() {
    runtime().block_on(async {
        let (_place, store) = opened("most").await;
        let client = connected().await;
        let insert = format!(
            "INSERT INTO {}.refusal (space, code, rule, author, count) VALUES ($1, $2, $3, $4, $5)",
            quoted(&named("most", 0))
        );
        let space = store::kept::keys::space(&home()).as_bytes().to_vec();
        let rows = [
            ("full", "a", i64::MAX),
            ("full", "b", i64::MAX),
            ("full", "c", i64::MAX),
            ("not_found", "a", 1 << 62),
            ("not_found", "b", 1 << 62),
        ];
        for (code, by, count) in rows {
            let (code, rule, author) = (code.as_bytes(), b"none()".as_slice(), by.as_bytes());
            let values: [(&(dyn ToSql + Sync), Type); 5] = [
                (&space, Type::BYTEA),
                (&code, Type::BYTEA),
                (&rule, Type::BYTEA),
                (&author, Type::BYTEA),
                (&count, Type::INT8),
            ];
            client.query_typed(&insert, &values).await.unwrap();
        }

        let read = store.refusals(&home()).await;

        let code = |text: &str| Name(text.to_owned());
        assert_eq!(
            read,
            Ok(vec![(code("full"), u64::MAX), (code("not_found"), 1 << 63)])
        );
    });
}
