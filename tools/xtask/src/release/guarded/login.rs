// SPDX-License-Identifier: Apache-2.0
//! An attestation pushed to a registry follows a login to that registry in
//! Docker's own file. `actions/attest` with `push-to-registry` takes its
//! credential from `$HOME/.docker/config.json` alone, under the registry's
//! host, and `skopeo login` writes its own file unless `--authfile` names
//! another: a job logged in by skopeo's default pushes its image, then fails
//! at the attestation, in a release after the other registries have
//! published. So, in every workflow of the tree, each step that uses
//! `actions/attest`, `actions/attest-build-provenance` or
//! `actions/attest-sbom` and does not set `push-to-registry` false needs, in
//! an earlier step of the same job, the line `skopeo login --authfile
//! "$HOME/.docker/config.json" <registry>`, where the registry is the host
//! that the step's `subject-name` opens with: written there, or read through
//! `${{ steps.<id>.outputs.<key> }}` to the line of that step that writes
//! `<key>=` to `$GITHUB_OUTPUT`, and, where that is `$<variable>`, the line
//! that sets the variable. A subject read no other way is a finding.

use serde_json::Value;

use crate::finding::Finding;
use crate::release::{LINT, parsed};

/// The actions that attest, each of which can push its attestation to the
/// subject's registry.
const ATTEST: [&str; 3] = [
    "actions/attest",
    "actions/attest-build-provenance",
    "actions/attest-sbom",
];

/// Docker's own file, as a login names it, after the shell's quotes.
const DOCKER_FILE: &str = "$HOME/.docker/config.json";

/// The options of `skopeo login` that take the next word as their value.
const VALUED: [&str; 7] = [
    "--authfile",
    "--cert-dir",
    "--compat-auth-file",
    "--password",
    "-p",
    "--username",
    "-u",
];

/// A word without the one pair of quotes around it.
fn unquoted(word: &str) -> &str {
    ['"', '\'']
        .iter()
        .find_map(|quote| {
            word.strip_prefix(*quote)
                .and_then(|rest| rest.strip_suffix(*quote))
        })
        .unwrap_or(word)
}

/// Whether a step uses one of [`ATTEST`] and pushes its attestation: any
/// value of `push-to-registry` but none and false.
fn pushes(step: &Value) -> bool {
    let attests = step
        .get("uses")
        .and_then(Value::as_str)
        .is_some_and(|uses| ATTEST.contains(&uses.split_once('@').map_or(uses, |(name, _)| name)));
    let pushed = match step.pointer("/with/push-to-registry") {
        None | Some(Value::Null | Value::Bool(false)) => false,
        Some(Value::String(text)) => !text.trim().eq_ignore_ascii_case("false"),
        Some(_) => true,
    };
    attests && pushed
}

/// The registry an image's name opens with: the host before its first `/`,
/// which holds a `.` or a `:` or is `localhost`, as Docker reads one; none
/// where the name holds a shell or workflow expression before it.
fn registry(name: &str) -> Option<&str> {
    let (host, _) = name.split_once('/')?;
    let plain = !host.is_empty() && !host.contains(['$', '{', '}', '`', '"', '\'', ' ']);
    let host_like = host.contains(['.', ':']) || host == "localhost";
    (plain && host_like).then_some(host)
}

/// The value the line of `lines` sets for the shell variable `variable`.
fn set<'a>(lines: &[&'a str], variable: &str) -> Option<&'a str> {
    lines.iter().find_map(|line| {
        line.strip_prefix(variable)
            .and_then(|rest| rest.strip_prefix('='))
            .map(unquoted)
    })
}

/// The value the line of `lines` writes to `$GITHUB_OUTPUT` as `key`, its
/// variable read where it is one.
fn output<'a>(lines: &[&'a str], key: &str) -> Option<&'a str> {
    let written = lines.iter().find_map(|line| {
        let (said, file) = line.split_once(">>")?;
        if unquoted(file.trim()) != "$GITHUB_OUTPUT" {
            return None;
        }
        unquoted(said.trim().strip_prefix("echo ")?.trim())
            .strip_prefix(key)?
            .strip_prefix('=')
    })?;
    let variable = written
        .strip_prefix("${")
        .and_then(|rest| rest.strip_suffix('}'))
        .or_else(|| written.strip_prefix('$'));
    match variable {
        Some(name) => set(lines, name),
        None => Some(written),
    }
}

