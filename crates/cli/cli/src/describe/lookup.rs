// SPDX-License-Identifier: Apache-2.0
//! What a name names: the first thing it names in the order `Kind::ANSWERED`
//! declares, or the one of the kind its key names; and, when it names nothing,
//! the names near it, or the listing of the tree when none is. A leaf is described short, or whole
//! with `--full`, which is refused beside the name of anything else.

use serde_json::{Map, Value};
use wire::{
    Code, CodeEntry, Description, NextAction, Reason, ReasonEntry, Refusal, Section, SettingEntry,
    Text, Word,
};

use super::events;
use super::kind::Kind;
use super::output;
use super::{FULL, PATH, beside, refusal, success};
use crate::command::Ran;
use crate::words::{SECTION, WORDS};
use crate::{Command, Error, Tree, nearest, shell};

/// How much of a leaf its description gives.
#[derive(Clone, Copy)]
enum Extent {
    /// What [`Leaf::short`](wire::Leaf::short) keeps.
    Short,
    /// All that the leaf declares, as `--full` asks.
    Whole,
}

/// Answers `describe [<key>] <name>`: the first thing the name names, or the one of the kind its key
/// names; or refuses `--full` beside a name that is answered as no leaf.
pub(super) fn lookup(tree: &Tree, args: Map<String, Value>, key: Option<Kind>, name: &str) -> Ran {
    let extent = if args.contains_key("full") {
        Extent::Whole
    } else {
        Extent::Short
    };
    let mut named = Vec::new();
    for kind in Kind::ANSWERED {
        if let Some(found) = described(tree, kind, name, extent)? {
            named.push((kind, found));
        }
    }
    let chosen = key.map_or(named.first().map(|(kind, _)| *kind), |key| {
        named.iter().any(|(kind, _)| *kind == key).then_some(key)
    });
    let mut others = Vec::new();
    for (kind, _) in named.iter().filter(|(kind, _)| Some(*kind) != chosen) {
        others.push(NextAction::new(
            Text::new(&shell::line([PATH, kind.key(), name]))?,
            Text::new(&match kind {
                Kind::Output => "Describe where an output holds the same name".to_owned(),
                Kind::Leaf
                | Kind::Tree
                | Kind::Word
                | Kind::Reason
                | Kind::Code
                | Kind::Event
                | Kind::Setting
                | Kind::Skill => format!("Describe the {} of the same name", kind.key()),
            })?,
        ));
    }
    let Some((_, (description, mut next_actions))) =
        named.into_iter().find(|(kind, _)| Some(*kind) == chosen)
    else {
        others.extend(nearest_names(tree, name, key)?);
        if others.is_empty() {
            others.push(listing()?);
        }
        return Ok(refusal(
            args,
            Refusal::unknown_name(&Text::new(name)?),
            others,
        ));
    };
    match (extent, chosen) {
        (Extent::Short, _) | (Extent::Whole, Some(Kind::Leaf)) => {}
        (Extent::Whole, _) => return beside(args, FULL),
    }
    next_actions.extend(others);
    success(args, &description, next_actions)
}

/// Returns the description of what `name` names of `kind`, with the commands
/// that may follow it, or none when it names nothing of that kind. `extent`
/// says how much of a leaf it gives.
fn described(
    tree: &Tree,
    kind: Kind,
    name: &str,
    extent: Extent,
) -> Result<Option<(Description, Vec<NextAction>)>, Error> {
    let mut next_actions = Vec::new();
    let description = match kind {
        Kind::Leaf => return leaf_described(tree, name, extent),
        Kind::Reason => {
            let Some(reason) = Reason::ALL.iter().find(|reason| reason.name() == name) else {
                return Ok(None);
            };
            next_actions.push(NextAction::new(
                Text::new(&shell::line([PATH, Kind::Code.key(), reason.code().name()]))?,
                Text::new("Describe the code of this reason")?,
            ));
            Description::Reason(ReasonEntry::from(*reason).paged())
        }
        Kind::Code => {
            let Some(code) = Code::ALL.into_iter().find(|code| code.name() == name) else {
                return Ok(None);
            };
            for reason in Reason::ALL.iter().filter(|reason| reason.code() == code) {
                next_actions.push(NextAction::new(
                    Text::new(&shell::line([PATH, Kind::Reason.key(), reason.name()]))?,
                    Text::new("Describe a reason of this code")?,
                ));
            }
            Description::Code(CodeEntry::from(code))
        }
        Kind::Word => {
            let Some((word, meaning)) = WORDS.iter().find(|(word, _)| *word == name) else {
                return Ok(None);
            };
            let section = Section::new(SECTION)?;
            Description::Word(Word::new(Text::new(word)?, Text::new(meaning)?, section))
        }
        Kind::Event => {
            let Some(entry) = events::entry(name)? else {
                return Ok(None);
            };
            for other in events::named_by(name) {
                next_actions.push(NextAction::new(
                    Text::new(&shell::line([PATH, Kind::Event.key(), other]))?,
                    Text::new("Describe the event its meaning names")?,
                ));
            }
            let named = |setting: &&SettingEntry| {
                (entry.meaning()).contains(&format!("`{}`", setting.name()))
            };
            for setting in tree.settings().iter().filter(named) {
                next_actions.push(NextAction::new(
                    Text::new(&shell::line([PATH, Kind::Setting.key(), setting.name()]))?,
                    Text::new("Describe the setting its meaning names")?,
                ));
            }
            Description::Event(entry)
        }
        Kind::Output => return output_described(tree, name),
        Kind::Setting => return setting_described(tree, name),
        Kind::Skill => return Ok(skill_described(tree, name)),
        Kind::Tree => return Ok(None),
    };
    Ok(Some((description, next_actions)))
}

