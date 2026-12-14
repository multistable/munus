// SPDX-License-Identifier: Apache-2.0
//! The names and labels the chart renders, held to what Kubernetes admits for
//! every release name Helm admits: Helm admits a release's name of 53
//! characters, and the chart's names grow from it, so the stage renders the
//! chart released under two such names, [`RELEASES`], one holding `munus` and
//! one not, beside the release `munus`.
//!
//! A Service's name is a DNS label, of 63 bytes at most, and a Job's is held
//! to 63 too, since Kubernetes labels the Job's pods with it; every other
//! name is a DNS subdomain, of 253. A label's value holds 63 bytes at most,
//! wherever a map of labels is rendered: an object's, its pods', and each
//! selector's.

use serde_json::Value;

use super::rendered::Manifest;
use crate::finding::Finding;
use crate::finding::lints::Staged;

/// Two release names of 53 characters, the longest Helm admits: one that the
/// chart's names add `-munus` to, and one holding `munus`, which they keep.
pub const RELEASES: [&str; 2] = [
    "a-release-named-as-long-as-helm-admits-a-release-name",
    "munus-of-a-release-named-as-long-as-helm-admits-names",
];

/// The bytes a label's value holds at most.
pub const LABEL: usize = 63;

/// The findings of `manifests`, the chart released as `release`: each name
/// past what Kubernetes admits of its kind, and each label's value past
/// [`LABEL`].
#[must_use]
pub fn named(manifests: &[Manifest], release: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    for manifest in manifests {
        let kind = text(&manifest.value, "/kind");
        let name = text(&manifest.value, "/metadata/name");
        let (limit, why) = limit(kind);
        if name.len() > limit {
            findings.push(Finding::new(
                Staged::Chart,
                &manifest.source,
                1,
                &format!(
                    "Released as `{release}`, a name Helm admits, the {kind}'s name `{name}` is {} bytes, past the {limit} that Kubernetes admits of {why}, so the release fails",
                    name.len()
                ),
                &format!(
                    "Cut the name's base so that the whole fits {limit} bytes for every release name of 53 characters, then trim a trailing `-`, as `job.yaml` cuts the Job's."
                ),
            ));
        }
        let mut labels = Vec::new();
        labelled(&manifest.value, &mut labels);
        for (key, value) in labels {
            if value.len() > LABEL {
                findings.push(Finding::new(
                    Staged::Chart,
                    &manifest.source,
                    1,
                    &format!(
                        "Released as `{release}`, a name Helm admits, the {kind} `{name}` has the label `{key}` of {} bytes, past the {LABEL} that Kubernetes admits of a label's value, so the release fails",
                        value.len()
                    ),
                    "Cut the value to 63 bytes for every release name of 53 characters, as `munus.fullname` cuts the release's name.",
                ));
            }
        }
    }
    findings
}

/// The bytes a name of `kind` holds at most, with what that kind's name is.
fn limit(kind: &str) -> (usize, &'static str) {
    match kind {
        "Service" => (63, "a Service's name, a DNS label"),
        "Job" => (63, "a Job's name, which labels its pods"),
        _ => (253, "a name, a DNS subdomain"),
    }
}

/// Each key and value of every map of labels in `value`, at any depth: an
/// object's `labels`, and a selector's `matchLabels`.
fn labelled<'a>(value: &'a Value, found: &mut Vec<(&'a str, &'a str)>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                if let ("labels" | "matchLabels", Value::Object(labels)) = (key.as_str(), inner) {
                    found.extend(
                        labels
                            .iter()
                            .filter_map(|(key, value)| Some((key.as_str(), value.as_str()?))),
                    );
                }
                labelled(inner, found);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| labelled(item, found)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// The text at `pointer` in `value`, empty where there is none.
fn text<'a>(value: &'a Value, pointer: &str) -> &'a str {
    value.pointer(pointer).and_then(Value::as_str).unwrap_or("")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A manifest of `value`, from the Job's template.
    fn manifest(value: Value) -> Manifest {
        Manifest {
            source: "charts/munus/templates/job.yaml".to_owned(),
            value,
        }
    }

    /// Names and labels within their limits pass, and each one past its limit
    /// is one finding.
    ///
    /// Scenario: a Job named in 63 bytes with a label of 63, a Job named in
    /// 64, a `ConfigMap` named in 64, a Service named in 64, and a Deployment
    /// whose pods' label holds 64.
    ///
    /// Expected behavior:
    /// - the first is no finding, and the `ConfigMap` is none either, its limit
    ///   being 253;
    /// - the Job of 64 and the Service of 64 are one finding each, naming 63;
    /// - the pods' label is one finding, naming its key.
    #[test]
    fn a_name_or_a_label_past_its_limit_is_a_finding() {
        let at = |n: usize| "x".repeat(n);
        let manifests = [
            manifest(json!({"kind": "Job", "metadata": {"name": at(63), "labels": {"a": at(63)}}})),
            manifest(json!({"kind": "Job", "metadata": {"name": at(64)}})),
            manifest(json!({"kind": "ConfigMap", "metadata": {"name": at(64)}})),
            manifest(json!({"kind": "Service", "metadata": {"name": at(64)}})),
            manifest(json!({"kind": "Deployment", "metadata": {"name": "d"},
                "spec": {"template": {"metadata": {"labels": {"b": at(64)}}}}})),
        ];

        let found: Vec<String> = named(&manifests, "r")
            .iter()
            .map(|finding| finding.message.clone())
            .collect();

        assert_eq!(found.len(), 3, "{found:?}");
        assert!(
            found[0].contains("the Job's name") && found[0].contains("is 64 bytes, past the 63")
        );
        assert!(found[1].contains("the Service's name") && found[1].contains("past the 63"));
        assert!(found[2].contains("the Deployment `d` has the label `b` of 64 bytes"));
    }
}
