# token_refused

The server did not take the call's token as one that an issuer it trusts made for it.

Its code is `unauthenticated`: the caller is not authenticated. A command that meets it ends with exit class 5, unauthenticated.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The detail `check` names the check that failed. `form`: the call carries no `Bearer` token, or one that is not a JWS. `algorithm`: its header names an algorithm other than RS256 or ES256, or its `kid` names a key of the other kind. `claims`: it lacks `iss`, `sub`, `aud`, `exp` or `iat`; an `org`, `principal_kind` or `run` is not text or is empty; or a platform's token names no `principal_kind` of `user`, `operator` or `agent`, or one other than its `sub` is written under. `issuer`: its `iss` names no issuer of the server's settings. `key`: its `kid` names no key that the issuer publishes, or one first published within the last minute, since the server reads an issuer's keys at most once a minute. `signature`: its signature is not that key's. `audience`: its `aud` is not the audience the settings require of that issuer. `expired`, `early` and `issued`: it has expired, is not valid yet, or was issued ahead of the server's clock, past a leeway of 30 seconds. `org`: a platform's `org` is not the organisation the settings require of that issuer. `run`: an agent's token asserts no `run`, or a person's or an operator's asserts one. `principal`: the call states another principal in `munus-principal` than its token's.

## What to do

Get a new token from an issuer the server trusts, for the audience and organisation its settings name, naming an agent's run. Send it as `authorization: Bearer <token>`, stating no other principal. Where `check` is `key`, wait a minute first.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `check` | The check the token failed: `form`, `algorithm`, `claims`, `issuer`, `key`, `signature`, `audience`, `expired`, `early`, `issued`, `org`, `run` or `principal`. |

## See also

- `munus describe token_refused` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
