// SPDX-License-Identifier: Apache-2.0
//! What the throwaway servers that the stage starts for some crates' tests share: whether the
//! tests chosen need one, the container's name and its pinned image, the address Docker publishes
//! it on, its removal, and Docker's failures in words.
//!
//! Each server is a module of its own ([`super::postgres`], [`super::objects`]), which says how its
//! container is started and asked whether it answers, and gives the tests its address in a
//! variable of its own. A caller that sets that variable gives its own server, and nothing is
//! started. With no Docker the stage fails, in words that say what to install or what to set: no
//! test is passed over.

use crate::affected::Scope;
use crate::context::Context;
use crate::doctor::entry;
use crate::finding::{Outcome, ToolFailure};
use crate::stage::tool::Tool;
use crate::system::{Invocation, Output, System};

/// The table of the tool's manifest that pins the images of containers a stage starts.
pub const IMAGES: &str = "[package.metadata.images]";

/// How many times the stage asks a server whether it answers before it gives up: each asking is
/// a program run, which takes about a tenth of a second.
pub const ATTEMPTS: u32 = 600;

/// How many times an image's pull is tried before the stage fails on it: a registry drops a pull
/// now and then, and a run should not fail on one.
pub const PULLS: u32 = 3;

/// The wait between two tries of a pull, in seconds, which `sleep` waits out: a program run, as
/// every other the stage makes, so that a test's machine answers it at once.
pub const PAUSE: &str = "5";

/// The most of what Docker printed that a failure quotes, in characters.
pub const QUOTED: usize = 4000;

/// Where the project keeps its copies of the images CI pulls, which `.github/ci-images.txt` lists:
/// a failed pull of one names that list, whose header says how a machine with no network finds an
/// image it holds under its upstream's name.
pub const COPIES: &str = "ghcr.io/multistable/munus-ci/";

/// What Docker says where no try of a pull can succeed: the registry holds no such image or
/// digest, or no daemon answers. Every other failure is tried again.
const HOPELESS: &[&str] = &["manifest unknown", "Cannot connect to the Docker daemon"];

/// Holds what one throwaway server is: whose tests need it, how they are given it, its image.
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    /// The word of its container's name.
    pub word: &'static str,
    /// What the stage's words call the server.
    pub server: &'static str,
    /// The crates whose tests need it: its adapter's, and any other that runs the program on it.
    pub needs: &'static [&'static str],
    /// The variable that gives those tests its address, which a caller may set instead.
    pub variable: &'static str,
    /// The image's key in [`IMAGES`]: its value is a tag and its digest.
    pub pin: &'static str,
    /// The image's repository, with the registry it is pulled from, before its tag.
    pub repository: &'static str,
}

/// Starts a container of a server's pinned image where the tests chosen need one and the caller
/// gave none: `run` gives the command that starts it from its name and its image, and `ready`
/// the tests' address once it answers.
///
/// # Errors
///
/// The stage's outcome, a tool's failure, when Docker is missing or does not start the container,
/// the image is not pinned, or the server is never ready; a container started is removed first.
pub fn started(
    (context, system, scope): (&Context, &dyn System, &Scope),
    (kind, tool): (&Kind, &Tool),
    run: &dyn Fn(&str, &str) -> Invocation,
    ready: &dyn Fn(&str) -> Result<String, Outcome>,
) -> Result<Server, Outcome> {
    let chosen: Vec<&str> = (kind.needs.iter())
        .copied()
        .filter(|name| needed(context, scope, name))
        .collect();
    if chosen.is_empty() {
        return Ok(Server::Unneeded);
    }
    if system.var(kind.variable).is_some() {
        return Ok(Server::Given);
    }
    let Some(image) = image(context, system, kind) else {
        return Err(failed(
            tool,
            &format!(
                "`{IMAGES}` of `{}` holds no `{}`.",
                context.manifest(),
                kind.pin
            ),
        ));
    };
    let name = named(context, kind.word);
    pulled(context, system, tool, &image)?;
    let started = run(&name, &image);
    said(tool, &started, &tool.launch(system, &started)?)?;
    let server = |url: String| Server::Started {
        name: name.clone(),
        variable: kind.variable,
        url,
        note: format!(
            "The tests of `{}` ran on a throwaway {} of `{image}`, which the stage started and \
             then removed.",
            chosen.join("` and `"),
            kind.server
        ),
    };
    match ready(&name) {
        Ok(url) => Ok(server(url)),
        Err(mut outcome) => {
            outcome.absorb(stopped(context, system, &server(String::new())));
            Err(outcome)
        }
    }
}

