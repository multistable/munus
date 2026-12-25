// SPDX-License-Identifier: Apache-2.0
//! The reader of a command that a text quotes, which the skills' test and the pages' test share.
//!
//! A command is quoted where a span in backticks, or a line of a fenced block, begins `munus `; a
//! fenced line that ends ` \` goes on with the next, as a shell reads them, and its words are
//! those a shell reads, a span in single or double quotes one word ([`words_of`]). A quote is read up to
//! the shell's first operator outside quotes, as `> out &` after a command. A word in angle
//! brackets, such as `<dir>`, is given the value that the first of the leaf's examples to have
//! one gives after the same word, as `data` after `--data`; else, after an option, the default
//! the leaf declares for it; else the word itself, without its brackets. A synopsis's brackets,
//! as `[--key <key>]`, are taken away, its words kept. A quote with an elision, `…`, is not run:
//! the words before it name a leaf, and each option it gives is that leaf's.
//!
//! Each quoted line is run, as the census runs a line, in the census's own place, whose plane is
//! the test's and which reaches no server, its `--data` a folder of a place of the test's own, so
//! that a run keeps nothing beside the crate: a line refused for a reason that says it was misread
//! ([`MISREAD`]), by the reader or by the leaf, is a finding, and so is a `describe` that holds no
//! word in angle brackets and is refused `unknown_name`. A line refused for anything else, past
//! its form, is not. A span that is a leaf's path alone, as `munus read`, names the leaf, and is
//! held to be one; so is `<path>` in a path's place, which stands for every command; and so is
//! the opening line of one of the program's formats ([`OPENINGS`]), which is no command.

use std::path::Path;

use munus_cli::{Command, Tree};
use wire::{Open, Outcome, Reason};

use super::shell::MISREAD;
use super::{Given, run};

/// The opening line of each of the program's formats that begins `munus ` and is no command, the
/// file that writes it, and that file's text, in which a test finds it.
pub const OPENINGS: [(&str, &str, &str); 5] = [
    (
        "munus export",
        "crates/contexts/plane/ports/store/src/kept/export.rs",
        include_str!("../../../../../../crates/contexts/plane/ports/store/src/kept/export.rs"),
    ),
    (
        "munus anchor",
        "crates/contexts/plane/ports/store/src/kept/anchor.rs",
        include_str!("../../../../../../crates/contexts/plane/ports/store/src/kept/anchor.rs"),
    ),
    (
        "munus postgres backup",
        "crates/contexts/plane/infrastructure/store-postgres/src/operator.rs",
        include_str!(
            "../../../../../../crates/contexts/plane/infrastructure/store-postgres/src/operator.rs"
        ),
    ),
    (
        "munus release approval v1",
        "packaging/approval.py",
        include_str!("../../../../../../packaging/approval.py"),
    ),
    (
        "munus allowed signers v1",
        "packaging/approval.py",
        include_str!("../../../../../../packaging/approval.py"),
    ),
];

/// Returns the words of `line` after the program's name, as a POSIX shell
/// splits them: at spaces outside quotes; a single-quoted span taken as it is;
/// a double-quoted span as one word too, a backslash in it taking the next
/// character as it is where that is `"`, `\`, `$` or a backtick, and kept
/// before any other; a backslash outside quotes taking the next character as
/// it is. None when the line does not start with `munus`, or leaves a quote
/// open.
pub fn words_of(line: &str) -> Option<Vec<String>> {
    let mut words: Vec<String> = Vec::new();
    let mut word: Option<String> = None;
    let mut quote: Option<char> = None;
    let mut letters = line.chars().peekable();
    while let Some(letter) = letters.next() {
        match (quote, letter) {
            (None, '\'' | '"') => {
                quote = Some(letter);
                word.get_or_insert_with(String::new);
            }
            (Some(open), _) if open == letter => quote = None,
            (None, ' ') => words.extend(word.take()),
            (None, '\\') => word.get_or_insert_with(String::new).extend(letters.next()),
            (Some('"'), '\\') => {
                let word = word.get_or_insert_with(String::new);
                if !letters
                    .peek()
                    .is_some_and(|next| matches!(next, '"' | '\\' | '$' | '`'))
                {
                    word.push(letter);
                }
                word.extend(letters.next());
            }
            (_, letter) => word.get_or_insert_with(String::new).push(letter),
        }
    }
    words.extend(word);
    let program = words.first().map(String::as_str) == Some("munus");
    (program && quote.is_none()).then(|| words.into_iter().skip(1).collect())
}

