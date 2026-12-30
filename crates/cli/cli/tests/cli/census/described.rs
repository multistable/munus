// SPDX-License-Identifier: Apache-2.0
//! What `describe` gives of a command, short by default and whole with `--full`: what each form
//! holds, what follows it, the lines that give each, and where `--full` is refused; and the three commands that the tree of the program offers.

use munus_cli::Tree;
use serde_json::{Map, Value, json};

use super::{Given, run};
use crate::sessions::Failed;

/// The parts that the program's leaves are asked for help in, each a test of its own, so that each
/// takes a share of the time: each leaf is asked three lines, and each line describes a leaf.
const PARTS: usize = 3;

/// The members of a leaf's whole description but `arguments`, in their order.
const WHOLE: [&str; 9] = [
    "path",
    "description",
    "template",
    "parameters",
    "result",
    "examples",
    "effect",
    "errors",
    "timeout_seconds",
];

/// Returns what `line` prints on `tree`, read as JSON, and the exit it gives.
fn printed(tree: &Tree, line: &str) -> Result<(Value, u8), Failed> {
    let words = line.split_whitespace().map(str::to_owned).collect();
    let ran = run(tree, "describe", words, Given::Example);
    Ok((serde_json::from_str(&ran.stdout)?, ran.status))
}

/// Returns the leaf that `line` describes on `tree`.
fn leaf(tree: &Tree, line: &str) -> Result<Map<String, Value>, Failed> {
    let (printed, exit) = printed(tree, line)?;
    assert_eq!(exit, 0, "{line}: {printed}");
    let leaf = printed.pointer("/result/leaf").and_then(Value::as_object);
    Ok(leaf.ok_or("a leaf")?.clone())
}

/// Returns the path of each leaf of `tree`.
fn paths(tree: &Tree) -> Vec<String> {
    (tree.commands().iter())
        .map(|command| command.leaf().path.to_string())
        .collect()
}

/// Returns the paths of the leaves of `tree` in its part `part` of [`PARTS`]: each whose place in
/// the tree's order is `part` past a multiple of the parts.
fn paths_in(tree: &Tree, part: usize) -> Vec<String> {
    (paths(tree).into_iter())
        .skip(part)
        .step_by(PARTS)
        .collect()
}

/// Returns the commands that `printed` offers.
fn offered(printed: &Value) -> Vec<&str> {
    (printed.get("next_actions").and_then(Value::as_array))
        .into_iter()
        .flatten()
        .filter_map(|next| next.get("command")?.as_str())
        .collect()
}

/// Returns the first `most` commands that `printed` offers, or all of them where it offers fewer.
fn opening(printed: &Value, most: usize) -> Vec<&str> {
    offered(printed).into_iter().take(most).collect()
}

/// Returns the keys of `object`, in their order.
fn keys(object: &Map<String, Value>) -> Vec<&str> {
    object.keys().map(String::as_str).collect()
}

/// A command is described short: how it is called, with each argument, what it does, at most two
/// examples and the reason of each refusal, and neither schema.
///
/// Scenario: the program's tree, asked `describe send`.
///
/// Expected behavior:
/// - the leaf's members are `path`, `description`, `template`, `arguments`, `examples`, `effect`
///   and `errors`, in that order;
/// - its first argument, `to`, takes a text or a list, and its third, `text`, is required and
///   takes a text: each is asserted whole, with its description after its name;
/// - its examples are the first two that the leaf declares;
/// - each of its errors is an object of its `reason` alone, in the order the leaf declares them.
#[test]
fn a_command_is_described_short() {
    let tree = munus_cli::tree().unwrap();
    let declared = tree.command("send").unwrap().leaf();

    let short = leaf(&tree, "describe send").unwrap();

    assert_eq!(
        keys(&short),
        [
            "path",
            "description",
            "template",
            "arguments",
            "examples",
            "effect",
            "errors"
        ]
    );
    let said =
        |name: &str| &declared.parameters.as_ref().unwrap()["properties"][name]["description"];
    let to = json!({ "name": "to", "description": said("to"), "required": false, "type": ["string", "array"] });
    let text =
        json!({ "name": "text", "description": said("text"), "required": true, "type": "string" });
    assert_eq!(short["arguments"][0], to);
    assert_eq!(short["arguments"][2], text);
    let members = ["name", "description", "required", "type"];
    assert_eq!(keys(short["arguments"][0].as_object().unwrap()), members);
    assert_eq!(short["examples"], json!(declared.examples[..2]));
    let reasons: Vec<Value> = (declared.errors.iter())
        .map(|error| json!({ "reason": error.reason() }))
        .collect();
    assert_eq!(short["errors"], Value::from(reasons));
}

