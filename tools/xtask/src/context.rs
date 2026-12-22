// SPDX-License-Identifier: Apache-2.0
//! What every stage knows about the repository before it runs: where the root
//! and the build output are, the workspace's members, the models, and the pins.
//!
//! It is read once, from `cargo metadata --no-deps`, which resolves nothing and
//! so needs no network, and from the folders under `models/`.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::finding::{ToolFailure, relative};
use crate::system::{Invocation, RunError, System};

/// The folder that holds the executable models, one `uv` project each.
pub const MODELS: &str = "models";

/// The folder that holds the clients of munus in other languages than Rust, a Python one among
/// them, each a `uv` project its suite is run as a model's is.
pub const SDK: &str = "sdk";

/// The folder that holds the examples of munus with other programs, each a `uv` project whose
/// suite runs the program as a client's does, and follows the page under `docs/` that shows it.
pub const EXAMPLES: &str = "examples";

/// What the changed set names as the commit it is measured from in a
/// repository with no commit, as [`crate::changed::read`] writes it.
pub const NO_COMMIT: &str = "no commit";

/// Holds one path of the changed set.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Changed {
    /// The path, from the repository's root.
    pub path: String,
    /// Whether the change deletes it.
    pub deleted: bool,
}

/// Names what is known of the change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// The changed set cannot be read; the text says why, as a sentence.
    Unknown(String),
    /// The changed set against a base.
    Known {
        /// The base, as named.
        base: String,
        /// The commit the change is measured from, abbreviated.
        from: String,
        /// Every changed path, sorted.
        paths: Vec<Changed>,
    },
}

impl Change {
    /// Returns whether the changed set is known and empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Unknown(_) => false,
            Self::Known { paths, .. } => paths.is_empty(),
        }
    }

    /// Returns whether any changed path starts with `prefix`; true when the
    /// changed set is unknown.
    #[must_use]
    pub fn touches(&self, prefix: &str) -> bool {
        match self {
            Self::Unknown(_) => true,
            Self::Known { paths, .. } => {
                paths.iter().any(|changed| changed.path.starts_with(prefix))
            }
        }
    }

    /// Returns the sentence that says why a stage that `touches` nothing of
    /// its own did not run, given what it watches.
    #[must_use]
    pub fn untouched(&self, watched: &str) -> String {
        match self {
            Self::Known { base, paths, .. } if paths.is_empty() => {
                format!("Nothing changed against `{base}`.")
            }
            Self::Unknown(_) | Self::Known { .. } => format!("The change touches {watched}."),
        }
    }
}

/// Holds one file that a crate reads from outside its own folder.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Read {
    /// The file, or the folder whose every file it reads, from the root.
    pub path: String,
    /// The crate that reads it.
    pub package: String,
}

impl Read {
    /// Whether the read takes the file `path`: the file it names, or a file
    /// under the folder it names.
    #[must_use]
    pub fn covers(&self, path: &str) -> bool {
        path == self.path
            || path
                .strip_prefix(&self.path)
                .is_some_and(|rest| rest.starts_with('/'))
    }
}

/// Names what is known of the files the crates read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reads {
    /// These files, each with a crate that reads it.
    Known(Vec<Read>),
    /// The source could not be read; the text says why, as a sentence.
    Unknown(String),
}

/// Holds one member of the Rust workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    /// The crate's name.
    pub name: String,
    /// Its manifest, from the repository's root.
    pub manifest: String,
    /// When it may be published, what it does not state of [`STATED`];
    /// `None` when its manifest says `publish = false`.
    pub published: Option<Vec<&'static str>>,
    /// The members its tests link, `[dependencies]` and `[dev-dependencies]`,
    /// by name.
    pub tests_take: Vec<String>,
}

/// What a crate that may be published states, each a key of `[package]` that
/// `cargo metadata` prints under the same name: what a registry shows of it.
pub const STATED: [&str; 4] = ["description", "license", "repository", "readme"];

/// Holds the version of one tool, as pinned in this crate's manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pin {
    /// The tool's name, as `[package.metadata.pins]` spells it.
    pub tool: String,
    /// The version, exactly as the tool reports it.
    pub version: String,
}

/// Holds what every stage knows before it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Context {
    /// The repository's root, which is the workspace's root.
    pub root: PathBuf,
    /// Cargo's target directory, where every stage keeps what it builds.
    pub target: PathBuf,
    /// The cargo to run: the one that started this program, else `cargo`.
    pub cargo: String,
    /// The workspace's members.
    pub packages: Vec<Package>,
    /// Each model's folder, from the root, such as `models/reference`.
    pub models: Vec<String>,
    /// Each folder under `sdk/` that holds a `package.json`, a member in TypeScript, from the
    /// root, such as `sdk/typescript`.
    pub node_projects: Vec<String>,
    /// The pins of `[package.metadata.pins]`, sorted by tool.
    pub pins: Vec<Pin>,
    /// This crate's folder, from the root.
    pub home: String,
    /// The changed set, which `verify` reads after the rest; unknown under
    /// `--all`, so that every stage runs over the whole workspace.
    pub change: Change,
    /// Under `--all`, the change against the base, which the stages that
    /// judge a change against its base read ([`Context::against`]).
    pub measured: Option<Change>,
    /// The files that each crate's source reads from outside its folder,
    /// which `verify` reads beside the changed set; none until then.
    pub reads: Reads,
}

