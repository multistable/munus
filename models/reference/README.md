# A reference model of the kernel

A small executable model of the kernel specification (`../../docs/spec/kernel.md`), written by the specification's author. A second model, built by an independent implementer from the first draft alone, and a third, from version 2, have left the tree; what they found is below. This one runs the final forms: joining, copies under a set, and the rule on a seat that parties hold.

The specification's page, [`../../docs/spec/index.md`](../../docs/spec/index.md), says:

<!-- begin generated notice -->
This is version 6 of the specification, with version 7's changes being brought in. A rule that the reference model does not yet run is marked `[awaits the model]` where the text states it, and belongs to no conformance claim until the model runs it; §13 says what conforms.
<!-- end generated notice -->

It is a pure state machine: every event returns a new `World`, and time is an input. Nothing here is product code.

## Run it

```
uv run pytest -q          # the whole suite: the scenarios, the walks, and the kit's vectors held against the model
uv run pytest -q -s       # also prints the table of facts and entries
```

## What is in it

| File | Holds |
|---|---|
| `kernel/surface.py` | the model's one surface: one function for each act of §7 that the unmarked text states, each signal, each answer of a seam, a registration's door and card, the courier, the clock and the reads (§13). A driver calls it and nothing else |
| `kernel/entry.py` | the shape of an entry (§1.1): its author, its act as one word of §7 or §8.2, what it states, its outcome and its effects |
| `kernel/world.py` | the state of one space; the switches that turn one rule of the contract off; the form the text states of each setting a test may set otherwise |
| `kernel/holds.py` | seats and holds: one mechanism, driven only by a declaration; who holds a seat (a principal holds an agent's seats, and an agent's seat holds any other); tokens and the mark that orders nothing; a backup and a restore; acting as a seat; replicas that share a registration |
| `kernel/tasks.py` | the message, the task, joining, custody and attention, copies and a line, an ask; a send to a selection, and a plan with its `apply`; a send's parent and what it says of its turn; what the guards count |
| `kernel/guards.py` | the default guards that count what is said and what is open: the rate and the burst, the budget for a pair, the caps on open tasks and each principal's share (specification §6.7) |
| `kernel/rules.py` | a gated act and its pass; a witness and `distinct_from`; heads, a seat's news, cursors and the brief; search |
| `kernel/door.py` | the door: its two calls, a bell and a push, a reply, attempts and their retries, `unreached`; a pool's replies; the pull, the end of a turn, and the two lines at which a task is set aside (specification §4.4 to §4.6, §8.4) |
| `kernel/wakes.py` | waking: when a wake is owed, the receipt's decision, the guard on wakes and the spend line (specification §6.7; §8.4, rule 7) |
| `kernel/grants.py` | acting in a person's name under a grant, and who may approve it (specification §2, §6.3) |
| `kernel/props.py` | the properties of the specification, checked on any state |
| `kernel/explore.py` | a bounded exhaustive search over interleavings, and seeded random walks |
| `kernel/judged.py` | judged records: a witness's record that carries a belief (specification §6.4) |
| `kernel/meters.py` | meters, costs and budgets that only narrow, and who records a cost (specification §1.5) |
| `kernel/names.py` | declared names: candidates on a miss, what reads a field, a field required from an epoch, confidential clauses, the synopsis, and what an epoch records (specification §1.2, §6.1, §6.5, §6.6) |
| `tables/` | the generators of the text's tables, each run against this model: the examples (§1.5, §4.7, §6.3, §6.7), the refusal codes and the order of the checks (§8.1), the forms of entry and what each act records (§1.1), what a head holds (§4.6), what the courier does at a judged gate (§6.4), the rules awaiting the model, what each read returns and the places that read two ways (§13); and `write.py`, which puts them into the text |
| `variants/` | the first form of to-many (places on one task), kept with its tests and its result. The suite does not run it, and it was written before the model held who holds a seat (§3.1) |

## What it shows

**Nine critical flaws.** Each is closed by one rule. With the rule on, the property holds. With it off, the checker finds the violation.

| | The rule | Off, the checker finds |
|---|---|---|
| C1 | admission is one serialisable step | two holders of overlapping exclusive claims; four sends under a cap of three |
| C2 | a gated act's capacity is read again at its pass | an act that took effect after its author was removed |
| C3 | a token is the space's generation and the revision of the take | a former holder accepted at a resource after a later one |
| C4 | a restore advances the space's generation | the revision running back; a lost hold live again |
| C5 | the id is looked up first, and kept for ever | a retry refused though its first attempt landed; a second task under one id |
| C6 | the cursor is reported after showing; a brief includes what ended | an ending that no agent is ever shown |
| C7 | only an eligible principal takes an agent's seat | a stranger attending an address whose runtime had gone |
| C8 | `distinct_from` compares principals over everyone who held the thing | a performer that witnesses its own work |
| C9 | a search hit is read again through the projection | a reader served a fact after its grant was revoked |

