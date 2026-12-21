// SPDX-License-Identifier: Apache-2.0
//! Check 8 and the merge's message: the file that whoever lands the change
//! wrote, with the trailers of the pull request's commits put into it.
//!
//! A squash keeps one message, so the `Test-Change` and `Known-Finding`
//! trailers of the branch would be lost with its commits. `land` gathers
//! them ([`gathered`]) from every commit that GitHub lists of the pull
//! request, oldest first, each line once. A merge of `main` into the branch
//! is one of those commits, and GitHub lists none of `main`'s own beside it:
//! a trailer on it answers for what the merge's resolution did to a test,
//! and the stages read it on the branch, so it is gathered like any other.
//! A line that stands outside the trailers of its message's last paragraph
//! is one that git, and so no stage, read on the branch: it is gathered all
//! the same, with a note that names its commit.
//!
//! The lines go into the file's text ([`compose`]): at the top of its last
//! paragraph where that is trailers alone, the `Co-Authored-By` line, and
//! else as a last paragraph of their own. The file itself is refused when:
//!
//! - it holds a `Test-Change`, a `Known-Finding` or a `Signed-off-by` line:
//!   the first two are the commits' to bring, and a sign-off is a person's,
//!   on their own commit;
//! - its last paragraph holds a `Co-Authored-By` line beside a line that is
//!   no trailer, so that git would read no trailer of the merge;
//! - a commit of the pull request carries a `Co-Authored-By` line, and the
//!   message does not end with one, as `CONTRIBUTING.md` asks of what an
//!   agent wrote.
//!
//! No check holds what a message says beyond its trailers. `docs/review.md`,
//! under "What is read", says that no read judges it, and from what whoever
//! lands the change writes it.

use crate::finding::Finding;
use crate::known::branch::{KNOWN_FINDING, TEST_CHANGE};

use super::github::Commit;
use super::{STEPS, refusal};

/// The trailer that names the model that wrote a change.
pub const ATTRIBUTION: &str = "Co-Authored-By";

/// The trailer by which a person certifies their own commit.
const SIGN_OFF: &str = "Signed-off-by";

/// The trailers that `land` gathers from the commits.
const GATHERED: [&str; 2] = [TEST_CHANGE, KNOWN_FINDING];

/// Holds the merge's message, and the notes on how it was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composed {
    /// The message, the gathered trailers in it.
    pub text: String,
    /// A note for each trailer that no stage read on the branch.
    pub notes: Vec<String>,
}

/// Holds what the commits of a pull request give the merge's message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gathered {
    /// Each `Test-Change` and `Known-Finding` line, once, in the commits'
    /// order, a folded line joined.
    pub lines: Vec<String>,
    /// A note for each line that stands where git reads no trailer.
    pub notes: Vec<String>,
    /// Whether a commit carries a `Co-Authored-By` line.
    pub attributed: bool,
}

/// One paragraph of a message: each line with its number in the text.
type Paragraph<'t> = Vec<(u32, &'t str)>;

/// Returns the key of a line that has a trailer's form: a word of letters,
/// digits and hyphens, a colon, then nothing or a space.
fn key(line: &str) -> Option<&str> {
    let (key, rest) = line.split_once(':')?;
    let word = !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    (word && (rest.is_empty() || rest.starts_with(' '))).then_some(key)
}

/// Returns whether `line` is a trailer under `wanted`, which git matches in
/// either case.
fn is(line: &str, wanted: &str) -> bool {
    key(line).is_some_and(|key| key.eq_ignore_ascii_case(wanted))
}

/// Returns whether `line` continues the trailer above it, as a folded line
/// does.
fn folded(line: &str) -> bool {
    line.starts_with([' ', '\t'])
}

/// Returns the paragraphs of `text`, which empty lines part.
fn paragraphs(text: &str) -> Vec<Paragraph<'_>> {
    let mut found: Vec<Paragraph<'_>> = Vec::new();
    let mut open = false;
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            open = false;
            continue;
        }
        let numbered = (u32::try_from(index + 1).unwrap_or(u32::MAX), line);
        match found.last_mut().filter(|_| open) {
            Some(paragraph) => paragraph.push(numbered),
            None => found.push(vec![numbered]),
        }
        open = true;
    }
    found
}

/// Returns the first line of `paragraph` that is neither a trailer nor the
/// folded line of one; none when the paragraph is trailers alone.
fn stray<'t>(paragraph: &Paragraph<'t>) -> Option<(u32, &'t str)> {
    paragraph
        .iter()
        .enumerate()
        .find(|(index, (_, line))| key(line).is_none() && (*index == 0 || !folded(line)))
        .map(|(_, numbered)| *numbered)
}

