# The kernel: a specification

*Version 6, 2026-11-20, with version 7's changes being brought in, each in a file under `changes/` at the repository's root. This states the kernel of an agent network exactly enough to be implemented twice and checked by a model. It is the text to build from. "Must" marks what an implementation has to do. The machine it describes is called the **plane**. What conforms is said in §13. A sentence, a table row or a section that begins with the mark `[awaits the model]`, in bold, states a rule the reference model does not yet run: the mark covers the sentence it begins, or the row, or, before a heading, the section; it belongs to no conformance claim until its area has its model. §12 defines every word that this text uses and does not define where it first appears. The tables of examples in §1.5, §4.7, §6.3 and §6.7 are part of the rule: each row was produced by running the reference model, and where a sentence can be read two ways, the example decides.*

## 1. State

### 1.1 The space and its ledger

A **space** is the unit of order, atomicity, uniqueness and failure. Each space has one ledger, and nothing is ordered across two ledgers. The installation has a ledger of its own, which keeps every rule of a space's ledger. It records the installation's own facts: its `owner` seat, its rulebook, the list of its spaces and each statement by which the root certifies a short-lived signing key (§10). A restore of a space never reaches it. A space reads what it needs of these facts, the epoch of the installation's rulebook in force and an offer of the space's `owner` seat, as a fact that it records with an entry of its own: nothing is ordered across the two ledgers.

The ledger is a sequence of **entries**. An entry is one admitted act, one gated act, one reaction of the plane, or a gated act's taking effect at its pass. A pass by a witness's record makes three: the record, the plane's pass, and the act's taking effect; a pass by a condition, the last two; a plan's `apply`, the last alone. It carries:

| Field | Meaning |
|---|---|
| `generation` | the space's own generation. It advances by one when the ledger is restored, or when a failover loses entries. |
| `revision` | the entry's place in the order, within one generation of the space. Each entry takes the next one. A bookmark and a token are each the pair of the two. Pairs are ordered by the generation first, and the pair never decreases. After a restore the revision goes on past every revision issued before it; the restore's own entry is followed by the end of each hold it ended, each an entry of its own. Where the record kept outside the revision is lost with the ledger, a restore from a copy goes on past the revisions the copy holds, and no further: a revision, a bookmark or a token given after the copy may be given again, and the generation tells the two apart only where the space was not restored after the copy was taken |
| `time` | the ledger's time. It never runs back, across a restore included: where the clock reads earlier than the last entry, the entry takes that entry's time |
| `author` | the principal, the seat it acted as and the capacity it named (§2), or `plane` for a reaction of the plane. **[awaits the model]** Each names the generation of each hold in its chain. |
| `act`, `declared` | the act, as one word of §7's closed set, or of §8.2's closed sum for a reaction; and what its author stated, in order, then by name. An entry says nothing else |
| **[awaits the model]** `id`, `digest` | an id that its author's client made before it sent the act, and the digest of the act (§9, clause 3) |
| `outcome` | `admitted` or `gated`; for a reaction of the plane, `applied`, with the time at which it was due |
| `effects` | every fact the entry made or changed, each as its kind and its id: the facts the act names first, then those it made, in the order it made them. **[awaits the model]** Each carries its new generation. A reaction of the plane is an entry of its own, beside the act that caused it (§8.2) |

Every form of entry the model makes is in this table (generated from the reference model; part of the rule):

| Act | Author | States | Its effects name | Its author, as the surface records it |
|---|---|---|---|---|
| `amend` | a party | deadline | task, message | a party at its agent's seat |
| `answer` | a party | `late` | set | a party at its agent's seat |
| `answer` | a party | `late` | task or set | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `answer` | a party | kind | set | a party at its agent's seat |
| `answer` | a party | kind | task or set | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `apply default` | the plane | nothing | gated act | the plane |
| `apply default` | the plane | nothing | set | the plane |
| `ask` | a party | `add` | set | a party at its agent's seat |
| `ask` | a party | to, [turn, …] | none | a party at its agent's seat |
| `assign` | a party | `redrive` | task | a party at its agent's seat; the scope's owner |
| `assign` | a party | role, region, principal | none | a party at its agent's seat; the scope's owner |
| `attend` | a party | turn | none | a party at its agent's seat |
| `cancel` | a party | ending | message, set | a party at its agent's seat |
| `cancel` | a party | ending | set | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `cancel` | a party | ending | task | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `change status` | the plane | `present` | hold | the plane |
| `change status` | the plane | `unreached` | hold | the plane |
| `close` | the plane | ending | set | the plane |
| `end` | the plane | `expired` | gated act | the plane |
| `end` | the plane | `revoked` | gated act | the plane |
| `end` | the plane | `stop` | gated act | the plane |
| `end` | the plane | code | gated act | the plane |
| `end` | the plane | ending | task | the plane |
| `end` | the plane | how | hold | the plane |
| `end` | the plane | why | gated act | the plane |
| `end` | the plane | why | grant | the plane |
| `gate` | the plane | line | task | the plane |
| `grant` | a party | grantee | grant | a party at its agent's seat |
| `hand` | the plane | `unknown` | task | the plane |
| `hand` | the plane | `unsent` | task | the plane |
| `hand` | the plane | principal | task | the plane |
| `hand` | the plane | reply | task | the plane |
| `overrun` | the plane | meter | task | the plane |
| `pass` | the plane | nothing | gated act | the plane |
| `pass` | the plane | nothing | task | the plane |
| `pass` | the plane | [unjudged, …] | gated act | the plane |
| `post` | a party | nothing | none | a party at its agent's seat |
| `record breach` | the plane | clause, digest | none | the plane |
| `refuse` | a party | ending | task | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `release` | a party | how | hold | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `release` | a party | nothing | task | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `report` | a party | `late` | task | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `report` | a party | `report` | task | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `report` | a party | nothing | task | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `restore` | the plane | generation | none | the plane |
| `reveal` | the plane | reader | fact | made by no input of the unmarked text |
| `revoke` | a party | how | hold | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant; the scope's owner |
| `revoke` | a party | nothing | grant | a party at its agent's seat |
| `revoke` | a party | principal, since | none | the scope's owner |
| `rule` | a party | `apply`, epoch, [commit, …], [digest, …] | none | the scope's owner |
| `rule` | a party | `count_by`, attribute | none | the scope's owner |
| `rule` | a party | `kind`, kind | none | the scope's owner |
| `rule` | a party | `kind`, kind, `epoch`, epoch | none | the scope's owner |
| `rule` | a party | `limit`, [lines, …] | none | the scope's owner |
| `rule` | a party | `meter`, meter | none | the scope's owner |
| `rule` | a party | `meter`, role | none | the scope's owner |
| `rule` | a party | `reader`, reader | none | the scope's owner |
| `rule` | a party | kind | none | the scope's owner |
| `rule` | a party | role | none | a party at its agent's seat; the scope's owner |
| `rule` | a party | role, `amend` | none | a party at its agent's seat; the scope's owner |
| `rule` | a party | role, `enforce` | none | the scope's owner |
| `send` | a party | `about` | task | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `send` | a party | `plan`, [plan, …], [turn, …], [waits, …] | none | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `send` | a party | to, [plan, …], [selection, …], [turn, …] | message, task (each), set (under a line) | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `send` | a party | to, [turn, …], [waits, …] | gated act | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `set aside` | the plane | nothing | task | the plane |
| `take` | a party | `amend` | task | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `take` | a party | principal | task | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `take` | a party | role, region | hold | a party at its agent's seat |
| `take back` | the plane | nothing | task | the plane |
| `transfer` | a party | taker | task | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `unanswered` | the plane | `unanswered` | task | the plane |
| `wake` | the plane | `ok` | task or set | the plane |
| `wake` | the plane | seat, attempt | task or set | the plane |
| `wake` | the plane | seat, decision | fact | made by no input of the unmarked text |
| `witness` | a party | `approved` | gated act | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant; the scope's owner |
| `witness` | a party | `cost`, [amount, …], [by, …], [meter, …] | task | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `witness` | a party | kind + ":override", digest, [belief, …], [reason, …] | none | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `witness` | a party | kind, digest, [belief, …], [by, …] | none | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |
| `witness` | a party | nothing | task, record | a party at its agent's seat; a party with a capacity: a seat that parties hold, or a grant |

A party's entry names its principal and the agent's seat it acted as: for a take in its own name, the seat it takes; for an answer to an ask, the member seat; at a seat that parties hold, the agent's seat that holds it, with that seat as its capacity, and no seat where no seat that holds it is an agent's, as where the role of the seat it acts as was amended since to one whose seats parties hold; under a grant, the grant. The scope's owner, a principal named when the space is made, acts with no seat. `declared` lists what the act stated that is no fact, in the act's own order; then each value it named, but a budget, which is its task's (§1.5), as a pair of the name and the value, the pairs in the order of their names; and last, exactly when its capacity is a grant, `[for, <grantor>]`: every entry made under a grant, the `send` at a gated act's pass, a plan's entry and its apply's `send` among them, and no other entry; and for the take that declares its role, `[declared, <role>]`; a fact named is written as its kind and id. In the column `States` of the table of entry forms above, a bare word names a thing the act stated that `declared` writes bare, in the act's own order (a seat, a list of seats, a kind, a digest), and `[name, …]` is the pair of that name and its value. A turn the act states is the pair `[turn, <its name>]`, among the pairs by its name, and `[turn, none]`, the word `none`, where it states `turn: none`. Only a reaction carries `due`: when it fell due, or the time of its step where an act's own step makes it. An act that ends a thing by its own word, a `refuse`, a `cancel`, a `release` or a `revoke`, is one entry, which states the ending; every other end is the plane's own entry, right after what caused it. An act that lands a take records the `take` first.

**What each act records, in order** (generated from the reference model):

| What | Its entries, in order |
|---|---|
| a `send` to an agent's seat | `send` (the party: agent/bo) naming message, task |
| an `answer` to a task nobody has taken, at an agent's seat | `take` (the party: bo) naming task; `answer` (the party: answer) naming task; `end` (the plane: completed) naming task |
| the same at a seat that parties hold | `take` (the party (at a seat parties hold): bo) naming task; `answer` (the party (at a seat parties hold): answer) naming task; `end` (the plane: completed) naming task |
| a holder's message about a task nobody has taken, at a seat that parties hold | `take` (the party (at a seat parties hold): bo) naming task; `send` (the party: about) naming task |
| a completion `report` on a task its author holds | `report` (the party: report) naming task; `end` (the plane: completed) naming task |
| a `refuse` of a task nobody has taken, at an agent's seat | `take` (the party: bo) naming task; `refuse` (the party: refused) naming task |
| a `release` of a task its author holds | `release` (the party) naming task |
| a sender's `cancel` of a task | `cancel` (the party: canceled) naming task |
| a `release` of a hold | `release` (the party: released) naming hold |
| the owner's `revoke` of a hold | `revoke` (the party: revoked) naming hold |
| the owner's `revoke` of a principal with a registration and a waiting gated act | `revoke` (the party: di, 0); `revoke` (the party: revoked) naming hold; `end` (the plane: revoked) naming gated act |
| `attend` of a turn that fetched and showed a task its runtime holds | `attend` (the party: u); `end` (the plane: completed) naming task |
| a door's `taken`, after the courier handed the task | `take` (the party: runtime) naming task |
| a door's `refused` | `end` (the plane: refused) naming task |
| the courier, at a task's deadline | `end` (the plane: expired) naming task |
| an answer that meets the line of a set of two copies, line `one` | `answer` (the party (at a seat parties hold): answer) naming task; `end` (the plane: completed) naming task; `close` (the plane: completed) naming set; `end` (the plane: canceled) naming task |
| the courier, at the deadline of an ask whose default is `escalate`, with an act waiting after it | `close` (the plane: expired) naming set; `apply default` (the plane) naming set |
| the same where the ask's default is `proceed`: the act passes with no entry of the default's own | `close` (the plane: expired) naming set; `pass` (the plane) naming gated act; `send` (the party: agent/di) naming message, task |
| an approval that lets a gated send pass | `witness` (the party: approved) naming gated act; `pass` (the plane) naming gated act; `send` (the party: agent/bo) naming message, task |
| a send that waits after an ask | `send` (the party: agent/cy, waits: {set: s1}) naming gated act |
| a send that names a capacity: a seat its author's agent's seat holds | `send` (the party (at a seat parties hold): agent/cy) naming message, task |
| an `amend` that asks less: a later deadline | `amend` (the party: 200) naming task, message |
| a `take` of a task its taker already holds | none |
| the owner's `rule` of a meter, and of a role already declared | `rule` (the party: meter, minutes); `rule` (the party: lock, amend) |
| a restore, with every hold of the space live: its own entry, then the end of each hold | `restore` (the plane: 2); `end` (the plane: generation) naming hold, 7 of them |
| a person's record that settles a judged gate against the act | `witness` (the party: safe:override, the act's digest, belief: 0.0); `end` (the plane: denied) naming gated act |
| the courier, after a judged gate's wait of 60 s, where `on_silence` is `escalate` | `apply default` (the plane) naming gated act |
| the courier, after the second wait, with no record | `end` (the plane: silence) naming gated act |
| a send whose digest a person has already settled against | `send` (the party: agent/bo, waits: judged/c) naming gated act; `end` (the plane: denied) naming gated act |

An entry never changes. **An act that is refused makes no entry.** It changed nothing. Ends that were due on its author's own facts, and that admission recorded on its way to the refusal (§8.1, step 4), are the plane's own entries, and they stay; what fell due on what it acts on is left to the plane's own step (§8.1, "Whose before what"). A door's `taken` whose take is refused because its task no longer waits for that door still ends its hand, and the door's `unreached` where it read so (§8.4, rules 2 and 8): these too are the plane's own entries, and they stay. Its refusal is returned in full to its author and written to the audit seam. Outside the plane a revision is never shown: a reader holds an opaque **bookmark**.

### 1.2 Facts

A **fact** is the present state of one thing, folded from the entries that made and moved it. Every fact has one envelope: `kind`, `source`, `parties`, `scope`, `about`, `audience`, `lifetime`, `declared`, `observed`, `evidence`, `serves`, and content that the plane never interprets. One part of the content, the **synopsis**, has a fixed shape: `question`, `summary` and `guidance`, each a string, and `entities`, a list of the names of the entities it concerns. It is well formed when each part its kind requires is present, of that type. The fact's author writes it. A declared kind of message, report or record (§6.6) declares whether a synopsis is required, in full or as its first line, the question. Admission checks only that a required synopsis is present and well formed, and never what it says. No rule, measure, order or view reads it. It is content, and has, by default, the audience of the fact's content. **[awaits the model]** A fact has a **generation** of its own, which advances by one each time it moves. **[awaits the model]** It advances when the fact's holder (a hold's holder, a task's custodian), its position or what it declares changes, and when the fact ends, and at no other time. **[awaits the model]** The instant at which a lease would lapse moves with a signal (§1.3), and that moves no generation. **[awaits the model]** Nor does a question (§4.3). **[awaits the model]** An act that moves a fact names the generation it read, and lands only if that is still current.

| Family | The question | Kinds |
|---|---|---|
| **standing** | who stands where? | scope, seat, registration, binding, grant, offer, selection, subscription |
| **commitment** | who owes what to whom, until when? | task |
| **evidence** | what was said or seen, on whose word? | message, report, record |
| **rule** | what can, may, must or must not be done? | clause, declared name, protocol |

Evidence is made by one entry and never changes. Its kind follows from the act that made it: `send`, `ask`, `answer`, `post`, `promise` and `amend` each leave a message; `report` leaves a report; `witness` leaves a record. The line between them is who a thing is said to, and on what authority. A message is said to a party, on its author's own word. A report is filed about the author's own work, and is addressed to nobody. A record is an outcome, written by a party that holds the power to witness it.

### 1.3 Signals

A **signal** is something a runtime tells the plane that moves a time, a count or a cursor, or says that a task was shown, and changes no fact: a heartbeat, progress, a cursor, a pull, a wait. The plane keeps the last value of each; for a cursor that names a task, each task so named, with the custody it was shown under; and for a pull more: for each task, the turns in which its custodian fetched it, under whichever custody held it then, with the revision each saw and the time each fetched it, and it keeps them after the task ends or is redriven (a redrive starts only the count of showings again, §4.5). **[awaits the model]** A **wait** names a message, a task or a set, and asks to be served its ending. **[awaits the model]** A wait on a task may ask to be served sooner: once the task has a question open, whoever asked it; or once it changes past what its waiter has seen, as a message joins it or its position moves. **[awaits the model]** A wait on a message may ask to be served once each task it opened has ended or has a question open. **[awaits the model]** It names each task it lists by its id. **[awaits the model]** A wait may also name the seat its waiter attends, and asks to be served once a task waits there for a holder. A signal takes no revision and is not in the hash chain. It lands no take, and it takes nothing on (§4.4). When a signal makes a condition true, the reaction that follows is an entry like any other.

### 1.4 Measures

A **measure** is a number the plane keeps about the record. It is a declared name, and it is one of a closed list: exists; a count; a count of distinct principals; a sum of a number field; a ratio of two counts; a depth; an age; the time spent in a position. It is taken over live facts, or over entries in a window that is rolling or fixed, and it is grouped or selected by envelope fields. **[awaits the model]** A fixed window runs from its start up to, and not including, its end. **[awaits the model]** Over a window, a measure is taken only of a kind that adds; a count of distinct principals, a depth and an age are taken over live facts alone. **[awaits the model]** A ratio over no entries reads 0. **[awaits the model]** A measure taken in a scope counts what happens in the scopes it contains. A fact counts in a measure over live facts until it ends (§5), or until it leaves what the measure selects, as a task stops being unattended. A line on an age, or on the time spent in a position, is reached by the clock alone: the courier notices it, and its effect is a reaction of the plane (§8.2). A measure must be brought up to date in the same step as the entry that changes it.

### 1.5 Meters

A **meter** is a named unit of cost, with the parties that may record usage against it. Two meters are built in: `money`, in a currency that the space declares, and `tokens`, which counts a model's tokens and is only ever a meter's name (a **token** of §3.3 is something else). Any other meter is a declared name: a reviewer's minutes, a judge's calls, compute time. Nothing converts one meter into another unless the owner declares a rate. A **cost** is an amount on a meter, written as a record by a party that may record it (below).

