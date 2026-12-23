# rate

A message would pass the rate, the limit on what one principal says within an hour.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The principal has said, within the rate's window, as many messages as its line allows, thirty in an hour by default: each act that leaves a message but an `answer` counts once for each party it reaches, each address of a selection and each copy among them ([§6.7](../spec/kernel.md#67-the-default-guards)). A principal that sends on behalf of many parties meets it first. A refused act counts for nothing.

## What to do

Wait until the rate's window holds fewer messages, then make the act again; one that alone passes the line needs fewer parties, or another line in `charter.limits`. Where `until` is given, this guard admits it then; another may still refuse.

## Details

A refusal for this reason declares no key, and carries these in its `details`:

| Key | What it holds |
|---|---|
| `line` | The line in force, as `charter.limits` writes it, such as `10/1m`: a text, always carried. |
| `until` | The instant of the ledger's time, in seconds, from which the guard that refused would admit the same message, nothing more being said before then; another guard may still refuse it then, with its own `until`: a whole number as a text, left out where no wait is enough, the message alone counting more than the line allows. |

## See also

- `munus describe rate` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
