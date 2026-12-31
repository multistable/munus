# The conformance kit

The kit is the reference model's scenarios as data. Each scenario is a **vector**: the inputs a space is given, in the specification's terms, and what the model observed after each. An implementation conforms on a vector when, given the same inputs, it gives the same observations. You need [the specification](spec/kernel.md) and this page, and never the model's code. The kit holds what the specification calls its first area: the text that carries no `[awaits the model]` mark. §13 says what conforms; this page says how the kit is written and replayed.

The vectors are under `spec/vectors/`, one file each, recorded from the reference model of the specification's current version. `spec/recorded.json` lists every test of the model's suite, with the vectors recorded from it, or why it has none.

## Replaying the kit

An implementation is reached through a **driver** of three calls:

```
new(settings) -> state
step(state, step) -> (state, observation)
read(state, query) -> answer
```

- `new` makes a fresh space whose settings are the specification's defaults (§6.7), overlaid by the vector's `settings`.
- `step` applies one step, the input part of a line without `step` and `expect`, and returns the new state and the observation: `{"outcome", "refusal"?, "receipt"?, "entries"}`. A refused step returns the state the refusal leaves: unchanged, but for the ends that admission recorded on its way (§1.1).
- `read` answers one read, and `null` for a thing that does not exist.

The state is whatever the implementation keeps: a handle to a server, an object, a database. The replayer only passes it back.

For each vector, the replayer calls `new` with its settings; then, for each step, puts in place of each name the value it is bound to, calls `step`, and compares the observation; then asks every read stated so far, and compares each with its answer as last stated.

In this repository, `tools/replay` is the replayer, and it replays against the kernel's driver:

```sh
cargo run -q -p replay -- spec/vectors                  # every vector
cargo run -q -p replay -- spec/vectors/<name>.jsonl     # one
cargo run -q -p replay -- --format json spec/vectors    # each vector's result as JSON
```

Each vector that failed is one line that names its file, its line, the step and observation of the first difference, what was expected and what came. A summary follows. The run exits 0 when no vector failed.

A second driver, `MachineDriver`, takes each step and read through the machine over the embedded store in memory. It is in the tests of a tool of its own, `tools/replay-machine` (`tests/replay/machine.rs`), which has no example and no bench, so that the embedded store reaches its tests alone. Every vector `spec/passed.txt` names is replayed through it, and none may fail: each passes, or stops where the machine has not built what it asks, in the machine's own words. A refusal by the store is a failure, never a stop. The driver stops these itself, before the machine is asked, and their words are the driver's, not the machine's: a setting of the vector that the replayer does not build (`new: the setting …`); a step of any kind but `act`, `time`, `courier`, `door`, `card` and `reply`, every signal among them (`signal pull`, `cursor`, `news`, `heartbeat`); a `courier` that states a field beyond `do`; an act that the replayer does not spell, or does not aim at a task or a message; a `door`, `card` or `reply` step that the replayer does not spell (`door: …`, `card: …`, `reply: …`); an act with a gate (`a gate, which the machine does not rule`), or with one the replayer does not spell, such as a gate after a set; a `time` whose advance is no whole number of seconds; a read of a thing that is no `<role>/<point>` or id, or that no party attends to read; and a read of a grant, a measure or a record, which the driver does not take to the machine, in the replayer's words for a read not built (`read grant`, `read measure`, `read record`). That is every one: each other stop is the machine's `not built`, and `MachineDriver` in `tools/replay-machine/tests/replay/machine.rs` holds them all. `spec/machine-passed.txt` names each vector that passes through the machine, and is held both ways, as `spec/passed.txt` is: a vector it names that no longer passes is a failure, and so is one that passes and that it does not name, until it is written in. `SNAPSHOTS=overwrite cargo nextest run -p replay-machine machine::kit` writes it again from the machine, on purpose; `cargo xtask verify` never does. The journey of one message from its send to its ending must pass. The test names each vector that fails through it, with its line and its cause. Only such a named vector may fail, and once it passes, the name leaves the list.