**H1, one declared hold.** A session, a restart, a stranger, an engine that attends every key, an exclusive and an advisory claim, a claim with a term, 5 of 20 units, a slot within a room, a role with two places, a standby role, a removal, and custody that returns to a seat all run through `holds.py`, which never asks what a seat is for. A take asks one thing of a role's declaration: whether its seats are its keys (`scope="key"`), because a principal holds an agent's seats and nothing else, and any other seat is held by the agent's seat its taker acted as (§3.1). A test asserts that this is the only place `holds.py` reads a role's `scope`, and two tests that each half of the rule refuses.

**H2, the message as a kind of fact, with joining.**

| | A message kind, with joining | No message kind |
|---|---|---|
| a tell that is attended | 2 facts, 5 entries, 1 task | 1 fact, 5 entries, 1 task |
| a question and its answer | 3 facts, 5 entries, 1 task | 2 facts, 5 entries, 1 task |
| thirty turns on one piece of work | 31 facts, 33 entries, 1 task | 30 facts, 145 entries, 29 tasks |
| a send to five | 6 facts | 5 facts |
| a post read by five | 1 fact, 1 entry | 1 fact, 1 entry |

**H3, copies and a line.** Two reviews from a team of five; the first fix of three, with the rest cancelled; a copy that detaches; an ask of three with a late answer, a replaced one, a silent member and a stranger; a cancel of a set. The first form, places on one task, also passed its tests (`variants/`), and could not give a taker a clock, a question or a witness of its own.

**Found by the model, and now in the specification.**

1. After a restore every hold of the earlier generation has to end, and time must not run back with the restore.
2. "One principal, one copy" has to hold however a take lands. A random walk found a principal with two copies, taken by answering.
3. With the rule that a task at a seat held by parties is taken only by a holder's own act switched off, one holder's runtime takes it at its door, and attention ends it for the holders who never saw it.
4. A completion that arrives after its set has closed is recorded and counts for nothing.
5. A set whose copies have all ended with its line unmet ends then, and its default applies.

**Found by the second model, and reproduced here.** Three of its seven errors, E2, E6 and E7 of its results, have a switch and a test in `test_switches.py`.

1. A token has to cover the whole chain of holds. When a seat holds a claim and a new runtime takes the seat, the claim's own take has not changed, so with a token that is only the revision of that take the resource accepts the runtime that was replaced after it has seen its successor (`chain_token`).
2. `distinct_from` has to be judged both ways. A party that witnesses an open task and then performs it would verify its own work, so its record stops counting when it takes custody (`distinct_later`).
3. After an interruption only a lease that had not run out starts again. Otherwise an outage brings back a hold that was dead by the clock (`restart_live_only`).

The text of the specification is `../../docs/spec/kernel.md`.

## Judged records

`kernel/judged.py` and `tests/test_judged.py` (30 tests) model judged records, which are §6.4 of the specification. A judge is a party in a seat. Its verdict is a record over one exact digest, with a belief from 0 to 1 and the name of what answered. The plane asks no model and reads no content: a verdict is an input, like the clock.

| | What is checked |
|---|---|
| the three rules | a clause that would confer something is refused when it is declared; a clause starts in `log`, and is raised only when its planted cases come out right; what a witness's silence does is declared (`stop`, `escalate`, `proceed`) |
| J1 | the properties of the specification hold whatever the judge answers: anything, late, twice or never (360 random walks, over the three kinds of silence) |
| J2 | a judged clause refuses nothing that the rulebook admits without it |
| J3 | with the judging seat empty, a judged gate is an approval gate: the same outcome as a gate and a person's approval under the specification as it stands |
| J4 | a judge makes a record again only as it was: another belief under the same id is refused |
| J5 | a judged record begins no hold and widens no audience |
| J6 | under `proceed` an act passes once, the entry says `unjudged`, and a late verdict changes nothing |
| J7 | nobody judges its own message, and a judge's earlier record is no bar to its next |

## What else version 2 added

`tests/test_decisions.py` (9 tests) runs the other parts that version 2 of the specification added.

