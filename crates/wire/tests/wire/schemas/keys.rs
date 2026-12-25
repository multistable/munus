// SPDX-License-Identifier: Apache-2.0
//! The lists of keys that the crate gives, one for each sum that travels as an object of one key,
//! which its schema is written with: each held to a type that a new key leaves as it is.

use std::any::TypeId;

use munus_wire::{Author, Capacity, Description, OutputPlace, Seen, Signal, Signalled, Thing};

/// Returns whether `keys` is a slice, whose type does not say how many keys it holds.
fn is_slice<T: 'static>(_: T) -> bool {
    TypeId::of::<T>() == TypeId::of::<&'static [&'static str]>()
}

/// Every public list of keys is a slice, so that a key it gains breaks no caller.
///
/// Scenario: the `KEYS` of each of the eight sums of the crate that have one: a capacity, an
/// author, a signal, what a signal answers, a thing read, what is seen, a description and the
/// place of a name an output holds.
///
/// Expected behavior:
/// - each is a `&'static [&'static str]`, and none an array, whose type holds its length.
#[test]
fn every_list_of_keys_is_a_slice() {
    let lists = [
        ("Capacity", is_slice(Capacity::KEYS)),
        ("Author", is_slice(Author::KEYS)),
        ("Signal", is_slice(Signal::KEYS)),
        ("Signalled", is_slice(Signalled::KEYS)),
        ("Thing", is_slice(Thing::KEYS)),
        ("Seen", is_slice(Seen::KEYS)),
        ("Description", is_slice(Description::KEYS)),
        ("OutputPlace", is_slice(OutputPlace::KEYS)),
    ];

    let arrays: Vec<&str> = (lists.iter())
        .filter(|(_, slice)| !slice)
        .map(|(sum, _)| *sum)
        .collect();

    assert_eq!(arrays, Vec::<&str>::new());
}
