// SPDX-License-Identifier: Apache-2.0
//! The places of the refusals, held to the pages of the tree: every place
//! that a refusal of `land` or of the guard stands at holds its words on a
//! line of its page, and a refusal of `land` stands at that line; each
//! refusal that `land` gives at a page stands at its own place, over pages
//! made from the places (`pages.rs`); and the standard's words on a record's
//! first line are the grammar `land` reads.
//!
//! The pages are read from the tree itself, each by a path written beside
//! the crate's folder, so that `verify` sees these tests read it and a change
//! to a page alone runs them.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use xtask::args::land::STANDARD;
use xtask::args::land::places::{
    A_DRAFT, AGAINST_MAIN, ALL, BY_LAND, FROM_OUTSIDE, GUARDS_MAIN, THE_CHECK, THE_RECORD,
    UP_TO_DATE, line_of,
};
use xtask::args::land::record::{OPENS, named};
use xtask::finding::Exit;
use xtask::system::{OsSystem, System};

use crate::fake::{Fake, exits, run};
use crate::{LAND, NOT_MERGED, Viewed, key, landable, pages};

/// Returns the file of the page `name`, from the root, by its written path:
/// none where `name` is no page of the places, which a test then reads as a
/// page missing from the tree.
fn page(name: &str) -> PathBuf {
    let written = [
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../AGENTS.md"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../CONTRIBUTING.md"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../GOVERNANCE.md"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/review.md"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/ci.yml"),
    ];
    written
        .into_iter()
        .find(|path| path.ends_with(name))
        .unwrap_or_default()
}

/// Every place of a refusal holds its words on a line of its page.
///
/// Scenario: each place that a refusal of `land` or of the guard before a
/// shell command stands at, with its page read from the tree.
///
/// Expected behavior:
/// - each page is in the tree, and holds its place's words on a line.
#[test]
fn every_place_of_a_refusal_holds_its_words_on_a_line_of_its_page() {
    for place in ALL {
        let text = OsSystem::default()
            .read(&page(place.page))
            .unwrap_or_default();

        assert!(
            line_of(&text, place.words).is_some(),
            "`{}` holds `{}` on no line",
            place.page,
            place.words
        );
    }
}

/// A refusal of `land` stands at the line of its page that states its rule.
///
/// Scenario: a draft, on a machine whose checkout holds the tree's own
/// `CONTRIBUTING.md`.
///
/// Expected behavior:
/// - `land` exits 1 with one finding, at the line of that page which says
///   how long a pull request is a draft, a line after the first;
/// - nothing is merged.
#[test]
fn a_refusal_of_land_stands_at_the_line_of_its_page_that_states_its_rule() {
    let text = OsSystem::default()
        .read(&page(A_DRAFT.page))
        .unwrap_or_default();
    let line = line_of(&text, A_DRAFT.words).unwrap_or_default();
    let viewed = Viewed {
        draft: true,
        ..Viewed::default()
    };
    let fake = landable()
        .with_file(&format!("/r/{}", A_DRAFT.page), &text)
        .answering(key::VIEW, viewed.printed());

    let run = run(LAND, &fake);

    assert!(line > 1, "{line}");
    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out.len(), 1, "{:?}", run.out);
    assert!(
        run.out[0].starts_with(&format!(
            "[land] CONTRIBUTING.md:{line}: The pull request #12 is a draft. — fix: "
        )),
        "{:?}",
        run.out
    );
    assert!(!fake.ran(key::MERGE));
}

