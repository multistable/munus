// SPDX-License-Identifier: Apache-2.0
//! The checks of the census, each a function of the tree and of the lines it
//! ran, which returns every leaf that breaks its clause of the contract. The
//! checks of next actions, of refusals and of who can clear a refusal are
//! `refusals`', that of next actions run in a shell whose key keeps no
//! session `shell`'s, and those of what a leaf declares against what `describe`
//! reads `whole`'s.

use munus_cli::bound::{ECHO, MARK};
use munus_cli::{Command, Tree};
use serde_json::{Map, Value, json};
use wire::{Leaf, Open, Outcome, Output, Reason};

use super::refusals::{answers, next_actions, refusals};
use super::shell::under_another_key;
use super::whole::{keys, whole};
use super::{Finding, Given, Run, run, words_of};

/// A check: the leaves of `tree` that break its clause, from the lines the census ran.
pub type Check = fn(&Tree, &[Run]) -> Vec<Finding>;

/// Every check, by its name, in the order the census runs them.
pub const CHECKS: &[(&str, Check)] = &[
    ("one line", one_line),
    ("help", help),
    ("whole", whole),
    ("exit classes", exit_classes),
    ("effect", effect),
    ("examples", examples),
    ("time limit", time_limit),
    ("args", args),
    ("template", template),
    ("schemas", schemas),
    ("size", size),
    ("keys", keys),
    ("next actions", next_actions),
    ("refusals", refusals),
    ("token", token),
    ("next actions under another key", under_another_key),
    ("answers", answers),
];

/// A token, as the plan counts one: four characters.
const TOKEN: usize = 4;

/// The size of a tool's surface, in tokens: one leaf as the tree lists it.
const LEAF_TOKENS: usize = 50;

/// The size of the command line's own description, in tokens: the tree's output.
const TREE_TOKENS: usize = 2_000;

/// Returns the finding of `check` for `leaf`.
pub(super) fn found(check: &'static str, leaf: &str, what: String) -> Finding {
    Finding {
        check,
        leaf: leaf.to_owned(),
        what,
    }
}

/// Returns the output of `run` as JSON, when it has one.
pub(super) fn value(run: &Run) -> Option<Value> {
    run.output
        .as_ref()
        .and_then(|output| serde_json::to_value(output).ok())
}

/// Returns the leaf that `words` call on `tree` and the arguments they resolve to, unless the parser refuses them.
pub(super) fn call<'t>(
    tree: &'t Tree,
    words: &[String],
) -> Option<(&'t Command, Map<String, Value>)> {
    let read = munus_cli::read(tree, words).ok()?;
    read.call().map(|(command, args)| (command, args.clone()))
}

/// Returns the reason of `output`'s refusal, when it is one.
pub(super) fn reason_of(output: &Output) -> Option<&Open<Reason>> {
    match output.outcome() {
        Outcome::Refusal { refusal, .. } => Some(refusal.reason()),
        Outcome::Result { .. } => None,
    }
}

/// What a note of a start that did not come to listen begins with.
const UNSTARTED: &str = "note: `munus serve` did not start: ";

/// Returns whether `run` wrote to standard error what its output allows: nothing, or, where it
/// refuses with a reason of a start that does not come to listen (`serve::UNSTARTED`), one note
/// of what the start met.
fn noted_as_allowed(run: &Run) -> bool {
    let unstarted = run
        .output
        .as_ref()
        .and_then(reason_of)
        .is_some_and(|reason| {
            munus_cli::serve::UNSTARTED
                .iter()
                .any(|unstarted| reason == &Open::Known(*unstarted))
        });
    let one_note = run.stderr.starts_with(UNSTARTED)
        && run.stderr.ends_with(".\n")
        && run.stderr.matches('\n').count() == 1;
    run.stderr.is_empty() || (unstarted && one_note)
}

/// The one shape of output: one line of JSON on standard output, which reads
/// back as an output and is written back byte for byte, nothing on standard
/// error but the one note of a start that does not come to listen, and no
/// fault of the program.
fn one_line(_: &Tree, runs: &[Run]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for run in runs {
        let printed = run.stdout.strip_suffix('\n').unwrap_or_default();
        let again = run.output.as_ref().and_then(|output| output.line().ok());
        let one = !printed.contains('\n') && run.stdout.ends_with('\n') && noted_as_allowed(run);
        let fault =
            run.output.as_ref().and_then(reason_of) == Some(&Open::Known(Reason::InternalError));
        if !one || again.as_deref() != Some(printed) || fault {
            let what = format!(
                "`munus {}` printed other than its one line, or met a fault: {:?} {:?}",
                run.words.join(" "),
                run.stdout,
                run.stderr
            );
            findings.push(found("one line", &run.leaf, what));
        }
    }
    findings
}

