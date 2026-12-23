# anchor_unmatched

The anchor in the start's data directory holds nothing of the space that the store on Postgres has served, so the start cannot tell which revisions the store has issued.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

The volume that held `store.data` was lost, emptied or replaced, or `store.data` names another directory than the one that kept this store's anchor, while the store's schema still holds the steps the space served. The start never makes an anchor beside a store that has served, since it could issue a revision twice.

## What to do

Name in `store.data` the directory that kept this store's anchor, or restore it from its backup; to begin the space anew instead, name an empty schema in `store.schema` and run `munus migrate`.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `space` | The space that the store has served and the anchor holds nothing of. |
| `data` | The data directory that keeps the anchor, as `store.data` names it. |

## See also

- `munus describe anchor_unmatched` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
