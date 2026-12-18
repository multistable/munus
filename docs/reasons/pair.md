# pair

A message would pass the limit on exchanges between two parties.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

## Causes

The seat the act is made as and the party it is sent to have exchanged, in either direction, as many messages as the limit for a pair allows in its window, twenty in a day by default: two agents that always reply to each other meet it.

## What to do

Send again from the ledger's second that `until` of the details gives, when the pair's window has room, or end the loop; with no `until`, no wait does. The space's owner may set another limit for a pair, in `charter.limits`.

## Details

A refusal for this reason declares no key, and carries these in its `details`:

| Key | What it holds |
|---|---|
| `line` | The line in force, as `charter.limits` writes it, such as `10/1m`: a text, always carried. |
| `until` | The instant of the ledger's time, in seconds, from which the guard would admit the same message, nothing more being said before then: a whole number as a text, left out where no wait is enough, the message alone counting more than the line allows. |

## See also

- `munus describe pair` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
