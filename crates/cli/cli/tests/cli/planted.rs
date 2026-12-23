// SPDX-License-Identifier: Apache-2.0
//! The census on the program's tree, which it passes, and on a tree with a
//! leaf, or a run, made wrong for each check, which that check fails; and the
//! two shared reasons that no line provokes, a fault of the program and the
//! time limit, held once, here.

use munus_cli::{Command, Ran, Tree};
use serde_json::{Map, Value, json};
use wire::{Effect, Leaf, LeafError, NextAction, Open, Outcome, Path, Reason, Refusal, Text};

use crate::census::{CHECKS, Given, census, census_of, run};

mod next_actions;

/// What a test or a helper of it gives back when a step fails.
pub type Failed = Box<dyn std::error::Error>;

/// Returns an empty tree, which meets the schema of `describe`'s result.
fn empty() -> Value {
    json!({ "tree": { "leaves": [] } })
}

/// Succeeds with an empty tree for a line with no name, and refuses `unknown_name` for one with a name, offering the listing.
pub fn fine(_: &Tree, args: Map<String, Value>) -> Ran {
    let Some(name) = args.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return Ok((
            Outcome::Result {
                args,
                result: empty(),
            },
            Vec::new(),
        ));
    };
    let refusal = Refusal::unknown_name(&Text::new(&name)?);
    let listing = NextAction::new(
        Text::new("munus describe")?,
        Text::new("List every command of the tree")?,
    );
    Ok((
        Outcome::Refusal {
            args: Some(args),
            refusal,
        },
        vec![listing],
    ))
}

/// Returns a leaf at `path` that passes every check, as `run` runs it: it
/// takes `describe`'s words; lists `unknown_name`, `unknown_option`,
/// `invalid_usage` and the shared reasons; and states a line of its own for
/// each of the three: `munus <path> qqq`, `munus <path> --undeclared` and
/// `munus <path> word`, a key with no name.
pub fn planted(path: &str, run: munus_cli::Run) -> Result<Command, Failed> {
    let tree = munus_cli::tree()?;
    let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    let mut leaf = describe.leaf().clone();
    leaf.path = Path::new(path)?;
    leaf.template = Text::new(&format!("munus {path} [<name>]"))?;
    leaf.examples = vec![Text::new(&format!("munus {path}"))?];
    let stated = [
        (Reason::UnknownName, "qqq"),
        (Reason::UnknownOption, "--undeclared"),
        (Reason::InvalidUsage, "word"),
    ];
    leaf.errors = stated
        .iter()
        .map(|(reason, _)| *reason)
        .chain(munus_cli::SHARED_REASONS)
        .map(LeafError::from)
        .collect();
    let mut command = Command::new(leaf, describe.resolver(), run);
    for (reason, word) in stated {
        command = command.refusing(reason, Text::new(&format!("munus {path} {word}"))?);
    }
    Ok(command)
}

/// Returns the program's leaves that keep nothing, `describe` and `serve`, with `command`, in the
/// census's world: a planted leaf's checks read it and the leaves it may name, and the census of
/// every leaf of the program is `the_program_s_tree_passes_every_check`'s.
pub fn with(command: Command) -> Result<Tree, Failed> {
    let program = munus_cli::tree()?;
    let mut commands: Vec<Command> = (program.commands().iter())
        .filter(|kept| matches!(kept.leaf().path.as_str(), "describe" | "serve"))
        .cloned()
        .collect();
    commands.push(command);
    crate::sessions::census_tree_of(commands)
}

/// Returns the program's tree with the leaf at `path`, changed by `change`.
fn changed(
    path: &str,
    run: munus_cli::Run,
    change: impl FnOnce(&mut Leaf),
) -> Result<Tree, Failed> {
    let command = planted(path, run)?;
    let mut leaf = command.leaf().clone();
    change(&mut leaf);
    let mut again = Command::new(leaf, command.resolver(), command.runner());
    for (reason, line) in command.refusing_lines() {
        again = again.refusing(*reason, line.clone());
    }
    with(again)
}

/// Returns the checks that find the leaf at `path` of `tree`, each once, in the census's order:
/// the census of that leaf alone, which finds of it what the whole census finds.
fn failed(tree: &Tree, path: &str) -> Vec<&'static str> {
    let mut checks: Vec<&str> = census_of(tree, |leaf| leaf == path)
        .into_iter()
        .map(|finding| finding.check)
        .collect();
    checks.dedup();
    checks
}

