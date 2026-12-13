// SPDX-License-Identifier: Apache-2.0
//! npm's file: every `npm publish` of the workflow, a dry run's among them, names the file it
//! publishes by a path that npm can only read as a file, one that opens with `./`, `../` or `/`.
//! npm reads a bare `folder/file` as GitHub's shorthand for a repository, `github:folder/file`,
//! and asks git for it, so a publish of `artefacts/<package>.tgz` fails before any upload; the
//! release `0.1.0-alpha.2`'s first publishing run did.

use serde_json::Value;

use super::at;
use crate::finding::Finding;
use crate::release::parsed;

/// The finding of each `npm publish` of the workflow `text` whose file is not named from a path
/// that npm reads as a file alone; none for a text that cannot be parsed, which the shape's rules
/// find.
#[must_use]
pub fn npm(text: &str) -> Vec<Finding> {
    parsed::document(text).map_or_else(
        |_| Vec::new(),
        |document| files(text, &parsed::jobs(&document)),
    )
}

/// What runs npm's publishing, a dry run's or not.
const PUBLISH: &str = "npm publish";

/// The openings of a path that npm reads as a file alone.
const PATHS: [&str; 3] = ["./", "../", "/"];

/// The finding of each `npm publish` of `jobs`, the workflow `text`'s, whose file is not named
/// from a path that npm reads as a file alone.
fn files(text: &str, jobs: &[(&str, &Value)]) -> Vec<Finding> {
    let mut found = Vec::new();
    for (id, job) in jobs {
        for step in parsed::steps(job) {
            for executed in parsed::executed(step) {
                for publish in executed
                    .split([';', '&', '|'])
                    .filter(|command| command.contains(PUBLISH))
                {
                    if !named(publish) {
                        found.push(at(
                            parsed::line_of_job(text, id),
                            &format!(
                                "The job `{id}` hands `npm publish` a file that npm may read as a package's name or GitHub's shorthand for a repository: `{}`",
                                publish.trim()
                            ),
                            "Name the file from `./`, as `\"./$file\"`, or by its whole path, so that npm reads it as a file alone.",
                        ));
                    }
                }
            }
        }
    }
    found
}

/// Whether the command `publish` names its file, its last word, by a path that npm reads as a
/// file alone.
fn named(publish: &str) -> bool {
    publish
        .split_whitespace()
        .last()
        .map(|word| word.trim_matches(['"', '\'']))
        .is_some_and(|file| PATHS.iter().any(|opening| file.starts_with(opening)))
}

#[cfg(test)]
mod tests {
    use super::files;
    use crate::release::parsed;

    /// Returns the findings' messages of the workflow `text`.
    fn said(text: &str) -> Vec<String> {
        let document = parsed::document(text).unwrap();
        files(text, &parsed::jobs(&document))
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    /// An `npm publish`, a dry run's or not, names its file from `./`, `../` or `/`, or is a
    /// finding.
    ///
    /// Scenario: a workflow whose one job runs `npm publish` in a loop over `"$file"`, then the
    /// same with `"./$file"`, `../x.tgz` and `/w/x.tgz`; one whose dry run names
    /// `"artefacts/$PACKAGE"`; and one whose publish names no file.
    ///
    /// Expected behavior:
    /// - `"$file"`, `"artefacts/$PACKAGE"` and no file are each one finding, naming the job and
    ///   GitHub's shorthand;
    /// - `"./$file"`, `../x.tgz` and `/w/x.tgz` are none.
    #[test]
    fn npm_publish_names_its_file_by_a_path() {
        let job = |line: &str| {
            format!("jobs:\n  publish-npm:\n    steps:\n      - run: |\n          {line}\n")
        };
        let bare = job(
            "while read -r file; do npm publish --provenance --tag \"$tag\" \"$file\"; done < left.txt",
        );
        let dry = job("npm publish --dry-run --tag \"$tag\" \"artefacts/$PACKAGE\"");
        let none = job("npm publish --tag \"$tag\"");

        for text in [&bare, &dry, &none] {
            let found = said(text);
            assert_eq!(found.len(), 1, "{text}");
            assert!(
                found[0].contains("`publish-npm`") && found[0].contains("GitHub's shorthand"),
                "{found:?}"
            );
        }
        for file in ["\"./$file\"", "../x.tgz", "/w/x.tgz"] {
            let text = job(&format!("npm publish --provenance --tag \"$tag\" {file}"));
            assert_eq!(said(&text), Vec::<String>::new(), "{file}");
        }
    }
}
