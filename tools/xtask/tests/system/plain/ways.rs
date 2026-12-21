// SPDX-License-Identifier: Apache-2.0
//! Each way a machine gives git a merge of its own, and a `.gitattributes`
//! of the change's own: the merge that machine's git made gets `land`'s
//! note, since plain git, reading `main`'s attributes, does not make it.

use std::fs;

use super::{Planted, Scratch, differs, driven};

/// A merge that a driver of the user's made clean gets the note that names it and the file, by plain git.
///
/// Scenario: two branches whose merge plain git stops at a conflict in
/// `a.txt`; the user's `~/.gitconfig` defines a driver `t`, the command
/// `true`, which keeps the branch's side, and the repository's attributes
/// give every file to it; the merge of `main` into the branch is the one that
/// machine's git made, and the same machine judges it.
///
/// Expected behavior:
/// - `land`'s one note names the merge and `a.txt`, exactly.
#[test]
fn a_merge_that_a_driver_of_the_user_s_made_clean_gets_the_note_that_names_it_and_the_file() {
    let config =
        |scratch: &Scratch| scratch.write("~/.gitconfig", "[merge \"t\"]\n\tdriver = true\n");
    let (scratch, machine, merge, main) = driven("user-driver", config, &[]).unwrap();

    let notes = scratch.notes(&machine, &main, &merge).unwrap();

    assert_eq!(notes, [differs(&merge, "`a.txt`")]);
}

/// A merge that `union` in the user's attributes made clean gets the note, by plain git.
///
/// Scenario: the two branches, and the user's attributes at their default
/// path, `~/.config/git/attributes`, give every file to git's own `union`;
/// the merge is that machine's, which judges it.
///
/// Expected behavior:
/// - `land`'s one note names the merge and `a.txt`, exactly.
#[test]
fn a_merge_that_union_in_the_user_s_attributes_made_clean_gets_the_note() {
    let union = |scratch: &Scratch| {
        fs::remove_file(scratch.repo.join(".git/info/attributes"))?;
        scratch.write("~/.config/git/attributes", "* merge=union\n")
    };
    let (scratch, machine, merge, main) = driven("user-union", union, &[]).unwrap();

    let notes = scratch.notes(&machine, &main, &merge).unwrap();

    assert_eq!(notes, [differs(&merge, "`a.txt`")]);
}

/// A merge that attributes of another tree made clean, named by `GIT_ATTR_SOURCE`, gets the note, by plain git.
///
/// Scenario: the two branches, and a commit whose one file is a
/// `.gitattributes` that gives every file to `union`; the machine's
/// environment names that commit in `GIT_ATTR_SOURCE`; the merge is that
/// machine's, which judges it.
///
/// Expected behavior:
/// - `land`'s one note names the merge and `a.txt`, exactly.
#[test]
fn a_merge_that_attributes_of_another_tree_made_clean_gets_the_note() {
    let scratch = Scratch::new("attr-source").unwrap();
    let (side, main) = scratch.conflicting().unwrap();
    scratch
        .laid(&["switch", "--quiet", "--orphan", "attributes"])
        .unwrap();
    scratch.write(".gitattributes", "* merge=union\n").unwrap();
    let source = scratch.commit("attributes").unwrap();
    scratch.laid(&["switch", "--quiet", "main"]).unwrap();
    let machine = Planted::new(&scratch.home, &[("GIT_ATTR_SOURCE", source.as_str())]);
    let merge = scratch.merged_by(&machine, (&side, &main)).unwrap();

    let notes = scratch.notes(&machine, &main, &merge).unwrap();

    assert_eq!(notes, [differs(&merge, "`a.txt`")]);
}

/// A merge that a setting given through `GIT_CONFIG_COUNT` changed gets the note, by plain git.
///
/// Scenario: a folder that `main` renames while the branch adds a file to
/// it, which plain git moves along with the folder, and the machine's
/// environment gives `merge.directoryRenames=false` through
/// `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_0` and `GIT_CONFIG_VALUE_0`, by which
/// the file stays where it was; the merge is that machine's, which judges
/// it.
///
/// Expected behavior:
/// - `land`'s one note names the merge and both places of the file,
///   exactly.
#[test]
fn a_merge_that_a_setting_given_through_git_config_count_changed_gets_the_note() {
    let scratch = Scratch::new("config-count").unwrap();
    let (side, main) = scratch.renaming().unwrap();
    let machine = Planted::new(
        &scratch.home,
        &[
            ("GIT_CONFIG_COUNT", "1"),
            ("GIT_CONFIG_KEY_0", "merge.directoryRenames"),
            ("GIT_CONFIG_VALUE_0", "false"),
        ],
    );
    let merge = scratch.merged_by(&machine, (&side, &main)).unwrap();

    let notes = scratch.notes(&machine, &main, &merge).unwrap();

    assert_eq!(notes, [differs(&merge, "`dir/b.txt`, `new/b.txt`")]);
}