/// The parts the census of the program's tree runs in, each a test of its own, so that each takes
/// a share of the time.
const PARTS: usize = 9;

/// Whether the leaf at `path` is in the census's part `part` of `tree`: its place in the tree's
/// order is `part` past a multiple of [`PARTS`].
fn in_part(tree: &Tree, path: &str, part: usize) -> bool {
    (tree.commands().iter())
        .position(|command| command.leaf().path.as_str() == path)
        .is_some_and(|place| place % PARTS == part)
}

/// Returns what the census finds of the program's tree's part `part`, in a world of the test's
/// own whose plane answers a take with no server, run through the outermost writer, `cli::run`.
fn census_part(part: usize) -> Result<Vec<crate::census::Finding>, Failed> {
    let tree = crate::sessions::census_tree()?;
    Ok(census_of(&tree, |path| in_part(&tree, path, part)))
}

/// The census's parts take each leaf of the program's tree once, and the census has fifteen
/// checks: so that the parts, each finding nothing, are the whole census finding nothing.
///
/// Scenario: the program's tree, each of its leaves read against each of the [`PARTS`] parts.
///
/// Expected behavior:
/// - each leaf is in one part, and no other;
/// - each part holds a leaf;
/// - the census has fifteen checks.
#[test]
fn the_census_s_parts_take_each_leaf_of_the_program_once() -> Result<(), Failed> {
    let tree = crate::sessions::census_tree()?;
    let paths: Vec<&str> = (tree.commands().iter())
        .map(|command| command.leaf().path.as_str())
        .collect();

    for path in &paths {
        let parts = (0..PARTS)
            .filter(|part| in_part(&tree, path, *part))
            .count();
        assert_eq!(parts, 1, "{path}");
    }
    for part in 0..PARTS {
        assert!(
            paths.iter().any(|path| in_part(&tree, path, part)),
            "{part}"
        );
    }
    assert_eq!(CHECKS.len(), 15);
    Ok(())
}

