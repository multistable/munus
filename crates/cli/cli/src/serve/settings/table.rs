// SPDX-License-Identifier: Apache-2.0
//! The settings' one table, [`SETTINGS`]: each setting's path, the kind of value it takes, its
//! default and production's own where it differs, the variable that sets it and the option of
//! the line that sets it. Reading, checking, showing, the schema and the reference page all read
//! this table, so no setting can be known to one of them and not to another.

pub use super::kind::{ISSUER, ISSUERS, Kind};
use crate::describe::told::Told;

/// How the line sets a setting: by no option, by an option that takes its value, or by an option
/// whose presence gives it one value, as `--data` gives the store's kind `directory`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// No option of the line sets it.
    None,
    /// The option of this name takes its value.
    Takes(&'static str),
    /// The option of this name, given any value, gives it this one.
    Implied(&'static str, &'static str),
}

/// One setting: its path, the kind of value it takes, its default and production's own, the
/// variable and the option that set it, and what it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    /// Its path, as the file nests it and a refusal names it: `listen.port`.
    pub path: &'static str,
    /// The kind of value it takes.
    pub kind: Kind,
    /// Its default, as a variable writes it, or none where it has no value unless one is given.
    pub default: Option<&'static str>,
    /// Production's own default, where it differs from [`Setting::default`].
    pub production: Option<&'static str>,
    /// The variable that sets it.
    pub variable: &'static str,
    /// How the line sets it.
    pub line: Line,
    /// What it says, as the schema and the reference page give it.
    pub about: &'static str,
}

/// The words of `mode`, each with what it says, in the words of the setting's own sentence.
pub const MODES: &[Told] = &[
    ("development", "The server runs on this machine alone."),
    (
        "production",
        "The server listens where `listen.address` says and knows each call's principal from an issuer's token alone.",
    ),
];

/// The words of `clock`, each with what it says, in the words of the setting's own sentence.
pub const CLOCKS: &[Told] = &[
    (
        "system",
        "The server takes its time from the system's clock.",
    ),
    (
        "held",
        "The server takes its time from a clock that only a call moves, which development alone allows.",
    ),
];

/// The words of `store.kind`, each with what it says, in the words of the setting's own sentence.
pub const STORES: &[Told] = &[
    (
        "memory",
        "What is served is kept in memory, lost at a stop, which development alone allows.",
    ),
    (
        "directory",
        "What is served is kept in the directory that `store.data` names.",
    ),
    (
        "postgres",
        "What is served is kept on Postgres, in the schema `store.schema` of the database `store.url` names, beside the anchor that `store.data` keeps.",
    ),
];

/// The words of `identity.kind`, each with what it says, in the words of the setting's own
/// sentence.
pub const IDENTITIES: &[Told] = &[
    (
        "development",
        "A call's principal is the one it states, believed, with the development token, which development alone allows.",
    ),
    (
        "oidc",
        "A call's principal is known from a token that an issuer of `identity.issuers` signed, its principal `<prefix>:<sub>`.",
    ),
];

/// The one address development listens on.
pub const LOOPBACK: &str = "127.0.0.1";

