// SPDX-License-Identifier: Apache-2.0
//! What each pod the chart renders, the server's and the migration's, is held
//! to of its own security: the `restricted` profile, as the image's user,
//! with no token for the Kubernetes API mounted; and, of each container, the
//! image by its digest alone, its own security, and no `preStop` hook.

use serde_json::Value;

/// The image's user and group, `nonroot` of the base.
pub const USER: i64 = 65532;

/// What a pod of the chart lacks of the `restricted` profile, and of an
/// image by its digest alone, with no `preStop` hook.
pub(super) fn pod_held(pod: &Value) -> Vec<(String, &'static str)> {
    let mut said = Vec::new();
    let held = |pointer: &str, wanted: &Value| pod.pointer(pointer) == Some(wanted);
    let security = [
        ("/automountServiceAccountToken", Value::Bool(false)),
        ("/securityContext/runAsNonRoot", Value::Bool(true)),
        ("/securityContext/runAsUser", Value::from(USER)),
        ("/securityContext/fsGroup", Value::from(USER)),
        (
            "/securityContext/fsGroupChangePolicy",
            Value::from("OnRootMismatch"),
        ),
        (
            "/securityContext/seccompProfile/type",
            Value::from("RuntimeDefault"),
        ),
    ];
    for (pointer, wanted) in &security {
        if !held(pointer, wanted) {
            said.push((
                format!(
                    "The pod's `{}` is not `{}`",
                    pointer.trim_start_matches('/').replace('/', "."),
                    wanted.as_str().map_or_else(|| wanted.to_string(), str::to_owned)
                ),
                "Render the pod's security as `_helpers.tpl`'s `munus.podSecurity` and `munus.podAccount` give it: the image's user, `OnRootMismatch` so that the kubelet leaves the store's folder as the server made it, and no token mounted but the doors'.",
            ));
        }
    }
    for container in pod
        .get("containers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        said.extend(contained(container));
    }
    said
}

/// What a container lacks: its image by digest, its own security, and no
/// `preStop` hook.
fn contained(container: &Value) -> Vec<(String, &'static str)> {
    let mut said = Vec::new();
    let image = container
        .get("image")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !by_digest(image) {
        said.push((
            format!("The image `{image}` is not named by its digest alone"),
            "Name the image `<repository>@sha256:<digest>`, with no tag: a tag can be pushed over.",
        ));
    }
    let held = |pointer: &str, wanted: &Value| container.pointer(pointer) == Some(wanted);
    let drop = Value::Array(vec![Value::from("ALL")]);
    if !held(
        "/securityContext/allowPrivilegeEscalation",
        &Value::Bool(false),
    ) || !held(
        "/securityContext/readOnlyRootFilesystem",
        &Value::Bool(true),
    ) || !held("/securityContext/capabilities/drop", &drop)
    {
        said.push((
            "A container may escalate, write its root or keep a capability".to_owned(),
            "Render the container's security as `_helpers.tpl`'s `munus.containerSecurity` gives it.",
        ));
    }
    if container.pointer("/lifecycle/preStop").is_some() {
        said.push((
            "A container has a `preStop` hook, which delays the `SIGTERM` that starts the server's drain".to_owned(),
            "Remove the hook: on `SIGTERM` the server fails `/readyz` for `listen.drain` seconds itself.",
        ));
    }
    said
}

/// Whether `image` is `<repository>@sha256:<64 hex>`, its repository with no
/// tag.
#[must_use]
pub fn by_digest(image: &str) -> bool {
    let Some((repository, digest)) = image.split_once('@') else {
        return false;
    };
    let named = repository
        .rsplit('/')
        .next()
        .is_some_and(|last| !last.is_empty() && !last.contains(':'));
    let hex = digest.strip_prefix("sha256:").is_some_and(|hex| {
        hex.len() == 64
            && hex
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    });
    repository.contains('/') && named && hex
}
