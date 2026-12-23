# over_budget

The send would give more than is left of the budget it draws on.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The sum of the budgets a send gives its tasks on a meter is more than is left of the nearest budget above it on that meter; the refusal's `left` says what is left ([§1.5](../spec/kernel.md#15-meters)).

## What to do

Make the act again giving no more than `left`; or tell the person who runs munus that the work needs more budget.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `left` | What is left of the nearest budget above the send, on the meter its sum would pass, as a whole number. |

## See also

- `munus describe over_budget` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