`spec/passed.txt` names every vector that passes against the kernel's driver, and a pass leaves it only when no vector holds its steps and a commit says why, or when its name is held to steps recorded again in place. A vector's steps are its lines with its head's `vector` and `scenario` taken out, compared as "The same" below says, the order of an object's keys aside. `cargo run -q -p replay -- --write spec/passed.txt spec/vectors` writes it: each name it held of a vector given, whatever that vector's result, every vector that passed, and each name it held of a vector of `spec/vectors/` not given; it drops a name of no vector of `spec/vectors/`, and says each one it drops. It takes only vectors of `spec/vectors/`, the kit beside the file, and so does `--passed`. `cargo xtask verify` holds the replay to it with `--passed spec/passed.txt`, where a vector it names that is out of scope, a vector that passes and that it does not name, and a name of no vector of `spec/vectors/` are each a finding. Against the change's base it holds each name the base named whose vector the change modifies or deletes, or that the file no longer names: where a vector now holds its steps, the file names one; where none does, the pass has ended, and that is a finding unless the name stays named, its vector recorded again in its place with steps that no other vector the change modifies or deletes held at the base, or the last paragraph of a commit's message on the branch carries the line `Test-Change: models/reference/<its test> <reason>`, its test as its head's `scenario` gives it: with its parameters, the line answers that case of the test, and without them, every case. A name recorded again in its place is held to its new steps, and the stage's note names it: what those steps are, fewer or more, is for the model's tests and the read of the change.

**The served profile.** §13's table of what is served, the served profile, is written by `cargo xtask gen`, which runs `cargo run -q -p replay --example profile`, from the wire's lists of the acts whose form the server reads, the signals and the parts of a registration it takes and the reads it answers, and from the kit. A vector holds a thing when one of its steps is that thing, or when it states that read; of those, the column against the kernel counts the vectors that `spec/passed.txt` names, and the column through the machine those that `spec/machine-passed.txt` names. The machine's column is measured below the wire's reading of a form: `MachineDriver` admits the replayer's own spelling of an act through the machine, so an act whose form the wire does not read, such as an `ask`, can pass there, and is no row of the table.

**Not built.** An implementation built in parts answers what it has not built with `{"not_built": "<what>"}`: `step` in place of an observation, for an input it cannot take, and `read` in place of an answer, for a read it cannot give. `<what>` says which, in the step's or the read's own words, such as `act rule`, `signal pull` or `read turn`. The replayer then stops that vector and counts it **out of scope**, with the step and the `<what>`. A vector is *passed* when every observation of every step, and every standing read after it, was the same; *failed* at the first difference, or when the driver raises; *out of scope* at the first input or read not built, provided no difference came before it. A run fails only if a vector failed. A driver answers not built only for an input or a read it has not built at all: one built in part answers as it can, and the comparison decides.

## The format

A vector is a file of JSON lines. The first line is its head; each next line is one step with what it expects.

### The head

```json
{"vector": "<name>", "scenario": "<the model's test it was recorded from>",
 "settings": {"rate": null, "burst": null, "limit for a pair": null}}
```

`vector` is the vector's name, and its file is `<name>.jsonl`: the replayer refuses a vector whose head names it otherwise than its file does. `settings` holds only what differs from the specification's defaults, by the names that §6.7 gives the lines, the attribute the guards count by and the line on spend on wakes. `null` means **no line**: the guard does not hold at all. A pair of numbers is `[count, window in seconds]`; a time or a length is in seconds.

### Values