/// The registry of the subject of the step at `index` of `steps`: the host
/// its `subject-name` opens with, written there or read through an earlier
/// step's output.
fn subject_registry(steps: &[Value], index: usize) -> Option<&str> {
    let subject = steps
        .get(index)?
        .pointer("/with/subject-name")?
        .as_str()?
        .trim();
    let Some(expression) = subject
        .strip_prefix("${{")
        .and_then(|rest| rest.strip_suffix("}}"))
    else {
        return registry(subject);
    };
    let (id, key) = expression
        .trim()
        .strip_prefix("steps.")?
        .split_once(".outputs.")?;
    let step = steps
        .get(..index)?
        .iter()
        .find(|step| step.get("id").and_then(Value::as_str) == Some(id))?;
    output(&parsed::executed(step), key).and_then(registry)
}

/// The registry and the file of a line's `skopeo login`.
fn login(line: &str) -> Option<(&str, Option<&str>)> {
    let command = line
        .split('|')
        .map(str::trim)
        .find_map(|part| part.strip_prefix("skopeo login "))?;
    let mut words = command.split_ascii_whitespace();
    let mut host = None;
    let mut file = None;
    while let Some(word) = words.next() {
        if let Some(value) = word.strip_prefix("--authfile=") {
            file = Some(unquoted(value));
        } else if word == "--authfile" {
            file = words.next().map(unquoted);
        } else if VALUED.contains(&word) {
            words.next();
        } else if !word.starts_with('-') && host.is_none() {
            host = Some(unquoted(word));
        }
    }
    host.map(|host| (host, file))
}

/// Whether a step of `steps` logs in to `registry` in Docker's own file.
fn logged_in_to(steps: &[Value], registry: &str) -> bool {
    steps.iter().any(|step| {
        parsed::executed(step)
            .iter()
            .filter_map(|line| login(line))
            .any(|(host, file)| host == registry && file == Some(DOCKER_FILE))
    })
}

/// The finding of each step of `files` that pushes an attestation to a
/// registry with no login to it in Docker's own file before it, in its job,
/// or whose registry the stage cannot read.
#[must_use]
pub fn logged_in(files: &[(String, String)]) -> Vec<Finding> {
    files
        .iter()
        .filter_map(|(path, text)| Some((path, text, parsed::document(text).ok()?)))
        .flat_map(|(path, text, document)| in_workflow(path, text, &document))
        .collect()
}

