// SPDX-License-Identifier: Apache-2.0
//! What `remainder` shows on git itself, a driver's merge and the change's
//! own attributes among it, and the fetch of a commit the checkout lacks.

use std::fs;

use xtask::args::land::merges;
use xtask::args::remainder;
use xtask::system::{Invocation, System};

use super::{Planted, Scratch, driven, short};

/// Returns `remainder`'s answer apart: its lines up to the messages, and the
/// line above the messages with each after it.
fn apart(answer: &[String]) -> (Vec<String>, Vec<String>) {
    let at = (answer.iter())
        .position(|line| line.starts_with("The message of each commit"))
        .unwrap_or(answer.len());
    let (difference, messages) = answer.split_at(at);
    (difference.to_vec(), messages.to_vec())
}

/// A head whose merge a driver made is shown by `remainder` as plain git shows it, on a machine with or without the driver.
///
/// Scenario: the two branches; the branch's commit was read; the head is the
/// merge of `main` into it that a machine with the user's driver `true`
/// made. `remainder` is asked of the commit read and the head on that
/// machine, and on one with nothing planted.
///
/// Expected behavior:
/// - both answers are the same, line for line;
/// - each ends with the head's message, after its id;
/// - each opens with the line that says the head differs from git's own
///   merge of the commit read with `main`, and its one hunk takes `a.txt`
///   from git's conflict, its markers named by the two commits, to the
///   branch's side.
#[test]
fn a_head_whose_merge_a_driver_made_is_shown_by_remainder_as_plain_git_shows_it() {
    let config =
        |scratch: &Scratch| scratch.write("~/.gitconfig", "[merge \"t\"]\n\tdriver = true\n");
    let (scratch, machine, merge, main) = driven("remainder-driver", config, &[]).unwrap();
    let read = &merge.parents[0];
    let bare = Planted::new(&scratch.home.join("none"), &[]);

    let driven = remainder::answer(&machine, &scratch.repo, &main, (read, &merge.id)).unwrap();
    let plain = remainder::answer(&bare, &scratch.repo, &main, (read, &merge.id)).unwrap();

    assert_eq!(driven, plain);
    let (difference, messages) = apart(&driven);
    assert_eq!(
        messages[1..],
        [
            format!("commit {}", merge.id),
            "Merge `main` into the branch".to_owned()
        ]
    );
    assert_eq!(
        difference[0],
        format!(
            "`{}` differs from git's own merge of `{}` with `main` at `{}`, as follows; each part is read before a record names the head.",
            short(&merge.id),
            short(read),
            short(&main)
        )
    );
    let hunk: Vec<String> = (difference.iter())
        .skip_while(|line| !line.starts_with("@@"))
        .skip(1)
        .cloned()
        .collect();
    assert_eq!(
        hunk,
        [
            format!("-<<<<<<< {read}"),
            " side".to_owned(),
            "-=======".to_owned(),
            "-main".to_owned(),
            format!("->>>>>>> {main}"),
        ]
    );
}

/// `remainder` says in one line that a head git merged alone came from nowhere else, and shows only what a merge carries of its own.
///
/// Scenario: from a base, `main` changes `b.txt` and the branch `a.txt`; the
/// branch's commit was read. The head is first git's own merge of `main`
/// into it, then a merge of the same two that also adds `c.txt`.
///
/// Expected behavior:
/// - of the first, one line that names the head, the commit read and
///   `main`'s commit, and says nothing in it came from elsewhere, then the
///   merge's message after a line;
/// - of the second, the line that says it differs, then a diff of
///   `c.txt` alone, then the merge's message.
#[test]
fn remainder_says_a_head_git_merged_alone_came_from_nowhere_else_and_shows_what_a_merge_carries() {
    let scratch = Scratch::new("remainder-clean").unwrap();
    scratch.write("a.txt", "one\n").unwrap();
    scratch.write("b.txt", "one\n").unwrap();
    scratch.commit("base").unwrap();
    scratch
        .laid(&["switch", "--quiet", "--create", "side"])
        .unwrap();
    scratch.write("a.txt", "side\n").unwrap();
    let read = scratch.commit("side").unwrap();
    scratch.laid(&["switch", "--quiet", "main"]).unwrap();
    scratch.write("b.txt", "main\n").unwrap();
    let main = scratch.commit("main").unwrap();
    let machine = Planted::new(&scratch.home, &[]);
    let alone = scratch.merged_by(&machine, (&read, &main)).unwrap();
    scratch.laid(&["switch", "--quiet", "side"]).unwrap();
    scratch
        .laid(&["merge", "--quiet", "--no-ff", "--no-commit", &main])
        .unwrap();
    scratch.write("c.txt", "own\n").unwrap();
    let carrying = scratch.commit("Merge `main` into the branch").unwrap();

    let said = remainder::answer(&machine, &scratch.repo, &main, (&read, &alone.id)).unwrap();
    let shown = remainder::answer(&machine, &scratch.repo, &main, (&read, &carrying)).unwrap();

    let (said, merge_said) = apart(&said);
    assert_eq!(
        said,
        [format!(
            "`{}` is git's own merge of `{}` with `main` at `{}`: nothing in it came from elsewhere.",
            short(&alone.id),
            short(&read),
            short(&main)
        )]
    );
    assert_eq!(
        merge_said[1..],
        [
            format!("commit {}", alone.id),
            "Merge `main` into the branch".to_owned()
        ]
    );
    let (shown, carried) = apart(&shown);
    let files: Vec<&String> = shown
        .iter()
        .filter(|line| line.starts_with("diff --git"))
        .collect();
    assert_eq!(files, ["diff --git a/c.txt b/c.txt"]);
    assert_eq!(shown.last().map(String::as_str), Some("+own"));
    assert_eq!(
        carried[1..],
        [
            format!("commit {carrying}"),
            "Merge `main` into the branch".to_owned()
        ]
    );
}