/// The standard and `land` give a record's first line one grammar.
///
/// Scenario: the paragraph of `docs/review.md` on a record's first line,
/// read from the tree; and first lines made by its words: the opening
/// words and a full id alone, in a code span, and with free text after it;
/// the id in upper case; and the id one character short.
///
/// Expected behavior:
/// - the page gives the opening words that `land` reads a record by, an id
///   of forty hexadecimal characters in lower case, alone or in a code
///   span, and a rest of the line that is free;
/// - `land` reads each of the first three lines as naming the id, and the
///   last two as naming nothing.
#[test]
fn the_standard_and_land_give_a_record_s_first_line_one_grammar() {
    let standard = OsSystem::default()
        .read(&page(STANDARD))
        .unwrap_or_default();
    let said = standard
        .lines()
        .find(|line| line.starts_with("A record's first line is"))
        .unwrap_or_default();
    let id = "0123456789abcdef0123456789abcdef01234567";

    assert!(
        said.contains(&format!("is `{}`", OPENS.trim_end())),
        "{said}"
    );
    assert!(said.contains("forty hexadecimal characters in lower case"));
    assert!(said.contains("alone or in a code span"));
    assert!(said.contains("the rest of the line is free"));
    assert_eq!(named(&format!("{OPENS}{id}")), Some(id));
    assert_eq!(named(&format!("{OPENS}`{id}`")), Some(id));
    assert_eq!(
        named(&format!("{OPENS}`{id}`, read by a reader.")),
        Some(id)
    );
    assert_eq!(named(&format!("{OPENS}{}", id.to_uppercase())), None);
    assert_eq!(
        named(&format!("{OPENS}{}", id.get(..39).unwrap_or_default())),
        None
    );
}

/// A machine on which the pull request merges, whose checkout holds the
/// pages made from the places.
fn paged() -> Fake {
    pages::made().iter().fold(landable(), |fake, (page, text)| {
        fake.with_file(&format!("/r/{page}"), text)
    })
}

/// The machine of `paged`, on which `asked` is answered with `printed`.
fn answering(asked: &str, printed: &str) -> Fake {
    paged().answering(asked, exits(0, printed))
}

/// The machine of `paged`, with the pull request changed by `change`.
fn viewing(change: impl Fn(&mut Viewed)) -> Fake {
    let mut viewed = Viewed::default();
    change(&mut viewed);
    paged().answering(key::VIEW, viewed.printed())
}

/// Each refusal that `land` gives at a page stands at its own place.
///
/// Scenario: a machine whose checkout holds pages made from the places
/// themselves, each place's words on a line of its own; and on it, one at a
/// time, each refusal that `land` gives at a page: a checkout at another
/// commit, one that holds another path, and one that holds a marked file; a
/// pull request that is merged already, one against another branch, a
/// stranger's, and a draft; a head that no record names; a head on which
/// `ci-ok` has not run; a head behind `main`; and a merge that GitHub did
/// not make. What varies is the refusal.
///
/// Expected behavior:
/// - no two places stand at one line of the made pages;
/// - each refusal is one finding, at the page and the line of its own
///   place.
#[test]
fn each_refusal_that_land_gives_at_a_page_stands_at_its_own_place() {
    let elsewhere = "9999999999999999999999999999999999999999\n";
    let cases = [
        (BY_LAND, answering("git rev-parse HEAD", elsewhere)),
        (
            BY_LAND,
            answering("git status --porcelain", "?? build.rs\n"),
        ),
        (BY_LAND, answering("git ls-files -v", "S skipped.txt\n")),
        (AGAINST_MAIN, viewing(|pull| pull.state = "MERGED")),
        (AGAINST_MAIN, viewing(|pull| pull.base = "release")),
        (FROM_OUTSIDE, viewing(|pull| pull.login = "stranger")),
        (A_DRAFT, viewing(|pull| pull.draft = true)),
        (THE_RECORD, viewing(|pull| pull.comments.clear())),
        (THE_CHECK, answering(key::RUNS, "")),
        (UP_TO_DATE, answering(key::BEHIND, "2\n")),
        (GUARDS_MAIN, answering(key::MERGED, NOT_MERGED)),
    ];
    let stood: BTreeSet<String> = ALL.iter().map(pages::stands).collect();

    assert_eq!(stood.len(), ALL.len(), "{stood:?}");
    for (at, (place, fake)) in cases.iter().enumerate() {
        let run = run(LAND, fake);

        assert_eq!(run.exit, Exit::Findings, "the refusal {at}");
        assert_eq!(run.out.len(), 1, "the refusal {at}: {:?}", run.out);
        assert!(
            run.out[0].starts_with(&format!("[land] {}: ", pages::stands(place))),
            "the refusal {at}: {}",
            run.out[0]
        );
    }
}
