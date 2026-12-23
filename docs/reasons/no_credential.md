# no_credential

The command has no credential for the server it reaches.

Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The command reaches a server by its URL, which takes a credential that an issuer made, not a token from a data directory; `MUNUS_TOKEN` is unset or empty, and the profile names no `credential` command, or there is no profile.

## What to do

Name, as `credential` in the profile, a command that prints a credential for the server, or set `MUNUS_TOKEN` to one; never write the credential itself in the profile or on the line.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe no_credential` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
