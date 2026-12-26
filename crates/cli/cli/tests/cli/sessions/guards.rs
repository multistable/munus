// SPDX-License-Identifier: Apache-2.0
//! The guards of a session's leaves: no leaf prints the token; a leaf never acts as another live
//! session; every command a reason's fix names is a leaf, or one promised; and a reason of a
//! session names no command but the one its fix may name.

use munus_cli::{Command, Ran, Tree};
use serde_json::{Map, Value, json};
use wire::{Outcome, Reason, Text};

use super::{Failed, KEY, Place, answered};
use crate::census::census;
use crate::planted::{planted, with};

/// The leaves promised, not yet made, which a fix may already name: each leaves this list as it lands,
/// and this test fails until it does.
const PROMISED: [&str; 0] = [];

/// Returns the paths of the commands that `text` names: each `munus <path>` in it, quoted or not,
/// whose path is a leaf of `leaves` or of [`PROMISED`], read word by word.
fn named(text: &str, leaves: &[String]) -> Vec<String> {
    let words: Vec<&str> = text
        .split(|letter: char| letter.is_whitespace() || letter == '`')
        .collect();
    words
        .windows(2)
        .filter_map(|pair| match pair {
            ["munus", path] => Some(path.trim_end_matches([',', '.', ';', ':']).to_owned()),
            _ => None,
        })
        .filter(|path| leaves.contains(path) || PROMISED.contains(&path.as_str()))
        .collect()
}

/// Returns the commands each quoted `munus <path>` of `text` names, by their path: its words up
/// to the first that is an argument or an option, as `config show` of `munus config show` and
/// `again` of `munus again <id>`.
fn quoted(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .filter_map(|quoted| quoted.strip_prefix("munus "))
        .map(|rest| {
            (rest.split(' '))
                .take_while(|word| word.starts_with(|letter: char| letter.is_ascii_lowercase()))
                .collect::<Vec<&str>>()
                .join(" ")
        })
        .collect()
}

/// A leaf answers `no_session` for a file that another live session's start wrote.
///
/// Scenario: a place whose session `ana` was written by a start that set no `MUNUS_SESSION`; then
/// the same session written by a start that set it to `s1`. `munus session` run where
/// `MUNUS_SESSION` is `s2`, then `s1`.
///
/// Expected behavior:
/// - against the first file, the run where it is `s2` answers `no_session` with the key `ana`;
/// - against the second, the run where it is `s2` answers the same, and the one where it is `s1`
///   shows the session.
#[test]
fn a_leaf_answers_no_session_for_a_file_of_another_live_session() -> Result<(), Failed> {
    let place = Place::new("live")?;
    let as_s = |set: &str| place.tree(&[("MUNUS_SESSION", Some(set))]);
    let unset = answered(&as_s("s2")?, &["session"])?;
    let mut session = place.session(KEY);
    session.session = Some("s1".to_owned());
    munus_cli::session::Sessions::at(&place.state())?.write(&session, &munus_cli::SystemRandom)?;

    let other = answered(&as_s("s2")?, &["session"])?;
    let own = answered(&as_s("s1")?, &["session"])?;

    for refused in [&unset, &other] {
        assert_eq!(
            (
                &refused["error"]["reason"],
                &refused["error"]["details"]["key"]
            ),
            (&"no_session".into(), &"ana".into())
        );
    }
    assert_eq!(own["result"]["session"]["seat"], "agent/ana");
    Ok(())
}

/// A leaf whose key is its worktree's name answers `no_session` for a file registered in another
/// worktree of that name.
///
/// Scenario: a place with a worktree `wt` (a directory holding `.git`), and `MUNUS_KEY` unset, so
/// that the key is `wt`; the session `wt` written by a start in another directory named `wt`, then
/// by one in this worktree; `munus session` run from a directory inside the worktree each time.
///
/// Expected behavior:
/// - against the first file, it answers `no_session` with the key `wt`;
/// - against the second, it shows the session.
#[test]
fn a_leaf_answers_no_session_for_a_file_of_another_worktree() -> Result<(), Failed> {
    let place = Place::new("worktree")?;
    let worktree = place.root().join("wt");
    std::fs::create_dir_all(worktree.join(".git"))?;
    std::fs::create_dir_all(worktree.join("inside"))?;
    let within = munus_cli::World::new(
        {
            let state = place.state();
            move |name| {
                (name == munus_cli::session::STATE_DIR).then(|| state.clone().into_os_string())
            }
        },
        Some(worktree.join("inside")),
        munus_cli::SystemRandom,
        munus_cli::SystemPlane::default(),
    );
    let tree = munus_cli::tree_in(within)?;
    let sessions = munus_cli::session::Sessions::at(&place.state())?;
    let mut session = place.session("wt");
    session.worktree = Some(place.root().join("elsewhere/wt"));
    sessions.write(&session, &munus_cli::SystemRandom)?;
    let elsewhere = answered(&tree, &["session"])?;
    session.worktree = Some(worktree);
    sessions.write(&session, &munus_cli::SystemRandom)?;

    let here = answered(&tree, &["session"])?;

    assert_eq!(
        (
            &elsewhere["error"]["reason"],
            &elsewhere["error"]["details"]["key"]
        ),
        (&"no_session".into(), &"wt".into())
    );
    assert_eq!(here["result"]["session"]["key"], "wt");
    Ok(())
}

