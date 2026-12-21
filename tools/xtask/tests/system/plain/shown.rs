// SPDX-License-Identifier: Apache-2.0
//! What `remainder` and `land`'s judging show of a change on git itself:
//! each byte of a line, a message and a file's name visibly, a conflict that
//! git wrote into a merge's tree by its files, those alone, and the head read
//! against the `main` it holds where `main` has moved on since, each
//! commit's message after its id.

use std::io;

use xtask::args::remainder;

use super::{Planted, Scratch, short};

/// Returns `remainder`'s answer apart: its lines up to the messages, and the
/// lines after the one above the messages.
fn apart(answer: &[String]) -> (Vec<String>, Vec<String>) {
    let at = (answer.iter())
        .position(|line| line.starts_with("The message of each commit"))
        .unwrap_or(answer.len());
    let (difference, messages) = answer.split_at(at);
    (
        difference.to_vec(),
        messages.iter().skip(1).cloned().collect(),
    )
}

/// `remainder` shows each control byte of a change's lines and messages in caret form, and the line of a file that holds a NUL byte as text.
///
/// Scenario: a base, which was read and which `main` is at; the head adds
/// `nul.txt`, whose second line holds a NUL byte, and `term.txt`, one line
/// of which holds a carriage return and another an escape sequence that
/// moves the cursor up and erases a line; its message's subject holds an
/// escape sequence and its body a carriage return before one.
///
/// Expected behavior:
/// - the diff shows the NUL byte's line as text, `^@` for the byte, and no
///   line says that binary files differ;
/// - it shows the carriage return as `^M` and each escape as `^[`, the line
///   left whole;
/// - the message is shown after its id with the same bytes in caret form.
#[test]
fn remainder_shows_each_control_byte_in_caret_form_and_a_nul_s_line_as_text() {
    let scratch = Scratch::new("shown-bytes").unwrap();
    scratch.write("a.txt", "one\n").unwrap();
    let read = scratch.commit("base").unwrap();
    scratch.write("nul.txt", "first\na\0b\n").unwrap();
    scratch
        .write(
            "term.txt",
            "evil = 1\r# reviewed\n\u{1b}[1A\u{1b}[2Klooks = fine\n",
        )
        .unwrap();
    let head = scratch
        .commit("add\u{1b}[2K the files\n\nTest-Change: x::y gone\r\u{1b}[2K, read")
        .unwrap();
    let machine = Planted::new(&scratch.home, &[]);

    let answer = remainder::answer(&machine, &scratch.repo, &read, (&read, &head)).unwrap();

    let (difference, messages) = apart(&answer);
    for line in ["+a^@b", "+evil = 1^M# reviewed", "+^[[1A^[[2Klooks = fine"] {
        assert!(
            difference.contains(&line.to_owned()),
            "{line}: {difference:?}"
        );
    }
    assert!(
        !(difference.iter()).any(|line| line.contains("Binary files")),
        "{difference:?}"
    );
    assert_eq!(
        messages,
        [
            format!("commit {head}"),
            "add^[[2K the files".to_owned(),
            String::new(),
            "Test-Change: x::y gone^M^[[2K, read".to_owned(),
        ]
    );
}

/// A merge whose tree git wrote at a conflict, its markers in it, is said by `land` and `remainder` to stop at a conflict in the files git lists, nothing resolved.
///
/// Scenario: the two branches that git's own merge cannot join, `a.txt`
/// changed by each; the head is the merge of `main` into the branch whose
/// tree is the one git writes at that conflict, its markers in `a.txt`.
///
/// Expected behavior:
/// - `land`'s one note says git's own merge stops at a conflict in `a.txt`,
///   and that its tree, as git wrote it at that conflict, is the merge's,
///   nothing in it resolved;
/// - `remainder`'s one line says the head is the tree of git's own merge,
///   which stops at a conflict in `a.txt`, nothing in it resolved.
#[test]
fn a_merge_whose_tree_git_wrote_at_a_conflict_is_said_to_stop_at_it_in_its_files() {
    let scratch = Scratch::new("shown-conflict").unwrap();
    let (side, main) = scratch.conflicting().unwrap();
    let machine = Planted::new(&scratch.home, &[]);
    let merge = scratch.merged_by(&machine, (&side, &main)).unwrap();

    let notes = scratch.notes(&machine, &main, &merge).unwrap();
    let answer = remainder::answer(&machine, &scratch.repo, &main, (&side, &merge.id)).unwrap();

    assert_eq!(
        notes,
        [format!(
            "The commit `{}` merges `main` into the branch, and git's own merge of its parents, with no setting of the user's or of the system's (the checkout's own count), stops at a conflict in `a.txt`, and its tree, as git wrote it at that conflict, is the merge's: nothing in it was resolved, and it is read before a record names the head; `cargo xtask remainder <the commit that was read> {}` shows it with all else added since the read.",
            short(&merge.id),
            merge.id
        )]
    );
    assert_eq!(
        apart(&answer).0,
        [format!(
            "`{}` is the tree of git's own merge of `{}` with `main` at `{}`, which stops at a conflict in `a.txt`: the head holds that tree as git wrote it at that conflict, nothing in it resolved, and it is read before a record names the head.",
            short(&merge.id),
            short(&side),
            short(&main)
        )]
    );
}