A **budget** is an amount on one meter, carried by a task, and by nothing else; this text uses the word in no other sense. A task carries, among what its envelope declares (§1.2), on each meter, an amount and the task it was drawn on, or no budget on that meter; the task it was drawn on is none where nothing above carried a budget on that meter. For each budget, on its meter, the plane keeps three numbers. What is **allotted** under a budget is the sum, over everything drawn on it, of: the budget of a task that is open; what a gated send holds while it waits; and, for a task that has ended, what is allotted under it, by this same rule, at any depth. What is **used** under it is the sum of the costs that count against it, and of what was used under each task drawn on it that has ended. What it has **left** is the budget, less what is allotted and what is used.

**Where a cost counts.** A cost counts, in the step that records it, against the nearest budget at or above its task on its meter: the task's own, if it carries one on that meter; else that of the nearest task above it, by each task's parent (§10), that carries one; where none does, against no budget. A cost recorded against a task that has ended counts at the budget it would have counted against were the task open: where that is the budget of a task that has ended, it reaches the budget above through what was used under that task.

**When a budget is given.** The budget that a send states is given to each task it opens: each copy at one seat, each address of a selection, each task of a plan, under a line or not. A set carries none, and a budget stated on an ask or a joined message, which open no task to carry it, is refused (`budget_without_task`). The send draws, on each meter, the sum of what it gives, from the nearest budget above it: that of the task its turn fetched (§10), while the send's author still holds that task, acting as the seat that holds it or in the capacity it names (§2); where that task carries no budget on the meter, that of the nearest task above it that does. A send that states a budget, and names a turn whose task its author no longer holds, is refused, whether or not that task carries a budget. The draw is made in the step that admits the send, gated or not, and that step is when the budget is **given**: from it, what was drawn is allotted under the budget it was drawn on. A send whose sum on a meter is more than is left there is refused whole. A gated send holds what it drew while it waits. At its pass each task that opens carries its part of what was held: the pass gives nothing, draws nothing, and reads no budget, an overrun recorded since included. Where the gated act ends without passing, what it held is released in that step, and nothing was used. Where nothing above carries a budget on a meter, nothing bounds what the send gives on it.

**Overrun.** A budget is **passed** when what is used under it, with what is allotted under it, is more than the budget; reaching the budget is not passing it (§6.2). Where a cost, or the ending of a task, passes budgets, the plane records an **overrun** in the same step at every budget it passes, right after the entry that records the cost or the ending: the one the cost counts against, and each one above it that what was used reaches through tasks that have ended. So where one step ends several tasks, as a set's close ends its copies, the overruns of each ending follow that ending. The overruns that one cost or one ending records come in the order their budgets were given, oldest first, and, for each budget, in the order its send stated its meters. An overrun is recorded once for each budget and meter, when the budget is first passed; a later cost while it stays passed records none. From then that budget gives nothing on that meter: a send that would draw on it there is refused, an amount of 0 included, and a send that states no amount on that meter draws nothing there and is not refused for it. An overrun is never cleared.

**Who records a cost.** A cost is an amount of at least 0: one below 0 is refused. It is never refused for its size. It may be recorded by a principal that held custody of the task, acting as the agent's seat it acted as when it held it, or as the seat that holds the binding it held custody under, even after that custody ended, with that custody no longer in its chain (§2); or by a party that the meter names among those that may record usage against it, which is the power to witness cost on that meter. That it is for what was spent while the task was held is the recorder's duty: the plane cannot tell. The record says which of the two recorded it, so a line may read only the costs that a witness recorded.

**Measures of spend.** A cost's record declares its meter and its amount. A measure sums the amounts, and groups or selects by the rest and by the envelopes, as it does for any fact: a task's budget by the seat its send was made as, a cost by the seat its author recorded it as, and either by its scope. What bounds what is spent at a seat or in a scope is a line on such a measure (§1.4, §6.2): a limit on spend is a line on a sum over a meter. A cost is never refused, so a line on costs can only refuse or gate later sends. The grammar carries a line for each guard but the spend on wakes (§6.7), and none on spend: with nothing declared, a send outside any budgeted task may give its task any budget.

**Examples** (generated from the reference model). In each row bo holds R, pulled it in a turn, and sends in that turn; a cost is recorded by a party that held custody of its task.

| Before | The act | What follows |
|---|---|---|
| R carries 10; nothing used | bo, in R's turn, sends with a budget of 10 | given; R has 0 left |
| the same | a budget of 11 | refused (`over_budget`) |
| the same | 3 copies at one seat, 4 each | refused (`over_budget`) |
| the same | 3 copies at one seat, 3 each | each copy carries 3; R has 1 left |
| the same | a selection of 2, 5 each | each task carries 5; R has 0 left |
| the same | an ask stating a budget of 1 | refused (`budget_without_task`) |
| the same | a plan of 1 address, 6 | held: R has 4 left |
| the plan holds 6 | a cost of 5 against R | overrun at R; R has -1 left |
| R overrun; the plan holds 6 | the plan's apply | its task carries 6; nothing drawn; R has -1 left |
| R overrun | a send of 0 | refused (`overrun`) |
| R overrun | a send of 3 on `tokens` | given: nothing above carries `tokens` |
| R carries 10; C was given 6 | a cost of 4 against R | no overrun: 4 used and 6 allotted reach 10 |
| then | a cost of 1, then another of 1 | overruns recorded: 1 after the first, still 1 after the second |
| then | C ends, having used nothing | R has 4 left; overrun at R, never cleared |
| any | a cost of −1 | refused (`negative_cost`) |
| R carries 5; C (5) ended; D (5) open | a late cost of 3 against C | overrun at R, and none at C; R has -3 left |
| R carries 10; C (5) ended | a late cost of 7 against C | it counts at C's own budget: overrun at C; R has 3 left |
| R carries 10; C (6) gave G 4 | C ends; G is open | R has 6 left: G stays allotted |
| R carries 10; C (6) has a gated send holding 6 | C ends; the send waits | R has 4 left: the hold stays allotted |
| R carries 10; C (6) gave G 5; G gave H 4 | G ends, then C; H is open | R has 6 left: H stays allotted, two levels down |
| R carries 10; bo released R | bo, naming R's turn, sends with a budget of 1 | refused (`not_custodian`) |

## 2. Who acts

A **principal** is whoever the identity seam authenticates: a runtime, a person's door, a service. The plane knows it by an opaque name, and by the attributes the seam asserts.

A **party** is whatever can be addressed and can hold: a seat; a **selection**, which is a set of seats frozen by digest, by the act that names it; a **scope**, which is everyone whose role in it carries membership (§3.3); and the **plane**.

A principal never acts in its own name. It acts **as** a seat that it attends, and it may name a **capacity**: another seat that the first one holds, named as the seat or as the hold's id, or a grant made to it. A principal **attends** a seat while it holds a live registration of that seat, or of a region of its role that covers it (§3.1). The seat it acts as is always an agent's seat. Any other seat is named only as a capacity, so an act has one author however many parties share a role. That is a chain of holds, and it has at most three links: a registration, a binding and a custody. Each link must be live when the act is admitted, and again when it passes (§5). An act that uses a power must name the seat or the grant it uses. The plane never searches for one that fits. A grant's **source** is the capacity it names, as any act in a capacity does; where it names none, the hold by which its grantor attends the seat it was made as, across that hold's generations; or, made by the owner as no seat, the owner. The grant confers nothing once its source has ended, whether or not that end is recorded yet (§9, clause 9). No seat but an agent's is ever named in a credential: every other hold exists only in the ledger.

The plane is a party. Its reactions enter admission as acts of the plane, are decided by the same rules, and are entries.

## 3. Seats and holds

### 3.1 Every address is a seat

A **role** is a declared name. A **seat** is that role at one point of its scope: a key, a scope with a rulebook, or a point of a footprint. A seat is an address, written `<space>/<role>/<point>`, and it exists from the moment its role is declared, whether or not anyone holds it. An **agent** is a role whose seats are its keys.

Three things are held, and each hold follows the six rules of §3.3.

| The hold | What is held | By | What it carries |
|---|---|---|---|
| a **registration** | an agent's seats | a principal | the door, the card, presence and the cursor taken through. A principal holds nothing else |
| a **binding** | any other seat | an agent's seat | what the role's declaration says. A **claim** is a binding on a footprint |
| **custody** | a task | a seat, or the plane | nothing declared: the grammar fixes it. A task has exactly one custodian, the plane when no party is, and custody ends with the task. At an agent's seat, the runtime that took it holds it under the seat, or, for a successor, under its registration of the seat it took it as, across its registration's new starts |

A take by a principal of a seat that is not an agent's, or a take made as a seat of an agent's seat, is refused, as a take by a party that is not eligible is. A registration or a binding covers a **region** of one role's seats: one seat, a prefix, an interval, or all of them. The holder of a binding is the seat its taker acted as, and never the principal. That is always an agent's seat, so a binding outlives the registration under which it was taken: the next principal to attend that seat acts under it (§3.3, rule 3). An act at a seat that more than one hold of its author covers is made under the hold of exactly that seat, and otherwise under the one of them begun first. A hold may take **units**. `places` may be a range of two numbers: a single number n is the range from 1 to n, and `any` the range from 0 with no upper end, so a seat whose `places` is `any` is never vacant. Its upper end is what the count never exceeds. Its lower end is how many units the role needs: below it the seat reads as vacant, and what it owes falls to the party that `vacant` names. A role's `match` declares how regions of its seats match: `exact`, by default; `prefix`, by whole segments of a path; or `interval`, which may be `within` an exact type. An interval is over numbers: it runs from its first up to, and not including, its last. A point of a role matched by interval is its parent and a number, written in decimal with no leading zero. A take takes one unit unless it states more. That holds for an agent's keys as for a resource, so one engine can attend every key under a prefix.

### 3.2 One declaration

One form declares an agent, a kind of claim and a role. The everyday words stay: `register`, `claim take` and `seat take` are one act, `take`.

| Field | Meaning | An agent, by default | On a footprint, by default | In a scope with a rulebook |
|---|---|---|---|---|
| `scope` | where its seats exist | a key | a type of resource | as declared |
| `places` | how many units the holds that cover one seat may take: `1`, a number, a range of two numbers, or `any` | 1 | `any` | as declared |
| **[awaits the model]** `on_full` | what a take meets when no place is free: `refuse` or `gate` | `refuse` | `refuse` | `refuse` |
| `eligible` | who may take it: principals, or a party expression | the principal that declared it, and whom it or the owner offers by `assign` (§7) | the parties of the compartment | as declared |
| **[awaits the model]** `lands` | when a take lands: `take`, `appoint(<by>)`, `confirm(<ask>)`, `lot` | `take` | `take` | as declared |
| `lease` | `none`, or a silence and what breaks it: the holder's *presence*, or *work* under the hold | broken by presence | broken by work, or by a heartbeat that names the hold | broken by work, or by a heartbeat that names the hold |
| `keepalive` | whether a heartbeat that names the hold breaks its lease, where presence does not: `yes` or `no`; with `no`, only work does | `yes` | `yes` | `yes` |
| `term` | the time after which a hold ends, counted from its take. A renewal does not move it, and a successor by `transfer` has what is left of it | none | none | as declared |
| `delay` | how long a place that lapsed, and was not released, stays unavailable, counted from the time the lapse fell due | none | as declared | none |
| **[awaits the model]** `cooloff` | how long a former holder must leave the place open | none | none | as declared |
| **[awaits the model]** `removable` | by whom, through what, on what grounds | the owner | the owner | as declared |
| `vacant` | who has its duties while nobody holds it | nobody: what is owed waits | nobody | the scope's owner |
| **[awaits the model]** `listed` | who is told who holds it | the scope, as the directory | the scope; or only on collision | the role's own rule |
| **[awaits the model]** `crossings` | whether holders whose regions overlap are told | no | yes | no |
| `carries` | the norms a holder has while it holds, and whether it is a member of the scope's party | to show what it is handed | nothing | as declared, and membership |
| **[awaits the model]** `assigns` | whether an assignment by its holder binds at once, `at-once`, or on acceptance, `on-acceptance` | `on-acceptance` | `on-acceptance` | `on-acceptance` |

*Presence* means, for a registration, its heartbeat; for a binding, that some principal attends the seat that holds it. Where presence breaks a binding's lease, its silence runs from the instant that seat was last attended: the later of the binding's take and the last end of a registration of exactly that seat. *Work* under a hold is any admitted act that names the hold as its capacity or as its custody. A lease that states its silence and does not say that presence breaks it, a role with no scope included, is broken by work, or by a heartbeat that names the hold: its silence runs from the take, or from the last of them, whatever its holder's presence. **[awaits the model]** A lease states its silence: by default 90 seconds for an agent's registration and 30 minutes for a claim; a role in a scope with a rulebook states its own, and where it states none its lease is `none`.

A hold **lapses** when it ends otherwise than by its holder's own act: by its lease, its term, a `revoke`, the end of its source, or a restore. A role that states no `lease` has none, so its holds never lapse by silence. A holder whose hold lapsed may not know it, and `delay` is the time that it is given. A standby role, such as on-call in a quiet week, declares a lease broken by presence and a term: it does not lapse for want of work, and it does lapse when its holder's runtime is gone. An endpoint that sends no heartbeat, such as a service that is only rung and then reads, registers under a role whose lease is `none`: its registration ends by its release, its term or a `revoke`, and its door reads `unreached` while its hands go unanswered (§8.4).

**[awaits the model]** `appoint(<by>)` lets a take land only on an offer from the named party. **[awaits the model]** `confirm(<ask>)` lets a take land at once, with the seat's powers gated until the named ask closes for it; if the ask expires instead, the binding ends. **[awaits the model]** `lot` lets a take land only for the party that a recorded draw names, among those eligible. `vacant` names the party that is told what an empty seat owes, and that may act in the seat's capacity for those duties and no others.

While the space's charter declares no role, a principal that has declared no role, by `register` or by `rule`, may `register` at a role that does not stand: the `register` declares that role as the principal's own agent, with these defaults, and takes its seat, in one step. A role is the charter's while the principal that declared it, by a `rule` or by its own `register`, is the space's owner. A rule of the owner's that declares no role, such as a limit, or that amends a role a principal declared, makes no role the charter's. A role a principal declared so admits that principal, and whomever it or the owner offers a seat, until either amends it. A scope's `owner` seat is filled by appointment from the owner of the scope above it, and the installation's by its root credential. On a clean machine that one credential fills the owner's seat of the installation and of its first space. **[awaits the model]** `open` opens an enactment of a protocol under a key, and its opener gains nothing by opening.

### 3.3 Six rules, and three sentences

1. **Taken, never given.** A hold begins only by the holder's own `take`. The admitting step decides on the place's count, so of two takes of the last place the ledger's order admits one. Another party can only offer: the plane hands a task at a door, a holder transfers what it holds to a successor, a party with the power assigns. An offer moves nothing until it is taken. It does not make its taker eligible for a seat: the role's `eligible` still decides the take, and an agent's default names whom it or the owner offers by `assign` (§3.2). A take of a seat does not spend the offer it read. A task has no declaration of its own. It is taken by a holder of the seat it is owed to, whether or not the plane has yet handed it there. Its custodian's `transfer` makes one more principal eligible: the one it names, never its own. A take of a hold that its taker already has renews it, and changes no generation, but at an agent's seat, where a take that presents no incarnation is a new start (below). Silence is never a transfer.
2. **One holder for each place.** For every seat, no take brings the units of the live holds that cover it past the role's `places` in force when it lands. A take that renews a hold adds no unit. A task has one custodian. A place that lapsed stays unavailable for its `delay`.
3. **A generation fences the former holder.** A hold has a generation: its place among the holds begun at its seat, the first 1, and one more at each new start of a registration. Every act made under a hold names it, and is refused once the hold has ended. Outside the ledger a holder shows a **token**: the space's generation, and, where the hold it acts under, the last link of its chain, was of one place when it began, that is where the upper end of its role's `places` was 1 then, the revision of the latest take among the holds of one place in the chain of holds it acts under (§2) that began a hold or started it again: a renewal moves no token. Where that hold was of more places, the token is the generation marked as ordering nothing. A new runtime at a seat of one place that holds a claim of one place therefore shows a larger token than the runtime it replaced. Such a token is larger than any issued before it, so a resource that keeps the largest it has seen refuses a former holder once a later holder has shown its token. Until then it accepts the former one, and a place's `delay` is what covers that window. A resource keeps, for each region, the largest generation it has seen and the largest token of one place in that generation, and compares a token with those of the regions that overlap it. It refuses a token of an older generation, of either kind, so a restore fences every former holder. It refuses a token of one place below the largest it keeps. A token that orders nothing it accepts within its generation, where a token of one place has been seen there too, so a resource never refuses a live holder for good. A token is fixed by a take, and every runtime that acts under that chain shows the same one. A runtime shows at a resource only the token of a chain whose holds cover that resource, the one last issued to it for that chain. Neither the plane nor the resource can hold it to this: a token carries no mark of its hold (§9, clause 12). It fences a place for one. Where a hold has more places, its holders hold together, and their tokens order nothing among them. Nor does anything fence among the runtimes of one seat, a pool: they show the one token that the claim their seat holds fixes. A role that guards an effect which only one may make must have one place: a claim of more places, as a claim on a footprint has by default, fences nothing but a restore. Fencing is exact inside the ledger and approximate outside it (§9, clause 12).
4. **It ends by the clock or by an act.** By its lease, its term or the end of its source. A hold's **source**, where it names one, is what it was made for: an enactment, a grant or a task. By its holder's `release`, or its `transfer` once the successor has taken. By `revoke`, from a party with the power, which states its ground and takes effect at its entry.
5. **What was owed stays at the thing.** A task sent to a seat is owed to the seat. A holder takes it under its hold, and that hold is the custody's source: when the hold ends, the task returns to the seat, in the plane's hands. The next holder is handed a **brief**: what is open there, with what has been said about it; the endings past the position shown at the seat (§4.6); and what the seat is itself owed. It is never handed a replay.
6. **Those who relied on it are told.** The holders whose regions overlap are told, as `crossings` declares (§3.2).

- **A hold confers what its role carries, and nothing else.** A claim carries nothing: one of one place fences. So taking a claim on a patient's record makes nobody a reader of that record.
- **The same principal supersedes itself.** An **incarnation** is the generation of a registration, and a runtime that reconnects must present the one it held. A take of a seat that its principal already attends, which presents no incarnation, is a new start: it renews the registration under a new generation, and the runtime it replaces is fenced and told. A take that presents the current incarnation is the same runtime: it renews the lease, and changes nothing else. So the replicas of one runtime share one registration: each presents the incarnation that is live, any of them may renew it, and they share its door, its cursors and its token. A replica that presents none is a new start, and fences the others. A replica learns the live incarnation from its registration, which its principal may read, as a fenced runtime of the same principal always could. Replicas that share one incarnation are one runtime, for the property L5 (§11), and what any of them reports as shown at a seat counts for them all. A take that presents an older one is refused, and that runtime must stop: it must not use the live incarnation to come back. A **replica** is a runtime that its principal starts to share the live registration.
- **A change to a role revokes nobody.** **[awaits the model]** It reaches live holds after its notice period, which is as long as the scope's rule on amendments says, and nothing where it says nothing. Where `places` shrinks, takes are refused until the count is within it.