impl Context {
    /// Reads the context of the repository that the current directory is in.
    ///
    /// # Errors
    ///
    /// Returns a [`ToolFailure`] of `cargo` when `cargo metadata` cannot run
    /// or prints what this program cannot read.
    pub fn load(system: &dyn System) -> Result<Self, ToolFailure> {
        let cargo = system.var("CARGO").unwrap_or_else(|| "cargo".to_owned());
        // No `--locked`: with `--no-deps` cargo resolves nothing, so it would
        // assert nothing (`stage::tool::description`).
        let invocation = Invocation::new(
            &cargo,
            &["metadata", "--format-version", "1", "--no-deps"],
            Path::new("."),
        );
        let fix = "Run `cargo metadata --format-version 1 --no-deps` alone, and correct the manifest that it names.";
        let output = system.run(&invocation).map_err(|error| match error {
            RunError::NotFound => ToolFailure::new(
                "cargo",
                "The program `cargo` was not found on `PATH`.",
                "Install the Rust toolchain with `rustup`, and put `cargo` on `PATH`.",
            ),
            RunError::Refused(why) => {
                ToolFailure::new("cargo", &format!("`cargo` could not start: {why}"), fix)
            }
        })?;
        if !output.succeeded() {
            let message = format!("`cargo metadata` failed: {}", output.last_words());
            return Err(ToolFailure::new("cargo", &message, fix));
        }
        let mut context = Self::from_metadata(&output.stdout, &cargo).map_err(|why| {
            ToolFailure::new("cargo", &format!("`cargo metadata` printed {why}"), fix)
        })?;
        let root = &context.root;
        context.models = holding(system, root, &[MODELS, SDK, EXAMPLES], "pyproject.toml");
        context.node_projects = holding(system, root, &[SDK], "package.json");
        Ok(context)
    }

    /// Reads the context from the text that `cargo metadata` printed; it finds
    /// no model and no project of Node, since both are found on disk.
    ///
    /// # Errors
    ///
    /// Returns what is missing when the text is not the metadata of a
    /// workspace that holds this crate.
    pub fn from_metadata(text: &str, cargo: &str) -> Result<Self, String> {
        let metadata: Value =
            serde_json::from_str(text).map_err(|error| format!("no JSON: {error}"))?;
        let root = path_at(&metadata, "workspace_root")?;
        let target = path_at(&metadata, "target_directory")?;
        let members = metadata
            .get("packages")
            .and_then(Value::as_array)
            .ok_or("no `packages`")?;
        let mut packages = Vec::new();
        let mut pins = Vec::new();
        let mut home = None;
        for member in members {
            let name = text_at(member, "name")?;
            let manifest = relative(&text_at(member, "manifest_path")?, &root);
            if name == env!("CARGO_PKG_NAME") {
                pins = read_pins(member);
                home = Some(
                    manifest
                        .trim_end_matches("Cargo.toml")
                        .trim_end_matches('/')
                        .to_owned(),
                );
            }
            packages.push(Package {
                name,
                manifest,
                published: published(member),
                tests_take: tests_take(member),
            });
        }
        let names: Vec<String> = packages
            .iter()
            .map(|package| package.name.clone())
            .collect();
        for package in &mut packages {
            package.tests_take.retain(|name| names.contains(name));
        }
        let home = home.ok_or("no member named `xtask`")?;
        Ok(Self {
            root,
            target,
            cargo: cargo.to_owned(),
            packages,
            models: Vec::new(),
            node_projects: Vec::new(),
            pins,
            home,
            change: Change::Unknown("The changed set was not read.".to_owned()),
            measured: None,
            reads: Reads::Known(Vec::new()),
        })
    }

    /// Returns the change as the stages that judge it against its base read
    /// it: the one measured under `--all`, else the changed set.
    #[must_use]
    pub fn against(&self) -> &Change {
        self.measured.as_ref().unwrap_or(&self.change)
    }

    /// Returns the change to judge against its base, as its base, the commit
    /// it is measured from and its paths; `None` when the changed set is
    /// unknown or the repository holds no commit.
    #[must_use]
    pub fn judged(&self) -> Option<(&str, &str, &[Changed])> {
        match self.against() {
            Change::Known { base, from, paths } if from != NO_COMMIT => Some((base, from, paths)),
            Change::Known { .. } | Change::Unknown(_) => None,
        }
    }