| | What is checked |
|---|---|
| P19, budgets | on each meter a child is never given more than its parent has left; what a child used stays used when it ends, and the rest comes back; two meters are built in, and nothing converts one into another |
| an id that survives a rephrase | a retry with the same words returns the same task; a retry that rewords under the same id is refused, and is told what landed |
| candidates on a miss | a misspelt role or kind is refused with the nearest declared names, and nothing is picked |
| required from an epoch | a kind gains a required field at a new epoch; an older task is judged by its own epoch; a measure that groups by the field must say how it treats its absence |
| what reads a field | a declaration's plan lists what reads each field, or `unread`; a gate that reads a field must say what binds it to the content |
| a confidential clause | it may only refuse, and those it binds are shown that it exists |

Where a rule is a switch, its test shows the property failing with the switch off (`tests/test_switches.py`, `tests/test_rebuild.py`). The rules of the judged records and of this section have no switch: each is held by a test that asserts it. The deliberate mistakes that the suite keeps are in `tests/test_deliberate_mistakes.py` (below).

## What the rebuilt second model found

A fresh implementer rebuilt the second model from version 2 of the specification, and reported nine errors and fifty ambiguities. Version 3 of the specification answers each. `tests/test_rebuild.py` (15 tests) runs the changes that this model covers, each with a switch: on, the property holds; off, the model does what the old text said, and the test shows the fault.

| | What version 3 says | Switch |
|---|---|---|
| E1, E2 | a child is never given more than its parent had left. A cost is always recorded. One that passes the budget is recorded as an overrun, in the same step, and nothing more is given under that budget | `overrun_recorded` |
| E3 | a detached copy keeps the set's deadline, so it ends | `detach_deadline` |
| E4 | a set whose every copy has ended with its line unmet ends `refused`, with the reason `failed`, at once. `expired` is recorded only at the deadline, and under `none` the set always runs to it | `unmet_ends_refused` |
| E5 | the pauses of a task, taken together, never exceed its own length | `pause_bounded` |
| E6 | a record that closed a task has counted: its witness may speak of the task afterwards | none: the property is stated for an open thing |
| E9 | a judged clause aims only at an act that says something, and never gates a take, an assign or a grant | `judged_never_confers` |
| A11 | a message joins a task only when it is from one of its two parties to the other | none |
| A39 | only the seat a task is owed to draws on its budget | none |

E7 and E8 changed the wording of two properties and no behaviour. The other ambiguities are answered in the text, and most concern parts that this model does not hold: leases by default, pools, incarnations, notice periods and the rollout states `off`, `warn` and `freeze`.

## What version 4 added

Eleven files of tests (85 tests) run what version 4 of the specification added. Each cites the sections it holds. The counts are version 4's: version 5 adds to six of these files (below).

| File | Version 4's tests | What is checked |
|---|---|---|
| `test_door.py` | 20 | the plane makes two calls at a door, `hand` and `wake`; a bell names the hand, the task, its address, the attempt and the time to reply, and carries nothing that was said; a reply that is none of the three is no reply; a bell that nobody answers is the door's, and a push sent and unanswered is a showing only where the door replied on both sides of it, once for each task and round at a pool; one hand outstanding for each key, up to what the card states; `gone` for one key; `unreached`; retries from a minute, doubling, to an hour, and a push repeated only where the card says it is safe |
| `test_turns.py` | 19 | the line of 3 counts showings after which no turn finished, and the line of 12 counts releases; a pull names its turn and what it fetches, is a signal, and counts once for each turn under the custody that holds the task; a turn's name is its registration's, `attend` ends it, and a turn not attended within its line ends unfinished; a task taken and not fetched is taken back; a redrive starts both counts again |
| `test_wakes.py` | 11 | a wake is owed only where a send asks for one, or the card declares that arrivals wake it; the receipt reports `granted`, `folded` or `deferred`, and why; the spend line; one call is made for all the requests that stand at an address, no more than one outstanding there; with no answer another is made on the door's schedule of retries; the door's `ok` starts a fold and counts as one wake of the guard |
| `test_guards.py` | 12 | the guards count a principal, or a principal together with the value asserted for the act where the charter names an attribute; two principals with one value are counted apart; an empty value is none; a task counts until it ends as the act that opened it was counted, and a wake as the request it is counted as; `distinct_from` still compares principals |
| `test_seats.py` | 4 | every act asks one thing of the seat it is made as: a seat that the principal attends, or one that a region it holds covers; replicas share a registration by presenting its incarnation; a registration with no lease |
| `test_grants.py` | 3 | an act under a grant records its grantor; the grantor is no distinct witness of her delegate, and a gate may ask for her own yes |
| `test_costs.py` | 3 | a party that held custody records what it spent while it held it, even after; a party the space names may witness cost; the record says which |
| `test_selections.py` | 4 | a selection is applied as exactly its list, its digest is recorded, a seat named twice is refused, and past its cap it is refused whole |
| `test_waiting.py` | 4 | a plan changes nothing, its answer holds its digest, its count and its epoch, and each address and each check is decided when it passes; a gated act with no stated time and no deadline expires after 24 hours |
| `test_synopsis.py` | 4 | a required synopsis is present and well formed, admission never checks what it says, and nothing reads it |
| `test_epochs.py` | 1 | an epoch records who applied it, from which commit, and under which digest |

