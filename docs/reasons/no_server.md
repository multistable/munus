# no_server

No server is found for the command to reach.

Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The line gives neither `--data` nor `--server`, and no token is kept for the port it looks at: the line's `--port`; or, with none, port 7117, where `MUNUS_SERVER` is unset or empty and the profile names no `server`, or there is no profile where `munus config show` looks for it. A development server with no data directory keeps its token in this user's state directory as it starts, unless its port was given as `0`, an issuer names its callers, or the token could not be kept; a server started at that address since with a data directory removes it.

## What to do

Name the server's URL by `--server`, or, with no `--port`, `MUNUS_SERVER` or the profile's `server`; or one on this machine by `--port`, with `--data <data>` where it has one; else start one at a free port: `munus serve --port <port>`.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe no_server` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
