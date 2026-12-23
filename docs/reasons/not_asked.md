# not_asked

The answer is made as a seat outside the ask's expected set.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

An `answer` naming an ask is made as a seat that is not in its expected set, nor among the seats its escalation has put it to ([§4.7](../spec/kernel.md#47-to-more-than-one), [§8.1](../spec/kernel.md#81-admit)).

## What to do

Give the act up: only the seats the ask was put to answer it.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe not_asked` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
