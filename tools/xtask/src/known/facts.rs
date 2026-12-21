// SPDX-License-Identifier: Apache-2.0
//! What `TEST-016` knows of a file: each test's name, its line, how many
//! oracles it holds, and whether it is marked to be skipped; each `mod` the
//! file declares in another file; and each comment that would silence the
//! reader. The facts come from ast-grep, the tree's one reader of syntax, run
//! with the rules of [`RULES`], and of [`rules::TYPESCRIPT`] for a scan of a
//! TypeScript file ([`rules::over`]), over a copy of the base's and of the
//! change's text of each file ([`crate::known::reader`]).
//!
//! - **A test** is a Rust function under an attribute whose path ends in
//!   `test` (`#[test]`, `#[<path>::test]`), with or without arguments, which
//!   may span lines, or under a `cfg_attr` one of whose attributes, after its
//!   condition, makes a test, and so on down, three deep: a fourth `cfg_attr`
//!   is not read. It stands in the file itself or in a `mod` with a body,
//!   where the harness collects it, never in a function's body or a `const`
//!   block. `TEST-005` and `TEST-017` read a test by the same text. A Python
//!   test is a function named `test…` at a module's top level or in a class
//!   named `Test…`, as pytest collects them. Its name is the enclosing
//!   modules or classes and its own name, joined with `::`. A TypeScript
//!   test is a call of `test` (or `test.skip`, `test.todo`, `test.only`)
//!   standing as a statement at the file's top level, whose first argument
//!   is a string, as the member writes every test: never one in a
//!   `describe` or another test, and never one named by a template. Its name
//!   is its string's text, decoded as the language reads it ([`literal`]),
//!   each space as `_`, so that a trailer names it in one word; two tests
//!   whose names differ only so are one name. The text itself is kept
//!   ([`Test::said`]), as Node names the test's case.
//! - **An oracle** is what a test asserts with. In Rust: an `assert!`,
//!   `assert_eq!`, `assert_ne!` or `assert_matches!` (or its `debug_` form),
//!   named alone or by its path, in its body; `#[should_panic]`; and its
//!   `expected`, when that is not the empty text. In Python: an `assert`
//!   statement; a call to `raises`, `warns` or a name opening with `assert`;
//!   and the `match` of `raises` or `warns`. In TypeScript: a call of
//!   `assert`, or of a name under it (`assert.equal`, `t.assert.ok`).
//! - **A skip** in Rust is an attribute `#[ignore]`, `#[cfg_attr(…, ignore)]`
//!   or `#[cfg(…)]` other than `#[cfg(test)]` on the test or a module around
//!   it, never on an item inside the test's body; an inner `#![cfg(…)]` other
//!   than `#![cfg(test)]` at a file's top skips every test of the file, and
//!   an inner skip in a module's body or a test's body the tests there.
//! - **A declared `mod`** is `mod <name>;`, a module that lives in another
//!   file. One that stands in a `mod` with a body or in a function's body is
//!   nested, and is not followed ([`crate::known::declared`]). A `#[path]` on
//!   it is not read.
//! - **An attribute** is read by its syntax, not its text: its own name, or a
//!   name among the arguments of `cfg_attr`, and `expected` among the
//!   arguments of `should_panic`. So each is read on one line or several,
//!   with a reason or not; and a name inside a string, a comment or a longer
//!   word is none. In Python it is a decorator `skip`, `skipif`, `skipIf`,
//!   `skipUnless`, `xfail` or `expectedFailure` on the test or its class; a
//!   call of `skip`, `xfail`, `importorskip` or `skipTest` in its body; or a
//!   `pytestmark` that names a skip at the module's top level. In TypeScript
//!   it is `test.skip`, `test.todo` or `test.only`; an options object of the
//!   `test` call that gives `skip`, `todo` or `expectFailure` other than
//!   `false`; or a statement in its body that calls `skip` or `todo` on a
//!   name, such as `t.skip()`.
//! - **A file is answered** when `rust-file`, `python-file` or
//!   `typescript-file` matches its root, as it does in every file that
//!   ast-grep reads: a file with no answer was passed over, and is never a
//!   file with no tests.
//!
//! **Not seen:** a test that a macro makes, and one under an attribute of
//! another name; an assertion that a called function makes, or that another
//! macro's arguments hold; a `cfg` made false elsewhere, as by a feature.

use std::collections::BTreeMap;

use serde_json::Value;

pub mod literal;
pub mod rules;

pub use rules::RULES;

/// Holds what one test promises.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Test {
    /// Its name in its file: the enclosing modules or classes and its own
    /// name, joined with `::`.
    pub name: String,
    /// The line of its `fn` or `def`, counted from 1.
    pub line: u32,
    /// How many oracles it holds.
    pub oracles: usize,
    /// Whether it is marked to be skipped.
    pub skipped: bool,
    /// A TypeScript test's own name as its string says it, decoded; none for
    /// a test of Rust or Python, named by its function.
    pub said: Option<String>,
}

/// Holds one `mod <name>;` of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declared {
    /// Its name.
    pub name: String,
    /// Its line, counted from 1.
    pub line: u32,
    /// Whether it stands anywhere but in the file itself.
    pub nested: bool,
    /// Whether it is marked to be skipped.
    pub skipped: bool,
}

/// Holds the facts of one file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// Its tests, in the order of their lines.
    pub tests: Vec<Test>,
    /// The `mod`s it declares in other files, in the order of their lines.
    pub declared: Vec<Declared>,
    /// Each comment that would silence the reader, by its line and its bytes.
    pub ignored: Vec<(u32, u64, u64)>,
}

/// One match of a rule.
#[derive(Clone, Debug)]
struct Match {
    rule: String,
    start: u64,
    end: u64,
    line: u32,
    name: String,
}

