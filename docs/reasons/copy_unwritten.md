# copy_unwritten

The backup's copy could not be written at the path that `--to` names, and nothing was written there.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

`--to` names a path where a file, a directory or a link already is, as a copy taken before under the same name, since a backup never writes over anything; a directory that is missing, or that this user may not write, or on a volume that keeps no hard links, as some removable and network volumes do, since the copy is linked at `--to` once written; or a volume, or this user's quota on it, that has no room left for the copy, which holds the whole store. Which of the three, `why` says. Nothing was copied, and the store is as it was.

## What to do

Name with `--to` a path where nothing is, in a directory this user may write, on a volume with hard links and room for the store; with `why` `exists`, keep the copy there, or move it away first.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `why` | Why the copy was not written there: `exists`, a file, a directory or a link is at the path; `full`, its volume or this user's quota there has no room left; or `unwritable`, its directory is missing, this user may not write there, or its volume keeps no hard links. |

## See also

- `munus describe copy_unwritten` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
