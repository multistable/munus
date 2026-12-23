# foreign_host

The call named a host other than `127.0.0.1` or `localhost`.

Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The call named no host, or came through another name for this machine, as a web page's own name does once its address is rebound here, or through a proxy that rewrote `Host`.

## What to do

Call the server at `127.0.0.1` or `localhost`, on the port that its `server.ready` line gives.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe foreign_host` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