/// Pulls `image` where Docker does not hold it, as a step of its own: up to [`PULLS`] tries,
/// [`PAUSE`] seconds apart, but one where Docker's words say no try can succeed. An image Docker holds is
/// not pulled: pinned by its digest, it cannot have changed.
///
/// # Errors
///
/// The stage's outcome, a tool's failure, when Docker cannot be run or no try pulls the image,
/// with what Docker printed at the last; for a copy of [`COPIES`], with where its list says how a
/// machine with no network finds it.
pub fn pulled(
    context: &Context,
    system: &dyn System,
    tool: &Tool,
    image: &str,
) -> Result<(), Outcome> {
    let held = ["image", "inspect", "--format", "{{.Id}}", image];
    if tool
        .launch(system, &Invocation::new("docker", &held, &context.root))?
        .succeeded()
    {
        return Ok(());
    }
    let pull = Invocation::new("docker", &["pull", "--quiet", image], &context.root);
    let mut tries = 0;
    loop {
        tries += 1;
        let output = tool.launch(system, &pull)?;
        if output.succeeded() {
            return Ok(());
        }
        let hopeless = HOPELESS.iter().any(|words| output.stderr.contains(words));
        if hopeless || tries >= PULLS {
            let why = if hopeless {
                ", which no other try mends"
            } else {
                ""
            };
            let copy = if image.starts_with(COPIES) {
                " The image is a copy that `.github/ci-images.txt` lists: on a machine with no \
                 network that holds it under its upstream's name, the `docker tag` line of that \
                 file's header gives it this name."
            } else {
                ""
            };
            return Err(failed(
                tool,
                &format!(
                    "`{}` failed in {tries} of {PULLS} tries{why}.{copy} It printed: {}",
                    pull.shown(),
                    whole(&output)
                ),
            ));
        }
        let pause = Invocation::new("sleep", &[PAUSE], &context.root);
        let _ = system.run(&pause);
    }
}

/// Returns what a program of Docker printed on failing: its standard error whole, or its standard
/// output where that is empty, cut at [`QUOTED`] characters.
#[must_use]
pub fn whole(output: &Output) -> String {
    let text = Some(output.stderr.trim())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| output.stdout.trim());
    let mut quoted: String = text.chars().take(QUOTED).collect();
    if quoted.len() < text.len() {
        quoted.push('…');
    }
    quoted
}

/// Holds that `asked`, run again and again, succeeds within [`ATTEMPTS`] runs.
///
/// # Errors
///
/// The stage's outcome, a tool's failure, when Docker cannot be run or `asked` never succeeds.
pub fn answered(
    system: &dyn System,
    (kind, tool): (&Kind, &Tool),
    name: &str,
    asked: &Invocation,
) -> Result<(), Outcome> {
    for _ in 0..ATTEMPTS {
        if tool.launch(system, asked)?.succeeded() {
            return Ok(());
        }
    }
    Err(failed(
        tool,
        &format!(
            "The {} of `{name}` did not answer `{}` in {ATTEMPTS} askings.",
            kind.server,
            asked.shown()
        ),
    ))
}

/// Names the server some tests take: none needed, the caller's, or a container started here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Server {
    /// The tests the stage runs hold none that need it.
    Unneeded,
    /// The caller set the server's variable.
    Given,
    /// A container the stage started.
    Started {
        /// The container's name.
        name: String,
        /// The variable that gives the tests its address.
        variable: &'static str,
        /// The address the tests take, which nothing prints: it may hold the server's keys.
        url: String,
        /// What the stage's note says of it.
        note: String,
    },
}

