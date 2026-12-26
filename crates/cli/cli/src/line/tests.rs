// SPDX-License-Identifier: Apache-2.0
//! The reading of a line: paths, flags, options, the root, help, and each refusal of usage with its next actions.

use serde_json::{Map, Value, json};
use wire::{Leaf, Path, Refusal, Text};

use super::{Reading, read};
use crate::command::Ran;
use crate::{Command, Form, Tree, tree};

/// Returns the words of `line`, split at its spaces.
fn words(line: &str) -> Vec<String> {
    line.split(' ')
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Returns the path and the arguments of the call that `words` read as, or panics.
fn call_of(tree: &Tree, words: &[String]) -> (String, Value) {
    let read = read(tree, words).unwrap();
    let (command, args) = read.call().unwrap();
    (command.leaf().path.to_string(), Value::Object(args.clone()))
}

/// Returns the path and the arguments of the call that `line` reads as, or panics.
fn call(tree: &Tree, line: &str) -> (String, Value) {
    call_of(tree, &words(line))
}

/// Returns the refusal that `words` read as, as the output would carry it, or panics.
fn refused_of(tree: &Tree, words: &[String]) -> (String, String, Value, Vec<String>) {
    let Reading::Refused {
        command,
        refusal,
        next_actions,
    } = read(tree, words).unwrap().into_reading()
    else {
        panic!("`{words:?}` is read as a call");
    };
    let reason = serde_json::to_value(refusal.reason()).unwrap();
    let next = next_actions
        .iter()
        .map(|next| next.command.to_string())
        .collect();
    (
        command.to_string(),
        reason.as_str().unwrap().to_owned(),
        Value::Object(refusal.details().clone()),
        next,
    )
}

/// Returns the refusal that `line` reads as, or panics.
fn refused(tree: &Tree, line: &str) -> (String, String, Value, Vec<String>) {
    refused_of(tree, &words(line))
}

/// Takes every positional word as it came.
#[expect(
    clippy::unnecessary_wraps,
    reason = "its signature is `cli::Resolve`'s, which a leaf that refuses words needs"
)]
fn named(_: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    let mut args = Map::new();
    if !words.is_empty() {
        args.insert("words".to_owned(), json!(words));
    }
    Ok(args)
}

/// Is never run by these tests.
fn unrun(_: &Tree, _: Map<String, Value>) -> Ran {
    Err(crate::Error::Ended)
}

/// Returns `parameters` with a description of each parameter that has none, as a leaf's have.
pub(super) fn described(mut parameters: Value) -> Map<String, Value> {
    let properties = parameters
        .get_mut("properties")
        .and_then(Value::as_object_mut);
    for (name, schema) in properties.into_iter().flatten() {
        if let Some(schema) = schema.as_object_mut() {
            let says = json!(format!("What `{name}` is."));
            schema.entry("description").or_insert(says);
        }
    }
    serde_json::from_value(parameters).unwrap()
}

/// Returns a leaf at `path` of `template`, whose `parameters` are `parameters`, described.
fn planted(path: &str, template: &str, parameters: Value) -> Command {
    let mut leaf = tree().unwrap().commands()[0].leaf().clone();
    leaf.path = Path::new(path).unwrap();
    leaf.template = Text::new(template).unwrap();
    leaf.declare(described(parameters)).unwrap();
    leaf.examples = vec![Text::new(&format!("munus {path}")).unwrap()];
    Command::new(leaf, named, unrun)
}

/// Returns the program's tree with `commands`.
fn grafted(commands: Vec<Command>) -> Tree {
    let mut all = tree().unwrap().commands().to_vec();
    all.extend(commands);
    Tree::new(all)
}

/// Returns the program's tree with a leaf at each of `paths`, which takes any words.
fn with_paths(paths: &[&str]) -> Tree {
    let any = json!({ "type": "object", "properties": { "words": { "type": "array" } } });
    grafted(
        paths
            .iter()
            .map(|path| planted(path, &format!("munus {path} [<words>]"), any.clone()))
            .collect(),
    )
}

