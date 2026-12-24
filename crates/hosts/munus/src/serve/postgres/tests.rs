// SPDX-License-Identifier: Apache-2.0
//! How the operator's long calls connect to a store on Postgres, with no server: one bound on a
//! call's answer, the backup's and the restore's.

use std::path::PathBuf;

use cli::serve::Postgres;

use super::{backing, putting_back};

/// A backup's calls wait for their answers as long as a restore's: one bound, fifteen minutes,
/// past the thirty seconds a start's calls wait.
///
/// Scenario: the settings of a store on Postgres whose address for migrations is its own
/// address; how a backup connects to it, and how a restore does.
///
/// Expected behavior:
/// - each waits fifteen minutes for a call's answer, and the two connect alike in every other way
///   the settings give.
#[test]
fn a_backup_s_calls_wait_for_their_answers_as_long_as_a_restore_s() {
    let url = "postgresql://munus@127.0.0.1:5432/munus".to_owned();
    let postgres = Postgres {
        url: url.clone(),
        migrate_url: url,
        password: None,
        schema: "munus".to_owned(),
        pool: 4,
        timeout: 10,
        data: PathBuf::from("data"),
    };

    let backup = format!("{:?}", backing(&postgres).unwrap());
    let restore = format!("{:?}", putting_back(&postgres).unwrap());

    assert!(backup.contains("answered: 900s"), "{backup}");
    assert_eq!(backup, restore);
}