### 3.4 Down to a door, and up to a capacity

Only a registration has a **door**: how the plane reaches a runtime. A door opened on a hold that is not its opener's, or on an id that names no hold, is refused `not_holder`; on its opener's own hold that is no registration, `not_a_registration`. So delivery resolves downwards. What is sent to an agent's seat is handed at the door of the principal that attends it. Where an agent declares more than one place, several runtimes run at one address, which is a pool. Its runtimes are of different principals, since a principal's own second take is a new start (§3.3): each must be eligible as for any agent, the declaring principal and those that it or the owner offers, unless `eligible` says otherwise. The plane then hands a task at the door of every runtime there, and the first take lands: it chooses none of them. What is sent to any other seat is told to each of its holders through that holder's own address. Authority resolves upwards along the same chain (§2).

## 4. Saying and owing

### 4.1 The message

A **message** is what one party says to another, on its author's own word. Its envelope holds its author, the party it is `to`, what it is `about`, its thread, and an optional kind with typed fields as they were said. It is written once. It has no custodian, no position, no deadline and no ending, and nothing is ever owed on it.

A **thread** is a key. A message about a task, a set or a message is in that fact's thread, and a message about nothing starts one; nothing else has a thread (§4.3).

### 4.2 The task

A **task** is the one record of what is owed about a message. A `send` opens one at each address the message is to: that address's **copy**. **[awaits the model]** A `promise` opens one that its author owes to the party it is `to`: its custodian is its author's seat, it is taken on from the start, and if the hold under which it was promised ends, it returns to that seat still taken on (§3.3, rule 5). A task names its message and holds no content. It holds what is owed: its parties, its deadline, its typed fields as they are owed, its custodian, its position and its ending. Those fields are stamped when the task opens. Every task has a deadline: its sender's, or the default of its kind, or, where its kind states none, fourteen days. It is counted from its send's admission, gated or not. What a task declares changes only by `amend`, which leaves a message and gives the task a new generation; a budget is never amended.

A copy's addressee is one of its message's `to`, and a copy's stakeholders may read its message. For one message and one address there is at most one task, unless the send asked for more (§4.7).

### 4.3 Joining

**A `send` about an open task, by one of that task's two parties, its sender and the seat it is addressed to, to the other, opens no task.** The message joins that task. It is served to the other party by notice, shown with the task or as news, evidenced once the position shown at that party's seat passes it (§4.6), and covered by the task's custodian and its ending. If nobody holds the task at that moment, the message waits at the seat with it, and the next holder's brief carries it.

- An `answer` is a joined message that also discharges: it ends the task, or it counts in an ask.
- A custodian's joined message may name a time to reply by. It is then a **question**: the task reads `input-required`, and its own deadline does not run until the sender's next message about the task, or that time (§5). A later question replaces the time to reply by, and the pause keeps its start. A question on a copy under a line stops that copy's clock, and its set's deadline does not move. The pauses of one task, taken together, never exceed the task's own length, from its opening to its deadline as first set: past that, a question is a message and stops no clock, and one that would cross it stops the clock only up to it.
- A message about a closed task, or from a party who sees it and is neither of its two, or to a third party, opens a task of its own. To cite a task without joining it, a message carries it as a reference. A message is about a task, a set or a message alone, which `about` names by its id: one about a fact of any other kind that its sender may see, a hold, a grant, a record or a gated act among them, is refused (`not_a_thread`), and one about a fact its sender may not see, a task, a set or a message among them, or whose `about` is the id of no fact, a seat's address or a declared name included, as a lookup that missed (`no_such_fact`, §8.1), and records only what fell due on its author's own facts (§8.1, "What a refused act commits"). Who sees a fact is §8.3's.
- A joined message opens no task, so the cap on what an address has open never counts or gates it. It counts against its author's rate and against the pair's limit, as any message does, so a conversation inside one task cannot run without bound. An answer counts against nothing.

### 4.4 Custody is not debt

From admission the plane has the task.

- **At an agent's seat** the plane **hands** it at the door, and records the hand before the call. The runtime **takes** it, by a reply at the door or by any act on it; a signal is not an act, so a pull of a task that was handed and not taken is refused whole (§4.6). **That take moves custody, and lays no duty on the agent.** The runtime owes one thing: to show the task, or to give it back. A task taken at a door and not fetched by a pull within a line on the time it spends `taken` is taken back by the plane and handed again, as a new attempt: the reply `taken` ended the last one (§8.4, rule 4), so this is no repeat. Where the hand was a bell, no content left with it, so this is the door's, and it counts towards neither of the task's lines (§4.5). Where it was a push answered `taken`, the content left with it, and this counts as a showing whose turn ended unfinished (§4.5).
- **At any other seat** there is no door. The task is told to each holder, and it is taken only by a holder's own act. That act is a taking on. A task that one holder has is acted on by that holder alone: another's act on it, or an act by a party that holds neither the task nor its seat, is refused `not_custodian`, and any act on a task that waits at a cap is refused `gated`. Another holder's message about it is no act on it: it is the seat's word, and joins the task (§4.3).
- **A turn that showed the task and ran to its end has seen it through:** the turn fetched the task, and its cursor shows that the task was shown (§7). Unless the seat has taken the task on, the runtime completes it, with the detail `attention`.
- **The seat owes only by its own act.** A task is **taken on** by the first act of an agent on it, other than one that ends its part (an `answer`, a `refuse`, a `release` or a completion report): a message about it, a report on it, or its own take at a seat that parties hold. These three, and no others: a signal takes nothing on, and nor does a take at an agent's own seat, nor a successor's take: a transfer moves custody, not duty, and the task keeps whether its seat had taken it on. From then the task is open in the seat's name until it ends, and attention no longer completes it. A take of a task is made as the agent's seat it names, and the custody is held as that seat. A successor that a `transfer` named and that holds no place at the task's seat takes it under its registration of an agent's seat it attends, and acts on it only as that seat.

**[awaits the model]** A `promise` is taken on from the start. **[awaits the model]** So is an assignment under a role that says `assigns: at-once`: the duty exists at once. Custody still moves only by its take.

### 4.5 Endings, positions and milestones

A task ends exactly once, and the party it is owed to is told which way.

| Ending | Ended by | Detail |
|---|---|---|
| `completed` | its custodian | `attention`, `answer` or `report` |
| `refused` | the seat addressed | with a reason of one class: `declined`, `failed`, `gone`; `declined` where none is given |
| `canceled` | the party it is owed to, or a party with the power | work done is not undone; `at the close` where its set's close canceled it |
| `expired` | the clock | its deadline passed |

A task's or a set's **detail** says how it ended, in one of these words and no other: `answer`, `report` or `attention`, the act that completed a task; `declined`, `failed` or `gone`, the reason a task was refused; `at the close`, a copy that its set's close canceled; `line met`, a set whose line was met; and `stop`, `proceed` or `escalate`, the default of a set that ended `refused` or `expired`. Any other ending has none.

A task is completed by one of three acts of its custodian: an `answer`; a `report` of kind `completion`; or `attend`, which a runtime makes when a turn that showed the task has run to its end. At a seat that parties hold, only a holder that has taken a task may refuse it. At an agent's seat the runtime refuses by an act, which lands the take first (§8.4, rule 3), or by its door's reply, which lands none.

**[awaits the model]** Where a rule requires a witness, a completion is gated, and the task reads `unverified` until the record exists. A completion after the ending is recorded as evidence and counts for nothing. **[awaits the model]** A kind may declare a grace: the task then stays open for that long after its deadline, for a completion that a witness confirms was made in time.

A task's **position** is a view: `gated` (read of a task that waits at a cap of its address, §6.7; a send that waits at its gate, §5, has no task yet, and its author reads the same word of the act); `waiting` (the plane has it, whether or not the seat had taken it on before); `taken` (a holder has it in hand, and nothing is owed yet); `working` (a holder has it, and the seat has taken it on); `closed`. Two more are read off other facts: `input-required`, while a question is open; and `set aside`, after the plane has taken the task back at one of two lines. Either is then the task's position, in place of `waiting`, `taken` or `working`. The first counts **showings** in a row: those since the last showing whose turn finished for the task, each counted once its turn has ended unfinished, and never while it is open. It is read at each pull and at each push showing. A showing is a turn that fetched the task by a pull (§4.6), or, where the content left with a push, a push answered `taken` that was never fetched (§4.4) or a push that got no answer (§8.4, rule 2). A push showing has no turn: it counts as one whose turn ended unfinished, when it is charged, and a later showing whose turn finished clears it as it clears any. A turn finished for the task when the registration that pulled it, at that incarnation, ended it by `attend` (§4.6), or made an act on the task while the turn was open: `answer`, `refuse`, `release`, a report, or a message about it. An act of anyone else, or of a later incarnation, finishes no turn; one act finishes every turn of that registration then open that fetched the task. So a turn that works a task the seat has taken on, and is ended by `attend`, has finished, though it wrote nothing about the task. Its line is 3, by default, and the task is not shown a fourth time: the count is read at each pull that names the task, and at each push that would show it, and never by the courier in between, and where it has met the line the task is set aside in place of being shown, the pull's other tasks shown as they would be. *Since* the last showing whose turn finished is by the revision of the pull that made each showing: a turn that pulled later and ended unfinished counts, though a turn that pulled earlier finished after it. The second counts the task's `release`s, by which a runtime gives a task back as no fault of the task. Its line is 12, by default: the twelfth release sets the task aside, in the step that records it. A release costs nothing against the first line. A turn that finished counts towards neither, so a task that is worked in many turns is never set aside for that. The deadline stands over both. A task that is set aside stays with the plane and is not handed again by itself: its sender and the scope's owner are told, a party with the power may offer it again by `assign`, naming no taker, which is a **redrive**, and otherwise it expires at its deadline. A redrive starts both of the task's counts again, and the ledger keeps how often the task was redriven, so a rule may set a line on that.

Each custody keeps the seat that held it and the first time the task was **handed**, **taken** and **shown** under it: its milestones. **Handed** is the hand its take answered, at the time the plane recorded it; a take by act has none. **Taken** is its take. **Shown** is the first pull under it that fetched the task. A pull is under the custody that held the task at the revision the pull saw: only its custodian can pull it (§4.6). The time of **shown** is when that pull was made, or, if later, when the latest entry it had seen was made. **[awaits the model]** What a runtime cannot evidence reads `unknown`.

### 4.6 Heads and cursors

Each seat has a **head**: a counter that advances in the step that records anything served to it, each by its word: `task`, `joined`, `ending`, `crossing`, `aside` (set aside), `unreached`, `ask`, `judged-gate`, `unanswered`, `record-below-floor`, `notice`. A registration reports two **cursors** against the heads of the seats it covers: taken through, and shown through. Each is the space's generation and a position on a seat's head. They are signals. An ending and a joined message are evidenced as shown when the second cursor passes them, and a post when that cursor passes the post's revision. A task is evidenced as shown by a third cursor, which names it and is no position. A sender is told only whether what it sent was taken and shown. The position shown at a seat is the furthest that any registration at it has reported in the space's present generation, one for the seat; where none has, it is before the first item. A read of a seat's news gives what stands on its head past that position, in the order served, but what is work there: its tasks, an ask and a judged gate. Each item of it carries its **mark**: an opaque text that holds the space's generation, the seat and the item's position on that head. A cursor for what came back, the second of the two cursors, gives back the mark that the last item shown carried: it moves the position shown at the seat to just past that item, and never back, and it evidences no task. One whose author does not attend the seat moves nothing and is not refused, whatever its mark. Of the rest, one whose mark is not that of an item on that head, such as another seat's or one of an earlier generation (§9), is refused, and one that is not past that position moves nothing and is not refused. A cursor that names a task holds no generation and moves no position on a head: where the task's custodian reports it, the task is evidenced as shown until that custody ends, and from anyone else it changes nothing and is not refused.

**What a head holds** (generated from the reference model):

| Word | Served to | In the step of |
|---|---|---|
| `aside` | the task's sender, and the scope's `owner` seat, whose head is read as `owner` | a task set aside |
| `ask` | the next seat of the escalation | an escalation |
| `ask` | the seat the ask is to | the ask |
| `crossing` | each holder of the two holds | a take that crosses another hold |
| `ending` | the act's author | a judged gate's end; a revoke of its author; a default of `stop`; a gated act's end at its pass; a gated act's expiry |
| `ending` | the plan's author | a plan's end at its apply |
| `ending` | the set's sender | a set's close |
| `ending` | the task's sender, or its set for a copy | a task's end |
| `joined` | the task's other party | a joined message |
| `joined` | the task's sender | an answer |
| `judged-gate` | each seat of `vacant` | an escalation on silence |
| `judged-gate` | each seat of the judging role, or of `vacant` where none is held | a send that a judged clause gates, one clause after another |
| `notice` | the subscriber's seat | a notice that a subscription serves |
| `record-below-floor` | the act's author | a judged record below its floor |
| `task` | the address | the start of a task that waited at a cap; a task's opening, unless it waits at a cap |
| `unanswered` | the task's address | a question's time to reply running out |
| `unreached` | the registration's seat | the start of `unreached` |

A runtime **pulls** what it will show as a turn opens: it names the turn, and the tasks it fetches among those it holds in custody at the seat. A pull is made as an agent's seat its author attends, and names the seat its tasks are at. A task it names that is not held at that seat, as a seat that the registration of the seat it is made as covers, is not held, and the pull is refused whole. A pull that names no task, an empty list included, is refused. It fetches the tasks in the order of the seat's head, each once, whatever the order it names them in; a task served to the head more than once takes its first place there. A pull is a signal: it lands no take and takes nothing on, and its place in the order is the revision it saw. For each task it names, the plane keeps one showing for each turn, and only where the runtime holds the task in custody, for the line of showings (§4.5). A turn may pull again while it is open: a task it fetched before is not shown again for the line, and what it fetches anew is added to what the turn fetched. Where another custody holds the task by then, the plane keeps that pull too; a read of the turn names each task once. A task that is held and not fetched is not shown. A turn's name belongs to the registration that pulls it, at its incarnation (§3.3), as an id belongs to its author (§9, clause 3): the registration of the agent's seat the pull is made as, and the turn is open at that seat and at every seat that registration covers. A turn whose registration ends or starts again has ended unfinished: only that registration may end the turn by `attend`, or name it on a send (§10), and a pull that names a turn that has ended is refused. A turn that its runtime has not ended by `attend` within a stated time, one hour by default, counted from its first pull, ends unfinished, and its name is then refused. A runtime must end each turn by `attend`, naming the turn (§7). A turn that its runtime did not end by `attend`, and in which it made no act on a task, did not finish: for that task it is a showing whose turn ended unfinished (§4.5). Fetched and seen differ. A showing, which the line counts, is a fetch by a pull, and the first under a custody is its milestone `shown` (§4.5). That the agent saw it is what the cursor says, which is reported after the showing, and by which `attend` completes a task (§7).

### 4.7 To more than one

A send opens one task at each address it names. A send to a selection names an explicit list of seats, each once, and the entry records its digest; a selection of no seats is refused (`empty_selection`). It is applied as exactly that list: the plane resolves no description of whom to reach, and keeps no list of a runtime's instances. Against the rate and the burst it counts once for each address; copies above one are for a send to a single seat, and count once each (below), so with the defaults a send to more than ten addresses is refused by the burst (§6.7), and a selection that states copies other than one, none included, is refused (`copies_on_a_selection`). A send to a selection may name a capacity, as any act may (§2), and opens each task in it; one that states what it is `about` is refused (`about_on_a_selection`), whatever that names, an id that names nothing included: a joined message joins one task, and a selection opens many. A list that a runtime gave in answer to a message is cited by reference (§4.3). A member whose agent has retired since at its key answers `gone` at its door (§8.4, rule 2). A seat is one address, so a send to a seat is a plain send: one task, owed to the seat, taken by one of its holders. Two parameters, set apart, cover the rest.

- **`copies`** is how many tasks an address is given: 1 by default. A send that opens a task at one seat and states a count below one, none or a negative count, is refused (`no_copies`); a selection is refused for any count but one (`copies_on_a_selection`, above), and so is a joined message, which opens no task (`joined_takes_no_copies`, below). A number above 1, at a seat, opens that many copies there. One principal holds, or has held to its end, at most one copy of what was said at one seat, however its take lands: custody records the principal that took it, and this rule, the line and P1 count that principal, whichever agent's seats it acts as. A principal that released or transferred its copy may take another, and so may one from which the plane took its copy back, by a lapse, a set-aside, a take-back or a restore; one whose copy ended while it held it, refused or otherwise, may not. A send for more copies than the seat has places is refused.
- **A line** is how a set of copies closes. In this version it is one of five named closing rules: `one`, met by one; `k_of_n(k)`, by k, which is at least 1; `majority`; `all`; and `none`, which closes on no number, so that the set always runs to its deadline. What a line counts is the copies that ended `completed`, by an answer, a report or attention (§4.5), each for a distinct principal among the copies at one seat, and the copies at different addresses each on its own, or for an ask its answers, each principal once. **[awaits the model]** Only answers of the kind that counts are counted. `all` is every copy, or, for an ask, every member of the expected set; `majority` is more than half of them. A line whose number is above the copies, or above the expected set, is refused, as a line over a single copy is. Without a line, each copy ends by itself, and the sender is told each ending, each served apart; a door may fold the notices it pushes. With one, the plane holds one more task for the set, as it does for an ask, and the set's deadline is the deadline of every copy. Each copy is then owed to the plane, which holds the set: its ending is served to the set's tally, and counts only before the close: what the tally counted then stands, and a later ending, such as a detached copy's, changes neither it nor the set's ending, already told. Only the root is canceled, by its sender (below), and a copy is neither canceled nor amended alone: its sender's cancel or amend of one copy is refused (`cancel_the_root`), whether the copy is open or has closed. That check comes after the check of whose the copy is (`not_owed`), and before the check of its close (`closed`). The plane closes the set once, and the sender is then told one ending, the set's, with its tally, and never the copies' endings apart. `rest` says what the close does to copies that are still open: `cancel`, which is the default, ends them, and `detach` leaves each to an ending of its own, by its custodian or at that same deadline. So a copy may outlive the close, and never the set's deadline. A cancel of the root ends every copy, whatever `rest` says. An ask is never refused: it runs to its deadline. **[awaits the model]** `reveal` says what is shown before the close: `open`, which is the default, `sealed`, or the tally alone. A set's default, below, is `stop` unless its sender states another. A line over a single copy is refused, a selection of one seat included; an ask's line is held to its expected set alone, so an ask of one member may state one.

