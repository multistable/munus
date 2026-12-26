// SPDX-License-Identifier: Apache-2.0
//! The texts of the reasons a server's start gives where it does not come to listen, and of those
//! `munus migrate` shares with it, each named for its reason, so that [`super::causes`] keeps one
//! line for each.

/// What `data_unusable` says.
pub(super) const DATA_UNUSABLE_MESSAGE: &str =
    "The start cannot serve the data directory that `--data` names, as the directory stands.";
/// What `store_unopened` says.
pub(super) const STORE_UNOPENED_MESSAGE: &str = "The start could not open the store or the anchor that its data directory keeps, or make its space there.";
/// What `volume_full` says.
pub(super) const VOLUME_FULL_MESSAGE: &str = "The volume that holds the data directory, or this user's quota on it, has no room left for what the start keeps there.";
/// What `port_taken` says.
pub(super) const PORT_TAKEN_MESSAGE: &str = "The server could not listen at the port that its start names, on `127.0.0.1` or the address that `listen.address` names.";
/// The usual causes of `port_taken`.
pub(super) const PORT_TAKEN: &str = "Another program listens at that port on that address, another `munus serve` among them, as at 7117 when no `--port` is given, or at the port after it, where development serves A2A.";
/// The usual causes of `data_unusable`.
pub(super) const DATA_UNUSABLE: &str = "The path that `--data` or `store.data` names holds something that is not a directory; leads nowhere, as through a file or a link whose target is gone; or holds nothing where no directory can be made. Group or others may write to the directory, or another user owns it. The file that a start locks there, its `token`, or its `lock` where calls are known by issuers' tokens, is a link or not a regular file, belongs to another user, is open to group or others, or cannot be read by this user; or its `token` holds no token. The directory cannot be written, or read where it keeps no such file yet; the path to it cannot be searched; or its volume keeps no hard links. Or the start runs on the system's clock while the store keeps a time ahead of it: in the directory, as one served with `--clock held` may, or, where the store is on Postgres, in its database.";
/// The usual causes of `volume_full`.
pub(super) const VOLUME_FULL: &str = "The disk or the partition that holds the directory has filled, as logs, builds and caches fill one, or this user has used the quota that the system grants it there: a start writes there a draft of its token, even where a token is kept, and a new store with its log and its anchor where none is.";
/// What `store_untrusted` says.
pub(super) const STORE_UNTRUSTED_MESSAGE: &str =
    "The start cannot trust the store's server as the store's address asks.";
/// The usual causes of `store_untrusted`.
pub(super) const STORE_UNTRUSTED: &str = "The address names an `sslmode` other than `verify-full` or `disable`, `verify-full` with no `sslrootcert`, `sslrootcert=system`, or `sslrootcert` with no `sslmode` or with `disable`; it names TLS in the form `key=value`, where the store reads TLS in the form `postgresql://…?sslmode=…` alone; the bundle that `sslrootcert` names is missing, unreadable or holds no certificate; the server was started without TLS; or its certificate was issued by a CA the bundle does not hold, for another host than the address names, or is outside the time it is valid in.";
/// What `store_untrusted` asks.
pub(super) const STORE_UNTRUSTED_FIX: &str = "Address the store as `postgresql://…?sslmode=verify-full&sslrootcert=<bundle>`, `<bundle>` the server's CA certificates; if still refused, give the start up and tell the person who runs the database: the server must speak TLS, with an in-date certificate naming the host.";
/// What `schema_unmigrated` says.
pub(super) const SCHEMA_UNMIGRATED_MESSAGE: &str =
    "The store's schema holds no store yet, or one older than this `munus` reads.";
/// The usual causes of `schema_unmigrated`.
pub(super) const SCHEMA_UNMIGRATED: &str = "The server is started on a schema that `munus migrate` has not made, as a new database's, or one made by hand; or on a store that a release before this one made, which `munus migrate` has not moved forward since this release was installed. A server never migrates its store; `munus migrate` does.";
/// What `schema_unmigrated` asks.
pub(super) const SCHEMA_UNMIGRATED_FIX: &str = "Run `munus migrate` with the same settings, `--plan` first to see what it would do, then start again: it makes the store's tables, or moves them forward, under a lock, and changes nothing else.";
/// What `schema_locked` says.
pub(super) const SCHEMA_LOCKED_MESSAGE: &str =
    "Another migration holds the schema's lock, so this one changed nothing.";
