// SPDX-License-Identifier: Apache-2.0
//! The leaf `describe`: everything a reader meets, each as the wire's
//! description gives it.
//!
//! With no name it gives the tree, with each skill the program carries. A name is answered with the first thing it
//! names, in the order `Kind::ANSWERED` declares. When the name names
//! more than one thing, the next actions give the literal command for each
//! other one, and a first word that is the key of a description (`leaf`,
//! `tree`, `word`, `reason`, `code`, `event`, `setting`, `output`, `skill`) says which is meant:
//! `describe word grant`. The key `version` takes no name: it gives the program's own version,
//! as `munus --version` does. A name that names nothing is refused
//! `unknown_name`, with the names near it as next actions, or, where none is
//! near, the listing of the tree, `munus describe`. A name holds at most
//! [`ARGUMENT`](crate::bound::ARGUMENT) characters, which its declaration
//! states, so that the reader refuses a longer one before any search.

pub mod events;
mod kind;
mod lookup;
mod output;
pub(crate) mod skills;
pub(crate) mod told;

use std::num::NonZeroU32;

use kind::Kind;
use lookup::{listing, lookup, nearest_names, version};
use serde_json::{Map, Value, json};
use wire::{
    Description, Effect, Leaf, NextAction, Outcome, Path, Reason, Refusal, SkillEntry, Text,
    TreeEntry,
};

use crate::bound::ARGUMENT;
use crate::command::Ran;
use crate::{Command, Error, Tree, shell};

/// The leaf's path.
pub(crate) const PATH: &str = "describe";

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
            "Describes a command, a reason, a code, a word of the specification, an event of the log, a setting, a name an output holds, a skill or the program's version.",
        )?,
        Text::new("munus describe [<key>] [<name>]")?,
        Effect::Read,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(json!({
        "type": "object",
        "properties": {
            "key": {
                "description": "What the name is meant to name, when it names more than one thing; `tree` alone gives the tree, and `version`, which takes no name, the program's own version.",
                "enum": Description::KEYS
            },
            "name": {
                "description": "A path of the tree, a reason, a code, a word, an event of the log, a setting, a name an output holds or a skill; its words may be given apart.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT
            }
        },
        "additionalProperties": false
    }))?;
    leaf.result = serde_json::from_str(wire::DESCRIPTION_SCHEMA)?;
    for example in [
        "munus describe",
        "munus describe describe",
        "munus describe unknown_name",
        "munus describe word grant",
        "munus describe event act.refused",
        "munus describe setting store.data",
        "munus describe output fix",
        "munus describe version",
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
        (Some(Kind::Tree | Kind::Version), true) => Ok(args),
        (Some(Kind::Version), false) | (Some(_) | None, true) => {
            Err(Box::new(Refusal::invalid_usage(&leaf.template)))
        }
        (Some(_) | None, false) => {
            args.insert("name".to_owned(), Value::from(name));
            Ok(args)
        }
    }
}

/// Answers `args` on `tree`. With no name it gives the tree, or the version where its key asks for
/// it, since `resolve` refuses any other key with no name.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let key = args
        .get("key")
        .and_then(Value::as_str)
        .and_then(Kind::named);
    let name = args.get("name").and_then(Value::as_str).map(str::to_owned);
    match (key, name) {
        (Some(Kind::Version), _) => version(tree, args),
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
            success(args, &description, each_leaf(tree)?)
        }
        (Some(Kind::Tree), Some(path)) => subtree(tree, args, &path),
        (key, Some(name)) => lookup(tree, args, key, &name),
    }
}

/// Returns, for each leaf of `tree`, the command that describes it.
fn each_leaf(tree: &Tree) -> Result<Vec<NextAction>, Error> {
    let mut next_actions = Vec::new();
    for command in tree.commands() {
        let path = command.leaf().path.as_str();
        next_actions.push(NextAction::new(
            Text::new(&shell::line([PATH].into_iter().chain(path.split(' '))))?,
            Text::new(&format!(
                "Describe `{path}`: its form, its options and its refusals"
            ))?,
        ));
    }
    Ok(next_actions)
}

/// Answers `describe tree <path>`: the leaves at or under `path`.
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
    use crate::Tree;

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
    ///   alone, `usage` as `munus describe [<key>] [<name>]`, asserted whole.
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
        template.insert("usage".to_owned(), json!("munus describe [<key>] [<name>]"));
        assert_eq!(resolved(&["word"]), Err(template.clone()));
        assert_eq!(resolved(&[""]), Err(template));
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
