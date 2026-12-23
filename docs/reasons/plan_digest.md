# plan_digest

The apply names no plan its author made as the seat it acts as.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

An `apply` names a plan by its digest, and the seat it acts as made no plan under that digest, or another principal made it: a plan is applied only by its author, as the seat it made it as, and an author learns nothing of another's plans ([§5](../spec/kernel.md#5-waiting-and-time), [§8.1](../spec/kernel.md#81-admit)).

## What to do

Give the apply up, and read the digest the plan's admission answered; apply only a digest that answer gave, as the seat that made the plan.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe plan_digest` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