    /// Returns the pinned version of `tool`, if it has one.
    #[must_use]
    pub fn pin(&self, tool: &str) -> Option<&str> {
        self.pins
            .iter()
            .find(|pin| pin.tool == tool)
            .map(|pin| pin.version.as_str())
    }

    /// Returns this crate's manifest, from the root: where the pins live.
    #[must_use]
    pub fn manifest(&self) -> String {
        format!("{}/Cargo.toml", self.home)
    }

    /// Returns a folder under the target directory that belongs to `verify`.
    #[must_use]
    pub fn scratch(&self, name: &str) -> PathBuf {
        self.target.join("xtask").join(name)
    }
}

/// Every folder under each of `tops` that holds a file named `manifest`, from the root.
fn holding(system: &dyn System, root: &Path, tops: &[&str], manifest: &str) -> Vec<String> {
    tops.iter()
        .flat_map(|top| system.list(&root.join(top)))
        .filter(|folder| {
            system
                .list(folder)
                .iter()
                .any(|entry| entry.file_name().is_some_and(|name| name == manifest))
        })
        .map(|folder| relative(&folder.to_string_lossy(), root))
        .collect()
}

/// The names of what a member's `[dependencies]` and `[dev-dependencies]`
/// declare, each once, in the manifest's order: its tests link both, and not
/// what its build script takes. The members among them are kept by the
/// caller.
fn tests_take(member: &Value) -> Vec<String> {
    let mut taken: Vec<String> = Vec::new();
    let linked = member
        .get("dependencies")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|dependency| {
            dependency
                .get("kind")
                .is_none_or(|kind| kind.is_null() || kind.as_str() == Some("dev"))
        })
        .filter_map(|dependency| dependency.get("name").and_then(Value::as_str));
    for name in linked {
        if !taken.iter().any(|known| known == name) {
            taken.push(name.to_owned());
        }
    }
    taken
}

/// Whether a member may be published, and what of [`STATED`] it lacks: Cargo
/// prints `publish` as `null` for a crate with no `publish` key, and as `[]`
/// for `publish = false`.
fn published(member: &Value) -> Option<Vec<&'static str>> {
    (member.get("publish") == Some(&Value::Null)).then(|| {
        STATED
            .into_iter()
            .filter(|key| {
                member
                    .get(*key)
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
            })
            .collect()
    })
}

fn read_pins(member: &Value) -> Vec<Pin> {
    let Some(table) = member
        .get("metadata")
        .and_then(|metadata| metadata.get("pins"))
        .and_then(Value::as_object)
    else {
        return Vec::new();
    };
    let mut pins: Vec<Pin> = table
        .iter()
        .filter_map(|(tool, version)| {
            version.as_str().map(|version| Pin {
                tool: tool.clone(),
                version: version.to_owned(),
            })
        })
        .collect();
    // Sorted by tool, the order in which `doctor` names them, since the map
    // keeps whatever order the manifest lists them in.
    pins.sort_by(|left, right| left.tool.cmp(&right.tool));
    pins
}

fn path_at(value: &Value, key: &str) -> Result<PathBuf, String> {
    text_at(value, key).map(PathBuf::from)
}

fn text_at(value: &Value, key: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("no `{key}`"))
}

#[cfg(test)]
mod tests {
    use super::{Context, Pin};
    use std::path::Path;

