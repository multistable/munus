# burst

A message would pass the burst, the limit on what one principal says within a minute.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

## Causes

The principal has said, within the burst's window, as many messages as its line allows, ten in a minute by default: each act that leaves a message but an `answer` counts once for each party it reaches, so a selection of more than ten addresses is refused whole ([§6.7](../spec/kernel.md#67-the-default-guards)). A refused act counts for nothing.

## What to do

Wait until the burst's window, a minute by default, holds fewer of this principal's messages, then make the act again; to say more at once, tell the person who runs munus: the space's owner may set another line, in `charter.limits`.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe burst` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
