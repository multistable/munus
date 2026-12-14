// SPDX-License-Identifier: Apache-2.0
//! What `helm template` rendered of the chart, held to what the server's pod
//! needs: one replica replaced by `Recreate`; a grace that holds the drain,
//! the ten seconds calls in flight are given, and a margin; no `preStop`
//! hook; readiness on `/readyz` within two or three seconds, and liveness on
//! `/livez`; a listen address the kubelet's probes reach; the image by its
//! digest alone and the `restricted` profile, which [`super::secured`]
//! holds of each pod; the store in a folder of the volume, never the volume's
//! root, which the kubelet makes group-writable, on a claim that outlives the
//! release; the doors' token, without which a door that checks its caller
//! refuses every bell: the token of the pod's own `ServiceAccount`, the
//! chart's, projected for the doors' audience in a volume the server's
//! container mounts whole, so that the kubelet's rotation reaches its file,
//! and held by no migration's pod, which rings no door; and the
//! `PriorityClass` the values name. Each is read from the manifests, so a
//! template that loses one is a finding whatever its values.

use serde_json::Value;
use toml::de::{DeTable, DeValue};

use super::secured;
use crate::finding::Finding;
use crate::finding::lints::Staged;

/// The seconds the server gives each call in flight after its drain.
pub const CALLS: i64 = 10;

/// The seconds of grace beyond the drain and the calls in flight.
pub const MARGIN: i64 = 10;

/// The listen address of every address of the pod: the kubelet probes the
/// pod's own, which is not known when the chart renders.
pub const EVERY: &str = "0.0.0.0";

/// The annotation by which an uninstall leaves an object, and its value.
pub const KEEP: (&str, &str) = ("helm.sh/resource-policy", "keep");

/// One object that the chart rendered, and the template it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    /// The template, from the root, as `charts/munus/templates/service.yaml`.
    pub source: String,
    /// The object.
    pub value: Value,
}

/// Reads the objects of `helm template`'s output, each with the template
/// that its `# Source:` line names, under the chart's folder `folder`.
///
/// # Errors
///
/// Returns the parser's reason when a document is not YAML.
pub fn manifests(text: &str, folder: &str) -> Result<Vec<Manifest>, String> {
    let mut found = Vec::new();
    for document in text.split("\n---\n") {
        let body = document.trim_start_matches("---\n");
        if body
            .lines()
            .all(|line| line.trim().is_empty() || line.starts_with('#'))
        {
            continue;
        }
        let source = document
            .lines()
            .find_map(|line| line.strip_prefix("# Source: "))
            .and_then(|path| path.split_once('/'))
            .map(|(_, path)| format!("{folder}/{path}"));
        let value: Value = serde_saphyr::from_str(body).map_err(|error| error.to_string())?;
        if let (Some(source), Value::Object(_)) = (source, &value) {
            found.push(Manifest { source, value });
        }
    }
    Ok(found)
}

/// The settings that the chart's `ConfigMap` gives the server, `munus.toml`.
#[must_use]
pub fn settings(manifests: &[Manifest]) -> Option<(&Manifest, &str)> {
    manifests.iter().find_map(|manifest| {
        let text = of_kind(manifest, "ConfigMap")?
            .pointer("/data/munus.toml")?
            .as_str()?;
        Some((manifest, text))
    })
}

/// The findings of everything the server's pod needs that the rendering
/// lacks.
#[must_use]
pub fn judged(manifests: &[Manifest]) -> Vec<Finding> {
    let mut findings = Vec::new();
    let read = settings(manifests).map(|(_, text)| Read::of(text));
    let deployments: Vec<&Manifest> = manifests
        .iter()
        .filter(|manifest| of_kind(manifest, "Deployment").is_some())
        .collect();
    if deployments.len() != 1 || read.is_none() {
        let source = manifests.first().map_or("charts", |found| &found.source);
        findings.push(finding(
            source,
            "The chart renders no single `Deployment` with a `ConfigMap` of `munus.toml`",
            "Render one `Deployment` of the server, and its settings in a `ConfigMap` under the key `munus.toml`.",
        ));
    }
    let accounts: Vec<&Value> = manifests
        .iter()
        .filter_map(|manifest| of_kind(manifest, "ServiceAccount")?.pointer("/metadata/name"))
        .collect();
    for deployment in deployments {
        let said = server(&deployment.value, read.as_ref(), &accounts);
        findings.extend(
            said.into_iter()
                .map(|(message, fix)| finding(&deployment.source, &message, fix)),
        );
    }
    for manifest in manifests {
        let kind = manifest.value.get("kind").and_then(Value::as_str);
        let pod = match kind {
            Some("Deployment" | "Job") => manifest.value.pointer("/spec/template/spec"),
            _ => None,
        };
        let mut said = pod.map_or_default(secured::pod_held);
        if kind == Some("Job") {
            said.extend(pod.and_then(untokened));
        }
        if kind == Some("PersistentVolumeClaim") {
            said.extend(kept(&manifest.value));
        }
        findings.extend(
            said.into_iter()
                .map(|(message, fix)| finding(&manifest.source, &message, fix)),
        );
    }
    findings
}