/// Help of the same shape: `<path> --help` succeeds with the leaf's own
/// declaration, short, and is the same output as `describe <path>`, for each leaf
/// whose lines it ran: a part's own leaves, or in the whole census every leaf.
fn help(tree: &Tree, runs: &[Run]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for command in tree.commands() {
        let leaf = command.leaf();
        if !runs.iter().any(|run| run.leaf == leaf.path.as_str()) {
            continue;
        }
        let asked = runs
            .iter()
            .find(|run| run.leaf == leaf.path.as_str() && run.given == Given::Help);
        let mut describe = vec!["describe".to_owned()];
        describe.extend(leaf.path.as_str().split(' ').map(str::to_owned));
        let described = value(&run(tree, leaf.path.as_str(), describe, Given::Example));
        let help = asked.and_then(value);
        let declared = serde_json::to_value(leaf.short())
            .ok()
            .map(|leaf| json!({ "leaf": leaf }));
        let right = help.as_ref().is_some_and(|help| {
            help.get("ok") == Some(&Value::Bool(true)) && help.get("result") == declared.as_ref()
        });
        if !right || help != described {
            let what = format!(
                "`{} --help` is not the leaf's short description, as `describe` gives it",
                leaf.path
            );
            findings.push(found("help", leaf.path.as_str(), what));
        }
    }
    findings
}

/// The exit classes: the status that the outermost writer returns is the
/// class of the line it printed: 0 for a success, its code's for a refusal.
pub(super) fn exit_classes(_: &Tree, runs: &[Run]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for run in runs {
        let Some(output) = &run.output else { continue };
        let class = output.exit_class().number();
        if run.status != class {
            let what = format!(
                "`munus {}` exits {} where its line's class is {class}",
                run.words.join(" "),
                run.status
            );
            findings.push(found("exit classes", &run.leaf, what));
        }
    }
    findings
}

/// A declared effect: one that this version knows, and on a destructive leaf a plan form applied by
/// its digest: `--plan`, which changes nothing and answers the plan and its digest, and `--apply`,
/// which takes that digest, each in its template and a property of its parameters.
fn effect(tree: &Tree, _: &[Run]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for command in tree.commands() {
        let leaf = command.leaf();
        let what = match &leaf.effect {
            Open::Known(effect) if effect.destructive() => (!planned(leaf)).then(|| {
                "the leaf is destructive and has no plan form applied by its digest".to_owned()
            }),
            Open::Known(_) => None,
            Open::Unknown(unknown) => Some(format!(
                "the leaf's effect {unknown:?} is none that this version knows"
            )),
        };
        findings.extend(what.map(|what| found("effect", leaf.path.as_str(), what)));
    }
    findings
}

/// Whether `leaf` has a plan form applied by its digest: its template takes `--plan`, and
/// `--apply` with a value, and its parameters hold `plan` and `apply`, the latter a text, the digest.
fn planned(leaf: &Leaf) -> bool {
    let template = leaf.template.as_str();
    let properties = (leaf.parameters.as_ref()).and_then(|given| given.get("properties"));
    let property = |name: &str| properties.and_then(|properties| properties.get(name));
    options(template).iter().any(|option| option == "--plan")
        && valued(template).iter().any(|option| option == "--apply")
        && property("plan").is_some()
        && property("apply").and_then(|apply| apply.get("type")) == Some(&json!("string"))
}

/// Examples that run: at least one, each a line of this leaf that succeeds.
fn examples(tree: &Tree, runs: &[Run]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for command in tree.commands() {
        let leaf = command.leaf();
        let path = leaf.path.as_str();
        if leaf.examples.is_empty() {
            findings.push(found(
                "examples",
                path,
                "the leaf gives no example".to_owned(),
            ));
        }
        for example in &leaf.examples {
            let words = words_of(example.as_str()).unwrap_or_default();
            let ours =
                call(tree, &words).is_some_and(|(called, _)| called.leaf().path == leaf.path);
            let ran = runs
                .iter()
                .find(|run| run.leaf == path && run.words == words && run.given == Given::Example);
            let succeeded = ran
                .and_then(|run| run.output.as_ref())
                .is_some_and(|output| reason_of(output).is_none());
            if words_of(example.as_str()).is_none() || !ours || !succeeded {
                findings.push(found(
                    "examples",
                    path,
                    format!("the example `{example}` is not a line of this leaf that succeeds"),
                ));
            }
        }
    }
    findings
}