/// Every setting, in the order the reference page and `munus config show` give them, and the
/// order a start checks them in.
pub const SETTINGS: [Setting; 28] = [
    Setting {
        path: "mode",
        kind: Kind::Word(MODES),
        default: Some("development"),
        production: None,
        variable: "MUNUS_MODE",
        line: Line::Takes("mode"),
        about: "How the server runs: `development`, on this machine alone; or `production`, which listens where `listen.address` says and knows each call's principal from an issuer's token alone.",
    },
    Setting {
        path: "listen.address",
        kind: Kind::Address,
        default: Some(LOOPBACK),
        production: Some("0.0.0.0"),
        variable: "MUNUS_LISTEN_ADDRESS",
        line: Line::None,
        about: "The IPv4 address the server listens on. Development listens on `127.0.0.1` alone, which no other machine reaches.",
    },
    Setting {
        path: "listen.port",
        kind: Kind::Port,
        default: Some("7117"),
        production: None,
        variable: "MUNUS_LISTEN_PORT",
        line: Line::Takes("port"),
        about: "The port the server listens on; `0` lets the system choose one, which `server.ready` gives.",
    },
    Setting {
        path: "listen.drain",
        kind: Kind::Between(0, 120),
        default: Some("0"),
        production: Some("5"),
        variable: "MUNUS_LISTEN_DRAIN",
        line: Line::None,
        about: "How many seconds a server stopped by `SIGTERM`, or one that ends itself on finding its store put back under it, serves on, its `/readyz` failing, so that whoever sends it calls stops first; a call it holds, a wait or a held A2A send, is answered at the signal as it then stands, and one that would be held, made after it, is refused `busy` until the drain is over; then it accepts no more, and lets each other call in flight end within ten seconds. `SIGINT` stops at once a server that is not draining.",
    },
    Setting {
        path: "space",
        kind: Kind::Name,
        default: Some("dev"),
        production: None,
        variable: "MUNUS_SPACE",
        line: Line::Takes("space"),
        about: "The one space served.",
    },
    Setting {
        path: "owner",
        kind: Kind::Name,
        default: Some("owner"),
        production: None,
        variable: "MUNUS_OWNER",
        line: Line::Takes("owner"),
        about: "The principal who owns the space; with `oidc`, one that an issuer's token names, `<prefix>:<sub>`. Where the settings declare no role, naming another can open the space: a role that the former owner declared no longer closes it, and one that the new owner declared does.",
    },
    Setting {
        path: "clock",
        kind: Kind::Word(CLOCKS),
        default: Some("system"),
        production: None,
        variable: "MUNUS_CLOCK",
        line: Line::Takes("clock"),
        about: "What the server takes its time from: the system's clock, or `held`, one that only a call moves, which development alone allows.",
    },
    Setting {
        path: "store.kind",
        kind: Kind::Word(STORES),
        default: Some("memory"),
        production: None,
        variable: "MUNUS_STORE_KIND",
        line: Line::Implied("data", "directory"),
        about: "Where what is served is kept: in `memory`, lost at a stop, which development alone allows; in the `directory` that `store.data` names; or on `postgres`, in the schema `store.schema` of the database `store.url` names, beside the anchor that `store.data` keeps. The line's `--data` sets it to `directory`.",
    },
    Setting {
        path: "store.data",
        kind: Kind::Directory,
        default: None,
        production: None,
        variable: "MUNUS_STORE_DATA",
        line: Line::Takes("data"),
        about: "The directory that keeps the store, or beside a store on Postgres its anchor, and the development token, or the start's lock where calls are known by issuers' tokens, made when it is missing; named where `store.kind` is `directory` or `postgres`, and only there.",
    },
    Setting {
        path: "store.url",
        kind: Kind::Database,
        default: None,
        production: None,
        variable: "MUNUS_STORE_URL",
        line: Line::None,
        about: "The address of the database a store on Postgres is kept in, `postgresql://<user>@<host>:<port>/<database>`, with no password in any form, and with its TLS in its query, `sslmode=verify-full&sslrootcert=<bundle>`, where `store.ca` names no bundle; each key given once, after decoding and case, and only keys the store reads; production refuses one that does not verify its server against a bundle. Named where `store.kind` is `postgres`, and only there.",
    },
    Setting {
        path: "store.ca",
        kind: Kind::File,
        default: None,
        production: None,
        variable: "MUNUS_STORE_CA",
        line: Line::None,
        about: "The CA bundle, PEM, that the server's certificate is verified against, its roots alone: the store then speaks TLS as `verify-full`, as if the address named `sslmode=verify-full&sslrootcert=` with it, which it must then not name itself.",
    },
    Setting {
        path: "store.password",
        kind: Kind::Secret,
        default: None,
        production: None,
        variable: "MUNUS_STORE_PASSWORD",
        line: Line::None,
        about: "The password of the user the address names, given in the environment alone, never in a file or on the line, and never shown: `munus config show` and the start say only that it is set.",
    },
    Setting {
        path: "store.password_file",
        kind: Kind::SecretFile,
        default: None,
        production: None,
        variable: "MUNUS_STORE_PASSWORD_FILE",
        line: Line::None,
        about: "The file that holds the password, read again at each new connection, so that a password rotated there needs no restart; named in place of `store.password`.",
    },
    Setting {
        path: "store.schema",
        kind: Kind::Name,
        default: Some("munus"),
        production: None,
        variable: "MUNUS_STORE_SCHEMA",
        line: Line::None,
        about: "The schema the store is kept in, which the database holds and the store never makes: `munus migrate` makes the store's tables there.",
    },
    Setting {
        path: "store.pool",
        kind: Kind::Between(1, 64),
        default: Some("8"),
        production: None,
        variable: "MUNUS_STORE_POOL",
        line: Line::None,
        about: "How many connections the server holds to the database for its calls, beside one for its courier's loop.",
    },
    Setting {
        path: "store.timeout",
        kind: Kind::Between(1, 300),
        default: Some("10"),
        production: None,
        variable: "MUNUS_STORE_TIMEOUT",
        line: Line::None,
        about: "How many seconds a connection to the database is waited for, its settings and the store's version read back, before the start or the call that asked for it is refused.",
    },
    Setting {
        path: "store.migrate_url",
        kind: Kind::Database,
        default: None,
        production: None,
        variable: "MUNUS_STORE_MIGRATE_URL",
        line: Line::None,
        about: "The address `munus migrate` and `munus restore` use: one that names the role that owns the store's tables, and the database's own where `store.url` goes through a pooler, since a migration holds a lock of its session's; `store.url` where it names none. Held to the same rules as `store.url`.",
    },
    Setting {
        path: "identity.kind",
        kind: Kind::Word(IDENTITIES),
        default: Some("development"),
        production: None,
        variable: "MUNUS_IDENTITY_KIND",
        line: Line::None,
        about: "How a call's principal is known: `development`, the principal each call states, believed, with the development token, which development alone allows; or `oidc`, from a token that an issuer of `identity.issuers` signed, its principal `<prefix>:<sub>`.",
    },
    Setting {
        path: "identity.issuers",
        kind: Kind::Issuers,
        default: None,
        production: None,
        variable: "MUNUS_IDENTITY_ISSUERS",
        line: Line::None,
        about: "The issuers whose tokens `oidc` takes, named there and only there, in the file as `[[identity.issuers]]` tables, or the variable as a JSON list of them: each its `iss`, exactly; `jwks`, the address of its keys, `https`, or `http` on `127.0.0.1` or `localhost`; the `audience` its tokens must name; the `prefix` its subjects are named under, of its own; and, for a platform's issuer, which mints the plane's token for people, operators and runs, `org`, the organisation its tokens must name, the space's. A workload's issuer names none, and its tokens assert no run.",
    },
    Setting {
        path: "doors.allow",
        kind: Kind::Ranges,
        default: Some(r#"["127.0.0.1"]"#),
        production: Some("[]"),
        variable: "MUNUS_DOORS_ALLOW",
        line: Line::None,
        about: "The addresses that are not public which a door's bell may reach, beside every public one: in the file a list of addresses and ranges in CIDR, in the variable the same list as JSON. A bell is rung in `http` only at an address of this machine or of a private network that this names, and at any other over `https` alone, whatever range holds it: naming NAT64's prefix lets its doors be rung over `https`, never `http`. Development allows this machine's `127.0.0.1`; production none, so a door inside its network is named here, as `10.0.0.0/8`. A cloud's metadata services are never reached, whatever this names.",
    },
    Setting {
        path: "doors.token",
        kind: Kind::SecretFile,
        default: None,
        production: None,
        variable: "MUNUS_DOORS_TOKEN",
        line: Line::None,
        about: "The file of the workload's token that each bell carries as `authorization: Bearer`, read again at every bell, as a projected token is rotated; with none, a bell carries no token. A start is refused where the file cannot be read or holds no token.",
    },
    Setting {
        path: "charter.roles",
        kind: Kind::Roles,
        default: None,
        production: None,
        variable: "MUNUS_CHARTER_ROLES",
        line: Line::None,
        about: "The roles the space's owner declares through the settings, in the file as `[[charter.roles]]` tables, or the variable as a JSON list of them, each naming all five of a role's fields: `name`; `match`; `lease`; `scope`; and `eligible`, `any` or the principals it admits. At each start, before it listens, the server reads the roles its store holds and makes, as the space's owner, the `rule` of each one here that it lacks or holds otherwise, its id carrying the charter's digest; a role the store holds and this leaves out is told to the log, and kept. A start where a role cannot be made to stand as this says is refused, and the server refuses every `rule` of a role named here that the plane would admit: these settings are its one writer while every server on the store runs them, as the chart's one server does; a server started on the store without them refuses none. While there is one here, no start at this server declares a role. With none, no role is declared at a start, and where the space's owner has declared none, a principal that has declared none may declare one by `register`.",
    },
    Setting {
        path: "charter.limits",
        kind: Kind::Limits,
        default: None,
        production: None,
        variable: "MUNUS_CHARTER_LIMITS",
        line: Line::None,
        about: "The lines of §6.7 that the space's owner sets through the settings, in the file as a `[charter.limits]` table, or the variable as a JSON object, from a line's name to its value in the line's form: a count, `20`; a count in a window, `30/1h`; a length, `24h`; or a share, `1/2`, as the settings' page lists each line with its form and its default. At each start, before it listens, the server reads the owner's lines its store holds and makes, as the space's owner, the `rule` of each line here that it lacks or holds at another value, its id carrying the charter's digest; a line the store holds that this leaves out is told to the log, and kept: it goes back to its default only where a value here says so. Where the start could not read those lines, it serves all the same and the log says so, `charter.unread`, naming none: the next start names them. A start where a line cannot be made to stand is refused, and the server refuses every `rule` that sets a line named here, as it does a role of `charter.roles`. A name that is no line an owner sets and a value of another form than its line's are refused by `munus config check`, and so is a line that no owner sets yet: `showings` and `releases` stand at 3 and 12, and nothing enforces the others, by the clock or the spend on wakes. A send to a list is bounded by `burst` and `rate` as well as by `selections`, each address counted as a send of its own. On Postgres its reads are one round trip each, about seven for each address: a list of 1,000 lands in a second or two, and a list near the default `selections` does not land within the time the shipped clients wait, 30 seconds for a call of the command line and 10 for Python's client. Two servers started on one store with different `charter.limits` each make their own lines stand at their start, so the last to start wins, and each refuses a `rule` of its own lines alone: run every server on a store with the same settings. With none, every line stands at its default, or where an owner's `rule` set it.",
    },
    Setting {
        path: "a2a.port",
        kind: Kind::Port,
        default: None,
        production: Some("7118"),
        variable: "MUNUS_A2A_PORT",
        line: Line::None,
        about: "The port A2A is served on, at `listen.address`, and never the API's. In development it is the one after `listen.port` where none is given, `7118` after `7117`, and one the system chooses where `listen.port` is `0` or has none after it, or where the one after it is taken; `server.ready` gives it. Where a setting names it, or in production, a port that is taken stops the start, `port_taken`.",
    },
    Setting {
        path: "a2a.public_url",
        kind: Kind::Url,
        default: None,
        production: None,
        variable: "MUNUS_A2A_PUBLIC_URL",
        line: Line::None,
        about: "The address clients call A2A at, which every agent's card names and its URL begins with, `<address>/a2a/<space>/<role>/<key>`. Production serves A2A only where this is named. Development serves it always, at `http://127.0.0.1:<port>` where none is named.",
    },
    Setting {
        path: "a2a.callers",
        kind: Kind::Callers,
        default: None,
        production: None,
        variable: "MUNUS_A2A_CALLERS",
        line: Line::None,
        about: "The address each principal acts as when it calls an agent over A2A, in the file as `[a2a.callers]`, `\"<principal>\" = \"<role>/<key>\"`, or the variable as a JSON object. In production a principal not named here is refused, and the log says who it was, `caller.unseated`; in development it acts as `a2a/<principal>`.",
    },
    Setting {
        path: "a2a.root",
        kind: Kind::Seat,
        default: None,
        production: None,
        variable: "MUNUS_A2A_ROOT",
        line: Line::None,
        about: "The address whose card the host's own root gives, at `/.well-known/agent-card.json`, for a client that is given a host alone; with none, the root gives no card.",
    },
    Setting {
        path: "a2a.public_cards",
        kind: Kind::Truth,
        default: Some("true"),
        production: Some("false"),
        variable: "MUNUS_A2A_PUBLIC_CARDS",
        line: Line::None,
        about: "Whether anyone reads an agent's card, with no credential; where `false`, only a caller that is let in.",
    },
];

/// Returns the setting at `path`, or none where no setting is there.
#[must_use]
pub fn setting(path: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|setting| setting.path == path)
}

/// Returns the tables that hold settings, as a file nests them: `listen`, `store`, `identity`.
#[must_use]
pub fn tables() -> Vec<&'static str> {
    let mut tables: Vec<&str> = Vec::new();
    for table in SETTINGS
        .iter()
        .filter_map(|setting| setting.path.split_once('.').map(|(table, _)| table))
    {
        if !tables.contains(&table) {
            tables.push(table);
        }
    }
    tables
}
