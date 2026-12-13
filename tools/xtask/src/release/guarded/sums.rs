// SPDX-License-Identifier: Apache-2.0
//! The sums are written once. `digests` writes `SHA256SUMS` in its required
//! line and its stated steps (`stated.yml`), and uploads them as the artefact
//! `digests`, which every publishing job downloads. So the release's workflow
//! uses only the actions the stage states, by name up to the `@`, in every
//! job, which leaves out a fork of the upload and the action that merges
//! artefacts; each upload names its artefact by a literal, or by a literal
//! and one matrix value; no job but `digests` uploads one named `digests`; and
//! no upload carries `overwrite`, by which a later job would put other sums in
//! their place.

use serde_json::Value;

use crate::finding::Finding;
use crate::release::{LINT, WORKFLOW, parsed};

/// The job that writes the sums, and the artefact it uploads them as.
const DIGESTS: &str = "digests";

/// The action that uploads an artefact, by name.
const UPLOAD: &str = "actions/upload-artifact";

/// The actions the release's workflow uses, each by name up to the `@`.
pub const ACTIONS: [&str; 10] = [
    "actions/attest",
    "actions/checkout",
    "actions/create-github-app-token",
    "actions/download-artifact",
    "actions/setup-node",
    UPLOAD,
    "astral-sh/setup-uv",
    "docker/setup-buildx-action",
    "pypa/gh-action-pypi-publish",
    "rust-lang/crates-io-auth-action",
];

