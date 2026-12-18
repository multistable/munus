// SPDX-License-Identifier: Apache-2.0
//! The floor under the replay: a file that names the vectors that pass, one name a line, beside
//! the kit's folder `vectors/` ([`folder`]), from which a pass leaves only when no vector holds
//! its steps. A run given the file holds every vector it replayed to it: a vector the
//! file names that is now out of scope is a finding, so that a kernel cannot pass by answering
//! not built; a vector that passes and that the file does not name is a finding too, so that the
//! file is always what passes; and so is a name of no vector of the kit, so that a name left by a
//! vector renamed or retired, or a mistyped one, never stays. A vector the file names that fails
//! already has its own finding, and gets no second. A run over some of the kit judges the names
//! of the rest by the kit alone. The file is written by the replayer itself ([`written`]): each
//! name it held of a vector given, whatever that vector's result, every vector that passed, and
//! each name it held of a vector not given that the kit still holds; it drops only a name of no
//! vector of the kit, and says each. Both take only vectors of the kit ([`outside`]). That a
//! pass leaves only when no vector holds its steps is held against the change's base, by the
//! stage `replay` of `cargo xtask verify`.
//!
//! A line that opens with `#`, or holds nothing, is no name.

use std::collections::BTreeSet;
use std::path::{Component, Path};

use crate::replay::Replayed;
use crate::report::{self, LINT, Replay, Vector};

/// What the file says above its names, as [`written`] writes it.
pub const HEADER: &str = "# SPDX-License-Identifier: Apache-2.0
# The vectors of `vectors/` that pass against the kernel's driver, one name a line, in the order
# of their names. `cargo run -q -p replay -- --write spec/passed.txt spec/vectors` writes it, and a
# pass leaves only when no vector holds its steps. `cargo xtask verify` holds each name to pass.
";

/// The kit a file of the vectors that pass is held to: the folder beside it and the name of each
/// vector the folder holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kit {
    /// The folder, as [`folder`] gives it.
    pub folder: String,
    /// The name of each `.jsonl` file of the folder, without its extension.
    pub names: BTreeSet<String>,
}

/// What [`written`] gives: the file's text, and each name it dropped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// The file's text.
    pub text: String,
    /// Each name the file held that it no longer holds, in the order of the names.
    pub dropped: Vec<String>,
}

/// Returns the kit's folder for the file at `path`: the folder `vectors` beside it, so
/// `spec/vectors` for `spec/passed.txt`.
#[must_use]
pub fn folder(path: &str) -> String {
    match Path::new(path).parent() {
        Some(parent) if !parent.as_os_str().is_empty() => {
            parent.join("vectors").to_string_lossy().into_owned()
        }
        Some(_) | None => "vectors".to_owned(),
    }
}

/// Each name the file's `text` holds, with its line, counted from 1.
#[must_use]
pub fn names(text: &str) -> Vec<(usize, String)> {
    text.lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line.trim()))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
        .map(|(line, name)| (line, name.to_owned()))
        .collect()
}

/// Returns the weight of the vector whose file holds `text`: its size times its size's square root.
/// Replaying a vector costs more than in step with its size, since a longer one has more steps and
/// each asks more reads again. The square root is an estimate of that, not a measure: it parts the
/// floor more evenly than the size alone.
///
/// # Examples
///
/// ```
/// assert_eq!(replay::floor::weight("four"), 8);
/// assert_eq!(replay::floor::weight(&"four".repeat(4)), 64);
/// ```
#[must_use]
pub const fn weight(text: &str) -> usize {
    text.len().saturating_mul(text.len().isqrt())
}

/// Returns the floor's vectors in `parts` shares of about one weight each, `weighed` giving each
/// vector's name and its weight, as [`weight`] gives it, in the floor's order: each vector, the
/// heaviest first, joins the lightest share, the first of them where two weigh alike, so that a
/// vector too heavy to share stands alone; each share keeps the floor's order. Every vector is in
/// one share alone, and a test that replays a share takes about one share of the time.
///
/// # Examples
///
/// ```
/// let weighed = [("a", 1), ("b", 9), ("c", 4), ("d", 4)].map(|(name, weight)| (name.to_owned(), weight));
/// let shares = replay::floor::shares(&weighed, 2);
/// assert_eq!(shares, [vec!["b".to_owned()], vec!["a".to_owned(), "c".to_owned(), "d".to_owned()]]);
/// ```
#[must_use]
pub fn shares(weighed: &[(String, usize)], parts: usize) -> Vec<Vec<String>> {
    let mut heaviest: Vec<(usize, &(String, usize))> = weighed.iter().enumerate().collect();
    heaviest.sort_by(|(left, (_, one)), (right, (_, other))| other.cmp(one).then(left.cmp(right)));
    let mut loads = vec![0_usize; parts.max(1)];
    let mut placed = vec![0_usize; weighed.len()];
    for (place, (_, weight)) in heaviest {
        let lightest = (loads.iter().enumerate())
            .min_by_key(|(share, load)| (**load, *share))
            .map_or(0, |(share, _)| share);
        if let Some(load) = loads.get_mut(lightest) {
            *load += weight;
        }
        if let Some(share) = placed.get_mut(place) {
            *share = lightest;
        }
    }
    let mut shares = vec![Vec::new(); loads.len()];
    for ((name, _), share) in weighed.iter().zip(placed) {
        if let Some(share) = shares.get_mut(share) {
            share.push(name.clone());
        }
    }
    shares
}

