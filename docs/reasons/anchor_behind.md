# anchor_behind

The store holds entries past what the anchor beside it holds: the anchor is older than the store, so the server did not start.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

The anchor beside the store, the file `anchor` of the data directory or of `store.data`, was put back from a copy older than the store's last steps, or is another store's. The store's head, which the details give, is past the anchor's highest revision issued or at a generation past the anchor's, so a start on them could issue a revision twice. Nothing of the ledger or the anchor was written.

## What to do

Put back the anchor that stood beside this store when it last served, and start again; never put an anchor back with a copy of the store. After a `munus restore` cut short, plan and apply it again.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `space` | The space whose head is past what the anchor holds. |
| `head_generation` | The generation of the space's head in the store, as a whole number. |
| `head_revision` | The revision of the space's head in the store, as a whole number. |
| `anchor_generation` | The space's generation that the anchor holds, as a whole number. |
| `anchor_issued` | The space's highest revision issued that the anchor holds, as a whole number; 0 where it holds none. |

## See also

- `munus describe anchor_behind` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