impl Match {
    fn holds(&self, other: &Self) -> bool {
        self.start <= other.start && other.end <= self.end
    }

    fn same(&self, other: &Self) -> bool {
        (self.start, self.end) == (other.start, other.end)
    }

    fn is(&self, fact: &str) -> bool {
        self.rule
            .split_once('-')
            .is_some_and(|(_, own)| own == fact)
    }
}

/// Returns the facts of each file that `ast-grep scan --json=stream` printed
/// an answer for, by the file as ast-grep printed it. A file whose root no
/// rule of the file matched is not here: ast-grep passed over it.
#[must_use]
pub fn read(stdout: &str) -> BTreeMap<String, Facts> {
    by_file(stdout)
        .into_iter()
        .filter(|(_, matches)| matches.iter().any(|found| found.is("file")))
        .map(|(file, matches)| (file, of_file(&matches)))
        .collect()
}

/// Returns the tests of each file that `ast-grep scan --json=stream` printed
/// matches for, by the file as ast-grep printed it, in the order of their
/// lines: what a reader that counts tests, and owes no answer for a file,
/// takes.
#[must_use]
pub fn tests(stdout: &str) -> BTreeMap<String, Vec<Test>> {
    by_file(stdout)
        .into_iter()
        .map(|(file, matches)| (file, of_file(&matches).tests))
        .collect()
}

/// The matches of each file, by the file as ast-grep printed it.
fn by_file(stdout: &str) -> BTreeMap<String, Vec<Match>> {
    let mut files: BTreeMap<String, Vec<Match>> = BTreeMap::new();
    for found in stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
    {
        if let Some((file, found)) = matched(&found) {
            files.entry(file).or_default().push(found);
        }
    }
    files
}

/// Reads one match, with the file it is in.
fn matched(found: &Value) -> Option<(String, Match)> {
    let text = |at: &[&str]| {
        at.iter()
            .try_fold(found, |value, key| value.get(key))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let number = |at: &[&str]| {
        at.iter()
            .try_fold(found, |value, key| value.get(key))
            .and_then(Value::as_u64)
    };
    let line = number(&["range", "start", "line"])?;
    Some((
        text(&["file"])?,
        Match {
            rule: text(&["ruleId"])?,
            start: number(&["range", "byteOffset", "start"])?,
            end: number(&["range", "byteOffset", "end"])?,
            // ast-grep counts lines from 0.
            line: u32::try_from(line + 1).unwrap_or(u32::MAX),
            name: text(&["metaVariables", "single", "NAME", "text"]).unwrap_or_default(),
        },
    ))
}

/// A TypeScript test's name: the text of its string, decoded, each space as
/// `_`.
fn sentence(string: &str) -> String {
    literal::decoded(string).replace(' ', "_")
}

/// The facts of one file, from its matches.
fn of_file(matches: &[Match]) -> Facts {
    let of = |fact: &'static str| matches.iter().filter(move |found| found.is(fact));
    let tests: Vec<&Match> = of("test").collect();
    // A `pytestmark` that names a skip, or an inner `#![cfg]` at the top.
    let whole_file = of("skip-file").next().is_some();
    // An inner skip stands on the innermost `mod` or test that holds it.
    let inner: Vec<&Match> = of("skip-inner")
        .filter_map(|skip| {
            matches
                .iter()
                .filter(|scope| (scope.is("scope") || scope.is("test")) && scope.holds(skip))
                .min_by_key(|scope| scope.end - scope.start)
        })
        .collect();
    // A skip of Rust stands on the item after it, so it holds the test; a
    // Python test may also skip by a call in its body, which it holds.
    let skipped = |item: &Match| {
        // In Python and TypeScript a skip in the test's body skips it; in
        // Rust an attribute on an item there does not.
        let inward = !item.rule.starts_with("rust");
        whole_file
            || of("skip").any(|skip| skip.holds(item) || (inward && item.holds(skip)))
            || inner.iter().any(|scope| scope.holds(item))
    };
    let mut found: Vec<Test> = tests
        .iter()
        .filter_map(|test| {
            let python = test.rule.starts_with("python");
            let mut scopes: Vec<&Match> = of("scope").filter(|scope| scope.holds(test)).collect();
            scopes.sort_by_key(|scope| scope.start);
            let nested = tests
                .iter()
                .any(|outer| outer.holds(test) && !outer.same(test));
            if python && (nested || scopes.iter().any(|scope| !scope.name.starts_with("Test"))) {
                return None;
            }
            let own = if test.rule.starts_with("typescript") {
                sentence(&test.name)
            } else {
                test.name.clone()
            };
            let mut names: Vec<&str> = scopes.iter().map(|scope| scope.name.as_str()).collect();
            names.push(&own);
            Some(Test {
                name: names.join("::"),
                line: test.line,
                oracles: matches
                    .iter()
                    .filter(|oracle| {
                        (oracle.is("oracle") || oracle.is("expected")) && test.holds(oracle)
                    })
                    .count(),
                skipped: skipped(test),
                said: (test.rule.starts_with("typescript")).then(|| literal::decoded(&test.name)),
            })
        })
        .collect();
    found.sort_by_key(|test| test.line);
    let mut declared: Vec<Declared> = of("declared")
        .map(|line| Declared {
            name: line.name.clone(),
            line: line.line,
            nested: of("deep").any(|deep| deep.same(line)),
            skipped: skipped(line),
        })
        .collect();
    declared.sort_by_key(|line| line.line);
    Facts {
        tests: found,
        declared,
        ignored: of("ignored")
            .map(|comment| (comment.line, comment.start, comment.end))
            .collect(),
    }
}