/// Returns the description of the leaf at `path`, with the commands that run each example it shows
/// and, where it is short, the command that gives it whole; or none when the tree has no such leaf.
fn leaf_described(
    tree: &Tree,
    path: &str,
    extent: Extent,
) -> Result<Option<(Description, Vec<NextAction>)>, Error> {
    let Some(declared) = tree.command(path).map(Command::leaf) else {
        return Ok(None);
    };
    let leaf = match extent {
        Extent::Short => declared.short(),
        Extent::Whole => declared.clone(),
    };
    let mut next_actions = Vec::new();
    for example in &leaf.examples {
        let run = format!("Run an example of `{path}`");
        next_actions.push(NextAction::new(example.clone(), Text::new(&run)?));
    }
    if let Extent::Short = extent {
        let words = [PATH].into_iter().chain(path.split(' ')).chain([FULL]);
        next_actions.push(NextAction::new(
            Text::new(&shell::line(words))?,
            Text::new(&format!(
                "Describe the whole of `{path}`: also its schemas, every example, each refusal with its fix, and its time limit"
            ))?,
        ));
    }
    Ok(Some((Description::Leaf(Box::new(leaf)), next_actions)))
}

/// Returns the description of the setting `name`, with the command that shows each setting's
/// value, or none when the tree describes no setting of that name.
fn setting_described(
    tree: &Tree,
    name: &str,
) -> Result<Option<(Description, Vec<NextAction>)>, Error> {
    let Some(entry) = tree
        .settings()
        .iter()
        .find(|setting| setting.name() == name)
    else {
        return Ok(None);
    };
    let shown = NextAction::new(
        Text::new(&shell::line(["config", "show"]))?,
        Text::new("Show each setting's value and where it came from")?,
    );
    Ok(Some((Description::Setting(entry.clone()), vec![shown])))
}

/// Returns the description of the skill `name`, which no command follows, or none when the tree
/// carries no skill of that name.
fn skill_described(tree: &Tree, name: &str) -> Option<(Description, Vec<NextAction>)> {
    let entry = tree.skills().iter().find(|skill| skill.name() == name)?;
    Some((Description::Skill(entry.clone()), Vec::new()))
}

/// Returns the description of the name an output holds, `name`, with the commands that describe
/// the names its places hold beside it: each member of a list it takes, and the key that holds a
/// member's list; or none when no output holds it.
fn output_described(
    tree: &Tree,
    name: &str,
) -> Result<Option<(Description, Vec<NextAction>)>, Error> {
    let Some((entry, related)) = output::entry(tree, name)? else {
        return Ok(None);
    };
    let mut next_actions = Vec::new();
    for other in related {
        next_actions.push(NextAction::new(
            Text::new(&shell::line([PATH, Kind::Output.key(), &other]))?,
            Text::new("Describe a name its places hold beside it")?,
        ));
    }
    Ok(Some((Description::Output(entry), next_actions)))
}

/// Returns the next action that lists every command of the tree.
pub(super) fn listing() -> Result<NextAction, Error> {
    Ok(NextAction::new(
        Text::new(&shell::line([PATH]))?,
        Text::new("List every command of the tree")?,
    ))
}

/// Returns the commands that describe the names near `name`, among those of
/// `key`'s kind, or of every kind; none when none is near.
pub(super) fn nearest_names(
    tree: &Tree,
    name: &str,
    key: Option<Kind>,
) -> Result<Vec<NextAction>, Error> {
    let kinds: Vec<Kind> = key.map_or(Kind::ANSWERED.to_vec(), |key| vec![key]);
    let mut names = Vec::new();
    for kind in &kinds {
        names.extend(kind.names(tree)?);
    }
    let candidates: Vec<&str> = names.iter().map(AsRef::as_ref).collect();
    let mut next_actions = Vec::new();
    for found in nearest::nearest(name, candidates) {
        let line = match key {
            Some(kind) => shell::line([PATH, kind.key(), found]),
            None => shell::line([PATH, found]),
        };
        next_actions.push(NextAction::new(
            Text::new(&line)?,
            Text::new(&format!("Describe `{found}`, a name near the one asked"))?,
        ));
    }
    Ok(next_actions)
}

#[cfg(test)]
mod tests;
