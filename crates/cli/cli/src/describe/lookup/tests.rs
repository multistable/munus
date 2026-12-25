// SPDX-License-Identifier: Apache-2.0
//! The lookup of a name: each kind answered under its key and in order with none, the same-name
//! offers, and the nearest names offered for a name that names nothing.

use wire::{
    Code, CodeEntry, Description, Outcome, OutputEntry, Path, Reason, ReasonEntry, Section,
    SettingEntry, SkillEntry, Text, Word,
};

use super::Kind;
use crate::describe::events::REGISTERED;
use crate::describe::{command, resolve};
use crate::{Command, Tree, World};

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

/// Returns the entry of the skill `name`, with a description and a text of its own.
fn skill(name: &str) -> SkillEntry {
    let text = |text: &str| Text::new(text).unwrap();
    SkillEntry::new(text(name), text("Does a thing."), text("# A skill\n"))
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
/// Scenario: the ten kinds of what a key names, each with a description of its kind:
/// the leaf `describe`, an empty tree, the word `grant` of §12, the reason `timed_out`,
/// the code `usage`, the event `log.dropped`, the setting `listen.port`, the name
/// `ending`, which an output holds, the skill `a-skill`, and the version `0.1.0`.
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
        (Kind::Skill, Description::Skill(skill("a-skill"))),
        (Kind::Version, Description::Version(text("0.1.0"))),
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
/// failed`, a member of the lists `detail` and a check's `state` take; `card` with no key, a leaf's path and a name
/// an output holds; `output endng`, near `ending`; and `output unknown_name`, a reason.
///
/// Expected behavior:
/// - `ending` is described as an output's name, with a key and with none, and its next actions
///   are `munus describe output completed`, `refused`, `canceled`, `expired`, then `word`, the
///   key whose list holds `ending`;
/// - `failed` is described as an output's name, its next actions
///   `munus describe output state`, then `munus describe output detail`;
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
        offered(&["completed", "refused", "canceled", "expired", "word"]),
    );

    assert_eq!(answered(&tree, &["output", "ending"]), ending);
    assert_eq!(answered(&tree, &["ending"]), ending);
    assert_eq!(
        answered(&tree, &["output", "failed"]),
        ("output".to_owned(), offered(&["state", "detail"]))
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

/// A skill is answered under its key and with none, and a skill's name that is another kind's
/// name answers as that kind, offering the skill.
///
/// Scenario: a tree that carries three skills, `a-skill`, `describe`, a leaf's path, and
/// `timed_out`, a reason; asked for `skill a-skill`, `a-skill`, `describe`, `skill describe`,
/// `timed_out`, and `skill a-skil`, near `a-skill`; and the same tree carrying none, asked for
/// `skill a-skill`.
///
/// Expected behavior:
/// - `a-skill` is described as a skill, with its key and with none;
/// - `describe` is described as the leaf, and offers `munus describe skill describe`;
///   `skill describe` is described as the skill;
/// - `timed_out` is described as the reason, and offers `munus describe skill timed_out`;
/// - `skill a-skil` is refused `unknown_name`, its one next action `munus describe skill a-skill`;
/// - the tree that carries none refuses `skill a-skill` `unknown_name`.
#[test]
fn a_skill_is_answered_and_a_skill_s_name_never_shadows_another_kind_s() {
    let bare = tree(&[]);
    let tree = (bare.clone()).carrying(vec![
        skill("a-skill"),
        skill("describe"),
        skill("timed_out"),
    ]);

    assert_eq!(
        answered(&tree, &["skill", "a-skill"]),
        ("skill".to_owned(), Vec::new())
    );
    assert_eq!(
        answered(&tree, &["a-skill"]),
        ("skill".to_owned(), Vec::new())
    );
    let (key, next) = answered(&tree, &["describe"]);
    assert_eq!(key, "leaf");
    assert!(
        next.contains(&"munus describe skill describe".to_owned()),
        "{next:?}"
    );
    assert_eq!(answered(&tree, &["skill", "describe"]).0, "skill");
    let (key, next) = answered(&tree, &["timed_out"]);
    assert_eq!(key, "reason");
    assert_eq!(
        next.last().map(String::as_str),
        Some("munus describe skill timed_out")
    );
    assert_eq!(
        answered(&tree, &["skill", "a-skil"]),
        (
            "unknown_name".to_owned(),
            vec!["munus describe skill a-skill".to_owned()]
        )
    );
    assert_eq!(answered(&bare, &["skill", "a-skill"]).0, "unknown_name");
}

/// No name the program answers today is answered otherwise for the skills it carries: a skill is
/// tried after every other kind and offered beside it only where it shares its name, so no name
/// of another kind is a skill's, and none begins with the key `skill`, which the line would now
/// read as that key. The key itself is a name `describe`'s result holds, which
/// `describe output skill` answers, and no name answered before it was one.
///
/// Scenario: the program's tree, and every name of every kind but the skill that it holds.
///
/// Expected behavior:
/// - the tree carries one skill, `operating-munus`;
/// - no name is a skill's name, and none but the output's `skill` has `skill` as its first
///   word.
#[test]
fn no_name_of_another_kind_is_a_skill_s_or_begins_with_its_key() {
    let tree = crate::tree().unwrap();
    let skills: Vec<&str> = tree.skills().iter().map(SkillEntry::name).collect();
    assert_eq!(skills, ["operating-munus"]);

    for kind in Kind::ANSWERED
        .into_iter()
        .filter(|kind| *kind != Kind::Skill)
    {
        for name in kind.names(&tree).unwrap() {
            assert!(
                !skills.contains(&name.as_ref()),
                "`{name}`, a {}",
                kind.key()
            );
            let key = kind == Kind::Output && name == Description::SKILL;
            let first = name.split(' ').next();
            assert!(
                key || first != Some(Description::SKILL),
                "`{name}`, a {}",
                kind.key()
            );
        }
    }
}

/// The key `version` gives the release the program's host states, and offers what else has its
/// name; it takes no name, and names nothing where no host states a release.
///
/// Scenario: the program's tree in a world of the release `0.1.0`, asked for `version`; the same
/// tree in a world of no release, asked for the same; and the words `version grant`.
///
/// Expected behavior:
/// - the first is answered `version`, `0.1.0`, asserted whole, and offers
///   `munus describe output version`, since outputs hold that name;
/// - the second is refused `unknown_name`, and offers the same command, then the listing;
/// - `version grant` is refused `invalid_usage`.
#[test]
fn the_version_is_the_one_the_program_s_host_states() {
    let stated = crate::tree_in(World::none().releasing("0.1.0")).unwrap();
    let unstated = crate::tree().unwrap();
    let describe = stated.command("describe").unwrap();
    let args = resolve(describe.leaf(), &["version"]).unwrap();

    let (outcome, _) = (describe.runner())(&stated, args).unwrap();

    let Outcome::Result { result, .. } = outcome else {
        panic!("`version` is answered where a release is stated");
    };
    assert_eq!(result, serde_json::json!({ "version": "0.1.0" }));
    let output = "munus describe output version".to_owned();
    assert_eq!(
        answered(&stated, &["version"]),
        ("version".to_owned(), vec![output.clone()])
    );
    assert_eq!(
        answered(&unstated, &["version"]),
        (
            "unknown_name".to_owned(),
            vec![output, "munus describe".to_owned()]
        )
    );
    let named = resolve(describe.leaf(), &["version", "grant"]).unwrap_err();
    assert_eq!(named.reason(), &wire::Open::Known(Reason::InvalidUsage));
}
