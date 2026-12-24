# store_unrestored

The restore could not read or write the store or the anchor that `--data` names, and did not finish.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

By `why`: `behind`, the store is at a version this release does not open; `locked`, a start of this store holds the directory's lock; `unreadable` or `unwritten`, this user cannot open, read or write them; `full`, the volume has no room.

## What to do

By `why`: `behind`, stop every server on it, move `ledger`, `ledger-wal` and `ledger-shm` out of `--data`, keeping them; `locked`, wait for that start; `unreadable` or `unwritten`, run as the directory's owner; `full`, free room. Then plan again.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `why` | Why the store or the anchor could not be read or written: `behind`, the store is at a version before the one this release opens; `locked`, a start holds the directory's lock; `unreadable` or `unwritten`, this user cannot open, read or write them; or `full`, their volume has no room left. |

## See also

- `munus describe store_unrestored` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
