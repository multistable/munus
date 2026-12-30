// SPDX-License-Identifier: Apache-2.0
//! The census's checks of what a refusal offers, of what a leaf refuses and of who can clear a refusal.

use std::collections::HashMap;

use munus_cli::bound::{ARGUMENT, WORDS};
use munus_cli::{Settings, SystemClock, Tree};
use serde_json::Value;
use wire::{Code, Description, Digest, Open, Outcome, Output, Reason};

use super::checks::{found, options, placeholders, reason_of};
use super::{Finding, Given, Run, words_of};

/// Returns the words that a next action may hold without being a caller's: the
/// program's name, each word of a leaf's path, each option a template names,
/// the flags every leaf takes, the keys of a description, and each word of an
/// example.
fn vocabulary(tree: &Tree) -> Vec<String> {
    let mut words = vec![
        "munus".to_owned(),
        munus_cli::HELP.to_owned(),
        munus_cli::HUMAN.to_owned(),
    ];
    words.extend(Description::KEYS.iter().map(|key| (*key).to_owned()));
    for command in tree.commands() {
        let leaf = command.leaf();
        words.extend(leaf.path.as_str().split(' ').map(str::to_owned));
        words.extend(options(leaf.template.as_str()));
        for example in &leaf.examples {
            words.extend(words_of(example.as_str()).unwrap_or_default());
        }
    }
    words
}

/// Returns whether `word` is a name that `describe` answers: a leaf, a reason, a code or a word.
fn named(tree: &Tree, word: &str) -> bool {
    let words = ["describe".to_owned(), word.to_owned()];
    munus_cli::answer(tree, &words, &Settings::default(), &SystemClock)
        .is_ok_and(|answered| reason_of(answered.output()).is_none())
}

/// Whether each line of `describe` that was run back was refused as [`refused`] says, by its words.
type Described = HashMap<Vec<String>, bool>;

/// Returns whether `line`, run back on `tree`, is refused for usage, as an unknown name or as
/// nothing to send again; none where the program met a fault of its own. A line of `describe`,
/// which reads only what the program holds and changes nothing, answers alike each time, so one
/// that many lines offer, as most refusals offer their leaf's help, is run once and what came of
/// it kept in `described`; any other line is run each time it is offered.
fn refused(tree: &Tree, line: &[String], described: &mut Described) -> Option<bool> {
    if let Some(refused) = described.get(line) {
        return Some(*refused);
    }
    let answered = munus_cli::answer(tree, line, &Settings::default(), &SystemClock).ok()?;
    let refused = match answered.output().outcome() {
        Outcome::Refusal { refusal, .. } => {
            refusal.code() == Code::Usage
                || matches!(
                    refusal.reason(),
                    Open::Known(Reason::UnknownName | Reason::NothingToSendAgain)
                )
        }
        Outcome::Result { .. } => false,
    };
    if answered.output().command().as_str() == "describe" {
        described.insert(line.to_vec(), refused);
    }
    Some(refused)
}

/// Returns why `line`, a next action of `output` on the line `words`, breaks
/// the rule of next actions, if it does.
fn broken(
    tree: &Tree,
    (vocabulary, described): (&[String], &mut Described),
    output: &Output,
    words: &[String],
    line: &str,
) -> Option<String> {
    if !line.starts_with("munus ") && line != "munus" {
        return Some("does not begin with `munus`, or sets a variable first".to_owned());
    }
    if !placeholders(line).is_empty() {
        return Some("holds a placeholder".to_owned());
    }
    let Some(given) = words_of(line) else {
        return Some("is no line a shell reads as one command".to_owned());
    };
    let retrying = matches!(
        reason_of(output),
        Some(Open::Known(Reason::TimedOut | Reason::InternalError))
    );
    if retrying && given == words {
        return None;
    }
    let own = acted(output);
    if let Some(word) = given
        .iter()
        .find(|word| !vocabulary.contains(word) && !named(tree, word) && !own.contains(word))
    {
        return Some(format!(
            "carries `{word}`, which is neither the tree's, the registry's nor a word's"
        ));
    }
    refused(tree, &given, described)?.then(|| {
        "is itself refused for usage, as an unknown name or as nothing to send again".to_owned()
    })
}

/// Returns the words a next action of `output` may hold as the program's own: the id of an act
/// that `unsure` gives, which `munus again <id>` sends again; the digest of a plan that a result
/// gives, as `restore --plan` does, which its `--apply` names, where it is spelt as a digest is;
/// and nothing for any other output.
fn acted(output: &Output) -> Vec<String> {
    let refusal = match output.outcome() {
        Outcome::Refusal { refusal, .. } => refusal,
        Outcome::Result { result, .. } => {
            let digest = (result
                .as_object()
                .into_iter()
                .flat_map(|fields| fields.values()))
            .filter_map(|form| form.get("digest").and_then(Value::as_str))
            // Spelt as every digest is, whatever it is of.
            .filter(|digest| Digest::<()>::new(digest).is_ok());
            return digest.map(str::to_owned).collect();
        }
    };
    let id = refusal
        .details()
        .get("id")
        .and_then(serde_json::Value::as_str);
    match (refusal.reason(), id) {
        (Open::Known(Reason::Unsure), Some(id)) => vec![id.to_owned()],
        _ => Vec::new(),
    }
}