/// A conflict in a file whose name holds a tab is said by that one name,
/// whole and once: no message of git's is read as a file in conflict.
///
/// Scenario: the two branches that git's own merge cannot join, the file
/// `a<tab>b.rs` changed by each; the head is the merge of `main` into the
/// branch whose tree is the one git writes at that conflict. git, asked for
/// its messages, would name that file again in them, and `b.rs`, the part
/// after the tab, would read as a file.
///
/// Expected behavior:
/// - `land`'s one note says git's own merge stops at a conflict in
///   `a<tab>b.rs`, the tab kept, and names no other file.
#[test]
fn a_conflict_in_a_file_whose_name_holds_a_tab_is_said_by_that_name_alone() {
    let scratch = Scratch::new("shown-tab").unwrap();
    let (side, main) = scratch.conflicting_in("a\tb.rs").unwrap();
    let machine = Planted::new(&scratch.home, &[]);
    let merge = scratch.merged_by(&machine, (&side, &main)).unwrap();

    let notes = scratch.notes(&machine, &main, &merge).unwrap();

    assert_eq!(
        notes,
        [format!(
            "The commit `{}` merges `main` into the branch, and git's own merge of its parents, with no setting of the user's or of the system's (the checkout's own count), stops at a conflict in `a\tb.rs`, and its tree, as git wrote it at that conflict, is the merge's: nothing in it was resolved, and it is read before a record names the head; `cargo xtask remainder <the commit that was read> {}` shows it with all else added since the read.",
            short(&merge.id),
            merge.id
        )]
    );
}

/// Lays out a head that `main` has moved on from: from a base, `main` changes
/// `b.txt`; the branch changes `a.txt`, which was read, then commits
/// `c.txt`, then takes `main` in by git's own merge; then `main` changes
/// `b.txt` again. Returns the scratch, the machine, the commit read, the
/// commit of `c.txt`, the merge and the two commits of `main`.
fn moved_on(name: &str) -> io::Result<(Scratch, Planted, [String; 5])> {
    let scratch = Scratch::new(name)?;
    scratch.write("a.txt", "one\n")?;
    scratch.write("b.txt", "one\n")?;
    scratch.commit("base")?;
    scratch.laid(&["switch", "--quiet", "--create", "side"])?;
    scratch.write("a.txt", "side\n")?;
    let read = scratch.commit("side")?;
    scratch.write("c.txt", "own\n")?;
    let own = scratch.commit(
        "fix: add c.txt\n\nIts own body.\n\nTest-Change: tests/a.rs::gone, removed with the code it held",
    )?;
    scratch.laid(&["switch", "--quiet", "main"])?;
    scratch.write("b.txt", "main\n")?;
    let merged = scratch.commit("main")?;
    let machine = Planted::new(&scratch.home, &[]);
    let merge = scratch.merged_by(&machine, (&own, &merged))?;
    scratch.write("b.txt", "later\n")?;
    let later = scratch.commit("later")?;
    Ok((scratch, machine, [read, own, merge.id, merged, later]))
}

/// `remainder` reads the head against git's own merge with the `main` the head holds, where `main` has moved on since the head's merge.
///
/// Scenario: the head that `main` has moved on from ([`moved_on`]), read
/// against `main`'s latest commit.
///
/// Expected behavior:
/// - the first line names `main` at the commit the head merged, not
///   `main`'s latest;
/// - the diff holds `c.txt` alone, the one file the head carries past git's
///   own merge, and nothing of `main`'s later change to `b.txt`.
#[test]
fn remainder_reads_the_head_against_the_main_it_holds_where_main_has_moved_on() {
    let (scratch, machine, [read, _, head, merged, later]) = moved_on("shown-moved-on").unwrap();

    let answer = remainder::answer(&machine, &scratch.repo, &later, (&read, &head)).unwrap();

    let (difference, _) = apart(&answer);
    assert_eq!(
        difference[0],
        format!(
            "`{}` differs from git's own merge of `{}` with `main` at `{}`, as follows; each part is read before a record names the head.",
            short(&head),
            short(&read),
            short(&merged)
        )
    );
    let files: Vec<&String> = (difference.iter())
        .filter(|line| line.starts_with("diff --git"))
        .collect();
    assert_eq!(files, ["diff --git a/c.txt b/c.txt"]);
}

/// `remainder` gives each commit the head holds past the commit read and `main`, oldest first, its whole message after its id, its trailer too.
///
/// Scenario: the head that `main` has moved on from ([`moved_on`]): past the
/// commit read and `main`, it holds the commit of `c.txt`, whose message has
/// a subject, a body and a last paragraph of one `Test-Change` trailer, then
/// the merge.
///
/// Expected behavior:
/// - after the line above them, the commit of `c.txt`'s id, its subject, a
///   blank line, its body, a blank line and its trailer; a blank line; the
///   merge's id and its subject.
#[test]
fn remainder_gives_each_commit_s_message_after_its_id_oldest_first() {
    let (scratch, machine, [read, own, head, _, later]) = moved_on("shown-messages").unwrap();

    let answer = remainder::answer(&machine, &scratch.repo, &later, (&read, &head)).unwrap();

    assert_eq!(
        apart(&answer).1,
        [
            format!("commit {own}"),
            "fix: add c.txt".to_owned(),
            String::new(),
            "Its own body.".to_owned(),
            String::new(),
            "Test-Change: tests/a.rs::gone, removed with the code it held".to_owned(),
            String::new(),
            format!("commit {head}"),
            "Merge `main` into the branch".to_owned(),
        ]
    );
}
