# not_a_registration

The door or the card names a hold that is no registration.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

A `door` or a `card` names its opener's own hold that is a binding, an agent's seat taken as a seat, not a registration of its principal: only a registration has a door ([§3.4](../spec/kernel.md#34-down-to-a-door-and-up-to-a-capacity)).

## What to do

Give the signal up, and open the door on the registration, the hold that the runtime's take of its seat as its principal began.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe not_a_registration` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