One switch is new, `door_owns_unanswered`: on, a hand that carried no content and got no answer counts towards no line of the task; off, as version 3 had it, every hand counts, and a door that fails sets aside a task with nothing wrong. Two forms that the text does not take run beside it, each in one test, to show what the text's choice avoids: hands ordered by the last hand instead of by the head (`order="last_hand"`), and a redrive that keeps the counts (`reset=False`).

## What version 5 added

Version 5 corrects what a fresh implementer, given version 4's text alone, found wrong or open. 252 tests run it: eight new files, and tests added to seven others. Each cites the sections it holds.

| File | Tests | What is checked |
|---|---|---|
| `test_budgets.py` | 23 | a task carries its budget, and a send draws the sum for every task it opens on the nearest budget above, or is refused whole; a gated send holds its draw while it waits, carries it at its pass and releases it if it ends; a cost counts, in its step, against the nearest budget at or above its task, and an overrun is recorded whenever what is used passes the budget; an ask carries no budget |
| `test_parents.py` | 27 | a send's parent is the task its turn fetched, and only the registration that pulled the turn may name it; with a turn open at its seat a send says its turn or `turn: none`; an ask, a selection, a plan and a send at a seat that parties hold take their parent so; a send's turn is read at its admission; hops count the chain of parents |
| `test_default_guards.py` | 27 | the rate and the burst count each message once for each party it reaches, a plan when it is made; the budget for a pair counts the seat acted as and the party sent to; past the cap of unattended tasks a task is gated, past the cap of gated ones the send is refused, and each principal has a share of each; a gated act's pass reads them again; the repeats guard; the grammar's defaults with nothing declared |
| `test_holds.py` | 18 | the holders of a role with more places hold together, and their tokens carry no order; a renewal moves no generation and no token; the places in force; a place's delay after any lapse; a seat that reads as vacant |
| `test_copies.py` | 16 | a line counts distinct principals at one seat and each address of a selection on its own; a line that could never be crossed is refused; one copy for each principal at a seat; a copy's ending is served to the set; a set's default and its root |
| `test_pools.py` | 14 | at a pool a no ends the task only when every door it was handed at has given one; it ends `gone` if every door said so, and `declined` otherwise; when doors leave |
| `test_restores.py` | 4 | a refusal's count survives a restore; P4, P5 and P6 hold within one generation of the space |
| `test_deliberate_mistakes.py` | 78 | 39 deliberate mistakes, each put into the model for one test: each is caught, and the same scenario without it is clean |
| `test_turns.py` | +20 | a turn's name is its registration's at its incarnation; a turn's hour; a pull that names a task it does not hold is refused whole; what is a showing, and when its turn finished |
| `test_door.py` | +6 | a reply counts only within the door's wait, its card's, under a ceiling; a push with no settled hand before it is never counted; `gone` at a key |
| `test_wakes.py` | +7 | a wake that is owed is called however late the courier, across an interruption, unless its request ends first, met or a day old, and only once a gated send passes; a notice that a subscription serves is an arrival |
| `test_waiting.py` | +6 | a gated act's expiry, its id, and the ending that tells its author; a task's deadline, fourteen days by default; `amend` |
| `test_seats.py` | +4 | a hold that a seat holds is acted under by whoever attends the seat now; who may refuse a task at a seat that parties hold; a revoke of a principal |
| `test_costs.py` | +1 | a former custodian records a cost acting as the seat it held the custody at |
| `test_hypotheses.py` | +2 | a principal holds an agent's seats and nothing else, and an agent's seat is never held by a seat (§3.1) |

One switch is new, `line_distinct_at_a_seat`: on, a line counts distinct principals at one seat and each address of a selection on its own; off, as version 4 had it, a distinct principal always. Where the text chose between forms, the model keeps the other form as a setting, run beside the text's in a test to show what the choice avoids: `pair_unit` (`principals`, version 4's rule), `parent_by` (`named`), `turn_while_open` (`free`, `required`), `showings_count` (`ever`), `rate_selection` (once for a selection), `pool_mixed`, `notices_wake` and `unordered_mark`.

