// SPDX-License-Identifier: Apache-2.0
//! Reads the facts of files as the base holds them and as the change holds
//! them, so that nothing a change puts in the tree makes the reader of
//! `TEST-016` pass over a test.
//!
//! ast-grep never reads a file of the tree. It reads a copy of each text,
//! kept under cargo's target directory in a folder of this checkout's own
//! ([`folder`]), so that two checkouts that share a build folder never read
//! each other's copies. In a copy, the words that tell ast-grep to disregard
//! its matches are spelt otherwise at the same length ([`defused`]), so no
//! comment hides a test and every line and byte stays where it was. ast-grep
//! is started the one way, [`Invocation::parser`]; the copies follow `--`,
//! so no name reads as an option; and they go in batches, so a change of any
//! size fits a command line.
//!
//! Every copy with text owes an answer: `rust-file` or `python-file` matches
//! the root of every file that ast-grep reads. A copy with no answer was
//! passed over, as one too large for ast-grep is, and that is ast-grep's
//! failure for that file, never a file with no tests.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::context::Context;
use crate::doctor::Pinned;
use crate::finding::{Outcome, ToolFailure, relative};
use crate::known::branch::{LINE, at_base, batches};
use crate::known::facts::{self, Facts};
use crate::rules::parser;
use crate::system::{Invocation, Parser, System};

/// The folder under the target directory that holds each checkout's copies.
pub const FOLDER: &str = "xtask/known";

/// The words in a comment that tell ast-grep to disregard its matches.
pub const DISREGARD: &str = "ast-grep-ignore";

/// The same words, spelt so that ast-grep does not know them.
const DEFUSED: &str = "ast-grep-ign0re";

/// Returns `text` as ast-grep is given it: the words that tell it to
/// disregard its matches spelt otherwise, at the same length.
#[must_use]
pub fn defused(text: &str) -> String {
    text.replace(DISREGARD, DEFUSED)
}

/// Returns the folder of this checkout's copies: under [`FOLDER`], named by
/// a hash of the checkout's root (FNV-1a), so that a root has one folder.
#[must_use]
pub fn folder(context: &Context) -> PathBuf {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in context.root.to_string_lossy().bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    context.target.join(FOLDER).join(format!("{hash:016x}"))
}

/// Names which text of a file a copy holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    /// The text at the base.
    Base,
    /// The text of the change.
    Head,
}

impl Side {
    const fn folder(self) -> &'static str {
        match self {
            Self::Base => "base",
            Self::Head => "head",
        }
    }

    const fn shown(self) -> &'static str {
        match self {
            Self::Base => "the base",
            Self::Head => "the change",
        }
    }
}

/// Holds one text to read, as a file holds it on one side: which side it is, its file's path from the root,
/// and the text itself.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Held {
    side: Side,
    path: String,
    text: String,
}

impl Held {
    fn new(side: Side, path: &str, text: String) -> Self {
        Self {
            side,
            path: path.to_owned(),
            text,
        }
    }
}

/// Reads files at the base of a change, and as the change holds them. A
/// file that cannot be read, or that ast-grep gives no answer for, is a
/// failure of its own, kept in `failures`, and is left out of what is read,
/// so that one such file hides nothing of what the rest of the change does.
pub struct Reader<'a> {
    context: &'a Context,
    system: &'a dyn System,
    from: &'a str,
    /// The facts of every file read at the base, by its path.
    pub base: BTreeMap<String, Facts>,
    /// The facts of every file read as the change holds it, by its path.
    pub head: BTreeMap<String, Facts>,
    /// The change's text of every file read as the change holds it.
    pub texts: BTreeMap<String, String>,
    /// The failure of each file that could not be read.
    pub failures: Vec<ToolFailure>,
}

impl<'a> Reader<'a> {
    /// Returns a reader of the change measured from `from`.
    #[must_use]
    pub fn new(context: &'a Context, system: &'a dyn System, from: &'a str) -> Self {
        Self {
            context,
            system,
            from,
            base: BTreeMap::new(),
            head: BTreeMap::new(),
            texts: BTreeMap::new(),
            failures: Vec::new(),
        }
    }

