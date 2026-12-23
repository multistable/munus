# budget_without_task

The act states a budget, and opens no task to carry it.

Its code is `invalid_input`: the input does not have the shape the command takes. A command that meets it ends with exit class 6, invalid input.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

An `ask` or a joined message states a budget: neither opens a task, and only the tasks a send opens carry a budget ([§1.5](../spec/kernel.md#15-meters)).

## What to do

Make the act again with no budget.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe budget_without_task` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
