// SPDX-License-Identifier: Apache-2.0
//! The leaf `describe`: everything a reader meets, each as the wire's
//! description gives it.
//!
//! With no name it gives the tree, with each skill the program carries, and
//! offers three commands to begin with. A leaf is described short, or whole
//! with `--full`, which is refused where no leaf is described. A name is
//! answered with the first thing it names, in the order `Kind::ANSWERED` declares. When the name names
//! more than one thing, the next actions give the literal command for each
//! other one, and a first word that is the key of a description (`leaf`,
//! `tree`, `word`, `reason`, `code`, `event`, `setting`, `output`, `skill`) says which is meant:
//! `describe word grant`. A name that names nothing is refused
//! `unknown_name`, with the names near it as next actions, or, where none is
//! near, the listing of the tree, `munus describe`. A name holds at most
//! [`ARGUMENT`](crate::bound::ARGUMENT) characters, which its declaration
//! states, so that the reader refuses a longer one before any search. With `--version`, and no
//! word, it gives the program's own version, as its host states it.

pub mod events;
mod kind;
mod lookup;
mod output;
pub(crate) mod skills;
pub(crate) mod told;

use std::num::NonZeroU32;

use kind::Kind;
use lookup::{listing, lookup, nearest_names};
use serde_json::{Map, Value, json};
use skills::OPERATING;
use wire::{
    Description, Effect, Leaf, NextAction, Outcome, Path, Reason, Refusal, SkillEntry, Text,
    TreeEntry,
};

use crate::bound::ARGUMENT;
use crate::command::Ran;
use crate::{Command, Error, Tree, shell};

/// The leaf's path.
pub(crate) const PATH: &str = "describe";

/// The flag that asks for the program's own version, an option of `describe`: a line of flags alone
/// that holds it is read as `describe` with those flags.
pub const VERSION: &str = "--version";

/// The form of a line that calls the leaf.
const TEMPLATE: &str = "munus describe [<key>] [<name>] [--full] [--version]";

/// The flag that asks for the whole description of a leaf.
const FULL: &str = "--full";

/// The longest that `describe` runs, in seconds: it reads only what the program holds.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(5) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the leaf `describe`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new(
            "Describes a command of the tree, a reason, a code, a word of the specification, an event of the log, a server's setting, a name an output holds or a skill.",
        )?,
        Text::new(TEMPLATE)?,
        Effect::Read,
        TIMEOUT,
    );
    let named: Vec<&str> = (Description::KEYS.iter().copied())
        .filter(|key| Kind::named(key).is_some())
        .collect();
    leaf.declare(serde_json::from_value(json!({
        "type": "object",
        "properties": {
            "key": {
                "description": "What the name is meant to name, when it names more than one thing; `tree` alone gives the tree.",
                "enum": named
            },
            "name": {
                "description": "A path of the tree, a reason, a code, a word, an event of the log, a setting, a name an output holds or a skill; its words may be given apart.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT
            },
            "full": {
                "description": "Gives a command's whole description: also the schemas of its parameters and of its result, its time limit, every example, and each refusal's code, who can clear it and its fix.",
                "type": "boolean"
            },
            "version": {
                "description": "Gives the program's own version, with no key and no name.",
                "type": "boolean"
            }
        },
        "additionalProperties": false
    }))?)?;
    leaf.result = serde_json::from_str(wire::DESCRIPTION_SCHEMA)?;
    for example in [
        "munus describe",
        "munus describe describe",
        "munus describe unknown_name",
        "munus describe word grant",
        "munus describe event act.refused",
        "munus describe setting store.data",
        "munus describe output fix",
        "munus describe --version",
        "munus describe serve --full",
    ] {
        leaf.examples.push(Text::new(example)?);
    }
    let refusing = [
        (Reason::UnknownName, "munus describe refsued".to_owned()),
        (Reason::InvalidUsage, "munus describe word".to_owned()),
        (
            Reason::UnknownOption,
            "munus describe --undeclared".to_owned(),
        ),
        (
            Reason::InvalidValue,
            format!("munus describe {0} {0}", "a".repeat(ARGUMENT - 1)),
        ),
    ];
    Command::listing(leaf, resolve, run, &refusing)
}

/// Reads the words after the path: a key, if the first word is one, then the name.
fn resolve(leaf: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    let mut args = Map::new();
    let (key, name) = match words.split_first() {
        Some((first, rest)) if Kind::named(first).is_some() => (Kind::named(first), rest),
        Some(_) | None => (None, words),
    };
    let name = name.join(" ");
    if let Some(kind) = key {
        args.insert("key".to_owned(), Value::from(kind.key()));
    }
    match (key, name.is_empty()) {
        (None, true) if words.is_empty() => Ok(args),
        (Some(Kind::Tree), true) => Ok(args),
        (Some(_) | None, true) => Err(Box::new(Refusal::invalid_usage(&leaf.template))),
        (Some(_) | None, false) => {
            args.insert("name".to_owned(), Value::from(name));
            Ok(args)
        }
    }
}