/// `--full` keeps every member that a command's description held before it had a short form, and
/// `arguments` is the one member more; the short form changes none of what it keeps.
///
/// Scenario: the program's tree, asked for each of its leaves but `describe`, `describe <path>` and
/// `describe <path> --full`.
///
/// Expected behavior:
/// - 27 leaves are asked;
/// - the members with `--full` are `path`, `description`, `template`, `parameters`, `result`,
///   `examples`, `effect`, `errors` and `timeout_seconds`, each as the leaf declares it, and
///   `arguments`;
/// - each error with `--full` holds its `code`, its `reason`, its `answers` and its `fix`, as the
///   registry gives them;
/// - each member of the short form but `examples` and `errors` has the value it has with `--full`.
#[test]
fn full_keeps_every_member_and_adds_the_arguments() {
    let tree = munus_cli::tree().unwrap();
    let mut asked = 0;
    for path in paths(&tree).iter().filter(|path| *path != "describe") {
        asked += 1;
        let declared = serde_json::to_value(tree.command(path).unwrap().leaf()).unwrap();

        let full = leaf(&tree, &format!("describe {path} --full")).unwrap();
        let short = leaf(&tree, &format!("describe {path}")).unwrap();

        let mut held = full.clone();
        assert!(held.shift_remove("arguments").is_some(), "{path}");
        assert_eq!(keys(&held), WHOLE, "{path}");
        for (member, value) in &held {
            assert_eq!(value, &declared[member], "{path}: {member}");
        }
        for (error, declared) in (full["errors"].as_array().unwrap().iter())
            .zip(&tree.command(path).unwrap().leaf().errors)
        {
            assert_eq!(
                error,
                &json!(wire::LeafError::from(known(declared).unwrap()))
            );
            assert_eq!(
                keys(error.as_object().unwrap()),
                ["code", "reason", "answers", "fix"]
            );
        }
        for (member, value) in &short {
            if !matches!(member.as_str(), "examples" | "errors") {
                assert_eq!(value, &full[member], "{path}: {member}");
            }
        }
    }
    assert_eq!(asked, 27);
}

/// Returns the registry's reason of `error`, a refusal that a leaf of the program lists.
fn known(error: &wire::LeafError) -> Option<wire::Reason> {
    match error.reason() {
        wire::Open::Known(reason) => Some(*reason),
        wire::Open::Unknown(_) => None,
    }
}

/// `describe` describes itself as it does every command, with what its two forms give it: its
/// option, its example and the schema of what it returns.
///
/// Scenario: the program's tree, asked `describe describe --full`.
///
/// Expected behavior:
/// - its template is `munus describe [<key>] [<name>] [--full] [--version]`;
/// - its options are `key`, `name`, `full` and `version`, and `full` takes no value;
/// - its examples hold `munus describe serve --full`, after the eight it gave before;
/// - its result is the published schema of a description, whose leaf asks for `arguments` and for
///   none of `parameters`, `result` and `timeout_seconds`, and whose error asks for its `reason`
///   alone.
#[test]
fn describe_describes_its_own_two_forms() {
    let tree = munus_cli::tree().unwrap();

    let own = leaf(&tree, "describe describe --full").unwrap();

    assert_eq!(
        own["template"],
        "munus describe [<key>] [<name>] [--full] [--version]"
    );
    let properties = own["parameters"]["properties"].as_object().unwrap();
    assert_eq!(keys(properties), ["key", "name", "full", "version"]);
    assert_eq!(properties["full"]["type"], "boolean");
    assert_eq!(own["examples"].as_array().unwrap().len(), 9);
    assert_eq!(own["examples"][8], "munus describe serve --full");
    let published: Value = serde_json::from_str(wire::DESCRIPTION_SCHEMA).unwrap();
    assert_eq!(own["result"], published);
    let required = |of: &str| published["$defs"][of]["required"].clone();
    assert_eq!(
        required("Leaf"),
        json!([
            "path",
            "description",
            "template",
            "arguments",
            "examples",
            "effect",
            "errors"
        ])
    );
    assert_eq!(required("LeafError"), json!(["reason"]));
}

