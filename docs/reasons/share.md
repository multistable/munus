# share

The send would pass its principal's share of the cap of gated tasks at an address it names.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The principal already has as many of the address's gated tasks as its share of the cap of gated tasks allows: each principal has a share of each cap, so one principal's tasks never hold back every other's ([§6.7](../spec/kernel.md#67-the-default-guards)).

## What to do

Wait until this principal's gated tasks at the address start or end, then make the act again; or tell the person who runs munus, since the space's owner may set another share, in `charter.limits`.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe share` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
