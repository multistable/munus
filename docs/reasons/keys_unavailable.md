# keys_unavailable

The keys of the token's issuer could not be read, so the server could not check the call's token.

Its code is `transient`: the command could not finish, and the same call may succeed later. Where `code` is `transient`, the call is made again first, as its `fix` says, and `answers` says whom to tell if it keeps failing. A command that meets it ends with exit class 7, transient.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

The address that the server's settings pin for the issuer's keys did not answer within five seconds, answered another status than 200 or a redirect, or gave no key set of at most 64 KiB; and the server has read no keys there since it started, or the last it read are an hour old. It reads them again at most once a minute.

## What to do

Make the same call again after a minute, unchanged; if it is refused again, tell the person who runs the server that it cannot read the keys of the issuer that `issuer` names.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `issuer` | The `iss` of the issuer whose keys could not be read, as the server's settings name it. |

## See also

- `munus describe keys_unavailable` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
