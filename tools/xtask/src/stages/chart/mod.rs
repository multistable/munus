// SPDX-License-Identifier: Apache-2.0
//! The chart, `charts/munus`, as a stage: each of its test values rendered
//! and judged, and the settings it renders read by the server's own check.
//!
//! For each `ci/<name>-values.yaml`, `helm lint --strict` and `helm template`,
//! the manifests held by [`rendered`] to what the server's pod needs, and
//! `munus config check` on the `munus.toml` they give the server, so that the
//! values cannot drift from the settings. Each `ci/revisions/<name>.yaml`,
//! layered over each of those values, is rendered again and held by
//! [`revised`] as an upgrade from the first rendering to the second. Each of
//! those values is rendered again released under the longest names Helm
//! admits, and [`named`] holds every name and label within what Kubernetes
//! admits. Each `ci/refused/<name>.yaml`, layered over [`BASE`], must be
//! refused by the chart's schema. The program
//! is the workspace's, run by `cargo run -p munus`; the files that the pod
//! mounts, the doors' token that the kubelet projects and a store's password
//! from a Secret, which the check reads, are given it as files of the stage's
//! own, and [`rendered`] holds that the settings name the mounted ones.
//!
//! It runs when the change touches `charts/` or the server's settings. helm
//! is pinned in this crate's manifest, which `doctor` checks.

pub mod named;
pub mod rendered;
pub mod revised;
pub mod secured;

use std::path::{Path, PathBuf};

use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure, relative};
use crate::stage::tool::{CARGO_INSTALL, Tool, at_file, cargo};
use crate::stage::{Decision, Kind, Stage};
use crate::system::{Invocation, Output, System};

/// The chart's folder, from the root.
pub const FOLDER: &str = "charts/munus";

/// The folder of the values each rendering takes, from the root.
pub const VALUES: &str = "charts/munus/ci";

/// The folder of the revisions, each one value apart, layered over each file
/// of values, from the root.
pub const REVISIONS: &str = "charts/munus/ci/revisions";

/// The folder of the values the schema must refuse, from the root.
pub const REFUSED: &str = "charts/munus/ci/refused";

/// The values a refused file is layered over, so that it holds its one fault.
pub const BASE: &str = "charts/munus/ci/directory-values.yaml";

/// The server's settings and their check, from the root.
pub const SETTINGS: &str = "crates/cli/cli/src/serve/";

/// The release the chart is rendered as, but where [`named::RELEASES`] are.
pub const RELEASE: &str = "munus";

/// What helm says of values that its chart's schema refuses.
pub const SCHEMA: &str = "values don't meet the specifications of the schema";

/// The chart, rendered and judged.
#[derive(Clone, Copy, Debug)]
pub struct Chart;