/// Next actions: each is a line that the program takes, made from the tree,
/// the registry and the words, and never from the caller's text, but the
/// literal retry of `timed_out` and `internal_error`, the act's id that
/// `unsure` gives, which `munus again <id>` carries, and a plan's digest that a
/// result gives, which its `--apply` carries; run back, none is
/// refused for usage, as an unknown name, or, of `again`, as nothing to send
/// again; every refusal offers one, but a
/// refusal about a setting, which offers none.
pub(super) fn next_actions(tree: &Tree, runs: &[Run]) -> Vec<Finding> {
    let vocabulary = vocabulary(tree);
    let mut described = Described::new();
    let mut findings = Vec::new();
    for run in runs {
        let Some(output) = &run.output else { continue };
        let line = run.words.join(" ");
        let setting = reason_of(output) == Some(&Open::Known(Reason::InvalidSetting));
        let offered = !output.next_actions().is_empty();
        if reason_of(output).is_some() && offered == setting {
            let what = if setting {
                "offers a next action for a setting"
            } else {
                "refuses with no next action"
            };
            findings.push(found(
                "next actions",
                &run.leaf,
                format!("`munus {line}` {what}"),
            ));
        }
        for next in output.next_actions() {
            let known = (&vocabulary[..], &mut described);
            if let Some(why) = broken(tree, known, output, &run.words, next.command.as_str()) {
                findings.push(found(
                    "next actions",
                    &run.leaf,
                    format!("`munus {line}` offers `{}`, which {why}", next.command),
                ));
            }
        }
    }
    findings
}

/// Refusals: every leaf lists the shared reasons; each other reason it lists
/// but those it names unprovoked (`Command::unprovoked`), which no line it runs
/// can be made to give, has a line it states will refuse, a line that can be
/// read, that calls the leaf's own path and reaches no other leaf, and that
/// refuses with that reason; each line the reader refuses, made from the declaration, refuses;
/// a line under a setting that is not understood refuses `invalid_setting`;
/// every refusal of the leaf's own is one it lists; and a refusal's message
/// and fix differ.
pub(super) fn refusals(tree: &Tree, runs: &[Run]) -> Vec<Finding> {
    let mut findings = listed(tree);
    findings.extend(given(tree, runs));
    findings.extend(runs.iter().filter_map(|run| bounded(tree, run)));
    findings
}

/// Returns the bound that a census line made to pass one passes, and its value, as its refusal names
/// it: `words` for a line of more words than a line holds, and `characters` for a word longer than
/// a word holds where its leaf declares no wider one.
fn passed(tree: &Tree, run: &Run) -> Option<(&'static str, usize)> {
    let wider = |command: &munus_cli::Command| {
        let parameters = command.leaf().parameters.as_ref();
        (parameters
            .and_then(|parameters| parameters.get("properties"))
            .and_then(serde_json::Value::as_object)
            .into_iter())
        .flat_map(|properties| properties.values())
        .filter_map(|property| property.get("maxLength")?.as_u64())
        .any(|most| most > ARGUMENT as u64)
    };
    if run.words.len() > WORDS {
        Some(("words", WORDS))
    } else if run.words.iter().any(|word| word.chars().count() > ARGUMENT)
        && !tree.command(&run.leaf).is_some_and(wider)
    {
        Some(("characters", ARGUMENT))
    } else {
        None
    }
}

/// Returns the finding of a census line made to pass a bound whose refusal does not
/// name that bound and its value.
fn bounded(tree: &Tree, run: &Run) -> Option<Finding> {
    let (key, most) = passed(tree, run).filter(|_| run.given == Given::Reader)?;
    let Outcome::Refusal { refusal, .. } = run.output.as_ref()?.outcome() else {
        return None;
    };
    let named = refusal
        .details()
        .get(key)
        .and_then(serde_json::Value::as_str);
    (named != Some(most.to_string().as_str())).then(|| {
        let line = run.words.join(" ");
        let what =
            format!("`munus {line}` passes `{key}`, {most}, and its refusal names {named:?}");
        found("refusals", &run.leaf, what)
    })
}