/// What a claim the chart renders lacks of outliving the release: an
/// uninstall deletes a claim not annotated [`KEEP`], and with it the store,
/// where its class reclaims a released volume by `Delete`.
fn kept(claim: &Value) -> Option<(String, &'static str)> {
    let (key, value) = KEEP;
    let annotation = claim
        .pointer("/metadata/annotations")
        .and_then(|annotations| annotations.get(key))
        .and_then(Value::as_str);
    (annotation != Some(value)).then(|| {
        (
            format!(
                "The store's claim `{}` is not annotated `{key}: {value}`, so an uninstall deletes it, and the store with it where its class reclaims by `Delete`",
                claim.pointer("/metadata/name").and_then(Value::as_str).unwrap_or_default()
            ),
            "Annotate the claim `helm.sh/resource-policy: keep`, as `persistentvolumeclaim.yaml` does: the store outlives the release.",
        )
    })
}

/// What a migration's pod holds that it must not: a projected token of the
/// chart's account, which doors accept as munus, though `munus migrate` rings
/// no door and reads no workload token.
fn untokened(pod: &Value) -> Option<(String, &'static str)> {
    let tokened = pod
        .get("volumes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|volume| volume.pointer("/projected/sources")?.as_array())
        .flatten()
        .any(|source| source.get("serviceAccountToken").is_some());
    tokened.then(|| {
        (
            "The migration's pod holds a projected token of the chart's account, which doors accept as munus, though a migration rings no door".to_owned(),
            "Project the doors' token in the server's pod alone, as `_helpers.tpl`'s `munus.doorVolume` is: `munus migrate` reads no workload token.",
        )
    })
}

/// What the settings say that the pod is held to: the address and the drain,
/// where the store is kept, and the doors' token.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Read {
    /// `listen.address`, none where it is not given, which is `127.0.0.1`.
    address: Option<String>,
    /// `listen.drain`, 0 when it is not given, the default in a pod's mode.
    drain: i64,
    /// `store.data`.
    data: Option<String>,
    /// `doors.token`.
    token: Option<String>,
}

impl Read {
    /// Reads the settings' text; a text that is not TOML says nothing, and
    /// `munus config check` refuses it.
    fn of(text: &str) -> Self {
        let value = |table_name: &str, key: &str| setting(text, table_name, key);
        let drain = match value("listen", "drain") {
            Some(DeValue::Integer(number)) => number.as_str().parse().unwrap_or_default(),
            _ => 0,
        };
        let text = |table_name: &str, key: &str| match value(table_name, key) {
            Some(DeValue::String(path)) => Some(path.to_string()),
            _ => None,
        };
        Self {
            address: text("listen", "address"),
            drain,
            data: text("store", "data"),
            token: text("doors", "token"),
        }
    }
}

/// The value of `key` in the table `table` of the settings' text; none where
/// the text is not TOML, which `munus config check` refuses.
fn setting<'a>(text: &'a str, table: &str, key: &str) -> Option<DeValue<'a>> {
    let root = DeTable::parse(text).ok()?;
    let inner = root.get_ref().get(table)?.get_ref().as_table()?;
    Some(inner.get(key)?.get_ref().clone())
}

/// Whether the settings' text names `key` in the table `table`.
#[must_use]
pub fn names(text: &str, table: &str, key: &str) -> bool {
    setting(text, table, key).is_some()
}

