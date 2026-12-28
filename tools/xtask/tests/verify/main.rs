// SPDX-License-Identifier: Apache-2.0
//! The contract of `cargo xtask verify`, `cargo xtask gen` and `cargo xtask
//! doctor`, end to end, over a fake machine: no program starts, no file is
//! touched, no clock runs. It holds each lint of the workspace, each stage of
//! `xtask/src/rules`, each rule of the map lint, the known findings and the
//! weakened tests, the portal's build, the generated files, the guides, the
//! dependency policy, code written twice and what holds the kernel, with a
//! case that must fail.
//!
//! Where each kind of lint keeps its case:
//!
//! - a lint of the table or a method of `clippy.toml`: a line of
//!   `cases/planted.txt` and its finding in `lints.rs`, which fails while one
//!   has none;
//! - an ast-grep rule `rules/<id>.yml`: a case under `invalid:` in
//!   `tests/<id>-test.yml`, which the `ast-grep` stage demands;
//! - a stage of `xtask/src/rules/`: `rules.rs`;
//! - the map, the list, the trailers, the site, the generated files, the
//!   guides, the dependency policy, the lockfile, the dry run of publishing
//!   and code written twice: a planted workspace or a scratch repository's
//!   branch, in `cases/<stage>/`, beside a control;
//! - what holds the kernel alone, its build with no `std`, its own lint and
//!   `SUM-001`: a scratch repository's branch in `cases/kernel/`, beside a
//!   control;
//! - what a change's tests are, and what may switch a test off: each fault
//!   a scratch repository planted, with what nextest and ast-grep reported
//!   for it in `cases/selection/` and `cases/pytest/`, in `selection/`;
//! - the suite of a member in TypeScript: what Node's runner wrote of a
//!   scratch member, in the binary `tests/typescript/`, over this fake;
//! - a check that could not reach what it downloads from: what each program
//!   printed where it could not, in `contract/unreached.rs`;
//! - any other stage: its tool's failing output, in its own tests.

mod changes;
mod contract;
mod dependencies;
mod fake;
mod r#gen;
mod guides;
mod jscpd;
mod kernel;
mod known;
mod lints;
mod map;
mod rules;
mod selection;
mod site;
mod weakened;