    /// Reads each of `paths` that the base holds and that no read before
    /// took, at the base, and, unless it is among `deleted`, as the change
    /// holds it. Returns those of `paths` that the base holds, in order.
    ///
    /// # Errors
    ///
    /// Returns the failure of git, of a copy that cannot be written, or of
    /// ast-grep.
    pub fn read(&mut self, paths: &[&str], deleted: &[&str]) -> Result<Vec<String>, Outcome> {
        let unread: Vec<&str> = paths
            .iter()
            .copied()
            .filter(|path| !self.base.contains_key(*path))
            .collect();
        let at = at_base(self.system, &self.context.root, self.from, &unread)
            .map_err(Outcome::failed)?;
        let mut texts = Vec::new();
        for (path, text) in at {
            if !deleted.contains(&path.as_str()) {
                match self.changed(&path) {
                    Some(now) => texts.push(Held::new(Side::Head, &path, now)),
                    None => continue,
                }
            }
            texts.push(Held::new(Side::Base, &path, text));
        }
        let (mut was, mut now) = (BTreeMap::new(), BTreeMap::new());
        for (text, facts) in self.scan(&texts)? {
            match text.side {
                Side::Base => was.insert(text.path, facts),
                Side::Head => {
                    self.texts.insert(text.path.clone(), text.text);
                    now.insert(text.path, facts)
                }
            };
        }
        // A file is compared only when each side it holds was read.
        was.retain(|path: &String, _| deleted.contains(&path.as_str()) || now.contains_key(path));
        now.retain(|path, _| was.contains_key(path));
        self.base.extend(was);
        self.head.extend(now);
        Ok(paths
            .iter()
            .filter(|path| self.base.contains_key(**path))
            .map(|path| (*path).to_owned())
            .collect())
    }

    /// Reads, as the change holds them, each of `paths` that no read before
    /// took, into `head`; a file that cannot be read is a failure, and is
    /// left out.
    ///
    /// # Errors
    ///
    /// Returns the failure of a copy that cannot be written, or of ast-grep.
    pub fn added(&mut self, paths: &[String]) -> Result<(), Outcome> {
        let unread: Vec<&String> = paths
            .iter()
            .filter(|path| !self.head.contains_key(*path))
            .collect();
        let mut texts = Vec::new();
        for path in unread {
            if let Some(text) = self.changed(path) {
                texts.push(Held::new(Side::Head, path, text));
            }
        }
        for (text, facts) in self.scan(&texts)? {
            self.texts.insert(text.path.clone(), text.text);
            self.head.insert(text.path, facts);
        }
        Ok(())
    }

    /// Reads at the base each of `paths` that it holds and that no read
    /// before took, and returns those of `paths` that the base holds, in
    /// their order.
    ///
    /// # Errors
    ///
    /// Returns the failure of git, of a copy that cannot be written, or of
    /// ast-grep.
    pub fn at_base(&mut self, paths: &[String]) -> Result<Vec<String>, Outcome> {
        let unread: Vec<&str> = paths
            .iter()
            .map(String::as_str)
            .filter(|path| !self.base.contains_key(*path))
            .collect();
        let texts: Vec<Held> = at_base(self.system, &self.context.root, self.from, &unread)
            .map_err(Outcome::failed)?
            .into_iter()
            .map(|(path, text)| Held::new(Side::Base, &path, text))
            .collect();
        for (text, facts) in self.scan(&texts)? {
            self.base.insert(text.path, facts);
        }
        Ok(paths
            .iter()
            .filter(|path| self.base.contains_key(*path))
            .cloned()
            .collect())
    }

    /// The change's text of the file at `path`; one that cannot be read is a
    /// failure.
    fn changed(&mut self, path: &str) -> Option<String> {
        self.system
            .read(&self.context.root.join(path))
            .map_err(|why| {
                self.failures.push(ToolFailure::new(
                    "xtask",
                    &format!("The changed file `{path}` cannot be read: {why}"),
                    "Make the file readable as text, and run `cargo xtask verify` again.",
                ));
            })
            .ok()
    }

    /// Returns whether the change holds a file at `path`.
    #[must_use]
    pub fn exists(&self, path: &str) -> bool {
        let file = self.context.root.join(path);
        file.parent()
            .is_some_and(|folder| self.system.list(folder).contains(&file))
    }

    /// Writes a copy of each text and returns the facts that ast-grep gives
    /// of each that it answers for, in the order given. A text with no
    /// answer is a failure, and is left out.
    fn scan(&mut self, texts: &[Held]) -> Result<Vec<(Held, Facts)>, Outcome> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let folder = folder(self.context);
        let mut copies = Vec::new();
        for text in texts {
            let copy = folder.join(text.side.folder()).join(&text.path);
            write(self.system, &copy, &defused(&text.text))?;
            copies.push(copy.to_string_lossy().into_owned());
        }
        let given: Vec<&str> = copies.iter().map(String::as_str).collect();
        let mut answered = BTreeMap::new();
        for batch in batches(&given, LINE) {
            let batch: Vec<String> = batch.iter().map(|copy| (*copy).to_owned()).collect();
            let rules = facts::rules::over(&batch);
            let printed = run(self.context, self.system, &rules, &["--"], &batch)?;
            answered.extend(facts::read(&printed));
        }
        let mut read = Vec::new();
        for (text, copy) in texts.iter().zip(&copies) {
            match answered.remove(copy) {
                Some(facts) => read.push((text.clone(), facts)),
                None if text.text.trim().is_empty() => {
                    read.push((text.clone(), Facts::default()));
                }
                None => self.failures.push(passed_over(text)),
            }
        }
        Ok(read)
    }
}