| A set ends | When | Its default applies |
|---|---|---|
| `completed` | its line is met | no |
| **[awaits the model]** `completed`, by its stop kind | its stop kind reaches its number, and its tally then says `stopped` | no |
| `refused`, with the reason `failed` | every copy has ended and the line was not met. Under `none` this never happens: the set runs to its deadline | yes |
| `expired` | its deadline passes | yes |
| `canceled` | its sender cancels the root | no |

The default says what follows for an act gated `--after` the set's close (§5). The act passes when the set completes. When the set ends `refused` or `expired`, `proceed` lets it pass, `stop` ends it, and `escalate` puts the same ask to the next party of the ask's escalation, as its whole expected set, with the same line and the same length of deadline, and the act waits on that ask; where no party is left, or the line's number is above the new expected set, `escalate` reads as `stop`. A set of copies has no escalation, and its `escalate` reads as `stop`. Where `proceed` does not apply, the default is `stop`. A set on which no act waits has nothing for its default to do: its sender is told its ending, as for any set.

An `ask` adds an **expected set** of seats, frozen at admission, to which the asker may add, by an `ask` naming it, until the close, and may add an **escalation**, an ordered list of seats. An `ask` that adds to a set of copies, which has no expected set, is refused (`not_an_ask`). It is served at the seat it is `to`. **[awaits the model]** It also adds the kind of answer that counts, and a kind that stops it, with a number. An answer is made under the member's seat in the expected set, and not under a custody. It counts once for each principal. A later answer by the same principal replaces its earlier one until the close, under whichever member of the expected set it was made. So an ask's answers count once for each principal, whichever members it answers as, unlike a line over a selection. A completion, unlike an answer, is never replaced. After the close an answer is recorded as late and counts for nothing. Who sees a set is §8.3's: the seats of an ask's escalation are not among them until the escalation puts the ask to them, as its new expected set. An answer naming a set is refused `answer_a_copy` for a set of copies and `not_asked` from outside the expected set, where its author sees the set, and otherwise as an answer of a task it may not read (§8.1). **[awaits the model]** `proceed` on silence applies only if enough of the expected set were shown the question, by their cursors: all of them, unless the ask states a smaller number, which is then met when that many members were shown it.

**Examples** (generated). A seat in a row has as many places as its copies need.

| Before | The act | What follows |
|---|---|---|
| 2 copies at a pool, line `one` | a copy completed by attention | the set ends `completed` |
| 2 copies, line `all`; p1 attends two seats holding the seat | p1 takes the second copy | refused (`one_copy_each`) |
| p1 completed one | p2 completes the other | the set ends `completed` |
| an ask to k1, k2 (p1) and k3 (p2), line `all` | p1 answers as k1 and as k2; p2 as k3 | 2 counted, not met; at the deadline `expired` |
| 3 copies, line `majority` | two completed | the set ends `completed` |
| 2 copies at one seat | line `k_of_n(3)` | refused (`line_past_copies`) |
| a selection of 2 | line `k_of_n(0)` | refused (`line_below_one`) |
| a selection of 1 | line `one` | refused (`line_over_one_copy`) |
| two sets of 2 copies, nothing done, one `rest: detach` | their deadline | each set `expired`; its copies `canceled`, the detached ones `expired` |

A message with several copies is their **root**: the receipt of the send that opened them names the message; `wait`, `cancel` and a redaction name it too, and act on every copy; a copy with no line may also be canceled alone. Under a line the root is their set: the receipt names the set, and a cancel that names their message cancels the set, as a cancel of the set does, and its entry names the message, then the set. A joined message takes no copies and no line: one that states any count of copies other than one, none included, or a line, is refused (`joined_takes_no_copies`).

## 5. Waiting, and time

**Every act and every fact is in effect from a start until an end, and each is a time or a condition over the record.**

An act that must wait is **gated**: recorded as an entry, and not in effect. It waits because a rule says so, or because its author said so: `--after <condition>`, or `--plan`, which waits for the author's own `--apply` of the same digest. **[awaits the model]** An author may also say `--not-before <time>`. A plan changes nothing, and its answer holds its digest and the epoch it was made against. Its digest covers the capacity it is made in, a hold or a grant, as it covers what it says: the same act planned in another capacity, or in none, is another plan, and an `apply` of the one digest never passes the other. For a send it also holds how many tasks it would open, and the selection's digest; for a change to a rule, what would be added, changed and removed, which changes tighten, what they touch, and the notice each needs. Its addresses, its shape and the caps are decided when the plan passes; what it checks when it is made is in §8.1. A plan of a send to one seat is a plan of a selection of that seat, whole: it keeps and digests what a selection's plan does, and copies, `about` or a line that it states end it at its pass with a selection's codes. A send to one seat that needs those, a gate or a time to reply by is made at once, not planned. A selection is frozen by its digest, so a plan's pass opens exactly the tasks it counted, some of them perhaps gated (§6.7), or the act ends. The entry says what it waits for, as `waits`: `approval`, or `[approval, <principals>]` in the order of their names where the gate names its witnesses, or `[approval, <principals>, named]` where it asks one of them whoever it is; `[judged, <clause>]`; `{set: <id>}`; or `apply`. It says when it expires: at the time its author stated as its expiry, or else at the deadline its author stated for what it would open, or else after 24 hours. **[awaits the model]** `--not-before` states when it may start, and is no expiry. **[awaits the model]** Where a gate is a queue, what waits passes in the order of its revisions, unless the owner has declared another order. Until it passes, only its author and those whose record would let it pass can see it. Those are, for a rule's gate, any one of the parties the rule names as its witnesses, or the scope's owner where it names none (§6.1), never the act's author's principal (§6.3), and one such record lets it pass. An approval gate asks a **distinct** witness unless it says otherwise: one the act is not made by or for (§6.3). A gate marked `named` asks one of the principals it names, whoever it is, the grantor of the act's grant among them; and the plane knows no other mode, so a gate that names another is refused `undeclared`; for a judged clause, the holders of its judging role (§6.4); for `--after` a condition, nobody's record: the acts that make the condition hold, such as the answers that close a set, let it pass; for `--plan`, its author, by `apply`. **[awaits the model]** For `--not-before`, nobody: the clock. Acts that wait on one another pass in one step.

When the condition holds, the act **passes**. At the pass the plane must read again: the state the act names; the capacity it was made in, at the generation it named; any clause suspended since; and every measure, but not a send's turn, which its admission read: the parent it fixed and the budget it gave stand, and no budget is read again (§1.5, §10). The rate, the burst and the limit for a pair, which counted the act at its admission, add nothing; the repeats guard leaves the act itself out; the caps add its tasks. Its capacity and the repeats guard are read before the pass is recorded, and an act they stop ends with no `pass` entry: one whose capacity, a hold or a grant, has ended by then ends `capacity_gone`. At a plan's pass the order is its capacity, then its shape, then the guard on repeats, all before anything opens. The caps are met after it, as its tasks open. They open in its author's `send` stated `to` its addresses (§1.1), in the capacity the act was made in, recording the turn the act stated: after the `pass` of an approval, a judged record or a set's close, and in a plan's `apply`. A gated send meets the caps at its admission, where past the cap of gated tasks it is refused, and again at its pass. If a check fails, the act ends and its author is told; but a task past the cap of unattended tasks, or its principal's share of it, is gated, as at admission (§6.7). A plan's pass is its author's `apply`: a check that fails ends the plan and releases what it held; an apply refused at admission, because its author no longer attends the seat, leaves the plan waiting. An `apply` of a plan that no longer waits, however it stopped, a plan that passed included, is refused `plan_ended`, and the refusal carries how the plan stopped waiting: `passed`, `expired`, or the code it ended with. An `apply` of a digest its author never made is refused `plan_digest`. **[awaits the model]** `revoke` may name a gated act. Every ending of a gated act that is not a pass, a refusal at its pass, its expiry or a revoke, tells its author.

A fact ends at the first of its ends: a **deadline**; a **lease**; a **term**; the end of its **source**; or a condition. A task sent under another (§10) does not end with it: the task it was sent under is not its source. Where a hold's lease and its term end at one instant, the end recorded is its lease's. One parameter says who may move each: a term, whoever conferred it and nobody else; a lease, the holder, by what its declaration says breaks the silence; a deadline, the party owed, by `amend`. Silence counts only while the plane could have admitted a renewal. An **interruption** is a time in which the plane could admit nothing for the space. Deadlines and terms are times, and run through it. After it, every lease that had not run out before it starts its whole silence again, and so does a turn's time (§4.6). A hand outstanding at a door when an interruption began is the door's, whatever followed it, and counts towards neither of the task's lines (§8.4, rule 2). One that had run out has ended at its time, whether or not the end was yet recorded.

One pause exists, and no general one: the question of §4.3. If the time to reply passes with no reply, the custodian is told, the clock runs again from that time, and the custodian may refuse the task, with the reason `failed`.

## 6. Rules

### 6.1 Norms, layers and epochs

**[awaits the model]** A **norm** has these parts: who is bound, to whom it is owed, a modal (`must`, `must_not`, `may`, `can`), an aim, when it applies, by when, a witness, an effect, and parameters. A rule is a norm declared at a layer. A commitment is a norm that a party makes for itself.

**[awaits the model]** Rules sit in four **layers**, and a layer is defined by who writes it. The **grammar** is this specification, and ships with the plane. A **charter** is what the owner of a scope writes for it. **Conventions** are what a group adopts for its own members. And each party has its own commitments. Three laws hold between the layers.

**[awaits the model]** 1. **Validity.** A fact is valid only if the act that made it was empowered by a rule in a slower layer. The chain ends at the root credential of the installation, which is installed and not derived.
**[awaits the model]** 2. **Narrowing.** A faster layer may narrow what a slower one leaves open, and never widen it. The same law runs sideways: whatever one party passes to another, a power, a read grade, a budget, a footprint, a deadline, can only be narrower than what it has: a power that permits no act, over no region, that the other does not; a read grade at or below the other, existence below envelope below content; a budget of no more, on any meter, than the giver has left (§1.5); a footprint that the other covers; a deadline no later than the other. A declared `may` is a floor: a faster layer cannot narrow it away.
**[awaits the model]** 3. **Pace.** Every change to a rule is prospective, and starts a new **epoch** of its scope's rulebook, numbered one more than the last. An epoch records who applied it, the digest of the plan it applied, and the commit its author states the change came from, or that it states none. Every act is stamped with the epochs in force, and decided under them (§9, clause 11). A registration records the epoch that its principal accepted, which is the epoch in force when it registered until it accepts a later one, and no consequence falls under an epoch that the party's registration had not loaded.


**[awaits the model]** A change of rule meets what is open thus: a gated act is decided under the epoch of its admission (§9, clause 5); acts on a task, under its own epoch until the change's notice period ends; a live hold is never ended by it; an open set keeps what its send stated; a guard's value reaches an open turn at once.

Law 2 already holds for a power passed on by a grant: it confers only what its source empowers, and nothing once that source has ended (§2, §10).

A **scope** with a rulebook is an installation, a space, a compartment or an enactment, and scopes nest. Each has one built-in role, `owner`, whose seat carries whatever no rule and no other seat has given to somebody else.

### 6.2 Conditions and lines

A **condition** may read three things and no others: the fields of the act; the fields of the facts the act names; and measures. **[awaits the model]** It reads the clock as the time of the entry, and as a time of day in a declared zone. **[awaits the model]** A condition is an expression in CEL. **[awaits the model]** It must be type-checked when its clause is declared, and evaluated in process: it always terminates, and it makes no outside call.

A **line** is a threshold on a measure. At admission a line has one of three effects: `refuse`; `gate`; or `log`. By the clock it has one of the plane's reactions (§8.2). A limit, a guard, a cap, a seat's places, a closing rule, an objective's target and the two thresholds that set a task aside are each a line.

**Which side of a line.** Every number in this text is read by one rule. A count is **past** a line when it is more than the line's number; a count equal to the number is within it. An act is counted with itself: the count compared is the count with the act in it. A part of a line, such as a share, is compared as it is, with no rounding. The repeats guard alone counts without the act. A line that ends or closes something, a closing rule, an objective's target and the two lines that set a task aside, is **met** when its count reaches its number. A time is reached at its instant: a deadline, an expiry, a term, a lease's silence, a turn's hour or a wait ends when the clock reads that time, and a window of a stated length holds what was recorded less than that length before. A line may also be a threshold on a count kept for each task, as the counts of showings and of releases are (§4.5): the first is moved by a signal (§1.3) and read at each pull and push, the second by each release; the reaction that follows is an entry like any other.

**[awaits the model]** A duty carries a deadline and a **consequence**, declared in advance. A consequence falls on a scope, and never on one agent: where an objective binds a group, what follows a miss narrows what is admissible in that scope, or asks its owner.

### 6.3 Distinct parties

`distinct_from` is a constraint between two labels or roles. It compares principals, over everyone who held custody of the thing or filed a report on it, and over whatever was opened under it, which is every task whose chain of parents (§10) reaches it. The message that opened a task is no evidence about it, so the party a task is owed to may witness it. It is applied both ways: a record is refused if its witness's principal has held the thing or reported on it; and while the thing is open, a record already made stops counting in the step in which its witness's principal does either. Once the thing has ended, what counted has counted. A witness's own records about a thing are no evidence against it. "The witness is never the performer" is the built-in case. An act made under a grant to act in the grantor's name is made for her, and its entry records both: so, where a rule asks for a witness distinct from an act's author, the grantor is not distinct from the party that acts in her name. A grant of another power, such as the power to witness, makes nobody's act its grantor's. A rule that wants the grantor's own yes says so: its gate is marked `named`, and names the grantor as the witness (§5). Under a gate that asks a distinct witness, the grantor is refused `not_distinct`, which tells her the act exists, until who may see a waiting act is settled.

**Examples** (generated). Each witness acts as a seat whose role carries the power to witness.

| Before | The act | What follows |
|---|---|---|
| bo holds R | bo witnesses R | refused (`not_distinct`) |
| cy witnessed R; C was opened under R | cy takes C | cy's record on R stops counting |
| cy holds C, opened under R | cy witnesses R | refused (`not_distinct`) |
| an ask to bo and cy, line 2; bo answered | bo is revoked; cy answers | the ask ends `completed`: bo's answer stands |

### 6.4 Judged records

A record may state a **belief**: a number from 0 to 1 that a declared statement holds of one exact state: for an act, its digest (§9, clause 3). A record by a person or a program states 0 or 1. A kind of record whose belief may lie between is declared `judged`: its description is the statement, and it carries at least one planted case for each side. A judged record carries `over`, the state's digest; `belief`; and `by`, what answered and its version. The plane never asks for one, and never reads the state. A party that holds the judging role makes it, through admission, like any record.

A clause whose condition reads a judged kind, directly or through a measure, keeps four rules. Each must be checked when the clause is declared.

1. **It only narrows.** Its effect is `gate`, `log`, or an objective's consequence, and its aim is an act that says something: one that leaves a message or a report. It covers an act whatever capacity it is made in and whatever its form: under a grant, to a selection, with a budget, or of a declared kind. It never gates a `take`, a `transfer`, an `assign`, a `grant`, a `rule` or an `open`: those confer, and nothing is conferred on a belief. No power, eligibility, `lands`, audience, order, closing rule or `refuse` reads a judged kind, and no kind or field is assigned from one.
2. **It starts in `log`,** where it stops nothing; at `enforce` it gates. It names the **answerers** it `accepts`: an answerer is what produced a belief, a model at a version or a program, as the record's `by` names it. Each has its own **floor**, the belief at or above which its record counts. A **planted case** is a state whose right answer was fixed when the kind was declared. An amendment raises the clause to `enforce` only when, for each of them and for each planted case, a record lies on the expected side of that floor.
3. **Silence is declared.** The judging role owes a record within `wait`. When that ends with none, the plane applies `on_silence`, as its own entry. `stop` ends the act. `escalate` tells the party that the judging role's `vacant` names, and waits once more, for the same time: if that ends with no record, the act ends. `proceed` lets the act pass, and records a breach, `unjudged`. The gate's condition is the record, or under `proceed` the end of the wait. At each pass the courier makes, for each act waiting at a judged gate, in the order of their admission, at most one of these reactions, due when the wait it ends ran out; an escalation's second wait counts from then.

**What the courier does at a judged gate** (generated from the reference model):

| The clause's `on_silence`, the acts, the courier | The plane's entries each pass makes, with when each was due |
|---|---|
| `stop`, one act, the courier on time | at 60 s: `end` silence (due 60) |
| `stop`, one act, the courier late | at 150 s: `end` silence (due 60) |
| `escalate`, one act, the courier on time twice | at 60 s: `apply default` (due 60); at 120 s: `end` silence (due 120) |
| `escalate`, one act, the courier late: two passes at one instant | at 200 s: `apply default` (due 60); at 200 s: `end` silence (due 120) |
| `proceed`, one act | at 60 s: `pass` (due 60) |
| `stop`, two acts on one digest, admitted at 0 s and 10 s | at 70 s: `end` silence (due 60), `end` silence (due 70) |
4. **Its readers are named.** The judging role reads what it judges (§10). Those the clause binds are shown that it does. **[awaits the model]** A judged clause never gates a sealed answer.

A record by the act's author's principal is refused (§6.3). One record at or above its floor, from any answerer that the clause accepts, opens the gate. A record serves every act that waits on its digest under a clause of its kind, in the order of their admission. A record by an answerer the clause does not accept counts for nothing and tells nobody. A record below its floor opens nothing: the act stays gated until a record at or above the floor exists, a person settles it, or the act expires, and its author is told of the record. A person's record decides over any judge's, and of several, the latest. A person with the power may record over the same state with a reason, and that record **settles** it: it counts in place of every judge's. For one witness, one state and one version of an answerer there is one record: a second is refused unless it states the same belief, under whatever id (§9, clause 3), and one that does makes no entry and returns the first. A new version of the answerer may record anew, and the later record counts.