/// What the server's `Deployment` lacks: one replica and `Recreate`, the
/// grace, an address its probes reach, the probes, the store's folder on its
/// volume, and the doors' token of one of `accounts`, the `ServiceAccount`s
/// the chart renders.
fn server(
    deployment: &Value,
    read: Option<&Read>,
    accounts: &[&Value],
) -> Vec<(String, &'static str)> {
    let mut said = Vec::new();
    if deployment.pointer("/spec/replicas").and_then(Value::as_i64) != Some(1) {
        said.push((
            "The server's `Deployment` runs other than one replica, while one volume holds the store's anchor".to_owned(),
            "Render `replicas: 1`; a second server waits on the anchor's lock.",
        ));
    }
    if deployment
        .pointer("/spec/strategy/type")
        .and_then(Value::as_str)
        != Some("Recreate")
    {
        said.push((
            "The server's `Deployment` is not replaced by `Recreate`, so a new pod waits on the volume the old one holds".to_owned(),
            "Render `strategy: {type: Recreate}`.",
        ));
    }
    let pod = deployment
        .pointer("/spec/template/spec")
        .unwrap_or(&Value::Null);
    if let Some(read) = read {
        let least = read.drain + CALLS + MARGIN;
        let grace = pod
            .get("terminationGracePeriodSeconds")
            .and_then(Value::as_i64)
            .unwrap_or(30);
        if grace < least {
            said.push((
                format!("The pod's grace is {grace} seconds, short of the drain's {} and the {CALLS} that calls in flight are given, with a margin of {MARGIN}: {least}", read.drain),
                "Render `terminationGracePeriodSeconds` as `listen.drain` and 20.",
            ));
        }
        if read.address.as_deref() != Some(EVERY) {
            said.push((
                format!(
                    "`listen.address` is {}, which the kubelet's probes, sent to the pod's own address, do not reach, so the pod never comes ready",
                    read.address.as_deref().map_or_else(|| "not given, `127.0.0.1`".to_owned(), |address| format!("`{address}`"))
                ),
                "Render `listen.address` as `0.0.0.0`: the pod's address is not known when the chart renders, and the NetworkPolicy, not the address, bounds who calls.",
            ));
        }
        said.extend(stored(pod, read.data.as_deref()));
        said.extend(tokened(pod, read.token.as_deref(), accounts));
    }
    let container = pod.pointer("/containers/0").unwrap_or(&Value::Null);
    said.extend(probed(container));
    said
}

/// What the server's container lacks of its probes: readiness on `/readyz`
/// within two or three seconds, and a liveness and a startup probe on
/// `/livez`.
fn probed(container: &Value) -> Vec<(String, &'static str)> {
    let mut said = Vec::new();
    let path = |probe: &str| {
        container
            .pointer(&format!("/{probe}/httpGet/path"))
            .and_then(Value::as_str)
    };
    let timeout = container
        .pointer("/readinessProbe/timeoutSeconds")
        .and_then(Value::as_i64)
        .unwrap_or(1);
    if path("readinessProbe") != Some("/readyz") || !(2..=3).contains(&timeout) {
        said.push((
            format!("The readiness probe is not `/readyz` waited for two or three seconds: it waits {timeout}"),
            "Probe readiness with `httpGet` on `/readyz` and `timeoutSeconds: 2`, above the server's own one second on the store and the anchor.",
        ));
    }
    for probe in ["livenessProbe", "startupProbe"] {
        if path(probe) != Some("/livez") {
            said.push((
                format!("The `{probe}` is not on `/livez`, which answers while the process serves"),
                "Probe with `httpGet` on `/livez`; `/readyz` fails through a drain and a store's outage, which no restart mends.",
            ));
        }
    }
    said
}