/// Writes `text` at `path`, and returns the failure of `xtask` when it
/// cannot be written.
fn write(system: &dyn System, path: &Path, text: &str) -> Result<(), Outcome> {
    system.write(path, text).map_err(|why| {
        Outcome::failed(ToolFailure::new(
            "xtask",
            &format!("`{}` cannot be written: {why}", path.display()),
            "Make the target directory writable, and run `cargo xtask verify` again.",
        ))
    })
}

/// Writes the base's copy of each `(path, text)` in this checkout's folder
/// of copies, and returns where each was written, in order.
///
/// # Errors
///
/// Returns the failure of `xtask` when a copy cannot be written.
pub fn written(
    context: &Context,
    system: &dyn System,
    base: &[(String, String)],
) -> Result<Vec<String>, Outcome> {
    let copies = folder(context).join(Side::Base.folder());
    let mut written = Vec::new();
    for (path, text) in base {
        let copy = copies.join(path);
        write(system, &copy, &defused(text))?;
        written.push(copy.to_string_lossy().into_owned());
    }
    Ok(written)
}

/// Runs ast-grep with the inline `rules` over `files` of the tree, under the
/// tool's own configuration, and returns what it printed, one match a line
/// as JSON. The stages that read a file of the tree in place, a model's tests
/// and a `conftest.py`, read it so; the copies of [`Reader`] follow `--`.
///
/// # Errors
///
/// Returns the failure of ast-grep when it cannot run or fails.
pub fn scanned(
    context: &Context,
    system: &dyn System,
    rules: &str,
    files: &[String],
) -> Result<String, Outcome> {
    run(context, system, rules, &[], files)
}

/// Runs ast-grep with the inline `rules` over `files`, given after
/// `separator`, under the tool's own configuration.
fn run(
    context: &Context,
    system: &dyn System,
    rules: &str,
    separator: &[&str],
    files: &[String],
) -> Result<String, Outcome> {
    let tool = parser::tool(context);
    let mut args = vec!["--inline-rules", rules, "--json=stream"];
    args.extend_from_slice(separator);
    args.extend(files.iter().map(String::as_str));
    let invocation = Invocation::parser(Parser::Scan, &context.home, &args, &context.root);
    let output = tool.launch(system, &invocation)?;
    let judged = tool.judge(&invocation, &output, Vec::new());
    if !judged.failures.is_empty() {
        return Err(judged);
    }
    Ok(output.stdout)
}

/// Returns a file as ast-grep printed it, by the path it was given in
/// `files`: made relative to the root when it printed it absolute.
#[must_use]
pub fn given(file: String, files: &[String], context: &Context) -> String {
    if files.contains(&file) {
        file
    } else {
        relative(&file, &context.root)
    }
}

/// The failure of ast-grep for a text that it gave no answer for.
fn passed_over(text: &Held) -> ToolFailure {
    ToolFailure::new(
        Pinned::AstGrep.name(),
        &format!(
            "`ast-grep scan` gave no answer for `{}` as {} holds it, a file of {} bytes, so its tests cannot be read.",
            text.path,
            text.side.shown(),
            text.text.len()
        ),
        "Split the file if it is too large for ast-grep, which passes over one of some 500,000 lines, or make it UTF-8; else run `ast-grep scan` over it alone to read what stops it.",
    )
}

#[cfg(test)]
mod tests {
    use super::defused;

    /// The words that make ast-grep disregard its matches are spelt otherwise
    /// in a copy, and nothing moves.
    ///
    /// Scenario: a text that holds the words in a line comment above a test,
    /// in a block comment after code, and in a string.
    ///
    /// Expected behavior:
    /// - the copy holds the words nowhere;
    /// - it holds as many bytes and as many lines, and every other byte is as
    ///   it was.
    #[test]
    fn the_words_that_make_ast_grep_disregard_are_spelt_otherwise_and_nothing_moves() {
        let marker = ["ast", "grep", "ignore"].join("-");
        let text = format!(
            "// {marker}: rust-skip\n#[test]\nfn t() {{}} /* {marker} */\nconst S: &str = \"{marker}\";\n"
        );

        let copy = defused(&text);

        assert!(!copy.contains(&marker));
        assert_eq!(
            (copy.len(), copy.lines().count()),
            (text.len(), text.lines().count())
        );
        assert_eq!(copy.replace("ign0re", "ignore"), text);
    }
}
