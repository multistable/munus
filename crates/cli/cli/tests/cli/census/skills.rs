// SPDX-License-Identifier: Apache-2.0
//! The skills the program carries, against their form and against the program: each is the
//! folder of its name, its front matter and its text in bounds, kept as its file is; and every
//! command it quotes is one the program reads and runs as it is written.
//!
//! Each command a skill quotes is read as `quotes` reads one.

use std::path::PathBuf;

use wire::{Reason, SkillEntry};

use super::quotes::{filled, misread, quoted};
use super::words_of;
use crate::sessions::{Place, census_tree};

/// The most characters a skill's description holds.
const DESCRIBED: usize = 1024;

/// The most lines a skill's text holds after its front matter, one fewer than this.
const LINES: usize = 500;

/// The line that opens and closes a skill's front matter.
const FENCE: &str = "---";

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

/// The operating skill's table "When it fails" holds one row for each pair of an exit class
/// and `answers` that a reason of the registry has, with that reason's `code`, and no row for a
/// pair that none has.
///
/// Scenario: the program's skill `operating-munus`, the rows of its table under "When it
/// fails", each read as its exit class, its `code` and its `answers`; and every reason of the
/// registry.
///
/// Expected behavior:
/// - the rows, sorted, are the registry's exit classes, codes and `answers`, each once: no row
///   twice, none missing, none that no reason has, and none whose `code` is not its class's.
#[test]
fn the_table_when_it_fails_holds_each_pair_a_reason_has() {
    let tree = munus_cli::tree().unwrap();
    let skill = (tree.skills().iter())
        .find(|skill| skill.name() == "operating-munus")
        .unwrap();
    let (_, table) = skill.text().split_once("\n## When it fails\n").unwrap();
    let mut rows: Vec<(u8, String, String)> = (table.lines())
        .take_while(|line| !line.starts_with("## "))
        .filter_map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            let exit = cells.get(1)?.parse::<u8>().ok()?;
            let code = cells.get(2)?.trim_matches('`');
            let answers = cells.get(3)?.trim_matches('`');
            Some((exit, code.to_owned(), answers.to_owned()))
        })
        .collect();
    let mut pairs: Vec<(u8, String, String)> = (Reason::ALL.iter())
        .map(|reason| {
            let exit = reason.code().exit_class().number();
            let code = reason.code().name().to_owned();
            (exit, code, reason.answers().name().to_owned())
        })
        .collect();
    pairs.sort();
    pairs.dedup();
    rows.sort();

    assert_eq!(rows, pairs);
}