/// Returns `text` as a refusal echoes it: its first [`ECHO`] characters and the mark of a cut, where
/// it is longer.
fn echo(text: &str) -> String {
    match text.char_indices().nth(ECHO) {
        Some((end, _)) => format!("{}{MARK}", text.get(..end).unwrap_or_default()),
        None => text.to_owned(),
    }
}

/// A time limit: at its limit each example refuses `timed_out`, with its
/// arguments and the literal retry, the line as it was called.
fn time_limit(tree: &Tree, runs: &[Run]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for run in runs.iter().filter(|run| run.given == Given::Past) {
        let Some(line) = value(run) else { continue };
        let resolved = call(tree, &run.words).map(|(_, args)| Value::Object(args));
        let retry = run.output.as_ref().is_some_and(|output| {
            output
                .next_actions()
                .iter()
                .any(|next| words_of(next.command.as_str()).as_ref() == Some(&run.words))
        });
        let timed_out = line.pointer("/error/reason") == Some(&Value::from("timed_out"));
        if !timed_out || line.get("args") != resolved.as_ref() || !retry {
            let what = format!(
                "`munus {}` at its limit is no refusal `timed_out` with its args and its literal retry",
                run.words.join(" ")
            );
            findings.push(found("time limit", &run.leaf, what));
        }
    }
    findings
}

/// Arguments: every output of a line whose arguments were resolved carries
/// them, as they were resolved, a refusal's texts cut to the bound on what it
/// echoes, and an output of a line the parser refused carries none.
fn args(tree: &Tree, runs: &[Run]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for run in runs {
        let Some(line) = value(run) else { continue };
        let refused = line.get("error").is_some();
        let resolved = call(tree, &run.words).map(|(_, args)| {
            let echoed = args.into_iter().map(|(name, value)| {
                let cut = value.as_str().filter(|_| refused).map(echo);
                (name, cut.map_or(value, Value::from))
            });
            Value::Object(echoed.collect())
        });
        if line.get("args") != resolved.as_ref() {
            let what = format!(
                "`munus {}` gives `args` {:?} where the line resolved to {resolved:?}",
                run.words.join(" "),
                line.get("args")
            );
            findings.push(found("args", &run.leaf, what));
        }
    }
    findings
}

/// Returns each `<name>` of `template`, without its marks.
pub(super) fn placeholders(template: &str) -> Vec<&str> {
    template
        .split('<')
        .skip(1)
        .filter_map(|rest| rest.split_once('>'))
        .map(|(name, _)| name)
        .collect()
}

/// Returns each `--name` of `template`, without its marks.
pub(super) fn options(template: &str) -> Vec<String> {
    template
        .split_whitespace()
        .map(|token| token.trim_matches(|mark| mark == '[' || mark == ']'))
        .filter(|token| token.starts_with("--") && token.len() > 2)
        .map(str::to_owned)
        .collect()
}

/// Returns each `--name` of `template` that takes a value, by the reader's own rule, which the
/// census cannot call: the word after it opens `<`, and it does not close its group, as `--to
/// <to>` and `[--to <to>]` do and `[--to]` does not.
pub fn valued(template: &str) -> Vec<String> {
    let words: Vec<&str> = template.split_whitespace().collect();
    (words.iter().zip(words.iter().skip(1)))
        .filter(|(written, next)| !written.ends_with(']') && next.starts_with('<'))
        .map(|(written, _)| written.trim_matches(|mark| mark == '[' || mark == ']'))
        .filter(|flag| flag.starts_with("--") && flag.len() > 2)
        .map(str::to_owned)
        .collect()
}

/// The template: the call of the leaf's path, every `<name>` and every
/// `--name` of which is a property of its `parameters`.
fn template(tree: &Tree, _: &[Run]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for command in tree.commands() {
        let leaf = command.leaf();
        let given = leaf
            .parameters
            .as_ref()
            .and_then(|given| given.get("properties"));
        let properties = given.and_then(Value::as_object);
        let begins = leaf
            .template
            .as_str()
            .starts_with(&format!("munus {}", leaf.path));
        let named = options(leaf.template.as_str())
            .into_iter()
            .map(|option| option.trim_start_matches('-').replace('-', "_"));
        let unknown: Vec<String> = placeholders(leaf.template.as_str())
            .into_iter()
            .map(str::to_owned)
            .chain(named)
            .filter(|name| !properties.is_some_and(|properties| properties.contains_key(name)))
            .collect();
        if !begins || !unknown.is_empty() {
            let what = format!(
                "the template `{}` does not call its path, or names {unknown:?}, no property of its parameters",
                leaf.template
            );
            findings.push(found("template", leaf.path.as_str(), what));
        }
    }
    findings
}