/// A leaf answers `no_session` for a file its key's name leads to that records another key.
///
/// Scenario: in a place, the session at `Cy` written, then its file `%43y.json` renamed to
/// `cy.json`, the name of the key `cy`, as a collision of names would leave it; `munus session
/// --key cy` run.
///
/// Expected behavior:
/// - it answers `no_session` with the key `cy`.
#[test]
fn a_leaf_answers_no_session_for_a_file_that_records_another_key() -> Result<(), Failed> {
    let place = Place::new("recorded")?;
    let sessions = place.state().join("sessions");
    munus_cli::session::Sessions::at(&place.state())?
        .write(&place.session("Cy"), &munus_cli::SystemRandom)?;
    std::fs::rename(sessions.join("%43y.json"), sessions.join("cy.json"))?;

    let line = answered(&place.tree(&[])?, &["session", "--key", "cy"])?;

    assert_eq!(
        (&line["error"]["reason"], &line["error"]["details"]["key"]),
        (&"no_session".into(), &"cy".into())
    );
    Ok(())
}

/// Every command a reason's fix names is a leaf of the program's tree, `describe` of a reason that
/// the registry holds, or a leaf promised, which is not yet one.
///
/// Scenario: every quoted `munus <path>` of every fix of the registry, and the list of the leaves
/// promised, `again`.
///
/// Expected behavior:
/// - each command a fix quotes is a leaf of the tree, `describe` and a reason's name, or a promised
///   leaf;
/// - no promised leaf is a leaf yet: the change that adds one takes it off the list.
#[test]
fn each_command_a_fix_names_is_a_leaf_or_one_promised() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let leaves: Vec<String> = (tree.commands().iter())
        .map(|command| command.leaf().path.as_str().to_owned())
        .collect();

    let described = |path: &str| {
        (path.strip_prefix("describe "))
            .is_some_and(|name| Reason::ALL.iter().any(|reason| reason.name() == name))
    };

    let unknown: Vec<(Reason, String)> = (Reason::ALL.iter())
        .flat_map(|reason| {
            quoted(reason.fix())
                .into_iter()
                .map(move |path| (*reason, path))
        })
        .filter(|(_, path)| {
            !leaves.contains(path) && !described(path) && !PROMISED.contains(&path.as_str())
        })
        .collect();

    assert!(unknown.is_empty(), "{unknown:?}");
    assert!(
        PROMISED
            .iter()
            .all(|promised| !leaves.iter().any(|leaf| leaf == promised))
    );
    Ok(())
}

/// A reason a leaf gives about its session names no command in its fix but the one it may: `again`
/// for `unsure`, and none for `no_session`, `not_running` and `token_unreadable`.
///
/// Scenario: the fixes of the four, each read for every `munus <path>` it names, quoted or not,
/// whose path is a leaf of the tree or a promised one.
///
/// Expected behavior:
/// - `unsure`'s names `again` alone;
/// - each other's names none.
#[test]
fn a_session_reason_s_fix_names_no_command_but_the_one_it_may() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let leaves: Vec<String> = (tree.commands().iter())
        .map(|command| command.leaf().path.as_str().to_owned())
        .collect();
    let allowed: [(Reason, &[&str]); 4] = [
        (Reason::Unsure, &["again"]),
        (Reason::NoSession, &[]),
        (Reason::NotRunning, &[]),
        (Reason::TokenUnreadable, &[]),
    ];

    for (reason, may) in allowed {
        assert_eq!(
            named(reason.fix(), &leaves),
            may,
            "{reason:?}: {}",
            reason.fix()
        );
    }
    Ok(())
}

/// Succeeds as `fine` does, its result carrying the token of the world it runs in: a leaf made
/// wrong for the check `token`.
fn echoes(_: &Tree, args: Map<String, Value>) -> Ran {
    let token = Text::new(super::TOKEN)?;
    Ok((
        Outcome::Result {
            args,
            result: json!({ "tree": { "leaves": [] }, "token": token.as_str() }),
        },
        Vec::new(),
    ))
}

/// A leaf that prints the session's token fails the check `token`.
///
/// Scenario: the program's tree, in the census's world, with one more leaf, `echoes`, made right
/// but for its result, which carries the token kept in that world's data directory.
///
/// Expected behavior:
/// - the check `token` finds the leaf `echoes`, and no other leaf.
#[test]
fn token_fails_a_leaf_that_prints_the_session_s_token() -> Result<(), Failed> {
    let findings = census(&with(planted("echoes", echoes)?)?);

    let token: Vec<&str> = (findings.iter())
        .filter(|finding| finding.check == "token")
        .map(|finding| finding.leaf.as_str())
        .collect();
    assert!(!token.is_empty(), "{findings:#?}");
    assert!(token.iter().all(|leaf| *leaf == "echoes"), "{token:?}");
    Ok(())
}

/// A `serve` that prints its token anywhere but in the start it gives fails the check `token`.
///
/// Scenario: the program's leaves `describe` and `serve`, in the census's world, `serve` run by
/// `echoes`, whose result carries the token beside the place that `serve` declares for it.
///
/// Expected behavior:
/// - the check `token` finds `serve`, and no other leaf.
#[test]
fn token_fails_a_serve_that_prints_the_token_outside_its_start() -> Result<(), Failed> {
    let program = munus_cli::tree()?;
    let of = |path: &str| {
        program
            .command(path)
            .ok_or("the program's tree has the leaf")
    };
    let (describe, serve) = (of("describe")?, of("serve")?);
    let echoing = Command::new(serve.leaf().clone(), serve.resolver(), echoes);
    let tree = super::census_tree_of(vec![describe.clone(), echoing])?;

    let token: Vec<String> = (census(&tree).into_iter())
        .filter(|finding| finding.check == "token")
        .map(|finding| finding.leaf)
        .collect();
    assert_ne!(token, Vec::<String>::new());
    assert!(token.iter().all(|leaf| leaf == "serve"), "{token:?}");
    Ok(())
}
