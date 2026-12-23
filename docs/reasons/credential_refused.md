# credential_refused

The server did not take the credential that the command sent.

Its code is `unauthenticated`: the caller is not authenticated. A command that meets it ends with exit class 5, unauthenticated.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The credential has expired, or was made for another server: by an issuer, for an audience or for an organisation that the server's settings do not trust. One that the profile's `credential` command printed was got again once, at the server's first refusal, and refused again.

## What to do

Where `source` names a command, sign in again through it; where it is `MUNUS_TOKEN`, set a new credential there. Then call again; if refused again, tell whoever runs the server which issuer made the credential.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `source` | Where the credential came from: the program of the profile's `credential` command, as the profile names it, or `MUNUS_TOKEN`; never the credential. |

## See also

- `munus describe credential_refused` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
