// SPDX-License-Identifier: Apache-2.0
//! A read of a backup without its restore: an image of the store at another version is another
//! format, and every other image it does not take is unreadable.

use rusqlite::Connection;
use store::{Era, Error};

use super::super::{image, read_back};
use super::{at, memory, read, space, steps, with};

/// An image of the store at another version is another format, which a read of a backup says
/// with its version, and every other image it refuses as unreadable.
///
/// Scenario: a store in memory holds two steps and is backed up; the backup is read without its
/// restore as it is, with its schema's version one past the store's, one before it and 0, and as
/// another database at version 12 that lacks the store's tables. What varies is the bytes.
///
/// Expected behavior:
/// - the backup as it is reads at the head (1, 2);
/// - the image one past and one before answer `other_format` with that version;
/// - the image at version 0 and the other database answer `unreadable`;
/// - the store still reads at era 0 and the head (1, 2).
#[test]
fn an_image_at_another_version_is_another_format() {
    let store = memory("another version");
    steps(&store, 2);
    let (_, bytes) = image(&mut store.connection(), &mut |_| Ok(())).unwrap();
    let version = u32::try_from(crate::schema::version()).unwrap();
    let another = {
        let mut connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("CREATE TABLE other (x); PRAGMA user_version = 12;")
            .unwrap();
        connection.serialize("main").unwrap().to_vec()
    };
    let cases = [
        with(&bytes, 60, version + 1),
        with(&bytes, 60, version - 1),
        with(&bytes, 60, 0),
        another,
    ];

    let heads = read_back(&mut store.connection(), bytes).map(|read| read.heads);
    let answers: Vec<_> = cases
        .into_iter()
        .map(|case| read_back(&mut store.connection(), case).err())
        .collect();

    assert_eq!(heads, Ok(vec![(space(), at(1, 2))]));
    assert_eq!(
        answers,
        [
            Some(Error::OtherFormat(u64::from(version + 1))),
            Some(Error::OtherFormat(u64::from(version - 1))),
            Some(Error::Unreadable),
            Some(Error::Unreadable),
        ]
    );
    assert_eq!(read(&store), (Era(0), at(1, 2)));
}
