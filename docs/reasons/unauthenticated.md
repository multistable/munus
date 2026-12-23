# unauthenticated

The server did not let the call in.

Its code is `unauthenticated`: the caller is not authenticated. A command that meets it ends with exit class 5, unauthenticated.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The call carried no `authorization` header, one not written `Bearer <token>`, or a token the server did not make: another server's, or one from before a restart in memory, which makes a new token.

## What to do

Send the token from the server's `server.ready` line as `authorization: Bearer <token>`, and make the call again.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe unauthenticated` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
