# era_behind

The store is at an era before its anchor's: a copy of the store taken before its last restore was put back in its place, so the server did not start.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

## Causes

Each restore through the store's own port begins an era, and the next start moves the anchor to it. The store is at an earlier era than its anchor, as the details give them: a copy taken before the last restore was put back by hand, as files or by the database's own tools, and serving it would serve a generation that the restore ended. Nothing was written to the store or to the anchor.

## What to do

Put back the store that stood beside this anchor when it last served, and start again; a copy taken before the last restore comes back only through the store's own restore, never by hand.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `store` | The store's era, as a whole number. |
| `anchor` | The era the anchor holds, the store's at the last restore a start recorded, as a whole number. |

## See also

- `munus describe era_behind` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
