// SPDX-License-Identifier: Apache-2.0
//! A bundle is checked against each of its subjects, so a job that downloads
//! the bundles a job attests downloads what that job attested. The job that
//! attests (`actions/attest`) downloads, each by its name or its pattern, the
//! artefacts that hold its subjects and their bills, and uploads its
//! bundles; any other job that downloads one of those bundles downloads each
//! of those artefacts too, by the same name, by a pattern that holds it, or
//! with every artefact. The stage reads both lists from the workflow, so
//! neither is kept by hand: a job that downloads the bundles by a pattern
//! gets a new one the day `attest` attests a new artefact, and must get that
//! artefact as well.

use serde_json::Value;

use crate::finding::Finding;
use crate::release::guarded::reach::{Named, by_id, downloads, overlap, uploads, uses};
use crate::release::{LINT, WORKFLOW, parsed};

/// The action that attests.
const ATTEST: &str = "actions/attest@";

/// Whether a download of `wanted` brings every artefact that `named` may
/// name: the same name, or a pattern, or every artefact, that holds it.
fn covers((wanted, more): &Named, (named, also): &Named) -> bool {
    if *more {
        named.starts_with(wanted.as_str())
    } else {
        !also && named == wanted
    }
}

/// An artefact's name as the stage reads it, a pattern's with its `*`.
fn written((text, more): &Named) -> String {
    if *more {
        format!("{text}*")
    } else {
        text.clone()
    }
}

/// The finding of each job of the workflow's `text` that downloads a bundle
/// a job that attests uploads, and not every artefact that job downloads to
/// attest.
#[must_use]
pub fn subjects(text: &str) -> Vec<Finding> {
    let document = parsed::document(text).unwrap_or(Value::Null);
    let jobs = by_id(&document);
    jobs.iter()
        .filter(|(_, job)| parsed::steps(job).iter().any(|step| uses(step, ATTEST)))
        .flat_map(|(attester, attesting)| lacking(text, &jobs, attester, attesting))
        .collect()
}

