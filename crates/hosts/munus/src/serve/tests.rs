// SPDX-License-Identifier: Apache-2.0
//! What the start makes of a failure where it meets it: a bind the system refuses, and a store
//! whose space cannot be made, in memory and in a data directory, a full volume among them.

use std::future::{Future, ready};
use std::io::{self, ErrorKind};
use std::sync::{Arc, OnceLock};

use cli::serve::{Event, Logs, Serve, Token};
use cli::{Error, Unstarted};
use kernel::shape::ledger::{Name, Space};
use serde_json::{Map, Value, json};
use store::{Advance, Anchor, Anchored, Checkpoint, MemoryAnchor};

use super::clock::Hands;
use super::seam::Seam;
use super::{Address, Bind, Listener, kept, listening, trusted};

/// A log that keeps nothing it is told.
struct Unkept;

impl Logs for Unkept {
    fn event(&self, _: &Event) -> Result<(), Error> {
        Ok(())
    }
}

/// An anchor that never answers.
struct Unanswering;

impl Anchor for Unanswering {
    fn read(&self) -> impl Future<Output = Result<Anchored, store::Error>> + Send {
        ready(Err(store::Error::Unavailable))
    }

    fn advance(&self, _: Advance) -> impl Future<Output = Result<Anchored, store::Error>> + Send {
        ready(Err(store::Error::Unavailable))
    }

    fn record(&self, _: Checkpoint) -> impl Future<Output = Result<Anchored, store::Error>> + Send {
        ready(Err(store::Error::Unavailable))
    }
}

/// An anchor whose volume is full: it reads as a new anchor, and answers every advance and record
/// that the file system has no room, as the file anchor names it.
struct Filled;

/// What the filled anchor answers a write.
const FULL: store::Error = store::Error::Unusable(store::Cause::Full(store::Code::System(
    ErrorKind::StorageFull,
)));

impl Anchor for Filled {
    fn read(&self) -> impl Future<Output = Result<Anchored, store::Error>> + Send {
        ready(Ok(Anchored::default()))
    }

    fn advance(&self, _: Advance) -> impl Future<Output = Result<Anchored, store::Error>> + Send {
        ready(Err(FULL))
    }

    fn record(&self, _: Checkpoint) -> impl Future<Output = Result<Anchored, store::Error>> + Send {
        ready(Err(FULL))
    }
}

/// Binds nothing: the system refuses, saying that the address is in use.
fn in_use(_: Address) -> io::Result<Listener> {
    Err(ErrorKind::AddrInUse.into())
}

/// Binds nothing: the system refuses, saying that the user may not.
fn denied(_: Address) -> io::Result<Listener> {
    Err(ErrorKind::PermissionDenied.into())
}

/// Binds nothing: the system refuses, saying that the address is not there.
fn unavailable(_: Address) -> io::Result<Listener> {
    Err(ErrorKind::AddrNotAvailable.into())
}

/// Binds nothing: the system refuses, saying something else.
fn other(_: Address) -> io::Result<Listener> {
    Err(ErrorKind::Other.into())
}

/// The address that [`beside`] gave its first caller.
static FIRST: OnceLock<std::net::SocketAddr> = OnceLock::new();

/// Binds a port the system chooses for the API's, 7117, keeping which in [`FIRST`]; and refuses the
/// port after it, saying that the address is in use.
fn beside(address: Address) -> io::Result<Listener> {
    if address.port() != 7_117 {
        return in_use(address);
    }
    let listener = super::bound(Address::new(*address.ip(), 0))?;
    let _kept = FIRST.set(listener.local_addr()?);
    Ok(listener)
}

/// Returns why the start of `args` does not come to listen on a store in memory under `name`, of
/// its own, with `anchor`, whatever storage its line names, where it binds through `bind`.
fn unstarted<A: Anchor + Send + Sync + 'static>(
    name: &str,
    args: Value,
    anchor: A,
    bind: Bind,
) -> Option<Error> {
    let args: Map<String, Value> = serde_json::from_value(args).unwrap();
    let token = Token::read("dev_0123456789abcdef0123456789abcdef").unwrap();
    let start = Serve::read(&args, |_| Ok(token)).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (place, _) = kept::memory(name, Hands::System).unwrap();
    let seam = Seam::new(&[Space(Name(start.space().to_owned()))], start.clock());
    let handles = (
        place.open().unwrap(),
        place.open().unwrap(),
        Box::new(place) as Box<dyn Send>,
    );
    let composing = (handles, anchor, None, None, seam);
    listening(runtime, &start, composing, Arc::new(Unkept), bind).err()
}

/// A start whose space cannot be made is a fault of the program in memory, and where it keeps a
/// data directory what that directory holds, as the start itself says where it meets the failure.
///
/// Scenario: starts on a store in memory whose anchor never answers, so that the space served
/// cannot be made: one of `munus serve` with no option, which keeps nothing; and one of
/// `munus serve --data kept`, whose storage is the directory `kept`.
///
/// Expected behavior:
/// - in memory, the start does not come to listen, for `Unstarted::Unrun`, a fault of the
///   program;
/// - on the directory, for `Unstarted::Unmade`, refused `store_unopened`.
#[test]
fn a_space_not_made_is_a_fault_in_memory_and_the_directory_s_where_one_is_kept() {
    let in_memory = unstarted("unmade in memory", json!({}), Unanswering, in_use);
    let on_a_directory = unstarted(
        "unmade on a directory",
        json!({ "data": "kept" }),
        Unanswering,
        in_use,
    );

    assert_eq!(in_memory, Some(Error::Unstarted(Unstarted::Unrun)));
    assert_eq!(on_a_directory, Some(Error::Unstarted(Unstarted::Unmade)));
}