| Parameter | Default |
|---|---|
| `accepts`, with a `floor` for each answerer | none: the clause states them |
| `wait` | 60 s |
| `on_silence` | `stop` |
| `vacant`, on the judging role | the scope's owner |
| rollout when declared | `log` |

### 6.5 What a clause may be, and who may read it

- **[awaits the model]** **A clause is shown before it binds.** The plane must return, to any party, the clauses that bind it now, in its role's terms. A principal that the authorization seam admits to a space may read, before it registers, the clauses that would bind the role it is about to take, and the duties and powers of a seat before it takes that seat. It may read nothing else of the space.
- **A confidential clause may only refuse.** A clause may be declared confidential. **[awaits the model]** Those it binds are shown that it exists, at the grade of existence, and that it refused them, and never what it says: its refusal carries a code and the clause's name, and no fix but to ask the scope's owner. It must not gate, and no consequence, measure or line may rest on it, the count of its refusals included, which is kept as every refusal's is (§1.1). It may be in `log`.
- **A clause in `log` stops nothing.** **[awaits the model]** Every clause has a rollout state for each scope, `enforce` when it is declared unless its declaration says another, or §6.4 does: `off`, in which it is declared and does nothing; `log`, in which a breach is recorded for the rule's author and nothing is stopped; `warn`, which is `log` with the actor also told, in the output of its act; `freeze`, in which the breaches that exist when it begins are recorded as a baseline, and only a new one is refused; and `enforce`.

### 6.6 Declared names

A **declared name** is an adopter's word that specialises one closed kind: a role, a kind of message, of report or of record, a measure, a meter, a type of resource, a list of values. A name must be declared before it is used: an act that names an undeclared one is refused (§8.1).

When a kind or a field is declared, the plan of that declaration must list what reads each field: the rules, measures, orders and views that read it. The plane computes that list, from what the ledger holds and from what the same plan declares, so a field and the first rule that reads it may be declared together. A field that nothing reads is reported `unread`. A field that a gate reads must state what binds it to the content: an effector that acts on the field; a witness's record over the field and the content together (§6.4); or nothing, and the plan then says that the gate rests on its author's word alone.

A kind may gain a required field at a new epoch. Acts made earlier are decided under their own epoch, and a measure that groups by the field must say how it treats its absence.

### 6.7 The default guards

The grammar carries a line for each guard but the spend on wakes. An owner's limit sets another value, for all sends or for one kind, under a ceiling that the grammar publishes beside the default: this text publishes one ceiling, five minutes on a door's wait (§8.4), and no other, so every other guard may be set to any value. Guards count principals, but for the limit for a pair, which counts the seat acted as and the party sent to, and the repeats guard, which counts seats. Where the charter names an attribute of identity (§10), the guards that count what one principal sends, which are the rate and the burst, and the shares, count in that principal's place the principal together with the value that the identity seam asserts for the act: each value asserted for one principal is counted on its own, and two principals for which the seam asserts the same value are still counted apart. A principal for which the seam asserts no value, an empty one included, counts as itself. A task counts, until it ends, as the act that opened it was counted, and a wake as the request it is counted as (§8.4, rule 7): as the send that asked for it, or whose arrival owed it. A message counts against the rate, the burst and the limit for a pair when its act is admitted, gated or not, and an answer counts against none of them. The limit for a pair counts the seat acted as and the party sent to, and no principal or value: both are known at every send. A loop that one side spreads over many seats has a limit for each pair of seats; what bounds it is that side's rate and burst, which count each address of a selection, and, for its sends made in turns, the guard on hops (§10).

| Guard | What it bounds | Default |
|---|---|---|
| hops | how deep a chain of sends may go, by the parent of each send, the task its turn fetched (§10). A task whose send had no parent is the first of its chain, of depth 1; a task's depth is its parent's and one more, so a chain holds at most 4 tasks by default. A send whose task would be deeper than the line is refused | 4 |
| rate and burst | the messages one principal says: each act that leaves a message but an `answer`, a joined message included, once for each party it reaches: each address of a selection, each copy, and each member of an ask's expected set, a member added later when it is added; a post once. A plan is counted when it is made, as any gated act is when it is admitted, and read again at its pass, not counted again. Past either line the act is refused. With the defaults, a send to more than ten addresses is therefore refused by the burst, and to more than thirty in an hour by the rate: a wide send, such as a notice to a fleet, needs an owner's limit for its kind in the charter | 30 an hour; 10 a minute |
| repeats | a message that says the same about the same thing as one sent within the window, from the same seat to the same address, while that one is still unattended. Two messages say the same about the same thing when their contents have the same digest (§9, clause 3) and they are `about` the same fact, or both about none: the plane compares digests, and reads no content. Its number is 0, and it counts without the act: a send is past it when one such message already counts. A joined message opens no task, and the guard neither checks nor counts it. A message counts for the repeats guard while it waits at its gate, or while its task is unattended, a task gated at a cap included. Past it the send is refused. It stops a mechanical resend, and nothing else | a window of 24 hours |
| a limit for a pair | exchanges between two parties, the seat an act is made as, never a capacity it names, and the party it is sent to, in either direction, joined messages included: a send to a selection counts once for each address, a send of several copies to one seat once, and an ask once, with the party it is to. An answer never counts. Past it a send is refused | 20 in 24 hours |
| open tasks | what one address may have gated or unattended, counting each task that a send opens there: each copy, and each address of a selection. A task is **unattended** while it is open and has started, no turn has yet shown it and run to its end, and the seat has not taken it on. Past the cap of unattended tasks, or a principal's share of it, a new task is `gated` (§4.5), and past the cap of gated tasks, or a principal's share of it, the send is refused whole: a send's tasks are counted one by one, in the order of its addresses, each with those before it. A gated task starts, in the order of its opening, at the courier's step, where starting it would bring neither its address past the cap nor any principal it counts against past its share: one held at a full share holds back no other principal's. Each principal has a share of each cap | 100 gated; 20 unattended |
| selections | how many seats one selection may name. Past it the send is refused whole | 10,000 |
| showings | how many turns may be shown a task and end with nothing about it, before it is set aside (§4.5) | 3 |
| releases | how often a task may be given back by `release`, before it is set aside (§4.5) | 12 |
| turns | how long a turn may stay open without `attend` before it ends unfinished (§4.6) | 1 hour |
| taken, not fetched | how long a task taken at a door may go unfetched before the plane takes it back (§4.4) | 24 hours |
| wakes | how often a sleeping agent is started, counted over the 24 hours before the call. Arrivals inside a fold wait for its end, and share one call: a wake asked less than the fold after the door's `ok` at that address, or while a call there is outstanding or already due (§8.4, rule 7), is `folded`. Each principal has a share of one half, counted as its send was | 12 a day; a fold of 15 minutes |
| spend on wakes | the estimated cost of a wake, on the meters `money` and `tokens`: for each send, and for each space over the 24 hours before the decision. The estimate is the price that the receiver's card states, and every output shows it as the card's word. Past the line a send keeps its message and loses its wake, which is `deferred` | no line until an owner sets one; the measure is kept from the first act |

A principal's **share** of a cap is the part of it that its sends may fill: one half, unless the owner sets another. Where the charter names an attribute, each value asserted for one principal, and the principal itself where none is, has a share of its own, and only the cap itself bounds them together.

**Examples** (generated), with the defaults unless a row says otherwise. A row on one guard sets the others aside: the rows at the rate, the cap, the share and the pair set the burst aside, and the rows at the cap and the share the rate and the pair too.

| Before | The act | What follows |
|---|---|---|
| with the defaults | a selection of 11 | refused (`burst`) |
| with the defaults | a selection of 10 | admitted |
| 30 messages in the last hour (the burst set aside) | a 31st | refused (`rate`) |
| the same 30, sent exactly an hour ago | another | admitted: the window holds what is less than an hour old |
| 20 exchanges between ana and bo today | a 21st | refused (`pair`) |
| a limit for a pair of 1 | 3 copies to one seat, then another send | the copies count once; the next send refused (`pair`) |
| 20 unattended tasks at bo | a 21st | it is `gated` (cap) |
| a cap of 21; ana has 10 unattended at bo | ana's 11th (past a half share, 10.5) | it is `gated` (share) |
| a chain of 4 tasks, the first sent under no turn (depth 1) | a send under the fourth | refused (`hops`) |
| ana's message to bo, unattended | the same message to bo | refused (`repeat`) |
| the same, sent exactly 24 hours ago | the same message to bo | admitted |

## 7. The acts

The acts are a closed set. Most perform one cell of this grid, on a hold or on a task.

| | By its holder | By the party it is owed to | By an authority |
|---|---|---|---|
| **begin** | `take`; `transfer` to a successor | `send`; `ask`; **[awaits the model]** `promise` | `assign` |
| **change what was declared** | propose an `amend` | `amend`: at once when it asks less of the custodian (a later deadline, or a typed field moved the way its kind declares asks less), as an offer when it asks more | |
| **end** | `release`; `refuse`; and the completions, `answer`, a completion `report`, and `attend` | `cancel` | `revoke`, with its ground |

Beside the grid: `answer` and `post` leave a message, `report` a report, `witness` a record. `attend` is the act a runtime makes when a turn has run to its end. It names the turn: it completes, with the detail `attention`, each task that the turn fetched, that the cursor shows was shown (§4.6), and that the seat has not taken on, and it ends the turn for the count of showings (§4.5, §4.6). Those tasks are among the facts it names, so what is due on them is recorded first (§8.1, step 4): one whose deadline has passed has ended before the attend, which does not complete it, whether or not the courier passed first; a task ends `expired`, and a copy under a line as its set's close at the set's deadline ends it (§8.2). `apply` confirms a plan of its author's own. `assign` also offers a seat: the principal that declared its role, or the owner, assigns it to a named principal, which may then take it, and nothing moves until it does (§3.2). And `assign` offers again a task that was set aside, which is a redrive (§4.5). **[awaits the model]** `watch` leaves a subscription. `rule`, `grant` and `open` change the rules and who is empowered. **[awaits the model]** `redact` removes content and leaves the entry: it is made by the content's author, or by a party with the power. Five signals complete the set: a heartbeat, progress, a cursor, a pull and a wait.

Every write carries an id (§9, clause 3). Every act that moves a fact carries the generation it read. **[awaits the model]** Every wait has a deadline.

## 8. The machine

### 8.1 Admit

For an act by principal `p`, as seat `a`, in capacity `c`:

1. **Authenticate.** The identity seam returns `p`.
2. **Look up the id.** If `p`, as `a`, has an act under this id with the same digest, return its recorded outcome, and what has become of it since: a gated act may have passed. If the digest differs, refuse, and return the act recorded under that id, as its retry would see it. Nothing else is decided first, the author's own hold included, though what an implementation reads, and when, is its own: a `release` whose reply was lost has ended the hold it was made under, and its retry must still be answered.
3. **Resolve and complete.** `p` must attend `a`, or the act is the `take` that makes it so. **[awaits the model]** Stamp provenance, defaults, the epochs in force and the default audience: the fact's stakeholders alone, at the grade of content and as of now, unless its kind or the act states more. **[awaits the model]** The authorization seam is asked here, and the entry records how old its answer is.
4. **Apply what is due.** For every fact the act names, the author's own chain of holds included, every registration by which its principal attends the seat it acts as and the binding an act on a task is made under among them, and for every hold that covers a place the act would take, record first any end that has passed and any start whose time has come: every act, whatever it is, in this one step, so that a link whose lease or term has run out has ended before the act is judged. The ends of holds are recorded in the order of the takes that began them, and the step goes on until none is left: one end may make another due, as the end of a registration leaves its seat unattended, and a binding that seat holds, whose lease presence breaks, then lapses (§3.2), recorded after it. An end never un-ends, so the step stops, and records at most one end for each hold it names. Its principal then attends the seat it acts as while one of those registrations is live, and the act is made under the one §3.1 names among them. Were the act refused, only what fell due on its author's own facts stays (§1.1; "Whose before what"). What falls due elsewhere is the courier's (§8.2), and an act reads it as it stands.
5. **Decide.** The capacity must be a live hold or grant of `a`. **[awaits the model]** Each generation the act names must be current. A power must exist for an act that needs one. A synopsis that the kind requires must be present and well formed (§1.2). Then the norms that match, slowest layer first, and each line gives `refuse`, `gate` or `log`. If any refuses, the act is refused.

**Which refusal.** Admission stops at the first check that refuses, and returns that refusal alone. The checks come in the order of these steps: the id (step 2); the seat the act is made as, and then any lookup the act needs, an address, a name or a capacity (steps 3 and 5); then the rest of step 5. For an act that opens a task, the grammar's own checks then come in this order: the act's shape, in this order (for a selection, what it is about, its repeated seats, then its size, then any copies other than one that it states; for a send to one seat, its copies; then its line, over a single copy before its number); its parent and its turn, by §10's table in its order, the hold of its parent where it states a budget, and hops last; the guards on messages, repeats, the rate, the burst and the limit for a pair, in that order; the caps on open tasks and the shares, address by address, each cap before its share; and its budget (§1.5). A joined message opens no task (§4.3), and its own checks come in this order: after its lookups, the copies other than one or the line it states; then the guards on messages that count it; then any budget it states (§1.5). A charter's lines follow the grammar's, slowest layer first. A plan of a send is refused at its first refusal among the checks made when it is made, in the same order: its seat, its capacity, its parent and turn as above, hops included, the guards on messages and its budget; its addresses' lookups, its shape and the caps are made at its pass; a plan of a change to a rule refuses nothing for what it finds, and its answer lists every finding, in the order of the layers and of the clauses within each. Otherwise, if any gates, the act is gated, and waits for all of them. A breach in `log` is recorded only where the act is admitted or gated. A take is decided the same way however it lands: by a reply at a door, by an explicit `take`, or by an act on a task that was handed. Each first checks the seat it is made as, a reply being made as the seat its door is on, before anything is brought up to date; and each checks that seat again at its decision, once what fell due on its way is recorded, before the checks of the task or of the seat it takes.
6. **Commit.** In one serialisable step: the entry, the facts, the measures and the heads. Answer `ok` only when the entry will survive a failover.

**Whose before what.** A refusal is a function of the act and of what its author may read (§8.3). For each fact the act names, whose it is comes before what state it is in: a fact its author may not read is refused as one it is not party to, whether or not it exists. A take names a seat or a task by its form (§1.1), so a take of a task that names none is refused as a take of a task its author is no party to. A witness names a gated act or a task by its form (§1.1), so one naming an id that names nothing is refused, by the form it names, as an approval of a gated act its author may not see (§5) or as a record over a task it may not see. So too a message about a fact its sender may not see, a thread or another, is refused as one about an id that names no fact (§4.3), and an answer naming a set its author may not see as an answer of a task it may not read (§4.7). There is no exception. A meter's recorder may record a cost on every task, so it sees every task (§8.3), and its cost naming an id that names no task is a lookup that missed (`no_such_fact`, §1.5); an `assign` names a task by its form, the task alone and no taker (§4.5), so one naming a task its author may not see is refused as a lookup that missed (`no_such_fact`), as one naming an id that names nothing is. A take refused `full` is none: it names the holders of the place it would take (step 5), and who holds a seat is told as its role's `listed` says (§3.2), each of whose defaults tells at least a party whose take collides with the hold, which a take refused `full` is; so its author is told only what it may read.

What a refused act commits follows the same law: it depends only on what its author may see. A refused act records what fell due on its author's own facts: the holds of its own chain; for a take, the holds of the place it would take that are held as exactly what the take is made as, the seat it names or, where it names none, its principal; and the tasks their ends give back; and, for a door's `taken` whose task no longer waits for that door, the end of its hand and of the door's `unreached` (§8.4, rules 2 and 8). It records nothing of what it acts on but the plane's `hand` that states a door's reply: not a task's end past its deadline, not a set's close, not a gated act's expiry, not the end of another's hold of a place it would take. A hold of another seat of the same principal is another's: an act is made as the seat it names. Even an entry its author may not read moves the ledger by a fact it may not see; what fell due on what an act acts on is the plane's own step to record, as it would be anyway (§8.2).

Serving and audit are not steps of admission. They follow the ledger by cursor and never fail an act.

**A refusal** carries a code and the fix, and, where a guard refused, the guard by its name in §6.7: `rate`, `burst`, `repeats`, `limit for a pair`, `open tasks`, `hops` or `selections`. The word `refused` names both an act that admission did not admit and a task that its addressee declined, so every output must say who refused: the plane, with the rule, or the addressee, with its reason. Where a lookup missed, an address that does not exist (a seat of a role that is not declared: every key of a declared role exists, §3.1, so a mistyped key is no miss, and its task waits there until its deadline), a name that is not declared, a capacity that is not held, the refusal must also carry the nearest valid values. They are found by **canonical form**, which is the name in lower case with its separators, `-`, `_`, `.`, `/` and spaces, removed, and one final `s` removed, and by similarity between canonical forms: a candidate is a name whose ratio of matching characters to the two names' length (twice the matching characters over the sum of the lengths, the matches found as Ratcliff and Obershelp's method finds them: the longest block the two have in common, then the same on each side of it) is at least 0.6; at most three are returned, the most similar first. Of two longest blocks, the one that starts first in the candidate is taken, and of those the one that starts first in the name that missed; candidates of equal ratio come in descending order of their canonical forms. Of names that have one canonical form, only the first in the order of names is a candidate. This uses no model, and looks only among what the reader may see. The plane proposes, and never picks. A refusal under a confidential clause carries less (§6.5). The codes a refusal carries, and the section whose rule each refuses under, are these (generated from the reference model; part of the rule):

