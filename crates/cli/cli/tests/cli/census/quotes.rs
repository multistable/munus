// SPDX-License-Identifier: Apache-2.0
//! The reader of a command that a text quotes, which the skills' test and the pages' test share.
//!
//! A command is quoted where a span in backticks, or a line of a fenced block, begins `munus `; a
//! fenced line that ends ` \` goes on with the next, as a shell reads them, and its words are
//! those a shell reads, a span in single or double quotes one word ([`words_of`]). Of the shell's
//! other forms the reader knows two: a redirect of what the command prints, the word `>` and the
//! word after it, which it skips, the words after them still the command's; and a last word `&`,
//! which it drops. Any other, as `|`, `;`, `<`, `&&` or `2>`, goes to the program as written. A
//! synopsis's brackets, as `[--key <key>]`, are taken away, its words kept. A word that holds a
//! part in angle brackets and does not begin `-` ([`placeholder`]), as `<dir>`, `<role>/<key>` or
//! `https://<host>`, is given the value that the first of the leaf's examples to have one gives
//! after the same word, as `data` after `--data`; else, after an option, the default the leaf
//! declares for it; else, where the whole word is in angle brackets, the word itself without its
//! brackets, and where it is not, the word as written. The reader holds nothing of the rest of
//! such a word: `https://<host>` is given the example's server whatever its scheme. A word that
//! begins `-`, as `--data=<dir>`, always goes as written. An elision, `…`, is dropped where it is a
//! word alone, and a word that holds one is given a value as a word in angle brackets is.
//!
//! Each quoted line is run, as the census runs a line, in the census's own place, whose plane is
//! the test's and which reaches no server, its `--data` a folder of a place of the test's own, so
//! that a run keeps nothing beside the crate: a line refused for a reason that says it was misread
//! ([`MISREAD`]), by the reader or by the leaf, is a finding, and so is a `describe` that holds no
//! word in angle brackets and is refused `unknown_name`, a line with an elision as any other. A
//! line refused for anything else, past its form, is not: the reader holds that the program reads a
//! line, not that the line succeeds. A span that is a leaf's path alone, as `munus read`, names
//! the leaf, and is held to be one; and so is `<path>` in a path's place, alone or with `--help`,
//! which stands for every command.

use std::path::Path;

use munus_cli::{Command, Tree};
use wire::{Open, Outcome, Reason};

use super::shell::MISREAD;
use super::{Given, run};

/// Returns the words of `line` after the program's name, as a POSIX shell
/// splits them: at spaces outside quotes; a single-quoted span taken as it is;
/// a double-quoted span as one word too, a backslash in it taking the next
/// character as it is where that is `"`, `\`, `$` or a backtick, and kept
/// before any other; a backslash outside quotes taking the next character as
/// it is. None when the line does not start with `munus`, or leaves a quote
/// open.
pub fn words_of(line: &str) -> Option<Vec<String>> {
    shell_words(line).map(|words| words.into_iter().map(|(word, _)| word).collect())
}

/// Returns the words of `line` after the program's name, as [`words_of`] gives them, each with
/// whether it is plain: written with no quote and no backslash, so that a shell reads it as one of
/// its own forms where it is one.
fn shell_words(line: &str) -> Option<Vec<(String, bool)>> {
    let fresh = || (String::new(), true);
    let mut words: Vec<(String, bool)> = Vec::new();
    let mut word: Option<(String, bool)> = None;
    let mut quote: Option<char> = None;
    let mut letters = line.chars().peekable();
    while let Some(letter) = letters.next() {
        match (quote, letter) {
            (None, '\'' | '"') => {
                quote = Some(letter);
                word.get_or_insert_with(fresh).1 = false;
            }
            (Some(open), _) if open == letter => quote = None,
            (None, ' ') => words.extend(word.take()),
            (None, '\\') => {
                let (word, plain) = word.get_or_insert_with(fresh);
                *plain = false;
                word.extend(letters.next());
            }
            (Some('"'), '\\') => {
                let (word, _) = word.get_or_insert_with(fresh);
                if !letters
                    .peek()
                    .is_some_and(|next| matches!(next, '"' | '\\' | '$' | '`'))
                {
                    word.push(letter);
                }
                word.extend(letters.next());
            }
            (_, letter) => word.get_or_insert_with(fresh).0.push(letter),
        }
    }
    words.extend(word);
    let program = words.first().map(|(word, _)| word.as_str()) == Some("munus");
    (program && quote.is_none()).then(|| words.into_iter().skip(1).collect())
}

