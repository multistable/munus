// SPDX-License-Identifier: Apache-2.0
//! A change to who may approve a release is held by a machine: a change to
//! `.github/allowed_signers` (an edit, an addition, a removal) is refused
//! unless `.github/allowed_signers.sig` beside it, by a key that the base's
//! file holds, verifies over the new file under the namespace
//! `munus-signers-change`. The base's own `packaging/approval.py signers`
//! judges it, read from the base as the base's file is, and run from under
//! the target directory with the base's file, the new one and the signature
//! beside it: never the tree's, which the same change could have rewritten
//! to pass it. A base whose file holds no key cannot sign: the change is
//! then held by the rule for merging, and the stage's note says so; a base
//! whose file holds a key and that holds no `approval.py` is a finding.

use crate::context::{Change, Context};
use crate::finding::{Finding, Outcome};
use crate::known::branch;
use crate::release::{LINT, script, unwritten};
use crate::system::System;

/// Who may approve a release.
pub const SIGNERS: &str = ".github/allowed_signers";

/// The signature over a change to it.
pub const SIGNATURE: &str = ".github/allowed_signers.sig";

/// The script that judges the change, as the base holds it.
const APPROVAL: &str = "packaging/approval.py";

/// Whether a signers file holds a key: a line that is not blank and does
/// not open with `#`, as `approval.py` reads it.
fn holds_a_key(text: &str) -> bool {
    text.lines()
        .any(|line| !line.trim().is_empty() && !line.starts_with('#'))
}

/// The note of a change to the signers, read from the change against the
/// base, which `--all` keeps aside ([`Context::against`]).
#[must_use]
pub fn note(context: &Context) -> Option<String> {
    matches!(context.against(), Change::Known { .. })
        .then_some(())
        .filter(|()| context.against().touches(SIGNERS))
        .map(|()| {
            format!("`{SIGNERS}` changed: a key of the base's file must sign it; where the base holds no key, the change that adds the first is held by the rule for merging.")
        })
}

/// The finding of a change to the signers that no key of the base's file
/// signed, read from the change against the base, which `--all` keeps aside
/// ([`Context::against`]): CI's `verify --all` judges it as a plain `verify`
/// does.
#[must_use]
pub fn held(context: &Context, system: &dyn System) -> Outcome {
    let Change::Known { from, .. } = context.against() else {
        return Outcome::default();
    };
    if !context.against().touches(SIGNERS) {
        return Outcome::default();
    }
    let texts = match branch::at_base(system, &context.root, from, &[SIGNERS, APPROVAL]) {
        Ok(texts) => texts,
        Err(failed) => return Outcome::failed(failed),
    };
    let of = |path: &str| {
        texts
            .iter()
            .find(|(held, _)| held == path)
            .map(|(_, text)| text.clone())
    };
    let base = of(SIGNERS).unwrap_or_default();
    if !holds_a_key(&base) {
        // Nothing can sign: the rule for merging holds it, as the note says.
        return Outcome::default();
    }
    let Some(judge) = of(APPROVAL) else {
        return Outcome::found(vec![Finding::new(
            LINT,
            SIGNERS,
            1,
            &format!(
                "The change to who may approve a release has no judge: the base's `{SIGNERS}` holds a key, and the base holds no `{APPROVAL}` to check the signature with, and the change's own may not judge it"
            ),
            &format!(
                "Bring `{APPROVAL}` to the base in a change of its own, before the change to `{SIGNERS}`."
            ),
        )]);
    };
    let read = |path: &str| system.read(&context.root.join(path)).unwrap_or_default();
    let folder = context.scratch(LINT.id()).join("signers");
    let files = [
        ("base", base),
        ("new", read(SIGNERS)),
        ("signature", read(SIGNATURE)),
        ("approval.py", judge),
    ];
    for (name, text) in &files {
        if let Err(why) = system.write(&folder.join(name), text) {
            return unwritten(&why);
        }
    }
    let path = |name: &str| folder.join(name).display().to_string();
    let (base, new, signature) = (path("base"), path("new"), path("signature"));
    let judge = path("approval.py");
    let args = [
        "signers",
        "--base",
        &base,
        "--new",
        &new,
        "--signature",
        &signature,
    ];
    match script(context, system, &judge, &args) {
        Err(failed) => failed,
        Ok((_, output)) if output.succeeded() => Outcome::default(),
        Ok((_, output)) => Outcome::found(vec![Finding::new(
            LINT,
            SIGNERS,
            1,
            &format!(
                "The change to who may approve a release is not signed by a key that the base holds: {}",
                output.last_words()
            ),
            &format!(
                "Sign the new file with a key of the base's `{SIGNERS}`, under `munus-signers-change` (`packaging/approval.py` says how), into `{SIGNATURE}`; or undo the change."
            ),
        )]),
    }
}