/// The findings of the workflow at `path`, whose text is `text` and whose
/// document is `document`.
fn in_workflow(path: &str, text: &str, document: &Value) -> Vec<Finding> {
    let mut found = Vec::new();
    for (name, job) in parsed::jobs(document) {
        let steps = parsed::steps(job);
        let line = parsed::line_of_job(text, name);
        for (index, step) in steps.iter().enumerate().filter(|(_, step)| pushes(step)) {
            let label = step
                .get("name")
                .or_else(|| step.get("uses"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let Some(host) = subject_registry(steps, index) else {
                found.push(Finding::new(
                    LINT,
                    path,
                    line,
                    &format!("The job `{name}` of `{path}` pushes the attestation of the step `{label}` to a registry that the stage cannot read from its `subject-name`, so no login to it can be held"),
                    "Name the subject `<registry>/<name>` in `subject-name`, or as the output of an earlier step of the job that writes `echo \"<key>=$<variable>\" >> \"$GITHUB_OUTPUT\"` after the line `<variable>=\"<registry>/<name>\"`.",
                ));
                continue;
            };
            let before = steps.get(..index).unwrap_or_default();
            if !logged_in_to(before, host) {
                found.push(Finding::new(
                    LINT,
                    path,
                    line,
                    &format!("The job `{name}` of `{path}` pushes the attestation of the step `{label}` to `{host}` with no login to `{host}` before it in `{DOCKER_FILE}`, the one file `actions/attest` reads a credential from, so it would fail after the image is pushed"),
                    &format!("Log in to `{host}` in an earlier step of the job with `printf '%s' \"$TOKEN\" | skopeo login --authfile \"{DOCKER_FILE}\" {host} --username \"$ACTOR\" --password-stdin`, never in skopeo's own file."),
                ));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::logged_in;

    /// The case's job: a push step that logs in to `ghcr.io` in Docker's own
    /// file and names its image, then an attestation pushed to that image's
    /// registry.
    const JOB: &str = "jobs:\n  publish:\n    steps:\n      - id: push\n        run: |\n          name=\"ghcr.io/${REPOSITORY,,}\"\n          printf '%s' \"$TOKEN\" | skopeo login --authfile \"$HOME/.docker/config.json\" ghcr.io --username \"$ACTOR\" --password-stdin\n          echo \"name=$name\" >> \"$GITHUB_OUTPUT\"\n      - name: Attest\n        uses: actions/attest@abc # v4\n        with:\n          subject-name: ${{ steps.push.outputs.name }}\n          subject-digest: sha256:aa\n          push-to-registry: true\n";

    /// The case's login line, as `JOB` holds it.
    const LOGIN: &str = "          printf '%s' \"$TOKEN\" | skopeo login --authfile \"$HOME/.docker/config.json\" ghcr.io --username \"$ACTOR\" --password-stdin\n";

    /// The messages of the findings of `text` as a workflow of the tree.
    fn said(text: &str) -> Vec<String> {
        logged_in(&[(".github/workflows/image.yml".to_owned(), text.to_owned())])
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    /// An attestation pushed to a registry needs a login to that registry, in
    /// Docker's own file, in an earlier step of its job; one kept with GitHub
    /// alone needs none, and a subject whose registry the stage cannot read
    /// is refused.
    ///
    /// Scenario: the case's job, which logs in to `ghcr.io` with `--authfile
    /// "$HOME/.docker/config.json"` and attests the image it names; the same
    /// with the option written `--authfile=`, and with the subject written
    /// out as `ghcr.io/a/b`; with no login and `push-to-registry` false, or
    /// taken out; then, each apart: the login in skopeo's own file (no
    /// `--authfile`, as the first run on `main` had it); in another file; to
    /// `docker.io`; moved after the attestation; moved to another job; the
    /// subject written out on `quay.io`; the login to `other.io`, with
    /// `push-to-registry` quoted `'true'`, and with the action
    /// `actions/attest-build-provenance`; and the output written from a
    /// command whose value the stage cannot read.
    ///
    /// Expected behavior:
    /// - the job and its four variants give no finding;
    /// - each change gives exactly one finding, whose message holds the
    ///   words beside it in the table: the registry with no login, or that
    ///   the stage cannot read the registry.
    #[test]
    fn an_attestation_pushed_to_a_registry_follows_a_login_to_it_in_docker_s_file() {
        assert_eq!(said(JOB), Vec::<String>::new());
        let unlogged = JOB.replace(LOGIN, "");
        let clean = [
            JOB.replace("--authfile \"$HOME", "--authfile=\"$HOME"),
            JOB.replace("${{ steps.push.outputs.name }}", "ghcr.io/a/b"),
            unlogged.replace("push-to-registry: true", "push-to-registry: false"),
            unlogged.replace("          push-to-registry: true\n", ""),
        ];
        for text in &clean {
            assert_eq!(said(text), Vec::<String>::new(), "{text}");
        }
        let missing = "to `ghcr.io` with no login to `ghcr.io` before it";
        let moved_after = format!("{unlogged}      - run: |\n{LOGIN}");
        let other_job = format!("{unlogged}  login:\n    steps:\n      - run: |\n{LOGIN}");
        let cases = [
            (
                JOB.replace("--authfile \"$HOME/.docker/config.json\" ", ""),
                missing,
            ),
            (
                JOB.replace("$HOME/.docker/config.json", "$HOME/auth.json"),
                missing,
            ),
            (
                JOB.replace("config.json\" ghcr.io", "config.json\" docker.io"),
                missing,
            ),
            (moved_after, missing),
            (other_job, missing),
            (
                JOB.replace("${{ steps.push.outputs.name }}", "quay.io/a/b"),
                "to `quay.io` with no login to `quay.io` before it",
            ),
            (
                JOB.replace("push-to-registry: true", "push-to-registry: 'true'")
                    .replace(" ghcr.io --username", " other.io --username"),
                "to `ghcr.io` with no login",
            ),
            (
                JOB.replace("actions/attest@abc", "actions/attest-build-provenance@abc")
                    .replace(" ghcr.io --username", " other.io --username"),
                "to `ghcr.io` with no login",
            ),
            (
                JOB.replace("echo \"name=$name\"", "echo \"name=$(cat name.txt)\""),
                "to a registry that the stage cannot read from its `subject-name`",
            ),
        ];
        for (text, words) in cases {
            let found = said(&text);
            assert_eq!(found.len(), 1, "{words}: {found:?}");
            assert!(found[0].contains(words), "{words}: {found:?}");
        }
    }
}