/// The finding of each other job of `jobs` that downloads a bundle that
/// `attester` uploads, and not an artefact `attester` downloads to attest.
fn lacking(text: &str, jobs: &[(&str, &Value)], attester: &str, attesting: &Value) -> Vec<Finding> {
    let bundles = uploads(attesting);
    let sources = downloads(attesting);
    let mut found = Vec::new();
    for (id, job) in jobs.iter().filter(|(id, _)| *id != attester) {
        let wanted = downloads(job);
        if !wanted
            .iter()
            .any(|want| bundles.iter().any(|bundle| overlap(want, bundle)))
        {
            continue;
        }
        for missing in sources
            .iter()
            .filter(|one| !wanted.iter().any(|want| covers(want, one)))
            .map(written)
        {
            found.push(Finding::new(
                LINT,
                WORKFLOW,
                parsed::line_of_job(text, id),
                &format!("The job `{id}` downloads the bundles that `{attester}` uploads, and not the artefact `{missing}`, which `{attester}` downloads to attest: each bundle is checked against its subjects, and a subject the job does not hold fails that check"),
                &format!("Download `{missing}` in `{id}`, by its name or its pattern, as `{attester}` does."),
            ));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::subjects;

    /// The case's workflow: `attest` downloads the platforms by a pattern
    /// and the TypeScript client's package by its name, attests, and uploads
    /// a bundle for each entry; `publish` downloads both and the bundles by
    /// their pattern; `check` downloads the package alone.
    const JOBS: &str = "jobs:\n  attest:\n    steps:\n      - uses: actions/download-artifact@abc\n        with:\n          pattern: platform-*\n      - uses: actions/download-artifact@abc\n        with:\n          name: client-npm\n      - uses: actions/attest@abc\n      - uses: actions/upload-artifact@abc\n        with:\n          name: attestation-${{ matrix.name }}\n  publish:\n    needs: attest\n    steps:\n      - uses: actions/download-artifact@abc\n        with:\n          pattern: platform-*\n      - uses: actions/download-artifact@abc\n        with:\n          name: client-npm\n      - uses: actions/download-artifact@abc\n        with:\n          pattern: attestation-*\n  check:\n    needs: attest\n    steps:\n      - uses: actions/download-artifact@abc\n        with:\n          name: client-npm\n";

    /// The release's workflow as the tree holds it.
    const TREE: &str = include_str!("../../../../../.github/workflows/release.yml");

    /// The messages of the findings of `text`.
    fn said(text: &str) -> Vec<String> {
        subjects(text)
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    /// The one finding that `id` lacks `missing`, which `attest` downloads.
    fn lacks(id: &str, missing: &str) -> Vec<String> {
        vec![format!(
            "The job `{id}` downloads the bundles that `attest` uploads, and not the artefact `{missing}`, which `attest` downloads to attest: each bundle is checked against its subjects, and a subject the job does not hold fails that check."
        )]
    }

    /// A job that downloads the bundles of the job that attests downloads
    /// each artefact that job downloads to attest.
    ///
    /// Scenario: a workflow whose `attest` downloads the platforms by a
    /// pattern and `client-npm` by its name, attests and uploads its
    /// bundles; whose `publish` downloads both and the bundles by their
    /// pattern; and whose `check` downloads `client-npm` alone. Then, each
    /// apart: `publish` without `client-npm`; `publish` taking one platform
    /// by its name in place of the pattern; `publish` downloading every
    /// artefact in place of the bundles' pattern; and `attest` attesting
    /// nothing.
    ///
    /// Expected behavior:
    /// - the workflow gives no finding, `check` reading no bundle;
    /// - without `client-npm`, one finding: `publish` lacks `client-npm`;
    /// - one platform by its name, one finding: `publish` lacks `platform-*`;
    /// - every artefact, and an `attest` that attests nothing, no finding.
    #[test]
    fn a_job_that_downloads_the_bundles_downloads_what_they_attest() {
        let client = "      - uses: actions/download-artifact@abc\n        with:\n          name: client-npm\n      - uses: actions/download-artifact@abc\n        with:\n          pattern: attestation-*\n";
        assert_eq!(said(JOBS), Vec::<String>::new());
        assert_eq!(
            said(&JOBS.replace(client, "      - uses: actions/download-artifact@abc\n        with:\n          pattern: attestation-*\n")),
            lacks("publish", "client-npm")
        );
        assert_eq!(
            said(&JOBS.replacen("    needs: attest\n    steps:\n      - uses: actions/download-artifact@abc\n        with:\n          pattern: platform-*\n", "    needs: attest\n    steps:\n      - uses: actions/download-artifact@abc\n        with:\n          name: platform-a\n", 1)),
            lacks("publish", "platform-*")
        );
        assert_eq!(
            said(&JOBS.replace(
                "          pattern: attestation-*\n",
                "          path: artefacts\n"
            )),
            Vec::<String>::new()
        );
        assert_eq!(
            said(&JOBS.replace("      - uses: actions/attest@abc\n", "")),
            Vec::<String>::new()
        );
    }

    /// The release on GitHub holds every subject of the bundles it checks,
    /// and the stage finds it the day it does not.
    ///
    /// Scenario: the release's workflow as the tree holds it; then the same
    /// with `publish-github`'s download of `client-npm` taken out, the
    /// artefact of the TypeScript client's package, which `attest` attests.
    ///
    /// Expected behavior:
    /// - the tree's workflow gives no finding;
    /// - without the download, exactly one finding: `publish-github` lacks
    ///   `client-npm`.
    #[test]
    fn the_release_on_github_downloads_every_artefact_attest_attests() {
        assert_eq!(said(TREE), Vec::<String>::new());
        let download = "      - uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2\n        with:\n          name: client-npm\n          path: artefacts\n";
        let start = TREE.find("\n  publish-github:\n").unwrap_or_default();
        let end = TREE
            .get(start + 1..)
            .and_then(|rest| rest.find("\n  rehearse-tag:\n"))
            .map_or(TREE.len(), |at| start + 1 + at);
        let job = TREE.get(start..end).unwrap_or_default();
        assert!(
            job.contains(download),
            "publish-github downloads client-npm"
        );
        let planted = TREE.replacen(job, &job.replacen(download, "", 1), 1);
        assert_eq!(said(&planted), lacks("publish-github", "client-npm"));
    }
}