| Code | Refused under | Its case, where no sentence says |
|---|---|---|
| `about_on_a_selection` | §4.7 |  |
| `absence_unstated` | §6.6 | no act: a read of a measure grouped by a field that states no `absent`, where an open task of the kind lacks the field |
| `answer_a_copy` | §4.7, §8.1 |  |
| `binding_unstated` | §6.6 |  |
| `budget_without_task` | §1.5 |  |
| `built_in` | §1.5 |  |
| `burst` | §6.7 |  |
| `cancel_the_root` | §4.7 |  |
| `cannot_hand` | §3.3 | a `transfer` not made by the task's custodian as the seat it holds the custody as, to another seat, or to its own principal |
| `cap` | §6.7 |  |
| `capacity_ended` | §2, §8.1 |  |
| `closed` | §4.5, §8.1 |  |
| `confidential_refuse_only` | §6.5 |  |
| `copies_on_a_selection` | §4.7 |  |
| `empty_selection` | §4.7 |  |
| `fetch_unnamed` | §4.6 |  |
| `field_required` | §6.6 | a send of a declared kind that leaves out a field the kind requires at its epoch |
| `floor_needed` | §6.4 |  |
| `full` | §3.3 |  |
| `gated` | §4.5 |  |
| `grant_ended` | §10 |  |
| `hops` | §6.7 |  |
| `id_conflict` | §8.1, §9 |  |
| `joined_takes_no_copies` | §4.7 |  |
| `judged_confers` | §6.4 |  |
| `line_below_one` | §4.7 |  |
| `line_over_one_copy` | §4.7 |  |
| `line_past_copies` | §4.7 |  |
| `malformed` | §4.6, §9 |  |
| `more_copies_than_places` | §4.7 |  |
| `negative_cost` | §1.5 |  |
| `no_change` | §8.1, §10 |  |
| `no_copies` | §4.7 |  |
| `no_offer` | §7 |  |
| `no_power` | §8.1, §10, §12 |  |
| `no_such_call` | §8.4 |  |
| `no_such_fact` | §4.3 |  |
| `no_such_turn` | §4.6, §10 |  |
| `not_a_registration` | §3.4 |  |
| `not_a_thread` | §4.3 |  |
| `not_an_ask` | §4.7 |  |
| `not_asked` | §4.7, §8.1 |  |
| `not_custodian` | §1.5, §8.1, §10 |  |
| `not_distinct` | §6.3 |  |
| `not_eligible` | §3.1, §3.2 |  |
| `not_fetched` | §10 |  |
| `not_granted` | §10 |  |
| `not_held` | §4.6 |  |
| `not_holder` | §2, §8.1 |  |
| `not_owed` | §7 |  |
| `not_set_aside` | §4.5 |  |
| `one_copy_each` | §4.7 |  |
| `over_budget` | §1.5 |  |
| `overrun` | §1.5 |  |
| `pair` | §6.7 |  |
| `parent_unnamed` | §10 |  |
| `parent_without_turn` | §10 |  |
| `plan_digest` | §5 |  |
| `plan_ended` | §5 |  |
| `planted_case_fails` | §6.4 |  |
| `planted_cases_needed` | §6.4 |  |
| `rate` | §6.7 |  |
| `reason_class` | §4.5 |  |
| `reason_needed` | §6.4 |  |
| `repeat` | §6.7 |  |
| `revoked` | §10 |  |
| `selection_cap` | §6.7 |  |
| `selection_repeats` | §4.7 |  |
| `share` | §6.7 |  |
| `superseded` | §3.3 |  |
| `synopsis_malformed` | §1.2 |  |
| `synopsis_required` | §1.2 |  |
| `synopsis_unread` | §6.6 |  |
| `taken` | §3.3 |  |
| `turn_ended` | §4.6, §10 |  |
| `turn_unnamed` | §10 |  |
| `undeclared` | §5, §6.6, §8.1, §10 |  |
| `undeclared_meter` | §1.5 |  |
| `unknown_effect` | §6.5 | a judged clause whose `reads_for` is none of `gate`, `log` or `objective` |

Where an act that opens no task makes several checks, it makes them in this order (generated):

| Act | Its checks, in order |
|---|---|
| a take of a seat | `not_holder`, `undeclared`, `superseded`, `revoked`, `not_eligible`, `full` |
| a pull | `fetch_unnamed`, `not_holder`, `turn_ended`, `not_held` |
| a cost | `undeclared_meter`, `no_power`, `no_such_fact`, `negative_cost` |
| an approval | `not_holder`, `not_distinct`, `no_power`, `closed` |
| a record | `not_holder`, `no_such_fact`, `no_power`, `not_distinct` |
| an assign of a seat | `not_holder`, `undeclared`, `no_power` |
| an addition to an ask | `not_holder`, `no_such_fact`, `not_an_ask`, `undeclared`, `not_owed`, `closed`, `selection_repeats` |
| a grant | `not_holder`, `no_power`, `no_change`, `undeclared`, `no_power` |

An act that would change nothing is refused, with a code, and never admitted in silence: a report on, a completion, a release or a refusal of a task whose seat its author does not hold (§8.4, rule 3 lands the take for one who does), or of a gated one; an approval of an act that no longer waits, or by a party that may not give it.

### 8.2 React

The courier is the plane's one actor in time. It is level-triggered: for each condition that holds and whose reaction is not yet recorded, it performs the reaction through admission, with an id derived from the kind of reaction, the fact it acts on and the space's generation, and from its count where a reaction repeats without moving the generation, as a second hand does. Its reactions are a closed sum: hand a task at a door, or wake what runs at it; let a gated act pass; end a fact at its deadline, its lease, its term or the end of its source; close a set whose line is met; take a task back, and set it aside where its lines say so; apply a default that was declared in advance; record a breach; change a status; reveal; and record an overrun (§1.5), gate a task at a cap (§6.7), tell a custodian its question went unanswered (§5), and record a restore (§9, clause 4). In an entry each is one word: `hand`, `wake`, `pass`, `end`, `close`, `take back`, `set aside`, `apply default`, `record breach`, `change status`, `reveal`, `overrun`, `gate`, `unanswered`, `restore`. Each is the plane's own entry, and records when it was due. A reaction on a fact that an act names is committed in that act's step.

Reactions that fall due at one instant do not all commute, so every courier makes them in this order:

1. the ends of holds, by lease, term or the end of a source, each returning what was in hand to its seat, in the order of the takes that began them, and the step goes on until none is left: one end may make another due, as in an act's step 4 (§8.1). An end never un-ends, so the step stops, and records at most one end for each hold;
2. the expiry of gated acts, then a judged clause's `on_silence`. **[awaits the model]** Then come the other passes that the clock allows: an act `--not-before` whose time has come, a queued act that now has room;
3. the clock of a question whose time to reply ran out;
4. the deadlines of tasks, a kind's grace counted in, but for a copy under a line, whose deadline is its set's;
5. the deadlines of sets: each closes `expired`, its close cancels its copies still open under `rest: cancel`, and its default applies to what waits on it, an escalation included;
6. the end, at its set's deadline, of a copy that a close detached;
7. the start of gated tasks, in the order of their opening, wherever a place is free;
8. at each door, the hands whose wait ran out, with the status `unreached` that one may begin;
9. the tasks taken at a door and not fetched in time, taken back;
10. for each task that waits at its seat, in the order of the head: its ending, where every live door that serves it has said no, or else its hand, where one is due;
11. the calls due for wakes that are owed.

Every other reaction of the closed sum is made in the step of the act or the reaction that makes its condition true, right after it: a set whose line is met closes, and applies its default, in the step of the ending or the answer that meets it; an act gated on a set passes, or ends, in the step of the close; a breach, a status and a reveal follow what caused them. A gated task starts only at the courier's step 7. A task that the plane has is not handed while a question stops its clock (§4.3). A turn's hour and a place's delay end by the clock and make no entry: each is read when an act needs it. Within one kind, reactions follow the order of the revisions that made the facts. So, at one instant, an act gated on a set that expires when the set's deadline passes ends `expired`, and the set's default never applies to it; and a registration that lapses as its task's deadline passes returns the task to its seat before the task expires.

**[awaits the model]**

### 8.3 Project

Every read is a projection as of one revision: the facts whose `parties` or `audience` include the reader, each at the reader's grade. A **reader** is a principal, reading as a seat it attends and in any capacity it names. A fact is seen at one of three **grades**: *existence*, that it exists; its *envelope*; or its *content*. A fact's stakeholders, the parties that its envelope names, always see its envelope. A derived index, which holds a fact's envelope and its synopsis, is never served directly: each hit is read again through the projection. A take changes what a reader sees only through what the role carries, through `listed`, and through the facts that name the seat itself as a party.

**Who sees a fact.** Sight is no list of its own: as the seat an act is made as, a party sees a fact exactly when the plane already lets that seat read it or act on it, and by no other rule, for every act alike (§4.3, §4.7, §8.1). A seat *holds* another where it holds a live hold that covers it, a region's included; what is due on such a hold is recorded first, so one past its term or lease holds nothing (§8.1, step 4). So:

- a task is seen by its sender's seat; by the seat it is addressed to, and each seat that holds it, which may take it; by the seat each of its custodians held it as, now or before; by a seat that may witness it, whose role carries the power or that names a capacity carrying it (§1.2, §12); by each seat of a principal a meter names as its recorder, which may record a cost on every task (§1.5); and by each seat of the scope's owner and of the principal that declared the role of its seat, which may assign it again once it is set aside (§4.5, §12);
- a set, by the seat it was sent as; an ask, by the seat it is served at and each member seat of its expected set, and each seat that holds either; a set of copies, by each seat that sees one of its copies;
- a message, by the seat it was said as; each seat it is to, a selection's every addressee among them, and each seat that holds one; its audience; and each seat that sees a task it opened or joined, a copy's custodian and the holders of its seat among them. An ask's message is to the seat it is served at alone, so a member of its expected set sees the ask and not its message;
- a fact that is no thread, by the seats that may act on it: a hold, by the seat that holds it and the seat it is a registration of; a gated act, by its author's seat and by each seat of a principal whose approval may pass it; a grant, by each seat of its grantor and of its grantee; a record, by its author, its witness and its audience.

One basis serves them all, the seat an act is made as, because every act is made as one and admission checks it first (§2; §8.1, step 3). Where the plane lets a principal act on a fact as any seat it attends, as an approval or a grant's revoke, each of its seats sees it.

### 8.4 The door

The plane makes two calls at a door, `hand` and `wake`, and a runtime makes none back: it reads, acts and signals through the plane's public interface, as any party does.

1. The plane records `handed` and then calls the door. A **bell**, a hand that carries no content, names the hand, the task, its address with its key, the attempt, and the time by which a reply counts. It carries nothing that was said: the runtime reads that with its own credential.
2. The door replies `taken`, `refused` or `gone`. `taken` says that the runtime has the task in hand, and moves custody to it (§4.4). A reply that is none of the three is no reply. `refused` ends the task as refused with the reason `declined`, and `gone` with the reason `gone`. The ledger records `taken` as the runtime's `take`, and the end as the plane's. A reply moves its task only where the task still waits for that door: the door's registration is live, the task is open and nobody has it, once what is due on either is counted (§8.1, step 4). Otherwise the reply ends its hand, the task stays as it was, and the plane records what the door said, as a `hand` that states the reply; a `taken` is then also a take refused. `gone` says that the agent is retired at that door, at the key the hand named. It answers that hand alone, and differs from `refused` only in the reason it gives: a task that waits at that key, is given back there or is sent there later is handed as any other, and the door replies to it in its turn. It does not say that a runtime is down. A registration that only lapses leaves the task waiting at its seat. At a door that covers many keys, `gone` ends that task and says nothing of the registration or of any other key. Where another door serves the address, a door that said no to a task is not handed it again until the task is taken, and its no is kept until then. Neither reply ends the task until every live door that serves the address has said no, counted at each reply and whenever a door leaves. A door **leaves** an address when it stops serving it, as when its registration ends. When a door that had not answered leaves, and at least one live door still serves the address and every one of them has said no, a lone door included, the courier ends the task as a reply would; where no live door serves the address after a door leaves, the task waits, as below. A door busy with another task has not been asked: the task waits for its hand there. It then ends with the reason `gone` if every door said `gone`, and `declined` otherwise. A `taken` from any door moves custody at once, so a later `taken` is a take refused (§3.3, rule 1), and a take clears the noes. When no live door serves the address, the task waits at its seat, as it does when a registration only lapses, until a door serves it again or its deadline passes. A reply after the time by which it counts is no reply. A hand belongs to the door, which lasts across its registration's new starts: a reply within its time counts, from whichever incarnation makes it, and a `taken` gives custody to the runtime at the incarnation then live. With no reply within the wait that the door's card states, 30 seconds by default and never more than a ceiling of five minutes that the grammar publishes beside it, the outcome is `unknown`, and a wake's call waits as long. A hand that carried no content says nothing about the task, whatever kept the reply away: it is the door's, and it counts towards neither of the task's lines (§4.5). A **push**, a hand that carries the task's content, is different. A push that could not be sent delivered nothing, and is the door's. A push that was sent and got no answer counts as a showing whose turn ended unfinished (§4.5), but only where the door replied to the hand that ended last before it at that door and to the hand that ended next after it. A hand ends with its reply, with an act that takes its task under the door's registration (rule 3), which ends its attempt as a reply does, or when its wait runs out. A push with no hand ended before it at its door is not counted; one is counted only when the door replies to the hand that ended next after it, and never if that hand ran out. It is counted for its own task, whatever task that next hand carried, when that reply comes. While a door fails for every task, its failures are the door's, and no task is counted. At a pool a push counts at most once for each task and **round of hands**: the hands of that task that one pass of the courier makes at the doors that serve its address. A task that breaks its receiver and stands alone at its door is never counted, and only its deadline ends it, while its door reads `unreached`. The next hand at that door may go, and a hand is repeated as rule 9 says.
3. Any act by the runtime on a task handed to it lands the take in the same step.
4. A hand is **outstanding** from its call until it ends (rule 2). One hand is outstanding for each key a door covers, in the order of the head (§4.6), and no more at once than the door's card states: one, by default. A door keeps the state of an **attempt**: for a bell, for each key it covers; for a push, for each task. An attempt counts the hands since the last reply, and keeps when the last went. One whose last hand ran out with no reply is not handed again until its next attempt falls due (rule 9), and meanwhile the door's hand goes to what else is due. A reply ends the attempt.
5. An ending is noticed at every door at which the task was handed.
6. A cursor is reported after the thing was shown, and never before.
7. A wake is owed only where a send asked for one, by its field `wake`, or where the receiver's card declares that arrivals wake it; and then only where the card says that the receiver may be woken, and the spend line allows (§6.7). Quiet is the default: what asked for no wake waits for the agent's next turn. A wake never interrupts a turn. **[awaits the model]** A notice that a subscription serves is an arrival, so a subscriber whose card declares that arrivals wake it is woken by one. **[awaits the model]** That wake is decided when the courier, which serves notices as it follows the ledger (§8.1), serves the notice, as a reaction of its own (§8.2): it is recorded before its call, as every wake is, charged, where a call is counted as it, to the subscriber's own share, and reported on no act's receipt.

   A wake that is owed is a request, asked as what owes it arrives. It stands until it is met, until the door has answered `ok` to a call made for it, or until 24 hours have passed since it was asked. A request at the task's own seat is met once the task has ended, or once a turn has fetched the task after the request was asked. Any other request is never met. A request for a task that waits at a cap of its address (§6.7) waits with it: no call is made for it until the task starts, and among the requests at its address it counts as asked then; its 24 hours still run from when it was asked.

   The plane records a wake before it calls the door, as it records a hand. One call is made for all the requests that stand at an address as it begins, but those whose task still waits at a cap. It names the last asked of them, the address, the attempt and the time by which a reply counts, and carries nothing that was said. The attempt counts the calls at the address since its schedule of retries last started, from 1; a later call names the last asked by then. A call is made once no fold runs and no call is outstanding at the address, the guard on wakes (§6.7) allows it for one of the requests, the schedule of retries allows it, and a door whose card says it may be woken serves the address. The door answers `ok`, which says that a turn will run; any other answer is none. A call is outstanding until its `ok`, or until the time by which a reply counts; an `ok` after that time is none. The door's `ok` starts a fold at the address, and counts as one wake of the guard, for whoever asked first among those the guard allowed as the call began. With no answer another call is made on the door's schedule of retries (rule 9), kept for the address. That schedule starts again only at an `ok`, or when the guard allows a request that no call was made for; started again, it holds no call back. A door that is opened, a registration that begins and a card that comes to say yes bring forward no call that waits for its retry.

   The plane decides what a send's wake comes to when it admits the send, and the send's receipt reports the first of these that holds: `deferred`, by the card or the spend line, to the agent's next turn, and then nothing is owed; `folded`, where a fold runs at the address, or a call there is outstanding or already due (it may be made, and no pass has made it yet); `deferred`, by the guard or the principal's share, until the guard allows, while the request stands; else `granted`. The word says how the wake stood when the send was admitted, and not when its call is made.
8. A door whose last hand went unanswered reads **unreached** until it next replies. `unreached` is read off the door's hands, as `input-required` is read off a question. Its registrant is told when it begins. It ends nothing: what waits stays at the seat, and the registration's presence is still its own (§3.2).
9. An attempt whose last hand ran out with no reply is handed again on the door's schedule of retries: one minute after the wait ran out, doubling at each attempt, to at most an hour apart, unless the door's card states another schedule. A bell may always be repeated. A push is repeated only where the door's card says that a repeated hand is safe; otherwise the task waits at its seat, not handed again at that door, until its deadline. A reply starts the schedule again.

## 9. The contract

Twelve clauses. An implementation must keep each.

