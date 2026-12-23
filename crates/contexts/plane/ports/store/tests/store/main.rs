// SPDX-License-Identifier: Apache-2.0
//! The port's tests, with no adapter: the anchor's rule, the anchor in memory, each group handed
//! alone, the codes of the error, the capabilities a store may lack, the form of records'
//! bytes, and the counts of made ids a backup's ids give. Every clause a backend must meet is the storage suite's.

#[cfg(test)]
mod anchor;
#[cfg(test)]
mod capability;
#[cfg(test)]
mod errors;
#[cfg(test)]
mod groups;
#[cfg(test)]
mod made;
#[cfg(test)]
mod records;
#[cfg(test)]
mod rule;

#[cfg(test)]
use kernel::shape::ledger::{Name, Space};
#[cfg(test)]
use munus_store::{Checkpoint, Count};

/// Polls a future once and returns what it gave; every future of these tests answers at once.
#[cfg(test)]
fn ready<F: Future>(future: F) -> F::Output {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the future did not answer at once"),
    }
}

/// Returns the space of the given name.
#[cfg(test)]
fn space(name: &str) -> Space {
    Space(Name(name.to_owned()))
}

/// Returns the key of a count: a space and the word of a kind of id.
#[cfg(test)]
fn kind(name: &str, kind: &str) -> (Space, Name) {
    (space(name), Name(kind.to_owned()))
}

/// Returns the count of a kind of id in a space, moved to `next`.
#[cfg(test)]
fn count(name: &str, kind: &str, next: u64) -> Count {
    Count {
        space: space(name),
        kind: Name(kind.to_owned()),
        next,
    }
}

/// Returns a checkpoint of a number, with bytes that say it.
#[cfg(test)]
fn checkpoint(number: u64) -> Checkpoint {
    Checkpoint {
        number,
        signed: format!("signed {number}").into_bytes(),
    }
}