## What version 6 added

Version 6 corrects what a second fresh implementer, given version 5's text alone, found wrong or open, and states each rule the model runs through one surface, `kernel/surface.py`. A rule of the text that the model does not run is marked `[awaits the model]` where it is stated. 395 tests run it: thirteen new files, and tests added to eleven others. Each cites the sections it holds.

| File | Tests | What is checked |
|---|---|---|
| `test_what_the_text_states.py` | 64 | what the text states that version 5 left unsaid, and where two of its sentences disagreed, each through the surface: asks, a detail's closed set of words, a head's named items, leases, restores, judged clauses, the forms of entry |
| `test_surface_reaches_every_code.py` | 70 | every refusal code of §8.1's table that the unmarked text states is produced through the surface, and each act's entries with it |
| `test_surface_reaches_every_entry_form.py` | 4 | every form of entry in §1.1's table is recorded by a run through the surface |
| `test_surface_agrees_with_the_text.py` | 35 | where the unmarked text and version 5's model disagreed through the surface, the rule the model now runs |
| `test_rules_held_by_one_test_each.py` | 30 | rules that had no test of their own, one test each |
| `test_small_rules.py` | 26 | small rules inside the areas the model runs, and a test for each rule that no test held before |
| `test_scenarios.py` | 22 | places where a sentence is read with care, rules that a faulty implementation could pass, and the rows of the text's tables of examples |
| `test_what_the_text_says_plainly.py` | 20 | where the text is plain and version 5's model did otherwise |
| `test_which_refusal.py` | 20 | which refusal an act gets when it breaks several checks (§8.1) |
| `test_surface.py` | 9 | for each act the model once reached by two entry points, the one function does what the text states |
| `test_examples_in_text.py`, `test_refusals_in_text.py`, `test_entries_and_marks_in_text.py` | 9 | each generated table of the text is what its generator writes now, and the text holds exactly the marks that the table of rules awaiting the model lists |
| `test_switches.py` | +32 | with nothing set, every switch and every setting takes the form that the text states |
| `test_deliberate_mistakes.py` | +24 | twelve more deliberate mistakes, each caught, and clean without it |
| `test_budgets.py` | +16 | a draw of exactly what is left; an overrun refuses any draw on its meter; an ended task's open children stay allotted above it |
| `test_copies.py` | +6 | one principal, one copy, across its agent's seats; a copy taken back or completed by attention |
| `test_hypotheses.py`, `test_decisions.py`, `test_door.py`, `test_turns.py`, `test_wakes.py`, `test_holds.py`, `test_restores.py` | +8 | one test each for a rule version 6 states |

`tests/spec.py` is where the suite finds the text, `docs/spec/kernel.md` from the repository's root, and the generators; `tests/seats.py` gives a test's set-up the agent's seat a principal acts as.

## Writing a table of the text again

A table that the text marks as generated is written by its generator in `tables/`, run against this model, and a test fails when the text holds another. After a change to the model that changes a table, write the tables again, from this folder:

```
uv run python tables/write.py           # puts every generated table into ../../docs/spec/kernel.md
uv run python tables/write.py --check   # writes nothing; exits 1 when a table differs from its generator's
uv run python tables/heads.py           # prints one generator's table
uv run python tables/write.py cases     # the writer's own cases
```

`write.py` finds each table in the text by its header row. A table whose header changed is not written, and the script names it: put it in place by hand once.

## What it does not cover

Rules are a few built-in lines, and no rule language. Visibility is one audience and a grant. Liveness is checked only as bounded scenarios. There is one space, so nothing about boundaries, and no ledger of the installation's own. Hash chains and signatures are not modelled. The default guards that count what is said and what is open are in `kernel/guards.py`, and hops in `kernel/tasks.py`; each holds once it is set, and `guards.default_guards` sets the grammar's defaults, so most tests set only the lines they need. A budget is carried by a task alone; spend at a seat or in a scope is bounded by an owner's line on a measure (§1.4, §6.2), and the model has no declared measures with lines, so that bound, and a measure of an outer scope counting its inner ones, rest on the text alone. Nor does the model run a runtime's duty to show only a token that covers the resource, a fenced runtime's duty not to come back, or `proceed` on a witness's silence judged by the expected set's cursors. The exhaustive search is used on the two races of C1, and everything else is scenarios and random walks of 300 seeds. Every rule that the text marks `[awaits the model]`, and §13's table lists, is stated and not run here.