/// Returns the `Test-Change` and `Known-Finding` lines of `commits`, a merge
/// among them like any other, with a note for each that git does not read.
#[must_use]
pub fn gathered(commits: &[Commit]) -> Gathered {
    let mut found = Gathered::default();
    for commit in commits {
        let parts = paragraphs(&commit.message);
        for (index, paragraph) in parts.iter().enumerate() {
            let read = index + 1 == parts.len() && stray(paragraph).is_none();
            let mut lines = paragraph.iter().peekable();
            while let Some((_, line)) = lines.next() {
                found.attributed |= is(line, ATTRIBUTION);
                let Some(key) = key(line).filter(|_| GATHERED.iter().any(|kept| is(line, kept)))
                else {
                    continue;
                };
                let mut whole = line.trim_end().to_owned();
                while let Some((_, more)) = lines.next_if(|(_, next)| folded(next)) {
                    whole.push(' ');
                    whole.push_str(more.trim());
                }
                if !read {
                    found.notes.push(format!(
                        "The commit `{}` carries a `{key}` line outside the trailers of its message's last paragraph, where git reads none, so no stage read it on the branch; the merge's message holds it all the same.",
                        commit.id.chars().take(10).collect::<String>()
                    ));
                }
                if !found.lines.contains(&whole) {
                    found.lines.push(whole);
                }
            }
        }
    }
    found
}

/// Returns the merge's message: `text`, the text of the file `file`, with
/// the trailers of `commits` in it.
///
/// # Errors
///
/// Returns each refusal of the file, at its line.
pub fn compose(file: &str, text: &str, commits: &[Commit]) -> Result<Composed, Vec<Finding>> {
    let body = text.trim_end();
    let mut refused: Vec<Finding> = Vec::new();
    for (index, line) in body.lines().enumerate() {
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        if let Some(key) = GATHERED.iter().find(|kept| is(line, kept)) {
            refused.push(refusal(
                file,
                number,
                &format!(
                    "The merge's message holds a `{key}` line, and `land` gathers those from the pull request's commits, so the file's own would name what no commit answers for"
                ),
                "Take the line out of the file.",
            ));
        } else if is(line, SIGN_OFF) {
            refused.push(refusal(
                file,
                number,
                &format!(
                    "The merge's message holds a `{SIGN_OFF}` line, and a sign-off is a person's on their own commit, which a merge's message cannot give"
                ),
                "Take the line out of the file.",
            ));
        }
    }
    let parts = paragraphs(body);
    let last = parts.last();
    let strays = last.and_then(stray);
    let mixed = last
        .zip(strays)
        .filter(|(last, _)| last.iter().any(|(_, line)| is(line, ATTRIBUTION)));
    if let Some((_, (number, _))) = mixed {
        refused.push(refusal(
            file,
            number,
            &format!(
                "The last paragraph of the merge's message holds its `{ATTRIBUTION}` line beside a line that is no trailer, so git would read no trailer of the merge"
            ),
            &format!("Put an empty line above the `{ATTRIBUTION}` line."),
        ));
    }
    let gathered = gathered(commits);
    let mut lines: Vec<&str> = body.lines().collect();
    match last
        .filter(|_| strays.is_none())
        .and_then(|last| last.first())
    {
        Some((first, _)) => {
            let at = usize::try_from(first.saturating_sub(1)).unwrap_or(usize::MAX);
            let at = at.min(lines.len());
            lines.splice(at..at, gathered.lines.iter().map(String::as_str));
        }
        None if gathered.lines.is_empty() => {}
        None => {
            if !lines.is_empty() {
                lines.push("");
            }
            lines.extend(gathered.lines.iter().map(String::as_str));
        }
    }
    let ends = lines.last().is_some_and(|line| is(line, ATTRIBUTION));
    if gathered.attributed && !ends && mixed.is_none() {
        refused.push(refusal(
            file,
            u32::try_from(body.lines().count()).unwrap_or(u32::MAX),
            &format!(
                "The merge's message ends with no `{ATTRIBUTION}` line, and a commit of the pull request carries one"
            ),
            &format!(
                "End the file with the `{ATTRIBUTION}` line that names the model that wrote the change, in a paragraph of its own, as `{STEPS}` says under \"Who answers for a contribution\"."
            ),
        ));
    }
    if refused.is_empty() {
        Ok(Composed {
            text: format!("{}\n", lines.join("\n")),
            notes: gathered.notes,
        })
    } else {
        Err(refused)
    }
}