- **Time** is a number of seconds from the start of the vector, and every space starts at time 0. `deadline`, `expires` and `reply_by` are times on that clock, as are an entry's `time` and `due` and a read's `deadline`, `expires` and `ended_at`. `advance`, `length`, a card's or a door's `wait`, and every setting's window are lengths, in seconds.
- **A seat** is written `"<role>/<point>"`: the role is the text up to the first `/`, the point all the rest, so `"edit//a"` is the point `/a` of the role `edit`. A point that is an interval is `{"role": r, "interval": [parent, low, high]}`.
- **A principal** is its name, as the identity seam returns it.
- **A name** is a string that starts with `@`, such as `"@task3"`: an id that the implementation makes. See "Names".
- **A digest of an act** is `{"digest_of": {...}}`: the digest that the plane computes of what an act said (§6.4), taken over a send's `to`, `content`, `copies` and `about`, and a selection's `to` and `content`, and no other part. The implementation computes its own digest.
- **A gate** (§5), in a send, is `"approval"`, by the scope's owner; `{"approval": [<principals>]}`, by a witness among those it names who is distinct from the act's author and from its grantor; `{"approval": [<principals>], "mode": "named"}`, by any one of those it names, the grantor among them; or `{"after": <set>}`. Another word may appear as the `mode`, and the send is refused `undeclared`. An entry's `waits` writes the marked form `["approval", [<principals>], "named"]`.
- **A line** (§4.7), in an input, is `"all"`, `"majority"`, `"none"` or `{"k_of_n": k}`; a set's read gives it as §13's table states it.

### Steps

Every step has `"step"`, its number from 1, and `"do"`. The rest depends on `do`.

| `do` | Fields | What it is |
|---|---|---|
| `act` | `act`, `by`, `as`, and the act's fields | an act of §7, by the principal `by`, made as the seat `as` |
| `signal` | `signal`, `by`, and the signal's fields | a signal of §1.3: `heartbeat` (`hold`), `pull` (`as`, the agent's seat it is made as; `seat`, the seat it pulls at, only where that is another seat; `turn`, `fetch`), `cursor` (`shown`), which counts for the task it names alone, or `news` (`as`, `mark`), a cursor for what came back to the seat `as`, whose `mark` is one that a read of its news gave |
| `time` | `advance` | the clock moves on by that many seconds |
| `courier` | | one pass of the courier (§8.2) |
| `reply` | `door`, `task` or `wake`, `answer` | a door's reply to a hand, or its answer to a wake (§8.4) |
| `unsent` | `door` | the door's outstanding push could not be sent (§8.4) |
| `door` | `by`, `registration`, `push`?, `wait`?, `at_once`? | the registration's door opens |
| `card` | `by`, `registration`, and what the card states | what the registration's card states (§8.4, §12) |
| `outage` | `length` | an interruption of that many seconds (§5) |
| `backup`, `restore` | | a backup of the space's ledger, and a restore of the last one (§9, clause 4) |
| `resource` | `by`, `hold`, `resource` | the token of `hold`'s chain shown at a resource that keeps the largest it has seen (§3.3) |
| `read` | `read`, a query | a read that is refused, with its code, as an act's refusal is: the one of the text is `absence_unstated` (§13). A read that answers is never a step: it is a standing read |

**The scope's owner** is the principal named when the space is made, and the kit names it `owner`: an act by `owner` with `as` `null` is the owner's.

**The seat an act is made as.** Every act states `as`, never guessed. It is `null` in three cases and no other: the owner's acts; a take of a seat in its taker's own name; and a party's act that names no seat, refused `not_holder` for it (§2). An act's entry names its author's seat: `as` itself; or, where `as` is a seat that parties hold, the agent's seat its principal acts through, with `as` as the author's `capacity`; or, where `as` is a registration that covers keys by prefix, the key the act was at.

A role's `declaration` holds §3.2's fields by their names. A `rule` that declares a role appends an entry whose `effects` is empty: the role is declared, and no fact is named.

### What a step expects

```json
"expect": {"outcome": "admitted", "refusal": {...}, "receipt": {...}, "entries": [...], "reads": [...]}
```

