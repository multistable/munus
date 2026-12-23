# full

The take would take a place at a seat whose places are all held.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `owner`. Whoever holds the power over the rule that refused, which is the scope's owner and, for a role, also the role's declarer; the `fix` says which.

## Causes

Every place of the seat is held: another principal's registration holds the seat, or a prefix over it, or the seat has as many holds as its role allows. The refusal's `holders` names who holds them, as the role's `listed` lets the taker read ([§3.3](../spec/kernel.md#33-six-rules-and-three-sentences)).

## What to do

Give the take up, and tell the person who runs munus who holds the seat; take it again only once a holder releases it or its hold ends.

## Details

A refusal for this reason declares no key, and carries these in its `details`:

| Key | What it holds |
|---|---|
| `holders` | Who holds the seat's places, as the role's `listed` lets the taker read: a list of texts, each a principal for a registration or the agent's seat its taker acted as for a binding, always carried. |

## See also

- `munus describe full` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