/// Returns the program's tree with a leaf `copy`, which takes a required
/// `--copies` from 1 to 10 and a flag `--yes`.
fn with_options() -> Tree {
    let parameters = json!({
        "type": "object",
        "properties": {
            "copies": { "type": "integer", "minimum": 1, "maximum": 10 },
            "yes": { "type": "boolean" },
            "words": { "type": "array" }
        },
        "required": ["copies"]
    });
    grafted(vec![planted(
        "copy",
        "munus copy --copies <copies> [--yes] [<words>]",
        parameters,
    )])
}

/// A path is the longest run of the line's first words that names a leaf.
///
/// Scenario: the program's tree with two more leaves, `task` and `task cancel`, each of which
/// takes any words; the lines `task cancel x` and `task list`.
///
/// Expected behavior:
/// - `task cancel x` calls `task cancel` with the words `x`;
/// - `task list` calls `task` with the words `list`.
#[test]
fn a_path_is_the_longest_run_of_first_words_that_names_a_leaf() {
    let tree = with_paths(&["task", "task cancel"]);
    assert_eq!(
        call(&tree, "task cancel x"),
        ("task cancel".to_owned(), json!({ "words": ["x"] }))
    );
    assert_eq!(
        call(&tree, "task list"),
        ("task".to_owned(), json!({ "words": ["list"] }))
    );
}

/// The flag `--human` is read wherever it stands, and after `--` a word is a word.
///
/// Scenario: the program's tree; a table of three lines that each give `describe grant` and
/// `--human`, the flag before the path, between the path and the name, or after the name, what
/// varies being where it stands; the line `describe grant` with no flag; and the line
/// `describe -- --human`.
///
/// Expected behavior:
/// - each line of the table asks for the readable form;
/// - each line of the table calls `describe` with the name `grant`;
/// - `describe grant` asks for no form;
/// - `describe -- --human` calls `describe` with the name `--human`;
/// - `describe -- --human` asks for no form.
#[test]
fn a_flag_is_read_wherever_it_stands_and_after_two_dashes_a_word_is_a_word() {
    let tree = tree().unwrap();
    for line in [
        "--human describe grant",
        "describe --human grant",
        "describe grant --human",
    ] {
        assert_eq!(
            read(&tree, &words(line)).unwrap().form(),
            Some(Form::Human),
            "{line}"
        );
        assert_eq!(
            call(&tree, line),
            ("describe".to_owned(), json!({ "name": "grant" })),
            "{line}"
        );
    }
    assert_eq!(read(&tree, &words("describe grant")).unwrap().form(), None);
    assert_eq!(
        call(&tree, "describe -- --human"),
        ("describe".to_owned(), json!({ "name": "--human" }))
    );
    assert_eq!(
        read(&tree, &words("describe -- --human")).unwrap().form(),
        None
    );
}

/// The root and its help are the tree, and a leaf's help is its description.
///
/// Scenario: the program's tree with one more leaf, `task cancel`; the empty line, `--help`,
/// `--human --help`, `describe --help` and `task cancel x --help`.
///
/// Expected behavior:
/// - the empty line, `--help` and `--human --help` each call `describe` with no arguments;
/// - `describe --help` calls `describe` with the name `describe`;
/// - `task cancel x --help` calls `describe` with the name `task cancel`.
#[test]
fn the_root_and_its_help_are_the_tree_and_a_leaf_s_help_is_its_description() {
    let tree = with_paths(&["task cancel"]);
    assert_eq!(call(&tree, ""), ("describe".to_owned(), json!({})));
    assert_eq!(call(&tree, "--help"), ("describe".to_owned(), json!({})));
    assert_eq!(
        call(&tree, "--human --help"),
        ("describe".to_owned(), json!({}))
    );
    assert_eq!(
        call(&tree, "describe --help"),
        ("describe".to_owned(), json!({ "name": "describe" }))
    );
    assert_eq!(
        call(&tree, "task cancel x --help"),
        ("describe".to_owned(), json!({ "name": "task cancel" }))
    );
}