impl Stage for Chart {
    fn name(&self) -> &'static str {
        "chart"
    }

    fn kind(&self) -> Kind {
        Kind::Test
    }

    fn decide(&self, context: &Context) -> Decision {
        if context.change.touches("charts/") || context.change.touches(SETTINGS) {
            Decision::Run
        } else {
            Decision::Skip(context.change.untouched(
                "nothing under `charts/` or the server's settings, `crates/cli/cli/src/serve/`",
            ))
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let pin = context.pin("helm").unwrap_or("its pinned version");
        let helm = Tool::new(
            "helm",
            &format!(
                "Install helm {pin} and put it on `PATH`; `cargo xtask doctor` shows the version."
            ),
        );
        let admitted = listed(system, &context.root.join(VALUES), "-values.yaml");
        if admitted.is_empty() {
            return Outcome::found(vec![at_file(
                Staged::Chart,
                VALUES,
                "The chart has no values to render: no file `ci/<name>-values.yaml`",
                "Add the values of each kind of store under `charts/munus/ci/`, as `directory-values.yaml`.",
            )]);
        }
        let checker = Checker::new(context, system);
        let revisions = listed(system, &context.root.join(REVISIONS), ".yaml");
        let mut moved = vec![false; revisions.len()];
        let mut based = false;
        let mut findings = Vec::new();
        for values in &admitted {
            let before = match admit(context, system, &helm, &checker, values) {
                Ok((found, Some(before))) => {
                    findings.extend(found);
                    before
                }
                Ok((found, None)) => {
                    findings.extend(found);
                    continue;
                }
                Err(failed) => return failed,
            };
            based = true;
            for release in named::RELEASES {
                match rename(context, system, &helm, values, release) {
                    Ok(found) => findings.extend(found),
                    Err(failed) => return failed,
                }
            }
            for (revision, changed) in revisions.iter().zip(moved.iter_mut()) {
                match revise(context, system, &helm, (values, &before), revision) {
                    Ok((found, differs)) => {
                        findings.extend(found);
                        *changed |= differs;
                    }
                    Err(failed) => return failed,
                }
            }
        }
        for (revision, changed) in revisions.iter().zip(moved) {
            if based && !changed {
                findings.push(at_file(
                    Staged::Chart,
                    &relative(&revision.to_string_lossy(), &context.root),
                    "The revision changes nothing the chart renders over any file of test values, so it holds nothing",
                    "Change one value that a pod reads, which `values.schema.json` admits, as the file's head says.",
                ));
            }
        }
        for values in listed(system, &context.root.join(REFUSED), ".yaml") {
            let shown = relative(&values.to_string_lossy(), &context.root);
            let base = context.root.join(BASE);
            let args = template(context, RELEASE, &[&base, &values]);
            let output = match helm.launch(
                system,
                &Invocation::new("helm", &as_str(&args), &context.root),
            ) {
                Ok(output) => output,
                Err(failed) => return failed,
            };
            findings.extend(refused(&shown, &output));
        }
        Outcome::found(findings)
    }

    fn detail(&self, _context: &Context) -> Option<String> {
        Some("It installs nothing: how the kubelet leaves a real volume's modes is read on a cluster, as `docs/chart.md` says.".to_owned())
    }
}

/// Runs the server's own check of settings, `munus config check`, through
/// `cargo run -p munus`.
struct Checker<'a> {
    /// The workspace, whose cargo runs the program.
    context: &'a Context,
    /// The stage's folder, where each rendered `munus.toml` is written.
    scratch: PathBuf,
    /// The system that runs it.
    system: &'a dyn System,
}

impl<'a> Checker<'a> {
    /// The checker of this workspace's program.
    fn new(context: &'a Context, system: &'a dyn System) -> Self {
        Self {
            context,
            scratch: context.scratch("chart"),
            system,
        }
    }

    /// The finding, at `shown`, when the program refuses `settings`, the
    /// text the chart rendered from those values.
    fn check(&self, shown: &str, name: &str, settings: &str) -> Result<Vec<Finding>, Outcome> {
        let file = self.scratch.join(format!("{name}.toml"));
        // The pod mounts the doors' token that the kubelet projects and the
        // database's password from a Secret; the check reads that each file
        // the settings name holds one, so the stage gives it files of its own,
        // each holding its own path.
        let token = self.scratch.join("token-file");
        let password = self.scratch.join("password-file");
        let written = self
            .system
            .write(&file, settings)
            .and_then(|()| self.system.write(&token, &token.to_string_lossy()))
            .and_then(|()| self.system.write(&password, &password.to_string_lossy()));
        if let Err(why) = written {
            return Err(Outcome::failed(ToolFailure::new(
                "xtask",
                &format!(
                    "The settings cannot be written to `{}`: {why}",
                    file.display()
                ),
                "Make the build folder writable, and run `cargo xtask verify` again.",
            )));
        }
        let file_text = file.to_string_lossy();
        // `--locked` before `--`, where `cargo` adds none.
        let mut invocation = cargo(
            self.context,
            &[
                "run", "--quiet", "-p", "munus", "--locked", "--", "config", "check", "--config",
                &file_text,
            ],
        );
        // Each file is given where the settings name its key, and only there:
        // a store in a directory reads no password, and refuses one.
        for (table, key, name, path) in [
            ("doors", "token", "MUNUS_DOORS_TOKEN", &token),
            (
                "store",
                "password_file",
                "MUNUS_STORE_PASSWORD_FILE",
                &password,
            ),
        ] {
            if rendered::names(settings, table, key) {
                invocation = invocation.with_env(name, &path.to_string_lossy());
            }
        }
        let program = Tool::new("munus", CARGO_INSTALL);
        let output = program.launch(self.system, &invocation)?;
        let answer: serde_json::Value = serde_json::from_str(&output.stdout).unwrap_or_default();
        match answer.get("ok").and_then(serde_json::Value::as_bool) {
            Some(true) => Ok(Vec::new()),
            Some(false) => {
                let said = |pointer: &str| {
                    answer
                        .pointer(pointer)
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("none")
                };
                Ok(vec![at_file(
                    Staged::Chart,
                    shown,
                    &format!(
                        "`munus config check` refuses the settings the chart renders from these values, `{}`: {}",
                        said("/error/details/setting"),
                        said("/error/details/change")
                    ),
                    "Render the setting as the server reads it (`docs/settings.md`), and refuse in `values.schema.json` each value that the server refuses.",
                )])
            }
            None => Err(program.judge(&invocation, &output, Vec::new())),
        }
    }
}