/// Whether the store's folder lies under the volume, below its root: the
/// kubelet makes the root group-writable under `fsGroup`, and the server
/// refuses a folder its group can write, so it keeps the store in one it
/// makes itself.
fn stored(pod: &Value, data: Option<&str>) -> Vec<(String, &'static str)> {
    let claim = pod
        .get("volumes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|volume| volume.get("persistentVolumeClaim").is_some())
        .and_then(|volume| volume.get("name"));
    let mounted = pod
        .pointer("/containers/0/volumeMounts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|mount| claim.is_some() && mount.get("name") == claim)
        .and_then(|mount| mount.get("mountPath"))
        .and_then(Value::as_str);
    match (mounted, data) {
        (Some(root), Some(data))
            if data
                .strip_prefix(root)
                .is_some_and(|rest| rest.len() > 1 && rest.starts_with('/')) =>
        {
            Vec::new()
        }
        _ => vec![(
            format!(
                "`store.data` is {}, not a folder below the volume's root, {}",
                data.unwrap_or("not given"),
                mounted.unwrap_or("which is not mounted")
            ),
            "Mount the claim at `/data` and set `store.data` to `/data/munus`, a folder the server makes owner-only; the kubelet makes the volume's root group-writable.",
        )],
    }
}

/// Whether the doors' token is the file of the pod's own token, projected
/// for an audience in a volume that the server's container mounts whole, and
/// whether the pod runs as one of `accounts`, the chart's: a door that checks
/// its caller refuses a bell without the token, and knows its sender by the
/// account; a file mounted by `subPath` is never updated when the kubelet
/// rotates the token.
fn tokened(pod: &Value, token: Option<&str>, accounts: &[&Value]) -> Vec<(String, &'static str)> {
    let mut said = Vec::new();
    let account = pod.get("serviceAccountName");
    if !account.is_some_and(|name| accounts.contains(&name)) {
        said.push((
            format!(
                "The pod runs as {}, not a ServiceAccount the chart renders",
                account.and_then(Value::as_str).map_or_else(|| "the namespace's `default`".to_owned(), |name| format!("`{name}`"))
            ),
            "Render the chart's ServiceAccount and name it in the pod's `serviceAccountName`: a door knows the bell's sender by it.",
        ));
    }
    let projected: Vec<(&Value, &str)> = pod
        .get("volumes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|volume| {
            let sources = volume.pointer("/projected/sources")?.as_array()?;
            let file = sources.iter().find_map(|source| {
                let projection = source.get("serviceAccountToken")?;
                let audience = projection.get("audience").and_then(Value::as_str)?;
                (!audience.is_empty()).then_some(())?;
                projection.get("path").and_then(Value::as_str)
            })?;
            Some((volume.get("name")?, file))
        })
        .collect();
    let received = pod
        .pointer("/containers/0/volumeMounts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|mount| mount.get("subPath").is_none())
        .filter_map(|mount| {
            let root = mount.get("mountPath").and_then(Value::as_str)?;
            let (_, file) = projected
                .iter()
                .find(|(name, _)| mount.get("name") == Some(name))?;
            Some(format!("{root}/{file}"))
        })
        .any(|path| token == Some(path.as_str()));
    if !received {
        said.push((
            format!(
                "`doors.token` is {}, not the file of the pod's token projected for an audience, which the server's container mounts whole",
                token.unwrap_or("not given")
            ),
            "Project the ServiceAccount's token for `doors.token.audience` in a volume the server mounts whole, and set `doors.token` to its file: a door that checks its caller refuses a bell without the token, and the kubelet rotates it in place.",
        ));
    }
    said
}

/// What each pod of the chart lacks of the `PriorityClass` that the values
/// name, `wanted`, or none where they name none.
#[must_use]
pub fn placed(manifests: &[Manifest], wanted: Option<&str>) -> Vec<Finding> {
    manifests
        .iter()
        .filter_map(|manifest| {
            let pod = match manifest.value.get("kind").and_then(Value::as_str) {
                Some("Deployment" | "Job") => manifest.value.pointer("/spec/template/spec")?,
                _ => return None,
            };
            let class = pod.get("priorityClassName").and_then(Value::as_str);
            (class != wanted).then(|| {
                finding(
                    &manifest.source,
                    &format!(
                        "The pod's `priorityClassName` is {}, where the values name {}",
                        class.unwrap_or("not given"),
                        wanted.unwrap_or("none")
                    ),
                    "Render `priorityClassName` in each pod from the values, as `_helpers.tpl`'s `munus.podAccount` does.",
                )
            })
        })
        .collect()
}

/// The object when it is of `kind`.
fn of_kind<'a>(manifest: &'a Manifest, kind: &str) -> Option<&'a Value> {
    (manifest.value.get("kind").and_then(Value::as_str) == Some(kind)).then_some(&manifest.value)
}

/// A finding of the stage at a template's first line.
fn finding(source: &str, message: &str, fix: &str) -> Finding {
    Finding::new(Staged::Chart, source, 1, message, fix)
}
