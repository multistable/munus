// SPDX-License-Identifier: Apache-2.0
//! The rules a store on Postgres's settings are held to: its address named, and read as the store
//! reads it, through `postgres_address`: each key once, after decoding and case, only keys the
//! store reads, and no password in any form; its TLS named once; a password given in the
//! environment or a file, not both; the settings of a store on Postgres named for one alone; a
//! held clock refused, since the database keeps the store's; and, in production, each address
//! verifying its server against a bundle, never a weaker mode or plain text.

use postgres_address::Unread;

use super::{Mode, Settings, Source};

/// The settings a store on Postgres alone reads.
const POSTGRES: [&str; 7] = [
    "store.url",
    "store.ca",
    "store.password",
    "store.password_file",
    "store.schema",
    "store.pool",
    "store.timeout",
];

/// The settings that name an address of the database.
const ADDRESSES: [&str; 2] = ["store.url", "store.migrate_url"];

/// Returns the first rule the settings break, its setting's path and the change it needs, in the
/// order they are checked.
pub(super) fn broken(settings: &Settings) -> Option<(&'static str, String)> {
    let postgres = settings.text("store.kind") == Some("postgres");
    if !postgres {
        let given = (POSTGRES.iter().chain(&["store.migrate_url"])).find(|path| {
            settings
                .source(path)
                .is_some_and(|source| source != Source::Default)
        });
        return given.map(|path| {
            (
                *path,
                "Remove it, or set `store.kind` to `postgres`: only a store on Postgres reads it."
                    .to_owned(),
            )
        });
    }
    if settings.value("store.url").is_none() {
        return Some((
            "store.url",
            "Name the address of the database, `postgresql://<user>@<host>:<port>/<database>`, or keep the store in memory or in a directory.".to_owned(),
        ));
    }
    for path in ADDRESSES {
        let Some(address) = settings.text(path) else {
            continue;
        };
        if let Some(change) = addressed(settings, address) {
            return Some((path, change));
        }
    }
    if settings.value("store.password").is_some()
        && settings.source("store.password") != Some(Source::Environment)
    {
        return Some((
            "store.password",
            "Give it in `MUNUS_STORE_PASSWORD`, or name its file in `store.password_file`, and remove it here: a password is never written in the settings file.".to_owned(),
        ));
    }
    if settings.value("store.password").is_some() && settings.value("store.password_file").is_some()
    {
        return Some((
            "store.password_file",
            "Name one of `store.password` and `store.password_file`, not both: the store would not know which one the user's password is.".to_owned(),
        ));
    }
    (settings.text("clock") == Some("held")).then(|| {
        (
            "clock",
            "Set it to `system`, or keep the store in memory or in a directory: a store on Postgres keeps the database's clock, which no call moves.".to_owned(),
        )
    })
}

/// Returns the change that `address`, a setting's address of the database, needs, as
/// `postgres_address::read` reads it, the one reading the store makes of it too: none where it
/// reads, holding no password, giving each key once and naming only keys the store reads; names
/// its TLS once; and, in production, verifies its server against a bundle.
fn addressed(settings: &Settings, address: &str) -> Option<String> {
    let read = match postgres_address::read(address) {
        Ok(read) => read,
        Err(Unread::Password) => return Some("Remove the password from the address, and give it in `MUNUS_STORE_PASSWORD` or in the file that `store.password_file` names: an address is said where a password must not be.".to_owned()),
        Err(Unread::Twice(key)) => return Some(format!("Give `{key}` once in the address: it is given twice, after decoding and case, and each key is read once.")),
        Err(Unread::Unknown(key)) => return Some(format!("Remove `{key}` from the address: the store reads no such key.")),
        Err(Unread::Malformed(_)) => return Some("Write the address `postgresql://<user>@<host>:<port>/<database>`, each key of its query `key=value` once: as given, it does not read.".to_owned()),
    };
    let (mode, bundle) = (read.get("sslmode"), read.get("sslrootcert"));
    let ca = settings.value("store.ca").is_some();
    if ca && (mode.is_some() || bundle.is_some()) {
        return Some("Name the server's CA bundle once: in `store.ca`, or in the address's `sslrootcert` beside `sslmode=verify-full`, not both.".to_owned());
    }
    let verified = ca || (mode == Some("verify-full") && bundle.is_some());
    (settings.mode() == Mode::Production && !verified).then(|| {
        "Name the server's CA bundle in `store.ca`, or `sslmode=verify-full&sslrootcert=<bundle>` in the address: production speaks to its database over TLS alone, its server verified, since what crosses a network in plain text can be read and changed on the way.".to_owned()
    })
}