/// `--version` on a line of flags alone is read as `describe --version`, and as an option of
/// `describe` alone; the name `version` stays one that `describe` looks up.
///
/// Scenario: the program's tree; the lines `--version`, `--version --human` and
/// `describe --version`; `describe version`; `--version --version`; and `--versoin` and
/// `doctor --version`.
///
/// Expected behavior:
/// - each of the first three calls `describe` with `version` true and nothing else;
/// - `--version --human` asks for the readable form;
/// - `describe version` calls `describe` with the name `version`;
/// - `--version --version`, an option given twice, is refused `invalid_usage`, its details asserted
///   whole, the template alone, and offers `munus describe --help` alone;
/// - `--versoin` is refused `unknown_option`, and offers `munus --version` alone;
/// - `doctor --version` is refused `unknown_option`, and offers `munus doctor --help` alone.
#[test]
fn the_flag_of_the_version_is_read_as_describe_with_its_option() {
    let tree = tree().unwrap();
    let version = ("describe".to_owned(), json!({ "version": true }));
    for line in ["--version", "--version --human", "describe --version"] {
        assert_eq!(call(&tree, line), version, "{line}");
    }
    let human = read(&tree, &words("--version --human")).unwrap().form();
    assert_eq!(human, Some(Form::Human));
    let named = ("describe".to_owned(), json!({ "name": "version" }));
    assert_eq!(call(&tree, "describe version"), named);
    let twice = (
        "describe".to_owned(),
        "invalid_usage".to_owned(),
        json!({ "usage": "munus describe [<key>] [<name>] [--full] [--version]" }),
        vec!["munus describe --help".to_owned()],
    );
    assert_eq!(refused(&tree, "--version --version"), twice);
    for (line, help) in [
        ("--versoin", "munus --version"),
        ("doctor --version", "munus doctor --help"),
    ] {
        let (_, reason, _, next) = refused(&tree, line);
        assert_eq!(
            (reason.as_str(), next),
            ("unknown_option", vec![help.to_owned()]),
            "{line}"
        );
    }
}

/// A line that names no leaf is offered the help of each near path, or the listing when none
/// is near.
///
/// Scenario: the program's tree with two more leaves, `task cancel` and `task take`; three
/// lines that name no leaf: `descrbe grant --human`, near `describe`; `task cancl x`, near
/// `task cancel`; and `mail --to bob`, near nothing. A path is near within the command line's
/// own bound of nearness, a third of its length and never less than 1.
///
/// Expected behavior:
/// - `descrbe grant --human` is refused as asserted whole: the command `descrbe`, the reason
///   `unknown_command`, details that name the command `descrbe`, and the one next action
///   `munus describe --help`;
/// - `task cancl x` is refused for the command `task cancl`, with details that name that
///   command;
/// - its one next action is `munus task cancel --help`;
/// - `mail --to bob`, near no path, is offered the listing alone, `munus describe`.
#[test]
fn a_line_that_names_no_leaf_is_offered_the_help_of_each_near_path_or_the_listing() {
    let tree = with_paths(&["task cancel", "task take"]);
    assert_eq!(
        refused(&tree, "descrbe grant --human"),
        (
            "descrbe".to_owned(),
            "unknown_command".to_owned(),
            json!({ "command": "descrbe" }),
            vec!["munus describe --help".to_owned()]
        )
    );
    let (command, _, details, next) = refused(&tree, "task cancl x");
    assert_eq!(
        (command.as_str(), details),
        ("task cancl", json!({ "command": "task cancl" }))
    );
    assert_eq!(next, ["munus task cancel --help"]);
    assert_eq!(refused(&tree, "mail --to bob").3, ["munus describe"]);
}

