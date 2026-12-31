// SPDX-License-Identifier: Apache-2.0
//! Spelling 7, read under this build: the bytes written before a turn kept when each of its pulls
//! was made, pinned beside the test as they were, read back as the values they were written from.

use munus_machine::spell::Unread;

use super::sixth::read_again;

/// Spelling 7's pinned bytes read under this build as what they were written from: each value written
/// again is what the line of spelling 8 for it is, a turn's pulls read as of no time, since
/// spelling 7 kept none.
///
/// Scenario: every line of `spell/spelling-7.txt`, the round trip's values as the build that spelled
/// them wrote them, read by the reader of its kind and written again; beside the same lines of
/// `spell/spelling-8.txt`, where the first of each turn's two pulls was made at 4 and the second keeps
/// no time; the three lines after them hold what is owed of wakes at an address, which spelling 7 never
/// kept there.
///
/// Expected behavior:
/// - each of the 48 lines but the cursor's position, which nothing reads now, reads, and written
///   again is what the line of spelling 8 in its place is written again as, but each of the four
///   turns' first pull has no time;
/// - with its number changed to 8, each line but the four turns' is that line of spelling 8 already.
#[test]
fn spelling_seven_s_pinned_bytes_read_as_what_they_were_written_from() {
    let seventh: Vec<&str> = include_str!("spelling-7.txt").lines().collect();
    let eighth: Vec<&str> = (include_str!("spelling-8.txt").lines())
        .take(seventh.len())
        .collect();

    let again: Vec<Result<String, Unread>> = seventh.iter().map(|line| read_again(line)).collect();
    let untimed: Vec<Result<String, Unread>> = (eighth.iter())
        .map(|line| read_again(line).map(|line| line.replacen("\"time\":4}", "\"time\":null}", 1)))
        .collect();
    let moved: Vec<&str> = (seventh.iter().zip(&eighth))
        .filter(|(was, is)| was.replacen("{\"spelling\":7,", "{\"spelling\":8,", 1) != **is)
        .map(|(_, is)| *is)
        .collect();

    assert_eq!(again.iter().filter(|read| read.is_err()).count(), 1);
    assert_eq!((seventh.len(), again), (48, untimed));
    assert_eq!(moved.len(), 4);
    assert!((moved.iter()).all(|line| line.starts_with("{\"spelling\":8,\"turn\":")));
}
