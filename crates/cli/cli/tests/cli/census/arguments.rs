// SPDX-License-Identifier: Apache-2.0
//! What a leaf says of its arguments: how its template shows one that takes a list, which has a
//! default, whether another source gives another, and what `rule` says of one left out.

use serde_json::{Value, json};

use crate::sessions::{Failed, Place, answered};

/// Each argument of each command carries its description: the words of its parameters, in the
/// short description and in the whole one.
///
/// Scenario: the program's tree, asked `describe <path>` and `describe <path> --full` for each of
/// its leaves.
///
/// Expected behavior:
/// - the 28 leaves give 119 arguments, and the two forms give each the same;
/// - the `description` of each is the one that its `parameters` declare for it;
/// - none is empty, and none is its command's own.
#[test]
fn each_argument_carries_the_description_that_its_parameters_declare() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let (mut leaves, mut count) = (0, 0);
    for command in tree.commands() {
        let path = command.leaf().path.to_string();
        let described = |more: &[&str]| -> Result<Value, Failed> {
            let words: Vec<&str> = (["describe"].into_iter().chain(path.split(' ')))
                .chain(more.iter().copied())
                .collect();
            Ok(answered(&tree, &words)?["result"]["leaf"].take())
        };
        let (short, full) = (described(&[])?, described(&["--full"])?);
        assert_eq!(short["arguments"], full["arguments"], "{path}");
        leaves += 1;
        for argument in short["arguments"].as_array().ok_or("a list")? {
            count += 1;
            let name = argument["name"].as_str().ok_or("a name")?;
            let said = argument["description"].as_str().unwrap_or_default();
            assert!(!said.trim().is_empty(), "{path}: {name} has no description");
            assert_eq!(said, full["parameters"]["properties"][name]["description"]);
            assert_ne!(said, short["description"], "{path}: {name}");
        }
    }
    assert_eq!((leaves, count), (28, 119));
    Ok(())
}

/// The template of a command shows that an option which takes a list is given again for each value,
/// and shows it of no other argument.
///
/// Scenario: the arguments of each of the program's leaves, beside its template.
///
/// Expected behavior:
/// - two arguments take a list, `rule`'s `eligible` and `send`'s `to`;
/// - the template of each writes the argument followed by `…`: `[--eligible <eligible>]…`, the
///   option again for each value, and `[<to>…]`, a word for each;
/// - no template writes `…` anywhere else.
#[test]
fn a_template_shows_the_repeat_of_each_list_and_of_nothing_else() {
    let tree = munus_cli::tree().unwrap();
    let (mut lists, mut repeats) = (Vec::new(), Vec::new());
    for command in tree.commands() {
        let leaf = command.leaf();
        lists.extend(
            (leaf.arguments.iter())
                .filter(|argument| argument.types().contains(&"array"))
                .map(|argument| (leaf.path.to_string(), argument.name().to_string())),
        );
        let template = leaf.template.as_str();
        repeats.extend(
            (template.split(' ').filter(|word| word.contains('…')))
                .map(|word| (leaf.path.to_string(), word.to_owned())),
        );
    }

    let of = |path: &str, what: &str| (path.to_owned(), what.to_owned());
    assert_eq!(lists, [of("rule", "eligible"), of("send", "to")]);
    assert_eq!(repeats, [of("rule", "<eligible>]…"), of("send", "[<to>…]")]);
    let rule = tree.command("rule").unwrap().leaf().template.as_str();
    assert!(rule.contains(" [--eligible <eligible>]… "), "{rule}");
}

/// An argument states a default where every call that takes it and does not give it means that
/// value, and none where what is meant depends on what stands already.
///
/// Scenario: `send`'s `expires_in`, which a plan takes and else means an hour; and `rule`'s
/// `eligible`, `lease`, `match` and `scope`, each of which a later `rule` leaves as the role has it.
///
/// Expected behavior:
/// - `expires_in` has the default 3600;
/// - none of the four has a default.
#[test]
fn a_default_is_stated_where_no_state_decides_what_is_meant() {
    let tree = munus_cli::tree().unwrap();
    let default = |path: &str, name: &str| {
        let arguments = &tree.command(path).unwrap().leaf().arguments;
        let mut named = arguments.iter().filter(|one| one.name() == name);
        named.next().unwrap().default().cloned()
    };

    assert_eq!(default("send", "expires_in"), Some(json!(3600)));
    for name in ["eligible", "lease", "match", "scope"] {
        assert_eq!(default("rule", name), None, "{name}");
    }
}

/// The leaves that read the server's settings.
const SETTLED: [&str; 6] = [
    "serve",
    "config check",
    "config show",
    "migrate",
    "backup",
    "restore",
];

