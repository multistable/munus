// SPDX-License-Identifier: Apache-2.0
//! Replays the conformance kit's vectors against a driver of three calls.
//!
//! A vector is the inputs a space is given and what the reference model observed after each:
//! a head, then one step a line with what it expects. [`form`] reads one, and refuses a line
//! that does not meet its schema before anything is replayed. [`replay::vector`] replays it
//! through a [`driver::Driver`]: a fresh space under the head's settings, then each step with
//! every name replaced by what it is bound to, its observation compared, and every read stated
//! so far asked again and compared ([`names`] binds names and says what is "the same"). A vector
//! comes out passed, failed at its first difference, or out of scope at the first input or read
//! that the driver answers as not built. [`kernel`] is the kernel's driver and the place where
//! each kind of read is mapped from the kernel's state; [`report`] says each result in the
//! repository's one form of finding, or as one line of JSON; [`floor`] holds a run to the
//! file of the vectors that pass and to the kit beside it; [`profile`] counts, for each thing the
//! implementation serves, the vectors that hold it and those of them that pass; and [`walk`]
//! walks the reference model and the kernel from a seed, step for step, to the first step on
//! which they differ.

pub mod driver;
pub mod floor;
pub mod form;
pub mod kernel;
pub mod names;
pub mod profile;
pub mod replay;
pub mod report;
pub mod walk;