/// Asks each leaf of the program's tree in its part `part` for `<path> --help`, `describe <path>`
/// and `describe <path> --full`, and returns how many leaves it asked. It asserts of each that:
/// - the first two lines print the same output;
/// - it offers first each example it shows, at most two, then `munus describe <path> --full`, which
///   says each thing that the whole description holds and the short one does not;
/// - with `--full` it offers each example it shows, every one that the leaf declares, and never
///   itself.
fn asked_for_help(part: usize) -> Result<usize, Failed> {
    let tree = munus_cli::tree()?;
    let paths = paths_in(&tree, part);
    for path in &paths {
        let whole = format!("munus describe {path} --full");
        let declared = &tree.command(path).ok_or("a leaf")?.leaf().examples;
        let shown = |printed: &Value| -> Result<Vec<String>, Failed> {
            let examples = (printed.pointer("/result/leaf/examples")).ok_or("a leaf's examples")?;
            Ok(serde_json::from_value(examples.clone())?)
        };

        let (help, _) = printed(&tree, &format!("{path} --help"))?;
        let (short, _) = printed(&tree, &format!("describe {path}"))?;
        let (full, _) = printed(&tree, &format!("describe {path} --full"))?;

        assert_eq!(help, short, "{path}");
        let mut first = shown(&short)?;
        let after = first.len();
        assert_eq!(after, declared.len().min(2), "{path}");
        first.push(whole.clone());
        assert_eq!(opening(&short, after + 1), first, "{path}");
        let says = format!(
            "Describe the whole of `{path}`: also its schemas, every example, each refusal with its fix, and its time limit"
        );
        assert_eq!(
            short.pointer(&format!("/next_actions/{after}/description")),
            Some(&Value::from(says)),
            "{path}"
        );
        assert_eq!(shown(&full)?.len(), declared.len(), "{path}");
        assert_eq!(opening(&full, declared.len()), shown(&full)?, "{path}");
        assert!(!offered(&full).contains(&whole.as_str()), "{path}");
    }
    Ok(paths.len())
}

/// The parts that ask for help take each leaf of the program's tree once, and each part has its
/// test, so that the parts together ask what one test of every leaf would.
///
/// Scenario: the program's tree, each of its leaves read against each of the [`PARTS`] parts.
///
/// Expected behavior:
/// - the tree has 28 leaves;
/// - each is in one part, and no other, and no part holds anything else;
/// - each part is run by one test of this file, which this file's text names once.
#[test]
fn the_parts_that_ask_for_help_take_each_leaf_of_the_program_once() {
    let tree = munus_cli::tree().unwrap();
    let mut every = paths(&tree);
    assert_eq!(every.len(), 28);

    let mut dealt: Vec<String> = (0..PARTS).flat_map(|part| paths_in(&tree, part)).collect();

    every.sort();
    dealt.sort();
    assert_eq!(dealt, every);
    let text = include_str!("described.rs");
    for part in 0..PARTS {
        let named = text.matches(&format!("asked_for_help({part})?")).count();
        assert_eq!(named, 1, "{part}");
    }
}

/// A command's help is its short description, and offers what it shows and its whole description,
/// for each leaf of the tree's first part.
///
/// Scenario: the program's tree, asked for each leaf of its first part, as [`paths_in`] deals them,
/// `<path> --help`, `describe <path>` and `describe <path> --full`.
///
/// Expected behavior:
/// - 10 leaves are asked;
/// - each holds what [`asked_for_help`] asserts of it.
#[test]
fn help_is_the_short_description_and_offers_the_whole_one_in_the_first_part() -> Result<(), Failed>
{
    assert_eq!(asked_for_help(0)?, 10);
    Ok(())
}

/// A command's help is its short description, and offers what it shows and its whole description,
/// for each leaf of the tree's second part.
///
/// Scenario: the program's tree, asked for each leaf of its second part, as [`paths_in`] deals them,
/// `<path> --help`, `describe <path>` and `describe <path> --full`.
///
/// Expected behavior:
/// - 9 leaves are asked;
/// - each holds what [`asked_for_help`] asserts of it.
#[test]
fn help_is_the_short_description_and_offers_the_whole_one_in_the_second_part() -> Result<(), Failed>
{
    assert_eq!(asked_for_help(1)?, 9);
    Ok(())
}