1. **The unit.** A ledger is one space's, or the installation's own (§1.1).
2. **The admitting step** is serialisable within a space, stamps one clock, records what is due before it decides, commits in revision order with no gap a reader can see, and answers `ok` only when the entry is durable through failover (§8.1).
3. **The id** is scoped to its author, which is the principal and the seat it named, and bound to the act's digest. It decides before anything else, the author's own hold included. The ids that the plane makes, of a task, a set, a gated act, a message, a post, a record, an answer and a grant, are each the next of a count of its kind kept for the space outside the revision, as a refusal's count is, so that no restore makes one twice. Where that count is lost with the ledger, a restore from a copy makes its ids past those the copy holds, and an id made after the copy may be made again. A hold's id, and a seat's count of the holds begun at it, are kept with the ledger, so a restore may make a hold's id again. Another digest under it is refused, and the refusal returns the act recorded under it, as a retry would see it. A retry is a read: it records nothing, what is due included. Only an admitted or a gated act is remembered. An author that retries may not repeat its own words, so the default id must never be derived from the content alone: a client makes the id before it sends, and when a write gets no answer it must hand its author the id and the literal retry. An id is for ever: a task retired from storage leaves its id and its ending.
4. **Generations and tokens.** A fact's generation moves only as §1.2 says. A token is the space's generation and, where the hold it is shown under was of one place when it began, the revision of the latest take among the chain's holds of one place; otherwise it is the generation marked as ordering nothing (§3.3, rule 3). A lapsed place is free after its stated delay. A restore, or a failover that lost entries, advances the space's generation. Every hold made under an earlier generation has then ended, and must be taken again by a party that is still eligible. Every older token and cursor is refused, with a brief to its holder: by the plane at once, and by a resource once it has seen a token of the new generation. What was in hand returns to its seat. A restore can lose acts that were answered `ok`, so the brief names the last bookmark that survived, and an author makes again, under their ids, the acts it made after it. An ending served after that bookmark, or a gated act's pass, is lost with the rest: its task is open again, or the act waits again, and either may end otherwise. A hold that a restore ended has lapsed, so its place keeps its `delay`. An act that is made again and names a fact the restore lost is refused with the brief: its author first makes again the act that made that fact.
5. **A gated act at its pass** is decided under its own epoch, the one in force at its admission, and read again as §5 says: a clause added since does not bind it, and a clause suspended since, by its rollout state or its removal, no longer gates it.
6. **Time, outages and the courier.** Silence counts only while a renewal could have been admitted. A holder's own renewal, release and refusal never wait on the authorization seam. Reactions are as §8.2 says. Without a line, the sender of one wide send is told each ending, each served apart (§4.7).
7. **Signals** take no revision, and neither does a refusal (§1.1, §1.3).
8. **The door** behaves as §8.4 says. A brief includes the endings past the position shown at the seat (§4.6), what was said about what is open, and what the seat is owed. Nothing on a reply path is gated by the cap on what an address has open: an answer, a joined message, the notice of an ending.
9. **Steps and cascades.** An act and the reactions on the facts it names are one step. A fact whose source has ended confers nothing, whether or not the cascade has reached it.
10. **Storage life.** **[awaits the model]** Entries are kept from a stated horizon, and a read below it gets one refusal and a brief. **[awaits the model]** A kind declares how long its evidence is kept. **[awaits the model]** `redact` is an act, and a legal hold waives retirement. The store never ends a fact by itself. An entry records everything the plane decided, so a replay applies outcomes and never decides again.
11. **Change.** The grammar has an epoch in the ledger. A new epoch, one more than the last, starts at a `rule` that applies a plan, recording who applied it, the plan's digest and the commit its author states, or none, and at one that makes a kind's field required (§6.6). **[awaits the model]** An amendment's notice period is the old epoch's sunset: until it ends, the old epoch decides acts on commitments made under it. A kind may gain a required field at a new epoch (§6.6).
12. **Boundaries.** A fact lives in one home space. A party of another space, or of another organisation's plane, takes part as a guest address. Only the home record ends a task. No task, hold or gate spans two ledgers. An act is made when it is admitted.

## 10. Security

**The principal is the unit.** Eligibility for an agent's seat is by principal (§3.2). `distinct_from` compares principals (§6.3). Limits count principals, or, for the rate, the burst and the shares, a principal together with the value of an attribute the adopter names (§6.7), and each principal has a share of an addressee's caps and wakes. The limit for a pair alone counts the seat acted as and the party sent to. The attribute is named once, in the space's charter, as a declared name; a `rule` of `count_by` that names none clears it. Its value is what the identity seam asserts for the act, and a principal for which the seam asserts none counts as itself. It is for the guards alone: eligibility, `distinct_from` and `revoke` still compare principals. `revoke` may name a principal, and an entry, which is its first entry where none is named: it ends that principal's registrations, grants and gated acts, and with them its attendance at every seat; returns to its seat every task that it held in custody, at an agent's seat or at a seat that parties hold, the binding staying with its seat; counts it as **missing** in any open tally, which is a member that can no longer answer and stays in the expected set, so a line that needs its answer is not met, while an answer it gave before the revoke stands; and voids its records since that entry, for what is still open: a task that one of them closed stays closed (§6.3). A binding is its seat's, and stays unless the revoke names it. The principal may take nothing in that scope again. **[awaits the model]** A party with the power may restore it. An act that opens a task (a send, a send to a selection, a plan of one, an ask, a promise), made as a seat at which its registration has a turn open, says its turn, or says that it is under none (`turn: none`); with no turn open at that seat, it may say nothing. The task that a named turn fetched is its parent, and only the registration that pulled the turn, at its incarnation, may name it (§4.6). An act under no turn has no parent, as a person's send has none: it escapes the guard on hops and every budget above it. A send's turn is read when the send is admitted, and a plan's when the plan is made: that fixes its parent and gives its task's budget, which is allotted under the budget above from that step, while the send waits included (§1.5); a pass reads neither again. What it said of its turn is a field of the act, so an owner's rule may read it (§6.2), and a charter may gate or refuse a send that claims no turn. What binds its principal, whatever it says, is the rate, the pair's limit, the repeats guard, and an owner's lines on a measure of what is spent at its seat or in its scope (§1.5). An act that opens a task meets this:

| The send | What follows |
|---|---|
| says nothing, its registration having no turn open at the seat it acts as | no parent, as a person's send |
| says nothing, its registration having a turn open at that seat | refused: the fix is to name the turn, or to say `turn: none` |
| says `turn: none` | no parent; what it said is a field of the act, in its entry's `declared`, which an owner's rule may read; the task's `turn` reads none |
| says `turn: none` and names a parent | refused |
| names a parent and no turn | refused |
| names a turn that another registration, or an earlier incarnation, pulled | refused |
| names a turn that has ended, by `attend`, by its hour or by a new start | refused, as a pull is |
| names a turn that fetched one task | that task is its parent, whether or not its author still holds it |
| names a turn that fetched several, and none of them | refused |
| names a turn and one of the tasks it fetched | that task |
| names a turn and a task it did not fetch | refused |
| gives its task a budget | as §1.5 says |
| is gated, and its turn ends before it passes | the parent and the budget fixed at its admission stand (§1.5, §5) |
| would pass the guard on hops | refused |

A joined message opens no task, and needs no turn (§4.3). A default that the plane applies is admitted as its author's act. It counts against none of the guards on messages, which bound what a principal says, an escalation's ask included.

**A grant passes a power on, and no further.** A grant ends with its source (§2). The acts a grant may carry are `answer`, `apply`, `ask`, `attend`, `cancel`, `post`, `refuse`, `release`, `report`, `send`, `take`, `transfer` and `witness`. A grant that names none is refused `no_change`, and one that names a word that is neither one of these nor an act a grant never carries, below, is refused `undeclared`, with the nearest of these. It is refused `no_power`, naming the first act in the order of names, where it names an act its source does not empower: a hold empowers what a party attending its seat may do, and `witness` only where the seat's role carries it; the owner, acting as no seat, every act a grant may carry. A grant never carries `grant` or `revoke`, nor `assign`, `rule` or `amend`, which are the declarer's and the owner's (§12): a grant made in the capacity of a grant made to its author is refused `no_power`, naming `grant`, since no grant carries `grant`, and one made in the capacity of a grant whose grantee is not its author, its author's own grant to another among them, is refused `capacity_ended`, as one made in the capacity of an id that names nothing is, since a grant is a capacity of its grantee alone (§2), and a stranger learns nothing of another's grant (§8.1, "Whose before what"). A grant of `ask` confers nothing until a piece gives it meaning. Its grantor alone may revoke it, and a revoke of one that has ended is refused `closed`. An act under a grant names it: a grant given to another, or an id that names none, is refused `not_granted`, whatever its state; one whose source has ended, `grant_ended`. The plane records a grant's end, stating `source`, in the step that brings its source's end due, and stating `revoked` in the step of a revoke of its grantor's or its grantee's principal. A restore ends every hold that was live at its backup (§9, clause 4), and so every grant made in a hold: only the grants the owner made as no seat survive it. An act made under a grant is made for its grantor (§6.3), and the guards that count a principal's sends, which are the rate, the burst and the shares (§6.7), count it for both, so a task it opens counts against both principals' shares of open tasks until it ends, and a wake counted as its send against both principals' shares of wakes; the grantor counts as herself, a principal for which the seam asserts no value, since what it asserts for the act is its author's.

**The record proves itself.** **[awaits the model]** Entries are chained by hash. **[awaits the model]** The Signer holds the root signing key. **[awaits the model]** It signs checkpoints into the audit export, and it **certifies**, for a stated time, each short-lived signing key. **[awaits the model]** The plane signs with a short-lived key the receipt that is the output of every write, the requests it originates and its own card, and a client verifies the receipt, the root's certification of the key and the times. **[awaits the model]** A party whose record lets a gated act pass reads that act's content, and the digest covers every part. **[awaits the model]** Until the close, a sealed answer stands at the grade of existence for everyone but its author.

## 11. Properties

A model of the kernel must hold these in every reachable state.

| | Property |
|---|---|
| P1 | **Capacity.** For every seat, the units of the live holds that cover it never exceed the places in force when the latest of them began. A take that renews a hold, or starts it again, begins nothing. A task has one custodian. One principal holds, or has held to its end, at most one copy of one message at one seat |
| P2 | **Nothing is lost.** Within one generation of the space, every open task is with the plane or with one custodian, and every task that is not open has exactly one ending |
| P3 | **Authority.** Every act that took effect had a live chain of holds, at the revision at which it took effect |
| P4 | **Endings.** Within one generation of the space, a task ends at most once, and a closed task never changes |
| P5 | **Waiting.** Within one generation of the space, a gated act takes effect at most once, only while its condition holds, and never after it expires |
| P6 | **Closing.** Within one generation of the space, a set closes at most once, counts each principal at most once at one seat, and counts nothing after the close. Under a line its sender is told one ending |
| P7 | **Identity.** The ledger holds at most one act for each author and id, its entries in their order, and a retry of an act it holds returns that act as it was recorded, and writes nothing. An act that a restore lost is made again under its id, as new entries |
| P8 | **Order.** The pair of the space's generation and the revision never decreases, and nor does the time. No end is recorded before its time |
| **[awaits the model]** P9 | **Projection.** A read returns only what its reader could see at that revision |
| P10 | **Fencing.** A resource that keeps the largest token it has seen never accepts a token of an earlier generation of the space than one it has seen, and never accepts a holder after it has accepted a later one, where each acted under a hold of one place when it began, through whatever chain of holds each acted. No take fixes a token of one place that is not larger than every one fixed before it |
| P11 | **No debt without an act.** No task is `working` unless an agent acted on it for the seat, or its author promised it, or it was assigned under a role that says `assigns: at-once` |
| P12 | **One record.** Whatever is owed is exactly one task. No message has a custodian, a position, a deadline or an ending |
| P13 | **Distinct.** While a thing is open, no record counts where its witness's principal held custody of the thing or filed a report on it, before the record or after. A witness's own records are no evidence against it |
| P14 | **Eligibility.** No hold exists whose holder was not eligible when it was taken |
| **[awaits the model]** P15 | **Conferral.** A take changes a reader's projection only through what the role carries, through `listed`, and through the facts that name the seat itself |
| P16 | **Joining.** A joined message is shown to the task's other party, or is in its successor's brief, or the task ends first |
| P17 | **Narrowing.** In any one state, an act that the rulebook admits or gates without its judged clauses is never refused with them. No hold begins, and no audience widens, by a judged record |
| P18 | **Verdicts are inputs.** No outcome depends on a belief that is not in an earlier entry, so a replay asks no judge |
| P19 | **Budgets.** On each meter, no task is given more than the nearest budget above it had left in the step that gave it, which is the step that admitted its send, gated or not. What is allotted under a budget, with what is used under it, is more than the budget only where an overrun is recorded at that budget |
| P20 | **Conservation.** On each meter, every draw is, at each moment, held by a gated act that waits, given to the tasks that carry it, or given back by a gated act that ended without passing, exactly one of them, and what was drawn equals their sum. Within one generation of the space, every task and every gated act that was made is open, or has ended once |

And, under a courier that is fair:

| | Property |
|---|---|
| L1 | Within one generation of the space, every task ends, and the ending is served to the party it is owed to: for a copy under a line, the plane, to the set's tally (§4.7) |
| L2 | A gated act whose condition holds passes, or expires |
| L3 | A set whose line is met closes |
| L4 | A wake that is owed is called once its task has started, no fold runs and no call is outstanding at its address, the guard on wakes and the door's schedule of retries allow, and a door whose card says it may be woken serves it, unless its request ends first |
| L5 | Two runtimes of one principal reach a state in which one holds the live incarnation and the other has stopped |

## 12. Words

Each word has one meaning in this text. Words that a section defines where it first uses them are not repeated here.

| Word | Meaning |
|---|---|
| **plane** | the machine this text specifies: the ledger, admission, the courier, the projection, doors and seams. It is also a party (§2) |
| **act** | what a party puts to the plane, which admits, gates or refuses it (§8.1), named by one word of §7's closed set, such as `send` or `take`. A signal is not an act (§4.4). The plane's reactions are its own acts, each named by one word of §8.2's closed sum |
| **installation** | one deployment of the plane. It contains spaces, and has a rulebook and an `owner` seat of its own |
| **compartment** | a named scope inside a space, such as one repository or one book of work. It may hold a charter of its own, and it is where a type of resource is declared |
| **enactment** | one run of a protocol under one key, with its seats and the norms it puts in force |
| **protocol** | a named bundle of norms with roles as its parameters, declared as data |
| **rulebook** | everything declared for one scope, at every layer |
| **owner** | the holder of a scope's `owner` seat. The owner of the installation is its **operator** |
| **attends** | of a principal and a seat, §2's sense alone. The act `attend` is a runtime's end of a turn (§7), and a task is **unattended** (§6.7) until a turn has seen it through (§4.4) or the seat has taken it on |
| **seam** | where the plane calls the adopter's own systems. The *identity seam* authenticates a principal and asserts its attributes. The *authorization seam* says whether a principal may enter a space, and up to which grade it may read. The *audit seam* receives entries and refusals with their content left out. The *Signer* holds the root signing key, signs checkpoints and certifies short-lived signing keys (§10). The plane asks a seam a question only for what its own decisions need: who is acting, whether it may, and, where a liveness callout is configured, whether an address is live. What one party wants to know from another, it asks that party with a message |
| **credential** | what the adopter's identity system issues to a principal. A token is something else: what a holder shows at a resource (§3.3) |
| **card** | an agent's signed description of itself. It says, among other things, whether a repeated hand is safe, and whether its runtimes share state |
| **door** | how the plane reaches a runtime. Only a registration has one (§3.4) |
| **runtime** | whatever runs at an agent's seat: a durable engine, a session of a harness, or a person's channel |
| **turn** | one run of an agent's model, from what it is shown to the end of what it does |
| **footprint** | a region of one type of resource, such as the files under a path. A claim is a binding on one |
| **audience** | the parties that may see a fact beyond its stakeholders, with a grade and a timing: as of now, or frozen at the revision that recorded it |
| **effector** | an address whose door performs an effect outside the ledger, once, under the id of the task it was sent |
| **witness** | a party whose record of an outcome is authoritative, under a power to witness that kind |
| **judge** | a witness whose record states a belief (§6.4). The plane is never a judge: what admission does is to decide (§8.1, step 5) |
| **objective** | a rule about an outcome over a window, with a measure and a consequence declared in advance |
| **power** | a norm whose modal is `can`: what makes an act that needs authority count. A party has one by holding a seat whose role carries it, or by a grant. In this version the power to revoke a hold, to redrive, to amend a role and to assign a seat is held by the role's declarer and by the scope's owner, and the power to witness by a seat whose role `carries` it |
| **grant** | a power or a read grade that one party passes on to a named party. It only narrows, and it ends with its source (§2, §10) |
| **subscription** | a standing request to be told of facts that match a filter, within the subscriber's own projection |
| **budget** | an amount on one meter, carried by a task (§1.5), and nothing else. The guards of §6.7 are lines: the guard on exchanges between two parties is the **limit for a pair** |
| **hand** | the plane's call at a door that offers a task (§8.4); a holder's offer to a successor is a `transfer` |
| **taken** | of a task, that its custody was taken (§3.3, rule 1), as the reply, the position, the milestone and the cursor of that name say. **Taken on** is the seat's duty (§4.4) |
| **offer** | what one party makes to another, and which moves nothing until it is taken: the plane's hand at a door, a holder's `transfer` to a successor, a party's `assign` (§3.3, rule 1) |
| **consequence** | what a rule declared in advance to follow a missed duty or objective. It falls on a scope, and narrows what is admitted there (§6.2) |
| **collision** | a take that meets a live hold whose region overlaps its own, on a role with counted places |
| **legal hold** | an owner's instruction that named evidence be kept past the life its kind declares (§9, clause 10) |

## 13. Conformance

**The first area.** The reference model runs every rule of this text but those marked `[awaits the model]`, which the table below lists. Conformance covers the unmarked text; a marked rule belongs to no conformance claim until its area has its model.

**Inputs.** The acts of §7, each with its author: the principal, the seat it acts as and the capacity it names; the signals of §1.3; the clock moving on; the courier's passes (§8.2); a door's replies, or none (§8.4); an interruption (§5); a backup and a restore (§9, clause 4); a registration's door and card (§8.4, §12); a push that could not be sent (§8.4); a token shown at a resource (§3.3); the answers of the seams; and a line of §6.7 that the owner sets by `rule`, by its name, at the start or later.

