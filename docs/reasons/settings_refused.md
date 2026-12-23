# settings_refused

The start's settings hold a value that its mode does not serve, or that no setting takes.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

The settings file that `--config` names is missing, unreadable, over its cap of 1 MiB or not TOML, or holds a key that no setting names. A value, in it or in a `MUNUS_*` variable, is not of the kind its setting takes. A store in a directory names no `store.data`, or a store in memory names one. A development server is asked to listen on another address than `127.0.0.1`. A production start is given what development alone serves: a held clock, the store in memory, or development's identity, whose principal each call states. `oidc` names no issuer, or development's identity names one; two issuers share a prefix or an `iss`; or an issuer's keys are at an address in neither `https` nor `http` on `127.0.0.1` or `localhost`, or at one that holds a user or a password. With `oidc`, the owner is no principal `<prefix>:<sub>` that an issuer's token names. `doors.token` names a file this server cannot read, or one that holds no token. Or a production start sets A2A without `a2a.public_url`, or gives A2A the API's own port.

## What to do

Give the start up, and tell the person who runs the server which setting is refused and the change its details name; `munus config show` gives each setting and where its value came from.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `setting` | The refused setting's path, as `listen.address`, or `config` for the file that `--config` names. |
| `source` | Where its value came from: `default`, `mode`, `file`, `environment` or `flag`. |
| `change` | The change that the setting needs. |

## See also

- `munus describe settings_refused` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