/// A command's help is its short description, and offers what it shows and its whole description,
/// for each leaf of the tree's third part.
///
/// Scenario: the program's tree, asked for each leaf of its third part, as [`paths_in`] deals them,
/// `<path> --help`, `describe <path>` and `describe <path> --full`.
///
/// Expected behavior:
/// - 9 leaves are asked;
/// - each holds what [`asked_for_help`] asserts of it.
#[test]
fn help_is_the_short_description_and_offers_the_whole_one_in_the_third_part() -> Result<(), Failed>
{
    assert_eq!(asked_for_help(2)?, 9);
    Ok(())
}

/// Each argument of a command is one of its parameters, by its name, and says what it takes.
///
/// Scenario: the program's tree, asked `describe <path> --full` for each of its leaves.
///
/// Expected behavior:
/// - each leaf's arguments are as many as the properties of its `parameters`, and are named by
///   them, in their order: 122 in all;
/// - each is `required` where its `parameters` require it, and holds the `default` they declare,
///   or none;
/// - each holds either its `enum`, where they declare one, or its `type`: the one they declare, or
///   for `send`'s `to`, alone, a list of two.
#[test]
fn each_argument_is_a_parameter_and_says_what_it_takes() {
    let tree = munus_cli::tree().unwrap();
    let (mut count, mut either) = (0, Vec::new());
    for path in paths(&tree) {
        let full = leaf(&tree, &format!("describe {path} --full")).unwrap();
        let none = Map::new();
        let properties = full["parameters"]["properties"]
            .as_object()
            .unwrap_or(&none);
        let required = |name: &str| {
            (full["parameters"]["required"].as_array())
                .is_some_and(|required| required.iter().any(|asked| asked == name))
        };
        let arguments = full["arguments"].as_array().unwrap();
        let names: Vec<&str> = (arguments.iter())
            .map(|argument| argument["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, keys(properties), "{path}");
        for argument in arguments {
            count += 1;
            let name = argument["name"].as_str().unwrap();
            let declared = &properties[name];
            assert_eq!(argument["required"], required(name), "{path}: {name}");
            assert_eq!(argument.get("default"), declared.get("default"));
            assert_eq!(argument.get("enum"), declared.get("enum"));
            match (argument.get("type"), declared.get("enum")) {
                (Some(Value::Array(types)), None) => {
                    either.push((path.clone(), name.to_owned(), types.len()));
                }
                (Some(one), None) => assert_eq!(Some(one), declared.get("type")),
                (one, declared) => assert!(
                    one.is_none() && declared.is_some(),
                    "{path}: {name} takes {argument}"
                ),
            }
        }
    }
    assert_eq!(count, 122);
    assert_eq!(either, [("send".to_owned(), "to".to_owned(), 2)]);
}

/// The example of `front` names the agent's credential by a file named for it, and never by the
/// card's.
///
/// Scenario: the one example that `front` declares.
///
/// Expected behavior:
/// - it gives `--agent-token agent.token`.
#[test]
fn the_front_s_example_names_the_credential_s_file_for_what_it_holds() {
    let tree = munus_cli::tree().unwrap();
    let examples = &tree.command("front").unwrap().leaf().examples;

    assert_eq!(examples.len(), 1);
    let example = examples[0].as_str();
    assert!(example.ends_with(" --agent-token agent.token"), "{example}");
}

/// `--full` where no command is described is refused, naming it, and never taken and ignored.
///
/// Scenario: the program's tree, asked with `--full` for the tree, with no word and with its key;
/// for the leaves under a path; for a word, a reason, a setting and a name an output holds; and
/// beside `--version`, on `describe` and on a line of flags alone, in either order.
///
/// Expected behavior:
/// - each is refused `invalid_usage` and exits 2;
/// - its details, asserted whole, are the template and the option `--full`;
/// - it offers `munus describe --help` alone.
#[test]
fn full_is_refused_where_no_command_is_described() {
    let tree = munus_cli::tree().unwrap();
    for line in [
        "describe --full",
        "describe tree --full",
        "describe tree config --full",
        "describe grant --full",
        "describe word grant --full",
        "describe unknown_name --full",
        "describe setting store.data --full",
        "describe output fix --full",
        "describe --version --full",
        "describe --full --version",
        "--version --full",
        "--full --version",
    ] {
        let (printed, exit) = printed(&tree, line).unwrap();

        assert_eq!(exit, 2, "{line}");
        assert_eq!(printed["error"]["reason"], "invalid_usage", "{line}");
        let details = json!({
            "usage": "munus describe [<key>] [<name>] [--full] [--version]",
            "option": "--full"
        });
        assert_eq!(printed["error"]["details"], details, "{line}");
        assert_eq!(offered(&printed), ["munus describe --help"], "{line}");
    }
}

/// A line whose fault is another's keeps that refusal when it holds `--full`, and help wins.
///
/// Scenario: the program's tree, asked for a name that names nothing, of any kind and of a kind;
/// for `--full` twice; for `--full` with no `describe`, alone and with `--help`; for the help of
/// another command; and for the help of `describe`.
///
/// Expected behavior:
/// - the names are refused `unknown_name`, and `--full` twice `invalid_usage` with the template
///   alone in its details;
/// - `--full`, `--help --full` and `send --help --full` are refused `unknown_option`, naming it;
/// - `describe --help --full` prints what `describe --help` prints.
#[test]
fn full_takes_the_place_of_no_other_refusal() {
    let tree = munus_cli::tree().unwrap();
    let error = |line: &str| {
        let (printed, _) = printed(&tree, line).unwrap();
        let error = &printed["error"];
        (error["reason"].clone(), error["details"].clone())
    };
    for line in ["describe refsued --full", "describe word refsued --full"] {
        let details = json!({ "name": "refsued" });
        assert_eq!(error(line), (json!("unknown_name"), details), "{line}");
    }
    let usage = json!({ "usage": "munus describe [<key>] [<name>] [--full] [--version]" });
    let twice = error("describe send --full --full");
    assert_eq!(twice, (json!("invalid_usage"), usage));
    for line in ["--full", "--help --full", "send --help --full"] {
        let details = json!({ "option": "--full" });
        assert_eq!(error(line), (json!("unknown_option"), details), "{line}");
    }
    let help = printed(&tree, "describe --help").unwrap();
    assert_eq!(printed(&tree, "describe --help --full").unwrap(), help);
}

/// The program's tree offers three commands: a start that keeps its token, how to register at it,
/// and the skill an agent follows.
///
/// Scenario: the program's tree, asked for itself in four ways: the empty line, `--help`,
/// `describe` and `describe tree`; then a tree of `describe` alone, asked for itself.
///
/// Expected behavior:
/// - each of the four gives the same result and exits 0;
/// - each offers `munus serve --data data`, `munus describe register` and `munus describe skill
///   operating-munus`, in that order, and nothing else;
/// - the first says that the server runs until it is stopped, and where it keeps its development
///   token where it has one;
/// - the first is one of the examples that `serve`'s short description shows, and the first example
///   of `register` reads the same directory;
/// - the tree of `describe` alone, which holds none of the three, offers nothing.
#[test]
fn the_tree_offers_three_commands() {
    let tree = munus_cli::tree().unwrap();
    let (first, _) = printed(&tree, "").unwrap();
    for line in ["", "--help", "describe", "describe tree"] {
        let (printed, exit) = printed(&tree, line).unwrap();

        assert_eq!(exit, 0, "{line}");
        assert_eq!(printed["result"], first["result"], "{line}");
        assert_eq!(
            offered(&printed),
            [
                "munus serve --data data",
                "munus describe register",
                "munus describe skill operating-munus"
            ],
            "{line}"
        );
    }
    assert_eq!(
        first["next_actions"][0]["description"],
        "Start a server of one space, which runs until it is stopped, and keeps its development token, where it has one, in `data`"
    );
    let serve = leaf(&tree, "describe serve").unwrap();
    let shown = serve["examples"].as_array().unwrap();
    assert!(shown.contains(&json!("munus serve --data data")));
    let register = leaf(&tree, "describe register").unwrap();
    assert_eq!(
        register["examples"][0],
        "munus register --role agent --data data"
    );
    let alone = Tree::new(vec![tree.command("describe").unwrap().clone()]);
    assert_eq!(offered(&printed(&alone, "").unwrap().0), Vec::<&str>::new());
}
