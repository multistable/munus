// SPDX-License-Identifier: Apache-2.0
//! The chart over two revisions of its values, the second one value apart,
//! as an upgrade applies them. Kubernetes refuses a Job's pod changed in
//! place, and an upgrade it refuses leaves the release failed, as every
//! upgrade after it: so the migration's Job keeps its name only where its pod
//! is unchanged. The server reads its settings at its start alone, from a
//! file mounted by `subPath` that the kubelet never updates: so a change to
//! the settings changes the server's pod, which replaces it, and renames the
//! Job, which runs the migration on them. Each file of `ci/revisions/`
//! changes one value a pod reads, layered over each file of test values, and
//! [`revised`] holds each pair; a revision that changes nothing over any file
//! of values would hold nothing, and the stage finds it.

use serde_json::Value;

use super::rendered::{Manifest, settings};
use crate::finding::Finding;
use crate::finding::lints::Staged;

/// The findings of the chart rendered as `after`, with the revision at
/// `revision` layered over the values that rendered it as `before`.
#[must_use]
pub fn revised(before: &[Manifest], after: &[Manifest], revision: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    let resettled = settings(before).map(|(_, text)| text) != settings(after).map(|(_, text)| text);
    let template = |manifest: &Manifest| manifest.value.pointer("/spec/template").cloned();
    for (old, new) in paired(before, after, "Job") {
        let name = old
            .value
            .pointer("/metadata/name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if old.value.pointer("/metadata/name") != new.value.pointer("/metadata/name") {
            continue;
        }
        if template(old) != template(new) {
            found.push(finding(
                &new.source,
                &format!("The migration's Job keeps its name `{name}` over `{revision}`, which changes its pod: Kubernetes refuses a Job's pod changed in place, so the upgrade fails and leaves the release failed, as every upgrade after it"),
                "Name the Job from a hash of its whole rendered pod, as `job.yaml` does, so that any value its pod reads renames it.",
            ));
        } else if resettled {
            found.push(finding(
                &new.source,
                &format!("The migration's Job keeps its name `{name}` over `{revision}`, which changes the settings, so the migration does not run on them"),
                "Carry the settings' SHA-256 in the Job's pod, as `job.yaml`'s `checksum/config` does, so that its name, a hash of that pod, changes with them.",
            ));
        }
    }
    for (old, new) in paired(before, after, "Deployment") {
        if resettled && template(old) == template(new) {
            found.push(finding(
                &new.source,
                &format!("The server's pod is unchanged over `{revision}`, which changes the settings, so the server keeps the old ones: it reads them at its start alone, from a file mounted by `subPath`, which the kubelet never updates"),
                "Carry the settings' SHA-256 in the pod's template as `checksum/config`, as `deployment.yaml` does, so that a changed setting replaces the pod.",
            ));
        }
    }
    found
}

/// Each object of `kind` in `before`, with the one of `after` from the same
/// template.
fn paired<'a>(
    before: &'a [Manifest],
    after: &'a [Manifest],
    kind: &str,
) -> Vec<(&'a Manifest, &'a Manifest)> {
    let of =
        |manifest: &&Manifest| manifest.value.get("kind").and_then(Value::as_str) == Some(kind);
    before
        .iter()
        .filter(of)
        .filter_map(|old| {
            let new = after
                .iter()
                .filter(of)
                .find(|new| new.source == old.source)?;
            Some((old, new))
        })
        .collect()
}

/// A finding of the stage at a template's first line.
fn finding(source: &str, message: &str, fix: &str) -> Finding {
    Finding::new(Staged::Chart, source, 1, message, fix)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::revised;
    use crate::stages::chart::rendered::Manifest;

    /// The settings, the server's pod and the migration's Job, as the chart
    /// renders them; `pod` stands for each pod, `name` for the Job's.
    fn rendered(settings: &str, pod: &str, name: &str) -> Vec<Manifest> {
        let at = |file: &str, value| Manifest {
            source: format!("charts/munus/templates/{file}"),
            value,
        };
        vec![
            at(
                "configmap.yaml",
                json!({ "kind": "ConfigMap", "data": { "munus.toml": settings } }),
            ),
            at(
                "deployment.yaml",
                json!({ "kind": "Deployment", "spec": { "template": { "pod": pod } } }),
            ),
            at(
                "job.yaml",
                json!({ "kind": "Job", "metadata": { "name": name }, "spec": { "template": { "pod": pod } } }),
            ),
        ]
    }

    /// The messages of the findings of `after` over `before`.
    fn said(before: &[Manifest], after: &[Manifest]) -> Vec<String> {
        revised(before, after, "charts/munus/ci/revisions/x.yaml")
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    /// A Job renamed with its pod passes; one that keeps its name over a
    /// changed pod, or over changed settings, is a finding; so is a server's
    /// pod unchanged over changed settings.
    ///
    /// Scenario: the rendering `a`; then, as its revision: the same; the pod
    /// changed and the Job renamed; the settings and the pod changed and the
    /// Job renamed; the pod changed and the Job's name kept; the settings
    /// changed alone, the Job's name kept; and the settings changed alone,
    /// the Job renamed.
    ///
    /// Expected behavior:
    /// - the first three give no finding;
    /// - the fourth one finding, that the Job keeps its name over a changed
    ///   pod; the fifth two, that the Job keeps its name over changed settings
    ///   and that the server's pod is unchanged; the sixth one, the server's.
    #[test]
    fn a_job_is_renamed_with_its_pod_and_settings_replace_the_server_s_pod() {
        let before = rendered("a", "a", "m-1");
        let pod =
            "keeps its name `m-1` over `charts/munus/ci/revisions/x.yaml`, which changes its pod";
        let job = "keeps its name `m-1` over `charts/munus/ci/revisions/x.yaml`, which changes the settings";
        let server = "The server's pod is unchanged over";

        assert_eq!(said(&before, &before), Vec::<String>::new());
        assert_eq!(
            said(&before, &rendered("a", "b", "m-2")),
            Vec::<String>::new()
        );
        assert_eq!(
            said(&before, &rendered("b", "b", "m-2")),
            Vec::<String>::new()
        );
        let kept = said(&before, &rendered("a", "b", "m-1"));
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert!(kept[0].contains(pod), "{kept:?}");
        let resettled = said(&before, &rendered("b", "a", "m-1"));
        assert_eq!(resettled.len(), 2, "{resettled:?}");
        assert!(resettled[0].contains(job), "{resettled:?}");
        assert!(resettled[1].starts_with(server), "{resettled:?}");
        let unreplaced = said(&before, &rendered("b", "a", "m-2"));
        assert_eq!(unreplaced.len(), 1, "{unreplaced:?}");
        assert!(unreplaced[0].starts_with(server), "{unreplaced:?}");
    }
}
