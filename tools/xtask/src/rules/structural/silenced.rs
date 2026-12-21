// SPDX-License-Identifier: Apache-2.0
//! The comments that silence a structural rule (`LINTS-002`): listed by `ast-grep run`, which
//! obeys none, in each language the stage reads, and each one that opens with `ast-grep-ignore` a
//! finding.

use std::path::Path;

use serde_json::Value;

use super::{SUPPRESSION, json_lines, start};
use crate::context::Context;
use crate::finding::{Finding, Outcome, relative};
use crate::stage::tool::Tool;
use crate::system::{Invocation, Parser, System};

/// The word that makes a comment a suppression, when it opens the comment's
/// text: what ast-grep 0.51.3 reads as one (`is_suppression_comment` in
/// `ast-grep-config`'s `combined.rs`).
const IGNORE: &str = "ast-grep-ignore";

/// Returns a finding for each comment of `folders` that silences a rule of
/// ast-grep, read by the language and the kinds of the syntax tree that
/// `(language, kinds)` names as holding a comment.
pub fn silenced(
    tool: &Tool,
    system: &dyn System,
    context: &Context,
    (language, kinds): (&str, &str),
    folders: &[String],
) -> Outcome {
    let mut args = vec!["--lang", language, "--kind", kinds, "--json=stream"];
    args.extend(folders.iter().map(String::as_str));
    let comments = Invocation::parser(Parser::Run, &context.home, &args, &context.root);
    match tool.launch(system, &comments) {
        // `ast-grep run` exits 1 when nothing matches, as grep does, and
        // says nothing: folders with no comment.
        Ok(output)
            if output.code == Some(1)
                && output.stdout.trim().is_empty()
                && output.stderr.trim().is_empty() =>
        {
            Outcome::default()
        }
        Ok(output) => tool.judge(
            &comments,
            &output,
            suppressions(&output.stdout, &context.root),
        ),
        Err(failed) => failed,
    }
}

/// Returns a finding of [`SUPPRESSION`] for each comment that `ast-grep run
/// --kind` printed whose text, from its first letter, opens with the word
/// that `IGNORE` holds, as ast-grep reads a suppression: a comment that names the word
/// in its prose silences nothing, and is none. Each line of a doc comment is
/// a comment of its own, so no line here opens with the word.
#[must_use]
pub fn suppressions(stdout: &str, root: &Path) -> Vec<Finding> {
    json_lines(stdout)
        .filter_map(|found| {
            let text = found.get("text").and_then(Value::as_str)?;
            let from_a_letter = text.trim_start_matches(|c: char| !c.is_alphabetic());
            from_a_letter.starts_with(IGNORE).then_some(())?;
            let file = found.get("file").and_then(Value::as_str)?;
            Some(Finding::new(
                SUPPRESSION,
                &relative(file, root),
                start(&found),
                "The comment silences a structural rule with `ast-grep-ignore`, and no stage judges its reason where it sits",
                "Remove the comment, and fix the finding it silences, or record the finding in `known.toml` with its reason",
            ))
        })
        .collect()
}
