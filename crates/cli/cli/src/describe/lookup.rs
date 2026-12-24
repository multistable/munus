// SPDX-License-Identifier: Apache-2.0
//! What a name names: the first thing it names in the order `Kind::ANSWERED`
//! declares, or the one of the kind its key names; and, when it names nothing,
//! the names near it, or the listing of the tree when none is.

use serde_json::{Map, Value};
use wire::{
    Code, CodeEntry, Description, NextAction, Reason, ReasonEntry, Refusal, Section, SettingEntry,
    Text, Word,
};

use super::events;
use super::kind::Kind;
use super::output;
use super::{PATH, refusal, success};
use crate::command::Ran;
use crate::words::{SECTION, WORDS};
use crate::{Command, Error, Tree, nearest, shell};

/// Answers `describe [<key>] <name>`: the first thing the name names, or the one of the kind its key names.
pub(super) fn lookup(tree: &Tree, args: Map<String, Value>, key: Option<Kind>, name: &str) -> Ran {
    let mut named = Vec::new();
    for kind in Kind::ANSWERED {
        if let Some(found) = described(tree, kind, name)? {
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
                | Kind::Setting => format!("Describe the {} of the same name", kind.key()),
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
    next_actions.extend(others);
    success(args, &description, next_actions)
}

/// Returns the description of what `name` names of `kind`, with the commands
/// that may follow it, or none when it names nothing of that kind.
fn described(
    tree: &Tree,
    kind: Kind,
    name: &str,
) -> Result<Option<(Description, Vec<NextAction>)>, Error> {
    let mut next_actions = Vec::new();
    let description = match kind {
        Kind::Leaf => {
            let Some(leaf) = tree.command(name).map(Command::leaf) else {
                return Ok(None);
            };
            for example in &leaf.examples {
                let run = format!("Run an example of `{name}`");
                next_actions.push(NextAction::new(example.clone(), Text::new(&run)?));
            }
            Description::Leaf(Box::new(leaf.clone()))
        }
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
        Kind::Setting => {
            let Some(entry) = tree
                .settings()
                .iter()
                .find(|setting| setting.name() == name)
            else {
                return Ok(None);
            };
            next_actions.push(NextAction::new(
                Text::new(&shell::line(["config", "show"]))?,
                Text::new("Show each setting's value and where it came from")?,
            ));
            Description::Setting(entry.clone())
        }
        Kind::Tree => return Ok(None),
    };
    Ok(Some((description, next_actions)))
}

/// Returns the description of the name an output holds, `name`, with the commands that describe
/// the names its places hold beside it: each member of a list it takes, and the key that holds a
/// member's list; or none when no place of it has a text.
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
mod tests {
    use wire::{
        Code, CodeEntry, Description, Outcome, OutputEntry, Path, Reason, ReasonEntry, Section,
        SettingEntry, Text, Word,
    };

    use super::Kind;
    use crate::describe::events::REGISTERED;
    use crate::describe::{command, resolve};
    use crate::{Command, Tree};

    /// Returns the tree of `describe`, with a leaf at each of `paths`.
    fn tree(paths: &[&str]) -> Tree {
        let describe = command().unwrap();
        let mut commands = vec![describe.clone()];
        for path in paths {
            let mut leaf = describe.leaf().clone();
            leaf.path = Path::new(path).unwrap();
            commands.push(Command::new(leaf, describe.resolver(), describe.runner()));
        }
        Tree::new(commands)
    }

    /// Returns the entry of the setting `name`, with a text of its own for each field it holds.
    fn setting(name: &str) -> SettingEntry {
        let text = |text: &str| Text::new(text).unwrap();
        SettingEntry::new(
            text(name),
            text("a value"),
            text("What it says."),
            text("MUNUS_X"),
        )
    }

    /// Returns the entry of `listen.port`, with its default and its option.
    fn port() -> SettingEntry {
        setting("listen.port")
            .defaulting(Some(Text::new("7117").unwrap()), None)
            .on_the_line(Some(Text::new("--port").unwrap()))
    }

    /// Returns what `describe` answers to `words` on `tree`: the result's one key or the refusal's reason, and the next commands.
    fn answered(tree: &Tree, words: &[&str]) -> (String, Vec<String>) {
        let describe = tree.command("describe").unwrap();
        let args = resolve(describe.leaf(), words).unwrap();
        let (outcome, next_actions) = (describe.runner())(tree, args).unwrap();
        let next = next_actions
            .iter()
            .map(|next| next.command.to_string())
            .collect();
        match outcome {
            Outcome::Result { result, .. } => (
                result.as_object().unwrap().keys().next().unwrap().clone(),
                next,
            ),
            Outcome::Refusal { refusal, .. } => (
                serde_json::to_value(refusal.reason())
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned(),
                next,
            ),
        }
    }

    /// Each kind's key is the one key its description carries on the wire.
    ///
    /// Scenario: the eight kinds of what a name names, each with a description of its kind:
    /// the leaf `describe`, an empty tree, the word `grant` of §12, the reason `timed_out`,
    /// the code `usage`, the event `log.dropped`, the setting `listen.port` and the name
    /// `ending`, which an output holds.
    ///
    /// Expected behavior:
    /// - the kinds' keys, in order, are `Description::KEYS`;
    /// - each description, written as JSON, is an object whose one key is its kind's key.
    #[test]
    fn each_key_is_the_one_its_description_carries_on_the_wire() {
        let text = |text: &str| Text::new(text).unwrap();
        let leaf = Box::new(command().unwrap().leaf().clone());
        let word = Word::new(text("grant"), text("a power"), Section::new("§12").unwrap());
        let described = [
            (Kind::Leaf, Description::Leaf(leaf)),
            (Kind::Tree, Description::Tree(wire::Tree::new(Vec::new()))),
            (Kind::Word, Description::Word(word)),
            (
                Kind::Reason,
                Description::Reason(ReasonEntry::from(Reason::TimedOut)),
            ),
            (Kind::Code, Description::Code(CodeEntry::from(Code::Usage))),
            (
                Kind::Event,
                Description::Event(super::events::entry("log.dropped").unwrap().unwrap()),
            ),
            (Kind::Setting, Description::Setting(port())),
            (
                Kind::Output,
                Description::Output(OutputEntry::new(text("ending"), Vec::new())),
            ),
        ];
        let keys: Vec<&str> = described.iter().map(|(kind, _)| kind.key()).collect();
        assert_eq!(keys, Description::KEYS);
        for (kind, description) in described {
            let value = serde_json::to_value(description).unwrap();
            assert_eq!(
                value.as_object().unwrap().keys().collect::<Vec<_>>(),
                [kind.key()]
            );
        }
    }

    /// The next actions that describe the reasons of the code `refused`, in the registry's order.
    fn reasons_of_refused() -> Vec<String> {
        [
            "id_conflict",
            "pair",
            "turn_ended",
            "repeat",
            "not_holder",
            "not_custodian",
            "not_owed",
            "no_such_turn",
            "not_held",
            "fetch_unnamed",
            "built_in",
            "closed",
            "not_eligible",
            "undeclared",
            "no_power",
            "chartered",
            "limit_chartered",
            "superseded",
            "rate",
            "burst",
            "hops",
            "cap",
            "share",
            "selection_cap",
            "full",
            "gated",
            "taken",
            "revoked",
            "one_copy_each",
            "not_a_registration",
            "capacity_ended",
            "no_such_fact",
            "no_change",
            "no_offer",
            "cancel_the_root",
            "not_set_aside",
            "answer_a_copy",
            "not_an_ask",
            "not_asked",
            "not_distinct",
            "turn_unnamed",
            "not_fetched",
            "parent_unnamed",
            "over_budget",
            "overrun",
            "undeclared_meter",
            "plan_digest",
            "plan_ended",
        ]
        .map(|reason| format!("munus describe reason {reason}"))
        .to_vec()
    }

    /// A name is answered as a leaf, then a reason, then a code, then a word.
    ///
    /// Scenario: a tree that holds the leaf `describe` alone, asked through `describe` for
    /// `describe`, a leaf; `timed_out`, a reason; `refused`, a code; `grant`, a word of §12;
    /// and for no name at all.
    ///
    /// Expected behavior:
    /// - `describe` is described as a leaf;
    /// - `timed_out` is described as a reason, and its one next action is
    ///   `munus describe code transient`;
    /// - `refused` is described as a code, and its next actions describe its 48 reasons, in the
    ///   registry's order: `id_conflict`, `pair`, `turn_ended`, `repeat`, `not_holder`,
    ///   `not_custodian`, `not_owed`, `no_such_turn`, `not_held`, `fetch_unnamed`, `built_in`,
    ///   `closed`, `not_eligible`, `undeclared`, `no_power`, `chartered`, `limit_chartered`,
    ///   `superseded`, then the
    ///   guards' and the other refusals of an act the kernel gives, from `rate` to
    ///   `undeclared_meter`, then an apply's `plan_digest` and `plan_ended`;
    /// - `grant` is described as a word, with no next action;
    /// - no name is answered with the tree.
    #[test]
    fn a_name_is_answered_as_a_leaf_then_a_reason_then_a_code_then_a_word() {
        let tree = tree(&[]);
        assert_eq!(answered(&tree, &["describe"]).0, "leaf");
        assert_eq!(
            answered(&tree, &["timed_out"]),
            (
                "reason".to_owned(),
                vec!["munus describe code transient".to_owned()]
            )
        );
        assert_eq!(
            answered(&tree, &["refused"]),
            ("code".to_owned(), reasons_of_refused())
        );
        assert_eq!(answered(&tree, &["grant"]), ("word".to_owned(), Vec::new()));
        assert_eq!(answered(&tree, &[]).0, "tree");
    }

    /// A name of two things is answered as the first, with the literal command for the other.
    ///
    /// Scenario: a tree that holds `describe` and two more leaves at the paths `grant`, also
    /// a word, and `refused`, also a code; each name asked with no key, and again with the
    /// key of the thing it names second.
    ///
    /// Expected behavior:
    /// - `grant` is described as a leaf, and its last next action is
    ///   `munus describe word grant`;
    /// - `word grant` is described as a word, and its one next action is
    ///   `munus describe leaf grant`;
    /// - `refused` is described as a leaf, and its last next action is
    ///   `munus describe code refused`;
    /// - `code refused` is described as a code, and its next actions describe its 48 reasons,
    ///   then `munus describe leaf refused`.
    #[test]
    fn a_name_of_two_things_answers_the_first_and_gives_the_command_for_the_other() {
        let tree = tree(&["grant", "refused"]);
        let (key, next) = answered(&tree, &["grant"]);
        assert_eq!(
            (key.as_str(), next.last().map(String::as_str)),
            ("leaf", Some("munus describe word grant"))
        );
        let (key, next) = answered(&tree, &["word", "grant"]);
        assert_eq!(
            (key.as_str(), next),
            ("word", vec!["munus describe leaf grant".to_owned()])
        );
        let (key, next) = answered(&tree, &["refused"]);
        assert_eq!(
            (key.as_str(), next.last().map(String::as_str)),
            ("leaf", Some("munus describe code refused"))
        );
        let mut next = reasons_of_refused();
        next.push("munus describe leaf refused".to_owned());
        assert_eq!(
            answered(&tree, &["code", "refused"]),
            ("code".to_owned(), next)
        );
    }

    /// A name that names nothing is offered the names near it, or the listing when none is
    /// near.
    ///
    /// Scenario: a tree that holds the leaf `describe` alone, asked through `describe` for
    /// names that name nothing: `refsued`, near the code `refused`; `seat`, near the word
    /// `seam`; `zzzzqqqqxxxx`, near nothing; under the key `word`, `zzzzqqqq`, near nothing;
    /// under the key `code`, `grant`, a word; and under the key `tree`, `descibe`, near the
    /// path `describe`. A name is near within the command line's own bound of nearness, a
    /// third of its length and never less than 1.
    ///
    /// Expected behavior:
    /// - each is refused `unknown_name`;
    /// - `refsued`'s one next action is `munus describe refused`;
    /// - `seat`'s one next action is `munus describe seam`;
    /// - `zzzzqqqqxxxx`'s and `word zzzzqqqq`'s one next action is the listing,
    ///   `munus describe`;
    /// - `code grant`'s first next action is `munus describe word grant`;
    /// - `tree descibe`'s one next action is `munus describe tree describe`.
    #[test]
    fn a_name_that_names_nothing_is_offered_the_names_near_it_or_the_listing() {
        let tree = tree(&[]);
        assert_eq!(
            answered(&tree, &["refsued"]),
            (
                "unknown_name".to_owned(),
                vec!["munus describe refused".to_owned()]
            )
        );
        assert_eq!(
            answered(&tree, &["seat"]),
            (
                "unknown_name".to_owned(),
                vec!["munus describe seam".to_owned()]
            )
        );
        assert_eq!(
            answered(&tree, &["zzzzqqqqxxxx"]),
            ("unknown_name".to_owned(), vec!["munus describe".to_owned()])
        );
        assert_eq!(
            answered(&tree, &["word", "zzzzqqqq"]),
            ("unknown_name".to_owned(), vec!["munus describe".to_owned()])
        );
        let (reason, next) = answered(&tree, &["code", "grant"]);
        assert_eq!(
            (reason.as_str(), next.first().map(String::as_str)),
            ("unknown_name", Some("munus describe word grant"))
        );
        let (reason, next) = answered(&tree, &["tree", "descibe"]);
        assert_eq!(
            (reason.as_str(), next),
            (
                "unknown_name",
                vec!["munus describe tree describe".to_owned()]
            )
        );
    }

    /// Every name of the log is answered as an event, with the events its meaning names next.
    ///
    /// Scenario: a tree that holds the leaf `describe` alone, asked through `describe` for each
    /// name of the log's registry under the key `event`; for `task.ended` with no key; and for
    /// `act.landd`, near `act.landed`, under the key `event`.
    ///
    /// Expected behavior:
    /// - each name of the log is described as an event;
    /// - `task.ended` with no key is described as an event, and its one next action is
    ///   `munus describe event act.landed`, the event its meaning names;
    /// - `event act.landd` is refused `unknown_name`, and its one next action is
    ///   `munus describe event act.landed`.
    #[test]
    fn every_name_of_the_log_is_answered_as_an_event() {
        let tree = tree(&[]);
        for registered in &REGISTERED {
            let name = registered.name;
            assert_eq!(answered(&tree, &["event", name]).0, "event", "{name}");
        }
        assert_eq!(
            answered(&tree, &["task.ended"]),
            (
                "event".to_owned(),
                vec!["munus describe event act.landed".to_owned()]
            )
        );
        assert_eq!(
            answered(&tree, &["event", "act.landd"]),
            (
                "unknown_name".to_owned(),
                vec!["munus describe event act.landed".to_owned()]
            )
        );
    }

    /// A setting the tree describes is answered under its key and with none, after an event and a
    /// word, and an event offers each setting its meaning names.
    ///
    /// Scenario: a tree that holds the leaf `describe` alone and describes `listen.port`,
    /// `doors.allow`, `doors.token` and `owner`, asked for `setting listen.port`; `listen.port`
    /// and `owner`, a word too, with no key; `setting listen.prot`, near `listen.port`; and
    /// `event bell.refused`, whose meaning names `doors.allow` and `doors.token`; and a tree that
    /// describes no setting, asked for `setting listen.port`.
    ///
    /// Expected behavior:
    /// - `listen.port` is described as a setting, with a key and with none, and its one next action
    ///   is `munus config show`;
    /// - `owner` is described as the word, its next actions `munus describe setting owner`, then
    ///   `munus describe output owner`, since an output holds it too;
    /// - `setting listen.prot` is refused `unknown_name`, its one next action
    ///   `munus describe setting listen.port`;
    /// - `event bell.refused` is described as an event, its next actions
    ///   `munus describe setting doors.allow`, then `munus describe setting doors.token`;
    /// - the tree that describes no setting refuses `setting listen.port` `unknown_name`.
    #[test]
    fn a_setting_is_answered_and_an_event_offers_the_settings_it_names() {
        let bare = tree(&[]);
        let tree = bare.clone().describing(vec![
            port(),
            setting("doors.allow"),
            setting("doors.token"),
            setting("owner"),
        ]);
        let shown = ("setting".to_owned(), vec!["munus config show".to_owned()]);

        assert_eq!(answered(&tree, &["setting", "listen.port"]), shown);
        assert_eq!(answered(&tree, &["listen.port"]), shown);
        assert_eq!(
            answered(&tree, &["owner"]),
            (
                "word".to_owned(),
                vec![
                    "munus describe setting owner".to_owned(),
                    "munus describe output owner".to_owned()
                ]
            )
        );
        assert_eq!(
            answered(&tree, &["setting", "listen.prot"]),
            (
                "unknown_name".to_owned(),
                vec!["munus describe setting listen.port".to_owned()]
            )
        );
        assert_eq!(
            answered(&tree, &["event", "bell.refused"]),
            (
                "event".to_owned(),
                vec![
                    "munus describe setting doors.allow".to_owned(),
                    "munus describe setting doors.token".to_owned()
                ]
            )
        );
        assert_eq!(
            answered(&bare, &["setting", "listen.port"]).0,
            "unknown_name"
        );
    }

    /// A name an output holds is answered under its key and with none, last, and offers the names
    /// its places hold beside it; a reason asked under it is refused, offering the reason.
    ///
    /// Scenario: the program's tree, asked for `output ending`; `ending` with no key; `output
    /// failed`, a member of the list `detail` takes; `card` with no key, a leaf's path and a name
    /// an output holds; `output endng`, near `ending`; and `output unknown_name`, a reason.
    ///
    /// Expected behavior:
    /// - `ending` is described as an output's name, with a key and with none, and its next actions
    ///   are `munus describe output completed`, `canceled`, `expired`, then `word`, the key whose
    ///   list holds `ending`;
    /// - `failed` is described as an output's name, its one next action
    ///   `munus describe output detail`;
    /// - `card` is described as the leaf, and offers `munus describe output card`;
    /// - `output endng` is refused `unknown_name`, offering `munus describe output ending`;
    /// - `output unknown_name` is refused `unknown_name`, its one next action
    ///   `munus describe reason unknown_name`.
    #[test]
    fn a_name_an_output_holds_is_answered_and_offers_the_names_beside_it() {
        let tree = crate::tree().unwrap();
        let offered = |names: &[&str]| -> Vec<String> {
            (names.iter())
                .map(|name| format!("munus describe output {name}"))
                .collect()
        };
        let ending = (
            "output".to_owned(),
            offered(&["completed", "canceled", "expired", "word"]),
        );

        assert_eq!(answered(&tree, &["output", "ending"]), ending);
        assert_eq!(answered(&tree, &["ending"]), ending);
        assert_eq!(
            answered(&tree, &["output", "failed"]),
            ("output".to_owned(), offered(&["detail"]))
        );
        let (key, next) = answered(&tree, &["card"]);
        assert_eq!(key, "leaf");
        assert!(
            next.contains(&"munus describe output card".to_owned()),
            "{next:?}"
        );
        assert_eq!(
            answered(&tree, &["output", "endng"]),
            ("unknown_name".to_owned(), offered(&["ending"]))
        );
        assert_eq!(
            answered(&tree, &["output", "unknown_name"]),
            (
                "unknown_name".to_owned(),
                vec!["munus describe reason unknown_name".to_owned()]
            )
        );
    }
}
