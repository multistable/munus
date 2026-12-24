// SPDX-License-Identifier: Apache-2.0
//! The skills the program carries, against their form and against the program: each is the
//! folder of its name, its front matter and its text in bounds, kept as its file is; and every
//! command it quotes is one the program reads and runs as it is written.
//!
//! A command is quoted where a span in backticks, or a line of a fenced block, begins `munus `.
//! A word in angle brackets, such as `<dir>`, is given the value that the first of the leaf's
//! examples to have one gives after the same word, as `data` after `--data`; else, after an
//! option, the default the leaf declares for it; else the word itself, without its brackets.
//!
//! Each quoted line is run, as the census runs a line, in the census's own place, whose plane is
//! the test's and which reaches no server, its `--data` a folder of a place of the test's own, so
//! that a run keeps nothing beside the crate: a line refused for a reason that says it was misread
//! ([`MISREAD`]), by the reader or by the leaf, is a finding, and so is a `describe` that holds no
//! word in angle brackets and is refused `unknown_name`. A line refused for anything else, past
//! its form, is not. A span that is a leaf's path alone, as `munus read`, names the leaf, and is
//! held to be one.

use std::path::{Path, PathBuf};

use munus_cli::{Command, Tree};
use wire::{Open, Outcome, Reason, SkillEntry};

use super::shell::MISREAD;
use super::{Given, run, words_of};
use crate::sessions::{Place, census_tree};

/// The most characters a skill's description holds.
const DESCRIBED: usize = 1024;

/// The most lines a skill's text holds after its front matter, one fewer than this.
const LINES: usize = 500;

/// The line that opens and closes a skill's front matter.
const FENCE: &str = "---";

/// Returns each command `text` quotes: each span in backticks, and each line of a fenced block,
/// that begins `munus `, a span's line breaks read as spaces.
fn quoted(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut prose = String::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if fenced {
            lines.push(line.trim().to_owned());
        } else {
            prose.push_str(line);
            prose.push('\n');
        }
    }
    lines.extend((prose.split('`').skip(1).step_by(2)).map(|span| span.replace('\n', " ")));
    lines.retain(|line| line.starts_with("munus "));
    lines
}

/// Returns `words` with each word in angle brackets given its value from the leaf they call on
/// `tree`, as this module's head says; or what is wrong.
fn filled(tree: &Tree, words: &[String]) -> Result<Vec<String>, String> {
    let leaf = (1..=words.len()).rev().find_map(|ends| {
        let path = words.get(..ends)?.join(" ");
        tree.command(&path).map(Command::leaf)
    });
    let examples: Vec<Vec<String>> = (leaf.iter())
        .flat_map(|leaf| leaf.examples.iter())
        .filter_map(|example| words_of(example.as_str()))
        .collect();
    let mut given = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let (Some(opens), Some(closes)) = (word.find('<'), word.find('>')) else {
            given.push(word.clone());
            continue;
        };
        let before = at.checked_sub(1).and_then(|before| words.get(before));
        let example = examples.iter().find_map(|example| {
            let after = example.iter().position(|word| Some(word) == before)? + 1;
            example
                .get(after)
                .filter(|word| !word.starts_with('-'))
                .cloned()
        });
        let option = before.and_then(|before| before.strip_prefix("--"));
        let default = option.and_then(|option| {
            let pointer = format!("/properties/{option}/default");
            let parameters = serde_json::to_value(&leaf?.parameters).ok()?;
            parameters.pointer(&pointer).map(|value| {
                value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned)
            })
        });
        let bare = word.get(opens + 1..closes).ok_or(format!("`{word}`"))?;
        given.push(example.or(default).unwrap_or_else(|| bare.to_owned()));
    }
    Ok(given)
}

/// Returns what is wrong with the command `line`, a skill's quote, run on `tree` in the census's
/// own place: a refusal for a reason that says it was misread, or, for a `describe` that holds no
/// word in angle brackets, `unknown_name`; nothing where it is a leaf's path alone.
fn misread(tree: &Tree, line: &str, place: &Path) -> Option<String> {
    let Some(words) = words_of(line) else {
        return Some(format!("`{line}` is no line of the program"));
    };
    if tree.command(&words.join(" ")).is_some() {
        return None;
    }
    let named = words.first().is_some_and(|leaf| leaf == "describe")
        && !words.iter().any(|word| word.contains('<'));
    let mut words = match filled(tree, &words) {
        Ok(words) => words,
        Err(word) => return Some(format!("`{line}`: {word} is not filled")),
    };
    let data = words.iter().position(|word| word == "--data");
    if let Some(value) = data.and_then(|at| words.get_mut(at + 1)) {
        *value = place.join(&*value).to_string_lossy().into_owned();
    }
    let leaf = words.first().cloned().unwrap_or_default();
    let ran = run(tree, &leaf, words.clone(), Given::Example);
    let output = ran.output?;
    let Outcome::Refusal { refusal, .. } = output.outcome() else {
        return None;
    };
    let reason = refusal.reason();
    let misread = MISREAD.iter().any(|known| reason == &Open::Known(*known))
        || (named && reason == &Open::Known(Reason::UnknownName));
    let name = serde_json::to_value(reason).ok();
    let name = name
        .as_ref()
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let read = words.join(" ");
    misread.then(|| format!("`{line}`, run as `munus {read}`, is refused `{name}`"))
}

