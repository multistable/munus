// SPDX-License-Identifier: Apache-2.0
//! The hand-written pages under `docs/` and the READMEs, against the program: every command one
//! quotes is one the program reads, read as `quotes` reads one, each span in backticks and each
//! line of a block fenced in backticks that begins `munus `. A page that `cargo xtask gen` writes
//! ([`GENERATED`]) is not read: its source is a registry. Nor is a hub, which is no page. The
//! opening line of one of the program's formats ([`OPENINGS`]) is no command on the page that
//! shows the format, and is read as one on any other.
//!
//! Not read: a line that begins otherwise, as the fourteen fenced lines of `docs/a2a.md` that begin
//! `MUNUS_KEY=`, which the tests of `examples/a2a-client` and `examples/a2a-agent` run as the page
//! writes them, and `uvx munus describe` and `npx @munus/munus describe` of `docs/release.md`,
//! which run the program a registry publishes; a line after a prompt, `$ `; and a block set off by
//! its indent or fenced in `~~~`, which no page holds. And a line the program refuses for a reason
//! other than a misreading passes: this test holds that the program reads a line, not that the
//! line succeeds.

use std::path::{Path, PathBuf};

use super::quotes::{misread, quotes};
use crate::planted::Failed;
use crate::sessions::{Place, census_tree};

/// The pages under `docs/` that `cargo xtask gen` writes, from the folder: each reason's, their
/// index, the settings' and the events'.
const GENERATED: [&str; 4] = ["reasons", "reasons.md", "settings.md", "events.md"];

/// The opening line of each of the program's formats that begins `munus ` and is no command, the
/// page that shows the format, the file that writes it, and that file's text, in which a test
/// finds it.
const OPENINGS: [(&str, &str, &str, &str); 5] = [
    (
        "munus export",
        "docs/store.md",
        "crates/contexts/plane/ports/store/src/kept/export.rs",
        include_str!("../../../../../../crates/contexts/plane/ports/store/src/kept/export.rs"),
    ),
    (
        "munus anchor",
        "docs/store.md",
        "crates/contexts/plane/ports/store/src/kept/anchor.rs",
        include_str!("../../../../../../crates/contexts/plane/ports/store/src/kept/anchor.rs"),
    ),
    (
        "munus postgres backup",
        "docs/store.md",
        "crates/contexts/plane/infrastructure/store-postgres/src/operator.rs",
        include_str!(
            "../../../../../../crates/contexts/plane/infrastructure/store-postgres/src/operator.rs"
        ),
    ),
    (
        "munus release approval v1",
        "docs/release.md",
        "packaging/approval.py",
        include_str!("../../../../../../packaging/approval.py"),
    ),
    (
        "munus allowed signers v1",
        "docs/release.md",
        "packaging/approval.py",
        include_str!("../../../../../../packaging/approval.py"),
    ),
];

/// Each README of the repository, by its path from the root, and its text.
const READMES: [(&str, &str); 30] = [
    ("README.md", include_str!("../../../../../../README.md")),
    (
        "crates/cli/cli/README.md",
        include_str!("../../../../../../crates/cli/cli/README.md"),
    ),
    (
        "crates/cli/client/README.md",
        include_str!("../../../../../../crates/cli/client/README.md"),
    ),
    (
        "crates/cli/kit/README.md",
        include_str!("../../../../../../crates/cli/kit/README.md"),
    ),
    (
        "crates/connectors/a2a/README.md",
        include_str!("../../../../../../crates/connectors/a2a/README.md"),
    ),
    (
        "crates/contexts/plane/api/api-a2a/README.md",
        include_str!("../../../../../../crates/contexts/plane/api/api-a2a/README.md"),
    ),
    (
        "crates/contexts/plane/api/api-a2a/tests/a2a-v1.0.1/README.md",
        include_str!(
            "../../../../../../crates/contexts/plane/api/api-a2a/tests/a2a-v1.0.1/README.md"
        ),
    ),
    (
        "crates/contexts/plane/api/api-http/README.md",
        include_str!("../../../../../../crates/contexts/plane/api/api-http/README.md"),
    ),
    (
        "crates/contexts/plane/application/machine/README.md",
        include_str!("../../../../../../crates/contexts/plane/application/machine/README.md"),
    ),
    (
        "crates/contexts/plane/domain/kernel/README.md",
        include_str!("../../../../../../crates/contexts/plane/domain/kernel/README.md"),
    ),
    (
        "crates/contexts/plane/infrastructure/anchor-file/README.md",
        include_str!(
            "../../../../../../crates/contexts/plane/infrastructure/anchor-file/README.md"
        ),
    ),
    (
        "crates/contexts/plane/infrastructure/anchor-object/README.md",
        include_str!(
            "../../../../../../crates/contexts/plane/infrastructure/anchor-object/README.md"
        ),
    ),
    (
        "crates/contexts/plane/infrastructure/door-http/README.md",
        include_str!("../../../../../../crates/contexts/plane/infrastructure/door-http/README.md"),
    ),
    (
        "crates/contexts/plane/infrastructure/identity-oidc/README.md",
        include_str!(
            "../../../../../../crates/contexts/plane/infrastructure/identity-oidc/README.md"
        ),
    ),
    (
        "crates/contexts/plane/infrastructure/store-embedded/README.md",
        include_str!(
            "../../../../../../crates/contexts/plane/infrastructure/store-embedded/README.md"
        ),
    ),
    (
        "crates/contexts/plane/infrastructure/store-postgres/README.md",
        include_str!(
            "../../../../../../crates/contexts/plane/infrastructure/store-postgres/README.md"
        ),
    ),
    (
        "crates/contexts/plane/ports/door/README.md",
        include_str!("../../../../../../crates/contexts/plane/ports/door/README.md"),
    ),
    (
        "crates/contexts/plane/ports/identity/README.md",
        include_str!("../../../../../../crates/contexts/plane/ports/identity/README.md"),
    ),
    (
        "crates/contexts/plane/ports/store-suite/README.md",
        include_str!("../../../../../../crates/contexts/plane/ports/store-suite/README.md"),
    ),
    (
        "crates/contexts/plane/ports/store/README.md",
        include_str!("../../../../../../crates/contexts/plane/ports/store/README.md"),
    ),
    (
        "crates/hosts/munus/README.md",
        include_str!("../../../../../../crates/hosts/munus/README.md"),
    ),
    (
        "crates/utils/egress/README.md",
        include_str!("../../../../../../crates/utils/egress/README.md"),
    ),
    (
        "crates/utils/listen/README.md",
        include_str!("../../../../../../crates/utils/listen/README.md"),
    ),
    (
        "crates/utils/postgres-address/README.md",
        include_str!("../../../../../../crates/utils/postgres-address/README.md"),
    ),
    (
        "crates/wire/README.md",
        include_str!("../../../../../../crates/wire/README.md"),
    ),
    (
        "examples/a2a-agent/README.md",
        include_str!("../../../../../../examples/a2a-agent/README.md"),
    ),
    (
        "examples/a2a-client/README.md",
        include_str!("../../../../../../examples/a2a-client/README.md"),
    ),
    (
        "models/reference/README.md",
        include_str!("../../../../../../models/reference/README.md"),
    ),
    (
        "sdk/python/README.md",
        include_str!("../../../../../../sdk/python/README.md"),
    ),
    (
        "sdk/typescript/README.md",
        include_str!("../../../../../../sdk/typescript/README.md"),
    ),
];