- **`outcome`**: for an act, `admitted`, `gated` or `refused`; for any other step, `ok` or `refused`. A retry under an id the act already used makes no entry, and its outcome is the one recorded with the first (§8.1).
- **`refusal`**: `{"code": c}`, and where §5 and §8.1 ask for them, `nearest`, `recorded`, `left`, `holders` and, for `plan_ended`, `state`: how the plan stopped waiting, `passed`, `expired` or the code it ended with, and `rule`, the guard that refused it, by its name in §6.7.
- **`receipt`**: what an act answers its author, as §13's table gives it; `{"accepted": true|false}` for a `resource` step.
- **`entries`**: every entry the step appended, in order. After a `restore`, that is the restore's own entry and the end of each hold it ended.
- **`reads`**: the reads whose answer is new or has changed after this step.

### Entries

An entry is §1.1's record, nothing in it renamed; only values are written as the format writes them. `author` is `"plane"`, or `{"principal", "seat", "capacity"}`, each `null` where the act names none. A reaction's entry carries `due`, the time it was due, and `id`, the id the plane derives for it. `effects` lists each fact the entry made or changed, as `{"kind", "id"}`: those the act names first, then those it made, in the order it made them. Revisions are compared exactly, but past a restore. The text says that a restore's own entry stands past every revision issued (§1.1), and the model takes the next, which reads two ways (§13): so the entry's revision is compared as a bound, any revision past every one issued before it, the one before the revision the vector expects, and every revision the vector expects from it on, in entries and in reads, is compared as far past it as the entry came. The bound holds for the kernel's driver as for the machine's; the kernel's exact place, the next revision, is held by its own test, `kernel::restore::tests` of the replayer. A hold's generation is numbered by the holds begun at its seat: the first hold of a seat is 1 and the next 2, whoever takes it; a renewal keeps its number.

### Reads

A read is a query and its answer. **Reads stand**: after each step the replayer asks every read the vector has stated so far, and compares each with its answer as last stated. So a difference that no answer of a step shows is caught at the step that makes it. Every answer holds the fields that §13's table of what each read returns names for its kind. A vector's read of a seat is made as no registration, so its `held` is empty in every vector.

| Query | §13's row |
|---|---|
| `{"task": t}` | `{task}` |
| `{"set": s}` | `{set}` |
| `{"hold": h}` | `{hold}` |
| `{"gated": g}` | `{gated}` |
| `{"budget": t, "meter": m}` | `{budget, meter}` |
| `{"head": seat}`, `{"head": {"set": s}}` | `{head}` |
| `{"news": seat}` | `{news}` |
| `{"door": h}`, where `h` is the registration's hold | `{door}` |
| `{"turn": u, "registration": h, "incarnation": n}` | `{turn, registration, incarnation}` |
| `{"seat": s}` | `{seat}` |
| `{"wakes": s}` | `{wakes}` |
| `{"grant": g}` | `{grant}` |
| `{"measure": kind, "by": field, "absent": how}` | `{measure, by, absent}`; one that cannot be answered answers `{"refused": code}` |
| `{"record": r}` | `{record}` |
| `{"message": m}` | `{message}` |

### Names

The plane makes ids, and the marks that a seat's news carries (§4.6); an implementation makes its own. A vector writes each as a name, `@<kind><n>`, numbered by kind in the order it first appears.

- In an expected observation, a name that is not yet bound binds to the value at that place in the actual observation; a name already bound must be that value. Two names never bind one value. Within a step, the receipt binds first, then the entries, then the reads in the order listed.
- In an input, a name is replaced by the value it is bound to, which an earlier observation always bound.

So an implementation that numbers its ids or writes its marks otherwise still passes, as long as each stands for the same thing throughout. A name stands only at a place that holds an id or a mark the plane made, and anywhere else a string is a literal, written as the scenario gave it: a turn named `t1` stays `t1`. The places are listed in `models/reference/record/places.py`.

### "The same"

- Strings, booleans and `null` are the same when identical; numbers when equal, so `10` and `10.0` are the same.
- An object in an expectation lists the keys compared. An actual answer may carry more keys, which are ignored.
- A list is compared item by item, in order, and must be as long.

## Walking the model and the kernel

