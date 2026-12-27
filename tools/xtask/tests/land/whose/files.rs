// SPDX-License-Identifier: Apache-2.0
//! The files of a pull request that changes more of them than GitHub lists:
//! read from git, whole, or a tool's failure, and never a pass on a part.
//!
//! What git answers here is made by hand, in the shape git printed in a
//! scratch repository: `diff-tree -z --name-only` ends each path with a NUL.
//! That the question gives a renamed file's earlier path, and fails where
//! the two commits have no merge base, is `tests/system/plain/files.rs`'s,
//! on git itself.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, run, tool_lines};
use crate::merges::{PLAIN, address, listed};
use crate::{HEAD, LAND, MAIN, MERGE, Viewed, key, landable, refusal};

/// The most files of a pull request that GitHub lists.
const LISTED: usize = 3_000;

/// The key of git's answer with the files, a part of its command line.
const BY_GIT: &str =
    "diff-tree -r --name-only --no-renames --ignore-submodules=none -z --merge-base";

/// Returns `count` paths, none of them held, walked or the signers'.
fn pages(count: usize) -> Vec<String> {
    (0..count)
        .map(|page| format!("docs/pages/{page:05}.md"))
        .collect()
}

/// Returns what GitHub lists of `paths`: the first [`LISTED`], one object a
/// line, and no more.
fn by_github(paths: &[String]) -> Answer {
    let lines: Vec<String> = (paths.iter().take(LISTED))
        .map(|path| format!("{{\"filename\":\"{path}\",\"previous_filename\":null}}\n"))
        .collect();
    exits(0, &lines.concat())
}

/// Returns the machine on which the pull request merges, but whose pull
/// request changes `paths`: GitHub counts them all, and lists the first
/// [`LISTED`]; git lists them all.
fn changing(paths: &[String]) -> Fake {
    let viewed = Viewed {
        changed: u64::try_from(paths.len()).unwrap_or(u64::MAX),
        ..Viewed::default()
    };
    let paths_of_git: Vec<&str> = paths.iter().map(String::as_str).collect();
    landable()
        .answering(key::VIEW, viewed.printed())
        .answering(key::FILES, by_github(paths))
        .answering(BY_GIT, exits(0, &listed(&paths_of_git)))
}

/// A pull request that changes more files than GitHub lists is read whole from git, by the commits `land` holds the merge to, and merges.
///
/// Scenario: the machine on which the pull request merges, but the pull
/// request changes 3,019 files, the last of them a file of a model, and
/// GitHub lists the first 3,000; the checkout holds the head.
///
/// Expected behavior:
/// - `land` exits 0, having merged, with no failure;
/// - git is asked once for the files, through plain git: every path that
///   differs between the head and its merge base with the commit of `main`
///   that check 0 read, each rename as its two paths;
/// - GitHub's list, which stops short, is never asked for;
/// - the file past the 3,000th place counts: the walk of the models starts.
#[test]
fn a_pull_request_of_more_files_than_github_lists_is_read_whole_from_git_and_merges() {
    let mut paths = pages(3_018);
    paths.push("models/reference/kernel/door.py".to_owned());
    let fake = changing(&paths);

    let run = run(LAND, &fake);

    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        run.out,
        [format!("merged={MERGE}"), "walk=started".to_owned()]
    );
    assert_eq!(
        fake.lines("diff-tree"),
        [format!("{PLAIN} {BY_GIT} {MAIN} {HEAD}")]
    );
    assert!(!fake.ran(key::FILES));
}

