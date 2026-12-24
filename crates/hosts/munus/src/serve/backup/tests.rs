// SPDX-License-Identifier: Apache-2.0
//! What `munus backup` says of a store on Postgres that fails as it is read, with no server.

use cli::{Database, Error};

use super::unread;

/// A read of a store on Postgres that does not answer, cut by its bound or past its lock wait, is
/// refused as the database's, in the store's words.
///
/// Scenario: the store's answer that it is unavailable, as the store gives it for a read cut by its
/// bound on an answer and for one the server ended past its lock wait.
///
/// Expected behavior:
/// - `database_refused`, its cause that the store could not be copied, word for word.
#[test]
fn a_read_the_store_does_not_answer_is_refused_in_the_store_s_words() {
    let refused = unread(store::Error::Unavailable);

    assert_eq!(
        refused,
        Error::Database(Database::Refused(
            "the store could not be copied: the store or the anchor could not be reached, did not \
             answer, or was busy"
                .to_owned()
        ))
    );
}
