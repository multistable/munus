# timed_out

The command did not finish within the time that its leaf allows.

Its code is `transient`: the command could not finish, and the same call may succeed later. Where `code` is `transient`, the call is made again first, as its `fix` says, and `answers` says whom to tell if it keeps failing. A command that meets it ends with exit class 7, transient.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The plane, or a part of it that the command waits on, answered slowly, or the work asked for takes longer than the leaf's `timeout_seconds`.

## What to do

Run the same command again: the next actions give it, as it was called.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe timed_out` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