/// The first part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its first part, every
/// [`PARTS`]th leaf from the first, in a world of the test's own whose plane answers a take with
/// no server, run through the outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them, `register` and `session` running in a world of the
///   test's own with no server.
#[test]
fn the_program_s_tree_passes_every_check_in_its_first_part() -> Result<(), Failed> {
    let findings = census_part(0)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The second part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its second part, every
/// [`PARTS`]th leaf from the second, in a world of the test's own whose plane answers a take with
/// no server, run through the outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them, `register` and `session` running in a world of the
///   test's own with no server.
#[test]
fn the_program_s_tree_passes_every_check_in_its_second_part() -> Result<(), Failed> {
    let findings = census_part(1)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The third part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its third part, every
/// [`PARTS`]th leaf from the third, in a world of the test's own whose plane answers a take with
/// no server, run through the outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them, `register` and `session` running in a world of the
///   test's own with no server.
#[test]
fn the_program_s_tree_passes_every_check_in_its_third_part() -> Result<(), Failed> {
    let findings = census_part(2)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The fourth part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its fourth part, every
/// [`PARTS`]th leaf from the fourth, in a world of the test's own whose plane answers a take with
/// no server, run through the outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them, `register` and `session` running in a world of the
///   test's own with no server.
#[test]
fn the_program_s_tree_passes_every_check_in_its_fourth_part() -> Result<(), Failed> {
    let findings = census_part(3)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The fifth part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its fifth part, every
/// [`PARTS`]th leaf from the fifth, in a world of the test's own whose plane answers a take with
/// no server, run through the outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them, `register` and `session` running in a world of the
///   test's own with no server.
#[test]
fn the_program_s_tree_passes_every_check_in_its_fifth_part() -> Result<(), Failed> {
    let findings = census_part(4)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The sixth part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its sixth part, every
/// [`PARTS`]th leaf from the sixth, in a world of the test's own whose plane answers a take with
/// no server, run through the outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them, `register` and `session` running in a world of the
///   test's own with no server.
#[test]
fn the_program_s_tree_passes_every_check_in_its_sixth_part() -> Result<(), Failed> {
    let findings = census_part(5)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The seventh part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its seventh part, every
/// [`PARTS`]th leaf from the seventh, in a world of the test's own whose plane answers a take with
/// no server, run through the outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
#[test]
fn the_program_s_tree_passes_every_check_in_its_seventh_part() -> Result<(), Failed> {
    let findings = census_part(6)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The eighth part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its eighth part, every
/// [`PARTS`]th leaf from the eighth, in a world of the test's own whose plane answers a take with
/// no server, run through the outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
#[test]
fn the_program_s_tree_passes_every_check_in_its_eighth_part() -> Result<(), Failed> {
    let findings = census_part(7)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The ninth part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its ninth part, every
/// [`PARTS`]th leaf from the ninth, in a world of the test's own whose plane answers a take with
/// no server, run through the outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
#[test]
fn the_program_s_tree_passes_every_check_in_its_ninth_part() -> Result<(), Failed> {
    let findings = census_part(8)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// A planted leaf made right passes every check of the census.
///
/// Scenario: the program's tree with one more leaf, `fine`, made right: it takes `describe`'s
/// words, lists `unknown_name`, `unknown_option`, `invalid_usage` and the shared reasons,
/// states a line of its own for each of the three, and runs to an empty tree for no name and
/// to `unknown_name`, with the listing, for a name.
///
/// Expected behavior:
/// - the census finds nothing.
#[test]
fn a_planted_leaf_made_right_passes_every_check() -> Result<(), Failed> {
    let findings = census(&with(planted("fine", fine)?)?);
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// Nests its result past what a reader reads.
#[expect(
    clippy::unnecessary_wraps,
    reason = "its signature is `munus_cli::Run`'s, which a leaf that can fail needs"
)]
fn deep(_: &Tree, args: Map<String, Value>) -> Ran {
    let mut result = empty();
    for _ in 0..200 {
        result = json!([result]);
    }
    Ok((Outcome::Result { args, result }, Vec::new()))
}

/// The check `one line` fails a leaf that meets a fault.
///
/// Scenario: the program's tree with one more leaf, `deep`, made right but for its run, whose
/// result nests an empty tree in 200 lists, deeper than the 127 that a line may nest, so
/// that its output cannot be made.
///
/// Expected behavior:
/// - `one line` is among the checks that find `deep`.
#[test]
fn one_line_fails_a_leaf_that_meets_a_fault() -> Result<(), Failed> {
    assert!(failed(&with(planted("deep", deep)?)?, "deep").contains(&"one line"));
    Ok(())
}

/// The check `help` fails a tree whose help is not the leaf's declaration.
///
/// Scenario: a tree that holds the planted leaf `fine`, made right, and no other leaf, so
/// not `describe`, which gives a leaf's help.
///
/// Expected behavior:
/// - `help` is among the checks that find `fine`.
#[test]
fn help_fails_a_tree_whose_help_is_not_the_leaf_s_declaration() -> Result<(), Failed> {
    let alone = Tree::new(vec![planted("fine", fine)?]);
    assert!(failed(&alone, "fine").contains(&"help"));
    Ok(())
}

/// The check `exit classes` fails a run whose status is not its line's exit class.
///
/// Scenario: the program's tree, and the line `describe refsued` run by the census as an
/// example, which refuses; the check `exit classes` given that run alone, as it came and
/// again with its status changed to 0.
///
/// Expected behavior:
/// - as it came, the check finds nothing;
/// - with the status 0, the check finds one thing.
#[test]
fn exit_classes_fail_a_run_whose_status_is_not_its_line_s_class() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let mut refused = run(
        &tree,
        "describe",
        vec!["describe".to_owned(), "refsued".to_owned()],
        Given::Example,
    );
    assert_eq!(
        crate::census::checks_of("exit classes")(&tree, std::slice::from_ref(&refused)),
        Vec::new()
    );
    refused.status = 0;
    let findings = crate::census::checks_of("exit classes")(&tree, std::slice::from_ref(&refused));
    assert_eq!(findings.len(), 1, "{findings:#?}");
    Ok(())
}

/// The check `effect` fails a destructive leaf with no plan form applied by its digest, even one
/// that takes `--yes`, passes one with that form, and fails an effect this version does not know.
///
/// Scenario: four leaves, each planted made right in the program's tree but for its effect:
/// `drop`, declared destructive, whose template takes `--yes` and neither `--plan` nor
/// `--apply`; `shown`, declared destructive, whose template takes `--plan` alone; `wipe`, declared destructive, whose template takes `--plan` and `--apply` with a
/// digest, each a property of its parameters; and `odd`, whose declared effect is `explode`.
///
/// Expected behavior:
/// - `drop` and `shown` are each found by `effect` alone;
/// - `wipe` is found by no check;
/// - `odd` is found by `effect` alone.
#[test]
fn effect_fails_a_destructive_leaf_without_a_plan_form_and_an_effect_unknown()
-> Result<(), Failed> {
    let confirmed = Text::new("munus drop [<name>] [--yes]")?;
    let destructive = changed("drop", fine, |leaf| {
        leaf.effect = Open::Known(Effect::Destructive);
        leaf.template = confirmed;
        declare(leaf, "yes", json!({ "type": "boolean" }));
    })?;
    assert_eq!(failed(&destructive, "drop"), ["effect"]);
    let shown_only = Text::new("munus shown [<name>] [--plan]")?;
    let shown = changed("shown", fine, |leaf| {
        leaf.effect = Open::Known(Effect::Destructive);
        leaf.template = shown_only;
        declare(leaf, "plan", json!({ "type": "boolean" }));
    })?;
    assert_eq!(failed(&shown, "shown"), ["effect"]);
    let planned = Text::new("munus wipe [<name>] [--plan] [--apply <apply>]")?;
    let wipe = changed("wipe", fine, |leaf| {
        leaf.effect = Open::Known(Effect::Destructive);
        leaf.template = planned;
        declare(leaf, "plan", json!({ "type": "boolean" }));
        declare(leaf, "apply", json!({ "type": "string", "minLength": 1 }));
    })?;
    assert_eq!(failed(&wipe, "wipe"), Vec::<&str>::new());
    let mut declared = serde_json::to_value(planted("odd", fine)?.leaf())?;
    if let Some(effect) = declared.get_mut("effect") {
        *effect = json!("explode");
    }
    let odd: Leaf = serde_json::from_value(declared)?;
    assert_eq!(
        failed(&changed("odd", fine, |leaf| *leaf = odd)?, "odd"),
        ["effect"]
    );
    Ok(())
}

/// Adds `name` to the properties of `leaf`'s parameters, with the schema `schema`.
fn declare(leaf: &mut Leaf, name: &str, schema: Value) {
    if let Some(Value::Object(properties)) = leaf.parameters.get_mut("properties") {
        properties.insert(name.to_owned(), schema);
    }
}

/// The check `examples` fails a leaf with no example, or with one of another leaf.
///
/// Scenario: two leaves, each planted made right in the program's tree but for its examples:
/// `bare`, with none; and `elsewhere`, whose one example is `munus describe grant`, a line of
/// another leaf.
///
/// Expected behavior:
/// - `bare` is found by `examples` alone;
/// - `elsewhere` is found by `examples` alone.
#[test]
fn examples_fail_a_leaf_with_none_or_one_of_another_leaf() -> Result<(), Failed> {
    let bare = changed("bare", fine, |leaf| leaf.examples.clear())?;
    assert_eq!(failed(&bare, "bare"), ["examples"]);
    let another = Text::new("munus describe grant")?;
    let elsewhere = changed("elsewhere", fine, |leaf| leaf.examples = vec![another])?;
    assert_eq!(failed(&elsewhere, "elsewhere"), ["examples"]);
    Ok(())
}

/// The check `time limit` fails a run past the limit that gives no retry.
///
/// Scenario: the program's tree and its line `describe`, run by the census past its limit,
/// and run again within its limit and then marked as run past it, so that it gives no
/// `timed_out` and no retry; the check `time limit` given each run alone.
///
/// Expected behavior:
/// - the run past its limit is found by nothing;
/// - the run marked past its limit is found once.
#[test]
fn time_limit_fails_a_run_past_the_limit_that_gives_no_retry() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let words = vec!["describe".to_owned()];
    let past = run(&tree, "describe", words.clone(), Given::Past);
    let check = crate::census::checks_of("time limit");
    assert_eq!(check(&tree, std::slice::from_ref(&past)), Vec::new());
    let mut answered = run(&tree, "describe", words, Given::Example);
    answered.given = Given::Past;
    assert_eq!(check(&tree, std::slice::from_ref(&answered)).len(), 1);
    Ok(())
}

/// Refuses as if the line had never been resolved.
fn forgetful(_: &Tree, _: Map<String, Value>) -> Ran {
    let refusal = Refusal::unknown_name(&Text::new("x")?);
    Ok((
        Outcome::Refusal {
            args: None,
            refusal,
        },
        vec![NextAction::new(
            Text::new("munus describe")?,
            Text::new("List the tree")?,
        )],
    ))
}

/// The check `args` fails a leaf whose output drops the arguments that its line resolved.
///
/// Scenario: the program's tree with one more leaf, `forgetful`, made right but for its run,
/// which refuses `unknown_name` with no `args`, as if its line had never been resolved.
///
/// Expected behavior:
/// - `args` is among the checks that find `forgetful`.
#[test]
fn args_fail_a_leaf_whose_output_drops_the_arguments_it_resolved() -> Result<(), Failed> {
    assert!(failed(&with(planted("forgetful", forgetful)?)?, "forgetful").contains(&"args"));
    Ok(())
}

/// The check `template` fails a leaf whose template names what no parameter declares, or
/// another path.
///
/// Scenario: three leaves, each planted made right in the program's tree but for its
/// template: `who`, written `munus who <who>`, a positional argument that no parameter
/// declares; `other`, written `munus elsewhere`, another path; and `loud`, written
/// `munus loud [--loud] [<name>]`, an option that no parameter declares.
///
/// Expected behavior:
/// - `who` is found by `template` alone;
/// - `other` is found by `template` alone;
/// - `loud` is found by `template` alone.
#[test]
fn template_fails_a_leaf_that_names_no_parameter_or_another_path() -> Result<(), Failed> {
    let unnamed = Text::new("munus who <who>")?;
    assert_eq!(
        failed(
            &changed("who", fine, |leaf| leaf.template = unnamed)?,
            "who"
        ),
        ["template"]
    );
    let elsewhere = Text::new("munus elsewhere")?;
    assert_eq!(
        failed(
            &changed("other", fine, |leaf| leaf.template = elsewhere)?,
            "other"
        ),
        ["template"]
    );
    let loud = Text::new("munus loud [--loud] [<name>]")?;
    assert_eq!(
        failed(&changed("loud", fine, |leaf| leaf.template = loud)?, "loud"),
        ["template"]
    );
    Ok(())
}

/// Succeeds with a result that no description is, a description being an
/// object of one key; refuses a name as the others do.
fn shapeless(tree: &Tree, args: Map<String, Value>) -> Ran {
    if args.contains_key("name") {
        return fine(tree, args);
    }
    Ok((
        Outcome::Result {
            args,
            result: json!({ "leaf": 1, "tree": 2 }),
        },
        Vec::new(),
    ))
}

/// The check `schemas` fails a leaf whose result does not meet its schema, or whose schema is
/// none.
///
/// Scenario: two leaves planted in the program's tree: `shapeless`, made right but for its
/// run, which succeeds with an object of two keys, which no description is; and
/// `unschemed`, made right but for its result's schema, whose `type` is 7, which is no JSON
/// Schema.
///
/// Expected behavior:
/// - `shapeless` is found by `schemas` alone;
/// - `schemas` is among the checks that find `unschemed`.
#[test]
fn schemas_fail_a_leaf_whose_result_does_not_meet_its_schema_or_has_none() -> Result<(), Failed> {
    assert_eq!(
        failed(&with(planted("shapeless", shapeless)?)?, "shapeless"),
        ["schemas"]
    );
    let unschemed = changed("unschemed", fine, |leaf| {
        leaf.result.insert("type".to_owned(), json!(7));
    })?;
    assert!(failed(&unschemed, "unschemed").contains(&"schemas"));
    Ok(())
}

/// Refuses its name with sixty next actions, each a command of the tree.
fn verbose(tree: &Tree, args: Map<String, Value>) -> Ran {
    if !args.contains_key("name") {
        return fine(tree, args);
    }
    let refusal = Refusal::unknown_name(&Text::new("qqq")?);
    let next = NextAction::new(
        Text::new("munus describe describe")?,
        Text::new("Describe the leaf that describes")?,
    );
    Ok((
        Outcome::Refusal {
            args: Some(args),
            refusal,
        },
        vec![next; 60],
    ))
}

/// The check `size` fails a leaf past a tool's surface, and a refusal past its bound.
///
/// Scenario: two leaves planted in the program's tree: `wordy`, made right but for its
/// description, one long clause written four times, which as the tree lists it is past a
/// tool's surface;
/// and `verbose`, made right but for its run, which refuses its name with sixty next actions,
/// a line past `bound::REFUSAL`.
///
/// Expected behavior:
/// - `wordy` is found by `size` alone;
/// - `verbose` is found by `size` alone.
#[test]
fn size_fails_a_leaf_past_a_tool_s_surface_and_a_refusal_past_its_bound() -> Result<(), Failed> {
    let long = Text::new(&"Describes it at a length that no tool's surface allows, ".repeat(4))?;
    assert_eq!(
        failed(
            &changed("wordy", fine, |leaf| leaf.description = long)?,
            "wordy"
        ),
        ["size"]
    );
    assert_eq!(
        failed(&with(planted("verbose", verbose)?)?, "verbose"),
        ["size"]
    );
    Ok(())
}

/// The check `keys` fails a leaf whose path begins with a key of `describe`.
///
/// Scenario: the program's tree with one more leaf, made right, at the path `code`, which
/// `describe` reads as a key.
///
/// Expected behavior:
/// - `keys` is among the checks that find `code`.
#[test]
fn keys_fail_a_leaf_whose_path_begins_with_a_key_of_describe() -> Result<(), Failed> {
    // The key is read as a key, so the leaf's own help, its refusing line and its next actions break with it.
    assert!(failed(&with(planted("code", fine)?)?, "code").contains(&"keys"));
    Ok(())
}

/// The check `refusals` fails a leaf that states no line for the reasons it lists, and one that
/// does not list a reason it states a line for.
///
/// Scenario: two leaves planted in the program's tree: `unstated`, which lists its reasons and
/// states no line for any; and `unlisted`, which does not list `unknown_name`, though it states a
/// line for it.
///
/// Expected behavior:
/// - `unstated` is found by `refusals` alone;
/// - `unlisted` is found by `refusals` alone.
#[test]
fn refusals_fail_a_leaf_that_states_no_line_or_does_not_list_its_reason() -> Result<(), Failed> {
    let unstated = Command::new(
        planted("unstated", fine)?.leaf().clone(),
        munus_cli::tree()?.commands()[0].resolver(),
        fine,
    );
    let unlisted = changed("unlisted", fine, |leaf| {
        leaf.errors
            .retain(|error| error.reason() != &Open::Known(Reason::UnknownName));
    })?;

    assert_eq!(failed(&with(unstated)?, "unstated"), ["refusals"]);
    assert_eq!(failed(&unlisted, "unlisted"), ["refusals"]);
    Ok(())
}

/// The check `refusals` fails a leaf that does not list the shared reason, and one whose stated
/// line succeeds.
///
/// Scenario: two leaves planted in the program's tree: `unshared`, which does not list the shared
/// reason `internal_error`; and `succeeding`, whose one stated line, `munus succeeding` for
/// `unknown_name`, succeeds, and which states none for the other reasons it lists.
///
/// Expected behavior:
/// - `unshared` is found by `refusals` alone;
/// - `succeeding` is found by `refusals` alone.
#[test]
fn refusals_fail_a_leaf_that_drops_the_shared_reason_or_whose_line_succeeds() -> Result<(), Failed>
{
    let unshared = changed("unshared", fine, |leaf| {
        leaf.errors
            .retain(|error| error.reason() != &Open::Known(Reason::InternalError));
    })?;
    let succeeding = planted("succeeding", shapeless)?;
    let succeeding = Command::new(succeeding.leaf().clone(), succeeding.resolver(), fine)
        .refusing(Reason::UnknownName, Text::new("munus succeeding")?);

    assert_eq!(failed(&unshared, "unshared"), ["refusals"]);
    assert_eq!(failed(&with(succeeding)?, "succeeding"), ["refusals"]);
    Ok(())
}

/// The check `refusals` owes no line for a reason a leaf names unprovoked, and owes one from a
/// leaf that lists the same reason without naming it, though another leaf names it.
///
/// Scenario: two leaves planted in the program's tree, each listing `port_taken` beside the
/// reasons it states lines for, and stating none for it: `unprovoked`, which names it so; and
/// `unnamed`, which names nothing, while `serve` names it.
///
/// Expected behavior:
/// - `unprovoked` is found by no check;
/// - `unnamed` is found by `refusals` alone.
#[test]
fn refusals_owe_no_line_for_a_reason_its_own_leaf_names_unprovoked() -> Result<(), Failed> {
    let listing = |leaf: &mut Leaf| leaf.errors.push(LeafError::from(Reason::PortTaken));
    let planted_unprovoked = planted("unprovoked", fine)?;
    let mut leaf = planted_unprovoked.leaf().clone();
    listing(&mut leaf);
    let mut unprovoked =
        Command::new(leaf, planted_unprovoked.resolver(), fine).unprovoked(&[Reason::PortTaken]);
    for (reason, line) in planted_unprovoked.refusing_lines() {
        unprovoked = unprovoked.refusing(*reason, line.clone());
    }
    let unnamed = changed("unnamed", fine, listing)?;

    assert_eq!(failed(&with(unprovoked)?, "unprovoked"), Vec::<&str>::new());
    assert_eq!(failed(&unnamed, "unnamed"), ["refusals"]);
    Ok(())
}
