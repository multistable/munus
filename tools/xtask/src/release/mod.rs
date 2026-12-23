// SPDX-License-Identifier: Apache-2.0
//! The stage `release`: every artefact of a release takes the workspace's one
//! version, the scope on npm and the project on `PyPI` are stated once, in
//! `packaging/release.toml`, and nothing publishes but behind the gate.
//!
//! [`stated`] reads the two homes, and finds a line of the workflow or of
//! `packaging/` that spells the scope or the version. [`places`] holds every
//! place a version bump writes. [`checks`] judges what the producer,
//! `packaging/package.py`, names and writes, which needs no binary: the name
//! of every file a release holds, every npm package's manifest and the
//! wheels' `METADATA`. [`shape`] holds the publishing jobs' shape in the
//! workflow and asks the gate, `packaging/gate.py`, about an environment that
//! is a gate and one that is not. [`rerun`] hands `packaging/published.py`
//! a fake registry's three answers on each registry. [`publishing`] holds
//! the checks before each upload, [`guarded`] the signed approval's step, npm's order, `PyPI`'s attestations and the
//! release on GitHub last; [`cases`] runs the producer's and the chooser's
//! own cases. The scripts run through `uv` and Node, so the stage is of the
//! tests' kind.

pub mod cases;
pub mod checks;
pub mod guarded;
pub mod held;
pub mod image;
pub mod licence;
pub mod page;
pub mod parsed;
pub mod places;
pub mod publishing;
pub mod rerun;
pub mod shape;
pub mod signers;
pub mod stated;
pub mod workflows;

use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::stage::tool::Tool;
use crate::stage::{Decision, Kind, Stage};
use crate::system::{Invocation, Output, System};

/// The id of every finding of the stage.
pub const LINT: Staged = Staged::Release;

/// The one home of the scope, the project and the platforms, from the root.
pub const HOME: &str = "packaging/release.toml";

/// The producer of every artefact but the crates, from the root.
pub const PRODUCER: &str = "packaging/package.py";

/// The workflow that builds and publishes a release, from the root.
pub const WORKFLOW: &str = ".github/workflows/release.yml";

/// The folder of the release's own files, from the root.
const PACKAGING: &str = "packaging/";

/// The Python client's project, from the root: the one home of the name,
/// the version and the dependencies the producer holds to the release.
const CLIENT_PROJECT: &str = "sdk/python/pyproject.toml";

/// The TypeScript client's manifest, from the root: the one home of the
/// fields the producer writes its npm package from and holds to the release.
const CLIENT_MANIFEST: &str = "sdk/typescript/package.json";

/// Every artefact of a release takes the workspace's one version, the scope
/// and the project are stated once, and nothing publishes but behind the
/// gate.
#[derive(Clone, Copy, Debug)]
pub struct Release;

