// SPDX-License-Identifier: Apache-2.0
//! What a server gives a leaf's call, listed by the leaf: `foreign_host`, which a development
//! server gives a call that names another host than `127.0.0.1` or `localhost`, by every leaf that
//! calls a server, through the list it gets its server's reasons by; and `malformed`, which the
//! server gives a wait on `seat` with `--until asked`, by `wait`, and a mark that no item of the
//! seat's news carries, by `cursor`.

use munus_cli::session::Sessions;
use munus_cli::{SystemRandom, Tree};
use serde_json::{Value, json};
use wire::{Open, Reason};

use crate::sessions::{Failed, KEY, Place};

/// The leaves whose server's reasons are the acts' shared list, beside their own.
const SHARED: [&str; 16] = [
    "send", "apply", "answer", "report", "refuse", "release", "cancel", "take", "redrive", "again",
    "pull", "attend", "cursor", "card", "read", "wait",
];

/// Returns whether the leaf `path` of `tree` lists `reason` among its errors, and names it among
/// the reasons no line it runs provokes, as the census reads both.
fn lists(tree: &Tree, path: &str, reason: Reason) -> Result<(bool, bool), Failed> {
    let command = tree.command(path).ok_or(format!("the tree has `{path}`"))?;
    let listed = (command.leaf().errors.iter()).any(|error| error.reason() == &Open::Known(reason));
    Ok((listed, command.unprovoked_reasons().contains(&reason)))
}

/// Returns, of `path` of `tree`, whether it lists `reason` and names it unprovoked, for each.
fn listing(
    tree: &Tree,
    paths: &[&str],
    reason: Reason,
) -> Result<Vec<(String, bool, bool)>, Failed> {
    let mut seen = Vec::new();
    for path in paths {
        let (listed, unprovoked) = lists(tree, path, reason)?;
        seen.push(((*path).to_owned(), listed, unprovoked));
    }
    Ok(seen)
}

/// Returns `paths`, each listing a reason and naming it unprovoked.
fn listed_by(paths: &[&str]) -> Vec<(String, bool, bool)> {
    paths
        .iter()
        .map(|path| ((*path).to_owned(), true, true))
        .collect()
}

/// Every leaf that gets its server's reasons by the acts' shared list lists `foreign_host`.
///
/// Scenario: the program's tree; each act's leaf, `again`, `pull`, `attend`, `cursor`, `card`,
/// `read` and `wait`.
///
/// Expected behavior:
/// - each lists `foreign_host`, and names it among the reasons no line it runs provokes.
#[test]
fn every_leaf_of_the_shared_list_lists_foreign_host() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;

    let seen = listing(&tree, &SHARED, Reason::ForeignHost)?;

    assert_eq!(seen, listed_by(&SHARED));
    Ok(())
}

/// A start's leaves, which get their server's reasons by the take's list, list `foreign_host`.
///
/// Scenario: the program's tree; `register` and `front`.
///
/// Expected behavior:
/// - each lists `foreign_host`, and names it among the reasons no line it runs provokes.
#[test]
fn a_start_s_leaves_list_foreign_host() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;

    let seen = listing(&tree, &["register", "front"], Reason::ForeignHost)?;

    assert_eq!(seen, listed_by(&["register", "front"]));
    Ok(())
}

/// The owner's `rule`, which gets its server's reasons by a list of its own, lists `foreign_host`,
/// as `doctor` does.
///
/// Scenario: the program's tree; `rule` and `doctor`.
///
/// Expected behavior:
/// - each lists `foreign_host`, and names it among the reasons no line it runs provokes.
#[test]
fn the_owner_s_leaves_list_foreign_host() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;

    let seen = listing(&tree, &["rule", "doctor"], Reason::ForeignHost)?;

    assert_eq!(seen, listed_by(&["rule", "doctor"]));
    Ok(())
}

/// `wait` lists `malformed`, which a server gives a wait on `seat` with `--until asked`.
///
/// Scenario: the program's tree; `wait`.
///
/// Expected behavior:
/// - it lists `malformed`, and names it among the reasons no line it runs provokes.
#[test]
fn wait_lists_malformed() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;

    let seen = listing(&tree, &["wait"], Reason::Malformed)?;

    assert_eq!(seen, listed_by(&["wait"]));
    Ok(())
}

/// `cursor` lists `malformed`, which a server gives a mark that no item of the seat's news carries.
///
/// Scenario: the program's tree; `cursor`.
///
/// Expected behavior:
/// - it lists `malformed`, and names it among the reasons no line it runs provokes.
#[test]
fn cursor_lists_malformed() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;

    let seen = listing(&tree, &["cursor"], Reason::Malformed)?;

    assert_eq!(seen, listed_by(&["cursor"]));
    Ok(())
}

/// An act, a read and a wait at a development server reached by another name are each refused
/// `foreign_host`, relayed as the server gave it, by a leaf that lists it.
///
/// Scenario: the session `ana` in the space `renamed`, whose plane refuses an act, a read, a wait
/// and a call of readiness `foreign_host`, as a development server reached by another name than
/// `127.0.0.1` or `localhost` does, and lets a signal and a read of health pass; `munus send agent/bo --text status`, `munus read task task-1` and `munus
/// wait task-1 --seconds 0`.
///
/// Expected behavior:
/// - each is refused `foreign_host`, with that reason's fix, in exit class 2;
/// - each of `send`, `read` and `wait` lists `foreign_host`.
#[test]
fn an_act_a_read_and_a_wait_at_a_server_reached_by_another_name_are_foreign_host()
-> Result<(), Failed> {
    let place = Place::new("renamed")?;
    let mut session = place.session(KEY);
    session.space = "renamed".to_owned();
    Sessions::at(&place.state())?.write(&session, &SystemRandom)?;
    let tree = place.tree(&[])?;
    let lines: [&[&str]; 3] = [
        &["send", "agent/bo", "--text", "status"],
        &["read", "task", "task-1"],
        &["wait", "task-1", "--seconds", "0"],
    ];

    let mut seen = Vec::new();
    for line in lines {
        let words: Vec<String> = line.iter().map(|word| (*word).to_owned()).collect();
        let answered = munus_cli::answer(
            &tree,
            &words,
            &munus_cli::Settings::default(),
            &munus_cli::SystemClock,
        )?;
        let output: Value = serde_json::from_str(&answered.output().line()?)?;
        seen.push((
            output["error"]["reason"].clone(),
            output["fix"].clone(),
            answered.output().exit_class().number(),
        ));
    }
    let listed = listing(
        &munus_cli::tree()?,
        &["send", "read", "wait"],
        Reason::ForeignHost,
    )?;

    let refused = (
        json!("foreign_host"),
        json!(wire::Refusal::foreign_host().fix()),
        2,
    );
    assert_eq!(seen, [refused.clone(), refused.clone(), refused]);
    assert_eq!(listed, listed_by(&["send", "read", "wait"]));
    Ok(())
}
