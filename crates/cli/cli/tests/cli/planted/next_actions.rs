// SPDX-License-Identifier: Apache-2.0
//! The check `next actions` against leaves planted in the program's tree, each refusing its name
//! and offering one kind of line the program does not take: a command the tree does not have,
//! none, the caller's word, a placeholder, a variable set first, and a line refused for usage; two
//! leaves to a test, so that each takes a share of the time. A plan's digest that a result gives
//! is the program's own word, and one it does not give is not; and one refused line that several
//! offer is found at each. And the check `next actions under another key` against a leaf that offers
//! a line which finds its session by the shell's key.

use munus_cli::{Ran, Tree};
use serde_json::{Map, Value, json};
use wire::{NextAction, Outcome, Refusal, Text};

use super::{Failed, changed, failed, fine, planted, with};
use crate::census::{Finding, census_of};
use munus_cli::Command;

/// Refuses its name and offers, for the line `munus astray qqq`, the next action that `astray` declares by its name's text.
fn offering(name: &str, args: Map<String, Value>, offered: Vec<NextAction>) -> Ran {
    let refusal = Refusal::unknown_name(&Text::new(name)?);
    Ok((
        Outcome::Refusal {
            args: Some(args),
            refusal,
        },
        offered,
    ))
}

/// Offers a command that the tree does not have.
fn astray(tree: &Tree, args: Map<String, Value>) -> Ran {
    let Some(name) = args.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return fine(tree, args);
    };
    offering(
        &name,
        args,
        vec![NextAction::new(
            Text::new("munus clam")?,
            Text::new("Run a command that is not there")?,
        )],
    )
}

/// Offers no next action.
fn mute(tree: &Tree, args: Map<String, Value>) -> Ran {
    let Some(name) = args.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return fine(tree, args);
    };
    offering(&name, args, Vec::new())
}

/// Offers a next action that carries the caller's own word.
fn echo(tree: &Tree, args: Map<String, Value>) -> Ran {
    let Some(name) = args.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return fine(tree, args);
    };
    let line = Text::new(&format!("munus describe --help {name}"))?;
    offering(
        &name,
        args,
        vec![NextAction::new(line, Text::new("Show the help")?)],
    )
}

/// Offers a template.
fn template_offered(tree: &Tree, args: Map<String, Value>) -> Ran {
    let Some(name) = args.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return fine(tree, args);
    };
    offering(
        &name,
        args,
        vec![NextAction::new(
            Text::new("munus describe <name>")?,
            Text::new("Describe a name")?,
        )],
    )
}

/// Offers a line that sets a variable first.
fn assigned(tree: &Tree, args: Map<String, Value>) -> Ran {
    let Some(name) = args.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return fine(tree, args);
    };
    offering(
        &name,
        args,
        vec![NextAction::new(
            Text::new("MUNUS_OUTPUT=json munus describe")?,
            Text::new("List the tree")?,
        )],
    )
}

/// Offers a line that the program refuses for usage.
fn misused(tree: &Tree, args: Map<String, Value>) -> Ran {
    let Some(name) = args.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return fine(tree, args);
    };
    offering(
        &name,
        args,
        vec![NextAction::new(
            Text::new("munus describe --bogus")?,
            Text::new("Describe")?,
        )],
    )
}

/// Returns the checks that find each leaf of `leaves`, each planted with its run, by its path.
fn found_by(leaves: &[(&str, munus_cli::Run)]) -> Result<Vec<Vec<&'static str>>, Failed> {
    leaves
        .iter()
        .map(|(path, run)| Ok(failed(&with(planted(path, *run)?)?, path)))
        .collect()
}

/// The check `next actions` fails a leaf that offers a command the tree does not have, and one
/// that offers none.
///
/// Scenario: two leaves, each planted made right in the program's tree but for its run, which
/// refuses its name and offers one kind of next action: `astray` a command the tree does not
/// have, and `mute` none.
///
/// Expected behavior:
/// - each leaf is found by `next actions` alone.
#[test]
fn next_actions_fail_a_line_of_no_command_and_no_line_at_all() -> Result<(), Failed> {
    let found = found_by(&[("astray", astray as munus_cli::Run), ("mute", mute)])?;

    assert_eq!(found, [["next actions"]; 2]);
    Ok(())
}