/// The usual causes of `schema_locked`.
pub(super) const SCHEMA_LOCKED: &str = "Two runs of `munus migrate` on the same schema overlap, as when two releases' jobs start at once, or one starts while another still moves a large store; or a migration was killed while a statement of it was in flight, and its lock is let go only once that statement ends, when the server ends its session.";
/// What `schema_locked` asks.
pub(super) const SCHEMA_LOCKED_FIX: &str = "Run the same migration again once the other one ends; a killed migration's lock is let go when the statement it had in flight ends.";
/// What `database_refused` says.
pub(super) const DATABASE_REFUSED_MESSAGE: &str = "The store's database refuses what the start, the migration, the backup or the restore needs of it, or holds what the store does not take.";
/// The usual causes of `database_refused`.
pub(super) const DATABASE_REFUSED: &str = "The server was not reached in time, or refused the user or the password, or the password's file gives none; the server is older than PostgreSQL 16, or runs with `fsync`, `synchronous_commit` or `full_page_writes` set so that a commit may be answered before it is flushed; the database holds no schema of the name given, which the store never makes; the user lacks `USAGE` or `CREATE` on the schema, or a right on a table of the store's there, which the store never grants itself, or, for a restore, does not own the store's tables; the schema holds what is not the store's; or it holds the store at a version this `munus` cannot move forward. A store a later release wrote is refused `store_ahead`.";
/// What `database_refused` asks.
pub(super) const DATABASE_REFUSED_FIX: &str = "Where `cause` says only that the store was unreachable, did not answer or was busy, run the command again once. Else do what `cause` says, or change what it names in the settings, or ask whoever runs the database.";
/// What `settings_refused` says.
pub(super) const SETTINGS_REFUSED_MESSAGE: &str =
    "The start's settings hold a value that its mode does not serve, or that no setting takes.";
/// The usual causes of `settings_refused`.
pub(super) const SETTINGS_REFUSED: &str = "The settings file that `--config` names is missing, unreadable, over its cap of 1 MiB or not TOML, or holds a key that no setting names. A value, in it or in a `MUNUS_*` variable, is not of the kind its setting takes. A store in a directory names no `store.data`, or a store in memory names one. A development server is asked to listen on another address than `127.0.0.1`. A production start is given what development alone serves: a held clock, the store in memory, or development's identity, whose principal each call states. `oidc` names no issuer, or development's identity names one; two issuers share a prefix or an `iss`; or an issuer's keys are at an address in neither `https` nor `http` on `127.0.0.1` or `localhost`, or at one that holds a user or a password. With `oidc`, the owner is no principal `<prefix>:<sub>` that an issuer's token names. `doors.token` names a file this server cannot read, or one that holds no token. Or a production start sets A2A without `a2a.public_url`, or gives A2A the API's own port.";
/// The usual causes of `store_unopened`.
pub(super) const STORE_UNOPENED: &str = "The directory holds a ledger with no anchor, or an anchor that holds the space with no ledger, as when a file was removed or restored alone; a file there is one that this version of `munus` cannot read, or that this user cannot open or lock; or the store failed as the space was made or read.";
/// What `charter_refused` says.
pub(super) const CHARTER_REFUSED_MESSAGE: &str = "A role that the start's `charter.roles` declares could not be made to stand as the charter says, so the server did not start.";
/// The usual causes of `charter_refused`.
pub(super) const CHARTER_REFUSED: &str = "The plane refused the owner's `rule` that the charter makes for the role, by the code `cause` names; the role stands with a field that no `rule` takes back, since a rule leaves each field it does not state as it stands: a role whose seats are its keys, `scope = \"key\"`, keeps that scope whatever a charter's `scope = \"none\"` says, as in a store where a runtime's first take declared the role before the charter named it; or the server could not make the `rule`, which `cause` says: a form it does not build yet, another act under the `rule`'s id, or the store, which a start again may pass.";
/// What `charter_refused` asks.
pub(super) const CHARTER_REFUSED_FIX: &str = "Change the role in `charter.roles` to one the store's role can become, as `scope = \"key\"` for a role that stands with that scope, and start again; or start on a store that never declared the role.";
/// What `limit_refused` says.
pub(super) const LIMIT_REFUSED_MESSAGE: &str = "A guard's line (§6.7) that the start's `charter.limits` sets could not be made to stand as the charter says, so the server did not start.";
/// The usual causes of `limit_refused`.
pub(super) const LIMIT_REFUSED: &str = "The plane refused the owner's `rule` that the charter makes for the line, by the code `cause` names, as `undeclared` for a name that is no line of §6.7, with the nearest names; the line is a line that no owner sets yet: `showings` and `releases` stand at 3 and 12, and nothing enforces the others, by the clock or the spend on wakes; or the server could not make the `rule`, which `cause` says: another act under the `rule`'s id, or the store, which a start again may pass. `munus config check` refuses a name and a value that no line takes before any start.";
/// What `limit_refused` asks.
pub(super) const LIMIT_REFUSED_FIX: &str = "Change the line in `charter.limits` to a line of §6.7 that an owner sets, at a value in its form, or remove it, and start again; `munus config check` says which before a start.";
/// What `anchor_unmatched` says.
pub(super) const ANCHOR_UNMATCHED_MESSAGE: &str = "The anchor in the start's data directory holds nothing of the space that the store on Postgres has served, so the start cannot tell which revisions the store has issued.";
/// The usual causes of `anchor_unmatched`.
pub(super) const ANCHOR_UNMATCHED: &str = "The volume that held `store.data` was lost, emptied or replaced, or `store.data` names another directory than the one that kept this store's anchor, while the store's schema still holds the steps the space served. The start never makes an anchor beside a store that has served, since it could issue a revision twice.";
/// What `anchor_unmatched` asks.
pub(super) const ANCHOR_UNMATCHED_FIX: &str = "Name in `store.data` the directory that kept this store's anchor. Where it is lost, `munus backup` the store, then `munus restore` the copy, which makes the anchor; or begin anew with an empty schema and `munus migrate`.";
/// What `anchor_behind` says.
pub(super) const ANCHOR_BEHIND_MESSAGE: &str = "The store holds entries past what the anchor beside it holds: the anchor is older than the store, so the server did not start.";
/// The usual causes of `anchor_behind`.
pub(super) const ANCHOR_BEHIND: &str = "The anchor beside the store, the file `anchor` of the data directory or of `store.data`, was put back from a copy older than the store's last steps, or is another store's. The store's head, which the details give, is past the anchor's highest revision issued or at a generation past the anchor's, so a start on them could issue a revision twice. Nothing of the ledger or the anchor was written.";
/// What `anchor_behind` asks.
pub(super) const ANCHOR_BEHIND_FIX: &str = "Put back the anchor that stood beside this store when it last served, and start again; never put an anchor back with a copy of the store. After a `munus restore` cut short, plan and apply it again.";
/// What `era_behind` says.
pub(super) const ERA_BEHIND_MESSAGE: &str =
    "The store is at an era before its anchor's, so the server did not start.";
