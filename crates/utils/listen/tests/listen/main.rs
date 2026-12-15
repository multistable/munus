// SPDX-License-Identifier: Apache-2.0
//! The listener's tests, each against one on the loopback address whose calls a script answers: the
//! bounds on connections and on the time of a head and a body, a body read whole, over its bound or
//! read off, a stop at once and after a drain, and what a head says of where it goes.

#[cfg(test)]
mod bodies;
#[cfg(test)]
mod bounds;
#[cfg(test)]
mod heads;
#[cfg(test)]
mod scripted;
#[cfg(test)]
mod stops;
