// SPDX-License-Identifier: Apache-2.0
//! Rules (§6): the default guards a send meets (§6.7), and a rule that gates one (§5).
//!
//! [`guards`] names the grammar's guards, says which a send meets, and holds the repeats guard: the
//! group a message counts in, and when a send is past it; and the line on a selection's size.
//! [`counted`] holds the groups of the measures over live facts that a task and a gated act count
//! in.
//! [`messages`] holds the rate, the burst and the limit for a pair: what a message counts as, when
//! it is past each, and what it appends. [`caps`] holds the caps on open tasks and each
//! principal's share of them: where a send's tasks are placed, started or gated, or the send
//! refused whole. [`room`] says when a task gated at a cap falls due: once a step frees a place
//! where there was none. [`gate`] says what a clause that gates a send makes it wait for.
//! [`wakes`] holds the guard on wakes, its fold and each principal's share of it: what the plane
//! decides of a wake a send owes, and what a wake granted appends.

pub mod caps;
pub mod counted;
pub mod gate;
pub mod guards;
pub mod messages;
pub mod room;
pub mod wakes;