/// The findings of a run of `vectors` against the file at `path`, which holds `text`, beside
/// `kit`.
#[must_use]
pub fn findings(path: &str, text: &str, vectors: &[Vector], kit: &Kit) -> Vec<String> {
    let named = names(text);
    let mut found = Vec::new();
    for vector in vectors {
        let line = named
            .iter()
            .find(|(_, name)| *name == vector.name)
            .map(|(line, _)| *line);
        match &vector.result {
            Replay::Replayed(Replayed::OutOfScope { at, not_built, .. }) => {
                if let Some(line) = line {
                    found.push(format!(
                        "[{LINT}] {path}:{line}: The vector `{}` passed, and is now out of scope at {at}, where `{not_built}` is not built. — fix: Mend the kernel so that the vector passes again; a vector that passed stays passed.",
                        vector.name
                    ));
                }
            }
            Replay::Replayed(Replayed::Passed { .. }) => {
                if line.is_none() {
                    found.push(format!(
                        "[{LINT}] {path}:1: The vector `{}` passes, and the file does not name it. — fix: Run `cargo run -q -p replay -- --write {path} {}`, and commit what it writes.",
                        vector.name, kit.folder
                    ));
                }
            }
            // A vector that fails has a finding of its own, named or not.
            Replay::Replayed(Replayed::Failed { .. }) | Replay::Refused(_) => {}
        }
    }
    found.extend(
        named
            .iter()
            .filter(|(_, name)| !kit.names.contains(name))
            .map(|(line, name)| format!(
                "[{LINT}] {path}:{line}: The file names `{name}`, and no vector of `{}` is named so. — fix: Run `cargo run -q -p replay -- --write {path} {}`, which drops each name of no vector, and commit what it writes.",
                kit.folder, kit.folder
            )),
    );
    found
}

/// Whether a run of `vectors` that gave `breaches` of the file has failed: a vector failed, or
/// the file was breached.
#[must_use]
pub fn failed(vectors: &[Vector], breaches: &[String]) -> bool {
    report::failed(vectors) || !breaches.is_empty()
}

/// The file's text once a run of `vectors` is written into the file that held `text`, beside
/// `kit`: the header, then each name it held of a vector of the run, whatever that vector's
/// result, every vector that passed, and each name it held of a vector not given that the kit
/// holds, once each, in the order of their names; with each name it held of no vector of the
/// kit, which it drops.
#[must_use]
pub fn written(text: &str, vectors: &[Vector], kit: &Kit) -> Written {
    let held: BTreeSet<String> = names(text).into_iter().map(|(_, name)| name).collect();
    let (kept, dropped): (BTreeSet<String>, BTreeSet<String>) =
        held.into_iter().partition(|name| kit.names.contains(name));
    let all: BTreeSet<String> = kept
        .into_iter()
        .chain(
            vectors
                .iter()
                .filter(|vector| vector.word() == "passed")
                .map(|vector| vector.name.clone()),
        )
        .collect();
    let mut out = HEADER.to_owned();
    for name in all {
        out.push_str(&name);
        out.push('\n');
    }
    Written {
        text: out,
        dropped: dropped.into_iter().collect(),
    }
}

/// The file's text once `vectors` are written into the file at `path` that held `text`, beside
/// `kit`, as [`written`] gives it, with one note for each name it drops: "`spec/passed.txt` no
/// longer names `x`: `spec/vectors` holds no vector of that name."
///
/// # Errors
///
/// Returns the refusal of [`outside`] where a vector is not the kit's.
pub fn write(
    path: &str,
    text: &str,
    vectors: &[Vector],
    kit: &Kit,
    from: &Path,
) -> Result<(String, Vec<String>), String> {
    outside("--write", vectors, kit, from)?;
    let written = written(text, vectors, kit);
    let notes = written
        .dropped
        .iter()
        .map(|name| {
            format!(
                "`{path}` no longer names `{name}`: `{}` holds no vector of that name.",
                kit.folder
            )
        })
        .collect();
    Ok((written.text, notes))
}

/// Returns nothing where every vector of `vectors` is a file of `kit`'s folder that the folder
/// holds, given with `flag`.
///
/// # Errors
///
/// Returns the refusal, whole, that names each vector that is not. A path is compared as
/// written, a relative one read from the folder `from`, each `.` left out and each `..` taking
/// the folder before it; a link is not followed.
pub fn outside(flag: &str, vectors: &[Vector], kit: &Kit, from: &Path) -> Result<(), String> {
    let folder = plain(from, Path::new(&kit.folder));
    let outside: Vec<String> = vectors
        .iter()
        .filter(|vector| {
            let parent = plain(
                from,
                Path::new(&vector.path).parent().unwrap_or(Path::new("")),
            );
            parent != folder || !kit.names.contains(&vector.name)
        })
        .map(|vector| format!("`{}`", vector.path))
        .collect();
    if outside.is_empty() {
        return Ok(());
    }
    Err(format!(
        "`{flag}` takes only vectors of the kit, the files of `{}`, and was given {}. — fix: Give `{}`, or files of it.",
        kit.folder,
        outside.join(", "),
        kit.folder
    ))
}

/// The components of `path`, read from `from` where it is relative, each `.` left out and each
/// `..` taking the folder before it.
fn plain<'a>(from: &'a Path, path: &'a Path) -> Vec<Component<'a>> {
    let mut out: Vec<Component<'a>> = Vec::new();
    let start = if path.is_absolute() {
        None
    } else {
        Some(from.components())
    };
    for component in start.into_iter().flatten().chain(path.components()) {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.last(), Some(Component::Normal(_))) {
                    out.pop();
                }
            }
            Component::Normal(_) | Component::RootDir | Component::Prefix(_) => out.push(component),
        }
    }
    out
}