/// Returns `words`, a line's words as [`shell_words`] gives them, as a shell hands them to the
/// program: a last plain `&` dropped, and each plain `>` skipped with the word after it.
fn handed(mut words: Vec<(String, bool)>) -> Vec<String> {
    if words
        .last()
        .is_some_and(|(word, plain)| *plain && word == "&")
    {
        words.pop();
    }
    let mut handed = Vec::new();
    let mut words = words.into_iter();
    while let Some((word, plain)) = words.next() {
        if plain && word == ">" {
            words.next();
        } else {
            handed.push(word);
        }
    }
    handed
}

/// Whether `word` is wholly in angle brackets: it begins `<` and ends `>`, a synopsis's `]` aside,
/// as `<dir>`, `<role>/<key>` or `<key>]`.
fn angled(word: &str) -> bool {
    word.starts_with('<') && word.trim_end_matches(']').ends_with('>')
}

/// Whether `word` stands for a value: it holds a part in angle brackets, a `<` and a `>` after it,
/// and does not begin `-`, as `<dir>` or `https://<host>`; an option never does.
fn placeholder(word: &str) -> bool {
    let part = word
        .find('<')
        .is_some_and(|opens| word.get(opens..).is_some_and(|rest| rest.contains('>')));
    part && !word.starts_with('-')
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

/// Returns `words` with each word that stands for a value ([`placeholder`]) given its value from
/// the leaf they call on `tree`, as this module's head says; or what is wrong.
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
        if !placeholder(word) {
            given.push(word.clone());
            continue;
        }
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
        let bare = match word.find('>').filter(|_| angled(word)) {
            Some(closes) => word.get(1..closes).ok_or(format!("`{word}`"))?,
            None => word.as_str(),
        };
        given.push(example.or(default).unwrap_or_else(|| bare.to_owned()));
    }
    Ok(given)
}

/// Returns what is wrong with the command `line`, a quote of a text, run on `tree` in the
/// census's own place: a refusal for a reason that says it was misread, or, for a `describe` that
/// holds no word in angle brackets, `unknown_name`. Nothing where it is a leaf's path alone, or `<path>` in the place of a
/// path, alone or with `--help`, which stands for every command. It is read as this module's head
/// says.
pub fn misread(tree: &Tree, line: &str, place: &Path) -> Option<String> {
    let Some(words) = shell_words(line).map(handed) else {
        return Some(format!("`{line}` is no line of the program"));
    };
    if words.first().is_some_and(|word| word == "<path>")
        && words.len() <= 2
        && words.get(1).is_none_or(|word| word == munus_cli::HELP)
    {
        return None;
    }
    let words: Vec<String> = (words.iter())
        .map(|word| word.trim_start_matches('[').trim_end_matches(']'))
        .filter(|word| *word != "…")
        .map(|word| {
            if word.contains('…') {
                format!("<{word}>")
            } else {
                word.to_owned()
            }
        })
        .collect();
    if tree.command(&words.join(" ")).is_some() {
        return None;
    }
    let named = words.first().is_some_and(|leaf| leaf == "describe")
        && !words.iter().any(|word| placeholder(word));
    let mut words = match filled(tree, &words) {
        Ok(words) => words,
        Err(word) => return Some(format!("`{line}`: {word} is not filled")),
    };
    let data = words.iter().position(|word| word == "--data");
    let value = data.and_then(|at| words.get_mut(at + 1));
    if let Some(value) = value.filter(|value| !value.starts_with('-')) {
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
