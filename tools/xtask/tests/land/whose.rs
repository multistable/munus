// SPDX-License-Identifier: Apache-2.0
//! Checks 1 to 3: which pull request `land` merges, and whose; and the files
//! of one that changes more of them than GitHub lists, read from git for the
//! third (`files`).

mod files;

use xtask::finding::Exit;

use crate::fake::{exits, run};
use crate::{LAND, Viewed, key, landable, refusal};

/// The files of Dependabot's pull request, as the call of [`key::FILES`]
/// printed them for one that bumps a crate: no held path among them.
const BUMP: &str = r#"{"filename":"Cargo.lock","previous_filename":null}
{"filename":"crates/cli/cli/Cargo.toml","previous_filename":null}
{"filename":"tools/replay/Cargo.toml","previous_filename":null}
"#;

/// A pull request that is not open, or not against `main`, is refused.
///
/// Scenario: the machine on which the pull request merges, with one field of
/// the pull request changed. What varies is the field: its state is
/// `MERGED`; `CLOSED`; `LOCKED`, a state GitHub does not give today; and its
/// base is `release`.
///
/// Expected behavior:
/// - each exits 1 with one finding at `CONTRIBUTING.md`: the first three say
///   the state as GitHub gave it and that only an open one merges, the last
///   that it is against `release` and that `land` merges into `main` alone;
/// - none is merged.
#[test]
fn a_pull_request_that_is_not_open_or_not_against_main_is_refused() {
    let not_open = |state: &'static str| {
        (
            Viewed {
                state,
                ..Viewed::default()
            },
            refusal(
                "CONTRIBUTING.md:1",
                &format!("The pull request #12 is `{state}`, and only an open one merges."),
                "Give `land` the number of an open pull request.",
            ),
        )
    };
    let cases = [
        not_open("MERGED"),
        not_open("CLOSED"),
        not_open("LOCKED"),
        (
            Viewed {
                base: "release",
                ..Viewed::default()
            },
            refusal(
                "CONTRIBUTING.md:1",
                "The pull request #12 is against `release`, and `land` merges into `main` alone.",
                "Open the change against `main`.",
            ),
        ),
    ];
    for (viewed, expected) in cases {
        let fake = landable().answering(key::VIEW, viewed.printed());

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings);
        assert_eq!(run.out, [expected]);
        assert!(!fake.ran(key::MERGE));
    }
}

/// A change that neither a code owner nor Dependabot opened is refused for the maintainer.
///
/// Scenario: the machine on which the pull request merges, whose code-owners
/// file names `@owner` alone. What varies is who opened the pull request: an
/// account `stranger`; an account whose login begins as the owner's does,
/// `owner2`; one whose login the owner's begins with, `own`; another app,
/// `app/renovate`; and an account that only bears Dependabot's name,
/// `dependabot`, and is no app.
///
/// Expected behavior:
/// - each exits 1 with one finding at `CONTRIBUTING.md` that names the
///   account and says that it is neither a code owner nor Dependabot, with
///   the move in the words of the sixth step: a change from a person outside
///   waits for the maintainer before an agent runs or lands it;
/// - none is merged.
#[test]
fn a_change_that_neither_a_code_owner_nor_dependabot_opened_is_refused_for_the_maintainer() {
    for (login, bot) in [
        ("stranger", false),
        ("owner2", false),
        ("own", false),
        ("app/renovate", true),
        ("dependabot", false),
    ] {
        let viewed = Viewed {
            login,
            bot,
            ..Viewed::default()
        };
        let fake = landable().answering(key::VIEW, viewed.printed());

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings, "{login}");
        assert_eq!(
            run.out,
            [refusal(
                "CONTRIBUTING.md:1",
                &format!(
                    "The pull request #12 is from `{login}`, who is neither a code owner of `.github/CODEOWNERS` nor Dependabot."
                ),
                "Leave it: a change from a person outside waits for the maintainer before an agent runs or lands it, as the sixth step of `CONTRIBUTING.md` says."
            )]
        );
        assert!(!fake.ran(key::MERGE), "{login}");
    }
}

/// A change that Dependabot opened lands as a code owner's does.
///
/// Scenario: the machine on which the pull request merges, but Dependabot,
/// GitHub's own app, opened the pull request, which bumps a crate in three
/// files, none of them held; a record names its head.
///
/// Expected behavior:
/// - `land` exits 0;
/// - it asks GitHub for the merge.
#[test]
fn a_change_that_dependabot_opened_lands_as_a_code_owner_s_does() {
    let viewed = Viewed {
        changed: 3,
        ..Viewed::default().dependabot()
    };
    let fake = landable()
        .answering(key::VIEW, viewed.printed())
        .answering(key::FILES, exits(0, BUMP));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(fake.ran(key::MERGE));
}

/// A draft is refused, and nothing marks it ready.
///
/// Scenario: the machine on which the pull request merges, but the pull
/// request is a draft.
///
/// Expected behavior:
/// - `land` exits 1;
/// - it prints one finding at `CONTRIBUTING.md`, under the id `land`, that
///   says the pull request is a draft, with the move that marks it ready
///   once it has been read;
/// - `gh pr ready` is never started, and nothing is merged.
#[test]
fn a_draft_is_refused_and_nothing_marks_it_ready() {
    let viewed = Viewed {
        draft: true,
        ..Viewed::default()
    };
    let fake = landable().answering(key::VIEW, viewed.printed());

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[land] CONTRIBUTING.md:1: The pull request #12 is a draft. — fix: Mark it ready once it has been read: `gh pr ready 12`."
        ]
    );
    assert!(!fake.ran("gh pr ready"));
    assert!(!fake.ran(key::MERGE));
}

/// A change to the release's signers is refused for the maintainer, a file renamed away from them too.
///
/// Scenario: the machine on which the pull request merges, with the files
/// it changes replaced. What varies is the files: `.github/allowed_signers`
/// changed beside a page; and a page beside a file that was renamed from
/// `.github/allowed_signers` to another path.
///
/// Expected behavior:
/// - each exits 1 with one finding at `.github/allowed_signers` that says
///   the pull request changes the release's signers, which wait for the
///   maintainer in person, and leaves it to the maintainer;
/// - neither is merged.
#[test]
fn a_change_to_the_release_s_signers_is_refused_for_the_maintainer_a_renamed_file_too() {
    for files in [
        "{\"filename\":\".github/allowed_signers\",\"previous_filename\":null}\n{\"filename\":\"docs/kit.md\",\"previous_filename\":null}\n",
        "{\"filename\":\"docs/kit.md\",\"previous_filename\":null}\n{\"filename\":\"docs/signers.txt\",\"previous_filename\":\".github/allowed_signers\"}\n",
    ] {
        let fake = landable().answering(key::FILES, exits(0, files));

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings);
        assert_eq!(
            run.out,
            [refusal(
                ".github/allowed_signers:1",
                "The pull request #12 changes the release's signers, which wait for the maintainer in person.",
                "Leave it to the maintainer, as `GOVERNANCE.md` says under \"Who merges\"."
            )]
        );
        assert!(!fake.ran(key::MERGE));
    }
}