/// The schemas: a leaf's `parameters` and `result` are JSON Schemas, each
/// call's arguments meet the first, and each success's result meets the second.
fn schemas(tree: &Tree, runs: &[Run]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for command in tree.commands() {
        let leaf = command.leaf();
        for (part, schema) in [("parameters", &leaf.parameters), ("result", &leaf.result)] {
            if jsonschema::validator_for(&json!(schema)).is_err() {
                findings.push(found(
                    "schemas",
                    leaf.path.as_str(),
                    format!("the leaf's `{part}` is no JSON Schema"),
                ));
            }
        }
    }
    for run in runs {
        let (Some(line), Some((called, args))) = (value(run), call(tree, &run.words)) else {
            continue;
        };
        let meets = |schema: &Option<Map<String, Value>>, instance: &Value| {
            jsonschema::validator_for(&json!(schema))
                .is_ok_and(|validator| validator.is_valid(instance))
        };
        let leaf = called.leaf();
        let result_meets = line
            .get("result")
            .is_none_or(|result| meets(&leaf.result, result));
        if !meets(&leaf.parameters, &Value::Object(args)) || !result_meets {
            let what = format!(
                "`munus {}` gives arguments or a result that the schemas of `{}` refuse",
                run.words.join(" "),
                leaf.path
            );
            findings.push(found("schemas", &run.leaf, what));
        }
    }
    findings
}

/// The sizes: each leaf, as the tree lists it, fits a tool's surface; the
/// tree's output fits the command line's description; and the line of every
/// refusal fits [`munus_cli::bound::REFUSAL`].
fn size(tree: &Tree, runs: &[Run]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for command in tree.commands() {
        let leaf = command.leaf();
        let entry = json!({ "path": leaf.path, "description": leaf.description }).to_string();
        if entry.len() > LEAF_TOKENS * TOKEN {
            let what = format!(
                "the leaf takes {} characters in the tree, past a tool's {LEAF_TOKENS} tokens",
                entry.len()
            );
            findings.push(found("size", leaf.path.as_str(), what));
        }
    }
    let described = run(
        tree,
        "describe",
        vec!["describe".to_owned()],
        Given::Example,
    );
    if described.stdout.len() > TREE_TOKENS * TOKEN {
        let what = format!(
            "the tree takes {} characters, past the command line's {TREE_TOKENS} tokens",
            described.stdout.len()
        );
        findings.push(found("size", "describe", what));
    }
    for run in runs.iter().filter(|run| {
        run.output
            .as_ref()
            .is_some_and(|output| reason_of(output).is_some())
    }) {
        let length = run.stdout.trim_end_matches('\n').len();
        if length > munus_cli::bound::REFUSAL {
            let what = format!(
                "`munus {}` refuses in {length} bytes, past {}",
                run.words.join(" "),
                munus_cli::bound::REFUSAL
            );
            findings.push(found("size", &run.leaf, what));
        }
    }
    findings
}

/// The token: no line a leaf gives, and nothing it writes to standard error, holds the token of the
/// world it runs in, which a leaf reads at each call and never prints; but the start that `serve`
/// gives, whose declaration states the token it keeps, once and there alone.
fn token(_: &Tree, runs: &[Run]) -> Vec<Finding> {
    runs.iter()
        .filter(|run| {
            let start = run
                .output
                .as_ref()
                .and_then(|output| match output.outcome() {
                    Outcome::Result { result, .. } => result.pointer("/serve/token"),
                    Outcome::Refusal { .. } => None,
                });
            let stated =
                run.leaf == "serve" && start.is_some_and(|token| token == crate::sessions::TOKEN);
            run.stdout.matches(crate::sessions::TOKEN).count() > usize::from(stated)
                || run.stderr.contains(crate::sessions::TOKEN)
        })
        .map(|run| {
            found(
                "token",
                &run.leaf,
                format!("`munus {}` prints the session's token", run.words.join(" ")),
            )
        })
        .collect()
}
