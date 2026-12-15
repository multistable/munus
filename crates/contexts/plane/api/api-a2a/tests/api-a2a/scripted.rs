// SPDX-License-Identifier: Apache-2.0
//! A scripted machine: it shows each thing a test gave it to the one seat the test gave it for, and
//! nothing to anyone else, and keeps what it was asked and by whom.

use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::sync::Mutex;

use machine::{Acted, Failed, Heard, Speak};
use wire::{Act, CardSeen, MadeAs, NothingSeen, Read, Seen, Signal, Text, Until, Waited};

/// A machine that shows what it is given.
#[derive(Debug, Default)]
pub struct Scripted {
    /// What each read is shown, by its seat and the thing it names, as the wire writes the two.
    shown: BTreeMap<String, Seen>,
    /// The card of each address that has one.
    cards: BTreeMap<String, CardSeen>,
    /// What it fails every call with, where it does.
    failed: Option<Failed>,
    /// Each call it was asked: the principal, then the read or the address.
    asked: Mutex<Vec<(String, String)>>,
}

impl Scripted {
    /// The same machine, showing `seen`, a line of the wire, to `seat`'s read of `thing`, a line too.
    pub fn showing(mut self, seat: &str, thing: &str, seen: &str) -> Self {
        let seen = serde_json::from_str(seen).unwrap();
        self.shown.insert(format!("{seat} {thing}"), seen);
        self
    }

    /// The same machine, the address `seat` having the card `card`, a line of the wire.
    pub fn carding(mut self, seat: &str, card: &str) -> Self {
        let card = serde_json::from_str(card).unwrap();
        self.cards.insert(seat.to_owned(), card);
        self
    }

    /// A machine that fails every call with `failed`.
    pub fn failing(failed: Failed) -> Self {
        Self {
            failed: Some(failed),
            ..Self::default()
        }
    }

    /// Each call it was asked so far: the principal, then the read or the address.
    pub fn asked(&self) -> Vec<(String, String)> {
        self.asked.lock().unwrap().clone()
    }

    /// Keeps that `principal` asked it `what`, and fails where it does.
    fn ask(&self, principal: &str, what: String) -> Result<(), Failed> {
        let mut asked = self.asked.lock().unwrap();
        asked.push((principal.to_owned(), what));
        self.failed.clone().map_or(Ok(()), Err)
    }
}

/// The failure of a call the edge never makes.
fn never<T>() -> Result<T, Failed> {
    Err(Failed::Fault(
        "the edge made a call it never makes".to_owned(),
    ))
}

impl Speak for Scripted {
    fn serves_named(&self, space: &Text) -> bool {
        space.as_str() == "dev"
    }

    fn act(
        &self,
        _: &Text,
        _: &BTreeMap<String, String>,
        _: &Act,
    ) -> impl Future<Output = Result<Acted, Failed>> + Send {
        ready(never())
    }

    fn heard(&self, _: &Text, _: &Signal) -> impl Future<Output = Result<Heard, Failed>> + Send {
        ready(never())
    }

    fn viewed(
        &self,
        principal: &Text,
        read: &Read,
    ) -> impl Future<Output = Result<Seen, Failed>> + Send {
        let asked = self.ask(principal.as_str(), serde_json::to_string(read).unwrap());
        ready(asked.and_then(|()| {
            let MadeAs::Seat(seat) = &read.made_as else {
                return never();
            };
            let thing = serde_json::to_string(&read.of).unwrap();
            let shown = self.shown.get(&format!("{} {thing}", seat.as_str()));
            Ok(shown.map_or_else(|| Seen::Nothing(NothingSeen::new()), Seen::clone))
        }))
    }

    fn waited_until(
        &self,
        _: &Text,
        _: &Read,
        _: (Option<u64>, Until),
    ) -> impl Future<Output = Result<Waited, Failed>> + Send {
        ready(never())
    }

    fn carded(&self, seat: &Text) -> impl Future<Output = Result<Option<CardSeen>, Failed>> + Send {
        let asked = self.ask("", seat.as_str().to_owned());
        ready(asked.map(|()| self.cards.get(seat.as_str()).cloned()))
    }

    fn ready(&self) -> impl Future<Output = Result<(), Failed>> + Send {
        ready(Ok(()))
    }
}
