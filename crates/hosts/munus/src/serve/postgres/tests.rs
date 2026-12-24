// SPDX-License-Identifier: Apache-2.0
//! How a start and the operator's calls connect to a store on Postgres, with no server: a start's
//! calls held to the store's thirty seconds, and the backup's and the restore's to one bound, the
//! command's own limit.

use std::path::PathBuf;

use cli::serve::Postgres;

use super::{backing, putting_back, serving};

/// Returns the settings of a store on Postgres whose address for migrations is its own address.
fn settings() -> Postgres {
    let url = "postgresql://munus@127.0.0.1:5432/munus".to_owned();
    Postgres {
        url: url.clone(),
        migrate_url: url,
        password: None,
        schema: "munus".to_owned(),
        pool: 4,
        timeout: 10,
        data: PathBuf::from("data"),
    }
}

/// A backup's calls wait for their answers as long as a restore's: one bound, the 300 seconds
/// either command may take.
///
/// Scenario: the settings of a store on Postgres; how a backup connects to it, and how a restore
/// does.
///
/// Expected behavior:
/// - each waits 300 seconds for a call's answer, and the two connect alike in every other way the
///   settings give.
#[test]
fn a_backup_s_calls_wait_for_their_answers_as_long_as_a_restore_s() {
    let postgres = settings();

    let backup = format!("{:?}", backing(&postgres).unwrap());
    let restore = format!("{:?}", putting_back(&postgres).unwrap());

    assert!(backup.contains("answered: 300s"), "{backup}");
    assert_eq!(backup, restore);
}

/// A start's calls wait for their answers the store's thirty seconds, not the operator's bound.
///
/// Scenario: the settings of a store on Postgres; how a start connects to it.
///
/// Expected behavior:
/// - it waits thirty seconds for a call's answer.
#[test]
fn a_start_s_calls_wait_for_their_answers_thirty_seconds() {
    let postgres = settings();

    let start = format!("{:?}", serving(&postgres).unwrap());

    assert!(start.contains("answered: 30s"), "{start}");
}