/// The findings of one file of admitted values: helm's lint, the rendering
/// held to the pod's needs, and the server's check of its settings; with what
/// it rendered, where it rendered.
fn admit(
    context: &Context,
    system: &dyn System,
    helm: &Tool,
    checker: &Checker,
    values: &Path,
) -> Result<(Vec<Finding>, Option<Vec<rendered::Manifest>>), Outcome> {
    let shown = relative(&values.to_string_lossy(), &context.root);
    let chart = context.root.join(FOLDER);
    let chart_text = chart.to_string_lossy();
    let values_text = values.to_string_lossy();
    let lint = Invocation::new(
        "helm",
        &["lint", "--strict", &chart_text, "-f", &values_text],
        &context.root,
    );
    let output = helm.launch(system, &lint)?;
    let mut findings = linted(&output);
    if !output.succeeded() && findings.is_empty() {
        return Err(helm.judge(&lint, &output, findings));
    }
    let args = template(context, RELEASE, &[values]);
    let output = helm.launch(
        system,
        &Invocation::new("helm", &as_str(&args), &context.root),
    )?;
    if !output.succeeded() {
        findings.push(at_file(
            Staged::Chart,
            &shown,
            &format!("The chart does not render these values: {}", output.last_words()),
            "Give the values that `values.schema.json` admits, or mend the template that helm names.",
        ));
        return Ok((findings, None));
    }
    let manifests = match rendered::manifests(&output.stdout, FOLDER) {
        Ok(manifests) => manifests,
        Err(why) => {
            findings.push(at_file(
                Staged::Chart,
                &shown,
                &format!("What the chart renders from these values is not YAML: {why}"),
                "Mend the template that renders it.",
            ));
            return Ok((findings, None));
        }
    };
    findings.extend(rendered::judged(&manifests));
    findings.extend(named::named(&manifests, RELEASE));
    let wanted = system.read(values).ok().and_then(|text| priority(&text));
    findings.extend(rendered::placed(&manifests, wanted.as_deref()));
    if let Some((_, settings)) = rendered::settings(&manifests) {
        let name = values
            .file_stem()
            .map_or_default(|stem| stem.to_string_lossy().into_owned());
        findings.extend(checker.check(&shown, &name, settings)?);
    }
    Ok((findings, Some(manifests)))
}

/// The findings of the chart rendered with `revision` layered over the
/// values that rendered `before`, as an upgrade from the one to the other;
/// with whether the two renderings differ at all.
fn revise(
    context: &Context,
    system: &dyn System,
    helm: &Tool,
    (values, before): (&Path, &[rendered::Manifest]),
    revision: &Path,
) -> Result<(Vec<Finding>, bool), Outcome> {
    let shown = relative(&revision.to_string_lossy(), &context.root);
    let args = template(context, RELEASE, &[values, revision]);
    let output = helm.launch(
        system,
        &Invocation::new("helm", &as_str(&args), &context.root),
    )?;
    let after = if output.succeeded() {
        rendered::manifests(&output.stdout, FOLDER)
            .map_err(|why| format!("what it renders is not YAML: {why}"))
    } else {
        Err(output.last_words())
    };
    match after {
        Ok(after) => {
            let differs = before != after.as_slice();
            Ok((revised::revised(before, &after, &shown), differs))
        }
        Err(why) => Ok((
            vec![at_file(
                Staged::Chart,
                &shown,
                &format!(
                    "The chart does not render `{}` with this revision layered over it: {why}",
                    relative(&values.to_string_lossy(), &context.root)
                ),
                "Give the revision one value that `values.schema.json` admits over every file of test values.",
            )],
            true,
        )),
    }
}