impl Stage for Release {
    fn name(&self) -> &'static str {
        LINT.id()
    }

    fn kind(&self) -> Kind {
        Kind::Test
    }

    fn decide(&self, context: &Context) -> Decision {
        let manifests = context
            .packages
            .iter()
            .filter(|member| member.published.is_some())
            .any(|member| context.change.touches(&member.manifest));
        if manifests
            || context.change.touches(PACKAGING)
            || context.change.touches(CLIENT_PROJECT)
            || context.change.touches(CLIENT_MANIFEST)
            || context.change.touches(WORKFLOW)
            || context.change.touches("Cargo.toml")
            || context.change.touches(".github/")
            || context.change.touches(page::PAGE)
            || guarded::configured::WOKEN
                .iter()
                .any(|path| context.change.touches(path))
        {
            Decision::Run
        } else {
            Decision::Skip(context.change.untouched(
                "nothing of a release: not `packaging/`, the clients' `sdk/python/pyproject.toml` and `sdk/typescript/package.json`, a file under `.github/`, its page, the root `Cargo.toml`, a published crate's manifest, or a file that configures a credentialed job (`WOKEN` of `guarded/configured.rs`)",
            ))
        }
    }

    fn detail(&self, context: &Context) -> Option<String> {
        signers::note(context)
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let stated = match stated::Stated::read(context, system) {
            Ok(stated) => stated,
            Err(outcome) => return outcome,
        };
        let held = places::held(context, system, &stated);
        let mut findings = held.findings;
        findings.extend(stated::elsewhere(context, system, &stated));
        let workflow = system
            .read(&context.root.join(WORKFLOW))
            .unwrap_or_default();
        findings.extend(shape::shape(&workflow));
        findings.extend(shape::triggers(&workflow));
        findings.extend(publishing::publishing(&workflow));
        findings.extend(publishing::npm::npm(&workflow));
        findings.extend(guarded::guarded(&workflow));
        findings.extend(guarded::stated::stated(&workflow));
        findings.extend(guarded::sums::sums(&workflow));
        findings.extend(guarded::reach::reach(&workflow, &guarded::stated::names()));
        findings.extend(guarded::reach::beside(&workflow));
        findings.extend(guarded::subjects::subjects(&workflow));
        findings.extend(guarded::configured::configured(context, system, &workflow));
        let files = workflows::read(context, system);
        findings.extend(workflows::publish_only_in_the_release(&files));
        findings.extend(guarded::main_image::held(&files));
        findings.extend(guarded::ci_images::held(&files));
        findings.extend(guarded::minted::minted(&files));
        findings.extend(guarded::login::logged_in(&files));
        findings.extend(image::image(&workflow));
        let page = system
            .read(&context.root.join(page::PAGE))
            .unwrap_or_default();
        if !page.is_empty() {
            findings.extend(page::page_order(&page));
        }
        let home = system.read(&context.root.join(HOME)).unwrap_or_default();
        findings.extend(licence::exceptions(&home));
        findings.extend(cases::sizes(&cases::scripts(context, system)));
        let recorded = held::held(context, system);
        if !recorded.failures.is_empty() {
            return with(recorded, findings);
        }
        findings.extend(recorded.findings);
        let signed = signers::held(context, system);
        if !signed.failures.is_empty() {
            return with(signed, findings);
        }
        findings.extend(signed.findings);
        if stated::python_spelling(&stated.version).is_none() {
            // The producer refuses such a version, and its finding is above.
            return Outcome::found(findings);
        }
        let listing = match produce(context, system, &["files"]) {
            Ok(stdout) => stdout,
            Err(failed) => return with(failed, findings),
        };
        findings.extend(checks::names(&listing, &stated, held.internal.as_deref()));
        match produce(context, system, &["manifests"]) {
            Ok(stdout) => findings.extend(checks::manifests(&stdout, &stated)),
            Err(failed) => return with(failed, findings),
        }
        match shape::ask_gate(context, system) {
            Ok((closed, open)) => findings.extend(shape::gate_answers(
                (closed.0, &closed.1),
                (open.0, &open.1),
            )),
            Err(failed) => return with(failed, findings),
        }
        match rerun::ask(context, system) {
            Ok((passed, printed)) => findings.extend(rerun::answers((passed, &printed))),
            Err(failed) => return with(failed, findings),
        }
        match cases::ask(context, system) {
            Ok(answers) => {
                for (file, count, passed, printed) in &answers {
                    findings.extend(cases::answers((file, *count, *passed, printed)));
                }
            }
            Err(failed) => return with(failed, findings),
        }
        Outcome::found(findings)
    }
}

/// Runs a script of `packaging/` with `args`, through `uv`, at the root.
///
/// # Errors
///
/// Returns the outcome of `uv`'s failure when it cannot start.
pub fn script(
    context: &Context,
    system: &dyn System,
    path: &str,
    args: &[&str],
) -> Result<(Invocation, Output), Outcome> {
    let uv = context.pin("uv").unwrap_or("its pinned version");
    let tool = Tool::new("uv", &format!("Install `uv` {uv}, and put it on `PATH`."));
    let mut line = vec!["run", "--no-project", path];
    line.extend_from_slice(args);
    let invocation = Invocation::new("uv", &line, &context.root);
    let output = tool.launch(system, &invocation)?;
    Ok((invocation, output))
}

/// Runs the producer with `args`; returns what it printed, or the outcome of
/// its failure.
fn produce(context: &Context, system: &dyn System, args: &[&str]) -> Result<String, Outcome> {
    let (invocation, output) = script(context, system, PRODUCER, args)?;
    if output.succeeded() {
        Ok(output.stdout)
    } else {
        Err(Tool::new("uv", "").judge(&invocation, &output, Vec::new()))
    }
}

/// The failure of a file the stage cannot write under the target directory.
#[must_use]
pub fn unwritten(why: &str) -> Outcome {
    Outcome::failed(ToolFailure::new(
        "xtask",
        &format!("The stage `release` cannot write under the target directory: {why}"),
        "Make the target directory writable, and run `cargo xtask verify` again.",
    ))
}

/// The outcome of a failed script, with the findings made before it.
fn with(mut failed: Outcome, findings: Vec<Finding>) -> Outcome {
    failed.findings.extend(findings);
    failed
}
