# store_uncopied

The backup could not read the store that its settings name, and wrote no copy.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

By `why`: `none`, the data directory is missing or holds no store, or the schema on Postgres holds none, and a backup makes no store; `behind`, the store is at a version before the one this release reads, as a store is before an upgrade, and a backup never moves a store forward; `ahead`, a later release wrote the store; `unreadable`, this user may not read the store's file, or it failed as it was read. Nothing was written at `--to`, and the store is as it was.

## What to do

By `why`: `none`, name in `--data` or the settings the store a server serves; `behind` or `ahead`, copy it with the release that serves it, or by hand, its servers stopped; `unreadable`, run as a user able to read it.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `why` | Why the store could not be read for its copy: `none`, there is no store where the settings name it; `behind`, it is at a version before the one this release reads; `ahead`, a later release wrote it; or `unreadable`, this user may not read it, or it failed as it was read. |

## See also

- `munus describe store_uncopied` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