/// A start that meets a full volume as it makes its space is `volume_full` where it keeps a data
/// directory, and a fault of the program in memory.
///
/// Scenario: starts on a store in memory whose anchor reads as new and answers every write that
/// its volume is full, so that the space's making fails there: one of `munus serve --data kept`,
/// and one of `munus serve`, which keeps nothing.
///
/// Expected behavior:
/// - on the directory, the start does not come to listen, for `Unstarted::Full`, refused
///   `volume_full`;
/// - in memory, for `Unstarted::Unrun`, a fault of the program.
#[test]
fn a_full_volume_as_the_space_is_made_is_volume_full_where_a_directory_is_kept() {
    let on_a_directory = unstarted(
        "filled on a directory",
        json!({ "data": "kept" }),
        Filled,
        in_use,
    );
    let in_memory = unstarted("filled in memory", json!({}), Filled, in_use);

    assert_eq!(on_a_directory, Some(Error::Unstarted(Unstarted::Full)));
    assert_eq!(in_memory, Some(Error::Unstarted(Unstarted::Unrun)));
}

/// A start whose bind the system refuses is a port in use only where the system says so, at the
/// one place the start binds.
///
/// Scenario: starts of `munus serve` in memory, whose space is made, each binding through a
/// system that refuses the bind, saying in turn: the address in use, no permission, an address
/// not available, and something else.
///
/// Expected behavior:
/// - the address in use is `Unstarted::Taken`, refused `port_taken`;
/// - each other is `Unstarted::Unbound`, a fault of the program, as a sandbox that denies every
///   bind gives.
#[test]
fn a_bind_refused_otherwise_than_for_a_port_in_use_is_told_apart_where_the_start_binds() {
    let binds = [in_use, denied, unavailable, other];

    let told: Vec<Option<Error>> = (binds.into_iter().enumerate())
        .map(|(n, bind)| {
            let name = format!("bind refused {n}");
            unstarted(&name, json!({}), MemoryAnchor::new(), bind)
        })
        .collect();

    assert_eq!(
        told.first(),
        Some(&Some(Error::Unstarted(Unstarted::Taken)))
    );
    assert_eq!(
        told.get(1..),
        Some(&[const { Some(Error::Unstarted(Unstarted::Unbound)) }; 3][..])
    );
}

/// A port that another program holds is named by its setting, so that an operator knows which of the
/// two to change; and a start refused for the second holds the first no longer.
///
/// Scenario: a start of `munus serve` in memory whose API's port is free and whose A2A's, the one
/// after it, is in use.
///
/// Expected behavior:
/// - the start does not come to listen, for `Unstarted::TakenA2a`, refused `port_taken` with the
///   detail `setting` of `a2a.port`, where the API's own says `listen.port`;
/// - the port the API had bound is free again.
#[test]
fn a_port_taken_is_named_by_its_setting() {
    let told = unstarted(
        "bind refused beside",
        json!({}),
        MemoryAnchor::new(),
        beside,
    );

    assert_eq!(told, Some(Error::Unstarted(Unstarted::TakenA2a)));
    let setting = |why| {
        let refusal = Error::Unstarted(why).refusal().unwrap();
        refusal.details().get("setting").cloned()
    };
    assert_eq!(
        (setting(Unstarted::TakenA2a), setting(Unstarted::Taken)),
        (Some(json!("a2a.port")), Some(json!("listen.port")))
    );
    let first = FIRST.get().unwrap();
    assert!(Listener::bind(first).is_ok(), "{first} is still held");
}

/// The adapter trusts each issuer as the settings name it, the organisation its tokens must name
/// included, and none where the settings name none.
///
/// Scenario: the settings name a platform's issuer, `https://platform.example`, its keys at
/// `https://platform.example/keys`, its audience `munus-dev`, its prefix `pf` and its
/// organisation `acme`; and a cluster's, `https://oidc.example`, its keys at
/// `https://oidc.example/keys`, its audience `munus-dev`, under `eks`, naming none.
///
/// Expected behavior:
/// - the adapter's issuers are the two, each field as the settings give it, `acme` and none.
#[test]
fn the_adapter_trusts_each_issuer_as_the_settings_name_it() {
    let (platform, cluster) = (
        (
            "https://platform.example",
            "https://platform.example/keys",
            "pf",
            Some("acme"),
        ),
        (
            "https://oidc.example",
            "https://oidc.example/keys",
            "eks",
            None,
        ),
    );
    let named = |(issuer, jwks, prefix, org): (&str, &str, &str, Option<&str>)| {
        cli::serve::settings::Issuer {
            issuer: issuer.to_owned(),
            jwks: jwks.to_owned(),
            audience: "munus-dev".to_owned(),
            prefix: prefix.to_owned(),
            org: org.map(str::to_owned),
        }
    };

    let issuers = trusted(&[named(platform), named(cluster)]);

    let expected =
        |(issuer, jwks, prefix, org): (&str, &str, &str, Option<&str>)| identity_oidc::Issuer {
            issuer: issuer.to_owned(),
            jwks: jwks.to_owned(),
            audience: "munus-dev".to_owned(),
            prefix: prefix.to_owned(),
            org: org.map(str::to_owned),
        };
    assert_eq!(issuers, [expected(platform), expected(cluster)]);
}