/// A merge that a driver given through `GIT_CONFIG_PARAMETERS` made clean gets the note, by plain git.
///
/// Scenario: the two branches, the repository's attributes giving every
/// file to a driver `t`, and the machine's environment defining `t` as the
/// command `true` through `GIT_CONFIG_PARAMETERS`, as a `git -c` above the
/// tool leaves it; the merge is that machine's, which judges it.
///
/// Expected behavior:
/// - `land`'s one note names the merge and `a.txt`, exactly.
#[test]
fn a_merge_that_a_driver_given_through_git_config_parameters_made_clean_gets_the_note() {
    let parameters = [("GIT_CONFIG_PARAMETERS", "'merge.t.driver'='true'")];
    let (scratch, machine, merge, main) =
        driven("config-parameters", |_| Ok(()), &parameters).unwrap();

    let notes = scratch.notes(&machine, &main, &merge).unwrap();

    assert_eq!(notes, [differs(&merge, "`a.txt`")]);
}

/// A merge that a replacement of `main`'s commit made clean gets the note, by plain git.
///
/// Scenario: the two branches, and a replacement ref that gives `main`'s
/// commit the branch's tree, so that the machine's git sees no conflict; the
/// merge is that machine's, which judges it.
///
/// Expected behavior:
/// - `land`'s one note names the merge and `a.txt`, exactly.
#[test]
fn a_merge_that_a_replacement_of_main_s_commit_made_clean_gets_the_note() {
    let scratch = Scratch::new("replace").unwrap();
    let (side, main) = scratch.conflicting().unwrap();
    let tree = scratch
        .laid(&["rev-parse", &format!("{side}^{{tree}}")])
        .unwrap();
    let parent = scratch.laid(&["rev-parse", &format!("{main}^")]).unwrap();
    let replacement = scratch
        .laid(&["commit-tree", &tree, "-p", &parent, "-m", "replaced"])
        .unwrap();
    scratch.laid(&["replace", &main, &replacement]).unwrap();
    let machine = Planted::new(&scratch.home, &[]);
    let merge = scratch.merged_by(&machine, (&side, &main)).unwrap();

    let notes = scratch.notes(&machine, &main, &merge).unwrap();

    assert_eq!(notes, [differs(&merge, "`a.txt`")]);
}

/// A merge that a grafts file made clean gets the note, by plain git.
///
/// Scenario: the two branches, and a grafts file at git's default path that
/// makes the branch's commit the parent of `main`'s, so that the machine's
/// git merges from the branch itself; the merge is that machine's, which
/// judges it.
///
/// Expected behavior:
/// - `land`'s one note names the merge and `a.txt`, exactly.
#[test]
fn a_merge_that_a_grafts_file_made_clean_gets_the_note() {
    let scratch = Scratch::new("grafts").unwrap();
    let (side, main) = scratch.conflicting().unwrap();
    scratch
        .write(".git/info/grafts", &format!("{main} {side}\n"))
        .unwrap();
    let machine = Planted::new(&scratch.home, &[]);
    let merge = scratch.merged_by(&machine, (&side, &main)).unwrap();

    let notes = scratch.notes(&machine, &main, &merge).unwrap();

    assert_eq!(notes, [differs(&merge, "`a.txt`")]);
}

/// A merge that `merge=union` in the change's own attributes made clean gets the note, by plain git reading `main`'s.
///
/// Scenario: the two branches that cannot be joined, but the branch also
/// adds a `.gitattributes` that gives every file to `union`; the checkout is
/// at the branch, so that its attributes are the change's, and the merge is
/// the one its git makes there, with nothing of the machine's planted; the
/// same machine judges it, the checkout still at the branch.
///
/// Expected behavior:
/// - `land`'s one note names the merge and `a.txt`, exactly.
#[test]
fn a_merge_that_union_in_the_change_s_own_attributes_made_clean_gets_the_note() {
    let scratch = Scratch::new("change-union").unwrap();
    let (side, main) = scratch.conflicting().unwrap();
    scratch.laid(&["switch", "--quiet", "side"]).unwrap();
    scratch.write(".gitattributes", "* merge=union\n").unwrap();
    let side_with = scratch.commit("side's attributes").unwrap();
    let machine = Planted::new(&scratch.home, &[]);
    let merge = scratch.merged_by(&machine, (&side_with, &main)).unwrap();
    assert_ne!(side, side_with);

    let notes = scratch.notes(&machine, &main, &merge).unwrap();

    assert_eq!(notes, [differs(&merge, "`a.txt`")]);
}
