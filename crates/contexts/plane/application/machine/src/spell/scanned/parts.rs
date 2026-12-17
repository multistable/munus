// SPDX-License-Identifier: Apache-2.0
//! The parts of a task a scan names, each field the spelling holds read or skipped: its envelope,
//! its lifetime, its history, its pause and its question.

use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;

/// A task's envelope, each field named, the three a scan keeps read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
pub(in crate::spell) struct Envelope {
    /// Skipped.
    pub(in crate::spell) kind: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) source: IgnoredAny,
    /// Its parties, by their labels.
    pub(in crate::spell) parties: Vec<(String, Value)>,
    /// Skipped.
    pub(in crate::spell) scope: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) about: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) audience: IgnoredAny,
    /// Its lifetime.
    pub(in crate::spell) lifetime: Lifetime,
    /// Skipped.
    pub(in crate::spell) declared: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) observed: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) evidence: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) serves: IgnoredAny,
}

/// An envelope's lifetime, each field named.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
pub(in crate::spell) struct Lifetime {
    /// When it started.
    pub(in crate::spell) started: u64,
    /// Skipped.
    pub(in crate::spell) generation: IgnoredAny,
    /// Its ends, each as the spelling writes it.
    pub(in crate::spell) ends: Vec<Value>,
}

/// A task's history, each field named, the two a scan keeps read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
pub(in crate::spell) struct History {
    /// Skipped.
    pub(in crate::spell) stamp: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) turn: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) gated: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) formers: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) releases: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) redrives: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) offer: IgnoredAny,
    /// The messages that joined it.
    pub(in crate::spell) joined: Vec<String>,
    /// Skipped.
    pub(in crate::spell) acts: IgnoredAny,
    /// Its pause, with the question open on it.
    pub(in crate::spell) pause: Pause,
    /// Skipped.
    pub(in crate::spell) set: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) hands: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) said: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) wakes: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) positions: IgnoredAny,
}

/// A task's pause, each field named.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
pub(in crate::spell) struct Pause {
    /// Skipped.
    pub(in crate::spell) length: IgnoredAny,
    /// Skipped.
    pub(in crate::spell) taken: IgnoredAny,
    /// The question open on it, where one is.
    pub(in crate::spell) reply: Option<Reply>,
    /// Skipped.
    pub(in crate::spell) unanswered: IgnoredAny,
}

/// A question open on a task, each field named.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
pub(in crate::spell) struct Reply {
    /// Skipped.
    pub(in crate::spell) since: IgnoredAny,
    /// When it is to be replied to by.
    pub(in crate::spell) by: u64,
    /// Skipped.
    pub(in crate::spell) asked: IgnoredAny,
}