/// The findings of the chart rendered over `values` as `release`, a name Helm
/// admits: each name and label past what Kubernetes admits, or the chart's
/// refusal to render.
fn rename(
    context: &Context,
    system: &dyn System,
    helm: &Tool,
    values: &Path,
    release: &str,
) -> Result<Vec<Finding>, Outcome> {
    let shown = relative(&values.to_string_lossy(), &context.root);
    let args = template(context, release, &[values]);
    let output = helm.launch(
        system,
        &Invocation::new("helm", &as_str(&args), &context.root),
    )?;
    let manifests = if output.succeeded() {
        rendered::manifests(&output.stdout, FOLDER)
            .map_err(|why| format!("what it renders is not YAML: {why}"))
    } else {
        Err(output.last_words())
    };
    Ok(match manifests {
        Ok(manifests) => named::named(&manifests, release),
        Err(why) => vec![at_file(
            Staged::Chart,
            &shown,
            &format!(
                "The chart does not render these values released as `{release}`, a name Helm admits: {why}"
            ),
            "Render every name from the release's within what Kubernetes admits, for every release name of 53 characters.",
        )],
    })
}

/// The `PriorityClass` that the values' text names, none where it names none or
/// is not YAML, which helm's lint reports.
fn priority(text: &str) -> Option<String> {
    let values: serde_json::Value = serde_saphyr::from_str(text).ok()?;
    let class = values.get("priorityClassName")?.as_str()?;
    (!class.is_empty()).then(|| class.to_owned())
}

/// The finding, at the refused values `shown`, when the chart renders them,
/// or refuses them for another reason than its schema.
fn refused(shown: &str, output: &Output) -> Vec<Finding> {
    if output.succeeded() {
        return vec![at_file(
            Staged::Chart,
            shown,
            "The chart renders these values, which its schema must refuse",
            "Refuse the value in `values.schema.json`, as the comment at the file's head says why.",
        )];
    }
    if output.stderr.contains(SCHEMA) {
        return Vec::new();
    }
    vec![at_file(
        Staged::Chart,
        shown,
        &format!(
            "The chart refuses these values, but not by its schema: {}",
            output.last_words()
        ),
        "Layer the file over `ci/directory-values.yaml` with its one fault alone, which `values.schema.json` refuses.",
    )]
}

/// The findings of `helm lint`'s report: each line that it marks `[ERROR]` or
/// `[WARNING]`, at the file it names under the chart.
fn linted(output: &Output) -> Vec<Finding> {
    output
        .stdout
        .lines()
        .chain(output.stderr.lines())
        .filter_map(|line| line.strip_prefix("[ERROR] ").or_else(|| line.strip_prefix("[WARNING] ")))
        .map(|said| {
            let file = said
                .split_once(": ")
                .map(|(path, _)| path.trim_end_matches('/'))
                .filter(|path| !path.contains(' '))
                .map_or_else(|| FOLDER.to_owned(), |path| format!("{FOLDER}/{path}"));
            at_file(
                Staged::Chart,
                &file,
                &format!("`helm lint --strict` reports: {said}"),
                "Mend what helm names; `helm lint --strict charts/munus -f <values>` shows the whole report.",
            )
        })
        .collect()
}

/// `helm template` of the chart, released as `release`, over each of
/// `values`, in order.
fn template(context: &Context, release: &str, values: &[&Path]) -> Vec<String> {
    let mut args = vec![
        "template".to_owned(),
        release.to_owned(),
        context.root.join(FOLDER).to_string_lossy().into_owned(),
    ];
    for file in values {
        args.extend(["-f".to_owned(), file.to_string_lossy().into_owned()]);
    }
    args
}

/// The words of an invocation, borrowed.
fn as_str(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).collect()
}

/// The files of `folder` whose name ends with `suffix`, sorted.
fn listed(system: &dyn System, folder: &Path, suffix: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = system
        .list(folder)
        .into_iter()
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().ends_with(suffix))
        })
        .collect();
    files.sort();
    files
}
