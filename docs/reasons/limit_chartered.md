# limit_chartered

The guard's line ([§6.7](../spec/kernel.md#67-the-default-guards)) is set by the server's settings, `charter.limits`, which alone change it.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

The server applies the lines of its settings' `charter.limits` at each start, as the space's owner, before it listens, and refuses every `rule` that sets one of them that the plane would admit, whoever makes it, so that the settings stay the line's one writer, while every server on the store runs them, and a start never undoes a change made since. The act is a `rule` that sets such a line; a line the settings leave out is set by hand.

## What to do

Give the act up, and tell the person who runs munus the value the line needs: they change it in `charter.limits` of the server's settings and start the server again, which applies it before it listens.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `line` | The line of [§6.7](../spec/kernel.md#67-the-default-guards) the act sets, which the server's `charter.limits` sets. |

## See also

- `munus describe limit_chartered` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
