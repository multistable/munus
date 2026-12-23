# era_behind

The store is at an era before its anchor's, so the server did not start.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

Each restore through the store's own port begins an era, and the next start moves the anchor to it. The store is at an earlier era than its anchor, as the details give them, for one of two causes: a copy taken before the last restore was put back by hand, as files or by the database's own tools, so that serving it would serve a generation that the restore ended; or the anchor beside the store is not its own, another store's, or one that served before the store was made anew beside it. Nothing of the ledger was written; an anchor that held no generation of the space was given its first before the eras were compared.

## What to do

Put back the store that stood beside this anchor when it last served; where the anchor is not this store's own, put its own in its place, or give a store made anew a data directory of its own.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `store` | The store's era, as a whole number. |
| `anchor` | The era the anchor holds, the store's at the last restore a start recorded, as a whole number. |

## See also

- `munus describe era_behind` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