/// The usual causes of `era_behind`.
pub(super) const ERA_BEHIND: &str = "Each restore through the store's own port begins an era, and the next start moves the anchor to it. The store is at an earlier era than its anchor, as the details give them, for one of two causes: a copy taken before the last restore was put back by hand, as files or by the database's own tools, so that serving it would serve a generation that the restore ended; or the anchor beside the store is not its own, another store's, or one that served before the store was made anew beside it. Nothing of the ledger was written; an anchor that held no generation of the space was given its first before the eras were compared.";
/// What `era_behind` asks.
pub(super) const ERA_BEHIND_FIX: &str = "Put back the store that stood beside this anchor when it last served; where the anchor is not this store's own, put its own in its place, or give a store made anew a data directory of its own.";

/// What `store_ahead` says.
pub(super) const STORE_AHEAD_MESSAGE: &str =
    "A later release of munus has written this store, in a form this one does not read.";
/// The usual causes of `store_ahead`.
pub(super) const STORE_AHEAD: &str = "This release was started on a store that a later release served, as after an upgrade and a return to the release before it on the same data directory or database. The store's tables, its anchor or what the plane wrote in them are at a version or a spelling newer than this release reads, which the details name. A store only moves forward.";
/// What `store_ahead` asks.
pub(super) const STORE_AHEAD_FIX: &str = "Leave this store as it is: start the release that wrote it again, the only way when the anchor is ahead; or put back the store from a copy taken before the upgrade with the server stopped, keeping the anchor.";
/// What `copy_unwritten` says.
pub(super) const COPY_UNWRITTEN_MESSAGE: &str = "The backup's copy could not be written at the path that `--to` names, and nothing was written there.";
/// The usual causes of `copy_unwritten`.
pub(super) const COPY_UNWRITTEN: &str = "`--to` names a path where a file, a directory or a link already is, as a copy taken before under the same name, since a backup never writes over anything; a directory that is missing, or that this user may not write, or on a volume that keeps no hard links, as some removable and network volumes do, since the copy is linked at `--to` once written; or a volume, or this user's quota on it, that has no room left for the copy, which holds the whole store. Which of the three, `why` says. Nothing was copied, and the store is as it was.";
/// What `copy_unwritten` asks.
pub(super) const COPY_UNWRITTEN_FIX: &str = "Name with `--to` a path where nothing is, in a directory this user may write, on a volume with hard links and room for the store; with `why` `exists`, keep the copy there, or move it away first.";
/// What `store_uncopied` says.
pub(super) const STORE_UNCOPIED_MESSAGE: &str =
    "The backup could not read the store that its settings name, and wrote no copy.";
/// The usual causes of `store_uncopied`.
pub(super) const STORE_UNCOPIED: &str = "By `why`: `none`, the data directory is missing or holds no store, or the schema on Postgres holds none, and a backup makes no store; `behind`, the store is at a version before the one this release reads, as a store is before an upgrade, and a backup never moves a store forward; `ahead`, a later release wrote the store; `unreadable`, this user may not read the store's file, or it failed as it was read. Nothing was written at `--to`, and the store is as it was.";
/// What `store_uncopied` asks.
pub(super) const STORE_UNCOPIED_FIX: &str = "By `why`: `none`, name in `--data` or the settings the store a server serves; `behind` or `ahead`, copy it with the release that serves it, or by hand, its servers stopped; `unreadable`, run as a user able to read it.";