/// Returns each command `text` quotes, as [`quotes`] finds them, without their lines.
pub fn quoted(text: &str) -> Vec<String> {
    quotes(text).into_iter().map(|(_, line)| line).collect()
}

/// Returns each command `text` quotes, with the number of the line it starts on: each span in
/// backticks, a span's line breaks read as spaces, and each line of a fenced block, one that ends
/// ` \` joined to the next as a shell joins them, that begins `munus `; the fenced ones first.
pub fn quotes(text: &str) -> Vec<(usize, String)> {
    let mut lines: Vec<(usize, String)> = Vec::new();
    let mut prose: Vec<(usize, &str)> = Vec::new();
    let mut fenced = false;
    let mut continued = false;
    for (at, line) in text.lines().enumerate() {
        let number = at + 1;
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continued = false;
        } else if fenced {
            let line = line.trim();
            let joined = line.strip_suffix('\\').map(str::trim_end);
            match lines.last_mut().filter(|_| continued) {
                Some((_, last)) => {
                    last.push(' ');
                    last.push_str(joined.unwrap_or(line));
                }
                None => lines.push((number, joined.unwrap_or(line).to_owned())),
            }
            continued = joined.is_some();
        } else {
            prose.push((number, line));
        }
    }
    let mut number = prose.first().map_or(1, |(number, _)| *number);
    let mut inside = false;
    let mut span = String::new();
    for (at, line) in prose {
        for (piece, part) in line.split('`').enumerate() {
            if piece > 0 {
                if inside {
                    lines.push((number, std::mem::take(&mut span)));
                } else {
                    number = at;
                }
                inside = !inside;
            }
            if inside {
                span.push_str(part);
            }
        }
        if inside {
            span.push(' ');
        }
    }
    lines.retain(|(_, line)| line.starts_with("munus "));
    lines
}