/// `remainder` shows a file's difference as text where the change's own attributes say `-diff`, reading `main`'s.
///
/// Scenario: a base in which `a.txt` reads `one`, which was read and which
/// `main` is at; the head changes it to `two` and adds a `.gitattributes`
/// that says `* -diff`; the checkout is at the head, so that its attributes
/// are the change's.
///
/// Expected behavior:
/// - the diff takes `a.txt` from `one` to `two`, line by line, and no line
///   says that binary files differ.
#[test]
fn remainder_shows_a_difference_as_text_where_the_change_s_own_attributes_say_no_diff() {
    let scratch = Scratch::new("change-no-diff").unwrap();
    scratch.write("a.txt", "one\n").unwrap();
    let read = scratch.commit("base").unwrap();
    scratch
        .laid(&["switch", "--quiet", "--create", "side"])
        .unwrap();
    scratch.write("a.txt", "two\n").unwrap();
    scratch.write(".gitattributes", "* -diff\n").unwrap();
    let head = scratch.commit("two").unwrap();
    let machine = Planted::new(&scratch.home, &[]);

    let answer = remainder::answer(&machine, &scratch.repo, &read, (&read, &head)).unwrap();

    let (difference, _) = apart(&answer);
    assert!(
        difference.contains(&"-one".to_owned()) && difference.contains(&"+two".to_owned()),
        "{difference:?}"
    );
    assert!(
        !difference
            .iter()
            .any(|line| line.starts_with("Binary files")),
        "{difference:?}"
    );
}

/// The fetch of a commit the checkout lacks writes its objects, and no ref, no `FETCH_HEAD` and no change to the checkout.
///
/// Scenario: a repository whose `main` holds one commit and whose branch `pr`
/// one more; a checkout cloned of its `main` alone, which lacks the branch's
/// commit; the commit is fetched from the repository's path, as `land`
/// fetches a head; then fetched again.
///
/// Expected behavior:
/// - the checkout holds the commit after the fetch, and did not before;
/// - its refs are the ones it had, it holds no `FETCH_HEAD`, and git
///   reports no path of it that differs;
/// - the second fetch is not needed, and passes.
#[test]
fn the_fetch_of_a_commit_the_checkout_lacks_writes_its_objects_and_no_ref() {
    let origin = Scratch::new("fetch-origin").unwrap();
    origin.write("a.txt", "one\n").unwrap();
    origin.commit("base").unwrap();
    origin
        .laid(&["switch", "--quiet", "--create", "pr"])
        .unwrap();
    origin.write("a.txt", "two\n").unwrap();
    let head = origin.commit("pr").unwrap();
    let checkout = Scratch::new("fetch-checkout").unwrap();
    fs::remove_dir_all(&checkout.repo).unwrap();
    let address = origin.repo.to_string_lossy().into_owned();
    let place = checkout.repo.to_string_lossy().into_owned();
    origin
        .laid(&[
            "clone",
            "--quiet",
            "--no-local",
            "--single-branch",
            "--branch",
            "main",
            &address,
            &place,
        ])
        .unwrap();
    let machine = checkout.laying();
    let holds = |id: &str| {
        machine
            .run(&Invocation::new(
                "git",
                &["cat-file", "-e", id],
                &checkout.repo,
            ))
            .unwrap()
            .succeeded()
    };
    let refs = || {
        checkout
            .laid(&["for-each-ref", "--format=%(refname) %(objectname)"])
            .unwrap()
    };
    let (before, refs_before) = (holds(&head), refs());

    merges::fetched(&machine, &checkout.repo, &address, &[&head]).unwrap();
    merges::fetched(&machine, &checkout.repo, &address, &[&head]).unwrap();

    assert!(!before && holds(&head));
    assert_eq!(refs(), refs_before);
    assert!(!checkout.repo.join(".git/FETCH_HEAD").exists());
    assert_eq!(
        checkout
            .laid(&["status", "--porcelain", "--untracked-files=all"])
            .unwrap(),
        ""
    );
}