/// The check `next actions` fails a leaf that offers a line carrying the caller's word, and one
/// that offers a line with a placeholder.
///
/// Scenario: two leaves, each planted made right in the program's tree but for its run, which
/// refuses its name and offers one kind of next action: `echo` a line that carries the caller's
/// word, and `offers-template` a line with a placeholder.
///
/// Expected behavior:
/// - each leaf is found by `next actions` alone.
#[test]
fn next_actions_fail_a_line_that_echoes_the_caller_or_holds_a_placeholder() -> Result<(), Failed> {
    let found = found_by(&[
        ("echo", echo as munus_cli::Run),
        ("offers-template", template_offered),
    ])?;

    assert_eq!(found, [["next actions"]; 2]);
    Ok(())
}

/// The check `next actions` fails a leaf that offers a line setting a variable first, and one
/// that offers a line refused for usage.
///
/// Scenario: two leaves, each planted made right in the program's tree but for its run, which
/// refuses its name and offers one kind of next action: `assigned` a line that sets a variable
/// first, and `misused` a line refused for usage.
///
/// Expected behavior:
/// - each leaf is found by `next actions` alone.
#[test]
fn next_actions_fail_a_line_that_sets_a_variable_or_is_refused_for_usage() -> Result<(), Failed> {
    let found = found_by(&[
        ("assigned", assigned as munus_cli::Run),
        ("misused", misused),
    ])?;

    assert_eq!(found, [["next actions"]; 2]);
    Ok(())
}

/// Answers as [`fine`] does, and offers for every line one made of the tree's own words, a key of
/// `describe` with no name, which the program refuses for usage.
fn misled(tree: &Tree, args: Map<String, Value>) -> Ran {
    let (outcome, _) = fine(tree, args)?;
    let keyed = NextAction::new(
        Text::new("munus describe word")?,
        Text::new("Describe a word")?,
    );
    Ok((outcome, vec![keyed]))
}

/// The check `next actions` finds each line that offers one refused for usage, though the refused
/// line is a line of `describe` that several offer, which it runs back once.
///
/// Scenario: the leaf `misled`, planted made right in the program's tree but for its run, which
/// offers `munus describe word`, words of the tree alone, for its example and for its name.
///
/// Expected behavior:
/// - what the census finds of it, asserted whole, is one finding of `next actions` for the line
///   `munus misled` and one for `munus misled qqq`, each saying that the line it offers is itself
///   refused.
#[test]
fn next_actions_find_each_line_that_offers_the_same_refused_line() -> Result<(), Failed> {
    let tree = with(planted("misled", misled)?)?;

    let found = census_of(&tree, |leaf| leaf == "misled");

    let offering = |line: &str| Finding {
        check: "next actions",
        leaf: "misled".to_owned(),
        what: format!(
            "`{line}` offers `munus describe word`, which is itself refused for usage, as an unknown name or as nothing to send again"
        ),
    };
    assert_eq!(
        found,
        [offering("munus misled"), offering("munus misled qqq")]
    );
    Ok(())
}

/// The digest a planted result gives, in the form of a plan's.
const GIVEN: &str = "sha256:2fac2621b2b53b91aa085a832d97cb900e51bc3830120d7cce2e05c1a5ab5191";

/// Succeeds for a line with no name with a result whose one object gives `gives` as its digest,
/// as a plan's result does, and offers a line that names `named`; refuses a name as [`fine`]
/// does.
fn digested(tree: &Tree, args: Map<String, Value>, gives: &str, named: &str) -> Ran {
    if args.contains_key("name") {
        return fine(tree, args);
    }
    let result = json!({ "plan": { "digest": gives } });
    let line = Text::new(&format!("munus describe --help {named}"))?;
    let offered = NextAction::new(line, Text::new("Show the help")?);
    Ok((Outcome::Result { args, result }, vec![offered]))
}

