// SPDX-License-Identifier: Apache-2.0
//! The command tree against its contract: the census of every leaf, the
//! cases each of its checks must fail, the faults of the program, the words
//! against the specification's table, the time limit on the system's clock,
//! and the leaf `serve`: its options, its token and its events, its settings,
//! the issuers it trusts and the roles it declares; the leaf `backup`, over a
//! composition of the test's own; and the command line's profile.

mod census;
mod charter;
mod config;
mod faults;
mod issuers;
mod planted;
mod postgres;
mod profile;
mod serve;
mod sessions;
mod settings;
mod spec;
mod stated;
mod time;
mod words;
