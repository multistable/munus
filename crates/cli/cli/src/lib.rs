// SPDX-License-Identifier: Apache-2.0
//! The command tree that speaks the wire: its leaves, the reading of a line, the one renderer and the one writer.
//!
//! A line is read against the [`Tree`] ([`read`]): its path names a
//! [`Command`], the leaf that its [`wire::Leaf`] declares, and the words after
//! it become the leaf's arguments. The leaf runs within its time limit, kept
//! by a [`Clock`] ([`answer`]), and gives one [`wire::Output`], which
//! [`print()`] writes as one line of JSON, or renders for a person when the line
//! says `--human`, the variable `MUNUS_OUTPUT` or the [`profile`] says `human`
//! ([`Form`]). [`run`] is the outermost writer and [`main`] the program: nothing
//! else writes to standard output, and the exit status is the output's exit
//! class, or `1` when the program met a fault of its own. Every refusal is made
//! by the wire's own constructors, and the bounds on what a line gives and a
//! refusal echoes are [`bound`]'s. A session reaches a development server by its
//! data directory, or a served munus by the URL and the credential that the
//! line, the environment or the [`profile`] give.
//!
//! # Examples
//!
//! ```
//! let tree = munus_cli::tree()?;
//! let words = ["describe".to_owned(), "unknown_name".to_owned()];
//! let answered = munus_cli::answer(&tree, &words, &munus_cli::Settings::default(), &munus_cli::SystemClock)?;
//! let line = answered.output().line()?;
//! assert!(line.starts_with(r#"{"ok":true,"command":"describe","args":{"name":"unknown_name"},"result":{"reason":"#));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod answer;
pub mod bound;
mod command;
mod describe;
mod error;
mod line;
mod nearest;
pub mod profile;
mod render;
pub mod serve;
pub mod session;
mod shell;
mod tree;
mod words;
mod write;

pub use answer::{Answered, Clock, SystemClock, answer};
pub use command::{
    Call, Command, Noting, Plane, Ran, Random, Resolve, Run, SHARED_REASONS, SystemPlane,
    SystemRandom, Tree, Unanswered, World, act_id, trying_again,
};
pub use describe::{VERSION, events};
pub use error::{
    Ahead, AheadOf, Behind, Database, Error, Uncharted, Uncopied, Unkept, Unlimited, Unrestored,
    Unstarted,
};
pub use line::{HUMAN, Read, read};
pub use profile::Unread;
pub use profile::form::{Colour, Form, NO_COLOR, OUTPUT, Settings, Stream};
pub use session::front;
pub use shell::HELP;
pub use tree::{tree, tree_in};
pub use write::{Log, Streams, main, print, run};