/// Whether an artefact's name is a literal, or a literal ending in `-` and
/// one value of the job's matrix: `platform-${{ matrix.target }}`.
fn plain(name: &str) -> bool {
    let Some((head, tail)) = name.split_once("${{") else {
        return !name.contains("}}");
    };
    let value = tail
        .strip_suffix("}}")
        .map(str::trim)
        .and_then(|value| value.strip_prefix("matrix."));
    head.ends_with('-')
        && !head.contains("}}")
        && value.is_some_and(|value| {
            !value.is_empty()
                && value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
}

/// The finding of each action of the workflow's `text` that the stage does
/// not state, and of each upload of an artefact that could put other sums in
/// the place of the ones `digests` wrote.
#[must_use]
pub fn sums(text: &str) -> Vec<Finding> {
    let Ok(document) = parsed::document(text) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (name, job) in parsed::jobs(&document) {
        let line = parsed::line_of_job(text, name);
        let at = |message: &str, fix: &str| Finding::new(LINT, WORKFLOW, line, message, fix);
        let uses = std::iter::once(job)
            .chain(parsed::steps(job))
            .filter_map(|holder| holder.get("uses").and_then(Value::as_str));
        for action in uses {
            let named = action.split_once('@').map_or(action, |(named, _)| named);
            if !ACTIONS.contains(&named) {
                found.push(at(
                    &format!("The job `{name}` uses `{named}`, and the release's workflow uses only the actions the stage states, so that no action of its jobs uploads or merges an artefact the stage cannot read"),
                    &format!("Use one of {}, or state the action in the rule of `tools/xtask/src/release/guarded/sums.rs`.", ACTIONS.map(|action| format!("`{action}`")).join(", ")),
                ));
            }
        }
        for step in parsed::steps(job) {
            let uploads = step
                .get("uses")
                .and_then(Value::as_str)
                .and_then(|uses| uses.split_once('@'))
                .is_some_and(|(named, _)| named == UPLOAD);
            if !uploads {
                continue;
            }
            match step.pointer("/with/name") {
                Some(Value::String(artefact)) if !plain(artefact) => found.push(at(
                    &format!("The job `{name}` names an artefact `{artefact}`, and every upload of the release's workflow names its artefact by a literal, or a literal ending in `-` and one value of the matrix, so that the stage reads which artefact it is"),
                    "Name the artefact by a literal, or by a literal and `${{ matrix.<value> }}`.",
                )),
                Some(Value::String(artefact)) if artefact.eq_ignore_ascii_case(DIGESTS) && name != DIGESTS => found.push(at(
                    &format!("The job `{name}` uploads an artefact named `{DIGESTS}`, and only the job `{DIGESTS}` does, so that the sums every publishing job checks are the ones it wrote"),
                    &format!("Give the artefact another name, or take the upload out of `{name}`."),
                )),
                Some(Value::String(_)) | None => {}
                Some(_) => found.push(at(
                    &format!("The job `{name}` names an artefact otherwise than by a string, and every upload of the release's workflow names its artefact by one"),
                    "Name the artefact by a literal.",
                )),
            }
            if step.pointer("/with/overwrite").is_some() {
                found.push(at(
                    &format!("The job `{name}` uploads an artefact with `overwrite`, and no upload of the release's workflow replaces another, so that no job puts other sums in the place of the ones `{DIGESTS}` wrote"),
                    "Take `overwrite` off the upload.",
                ));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::sums;

    /// The case's workflow: `digests` uploads the sums, and `build` uploads an
    /// artefact of its own, one for each value of its matrix.
    const JOBS: &str = "jobs:\n  digests:\n    steps:\n      - uses: actions/checkout@abc\n      - uses: actions/upload-artifact@abc\n        with:\n          name: digests\n          path: SHA256SUMS\n  build:\n    steps:\n      - uses: actions/upload-artifact@abc\n        with:\n          name: platform-${{ matrix.target }}\n          path: out\n";

    /// The messages of the findings of `text`.
    fn said(text: &str) -> Vec<String> {
        sums(text)
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    /// The release's workflow uses only the actions the stage states, names
    /// each artefact by a form the stage reads, and only `digests` uploads
    /// the sums, with no upload replacing another.
    ///
    /// Scenario: a workflow whose `digests` checks out and uploads the
    /// artefact `digests` and whose `build` uploads one named by a literal and
    /// its matrix's value; then, each apart, `build` uploading under the name
    /// `digests`, and `Digests`; by the merging action; by a fork of the upload; as a job
    /// that calls another workflow; with its artefact named
    /// `${{ 'digests' }}`; and with `overwrite: true`.
    ///
    /// Expected behavior:
    /// - the workflow gives no finding;
    /// - each change gives exactly one finding, whose message is, whole, the
    ///   one beside it in the table.
    #[test]
    fn the_release_uses_only_stated_actions_and_only_digests_uploads_the_sums() {
        assert_eq!(said(JOBS), Vec::<String>::new());
        let stated = |named: &str| {
            format!(
                "The job `build` uses `{named}`, and the release's workflow uses only the actions the stage states, so that no action of its jobs uploads or merges an artefact the stage cannot read."
            )
        };
        let upload =
            "      - uses: actions/upload-artifact@abc\n        with:\n          name: platform";
        let cases = [
            (
                JOBS.replace("name: platform-${{ matrix.target }}", "name: digests"),
                "The job `build` uploads an artefact named `digests`, and only the job `digests` does, so that the sums every publishing job checks are the ones it wrote.".to_owned(),
            ),
            (
                JOBS.replace("name: platform-${{ matrix.target }}", "name: Digests"),
                "The job `build` uploads an artefact named `digests`, and only the job `digests` does, so that the sums every publishing job checks are the ones it wrote.".to_owned(),
            ),
            (
                JOBS.replace(upload, &upload.replace("upload-artifact@", "upload-artifact/merge@")),
                stated("actions/upload-artifact/merge"),
            ),
            (
                JOBS.replace(upload, &upload.replace("actions/", "someone/")),
                stated("someone/upload-artifact"),
            ),
            (
                JOBS.replace(
                    "  build:\n    steps:\n",
                    "  build:\n    uses: someone/flow/.github/workflows/x.yml@abc\n    steps:\n",
                ),
                stated("someone/flow/.github/workflows/x.yml"),
            ),
            (
                JOBS.replace("name: platform-${{ matrix.target }}", "name: ${{ 'digests' }}"),
                "The job `build` names an artefact `${{ 'digests' }}`, and every upload of the release's workflow names its artefact by a literal, or a literal ending in `-` and one value of the matrix, so that the stage reads which artefact it is.".to_owned(),
            ),
            (
                JOBS.replace("          path: out\n", "          path: out\n          overwrite: true\n"),
                "The job `build` uploads an artefact with `overwrite`, and no upload of the release's workflow replaces another, so that no job puts other sums in the place of the ones `digests` wrote.".to_owned(),
            ),
        ];
        for (text, words) in cases {
            assert_eq!(said(&text), std::slice::from_ref(&words), "{words}");
        }
    }
}