    const METADATA: &str = r#"{"packages":[{"name":"xtask","manifest_path":"/r/tools/xtask/Cargo.toml",
        "metadata":{"pins":{"uv":"0.13.6","reuse":"6.3.0"}}}],
        "workspace_root":"/r","target_directory":"/r/target","version":1}"#;

    /// `cargo metadata` gives the root, the members and the pins.
    ///
    /// Scenario: what `cargo metadata` prints for a workspace at `/r` whose one
    /// member, `xtask`, has its manifest at `tools/xtask/Cargo.toml` and pins
    /// `uv` at 0.13.6 and `reuse` at 6.3.0.
    ///
    /// Expected behavior:
    /// - the root is `/r`;
    /// - the member's manifest is `tools/xtask/Cargo.toml`, from the root;
    /// - this crate's folder is `tools/xtask`, and its manifest
    ///   `tools/xtask/Cargo.toml`;
    /// - the pins are `reuse` at 6.3.0 and `uv` at 0.13.6, sorted by tool;
    /// - the pin of `uv` is 0.13.6, and `rustc` has none.
    #[test]
    fn the_metadata_gives_the_root_the_members_and_the_pins() {
        let context = Context::from_metadata(METADATA, "cargo").expect("the metadata is whole");

        assert_eq!(context.root, Path::new("/r"));
        assert_eq!(context.packages[0].manifest, "tools/xtask/Cargo.toml");
        assert_eq!(context.home, "tools/xtask");
        assert_eq!(context.manifest(), "tools/xtask/Cargo.toml");
        assert_eq!(
            context.pins,
            [
                Pin {
                    tool: "reuse".to_owned(),
                    version: "6.3.0".to_owned()
                },
                Pin {
                    tool: "uv".to_owned(),
                    version: "0.13.6".to_owned()
                },
            ]
        );
        assert_eq!(context.pin("uv"), Some("0.13.6"));
        assert_eq!(context.pin("rustc"), None);
    }

    /// A member that may be published is read with what it does not state of
    /// what a registry shows.
    ///
    /// Scenario: what `cargo metadata` prints for two members: `xtask`, whose
    /// manifest says `publish = false`, and `munus-wire`, which has no
    /// `publish` key and states a description, a licence and a repository but
    /// no readme.
    ///
    /// Expected behavior:
    /// - `xtask` may not be published;
    /// - `munus-wire` may be published, and lacks only `readme`.
    #[test]
    fn a_member_that_may_be_published_is_read_with_what_it_does_not_state() {
        let text = r#"{"packages":[
            {"name":"xtask","manifest_path":"/r/tools/xtask/Cargo.toml","publish":[],"description":null},
            {"name":"munus-wire","manifest_path":"/r/crates/wire/Cargo.toml","publish":null,"description":"The wire.","license":"Apache-2.0","repository":"https://example.invalid/munus","readme":null}
        ],"workspace_root":"/r","target_directory":"/r/target"}"#;

        let context = Context::from_metadata(text, "cargo").expect("the metadata is whole");

        assert_eq!(context.packages[0].published, None);
        assert_eq!(context.packages[1].published, Some(vec!["readme"]));
    }

    /// What a member's tests take is read from its `[dependencies]` and its
    /// `[dev-dependencies]`, each once, and only the members among them are
    /// kept.
    ///
    /// Scenario: what `cargo metadata` prints for `xtask`, `munus-kernel`,
    /// `munus-cel`, `munus-wire` and `replay-machine`, whose manifest declares
    /// `munus-kernel` as a dependency of its library, `munus-wire` for its
    /// build script, and for its tests `serde_json`, which is no member,
    /// `munus-cel`, and `munus-kernel` again.
    ///
    /// Expected behavior:
    /// - `replay-machine`'s tests take `munus-kernel` and `munus-cel`, in the
    ///   order its manifest declares them, once each, and not `munus-wire`;
    /// - `xtask`, which declares nothing, takes nothing.
    #[test]
    fn what_a_member_s_tests_take_is_read_from_its_dependencies_and_dev_dependencies() {
        let text = r#"{"packages":[
            {"name":"xtask","manifest_path":"/r/tools/xtask/Cargo.toml","dependencies":[]},
            {"name":"munus-kernel","manifest_path":"/r/crates/kernel/Cargo.toml"},
            {"name":"munus-cel","manifest_path":"/r/crates/cel/Cargo.toml"},
            {"name":"munus-wire","manifest_path":"/r/crates/wire/Cargo.toml"},
            {"name":"replay-machine","manifest_path":"/r/tools/replay-machine/Cargo.toml","dependencies":[
                {"name":"munus-kernel","kind":null},
                {"name":"munus-wire","kind":"build"},
                {"name":"serde_json","kind":"dev"},
                {"name":"munus-cel","kind":"dev"},
                {"name":"munus-kernel","kind":"dev"}
            ]}
        ],"workspace_root":"/r","target_directory":"/r/target"}"#;

        let context = Context::from_metadata(text, "cargo").expect("the metadata is whole");

        assert_eq!(
            context.packages[4].tests_take,
            ["munus-kernel", "munus-cel"]
        );
        assert_eq!(context.packages[0].tests_take, Vec::<String>::new());
    }

    /// `cargo metadata` that holds no member `xtask` is refused.
    ///
    /// Scenario: what `cargo metadata` prints for a workspace with no member.
    ///
    /// Expected behavior:
    /// - it is refused with ``no member named `xtask` ``.
    #[test]
    fn metadata_without_this_crate_is_refused() {
        let text = r#"{"packages":[],"workspace_root":"/r","target_directory":"/r/target"}"#;

        assert_eq!(
            Context::from_metadata(text, "cargo"),
            Err("no member named `xtask`".to_owned())
        );
    }

    /// Text that is not JSON is refused as metadata.
    ///
    /// Scenario: `cargo metadata` prints the word `warning` and nothing else.
    ///
    /// Expected behavior:
    /// - it is refused, with a reason that opens with `no JSON`.
    #[test]
    fn text_that_is_not_json_is_refused() {
        let refused = Context::from_metadata("warning", "cargo").expect_err("not JSON");

        assert!(refused.starts_with("no JSON"));
    }
}