/// Returns whether a variable, a file of settings or the profile may give the argument `name` of
/// the leaf at `path` another value than its default: each argument that is a setting, where the
/// leaf reads the settings, and the space, which a session's leaf reads from them or the profile.
fn moves(path: &str, name: &str) -> bool {
    let setting = ["mode", "port", "clock", "space", "owner"].contains(&name);
    setting && (SETTLED.contains(&path) || name == "space")
}

/// The sentence of `default` holds of every argument that has one: for some another source may
/// give another value, and for the others none does.
///
/// Scenario: each argument of the program's leaves that has a default; what `munus describe output
/// default` says; and one of each kind, tried with a variable set: `config show`'s `space`, under
/// `MUNUS_SPACE=kit`, and `register`'s `port`, under `MUNUS_LISTEN_PORT=7393`.
///
/// Expected behavior:
/// - 40 arguments have a default, of which 27 may be given another, and 13, asserted whole, not;
/// - the sentence says that for some arguments another source may give another;
/// - `config show` gives the space `kit`, from `environment`, where its default is `dev`;
/// - `register` calls the port 7117, its default.
#[test]
fn a_default_may_be_given_another_value_for_some_arguments_and_not_for_others() -> Result<(), Failed>
{
    let tree = munus_cli::tree()?;
    let of = |leaf: &wire::Leaf| {
        let path = leaf.path.to_string();
        (leaf.arguments.iter())
            .filter_map(|one| Some((path.clone(), one.name().to_string(), one.default()?.clone())))
            .collect::<Vec<_>>()
    };
    let stated: Vec<_> = (tree.commands().iter())
        .flat_map(|command| of(command.leaf()))
        .collect();
    let (moved, fixed): (Vec<_>, Vec<_>) =
        (stated.iter()).partition(|(path, name, _)| moves(path, name));
    let mut fixed: Vec<String> = (fixed.iter())
        .map(|(path, name, _)| format!("{path} {name}"))
        .collect();
    fixed.sort();
    assert_eq!((stated.len(), moved.len(), fixed.len()), (40, 27, 13));
    assert_eq!(
        fixed,
        [
            "doctor owner",
            "doctor port",
            "front at_once",
            "front port",
            "front role",
            "redrive port",
            "register port",
            "register role",
            "rule owner",
            "rule port",
            "send expires_in",
            "wait seconds",
            "wait until",
        ]
    );

    let said = answered(&tree, &["describe", "output", "default"])?.to_string();
    let sentence = "The default that the argument's `parameters` declare; for some arguments a variable, a file of settings or the profile may give another. Absent where they declare none.";
    assert!(said.contains(sentence), "{said}");

    let default = |path: &str, name: &str| {
        let mut of = stated.iter().filter(|one| one.0 == path && one.1 == name);
        of.next().map(|(_, _, value)| value.clone())
    };
    let place = Place::new("defaults")?;
    let set = [
        ("MUNUS_SPACE", Some("kit")),
        ("MUNUS_LISTEN_PORT", Some("7393")),
    ];
    let shown = answered(&place.tree(&set)?, &["config", "show"])?;
    assert_eq!(default("config show", "space"), Some(json!("dev")));
    let space = &shown["result"]["config"]["space"];
    assert_eq!(space, &json!({ "value": "kit", "source": "environment" }));
    let registered = answered(&place.tree(&set[1..])?, &["register", "--data", "data"])?;
    assert_eq!(default("register", "port"), Some(json!(7117)));
    let server = &registered["result"]["register"]["server"];
    assert_eq!(server, "http://127.0.0.1:7117", "{registered}");
    Ok(())
}

/// `rule` says of `match` left out what a role's first `rule` means by it and what a later one
/// does, and of `lease` left out what every `rule` means.
///
/// Scenario: the sentences of `rule`'s `match` and `lease`, in its parameters; `leaves/ruled.rs` of
/// the built program's tests runs what they say.
///
/// Expected behavior:
/// - `match`'s ends: not stated in a role's first `rule`, `exact`; in a later one, what the role
///   has is kept;
/// - `lease`'s ends: not stated, the role has none either.
#[test]
fn rule_says_what_a_match_and_a_lease_left_out_mean() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let rule = serde_json::to_value(tree.command("rule").ok_or("the tree has `rule`")?.leaf())?;
    let said = |name: &str| rule["parameters"]["properties"][name]["description"].to_string();

    let (matching, lease) = (said("match"), said("lease"));
    let kept = "Not stated in a role's first `rule`, `exact`; in a later one, what the role has is kept.\"";
    assert!(matching.ends_with(kept), "{matching}");
    let none = "Not stated, the role has none either.\"";
    assert!(lease.ends_with(none), "{lease}");
    Ok(())
}
