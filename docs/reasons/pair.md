# pair

A message would pass the limit on exchanges between two parties.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The seat the act is made as and the party it is sent to have exchanged, in either direction, as many messages as the limit for a pair allows in its window, twenty in a day by default: two agents that always reply to each other meet it.

## What to do

Send again once the pair's window holds fewer exchanges, or end the loop. No `until` is given: the count can hold a gated send this seat may not read. The owner may set another limit in `charter.limits`.

## Details

A refusal for this reason declares no key, and carries these in its `details`:

| Key | What it holds |
|---|---|
| `line` | The line in force, as `charter.limits` writes it, such as `10/1m`: a text, always carried. |

## See also

- `munus describe pair` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