/// Offers a line that names the digest its result gives.
fn given(tree: &Tree, args: Map<String, Value>) -> Ran {
    digested(tree, args, GIVEN, GIVEN)
}

/// Offers a line that names a digest its result does not give.
fn ungiven(tree: &Tree, args: Map<String, Value>) -> Ran {
    digested(
        tree,
        args,
        GIVEN,
        "sha256:0f1e0f1e0f1e0f1e0f1e0f1e0f1e0f1e0f1e0f1e0f1e0f1e0f1e0f1e0f1e0f1e",
    )
}

/// Offers a line that names the word its result gives as a digest, which is spelt as none.
fn misspelt(tree: &Tree, args: Map<String, Value>) -> Ran {
    digested(tree, args, "kept", "kept")
}

/// The check `next actions` takes a line that names the digest its result gives as the program's
/// own word, and fails one that names a digest its result does not give, or a word its result
/// gives as a digest that is spelt as none, as it fails the caller's word.
///
/// Scenario: three leaves, each planted made right in the program's tree but for its run and its
/// result's schema, an object; each succeeds with a result whose one object gives a `digest`, as
/// a plan's does, and offers `munus describe --help <word>`: `given` the digest its result gives,
/// `ungiven` another digest, and `misspelt` the word `kept` its result gives as its digest.
///
/// Expected behavior:
/// - `given` is found by no check;
/// - `ungiven` and `misspelt` are each found by `next actions` alone.
#[test]
fn next_actions_take_a_digest_the_result_gives_and_fail_one_it_does_not() -> Result<(), Failed> {
    let object = |leaf: &mut wire::Leaf| {
        leaf.result = serde_json::from_value(json!({ "type": "object" })).unwrap_or_default();
    };
    let found = [
        failed(&changed("given", given, object)?, "given"),
        failed(&changed("ungiven", ungiven, object)?, "ungiven"),
        failed(&changed("misspelt", misspelt, object)?, "misspelt"),
    ];

    assert_eq!(
        found,
        [Vec::new(), vec!["next actions"], vec!["next actions"]]
    );
    Ok(())
}

/// Succeeds for a line with no name, offering `munus session`, which finds the session at the
/// shell's key and not at one the line named; and refuses a name as [`fine`] does.
fn unkeyed(tree: &Tree, args: Map<String, Value>) -> Ran {
    if args.contains_key("name") {
        return fine(tree, args);
    }
    let (outcome, _) = fine(tree, args)?;
    let shown = NextAction::new(Text::new("munus session")?, Text::new("Show the session")?);
    Ok((outcome, vec![shown]))
}

/// The check `next actions under another key` fails a leaf whose next action, run as printed in
/// a shell whose key keeps no session, is refused `no_session`, as a bare `munus session` after a
/// start at another key was.
///
/// Scenario: the leaf `unkeyed`, planted made right in the program's tree, beside `describe`,
/// `serve` and `session`, but for its run, which succeeds for its example and offers `munus
/// session`; in the census's world, whose `MUNUS_KEY` keeps a session, that line shows it.
///
/// Expected behavior:
/// - the leaf is found by `next actions under another key` alone.
#[test]
fn next_actions_under_another_key_fail_a_line_that_leans_on_the_shell_s_key() -> Result<(), Failed>
{
    let program = munus_cli::tree()?;
    let mut commands: Vec<Command> = (program.commands().iter())
        .filter(|kept| matches!(kept.leaf().path.as_str(), "describe" | "serve" | "session"))
        .cloned()
        .collect();
    commands.push(planted("unkeyed", unkeyed)?);
    let tree = crate::sessions::census_tree_of(commands)?;

    assert_eq!(failed(&tree, "unkeyed"), ["next actions under another key"]);
    Ok(())
}