/// A word past the bound is offered no near name, and is cut where it is shown.
///
/// Scenario: the program's tree; a line of one word of 200,000 characters, and the line
/// `describe` followed by that word.
///
/// Expected behavior:
/// - the long word alone is refused `unknown_command`, with the listing, `munus describe`, as
///   its one next action;
/// - the command it is refused for is 129 characters, the bound's 128 and the mark;
/// - the command in its details ends with `…`;
/// - `describe` with the long word is refused `invalid_usage` for `describe`;
/// - its details are asserted whole: the template, `munus describe [<key>] [<name>] [--full]
///   [--version]`, and the bound its word passed, `characters`, 128.
#[test]
fn a_word_past_the_bound_is_never_searched_for_and_is_cut_where_it_is_shown() {
    let tree = tree().unwrap();
    let long = "a".repeat(200_000);
    let (command, reason, details, next) = refused_of(&tree, std::slice::from_ref(&long));
    assert_eq!(
        (reason.as_str(), next),
        ("unknown_command", vec!["munus describe".to_owned()])
    );
    assert_eq!(command.chars().count(), 129);
    assert_eq!(
        details["command"]
            .as_str()
            .map(|shown| shown.ends_with('…')),
        Some(true)
    );
    let (command, reason, details, _) = refused_of(&tree, &["describe".to_owned(), long]);
    assert_eq!(
        (command.as_str(), reason.as_str()),
        ("describe", "invalid_usage")
    );
    assert_eq!(
        details,
        json!({ "usage": "munus describe [<key>] [<name>] [--full] [--version]", "characters": "128" })
    );
}

/// A line of as many words as a line holds is read, and one word more is refused naming that
/// bound and its value, so that its caller knows what to make smaller.
///
/// Scenario: the program's tree; `send` to 61 addresses `agent/k0` to `agent/k60` with `--text x`,
/// 64 words after the program's name, as many as a line holds; and the same to 62 addresses.
///
/// Expected behavior:
/// - the first is read as a call of `send` to the 61 addresses;
/// - the second is refused `invalid_usage` for `send`, its details the template and `words`, 64.
#[test]
fn a_line_one_word_past_its_bound_is_refused_naming_the_bound() {
    let tree = tree().unwrap();
    let line = |addresses: usize| {
        let mut line = vec!["send".to_owned()];
        line.extend((0..addresses).map(|key| format!("agent/k{key}")));
        line.extend(["--text".to_owned(), "x".to_owned()]);
        line
    };

    let (path, args) = call_of(&tree, &line(61));
    let (command, reason, details, _) = refused_of(&tree, &line(62));

    let to = args["to"].as_array().map(Vec::len);
    assert_eq!((path.as_str(), to), ("send", Some(61)));
    assert_eq!(
        (command.as_str(), reason.as_str()),
        ("send", "invalid_usage")
    );
    assert_eq!(details["words"], json!("64"));
    let keys: Vec<&String> = details
        .as_object()
        .map_or_else(Vec::new, |map| map.keys().collect());
    assert_eq!(keys, ["usage", "words"]);
}

/// An empty word where a path goes is named as a shell writes it.
///
/// Scenario: the program's tree, and a line of one empty word.
///
/// Expected behavior:
/// - it is refused `unknown_command`, for the command `''`;
/// - its details name the command `''`;
/// - its one next action is the listing, `munus describe`.
#[test]
fn an_empty_word_where_a_path_goes_is_called_as_the_shell_writes_it() {
    let (command, reason, details, next) = refused_of(&tree().unwrap(), &[String::new()]);
    assert_eq!(
        (command.as_str(), reason.as_str()),
        ("''", "unknown_command")
    );
    assert_eq!(
        (details, next),
        (
            json!({ "command": "''" }),
            vec!["munus describe".to_owned()]
        )
    );
}

