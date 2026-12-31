// SPDX-License-Identifier: Apache-2.0
//! Spelling 6, read under this build: the bytes written before a gated act and a plan's index were
//! spelled, and before a closed task kept when its seat took it on, pinned beside the test as they
//! were, read back as the values they were written from.

use munus_machine::spell::{self, Unread};

/// Returns what this build reads of `line`, a value of the round trip's file, as the reader of its
/// kind, the kind its spelling names first: a fact, an entry, a turn, a heartbeat, a row of a door,
/// or what happened at an address; written again by this build. The position of a cursor, which
/// every spelling before the ninth kept, is read no more, so it is answered as unread.
fn written_again(line: &str) -> Result<Vec<u8>, Unread> {
    let bytes = line.as_bytes();
    match spell::kind(bytes) {
        Some("entry") => spell::read_entry(bytes).map(|entry| spell::entry(&entry)),
        Some("turn") => spell::read_turn(bytes).map(|turn| spell::turn(&turn).written),
        Some("cursor") => Err(Unread("a cursor's position".to_owned())),
        Some("heartbeat") => spell::read_beat(bytes).map(spell::beat),
        Some("card") => spell::door::read_card(bytes).map(|card| spell::door::card(&card)),
        Some("looked") => spell::door::read_looked(bytes).map(spell::door::looked),
        Some("carded") => spell::door::read_carded(bytes)
            .map(|(card, says)| spell::door::carded(&card, says.as_deref().unwrap_or_default())),
        _ => spell::read_fact(bytes).and_then(|fact| {
            let keys = super::values::keys();
            spell::fact(&fact, keys)
                .map(|fact| fact.written)
                .map_err(|spell::NotSpelled(kind)| Unread(kind.to_owned()))
        }),
    }
}

/// The line this build writes of what it reads of `line`, as [`written_again`] gives it.
pub(super) fn read_again(line: &str) -> Result<String, Unread> {
    written_again(line).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// Spelling 6's pinned bytes read under this build as what they were written from: each value
/// written again is the line of spelling 9 for it, a closed task read as never taken on and a pull
/// as of no time, since spelling 6 kept neither.
///
/// Scenario: every line of `spell/spelling-6.txt`, the round trip's values as the build that
/// spelled them wrote them, read by the reader of its kind and written again; beside the same lines of
/// `spell/spelling-7.txt`, where each closed task of the round trip was never taken on, and which
/// goes on with the gated acts and the plan's index no store of spelling 6 holds.
///
/// Expected behavior:
/// - each of the 39 lines but the cursor's position, which nothing reads now, reads, and written
///   again is what the line of spelling 7 in its place is written again as;
/// - with its number changed to 7, each line is that line of spelling 7 already, but each of the
///   four closed tasks', which lacks only its `"taken_on":null`;
/// - spelling 7's file holds those 39 lines and then 9 more.
#[test]
fn spelling_six_s_pinned_bytes_read_as_what_they_were_written_from() {
    let sixth: Vec<&str> = include_str!("spelling-6.txt").lines().collect();
    let seventh: Vec<&str> = include_str!("spelling-7.txt").lines().collect();

    let again: Vec<Result<String, Unread>> = sixth.iter().map(|line| read_again(line)).collect();
    let renumbered: Vec<String> = (sixth.iter())
        .map(|line| line.replacen("{\"spelling\":6,", "{\"spelling\":7,", 1))
        .collect();
    let closed = "{\"spelling\":7,\"task\":{\"Closed\":";
    let unkept: Vec<String> = (seventh[..39].iter())
        .map(|line| {
            if line.starts_with(closed) {
                line.replacen(",\"taken_on\":null,", ",", 1)
            } else {
                (*line).to_owned()
            }
        })
        .collect();

    assert_eq!(sixth.len(), 39);
    assert_eq!(again.iter().filter(|read| read.is_err()).count(), 1);
    assert_eq!(
        again,
        seventh[..39]
            .iter()
            .map(|line| read_again(line))
            .collect::<Vec<_>>()
    );
    assert_eq!(renumbered, unkept);
    assert_eq!(
        seventh[..39]
            .iter()
            .filter(|line| line.starts_with(closed))
            .count(),
        4
    );
    assert_eq!(seventh.len(), 48);
}
