# no_server

No server is named for the command to reach.

Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The line gives neither `--data`, for a development server on this machine, nor `--server`; `MUNUS_SERVER` is unset or empty; and the profile names no `server`, or there is no profile where `munus config show` looks for it.

## What to do

Name the server's URL with `--server`, with `MUNUS_SERVER`, or as `server` in the profile; or name a development server's data directory with `--data`.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe no_server` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