/// A change to the release's signers among more files than GitHub lists is refused for the maintainer, wherever it stands in the list.
///
/// Scenario: the machine on which the pull request merges, but the pull
/// request changes the signers' file and 3,001 pages more. What varies is
/// the place of the signers' path in the list: the first; the last, past
/// the 3,000th; and the last where GitHub counts one file fewer than git
/// lists paths, as where the signers' file is renamed and its path is only
/// the earlier one.
///
/// Expected behavior:
/// - each exits 1 with one finding at `.github/allowed_signers` that says
///   the pull request changes the release's signers, which wait for the
///   maintainer in person, and leaves it to the maintainer;
/// - none is merged.
#[test]
fn a_change_to_the_signers_among_more_files_than_github_lists_is_refused_wherever_it_stands() {
    let signers = || vec![".github/allowed_signers".to_owned()];
    let first = [signers(), pages(3_001)].concat();
    let last = [pages(3_001), signers()].concat();
    let renamed = Viewed {
        changed: 3_001,
        ..Viewed::default()
    };
    for (place, fake) in [
        ("first", changing(&first)),
        ("last", changing(&last)),
        (
            "renamed",
            changing(&last).answering(key::VIEW, renamed.printed()),
        ),
    ] {
        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings, "{place}: {:?}", run.err);
        assert_eq!(
            run.out,
            [refusal(
                ".github/allowed_signers:1",
                "The pull request #12 changes the release's signers, which wait for the maintainer in person.",
                "Leave it to the maintainer, as `GOVERNANCE.md` says under \"Who merges\"."
            )],
            "{place}"
        );
        assert!(!fake.ran(key::MERGE), "{place}");
    }
}

/// A change of Dependabot's to a held path past what GitHub lists merges through the owners' bypass, and a note says so.
///
/// Scenario: the machine on which the pull request merges, but Dependabot
/// opened the pull request, which changes 3,001 files: 3,000 pages, none of
/// them held, and in the last place a file of the tool, a held path.
///
/// Expected behavior:
/// - `land` exits 0, having asked for one merge, with `--admin` at its end;
/// - its one note says that the merge goes through the owners' bypass, and
///   for which held path.
#[test]
fn a_change_of_dependabot_s_to_a_held_path_past_what_github_lists_merges_through_the_bypass() {
    let mut paths = pages(LISTED);
    paths.push("tools/xtask/src/stage.rs".to_owned());
    let viewed = Viewed {
        changed: 3_001,
        ..Viewed::default().dependabot()
    };
    let fake = changing(&paths).answering(key::VIEW, viewed.printed());

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    let merges = fake.lines(key::MERGE);
    assert_eq!(merges.len(), 1);
    assert!(merges[0].ends_with(" --admin"), "{}", merges[0]);
    assert_eq!(run.err.len(), 1, "{:?}", run.err);
    assert!(
        run.err[0].contains("goes through the owners' bypass (`--admin`)")
            && run.err[0].contains("it changes the held path `/tools/xtask/`"),
        "{}",
        run.err[0]
    );
}

/// A head that the checkout lacks is fetched before git is asked for its files.
///
/// Scenario: the machine on which the pull request merges, but the pull
/// request changes 3,001 files, and the checkout lacks its head until it is
/// fetched.
///
/// Expected behavior:
/// - `land` exits 0, having merged;
/// - the head alone is fetched, once, from the repository's own address,
///   and git is asked for the files after that.
#[test]
fn a_head_that_the_checkout_lacks_is_fetched_before_git_is_asked_for_its_files() {
    let fake = changing(&pages(3_001)).answering_in_turn(key::HELD, vec![exits(1, "")]);

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    let fetch = format!(
        "git fetch --quiet --no-tags --no-write-fetch-head --no-auto-maintenance {} {HEAD}",
        address()
    );
    assert_eq!(fake.lines(key::FETCH), [fetch.as_str()]);
    let asked = crate::git(&fake);
    let at = |line: &str| asked.iter().position(|asked| asked == line);
    let (fetched, read) = (at(&fetch), at(&format!("{PLAIN} {BY_GIT} {MAIN} {HEAD}")));
    assert!(fetched.is_some() && fetched < read, "{asked:?}");
}

