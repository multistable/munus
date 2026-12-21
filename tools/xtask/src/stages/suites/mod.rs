// SPDX-License-Identifier: Apache-2.0
//! The stages that run a member's own suite, each with the runner of the
//! member's language, and read back the report that runner writes:
//! [`pytest`], for a model, a client or an example in Python. A client's
//! suite runs the program that [`program`] builds and names to it.

pub mod node;
pub mod program;
pub mod pytest;
