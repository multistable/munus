// SPDX-License-Identifier: Apache-2.0
//! Spelling 8, read under this build: the bytes written before what was reported as shown was kept
//! for a seat and for a task, pinned beside the test as they were, read back as the values they
//! were written from; and the position a registration's cursor had, read by nothing.

use munus_machine::spell::{self, Unread};

use super::sixth::read_again;

/// Spelling 8's pinned bytes read under this build as what they were written from, but the position
/// of a cursor, which is read as neither thing spelling 9 keeps of what was shown.
///
/// Scenario: every line of `spell/spelling-8.txt`, the round trip's values as the build that
/// spelled them wrote them, read by the reader of its kind and written again; beside the same lines
/// of `spell/spelling-9.txt`, whose last line, one more, is the custody a task was shown under; and
/// the line of the cursor's position 3, read as the position shown at a seat and as such a custody
/// (§4.6).
///
/// Expected behavior:
/// - each of the 51 lines but the cursor's reads, and written again is the line of spelling 9 in
///   its place, which is that line with its number changed;
/// - where the cursor's line stood, spelling 9 has the position shown at a seat;
/// - the cursor's line reads as neither.
#[test]
fn spelling_eight_s_pinned_bytes_read_but_for_the_position_of_a_cursor() {
    let eighth: Vec<&str> = include_str!("spelling-8.txt").lines().collect();
    let ninth: Vec<&str> = include_str!("spelling-9.txt").lines().collect();
    let was = "{\"spelling\":8,\"cursor\":3}";

    let again: Vec<Result<String, Unread>> = eighth.iter().map(|line| read_again(line)).collect();
    let as_a_place = spell::shown::read_place(was.as_bytes());
    let as_a_custody = spell::shown::read_custody(was.as_bytes());

    let mut read = 0;
    for ((line, again), now) in eighth.iter().zip(again).zip(&ninth) {
        if *line == was {
            assert_eq!(*now, "{\"spelling\":9,\"place\":[1,3]}");
            continue;
        }
        let renumbered = line.replacen("{\"spelling\":8,", "{\"spelling\":9,", 1);
        assert_eq!((again.as_deref(), renumbered.as_str()), (Ok(*now), *now));
        read += 1;
    }
    assert_eq!((eighth.len(), read, ninth.len()), (51, 50, 52));
    assert_eq!(
        as_a_place,
        Err(Unread("bytes that hold no place".to_owned()))
    );
    assert_eq!(
        as_a_custody,
        Err(Unread("bytes that hold no shown".to_owned()))
    );
}
