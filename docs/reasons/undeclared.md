# undeclared

The act names a role, or a seat of one, that the space does not declare.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `owner`. Whoever holds the power over the rule that refused, which is the scope's owner and, for a role, also the role's declarer; the `fix` says which.

## Causes

A `take` or an `assign` names a seat of a role that nobody has declared, as a start whose `--role` names a new role where the space's owner has declared the roles, or where the starter has declared one already; a `send`, an `ask` or an addition to an ask names a seat of such a role, as a role at which no agent has started yet, or a bare name; or a `rule`'s limit names a line that is not one of [§6.7](../spec/kernel.md#67-the-default-guards). The name may be mistyped: the refusal's `nearest`, a list beside the keys it declares, names the declared names nearest it, nearest first, and is empty where none is near.

## What to do

Where the owner declared none, a principal with none starts at it. Else tell the person who runs munus: the owner declares it, `charter.roles` or `munus rule <role> --eligible any --scope key` (`--port`, `--data` or `--server`). Never act under `nearest`.

## Details

A refusal for this reason declares no key, and carries these in its `details`:

| Key | What it holds |
|---|---|
| `nearest` | The declared names nearest the one the act named, nearest first: a list of texts, always carried, and empty where none is near. |
| `address` | The first address of a send whose role the space does not declare, in the order the send states its addresses, as `<role>/<key>`: a text, carried for a send, and left out for any other act. |

## See also

- `munus describe undeclared` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
