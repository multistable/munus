# database_refused

The store's database refuses what the start, the migration, the backup or the restore needs of it, or holds what the store does not take.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

The server was not reached in time, or refused the user or the password, or the password's file gives none; the server is older than PostgreSQL 16, or runs with `fsync`, `synchronous_commit` or `full_page_writes` set so that a commit may be answered before it is flushed; the database holds no schema of the name given, which the store never makes; the user lacks `USAGE` or `CREATE` on the schema, or a right on a table of the store's there, which the store never grants itself, or, for a restore, does not own the store's tables; the schema holds what is not the store's; or it holds the store at a version this `munus` cannot move forward. A store a later release wrote is refused `store_ahead`.

## What to do

Where `cause` says only that the store was unreachable, did not answer or was busy, run the command again once. Else do what `cause` says, or change what it names in the settings, or ask whoever runs the database.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `cause` | What the store found, in words: the server, its settings, the schema, the user's rights or the password. |

## See also

- `munus describe database_refused` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
