# not_custodian

The principal does not have the task in custody as the seat the act is made as.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The task has ended, as by a `cancel` or its deadline. It was released, or the hold it was taken under ended, and another may have taken it since. Another principal took it, or the same principal as another seat. It is at a seat that the act's seat neither is nor holds. A `refuse` came before its take, at a seat that parties hold. A `send` that may only join it is made as neither of its two seats, the one that sent it and the one it is at, or to another seat than the other of the two. Or its id was mistyped, and names another's.

## What to do

Give the act up. Where it is a `send` that may only join a task, send it again only as one of that task's two seats, to the other.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe not_custodian` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