/// A git that cannot give the files is a tool's failure that says what failed and what to run, and nothing merges.
///
/// Scenario: the machine on which the pull request merges, but the pull
/// request changes 3,001 files. What varies is what git does: it cannot say
/// whether the checkout holds the head; the fetch of the head fails; the
/// head and `main` have no merge base; a signal ends git as it lists; git
/// lists 3,000 paths, one fewer than the files GitHub counts; and git lists
/// none.
///
/// Expected behavior:
/// - each exits 2, with no line on standard output, and nothing merges;
/// - its one line on standard error is a failure of `git` that says what
///   failed, or gives both counts, with the command to run.
#[test]
fn a_git_that_cannot_give_the_files_is_a_tool_s_failure_and_nothing_merges() {
    let fatal = |line: &str| Answer::Exits(128, String::new(), format!("fatal: {line}\n"));
    let large = || changing(&pages(3_001));
    let whole = "while the files the pull request changes were read";
    let ask = format!("{PLAIN} {BY_GIT} {MAIN} {HEAD}");
    let read = format!("Run `{ask}` in the checkout to read its error.");
    let short = |count: usize| {
        format!(
            "tool `git` failed: `git diff-tree` lists {count} path(s) that the pull request #12 changes, and GitHub counts 3001 file(s), so the list is not whole. — fix: Run `{ask}` in the checkout to read what it lists, and `gh pr view 12 --json changedFiles,headRefOid` to read what GitHub counts."
        )
    };
    let fetch = format!(
        "git fetch --quiet --no-tags --no-write-fetch-head --no-auto-maintenance {} {HEAD}",
        address()
    );
    let of_git = |count: usize| {
        let paths = pages(count);
        exits(
            0,
            &listed(&paths.iter().map(String::as_str).collect::<Vec<_>>()),
        )
    };
    for (fake, said) in [
        (
            large().answering(key::HELD, fatal("bad object")),
            format!(
                "tool `git` failed: `git cat-file` failed while the checkout's commits were read. It printed: fatal: bad object. — fix: Run `{PLAIN} cat-file -e {HEAD}` in the checkout to read its error."
            ),
        ),
        (
            large()
                .answering(key::HELD, exits(1, ""))
                .answering(key::FETCH, fatal("could not read from remote repository")),
            format!(
                "tool `git` failed: `git fetch` failed while the pull request's commits were fetched. It printed: fatal: could not read from remote repository. — fix: Run `{fetch}` in the checkout to read its error."
            ),
        ),
        (
            large().answering(BY_GIT, fatal("no merge base found")),
            format!(
                "tool `git` failed: `git diff-tree` failed {whole}. It printed: fatal: no merge base found. — fix: {read}"
            ),
        ),
        (
            large().answering(BY_GIT, Answer::Killed(9, String::new())),
            format!(
                "tool `git` failed: `git diff-tree` was ended by the signal 9 {whole}. — fix: {read}"
            ),
        ),
        (large().answering(BY_GIT, of_git(3_000)), short(3_000)),
        (large().answering(BY_GIT, exits(0, "")), short(0)),
    ] {
        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::ToolFailed, "{said}");
        assert_eq!(run.out, Vec::<String>::new(), "{said}");
        assert_eq!(tool_lines(&run.err), [said.as_str()]);
        assert!(!fake.ran(key::MERGE), "{said}");
    }
}

/// A pull request of as many files as GitHub lists is read from GitHub, and git is not asked for its files.
///
/// Scenario: the machine on which the pull request merges, but the pull
/// request changes 3,000 files, the most that GitHub lists, and GitHub lists
/// them all.
///
/// Expected behavior:
/// - `land` exits 0, having merged;
/// - GitHub is asked for the files once, and git never.
#[test]
fn a_pull_request_of_as_many_files_as_github_lists_is_read_from_github_and_not_from_git() {
    let fake = changing(&pages(LISTED));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert_eq!(fake.lines(key::FILES).len(), 1);
    assert!(!fake.ran("diff-tree"));
}
