// SPDX-License-Identifier: Apache-2.0
//! What a change affects in the Rust workspace: which crates, and so which
//! tests.
//!
//! A changed file belongs to the crate whose manifest's folder is the longest
//! that holds it: the crate's `src/`, `tests/`, `examples/` and `benches/`,
//! its manifest, its build script, and any other file under that folder. A
//! change to a file of a crate affects the crate, and so every test of the
//! crate: its unit tests, its integration test binaries and its doc tests.
//! No part of a crate's tests is chosen by the changed file's name: a test
//! under `tests/`, or in a `tests.rs` that a folder's files share, reads
//! source that its name does not say.
//!
//! A file that the workspace's build reads ([`WORKSPACE_FILES`]) affects every
//! crate, as does a changed set that cannot be read. So does this tool's
//! configuration of nextest ([`NEXTEST_CONFIG`]): it lies in a crate's folder,
//! and every crate's tests run under it; and a configuration of the lints or
//! of the format below the root, which the lint stages refuse wherever it
//! lies. A file that a crate's source reads from outside its own folder, such as
//! the map that the tool's tests read, or a file under a folder it reads, such
//! as a vector of the kit, affects that crate as one of its own
//! ([`crate::change::reads`]); when which crate reads what is unknown, a
//! change affects every crate. A file that belongs to no crate, and that
//! neither the build nor a crate's source reads, affects none.
//!
//! A tool whose tests take a crate that the change affects, by what it owns or
//! reads, is affected too. Its tests take what they link, the members its
//! `[dependencies]` and `[dev-dependencies]` declare: a tool's tests are a
//! second driver of what they take, as `replay`'s are of the kernel and
//! `replay-machine`'s of the kernel, the machine, the store and `replay`, and
//! no tool's tests start a container. A change to a crate's own `tests/` alone
//! runs them too, which a tool's tests do not link; it costs little, so it is
//! left. It is one step: a tool whose tests take that tool is not affected for
//! it, since its tests link the other's library alone, which the map lets
//! import no tool. The crates of the
//! rows that depend on a changed crate are not affected: their tests are CI's,
//! since the kernel's and the store suite's dependents include the suites that
//! run on a throwaway Postgres or versitygw.

use std::path::Path;

use crate::context::{Change, Context, Package, Reads};

/// The files outside every crate that every crate's build or tests read.
pub const WORKSPACE_FILES: [&str; 11] = [
    "Cargo.toml",
    "Cargo.lock",
    ".cargo/config.toml",
    ".cargo/config",
    "rust-toolchain.toml",
    "rust-toolchain",
    "clippy.toml",
    ".clippy.toml",
    "rustfmt.toml",
    ".rustfmt.toml",
    ".config/nextest.toml",
];

/// The name of nextest's configuration in this tool's folder, which holds the
/// profile that every crate's tests run under.
pub const NEXTEST_CONFIG: &str = "nextest.toml";

/// Holds one affected crate, every test of which the change affects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Affected {
    /// The crate's name.
    pub package: String,
}

/// Names what a change affects in the Rust workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    /// No crate.
    Nothing,
    /// Every crate, and every test.
    Workspace,
    /// These crates, and every test of each: in the order of the changed
    /// set, each crate once.
    Crates(Vec<Affected>),
}

