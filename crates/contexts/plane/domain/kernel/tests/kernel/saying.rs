// SPDX-License-Identifier: Apache-2.0
//! Saying and owing (§4): each act on a task, decided by admission, in its verdict, its
//! refusals and each check it meets that is not built; a send under a turn; a message about a
//! task, which joins it or opens its own, and a question; work under a hold; the properties P2,
//! P4, P11, P12 and P16, each a plain function over a state, held on walks through admission over
//! a space that answers from its own state.

pub mod acts;
mod asked;
mod covered;
mod guards;
mod holders;
pub mod joined;
mod owing;
mod parent;
pub mod properties;
mod reads;
pub mod returned;
mod signals;
pub mod walk;
mod work;
pub mod world;
