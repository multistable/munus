# cap

The send would pass the cap of gated tasks at an address it names.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The address already has as many gated tasks as the cap of gated tasks allows, a hundred by default: past the cap of unattended tasks a new task waits gated, and past the cap of gated tasks the send is refused whole, its tasks counted one by one in the order of its addresses ([§6.7](../spec/kernel.md#67-the-default-guards)).

## What to do

Wait until tasks gated at the address start or end, then make the act again; or tell the person who runs munus, since the space's owner may set another cap, `gated`, by a `rule`.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe cap` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
