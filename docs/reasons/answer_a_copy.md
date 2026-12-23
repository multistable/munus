# answer_a_copy

The answer names a set of copies, which no answer completes.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

An `answer` names a set that a send of several copies opened, not an ask: a set of copies has no expected set, and each copy ends as a task does ([§4.7](../spec/kernel.md#47-to-more-than-one)).

## What to do

Give the act up; answer or report each copy by its own id.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe answer_a_copy` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