/// Returns `words` with each word in angle brackets given its value from the leaf they call on
/// `tree`, as this module's head says; or what is wrong.
pub fn filled(tree: &Tree, words: &[String]) -> Result<Vec<String>, String> {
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

/// Returns what is wrong with the command `line`, a quote of a text, run on `tree` in the
/// census's own place: a refusal for a reason that says it was misread, or, for a `describe` that
/// holds no word in angle brackets, `unknown_name`; nothing where it is one of [`OPENINGS`], or a
/// leaf's path alone, or `<path>` in the place of a path, alone or with `--help`, which stands for
/// every command. It is read as this module's head says: up to the shell's first operator, a
/// synopsis's brackets taken away, and a line with an elision read for its leaf and its options.
pub fn misread(tree: &Tree, line: &str, place: &Path) -> Option<String> {
    if OPENINGS.iter().any(|(opening, _, _)| *opening == line) {
        return None;
    }
    let Some(words) = words_of(cut(line)) else {
        return Some(format!("`{line}` is no line of the program"));
    };
    if words.first().is_some_and(|word| word == "<path>")
        && words.len() <= 2
        && words.get(1).is_none_or(|word| word == munus_cli::HELP)
    {
        return None;
    }
    let words: Vec<String> = (words.iter())
        .map(|word| {
            word.trim_start_matches('[')
                .trim_end_matches(']')
                .to_owned()
        })
        .collect();
    if let Some(elided) = words.iter().position(|word| word.contains('…')) {
        return elision(tree, line, &words, elided);
    }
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

/// Returns `line` up to the first word, outside quotes, that is an operator of the shell: one
/// that begins with `|`, `>`, `&` or `;`, or with `<` where it is not a word in angle brackets
/// ([`bracketed`]).
fn cut(line: &str) -> &str {
    let mut quote = None;
    let mut starts = true;
    for (at, letter) in line.char_indices() {
        match (quote, letter) {
            (None, '\'' | '"') => quote = Some(letter),
            (Some(open), _) if open == letter => quote = None,
            (None, '|' | '>' | '&' | ';') if starts => return before(line, at),
            (None, '<') if starts && !bracketed(line.get(at..).unwrap_or_default()) => {
                return before(line, at);
            }
            _ => {}
        }
        starts = quote.is_none() && letter == ' ';
    }
    line
}

/// Returns `line` before the character at `at`, without the spaces that end it.
fn before(line: &str, at: usize) -> &str {
    line.get(..at).unwrap_or(line).trim_end()
}

/// Whether `rest` opens with a word in angle brackets, as `<key>`, or `<key>]` in a synopsis.
fn bracketed(rest: &str) -> bool {
    (rest.split(' ').next()).is_some_and(|word| word.trim_end_matches(']').ends_with('>'))
}

/// Returns what is wrong with `words`, the words of `line` with an elision at `elided`: the words
/// before it name no leaf of `tree`, or an option of the line is not that leaf's.
fn elision(tree: &Tree, line: &str, words: &[String], elided: usize) -> Option<String> {
    let before = words.get(..elided).unwrap_or_default();
    let Some(leaf) = (1..=before.len()).rev().find_map(|ends| {
        tree.command(&before.get(..ends)?.join(" "))
            .map(Command::leaf)
    }) else {
        return Some(format!("`{line}` names no leaf before its `…`"));
    };
    let template = leaf.template.as_str();
    let unknown = (words.iter()).find(|word| {
        word.starts_with("--")
            && ![' ', ']']
                .iter()
                .any(|after| template.contains(&format!("{word}{after}")))
            && !template.ends_with(word.as_str())
    });
    unknown.map(|option| {
        format!(
            "`{line}` gives `{option}`, which `{}` does not take",
            leaf.path
        )
    })
}

/// Each opening line of [`OPENINGS`] is one that its file writes.
///
/// Scenario: each of the five opening lines, and the text of the file named beside it.
///
/// Expected behavior:
/// - each file's text holds its line as a string's start, after a quote.
#[test]
fn each_format_s_opening_line_is_one_its_file_writes() {
    for (opening, file, text) in OPENINGS {
        assert!(
            text.contains(&format!("\"{opening}")),
            "{file} writes no `{opening}`"
        );
    }
}

/// A span in double quotes is one word, as a shell reads it, and a backslash in it takes the
/// next character as it is only where that is one a shell lets it take.
///
/// Scenario: a send whose `--text` is several words in double quotes; one whose double quotes
/// hold single quotes; one whose double quotes hold `\"`, `\\` and `\d`; and one that leaves a
/// double quote open.
///
/// Expected behavior:
/// - the first gives `what is 2+2?` as one word, after `--text`;
/// - the second keeps its single quotes inside that word, `translate 'bonjour'`;
/// - the third gives `a "b" \ \d`, the backslash kept before `d`;
/// - the last is no line.
#[test]
fn a_span_in_double_quotes_is_one_word() {
    assert_eq!(
        words_of(r#"munus send agent/bob --text "what is 2+2?""#),
        Some(
            ["send", "agent/bob", "--text", "what is 2+2?"]
                .map(str::to_owned)
                .to_vec()
        )
    );
    assert_eq!(
        words_of(r#"munus send agent/translator --text "translate 'bonjour'""#),
        Some(
            ["send", "agent/translator", "--text", "translate 'bonjour'"]
                .map(str::to_owned)
                .to_vec()
        )
    );
    assert_eq!(
        words_of(r#"munus send agent/bob --text "a \"b\" \\ \d""#),
        Some(
            ["send", "agent/bob", "--text", r#"a "b" \ \d"#]
                .map(str::to_owned)
                .to_vec()
        )
    );
    assert_eq!(words_of(r#"munus send agent/bob --text "open"#), None);
}
