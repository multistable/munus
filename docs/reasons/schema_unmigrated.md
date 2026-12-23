# schema_unmigrated

The store's schema holds no store yet, or one older than this `munus` reads.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

The server is started on a schema that `munus migrate` has not made, as a new database's, or one made by hand; or on a store that a release before this one made, which `munus migrate` has not moved forward since this release was installed. A server never migrates its store; `munus migrate` does.

## What to do

Run `munus migrate` with the same settings, `--plan` first to see what it would do, then start again: it makes the store's tables, or moves them forward, under a lock, and changes nothing else.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `holds` | The version of the store the schema holds, or `none` where it holds no store. |
| `reads` | The version of the store this `munus` reads. |

## See also

- `munus describe schema_unmigrated` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