The kit holds what the model's suite reached. A **walk** goes further: from a seed, the reference model draws each step from its own state and says what it observed, and the step is replayed against the kernel at once, with every read stated so far. The walk is a vector made as it is replayed, and it stops at the first step on which the two differ.

```sh
cargo run -q -p replay -- --walk 100-199 --steps 60 --record walks   # from the root: seeds 100 to 199
```

The model runs beside the replayer as a child process, `models/reference/record/walk.py`, through `uv` in its own locked environment, and the two speak JSON lines. To each step the replayer answers:

- **kept**: the step passed, and the model draws the next from the state it leaves;
- **withdrawn**: the kernel answers the step as not built; the model drops it, as if never drawn, and draws again. The model is a pure state machine, so its state stands as it was;
- **kept, with reads unread**: a read the kernel has not built, at the step that first states it, is never stated again.

A stop as not built is the kernel's declared boundary, by a step's form or by the state it meets. So a read that an earlier step answered and that is not built now, as when the thing it names has fallen due or its seat has no one to read it by, is left unread too, and counted apart: a run's notes say how many of the reads left unread were answered before, so that a read that stops being answered shows even where nothing differed. It is not read again in that walk, even if the state comes back. A read whose name only a read left unread bound, as an answer's message, which no entry names and the head it is served to binds, is left unread with it, and counted under its own words. A step kept before that no longer replays is a difference. So a walk keeps to what the kernel has built, and goes further as the kernel builds more.

Beside the reads, the replayer reads the kernel's own state after every step: it must be the fold of the verdicts from the start, and so from every point a backup could be taken. A fault in the state that no answer and no read shows is so found at the step that makes it.

Each walk is written to the folder as `walk-<seed>.jsonl`, which replays alone as any vector does. A walk that differed is one finding that names its seed, the step, the observation, and what the model and the kernel each gave. To replay it, run `cargo run -q -p replay -- walks/walk-<seed>.jsonl`; to walk its seed again against the same kernel, run `cargo run -q -p replay -- --walk <seed> --steps 60 --record walks`. The seed fixes every draw, and the kernel's answers fix what is withdrawn. A run's notes give its seeds first, then its census: each reason a step was withdrawn or a read left unread, with its count. Nothing holds the census: it says what the kernel has not built yet.

A walk with fresh seeds also runs hosted, as the job `walk` of `.github/workflows/ci.yml`, on a run started by hand on `main` alone, never on a change or on the schedule. `cargo xtask land` starts it, with `gh workflow run ci.yml --ref main`, when it has merged a change to a model, or one that the stage `replay` of `cargo xtask verify` runs for (the kernel, the replayer, the kit's vectors, `spec/passed.txt`, or a file that every crate's build reads, such as the lockfile), and whoever landed that change reads the run; its seeds are a hundred from the run's number, which its first note gives. A run that found a difference fails, and keeps the walks it wrote. In the checks of every pull request, walks recorded from the model with fixed seeds are the replayer's own vectors (`tools/replay/tests/replay/vectors/walk-*.jsonl`), and each must pass with the ledger's laws read after every step. Every step of a recorded walk was one the kernel decided when it was recorded, so a step that becomes not built fails its test, and is never out of scope.

## What the kit does not cover

- The rules marked `[awaits the model]`, which §13's table lists.
- An entry's fields that §1.1 leaves for later: each effect's generation, and an entry's own id, its digest and the hash chain.
- A refusal's fix, and the count of refusals.
- The reads the model holds no state for: projection and grades (§8.3), briefs, the cursor taken through, subscriptions, and what a runtime cannot evidence (§4.5).

## How the kit is made

The kit is recorded from the reference model's own suite by `models/reference/record/`. A step is kept only where replaying it through the model's surface into a fresh model gives the same answer and the same whole state as the test saw; a scenario that cannot be recorded so is listed in `spec/recorded.json` with why, and never forced. The model's suite holds the kit: every vector replays through the surface, the report accounts for every test, and every section of the specification is carried by a vector or marked as awaiting the model.
