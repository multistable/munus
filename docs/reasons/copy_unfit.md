# copy_unfit

The file that `--from` names is no backup this store can put back, and nothing was restored.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

By `why`: `other_kind`, it is no backup of this store's kind: the other adapter's, an export or another file; `other_release`, on a directory's store, an image at another schema version than this release reads, as `holds` and `reads` say; `time_ahead`, its time is past this machine's clock, and a restore keeps the later time.

## What to do

By `why`: `other_kind`, name a copy `munus backup` took of this kind of store; `other_release`, restore it with the release that reads `holds`; `time_ahead`, set this clock right, or wait until the copy's time, or name an older copy.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `why` | Why the file cannot be put back: `other_kind`, it is no backup of this store's kind; `other_release`, it is an image at another schema version than this release reads; or `time_ahead`, its time is past this machine's clock. |

It also carries, beyond the keys it declares:

| Key | What it holds |
|---|---|
| `holds` | The schema version of the copy's image, such as `12`: a whole number as a text, carried where `why` is `other_release`, and left out otherwise. |
| `reads` | The schema version this release reads, such as `13`: a whole number as a text, carried where `why` is `other_release`, and left out otherwise. |
| `copy` | The copy's time, the latest instant of the ledger's time it holds, in seconds: a whole number as a text, carried where `why` is `time_ahead`, and left out otherwise. |
| `now` | This machine's clock as the restore read it, in seconds: a whole number as a text, carried where `why` is `time_ahead`, and left out otherwise. |

## See also

- `munus describe copy_unfit` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
