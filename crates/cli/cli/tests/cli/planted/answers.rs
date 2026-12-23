// SPDX-License-Identifier: Apache-2.0
//! The check `answers` against a planted leaf's refusal, as written and as a writer that drops or
//! changes who can clear it would write it.

use wire::Reason;

use super::{Failed, fine, planted, with};
use crate::census::{CHECKS, Given, Run, run};

/// Returns what the check `answers` finds of `runs`, in `tree`.
fn answers(tree: &munus_cli::Tree, runs: &[Run]) -> Result<Vec<String>, Failed> {
    let (_, check) = (CHECKS.iter())
        .find(|(name, _)| *name == "answers")
        .ok_or("the census has the check `answers`")?;
    Ok(check(tree, runs)
        .into_iter()
        .map(|finding| finding.what)
        .collect())
}

/// The check `answers` passes a refusal that says its reason's member, and fails one that says
/// none, or another.
///
/// Scenario: the planted leaf `lookup`'s line `munus lookup qqq`, which refuses `unknown_name`,
/// whose member is `caller`; run as the program writes it, then with `"answers":"caller"` taken
/// out of the line it wrote, then with `owner` in its place.
///
/// Expected behavior:
/// - the line as written is found by no check of `answers`;
/// - the line without the member is found, as saying nobody who can clear it;
/// - the line with `owner` is found, naming `caller` and `owner`.
#[test]
fn answers_fails_a_refusal_that_drops_or_changes_its_reason_s_member() -> Result<(), Failed> {
    let tree = with(planted("lookup", fine)?)?;
    let words = vec!["lookup".to_owned(), "qqq".to_owned()];
    let written = run(&tree, "lookup", words, Given::Refusing(Reason::UnknownName));
    assert!(
        written
            .stdout
            .contains(r#""reason":"unknown_name","answers":"caller","#)
    );
    assert_eq!(
        answers(&tree, std::slice::from_ref(&written))?,
        Vec::<String>::new()
    );
    let changed = |member: &str| Run {
        stdout: written.stdout.replace(r#","answers":"caller""#, member),
        ..run(&tree, "lookup", written.words.clone(), written.given)
    };
    let dropped = changed("");
    assert_eq!(
        answers(&tree, &[dropped])?,
        ["`munus lookup qqq` refuses with `unknown_name` and does not say who can clear it"]
    );
    let another = changed(r#","answers":"owner""#);
    assert_eq!(
        answers(&tree, &[another])?,
        ["`munus lookup qqq` refuses with `unknown_name`, which `caller` clears, and says `owner`"]
    );
    Ok(())
}
