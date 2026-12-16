# rate

A message would pass the rate, the limit on what one principal says within an hour.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

## Causes

The principal has said, within the rate's window, as many messages as its line allows, thirty in an hour by default: each act that leaves a message but an `answer` counts once for each party it reaches, each address of a selection and each copy among them ([§6.7](../spec/kernel.md#67-the-default-guards)). A principal that sends on behalf of many parties meets it first. A refused act counts for nothing.

## What to do

Wait until the rate's window, an hour by default, holds fewer of this principal's messages, then make the act again; to say more, tell the person who runs munus: the space's owner may set another line, in `charter.limits`.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe rate` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
