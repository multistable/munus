# capacity_ended

The act names a capacity, a hold or a grant, that has ended or is not its author's.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `owner`. Whoever holds the power over the rule that refused, which is the scope's owner and, for a role, also the role's declarer; the `fix` says which.

## Causes

The capacity the act is made in has ended, names nothing, or is not held by its author at the seat it acts as; a grant made in the capacity of a grant whose grantee is not its author is refused so too ([§2](../spec/kernel.md#2-who-acts), [§8.1](../spec/kernel.md#81-admit)). The refusal's `nearest` names the capacities its author holds there, nearest first, and is empty where none is near.

## What to do

Give the act up, and tell the person who runs munus the capacity it named. Never make the act again in a capacity `nearest` lists: a near one is a guess, and acting in it uses power never given.

## Details

A refusal for this reason declares no key, and carries these in its `details`:

| Key | What it holds |
|---|---|
| `nearest` | The capacities its author holds at the seat it acts as, nearest the one named first: a list of texts, always carried, and empty where none is near. |

## See also

- `munus describe capacity_ended` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