/// Returns the leaves of `tree` that do not list the shared reasons, list
/// another with no line that gives it, but one they name unprovoked, or state a
/// line that is not one of their own.
fn listed(tree: &Tree) -> Vec<Finding> {
    let mut findings = Vec::new();
    for command in tree.commands() {
        let leaf = command.leaf();
        let path = leaf.path.as_str();
        let listed: Vec<&Open<Reason>> = leaf.errors.iter().map(wire::LeafError::reason).collect();
        for shared in munus_cli::SHARED_REASONS {
            if !listed.contains(&&Open::Known(shared)) {
                findings.push(found(
                    "refusals",
                    path,
                    format!("the leaf does not list `{}`", shared.name()),
                ));
            }
        }
        for reason in &listed {
            let Open::Known(reason) = reason else {
                continue;
            };
            let stated = command
                .refusing_lines()
                .iter()
                .any(|(stated, _)| stated == reason);
            let unstated = munus_cli::SHARED_REASONS.contains(reason)
                || command.unprovoked_reasons().contains(reason);
            if !unstated && !stated {
                findings.push(found(
                    "refusals",
                    path,
                    format!(
                        "the leaf lists `{}` and states no line that gives it",
                        reason.name()
                    ),
                ));
            }
        }
        let own: Vec<&str> = path.split(' ').collect();
        for (reason, line) in command.refusing_lines() {
            let what = match words_of(line.as_str()) {
                None => Some("cannot be read as one command of `munus`"),
                Some(words)
                    if !words
                        .iter()
                        .map(String::as_str)
                        .take(own.len())
                        .eq(own.iter().copied()) =>
                {
                    Some("does not call the leaf's own path")
                }
                Some(_) => None,
            };
            if let Some(what) = what {
                let what = format!("the line `{line}` stated for `{}` {what}", reason.name());
                findings.push(found("refusals", path, what));
            }
        }
    }
    findings
}

/// Returns the runs that refuse otherwise than their line was stated to, or
/// with a reason that their leaf does not list, or with a fix that is their message.
fn given(tree: &Tree, runs: &[Run]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for run in runs {
        let Some(output) = &run.output else { continue };
        let line = run.words.join(" ");
        let wanted = match run.given {
            Given::Refusing(reason) => Some(reason),
            Given::Setting => Some(Reason::InvalidSetting),
            Given::Example | Given::Past | Given::Help | Given::Reader => None,
        };
        let refusing = matches!(run.given, Given::Refusing(_) | Given::Reader);
        if refusing && output.command().as_str() != run.leaf {
            let what = format!(
                "`munus {line}` reaches `{}`, not its own leaf",
                output.command()
            );
            findings.push(found("refusals", &run.leaf, what));
        }
        if run.given == Given::Reader && reason_of(output).is_none() {
            findings.push(found(
                "refusals",
                &run.leaf,
                format!("`munus {line}` succeeds, where the reader refuses it"),
            ));
        }
        let given = reason_of(output);
        if let Some(wanted) = wanted
            && given != Some(&Open::Known(wanted))
        {
            findings.push(found(
                "refusals",
                &run.leaf,
                format!("`munus {line}` gives {given:?}, not `{}`", wanted.name()),
            ));
        }
        let Outcome::Refusal { refusal, .. } = output.outcome() else {
            continue;
        };
        let listed = tree
            .command(output.command().as_str())
            .is_none_or(|command| {
                command
                    .leaf()
                    .errors
                    .iter()
                    .any(|error| error.reason() == refusal.reason())
            });
        if !listed {
            findings.push(found(
                "refusals",
                &run.leaf,
                format!(
                    "`munus {line}` refuses with {:?}, which its leaf does not list",
                    refusal.reason()
                ),
            ));
        }
        if refusal.message() == refusal.fix() {
            findings.push(found(
                "refusals",
                &run.leaf,
                format!("`munus {line}` gives a fix that is its message"),
            ));
        }
    }
    findings
}

/// Returns the `error` of the refusal that `run` printed, read as written, as one whole line of
/// JSON whose `error` gives a reason; none where it printed no such line.
fn error_of(run: &Run) -> Option<Value> {
    let mut line: Value = serde_json::from_str(run.stdout.strip_suffix('\n')?).ok()?;
    let error = line.get_mut("error").map(Value::take)?;
    error
        .get("reason")
        .is_some_and(Value::is_string)
        .then_some(error)
}

/// Returns how many of `runs` printed a refusal that [`answers`] reads, so that a census can hold
/// that the check read refusals and did not pass on none.
pub fn refusals_read(runs: &[Run]) -> usize {
    runs.iter().filter(|run| error_of(run).is_some()).count()
}

/// Answers: every refusal a line writes says who can clear it, `answers`, beside its reason,
/// and for a reason of the registry it is that reason's member. It reads the line as written,
/// since the wire's reader gives a known reason its own member where the line carries none.
pub(super) fn answers(_: &Tree, runs: &[Run]) -> Vec<Finding> {
    let wrong = |run: &Run| -> Option<String> {
        let error = error_of(run)?;
        let reason = error.get("reason").and_then(Value::as_str)?;
        let known = Reason::ALL.iter().find(|known| known.name() == reason);
        match (error.get("answers").and_then(Value::as_str), known) {
            (None, _) => Some(format!(
                "refuses with `{reason}` and does not say who can clear it"
            )),
            (Some(member), Some(known)) if member != known.answers().name() => Some(format!(
                "refuses with `{reason}`, which `{}` clears, and says `{member}`",
                known.answers().name()
            )),
            (Some(_), _) => None,
        }
    };
    (runs.iter())
        .filter_map(|run| {
            let what = wrong(run)?;
            Some(found(
                "answers",
                &run.leaf,
                format!("`munus {}` {what}", run.words.join(" ")),
            ))
        })
        .collect()
}
