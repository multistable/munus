// SPDX-License-Identifier: Apache-2.0
//! The files of a pull request as `land` reads them from git itself, where
//! GitHub does not list them all: from the merge base, a renamed file as its
//! two paths, and a failure where there is no one merge base.

use std::io;

use xtask::args::land::files;
use xtask::args::land::github::{Author, Pull, State};
use xtask::args::land::whose;

use super::{Planted, Scratch};

/// The release's signers, from the root.
const SIGNERS: &str = ".github/allowed_signers";

/// Returns an open pull request whose head is `head` and which changes
/// `changed` files, as GitHub counts them.
fn pull(head: &str, changed: u64) -> Pull {
    Pull {
        number: 12,
        title: "fix: one".to_owned(),
        state: State::Open,
        draft: false,
        base: "main".to_owned(),
        head: head.to_owned(),
        changed,
        author: Author {
            login: "owner".to_owned(),
            bot: false,
        },
        comments: Vec::new(),
    }
}

/// Lays out a base with the signers' file and two more, a branch `side` that
/// renames the signers' file, its text as it was, and changes `a.txt`, and
/// `main`, which then changes `b.txt`. Returns the ids of `side` and of
/// `main`.
fn renamed_away(scratch: &Scratch) -> io::Result<(String, String)> {
    scratch.write(SIGNERS, "one\ntwo\nthree\n")?;
    scratch.write("a.txt", "one\n")?;
    scratch.write("b.txt", "one\n")?;
    scratch.commit("base")?;
    scratch.laid(&["switch", "--quiet", "--create", "side"])?;
    scratch.laid(&["mv", SIGNERS, "signers.txt"])?;
    scratch.write("a.txt", "side\n")?;
    let side = scratch.commit("side")?;
    scratch.laid(&["switch", "--quiet", "main"])?;
    scratch.write("b.txt", "main\n")?;
    Ok((side, scratch.commit("main")?))
}

/// The signers' file renamed away is listed by its earlier path, and what `main` alone changed is not listed.
///
/// Scenario: from a base, the branch renames the signers' file and changes
/// `a.txt`, and `main` changes `b.txt` after; the settings of the user and
/// of the repository both ask git to detect renames; GitHub counts two files.
///
/// Expected behavior:
/// - git lists the signers' earlier path, `a.txt` and `signers.txt`, and no
///   `b.txt`;
/// - by that list, the change is refused as one to the release's signers.
#[test]
fn a_signers_file_renamed_away_is_listed_by_its_earlier_path_and_main_s_own_change_is_not() {
    let scratch = Scratch::new("files-renamed").unwrap();
    let (side, main) = renamed_away(&scratch).unwrap();
    let renames = "[diff]\n\trenames = true\n";
    scratch.write("~/.gitconfig", renames).unwrap();
    scratch.laid(&["config", "diff.renames", "true"]).unwrap();
    let machine = Planted::new(&scratch.home, &[]);
    let pull = pull(&side, 2);

    let files = files::by_git(&machine, &scratch.repo, &main, &pull).unwrap();

    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, [SIGNERS, "a.txt", "signers.txt"]);
    let refused = whose::signers(&pull, &files).unwrap();
    assert_eq!(refused.path, SIGNERS);
}

/// Two commits with no merge base, or with several, give a failure of git's and no list.
///
/// Scenario: a head whose history shares no commit with `main`'s; and a head
/// and a `main` that each merge the other's earlier commit, so that both of
/// those commits are their merge bases.
///
/// Expected behavior:
/// - each is a failure of `git` that gives git's own line: that it found no
///   merge base, or several.
#[test]
fn two_commits_with_no_merge_base_or_with_several_give_a_failure_of_git_s_and_no_list() {
    let scratch = Scratch::new("files-no-base").unwrap();
    let (side, main) = renamed_away(&scratch).unwrap();
    let machine = Planted::new(&scratch.home, &[]);
    let tree = format!("{side}^{{tree}}");
    let made = |parents: &[&str]| {
        let mut args = vec!["commit-tree", &tree, "-m", "made"];
        args.extend(parents.iter().flat_map(|parent| ["-p", *parent]));
        scratch.laid(&args).unwrap()
    };
    let alone = made(&[]);
    let (crossed, other) = (made(&[&side, &main]), made(&[&main, &side]));

    for (head, main, line) in [
        (&alone, &main, "fatal: no merge base found"),
        (&crossed, &other, "fatal: multiple merge bases found"),
    ] {
        let failure = files::by_git(&machine, &scratch.repo, main, &pull(head, 1)).unwrap_err();

        assert_eq!(failure.tool, "git");
        assert!(failure.message.contains(line), "{}", failure.message);
    }
}

/// A submodule that the checkout's `.gitmodules` has git ignore is listed where the head changes it.
///
/// Scenario: a base that holds `x.txt` and the submodule `sub`, whose entry
/// in `.gitmodules` says `ignore = all`; the head moves `sub` to another
/// commit and renames `x.txt` to `y.txt`; the checkout is at the base.
/// GitHub counts two files, and the rename alone gives two paths, so a list
/// without `sub` would not be shorter than that count.
///
/// Expected behavior:
/// - git lists `sub`, and both paths of the rename.
#[test]
fn a_submodule_that_the_checkout_has_git_ignore_is_listed_where_the_head_changes_it() {
    let scratch = Scratch::new("files-submodule").unwrap();
    let entry =
        "[submodule \"sub\"]\n\tpath = sub\n\turl = https://example.invalid/sub\n\tignore = all\n";
    let sub_at = |digit: &str| {
        let entry = format!("160000,{},sub", digit.repeat(40));
        scratch
            .laid(&["update-index", "--add", "--cacheinfo", &entry])
            .unwrap();
    };
    scratch.write(".gitmodules", entry).unwrap();
    scratch.write("x.txt", "one\ntwo\nthree\n").unwrap();
    scratch.laid(&["add", "--all"]).unwrap();
    sub_at("1");
    let made = |message: &str| {
        scratch
            .laid(&["commit", "--quiet", "--message", message])
            .unwrap();
        scratch.laid(&["rev-parse", "HEAD"]).unwrap()
    };
    let main = made("base");
    scratch
        .laid(&["switch", "--quiet", "--create", "side"])
        .unwrap();
    sub_at("2");
    scratch.laid(&["mv", "x.txt", "y.txt"]).unwrap();
    let side = made("side");
    scratch.laid(&["switch", "--quiet", "main"]).unwrap();
    let machine = Planted::new(&scratch.home, &[]);

    let files = files::by_git(&machine, &scratch.repo, &main, &pull(&side, 2)).unwrap();

    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["sub", "x.txt", "y.txt"]);
}
