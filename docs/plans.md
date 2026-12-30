# Plans

A send to a list of addresses opens a task at each of them at once ([install](install.md#ask-another-session-and-read-its-answer)). A **plan** is the same send held back: munus records it and sends nothing until its author has read it and applied it (§5 of the [specification](spec/kernel.md)). Use one when a send reaches many addresses and someone, or something, should look at what it holds first.

## The path

Each command below offers the next one as its next action, and each line runs as printed. These lines were printed by the built program against `munus serve --data data`, with ids, digests and times shortened.

```sh
munus send agent/k1 agent/k2 agent/k3 --text "status?" --plan
```

```json
{"ok":true,"command":"send","args":{"to":["agent/k1","agent/k2","agent/k3"],"text":"status?","plan":true},"result":{"id":"c810a3c8…","digest":"sha256:a4517a73…","opened":[{"kind":"gated_act","fact":"gated-act-1"}],"plan":{"digest":"sha256:407c0675…","count":"3","selection":"sha256:09d58429…","epoch":"1","expires":"1797856412"},"wakes":"none"},"next_actions":[{"command":"munus read gated gated-act-1","description":"Read what the plan holds before you apply it"}]}
```

The plan waits as a gated act, whose id is one word of a line. A plan wakes no one: each address reads it at its next turn, as the answer's `"wakes":"none"` says beside the plan. It expires unapplied an hour on, unless `--expires-in <seconds>` says otherwise; the time is counted from the clock of the machine that runs the command, as `--within` is.

```sh
munus read gated gated-act-1
```

```json
{"ok":true,"command":"read","args":{"thing":"gated","id":"gated-act-1"},"result":{"gated":{"state":"waiting","waits":"apply","expires":"1797856412","plan":{"digest":"sha256:407c0675…","count":"3","selection":"sha256:09d58429…","epoch":"1","form":{"as":{"seat":"agent/ana"},"to":["agent/k1","agent/k2","agent/k3"],"content":"sha256:97560666…","epoch":"1","stated":[]}},"text":"status?"}},"next_actions":[{"command":"munus apply sha256:407c0675…","description":"Apply the plan, sending what it holds as this read shows it"}]}
```

The read shows what the plan would send: its seat, its addresses in order, what it says and what else it states, but for the turn and the parent it names, under which its apply opens its tasks and which no read shows. Only its author sees it; any other seat reads `nothing`. While it waits, the read offers the apply of the digest the command line computes from the `form` it shows, not the digest the read states: so what is applied is what was read, and a plan the server knows by another digest refuses it `plan_digest`. A plan that has passed, expired or ended offers nothing.

```sh
munus apply sha256:407c0675…
```

```json
{"ok":true,"command":"apply","args":{"plan":"sha256:407c0675…"},"result":{"id":"19ce1f3b…","digest":"sha256:822a312a…","opened":[{"kind":"message","fact":"message-1"}],"unheld":["agent/k1","agent/k2","agent/k3"]},"next_actions":[{"command":"munus wait message-1 --seconds 0","description":"Read now what became of each address: its task, by its id, and where it stands"},{"command":"munus read seat","description":"Nobody holds an address in `unheld`: read what you sent that is still open, and where each task stands"}]}
```

The apply sends what the plan holds, and is answered as the send would have been: here one message, the root of a task at each address, whose read now lists each task by its id; and `unheld`, since nobody has registered at any of the three. The plan's own answer says nothing of that: it opened no task.

## When the plan fails at its apply

Some checks run only when the plan is applied: whether each address's role is declared, the plan's shape, and the caps on open tasks. A plan that fails one is admitted when it is made, and ends at its apply:

```json
{"ok":false,"command":"apply","args":{"plan":"sha256:5abb0960…"},"error":{"code":"refused","reason":"plan_ended","message":"The apply names a plan that no longer waits.","details":{"state":"undeclared","nearest":["agent"],"address":"agnet/k2"}},"fix":"Give the apply up. Where `state` is `passed`, the plan's send was made already; else make the plan again, once what `state` names is fixed, and apply the digest that its admission answers.","next_actions":[{"command":"munus read gated gated-act-2","description":"Read how the plan ended and what it held, to make it again once that is fixed"}]}
```

The line is `ok: false`, exit 4, though the server recorded the apply: what the apply asked, the send, was not made. `state` is how the plan ended, the word its read shows as `ending`, and the other details are the failed check's values, as a send refused by that check would carry them: here `address`, `agnet/k2`, names a role no one declared, and `agent` is the nearest. `args` still names the apply. The read it offers shows the plan `ended`, and offers nothing: fix what `state` names, then make the plan again.

Where a rate or burst line ended the plan, its details give the line alone, with no time: the time the server would give is when the ended plan's own count leaves the line, and a plan made again counts its list again. Nothing in that plan is to be fixed, so the next action is to make it again, `munus send --help`; the making's answer says when the line admits it, if it ever does.

The Python client raises `PlanEnded` for the same answer, its `details` the same, and keeps the apply's receipt on it as `receipt`; the TypeScript client throws `Refused`, `plan_ended`, likewise. Each does the same where the apply's retry is sent again with `again`.

## Refusals on the path

| Reason | Who decides | What to do |
|---|---|---|
| `invalid_usage`, an `--expires-in` without `--plan` | the command line, before any call | add `--plan`, or drop `--expires-in` |
| `invalid_value`, an apply of no plan's digest | the command line, before any call | apply the digest a read of the plan offers |
| `not_built`, a plan to one address that asks for a wake, with `--wake` | the server, whose `stop` names the wake | drop `--wake` |
| `plan_digest`, a digest of no plan the session's seat made | the server | read the plan from its own author's session |
| `plan_ended`, a plan that no longer waits | the server | read the plan, as the refusal offers where its pass failed, then make it again; make it again at once where a rate or burst line failed it, or where the plan expired; give the apply up where it passed |

An apply made again under the same id is answered as it was first, but for `unheld`, which names the addresses nobody holds then. A new apply of a plan that ended is refused `plan_ended` with its `state` alone. A plan that did not pass is never applied again, so that refusal offers to make the plan again, `munus send --help`, as the receipt of a rate or burst line does; one that passed offers the apply's help.

## A plan's digest by hand

A plan's digest is the SHA-256 of its form under the key `plan`, written as the wire writes every digest it hashes (RFC 8785: keys sorted, no spaces). The form is the one its read shows. For the third plan of the known answers, `crates/wire/fixtures/digests.json`, the bytes hashed are

```
{"plan":{"as":{"seat":"person/ana"},"content":"sha256:eb0f0c7e8f2e4659c8d8bcf9d048325763ffbfc67c6e3091c32436a08178ec5a","epoch":"1","stated":[],"to":["deals/d-101","deals/d-102","deals/d-103"]}}
```

and its digest is `sha256:1d69e2303cfa91031106e987900a71004eb41670d8285fc5b6f39a03d6572b98`. The Python client computes it with `digest.plan(form)`, and `apply_read` applies it from a read.