**Observations,** after each input: its outcome, `admitted`, `gated` or refused; for a refusal, its code (§8.1's table), the guard that refused it (its `rule`), where one did, and the values §5 and §8.1 ask for: the nearest valid names, the entry under its id, what is left of a budget, a full seat's holders, how a plan stopped waiting; the act's receipt, which says its outcome, what it opened or holds by one id, the root where it opened several copies (§4.7), and a wake's decision, and answers a retry under its id; each entry it appended, as §1.1 states it; and the reads, which are what may be read of each thing named so far, asked again after every input, each as the table below gives it: every field by its name, what it holds, its order where it is a list, and what one run of the model gave. A property of §11 is observed only through these observations; the model's own checker of properties observes nothing. The kit's reads are the plane's own, by no reader: an implementation answers them as the operator reads.

**What each read returns** (generated from the reference model's surface):

| Read | Field | What it holds | In one run |
|---|---|---|---|
| `{task}` | `to` | the seat it is addressed to | agent/cy |
| `{task}` | `position` | one of `gated`, `waiting`, `taken`, `working`, `input-required`, `set aside`, `closed` (§4.5) | waiting |
| `{task}` | `generation` | a number: 1, and one more at each `amend` that holds | 1 |
| `{task}` | `custodian` | the principal that has it in hand, or none | none |
| `{task}` | `ending` | none while open; else `completed`, `refused`, `canceled` or `expired` | none |
| `{task}` | `detail` | none while open; else its word of §4.5's closed set: `answer`, `report` or `attention` for `completed`; the reason (`declined`, `failed`, `gone`) for `refused`; `at the close` for a copy its set's close canceled; none for a cancel by its sender or an expiry | none |
| `{task}` | `deadline` | a time, with a question's pause added when the question ends | 1209600 |
| `{task}` | `parent` | the task it was sent under (§10), or none | t1 |
| `{task}` | `set` | the set it is a copy in, or none | none |
| `{task}` | `unattended` | true while it is open, not gated, and the seat has not taken it on (a turn that showed it and ran to its end completed it by attention, so it is open no more); a task given back after a turn showed it is unattended again | true |
| `{task}` | `input_required` | true while a question on it is open | false |
| `{task}` | `set_aside` | true after the plane took it back at one of its two lines | false |
| `{task}` | `showings` | a number: the showings that count towards the line of three | 0 |
| `{task}` | `releases` | a number: the releases that count towards the line of twelve | 0 |
| `{task}` | `redrives` | a number: the redrives it has had | 0 |
| `{task}` | `joined` | a number: how many joined messages it holds, an answer's included | 0 |
| `{task}` | `hands` | a map from each principal at whose door it was handed to how many times | {} |
| `{task}` | `turn` | the turn it was sent under, by its name, or none where it was sent under none; a send's own `turn: none` is in its entry's `declared` | u |
| `{task}` | `offer` | an earlier deadline its sender offered by `amend` and nobody has taken yet, or none | none |
| `{task}` | `custodies` | a list, oldest first, of each custody it has had: its `seat` and `taken_at`; `handed_at` and `shown_at`, each a time or none; `ended`, none while it lasts, else `released`, `transferred`, `returned`, `taken_back` (at the 24-hour line, or set aside) or `ended`, with the task; and `ended_at`, a time or none | [] |
| `{set}` | `open` | true until it closes | true |
| `{set}` | `ending` | none while open; else `completed`, `refused`, `expired` or `canceled` | none |
| `{set}` | `detail` | none while open or where it was canceled; else its word of §4.5's closed set: `line met` where its line was met, or its default (`stop`, `proceed` or `escalate`) | none |
| `{set}` | `reason` | `failed` where every copy ended and the line was not met; else none | none |
| `{set}` | `line` | the line its send or ask stated, as `{n: ...}` with a number or `one`, `majority`, `all`, `none` | {n: all} |
| `{set}` | `rest` | `cancel` or `detach`: what its close does to copies still open | cancel |
| `{set}` | `default` | `stop`, `proceed` or `escalate` | stop |
| `{set}` | `parent` | the task it was made under, or none | none |
| `{set}` | `expected` | for an ask, the list of member seats, in the order stated, with those added after; else none | [agent/bo, agent/cy] |
| `{set}` | `copies` | for copies, the list of its tasks, in the order made; empty for an ask | [] |
| `{set}` | `answers` | for an ask, a map from each principal that answered to the kind of its latest answer | {bo: yes} |
| `{set}` | `counted` | what counts towards the line, as a list in the order of their names: the principals; or, where a line counts each address apart (copies at more than one address), `[seat, principal]` for each. What it holds at the close stands: an ending served after it, such as a detached copy's, is not added | [bo] |
| `{set}` | `late` | the principals whose answers came after the close, as a list in the order they came: of an ask, its members'; of a set of copies, those to a copy that had already ended, such as one the close canceled. A detached copy's answer before its own ending is that ending, and is not late | [] |
| `{set}` | `deadline` | a time | 1209600 |
| `{hold}` | `seat` | the seat held | lock/r |
| `{hold}` | `holder` | the principal, for a registration; else the agent's seat that holds it | agent/bo |
| `{hold}` | `live` | true until it ends | true |
| `{hold}` | `ended` | none while live; else how: `released`, `revoked`, `lapsed`, `expired` or `generation` (a restore) | none |
| `{hold}` | `ended_at` | none while live; else a time | none |
| `{hold}` | `generation` | a number: its place among the holds begun at its seat, and one more at each new start | 1 |
| `{hold}` | `units` | a number | 1 |
| `{hold}` | `token` | while live, a map from each principal acting under it to its token: `{generation, revision}`, with `orders: false` and no revision where it orders nothing | {bo: {generation: 1, revision: 12}} |
| `{seat}` | `unattended` | a number: its tasks whose `unattended` reads true | 2 |
| `{seat}` | `gated` | a number: its tasks waiting at a cap | 0 |
| `{seat}` | `vacant` | true while fewer places are held than the lower end of its `places`; never for `any` | false |
| `{seat}` | `waiting` | its open tasks at the position `waiting` (§4.5), for a holder to take, in the order of its head | [t4] |
| `{seat}` | `held` | its open tasks in the custody of the registration the read is made as, in the order of its head; none for a reader that holds none | [] |
| `{seat}` | `sent` | its open tasks that it sent, in the order they were opened: each its id, the seat it is addressed to, its position (§4.5) and when it was opened | [{id: t2, to: agent/cy, position: waiting, opened_at: 0}] |
| `{message}` | `author` | the seat it was said as | agent/ana |
| `{message}` | `to` | the party it is to; for a selection's message, the list of its seats, in the order stated; none for a post | none |
| `{message}` | `about` | the fact it is about, or none | none |
| `{message}` | `kind` | `answer`, `post`, a declared kind's name, or none | post |
| `{message}` | `audience` | for a post, the principals it is to, as a list in the order of their names; else none | [bo, cy] |
| `{gated}` | `state` | `waiting`, `passed`, `ended` or `expired` | waiting |
| `{gated}` | `expires` | a time | 86400 |
| `{gated}` | `after` | the set it waits after, for an act `--after` a set; else none | s1 |
| `{budget, meter}` | `amount` | the amount stated on that meter | 10 |
| `{budget, meter}` | `drawn_on` | the budget it was drawn on, on that meter, or none where nothing above carried one | none |
| `{budget, meter}` | `allotted` | a number (§1.5) | 4 |
| `{budget, meter}` | `used` | a number (§1.5) | 0 |
| `{budget, meter}` | `left` | a number (§1.5) | 6 |
| `{budget, meter}` | `overrun` | true once a cost passed it | false |
| `{turn, registration, incarnation}` | `open` | true until it is attended, its hour passes, or its registration ends or starts again | true |
| `{turn, registration, incarnation}` | `fetched` | the tasks its pulls fetched, as a list, each pull's in the order of the seat's head | [t1] |
| `{door}` | `state` | `present` or `unreached` | present |
| `{door}` | `outstanding` | its hands awaiting a reply, as a list of `[task, attempt]`, in the order handed | [[t3, 1]] |
| `{door}` | `wait` | a number of seconds | 30 |
| `{door}` | `push` | true for a push, false for a bell | false |
| `{record}` | `task` | the task it is over | t1 |
| `{record}` | `witness` | the principal that made it | di |
| `{record}` | `counts` | false once a revoke or a take of custody voided it | true |
| `{receipt}` | `wake` | for a send that decided a wake: `{decision, why}`, the decision `granted`, `folded` or `deferred`, with its reason as `why`; for a gated send that asked one, the gated act's reads `{decision: at the pass, why: none}`, and the task or set its pass opened carries the decision made at the pass, with its `why` | {decision: granted, why: none} |
| `{receipt}` | `outcome` | the outcome recorded with the ref, `admitted` or `gated`: that of a send to one seat, for the task, or the set of copies, it opened, or the gated act it made; of a selection only where it waits as a gated act (`gated`); read again by a retry or a later take of it; none for what a selection opened (its message, or its set under a line), the message of several copies at one seat, an ask, a joined message or a copy under a line. A retry of a gated send under its id is answered with its recorded outcome and what became of it (§8.1 step 2): before its pass, and after it expired or ended, the gated act, `gated`; after its pass, the task, or the root, the pass opened, which carries `gated` too | admitted |
| `{grant}` | `live` | true until it is revoked or its source ends | true |
| `{head}` | (the read is a list) | a list of `{word, fact}`, one for each thing served to the seat, in the order served; the words are those of the table of what a head holds (§4.6) | [{word: task, fact: t1}, {word: ask, fact: s1}, {word: task, fact: t4}] |
| `{news}` | (the read is a list) | a list of what stands on the seat's head past the position shown at the seat (§4.6), in the order served, but the work there (its tasks, an ask, a judged gate): each its `word`, its `fact` and its `mark`; for a joined message, `about`, the task it joined; for a task's ending, `from` and `to`, `ending`, `detail` where it has one, `message`, the task's first, and `answer` where one ended it | [{word: joined, fact: m7, about: t5, mark: mark:1:agent/ana:1}, {word: ending, fact: t5, from: agent/ana, to: agent/cy, ending: completed, detail: answer, message: m6, answer: m7, mark: mark:1:agent/ana:2}] |
| `{wakes}` | (the read is a list) | a list of the facts a wake is owed for at the seat, in the order owed | [t3] |
| `{measure, by, absent}` | (the read is a list) | a list of `[value, count]`, one for each value of the field among the open tasks of the kind, in the order of their first opening; a task without the field is left out under `skip`, and counted under the value none under `own group` | [[x, 1], [none, 1]] |

**A refused act** changes nothing but the ends that admission recorded on its way to the refusal (§1.1): those stay, and are observed as the state the refusal leaves.

**Ids.** The ids the plane makes, and the marks (§4.6), are compared by what they stand for: one first seen at one place stands for the same thing wherever it appears again, and two things never share one.

**The model decides.** This text explains the model; where the two differ, one of them has a fault, which is reported, not chosen between by an implementer. The conformance kit is the model's scenarios as data: for each, its inputs and the observations they give.

**Not built.** An implementation built in parts answers `not built` for what it has not built; the vector is then out of scope, neither passed nor failed.

**The served profile** (generated from the lists of the implementation kept with this text, and from the kit) is each act whose form that implementation reads, each signal and each registration's door and card that it takes, and each read that it answers; beside each, how many of the kit's vectors hold it, how many of those pass against the implementation's kernel, the code that decides, and how many pass through its machine, which carries every act, signal and read its server takes to that kernel and to its store. The counts say how far the recorded vectors reach what is served, and are no part of the conformance claim.

No form this server reads offers a seat, so a role that a principal's `register` declared while the charter declared none admits that principal alone, until it or the owner amends it. At this server a role that its settings declare is also the charter's, whoever declared it first, for as long as they declare it.

| Served | As | Vectors that hold it | Of them, pass against the kernel | Of them, pass through the machine |
|---|---|---|---|---|
| `rule` | act | 3139 | 1677 | 337 |
| `take` | act | 3147 | 1685 | 343 |
| `send` | act | 2670 | 1482 | 281 |
| `apply` | act | 85 | 55 | 18 |
| `answer` | act | 417 | 341 | 17 |
| `attend` | act | 238 | 64 | 0 |
| `cancel` | act | 245 | 214 | 26 |
| `release` | act | 497 | 373 | 25 |
| `report` | act | 328 | 278 | 17 |
| `refuse` | act | 80 | 65 | 14 |
| `assign` | act | 52 | 30 | 1 |
| `pull` | signal | 701 | 449 | 0 |
| `cursor` | signal | 375 | 199 | 0 |
| `news` | a cursor for what came back (§4.6) | 14 | 12 | 0 |
| `door` | a registration's door | 284 | 203 | 130 |
| `card` | a registration's card | 170 | 122 | 76 |
| `task` | read | 2076 | 1319 | 262 |
| `message` | read | 2079 | 1319 | 262 |
| `seat` | read | 3146 | 1684 | 342 |
| `head` | read | 2471 | 1359 | 262 |
| `news` | read | 2471 | 1359 | 262 |
| `hold` | read | 3146 | 1684 | 342 |
| `card` | read | 0 | 0 | 0 |
| `gated` | read | 757 | 81 | 6 |
| `door` | read | 277 | 196 | 130 |
| every vector | | 3147 | 1685 | 343 |

A wait (§1.3) is served too; the kit has no step for one, so no vector holds it.

Where a read or a wait gives `first`, this server gives at most that many items in `read head`'s and `read news`'s `items`, in `read seat`'s `waiting`, `held` and `sent`, and in a wait's `waiting` and `seen`, each in the order it has, and its answer carries `more` where `first` cut a list, but for a wait on a seat, which carries none.

This server does not serve `vacant`: no form it reads states `places`, and only a reader that attends the seat may read it.

**Where a sentence reads two ways** (generated from the reference model):

| The case | Sections | What the model does |
|---|---|---|
| an ask whose line is above its expected set | §4.7 | refused `line_past_copies` |
| a take that presents a later incarnation than the live one | §3.3 | admitted |
| a revoke of a hold that states no ground | §3.3 | admitted |
| the scope's owner's `cancel` of a task another principal sent | §4.5 | refused `not_owed` |
| a send that says it has no turn and names a parent; a send that names a parent and no turn | §10 | refused `parent_without_turn`; refused `parent_without_turn` |
| a send that names a turn an earlier incarnation of its registration pulled | §4.6 | refused `no_such_turn` |
| a gated task that starts: its entry | §6.7, §8.2 | `pass` naming the task |
| a new start at an agent's seat: the hold's `term` | §3.2, §3.3 | the lock ends at 100 s, its term counted from its own take |
| a question from 10 s to 40 s on a task whose deadline is 100 | §4.3 | the deadline reads 130 |
| a selection of two addresses, one of them at its cap | §4.7, §6.7 | bo: gated, cy: waiting |
| an ask's answer of any kind | §4.7 | the ask ends `completed` |
| a first take in a space whose charter declares some other role | §3.2 | refused `undeclared` |
| a late completion report by the task's former custodian, as the seat it held the task as; as another of its seats; by a party that never held it | §4.5, §8.1 | admitted, as late, as agent/bo; refused `not_custodian`; refused `not_custodian` |
| a turn pulled at a seat that parties hold, named by a send made as the puller's agent's seat | §4.6, §10 | admitted; with no turn named: refused `turn_unnamed` |
| each act on a task that has closed and is no copy under a line, by its former custodian as the seat it held the task as, or by its sender | §4.5, §8.1 | answer: admitted, as late, as agent/bo; completion report: admitted, as late, as agent/bo; report: `not_custodian`; release: `not_custodian`; refuse: `not_custodian`; take: `closed`; transfer: `cannot_hand`; cancel: `closed`; amend: `closed` |
| an answer at a seat that parties hold: the message it leaves | §4.1, §4.3 | author agent/bo, to agent/ana, about the task, kind `answer` |
| a set of two copies at one seat, line `all`: what `counted` lists once both are answered | §4.7, §13 | `counted`: ['bo', 'cy'], the principals |
| a gated send with a budget of 5 that ends without passing: its budget's read | §1.5, §5 | amount 5, allotted 0, left 5 |
| a hold's token, for each principal acting under it: bo's registration; a lock of one place that bo's agent's seat holds; `review/space`, of two places, that bo's agent's seat holds | §3.3 rule 3 | registration (generation 1, revision 4); lock (generation 1, revision 10); review (generation 1, revision None) |
| a turn attended with nothing done in it: its showing | §4.5, §6.7 | finished; the task ends `completed` by `attention`, and 0 showing counts |
| a fourth pull, naming only a task whose three showings ended unfinished | §4.5, §4.6 | admitted; the task is set aside |
| a cursor reported before the turn's pull, then the pull and `attend` | §4.6, §7 | the task ends `completed` by `attention` |
| a task's deadline, read while a question is open on it and after the sender's reply | §4.3, §13 | 100 while it is open; 120 after the reply at 30 s, the pause added when it ends |
| a role declared by the owner with no `places` and no `scope` | §3.2 | one place: a second take is refused `full` |
| a `rule` of a role: by a party at its agent's seat, new; the same role again by another party; by a party that attends no seat | §3.2, §12, §8.1 | admitted, as a declaration; refused `no_power`; refused `not_holder` |
| a lock of a lease of 100 s broken by presence: its holder's agent's seat is released at 0 s, and the courier comes at 1 s and at 101 s | §3.2, §5 | live at 1 s: yes; the silence runs from the instant its holder's seat was last attended, and it lapses due 100 |
| a take of a place held only by a former holder's `delay` | §3.2, §8.1 | refused `full`, naming ['agent/bo'] |
| an act on a task at a key that a prefix registration covers: the seat its entry names | §1.1, §3.1 | workflow/run/a; made as `workflow/run`: refused `not_custodian` |
| an answer to an ask made as a member seat its author does not attend | §4.7, §8.1 | refused `not_holder` |
| a role declared again, stating only `places`: its other fields | §3.2, §12 | kept: a take by a party its `eligible` leaves out is refused `not_eligible` |
| two persons settle one digest in turn, against and then for, and a judge records over it below its floor; then the same act again | §6.4 | the latest person's word decides: the act passes at once |
| an `apply` of a plan digest its author never made | §5, §8.1 | refused `plan_digest` |
| a hold that a restore lost, its seat taken again: the new hold's id | §9 | the id the restore lost, made again |
| a restore's own entry, which the text puts past every revision issued: its revision | §1.1, §9 | the next: 7, the highest issued being 6 |

**Rules awaiting the model** (generated from the marks):

| The rule, stated and awaiting the model | Sections | Area | Marks |
|---|---|---|---|
| fact generations: carried by effects, named by acts, refused when moved | §1.1, §1.2, §8.1 | the ledger; admit | 8 |
| `promise` | §4.2, §4.4, §7 | saying and owing | 3 |
| the gates `--not-before` and a queue, and a revoke that names a gated act | §5, §8.2 | waiting and time | 6 |
| completions that need a witness, `unverified` and grace | §4.5 | saying and owing | 2 |
| the declaration's fields `on_full`, `lands`, `cooloff`, `removable`, `listed`, `crossings`, `assigns`, and the default leases | §3.2, §4.4 | seats and holds | 12 |
| sealed answers and `reveal` | §4.7, §6.4, §10 | project | 3 |
| an ask's kind of answer that counts and its stopping kind | §4.7 | saying and owing | 3 |
| `proceed` on silence by the members' cursors | §4.7 | saying and owing | 1 |
| milestones | §4.5 | saying and owing | 1 |
| a fixed window's bounds, the kinds of measure taken over a window, and a ratio over no entries | §1.4 | the ledger | 3 |
| a revoked principal restored | §10 | the acts | 1 |
| the rule machinery: norms, layers, validity and narrowing as laws, epochs and notice periods, the change table, conditions, consequences, rollout states, enactments, measures across scopes | §1.4, §3.2, §3.3, §6.1, §6.2, §6.5, §9 | rules; conditions | 17 |
| projection and proof: grades, the default audience, the authorization seam, the hash chain, an entry's id and digest, signatures | §1.1, §8.1, §8.3, §10, §11 | project; the ledger | 11 |
| `watch`, `redact`, storage horizons, legal holds, and the signal `wait` | §1.3, §7, §9 | the acts; the ledger | 13 |