impl Server {
    /// Returns `invocation`, given the address of a container the stage started.
    #[must_use]
    pub fn given(&self, invocation: Invocation) -> Invocation {
        match self {
            Self::Started { variable, url, .. } => invocation.with_env(variable, url),
            Self::Unneeded | Self::Given => invocation,
        }
    }

    /// Returns what the stage's note says of the server: the container it started, or nothing.
    #[must_use]
    pub fn said(&self) -> Option<String> {
        match self {
            Self::Started { note, .. } => Some(note.clone()),
            Self::Unneeded | Self::Given => None,
        }
    }
}

/// Says whether the tests chosen hold those of the crate named.
#[must_use]
pub fn needed(context: &Context, scope: &Scope, name: &str) -> bool {
    match scope {
        Scope::Nothing => false,
        Scope::Workspace => context.packages.iter().any(|package| package.name == name),
        Scope::Crates(crates) => crates.iter().any(|affected| affected.package == name),
    }
}

/// Returns a container's name: the tool's word, the server's and the FNV-1a hash of the build
/// folder, so that the runs of two checkouts on one machine each start their own, and one
/// checkout's runs one.
#[must_use]
pub fn named(context: &Context, word: &str) -> String {
    let folder = context.target.to_string_lossy();
    let hash = folder
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    format!("munus-verify-{word}-{hash:016x}")
}

/// Returns the image of `kind`'s container: its repository, at the tag and digest that [`IMAGES`]
/// of the tool's manifest pins under its key; none where it pins none.
#[must_use]
pub fn image(context: &Context, system: &dyn System, kind: &Kind) -> Option<String> {
    let text = system.read(&context.root.join(context.manifest())).ok()?;
    let (_, value) = entry(&text, IMAGES, kind.pin)?;
    let value = value.trim().trim_matches('"');
    (!value.is_empty()).then(|| format!("{}:{value}", kind.repository))
}

/// Returns the address on `127.0.0.1` that Docker publishes a container's `port` on.
///
/// # Errors
///
/// The stage's outcome, a tool's failure, when Docker does not answer or gives no such address.
pub fn published(
    context: &Context,
    system: &dyn System,
    tool: &Tool,
    (name, port): (&str, &str),
) -> Result<String, Outcome> {
    let asked = Invocation::new("docker", &["port", name, port], &context.root);
    let published = said(tool, &asked, &tool.launch(system, &asked)?)?;
    published
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("127.0.0.1:"))
        .map(str::to_owned)
        .ok_or_else(|| {
            failed(
                tool,
                &format!(
                    "`{}` gave no address on `127.0.0.1`: it printed `{}`.",
                    asked.shown(),
                    published.trim()
                ),
            )
        })
}

/// Removes a container the stage started; nothing for any other server.
#[must_use]
pub fn stopped(context: &Context, system: &dyn System, server: &Server) -> Outcome {
    let Server::Started { name, .. } = server else {
        return Outcome::default();
    };
    let tool = Tool::new(
        "docker",
        &format!("Remove the container with `docker rm --force {name}`."),
    );
    let removal = Invocation::new("docker", &["rm", "--force", name], &context.root);
    match tool.launch(system, &removal) {
        Ok(output) => {
            said(&tool, &removal, &output).map_or_else(|failed| failed, |_| Outcome::default())
        }
        Err(failed) => failed,
    }
}

/// Returns what a program of Docker printed where it succeeded, or the stage's failure.
///
/// # Errors
///
/// The stage's outcome, a tool's failure, with the program's last words.
pub fn said(tool: &Tool, invocation: &Invocation, output: &Output) -> Result<String, Outcome> {
    if output.succeeded() {
        return Ok(output.stdout.clone());
    }
    Err(failed(
        tool,
        &format!(
            "`{}` did not succeed. It printed: {}",
            invocation.shown(),
            whole(output)
        ),
    ))
}

/// Returns the stage's failure for Docker, with what to do.
#[must_use]
pub fn failed(tool: &Tool, message: &str) -> Outcome {
    Outcome::failed(ToolFailure::new(&tool.name, message, &tool.install))
}
