# token_refused

The server did not take the call's token as one that an issuer it trusts made for it.

Its code is `unauthenticated`: the caller is not authenticated. A command that gives it ends with exit class 5, unauthenticated.

## Causes

The call carries no `Bearer` token, or one that is no JWS (`form`); its header names another algorithm than RS256 and ES256, or its `kid` names a key of the other kind (`algorithm`); its claims lack `iss`, `sub`, `aud`, `exp` or `iat`, or hold an `org`, `principal_kind` or `run` that is no text or an empty one, or a platform's names no `principal_kind` of `user`, `operator` and `agent`, or another than its `sub` is written under (`claims`); its `iss` names no issuer of the server's settings (`issuer`), or its `kid` no key that the issuer publishes, or one it began to publish within the last minute, since the server reads an issuer's keys at most once a minute (`key`); its signature is not that key's (`signature`); its `aud` is not the audience the settings require of that issuer (`audience`); it has expired, is not valid yet, or was issued ahead of the server's clock, past a leeway of 30 seconds (`expired`, `early`, `issued`); a platform's `org` is not the organisation the settings require of that issuer (`org`); an agent's asserts no `run`, or a person's or an operator's asserts one (`run`); or the call states another principal in `munus-principal` than its token's (`principal`).

## What to do

Call again with a trusted issuer's new token, of the audience and organisation its settings name, an agent's with its run, as `authorization: Bearer <token>`, stating no other principal; for `key`, wait a minute: keys are read once a minute.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `check` | The check the token failed: `form`, `algorithm`, `claims`, `issuer`, `key`, `signature`, `audience`, `expired`, `early`, `issued`, `org`, `run` or `principal`. |

## See also

- `munus describe token_refused` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