/// Answers `args` on `tree`. With no name it gives the tree, since `resolve`
/// refuses a key with no name but `tree`. `--full` with no name, or beside the path of a tree, is
/// refused, since a leaf alone has a short description and a whole one.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    if args.contains_key("version") {
        return version(tree, args);
    }
    let key = args
        .get("key")
        .and_then(Value::as_str)
        .and_then(Kind::named);
    let name = args.get("name").and_then(Value::as_str).map(str::to_owned);
    match (key, name) {
        (_, None) if args.contains_key("full") => beside(args, FULL),
        (_, None) => {
            let entries = tree.commands().iter().map(|command| {
                TreeEntry::new(
                    command.leaf().path.clone(),
                    command.leaf().description.clone(),
                )
            });
            let skills = tree.skills().iter().map(SkillEntry::listed).collect();
            let listed = wire::Tree::new(entries.collect()).listing(skills);
            let description = Description::Tree(listed);
            success(args, &description, begins(tree)?)
        }
        (Some(Kind::Tree), Some(path)) => subtree(tree, args, &path),
        (key, Some(name)) => lookup(tree, args, key, &name),
    }
}

/// Answers `describe --version`: the release that the program's host states to the world the leaves
/// of `tree` run in, or the refusal of `--full`, a key or a name beside it.
///
/// # Errors
///
/// [`Error::Unreleased`] where the host states none, a fault of the program.
fn version(tree: &Tree, args: Map<String, Value>) -> Ran {
    if args.contains_key("full") {
        return beside(args, FULL);
    }
    if args.contains_key("key") || args.contains_key("name") {
        return beside(args, VERSION);
    }
    let release = tree.world().release().ok_or(Error::Unreleased)?;
    success(args, &Description::Version(Text::new(release)?), Vec::new())
}

/// Refuses `option`, which the form of a line does not take beside the rest of `args`.
fn beside(args: Map<String, Value>, option: &str) -> Ran {
    let usage = Refusal::invalid_usage_with(&Text::new(TEMPLATE)?, &Text::new(option)?);
    Ok(refusal(args, usage, vec![shell::help(PATH)?]))
}

/// Returns the commands to begin with, each where `tree` holds what it names: a start of a server
/// that keeps its development token, how an agent registers at it, and the skill that an agent follows to
/// operate one.
fn begins(tree: &Tree) -> Result<Vec<NextAction>, Error> {
    let mut next_actions = Vec::new();
    if tree.command("serve").is_some() {
        next_actions.push(NextAction::new(
            Text::new(&shell::line(["serve", "--data", "data"]))?,
            Text::new("Start a server of one space, which runs until it is stopped, and keeps its development token, where it has one, in `data`")?,
        ));
    }
    if tree.command("register").is_some() {
        next_actions.push(NextAction::new(
            Text::new(&shell::line([PATH, "register"]))?,
            Text::new("Describe `register`: its form, its arguments and its refusals")?,
        ));
    }
    if tree.skills().iter().any(|skill| skill.name() == OPERATING) {
        next_actions.push(NextAction::new(
            Text::new(&shell::line([PATH, Kind::Skill.key(), OPERATING]))?,
            Text::new("Read the skill an agent follows to operate a server")?,
        ));
    }
    Ok(next_actions)
}

/// Answers `describe tree <path>`: the leaves at or under `path`, or the refusal of `--full`.
fn subtree(tree: &Tree, args: Map<String, Value>, path: &str) -> Ran {
    let under = format!("{path} ");
    let entries: Vec<TreeEntry> = tree
        .commands()
        .iter()
        .map(Command::leaf)
        .filter(|leaf| leaf.path.as_str() == path || leaf.path.as_str().starts_with(&under))
        .map(|leaf| TreeEntry::new(leaf.path.clone(), leaf.description.clone()))
        .collect();
    if entries.is_empty() {
        let mut next_actions = nearest_names(tree, path, Some(Kind::Tree))?;
        if next_actions.is_empty() {
            next_actions.push(listing()?);
        }
        return Ok(refusal(
            args,
            Refusal::unknown_name(&Text::new(path)?),
            next_actions,
        ));
    }
    if args.contains_key("full") {
        return beside(args, FULL);
    }
    success(
        args,
        &Description::Tree(wire::Tree::new(entries)),
        Vec::new(),
    )
}

/// Returns what a success gives: `description` as the result, with `args` and `next_actions`.
pub(super) fn success(
    args: Map<String, Value>,
    description: &Description,
    next_actions: Vec<NextAction>,
) -> Ran {
    let result = serde_json::to_value(description)?;
    Ok((Outcome::Result { args, result }, next_actions))
}