/// A flag that the leaf does not take is offered the near flag, or the leaf's help.
///
/// Scenario: the program's tree; lines with a flag that `describe` does not take:
/// `describe grant --humn`, near `--human`; `describe --frobnicate`, near nothing;
/// `describe --hlep --humn`, two such flags; `--humna` and `--bogus`, with no path; and
/// `describe --human=yes`, a value given to a flag.
///
/// Expected behavior:
/// - `describe grant --humn` is refused as asserted whole: the command `describe`, the reason
///   `unknown_option`, details that name the option `--humn`, and the one next action
///   `munus describe --human`;
/// - `describe --frobnicate` is offered `munus describe --help` alone;
/// - `describe --hlep --humn` is offered `munus describe --help` alone;
/// - `--humna` is offered `munus --human` alone;
/// - `--bogus` is offered `munus describe --help` alone;
/// - `describe --human=yes` is refused `invalid_usage`, its details the template,
///   `munus describe [<key>] [<name>] [--full] [--version]`, asserted whole.
#[test]
fn a_flag_that_the_leaf_does_not_take_is_offered_the_near_flag_or_the_leaf_s_help() {
    let tree = tree().unwrap();
    assert_eq!(
        refused(&tree, "describe grant --humn"),
        (
            "describe".to_owned(),
            "unknown_option".to_owned(),
            json!({ "option": "--humn" }),
            vec!["munus describe --human".to_owned()],
        )
    );
    assert_eq!(
        refused(&tree, "describe --frobnicate").3,
        ["munus describe --help"]
    );
    assert_eq!(
        refused(&tree, "describe --hlep --humn").3,
        ["munus describe --help"]
    );
    assert_eq!(refused(&tree, "--humna").3, ["munus --human"]);
    assert_eq!(refused(&tree, "--bogus").3, ["munus describe --help"]);
    let (_, reason, details, _) = refused(&tree, "describe --human=yes");
    assert_eq!(
        (reason.as_str(), details),
        (
            "invalid_usage",
            json!({ "usage": "munus describe [<key>] [<name>] [--full] [--version]" })
        )
    );
}

/// A leaf's options are read as its template declares them.
///
/// Scenario: the program's tree with one more leaf, `copy`, whose template is
/// `munus copy --copies <copies> [--yes] [<words>]`: a required `--copies`, a whole number
/// from 1 to 10, and the flag `--yes`. Four lines give its options apart, joined by `=`,
/// before the path, and before `--`.
///
/// Expected behavior:
/// - `copy --copies 3` calls `copy` with `copies` 3;
/// - `copy --copies=3 --yes x` calls `copy` with the words `x`, `copies` 3 and `yes` true;
/// - `--copies 3 copy` calls `copy` with `copies` 3;
/// - `copy --copies 3 -- --yes` calls `copy` with the words `--yes` and `copies` 3.
#[test]
fn a_leaf_s_options_are_read_as_it_declares_them() {
    let tree = with_options();
    let copies = |line: &str| call(&tree, line);
    assert_eq!(
        copies("copy --copies 3"),
        ("copy".to_owned(), json!({ "copies": 3 }))
    );
    assert_eq!(
        copies("copy --copies=3 --yes x"),
        (
            "copy".to_owned(),
            json!({ "words": ["x"], "copies": 3, "yes": true })
        )
    );
    assert_eq!(
        copies("--copies 3 copy"),
        ("copy".to_owned(), json!({ "copies": 3 }))
    );
    assert_eq!(
        copies("copy --copies 3 -- --yes"),
        (
            "copy".to_owned(),
            json!({ "words": ["--yes"], "copies": 3 })
        )
    );
}