/// Returns what the context's change affects in the Rust workspace.
#[must_use]
pub fn scope(context: &Context) -> Scope {
    let paths = match &context.change {
        Change::Unknown(_) => return Scope::Workspace,
        Change::Known { paths, .. } => paths,
    };
    let reads = match &context.reads {
        Reads::Known(reads) => reads.as_slice(),
        Reads::Unknown(_) => return Scope::Workspace,
    };
    if paths
        .iter()
        .any(|changed| read_by_every_crate(context, &changed.path))
    {
        return Scope::Workspace;
    }
    let mut crates: Vec<Affected> = Vec::new();
    for changed in paths {
        let owned = owner(&context.packages, &changed.path).map(|package| package.name.as_str());
        let readers = reads
            .iter()
            .filter(|read| read.covers(&changed.path))
            .map(|read| read.package.as_str());
        for name in owned.into_iter().chain(readers) {
            if crates.iter().all(|affected| affected.package != name) {
                crates.push(Affected {
                    package: name.to_owned(),
                });
            }
        }
    }
    let changed: Vec<String> = crates
        .iter()
        .map(|affected| affected.package.clone())
        .collect();
    for tool in tools(&context.packages) {
        let drives = tool.tests_take.iter().any(|taken| changed.contains(taken));
        if drives && crates.iter().all(|affected| affected.package != tool.name) {
            crates.push(Affected {
                package: tool.name.clone(),
            });
        }
    }
    if crates.is_empty() {
        Scope::Nothing
    } else {
        Scope::Crates(crates)
    }
}

/// The members that are tools, in `tools/`.
fn tools(packages: &[Package]) -> impl Iterator<Item = &Package> {
    packages
        .iter()
        .filter(|package| package.manifest.starts_with(TOOLS))
}

/// The folder that holds the tools, from the root.
const TOOLS: &str = "tools/";

/// Whether every crate's build or tests read `path`: a file of
/// [`WORKSPACE_FILES`], this tool's configuration of nextest, or a
/// configuration of the lints or of the format below the root, which the
/// lint stages refuse wherever it lies.
fn read_by_every_crate(context: &Context, path: &str) -> bool {
    let file = Path::new(path);
    WORKSPACE_FILES.contains(&path)
        || file == Path::new(&context.home).join(NEXTEST_CONFIG)
        || file
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| LINT_CONFIGURATIONS.contains(&name))
}

/// The names of the lints' and the format's configuration, read in the
/// folder of each crate and every folder above it.
const LINT_CONFIGURATIONS: [&str; 4] = [
    "clippy.toml",
    ".clippy.toml",
    "rustfmt.toml",
    ".rustfmt.toml",
];

/// The crate that `path` belongs to: the one whose manifest's folder is the
/// longest that holds it.
#[must_use]
pub fn owner<'a>(packages: &'a [Package], path: &str) -> Option<&'a Package> {
    packages
        .iter()
        .filter_map(|package| {
            let folder = package.manifest.strip_suffix("Cargo.toml")?;
            path.starts_with(folder).then_some((package, folder.len()))
        })
        .max_by_key(|(_, length)| *length)
        .map(|(package, _)| package)
}