/// Returns what a refusal gives, with the arguments it was given.
pub(super) fn refusal(
    args: Map<String, Value>,
    refusal: Refusal,
    next_actions: Vec<NextAction>,
) -> (Outcome, Vec<NextAction>) {
    let args = Some(args);
    (Outcome::Refusal { args, refusal }, next_actions)
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};
    use wire::Outcome;

    use super::{command, resolve};
    use crate::{Error, Tree, World};

    /// The words after `describe` become a key and a name, or a refusal gives the template
    /// back.
    ///
    /// Scenario: the leaf `describe` reading six sets of words: none; `tree`, a key alone
    /// that needs no name; `legal hold`, a name in two words; `word legal hold`, a key and
    /// that name; `word`, a key with no name; and one empty word.
    ///
    /// Expected behavior:
    /// - no words give no arguments;
    /// - `tree` gives the key `tree` alone;
    /// - `legal hold` gives the name `legal hold`;
    /// - `word legal hold` gives the key `word` and the name `legal hold`;
    /// - `word` and the empty word are each refused with details that hold the template
    ///   alone, `usage` as `munus describe [<key>] [<name>] [--full] [--version]`, asserted whole.
    #[test]
    fn the_words_become_a_key_and_a_name_or_the_template_is_given_back() {
        let leaf = command().unwrap().leaf().clone();
        let resolved = |words: &[&str]| {
            resolve(&leaf, words)
                .map(Value::Object)
                .map_err(|refusal| refusal.details().clone())
        };
        assert_eq!(resolved(&[]), Ok(json!({})));
        assert_eq!(resolved(&["tree"]), Ok(json!({ "key": "tree" })));
        assert_eq!(
            resolved(&["legal", "hold"]),
            Ok(json!({ "name": "legal hold" }))
        );
        assert_eq!(
            resolved(&["word", "legal", "hold"]),
            Ok(json!({ "key": "word", "name": "legal hold" }))
        );
        let mut template = Map::new();
        template.insert(
            "usage".to_owned(),
            json!("munus describe [<key>] [<name>] [--full] [--version]"),
        );
        assert_eq!(resolved(&["word"]), Err(template.clone()));
        assert_eq!(resolved(&[""]), Err(template));
    }

    /// The option `--version` is answered with the release that the program's host states, and
    /// takes no word beside it.
    ///
    /// Scenario: the program's tree in a world of the release `0.1.0`, where `describe` is run with
    /// `version` alone, with the key `tree` beside it, and with the name `grant` beside it; then
    /// the same tree in a world whose host states no release, where it is run with `version` alone.
    ///
    /// Expected behavior:
    /// - the first is answered `version`, `0.1.0`, asserted whole, and offers nothing;
    /// - the second and the third are each refused `invalid_usage`, with details asserted whole, the
    ///   template and the option `--version`, and offer `describe`'s help alone;
    /// - the last is a fault of the program, `Error::Unreleased`, which no refusal says.
    #[test]
    fn the_version_is_the_one_the_program_s_host_states_and_takes_no_word() {
        let describe = command().unwrap();
        let run = |tree: &Tree, args: Value| {
            let Value::Object(args) = args else {
                panic!("the arguments are an object");
            };
            (describe.runner())(tree, args)
        };
        let stated = crate::tree_in(World::none().releasing("0.1.0")).unwrap();
        let alone = json!({ "version": true });

        let answered = run(&stated, alone.clone()).unwrap();

        let result = json!({ "version": "0.1.0" });
        let args = alone.as_object().unwrap().clone();
        assert_eq!(answered, (Outcome::Result { args, result }, Vec::new()));
        for (beside, given) in [("key", "tree"), ("name", "grant")] {
            let mut args = alone.clone();
            args[beside] = json!(given);
            let (Outcome::Refusal { refusal, .. }, next) = run(&stated, args).unwrap() else {
                panic!("`--version` takes no {beside}");
            };
            assert_eq!(
                refusal.reason(),
                &wire::Open::Known(wire::Reason::InvalidUsage)
            );
            let details = json!({
                "usage": "munus describe [<key>] [<name>] [--full] [--version]",
                "option": "--version"
            });
            assert_eq!(Some(refusal.details()), details.as_object());
            assert_eq!(next, [crate::shell::help("describe").unwrap()]);
        }
        let unstated = run(&crate::tree().unwrap(), alone).unwrap_err();
        assert_eq!(unstated, Error::Unreleased);
        assert_eq!(unstated.refusal(), None);
    }

    /// A word is answered with its meaning and the section of the table of words.
    ///
    /// Scenario: a tree that holds the leaf `describe` alone, run on the words `legal hold`,
    /// a word of the table of words of §12.
    ///
    /// Expected behavior:
    /// - the outcome is a result;
    /// - the result's word is `legal hold`;
    /// - its section is `§12`;
    /// - its meaning begins `an owner's instruction`.
    #[test]
    fn a_word_is_answered_with_its_meaning_and_the_section_of_the_table() {
        let describe = command().unwrap();
        let tree = Tree::new(vec![describe.clone()]);
        let args = resolve(describe.leaf(), &["legal", "hold"]).unwrap();
        let (Outcome::Result { result, .. }, _) = (describe.runner())(&tree, args).unwrap() else {
            panic!("`legal hold` is a word");
        };
        assert_eq!(result["word"]["word"], "legal hold");
        assert_eq!(result["word"]["section"], "§12");
        assert!(
            result["word"]["meaning"]
                .as_str()
                .unwrap()
                .starts_with("an owner's instruction")
        );
    }
}