#[cfg(test)]
mod tests {
    use super::{Commit, Gathered, gathered};

    /// Returns a commit with `message`.
    fn commit(id: &str, message: &str) -> Commit {
        Commit {
            id: id.to_owned(),
            message: message.to_owned(),
            tree: String::new(),
            parents: Vec::new(),
        }
    }

    /// The trailers of every commit are gathered oldest first, each once, a folded line joined and a merge's among them.
    ///
    /// Scenario: four commits, oldest first: one whose last paragraph is a
    /// `Test-Change` folded over two lines, a `Known-Finding` and a
    /// `Co-Authored-By`; a merge of `main` into the branch, whose message
    /// carries a `Test-Change` for what its resolution did; one whose last
    /// paragraph repeats the first commit's `Known-Finding` line as it is and
    /// adds a `Test-Change` under a key in lower case; and one with no
    /// trailer.
    ///
    /// Expected behavior:
    /// - the lines are the first commit's two, the folded one joined, then
    ///   the merge's, then the third commit's `test-change` as that commit
    ///   spells it: the repeated line is there once;
    /// - no note is made, since git reads each of them;
    /// - a commit carries a `Co-Authored-By` line.
    #[test]
    fn the_trailers_of_every_commit_are_gathered_oldest_first_each_once_a_merge_s_among_them() {
        let commits = [
            commit(
                "1111111111aaaaaaaaaa",
                "fix: one\n\nIt mends one.\n\nTest-Change: a.rs::old it moved\n  into the family\nKnown-Finding: TEST-017 \"a.rs: fn f() {\" kept for now\nCo-Authored-By: A Model\n",
            ),
            commit(
                "2222222222bbbbbbbbbb",
                "Merge `main` into the branch\n\nTest-Change: m.rs::merged the two sides' cases are one table\n",
            ),
            commit(
                "3333333333cccccccccc",
                "fix: two\n\nKnown-Finding: TEST-017 \"a.rs: fn f() {\" kept for now\ntest-change: b.rs::other its oracle moved\n",
            ),
            commit("4444444444dddddddddd", "fix: three\n\nIt mends three.\n"),
        ];

        let found = gathered(&commits);

        assert_eq!(
            found.lines,
            [
                "Test-Change: a.rs::old it moved into the family",
                "Known-Finding: TEST-017 \"a.rs: fn f() {\" kept for now",
                "Test-Change: m.rs::merged the two sides' cases are one table",
                "test-change: b.rs::other its oracle moved",
            ]
        );
        assert_eq!(found.notes, Vec::<String>::new());
        assert!(found.attributed);
    }

    /// A trailer that git does not read is gathered all the same, with a note that names its commit.
    ///
    /// Scenario: two commits. The first carries a `Test-Change` line in the
    /// body of its message, above a last paragraph of prose. The second
    /// carries a `Known-Finding` line in its last paragraph, beside a line
    /// of prose, so that the paragraph is no block of trailers.
    ///
    /// Expected behavior:
    /// - both lines are gathered, in the commits' order;
    /// - there is one note for each, which names the commit by the first ten
    ///   characters of its id and the trailer's key;
    /// - no commit carries a `Co-Authored-By` line.
    #[test]
    fn a_trailer_git_does_not_read_is_gathered_with_a_note_that_names_its_commit() {
        let commits = [
            commit(
                "1111111111aaaaaaaaaa",
                "fix: one\n\nTest-Change: a.rs::old it moved\n\nIt mends one.\n",
            ),
            commit(
                "3333333333cccccccccc",
                "fix: two\n\nIt mends two, and says so here.\nKnown-Finding: TEST-017 \"a.rs: fn f() {\" kept for now\n",
            ),
        ];

        let found = gathered(&commits);

        assert_eq!(
            found,
            Gathered {
                lines: vec![
                    "Test-Change: a.rs::old it moved".to_owned(),
                    "Known-Finding: TEST-017 \"a.rs: fn f() {\" kept for now".to_owned(),
                ],
                notes: vec![
                    "The commit `1111111111` carries a `Test-Change` line outside the trailers of its message's last paragraph, where git reads none, so no stage read it on the branch; the merge's message holds it all the same.".to_owned(),
                    "The commit `3333333333` carries a `Known-Finding` line outside the trailers of its message's last paragraph, where git reads none, so no stage read it on the branch; the merge's message holds it all the same.".to_owned(),
                ],
                attributed: false,
            }
        );
    }
}