/// Returns `skill`'s text after its front matter.
fn body(skill: &SkillEntry) -> &str {
    let text = skill.text();
    let after = text
        .strip_prefix(FENCE)
        .and_then(|rest| rest.split_once("\n---\n"));
    after.map_or(text, |(_, body)| body)
}

/// Every command a skill quotes is one the program reads and runs as it is written.
///
/// Scenario: the census's tree, carrying the program's skills, and each command each skill
/// quotes, each word in angle brackets given its value from the leaf's examples, run in the
/// census's own place.
///
/// Expected behavior:
/// - the tree carries a skill, which quotes commands;
/// - no quoted command is refused for a reason that says it was misread, and no `describe` that
///   holds no word in angle brackets is refused `unknown_name`.
#[test]
fn every_command_a_skill_quotes_is_read_by_the_program() {
    let program = munus_cli::tree().unwrap();
    let tree = census_tree().unwrap().carrying(program.skills().to_vec());
    let place = Place::new("skills").unwrap();
    assert_ne!(tree.skills().len(), 0);

    let mut misreads = Vec::new();
    for skill in tree.skills() {
        let lines = quoted(skill.text());
        assert!(!lines.is_empty(), "{} quotes no command", skill.name());
        misreads.extend((lines.iter()).filter_map(|line| misread(&tree, line, place.root())));
    }

    assert_eq!(misreads, Vec::<String>::new());
}

/// Each skill the program carries is the folder of its name, kept as its file is, its front
/// matter and its text within their bounds.
///
/// Scenario: the program's tree, and the folders of `src/describe/skills/`.
///
/// Expected behavior:
/// - the folders are the skills' names, in order, and each skill's text is its folder's
///   `SKILL.md`, byte for byte;
/// - each skill's text opens with its front matter, whose `name` is the skill's;
/// - each description holds at most 1,024 characters, and each text after its front matter
///   fewer than 500 lines.
#[test]
fn each_skill_is_its_folder_s_and_within_its_bounds() {
    let tree = munus_cli::tree().unwrap();
    let kept = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/describe/skills");
    let mut folders: Vec<String> = (std::fs::read_dir(&kept).unwrap())
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    folders.sort();

    let names: Vec<&str> = tree.skills().iter().map(SkillEntry::name).collect();
    assert_eq!(names, folders);
    for skill in tree.skills() {
        let file = std::fs::read_to_string(kept.join(skill.name()).join("SKILL.md")).unwrap();
        assert_eq!(skill.text(), file, "{}", skill.name());
        let opens = format!("{FENCE}\nname: {}\n", skill.name());
        assert!(skill.text().starts_with(&opens), "{}", skill.name());
        assert!(
            skill.description().chars().count() <= DESCRIBED,
            "{}",
            skill.name()
        );
        assert!(body(skill).lines().count() < LINES, "{}", skill.name());
    }
}

/// The quoted commands are found where a skill writes them, and a word in angle brackets is
/// given its example's value.
///
/// Scenario: a text that quotes `munus doctor --data <dir> --port <port>` in backticks over a
/// line break, `munus describe leaf <path>` on a line of a fenced block, and `jq` in backticks;
/// and the program's tree.
///
/// Expected behavior:
/// - the two `munus` commands are found, the fenced one first, and `jq` is not;
/// - the first is filled as `doctor --data data --port 7117`, the doctor's example's values,
///   and the second as `describe leaf path`, `<path>` given its own word, no example of
///   `describe` giving a word after `leaf`.
#[test]
fn a_quote_is_found_and_its_words_in_brackets_are_filled() {
    let text = "Run `munus doctor --data <dir>\n--port <port>`, or\n```\nmunus describe leaf <path>\n```\nthen `jq`.\n";
    let tree = munus_cli::tree().unwrap();

    let lines = quoted(text);
    let filled: Vec<Vec<String>> = (lines.iter())
        .map(|line| filled(&tree, &words_of(line).unwrap()).unwrap())
        .collect();

    assert_eq!(
        lines,
        [
            "munus describe leaf <path>",
            "munus doctor --data <dir> --port <port>"
        ]
    );
    assert_eq!(
        filled,
        [
            vec!["describe", "leaf", "path"],
            vec!["doctor", "--data", "data", "--port", "7117"]
        ]
    );
}
