# plan_ended

The apply names a plan that no longer waits.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The plan the `apply` names has passed, has reached its expiry, or was ended at its pass by a check its send failed; `state` says which: `passed`, `expired`, or that check's code. A plan passes once, and a plan cannot be withdrawn: it ends at its expiry where it is not applied ([§5](../spec/kernel.md#5-waiting-and-time), [§8.1](../spec/kernel.md#81-admit)).

## What to do

Give the apply up. Where `state` is `passed`, the plan's send was made already; else make the plan again, once what `state` names is fixed, and apply the digest that its admission answers.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `state` | How the plan stopped waiting: `passed`, `expired`, or the code its pass was refused with. |

## See also

- `munus describe plan_ended` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