/// Returns cargo's arguments that choose the affected crates: `whole` for the
/// workspace, else `-p` for each crate. A test stage given them runs every
/// test of each crate they choose.
#[must_use]
pub fn packages(scope: &Scope, whole: &str) -> Vec<String> {
    match scope {
        Scope::Nothing => Vec::new(),
        Scope::Workspace => vec![whole.to_owned()],
        Scope::Crates(crates) => crates
            .iter()
            .flat_map(|affected| ["-p".to_owned(), affected.package.clone()])
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Affected, Scope, packages, scope};
    use crate::context::{Change, Changed, Context, Package, Read, Reads};
    use std::path::PathBuf;

    /// A workspace of the tool, two crates whose folders begin alike,
    /// `crates/graph` and `crates/graphs`, and `inner`, a crate in the folder
    /// of `graph`, with `paths` changed, each with whether the change deletes
    /// it.
    fn context(paths: &[(&str, bool)]) -> Context {
        let package = |name: &str, manifest: &str| Package {
            name: name.to_owned(),
            manifest: manifest.to_owned(),
            published: None,
            tests_take: Vec::new(),
        };
        Context {
            root: PathBuf::from("/r"),
            target: PathBuf::from("/r/target"),
            cargo: "cargo".to_owned(),
            packages: vec![
                package("xtask", "tools/xtask/Cargo.toml"),
                package("graph", "crates/graph/Cargo.toml"),
                package("inner", "crates/graph/inner/Cargo.toml"),
                package("graphs", "crates/graphs/Cargo.toml"),
            ],
            models: Vec::new(),
            node_projects: Vec::new(),
            pins: Vec::new(),
            home: "tools/xtask".to_owned(),
            change: Change::Known {
                base: "main".to_owned(),
                from: "abc".to_owned(),
                paths: paths
                    .iter()
                    .map(|(path, deleted)| Changed {
                        path: (*path).to_owned(),
                        deleted: *deleted,
                    })
                    .collect(),
            },
            measured: None,
            reads: Reads::Known(vec![Read {
                path: "crates/map.toml".to_owned(),
                package: "xtask".to_owned(),
            }]),
        }
    }

    fn crates(names: &[&str]) -> Scope {
        Scope::Crates(
            names
                .iter()
                .map(|name| Affected {
                    package: (*name).to_owned(),
                })
                .collect(),
        )
    }

    /// Any file of a crate affects the crate, and so every test of it: the
    /// crate's root, a source file in a folder, the folder's shared tests, a
    /// deleted source file, a file under `tests/`, a recorded case, an
    /// example, a bench, the manifest, a build script and a document. Cargo
    /// is given `-p xtask`, with no narrower choice.
    ///
    /// Scenario: a workspace of the tool `xtask`, `graph`, `inner` in the
    /// folder of `graph`, and `graphs`, and a changed set of one file under
    /// `tools/xtask`. What varies is the file: the crate's root, a source file
    /// in a folder, the folder's shared tests, a deleted source file, a file
    /// under `tests/`, a recorded case, an example, a bench, the manifest, a
    /// build script and a document.
    ///
    /// Expected behavior:
    /// - each file affects `xtask` alone;
    /// - each gives cargo `-p xtask`.
    #[test]
    fn any_file_of_a_crate_affects_the_crate() {
        for (path, deleted) in [
            ("tools/xtask/src/lib.rs", false),
            ("tools/xtask/src/stages/format.rs", false),
            ("tools/xtask/src/stages/tests.rs", false),
            ("tools/xtask/src/old/gone.rs", true),
            ("tools/xtask/tests/verify/selection.rs", false),
            ("tools/xtask/tests/verify/cases/planted.txt", false),
            ("tools/xtask/examples/hubs.rs", false),
            ("tools/xtask/benches/read.rs", false),
            ("tools/xtask/Cargo.toml", false),
            ("tools/xtask/build.rs", false),
            ("tools/xtask/ORIGIN.md", false),
        ] {
            let scope = scope(&context(&[(path, deleted)]));

            assert_eq!(scope, crates(&["xtask"]), "{path}");
            assert_eq!(packages(&scope, "--workspace"), ["-p", "xtask"], "{path}");
        }
    }

    /// A change to some crates affects each once, in the order of the
    /// changed set, and no other: `graph`, whose folder's name begins that of
    /// `graphs`, is not affected by a change to `graphs`.
    ///
    /// Scenario: the same workspace, and a changed set of `README.md`, two
    /// files of `graphs` and a file of `xtask`, in that order.
    ///
    /// Expected behavior:
    /// - `graphs` and `xtask` are affected, each once and in that order, and
    ///   `graph` is not;
    /// - cargo is given `-p graphs -p xtask`.
    #[test]
    fn a_change_to_some_crates_affects_each_once_and_no_other() {
        let scope = scope(&context(&[
            ("README.md", false),
            ("crates/graphs/src/lib.rs", false),
            ("crates/graphs/tests/walk.rs", false),
            ("tools/xtask/src/report/junit.rs", false),
        ]));

        assert_eq!(scope, crates(&["graphs", "xtask"]));
        assert_eq!(
            packages(&scope, "--workspace"),
            ["-p", "graphs", "-p", "xtask"]
        );
    }

    /// A file that two crates' folders hold belongs to the inner crate, and a
    /// path that only opens with a crate's folder belongs to neither; a
    /// nextest configuration in the folder of a crate that is not the tool is
    /// that crate's file.
    ///
    /// Scenario: the same workspace, with `inner` in the folder of `graph`.
    /// What varies is the one changed file: a source file and the manifest of
    /// `inner`, a source file of `graph`, a file of `graph` whose name begins
    /// with `inner`, a nextest configuration in the folder of `graph`, and
    /// three files beside the folders of `graph`, `graphs` and `xtask` whose
    /// names begin as theirs. Then a changed set of a source file of `inner`
    /// and one of `graph`.
    ///
    /// Expected behavior:
    /// - the files of `inner` affect `inner` alone;
    /// - the files of `graph`, its nextest configuration among them, affect
    ///   `graph` alone;
    /// - the three files beside the folders affect no crate;
    /// - the two source files together affect `inner` and `graph`, in that
    ///   order.
    #[test]
    fn a_file_belongs_to_the_innermost_crate_whose_folder_holds_it() {
        for (path, owner) in [
            ("crates/graph/inner/src/lib.rs", Some("inner")),
            ("crates/graph/inner/Cargo.toml", Some("inner")),
            ("crates/graph/src/lib.rs", Some("graph")),
            ("crates/graph/innermost.rs", Some("graph")),
            ("crates/graph/nextest.toml", Some("graph")),
            ("crates/graph.md", None),
            ("crates/graphs.md", None),
            ("tools/xtask.md", None),
        ] {
            let expected = owner.map_or(Scope::Nothing, |name| crates(&[name]));

            assert_eq!(scope(&context(&[(path, false)])), expected, "{path}");
        }

        let both = scope(&context(&[
            ("crates/graph/inner/src/lib.rs", false),
            ("crates/graph/src/lib.rs", false),
        ]));

        assert_eq!(both, crates(&["inner", "graph"]));
    }

    /// Each file outside every crate that every crate's build or tests read,
    /// the tool's configuration of nextest, and a configuration of the lints
    /// or the format below the root, affects every crate, whatever else
    /// changed.
    ///
    /// Scenario: the same workspace, and a changed set of a source file of
    /// `graph` and one file of the workspace's build. What varies is that file:
    /// the root manifest, `Cargo.lock`, cargo's configuration in either
    /// spelling, the toolchain's file in either spelling, Clippy's and
    /// rustfmt's configurations in either spelling at the root, the nextest
    /// configurations of the workspace and of the tool, and Clippy's and
    /// rustfmt's configurations below the root.
    ///
    /// Expected behavior:
    /// - each file affects the whole workspace;
    /// - each gives cargo `--workspace`.
    #[test]
    fn a_file_of_the_workspace_s_build_runs_everything() {
        for path in [
            "Cargo.toml",
            "Cargo.lock",
            ".cargo/config.toml",
            ".cargo/config",
            "rust-toolchain.toml",
            "rust-toolchain",
            "clippy.toml",
            ".clippy.toml",
            "rustfmt.toml",
            ".rustfmt.toml",
            ".config/nextest.toml",
            "tools/xtask/nextest.toml",
            "crates/graph/clippy.toml",
            "crates/.rustfmt.toml",
        ] {
            let scope = scope(&context(&[
                (path, false),
                ("crates/graph/src/lib.rs", false),
            ]));

            assert_eq!(scope, Scope::Workspace, "{path}");
            assert_eq!(packages(&scope, "--workspace"), ["--workspace"]);
        }
    }

    /// A file outside every crate that a crate's source reads affects that
    /// crate; when which crate reads what is unknown, every crate.
    ///
    /// Scenario: the same workspace, where `xtask` reads `crates/map.toml`, and
    /// a changed set of `crates/map.toml` and a document that no crate reads;
    /// then the same change when which crate reads what is unknown, because
    /// `ast-grep` could not start.
    ///
    /// Expected behavior:
    /// - with what each crate reads known, `xtask` alone is affected;
    /// - with it unknown, the whole workspace is affected.
    #[test]
    fn a_file_that_a_crate_reads_from_outside_its_folder_affects_the_crate() {
        let mut context = context(&[("crates/map.toml", false), ("docs/a.md", false)]);

        assert_eq!(scope(&context), crates(&["xtask"]));

        context.reads = Reads::Unknown("`ast-grep` could not start.".to_owned());

        assert_eq!(scope(&context), Scope::Workspace);
    }

    /// A file under a folder that a crate reads affects the crate, and a file
    /// whose path only begins with the folder's name does not.
    ///
    /// Scenario: the same workspace, where `xtask` reads the folder
    /// `spec/vectors`; a changed vector `spec/vectors/a.jsonl`; then a changed
    /// `spec/vectors-old/a.jsonl`, beside the folder.
    ///
    /// Expected behavior:
    /// - the vector affects `xtask`;
    /// - the file beside the folder affects nothing.
    #[test]
    fn a_file_under_a_folder_a_crate_reads_affects_the_crate() {
        let with_folder = |path: &str| {
            let mut context = context(&[(path, false)]);
            context.reads = Reads::Known(vec![Read {
                path: "spec/vectors".to_owned(),
                package: "xtask".to_owned(),
            }]);
            scope(&context)
        };

        assert_eq!(with_folder("spec/vectors/a.jsonl"), crates(&["xtask"]));
        assert_eq!(with_folder("spec/vectors-old/a.jsonl"), Scope::Nothing);
    }

    /// A change outside every crate affects no crate.
    ///
    /// Scenario: the same workspace, and a changed set of the specification,
    /// the root hub and a model's file, none of which a crate holds or reads.
    ///
    /// Expected behavior:
    /// - no crate is affected;
    /// - cargo is given no package.
    #[test]
    fn a_change_outside_every_crate_affects_no_crate() {
        let scope = scope(&context(&[
            ("docs/spec/kernel.md", false),
            ("AGENTS.md", false),
            ("models/a/x.py", false),
        ]));

        assert_eq!(scope, Scope::Nothing);
        assert_eq!(packages(&scope, "--workspace"), Vec::<String>::new());
    }

    /// A change that is not known affects the whole workspace.
    ///
    /// Scenario: the same workspace, where the change cannot be read because
    /// the folder is not a repository.
    ///
    /// Expected behavior:
    /// - the whole workspace is affected.
    #[test]
    fn an_unknown_change_affects_the_whole_workspace() {
        let mut context = context(&[]);
        context.change = Change::Unknown("Not a repository.".to_owned());

        assert_eq!(scope(&context), Scope::Workspace);
    }

    /// A tool whose tests take an affected crate is affected too, one step and no further, and
    /// no crate of the rows that depends on a changed one.
    ///
    /// Scenario: beside the workspace of these tests, a tool `driver` whose tests take the crate
    /// `graph`; a tool `outer` whose tests take `driver`; and a crate `user` of the rows whose
    /// tests take `graph`. First `graph`'s source is changed, then `driver`'s, then a file no
    /// crate holds.
    ///
    /// Expected behavior:
    /// - the change to `graph` affects `graph`, then `driver`, and neither `outer`, whose tests
    ///   do not drive `graph`, nor `user`;
    /// - the change to `driver` affects `driver`, then `outer`;
    /// - the file no crate holds affects nothing.
    #[test]
    fn a_tool_whose_tests_take_an_affected_crate_is_affected_one_step_and_no_other_dependent() {
        let with_drivers = |path: &str| {
            let mut context = context(&[(path, false)]);
            let member = |name: &str, manifest: &str, taken: &str| Package {
                name: name.to_owned(),
                manifest: manifest.to_owned(),
                published: None,
                tests_take: vec![taken.to_owned()],
            };
            context.packages.extend([
                member("driver", "tools/driver/Cargo.toml", "graph"),
                member("outer", "tools/outer/Cargo.toml", "driver"),
                member("user", "crates/user/Cargo.toml", "graph"),
            ]);
            scope(&context)
        };

        assert_eq!(
            with_drivers("crates/graph/src/lib.rs"),
            crates(&["graph", "driver"])
        );
        assert_eq!(
            with_drivers("tools/driver/src/lib.rs"),
            crates(&["driver", "outer"])
        );
        assert_eq!(with_drivers("docs/notes.md"), Scope::Nothing);
    }
}
