# chartered

The role is declared by the server's settings, `charter.roles`, which alone change it.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

The server applies the roles of its settings' `charter.roles` at each start, as the space's owner, before it listens, and refuses every `rule` that names one of them that the plane would admit, whoever makes it, so that the settings stay the role's one writer, while every server on the store runs them, and a start never undoes a change made since. The act is a `rule` of such a role.

## What to do

Give the act up, and tell the person who runs munus the change the role needs: they change it in `charter.roles` of the server's settings and start the server again, which applies it before it listens.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `role` | The role the act names, which the server's `charter.roles` declares. |

## See also

- `munus describe chartered` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