/// Returns each page under `folder`, by its path from the root, and its text, in the order of
/// their paths: each Markdown file but a hub and those [`GENERATED`] names.
fn pages(folder: &Path) -> Result<Vec<(String, String)>, Failed> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(next) = folders.pop() {
        for entry in std::fs::read_dir(&next)? {
            let path = entry?.path();
            let named = path.strip_prefix(folder)?.to_string_lossy().into_owned();
            if GENERATED.contains(&named.as_str()) || path.ends_with("AGENTS.md") {
                continue;
            }
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "md") {
                let text = std::fs::read_to_string(&path)?;
                found.push((format!("docs/{named}"), text));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Every command a hand-written page or a README quotes is one the program reads and runs as it
/// is written.
///
/// Scenario: the census's tree, carrying the program's skills; each page under `docs/` but a hub and those `cargo xtask gen`
/// writes, and each README; and each command each quotes, read as `quotes` reads one, in the
/// census's own place.
///
/// Expected behavior:
/// - the pages and the READMEs quote commands;
/// - no quoted command but a format's opening on the page that shows it is refused for a reason
///   that says it was misread, a line with an elision aside where a required option is left
///   out, and no `describe` that holds no word in angle brackets is refused `unknown_name`: each
///   that is names its file and its line.
#[test]
fn every_command_a_page_or_a_readme_quotes_is_read_by_the_program() {
    let program = munus_cli::tree().unwrap();
    let tree = census_tree().unwrap().carrying(program.skills().to_vec());
    let place = Place::new("pages").unwrap();
    let docs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../docs");
    let mut texts = pages(&docs).unwrap();
    texts.extend(READMES.map(|(file, text)| (file.to_owned(), text.to_owned())));

    let mut read = 0;
    let mut misreads = Vec::new();
    for (file, text) in &texts {
        for (line, quote) in quotes(text) {
            read += 1;
            let shown = |(opening, page, _, _): &(&str, &str, &str, &str)| {
                *opening == quote && page == file
            };
            if OPENINGS.iter().any(shown) {
                continue;
            }
            misreads.extend(
                misread(&tree, &quote, place.root()).map(|why| format!("{file}:{line}: {why}")),
            );
        }
    }

    assert!(read > 100, "{read}");
    assert_eq!(misreads, Vec::<String>::new());
}

/// Each opening line of [`OPENINGS`] is one that its file writes, whole.
///
/// Scenario: each of the five opening lines, and the text of the file named beside it.
///
/// Expected behavior:
/// - each file's text holds its line as a string's start, after a quote, and ended there, by the
///   string's end or by a line feed.
#[test]
fn each_format_s_opening_line_is_one_its_file_writes() {
    for (opening, _, file, text) in OPENINGS {
        let whole = [format!("\"{opening}\""), format!("\"{opening}\\n")];
        assert!(
            whole.iter().any(|written| text.contains(written.as_str())),
            "{file} writes no `{opening}`"
        );
    }
}