/// `missing_option` and `invalid_value` are made from the leaf's declaration.
///
/// Scenario: the program's tree with one more leaf, `copy`, which takes a required `--copies`,
/// a whole number from 1 to 10, and the flag `--yes`; lines that leave `--copies` out, give
/// it a word or a number out of its range, give it no value, give it twice, give `--yes` a
/// value, or give `--copies=` an empty value.
///
/// Expected behavior:
/// - `copy --yes` is refused `missing_option`, its details naming the option `--copies`, its
///   one next action `munus copy --help`;
/// - `copy --copies three` is refused `invalid_value`;
/// - its details are asserted whole: the option `--copies`, the value `three`, and the
///   expected `a whole number from 1 to 10`;
/// - `copy --copies 11` is refused `invalid_value`, with the value `11`;
/// - `copy --copies`, `copy --copies 1 --copies 2` and `copy --copies 1 --yes=no` are each
///   refused `invalid_usage`;
/// - `copy --copies=` is refused `invalid_value`, with the value `''`.
#[test]
fn missing_option_and_invalid_value_are_made_from_the_declaration() {
    let tree = with_options();
    let (_, reason, details, next) = refused(&tree, "copy --yes");
    assert_eq!(
        (reason.as_str(), details, next),
        (
            "missing_option",
            json!({ "option": "--copies" }),
            vec!["munus copy --help".to_owned()]
        )
    );
    let (_, reason, details, _) = refused(&tree, "copy --copies three");
    assert_eq!(reason, "invalid_value");
    assert_eq!(
        details,
        json!({ "option": "--copies", "value": "three", "expected": "a whole number from 1 to 10" })
    );
    let (_, reason, details, _) = refused(&tree, "copy --copies 11");
    assert_eq!(
        (reason.as_str(), &details["value"]),
        ("invalid_value", &json!("11"))
    );
    for line in [
        "copy --copies",
        "copy --copies 1 --copies 2",
        "copy --copies 1 --yes=no",
    ] {
        assert_eq!(refused(&tree, line).1, "invalid_usage", "{line}");
    }
    let (_, reason, details, _) = refused_of(&tree, &["copy".to_owned(), "--copies=".to_owned()]);
    assert_eq!(
        (reason.as_str(), &details["value"]),
        ("invalid_value", &json!("''"))
    );
}

/// A name past the length its leaf declares is refused, with its value cut.
///
/// Scenario: the program's tree, and the line `describe` followed by two words of 100
/// characters each, each within the bound on a word, which make a name of 201 characters where
/// `describe` declares at most 128.
///
/// Expected behavior:
/// - it is refused `invalid_value` for the option `<name>`, which takes
///   `a text of 1 to 128 characters`;
/// - the value in its details is 129 characters, cut;
/// - its one next action is `munus describe --help`.
#[test]
fn a_name_past_its_declared_length_is_refused_with_its_value_cut() {
    let tree = tree().unwrap();
    let half = "a".repeat(100);
    let (_, reason, details, next) =
        refused_of(&tree, &["describe".to_owned(), half.clone(), half]);
    assert_eq!(
        (reason.as_str(), &details["option"], &details["expected"]),
        (
            "invalid_value",
            &json!("<name>"),
            &json!("a text of 1 to 128 characters")
        )
    );
    assert_eq!(
        details["value"].as_str().map(|value| value.chars().count()),
        Some(129)
    );
    assert_eq!(next, ["munus describe --help"]);
}

/// A leaf that refuses its words is answered with its help.
///
/// Scenario: the program's tree, and the line `describe word`: the key `word` with no name.
///
/// Expected behavior:
/// - it is refused `invalid_usage` for `describe`;
/// - its details are asserted whole: the template, `munus describe [<key>] [<name>] [--full] [--version]`;
/// - its one next action is `munus describe --help`.
#[test]
fn a_leaf_that_refuses_its_words_is_answered_with_its_help() {
    let (command, reason, details, next) = refused(&tree().unwrap(), "describe word");
    assert_eq!(
        (command.as_str(), reason.as_str()),
        ("describe", "invalid_usage")
    );
    assert_eq!(
        details,
        json!({ "usage": "munus describe [<key>] [<name>] [--full] [--version]" })
    );
    assert_eq!(next, ["munus describe --help"]);
}
