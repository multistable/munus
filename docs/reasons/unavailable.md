# unavailable

The plane's store did not answer, and what was asked may or may not have been done.

Its code is `transient`: the command could not finish, and the same call may succeed later. Where `code` is `transient`, the call is made again first, as its `fix` says, and `answers` says whom to tell if it keeps failing. A command that meets it ends with exit class 7, transient.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

The store was busy or stopped, the answer to a commit was lost, or the server was stopping.

## What to do

Make the same call again, unchanged, after a pause: an act sent again under its id is answered as it was recorded.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe unavailable` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
