<!-- begin generated line -->
The published language: the shapes that the command line speaks, with their schemas.
<!-- end generated line -->
The row `wire`, which is this one crate.

## Rules

- **`wire` imports nothing of the workspace, `utils` included,** as the server's side and the clients' both read it and may not reach each other through it. Held by MAP-005.
- **A published shape changes only in a way that an older client can read (OUT-003):** a field added is optional, every field keeps its type and its constraints, the required fields stay, and a member enters a sum only where it is open on the wire, with a name the older catch-all reads; the registry keeps every reason with its code and declared keys, and every code with its exit class. The rules fail safe, and a refusal of a change that alters no value is taught in `tests/wire/breaks.rs`. Held by `tests/wire/schemas.rs`, `tests/wire/breaks.rs` and `verify`'s stage `gen`.
- **`schemas/<shape>.v<major>.json` and `registry.v1.json` are rewritten only by `cargo xtask gen`,** which runs the example `schemas` and refuses a break, as one rewritten by hand escapes the tests, and `verify` judges it against its copy at the base (OUT-003). Only a decided break raises a shape's major, in `tests/wire/derived.rs`. Each shape's constant, as `OUTPUT_SCHEMA`, gives the committed text.
- **A sum is closed in code and open on the wire where a newer version adds members:** a name travels as `Open<T>`, whose `Unknown<T>` only a read for `T` makes; `Description`, `Capacity` and, through `open::keyed_sum!`, `Signal`, `Signalled`, `Thing` and `Seen` keep an unknown key with its value; `Author` that or an unknown text; `Waited` an unknown answer with what it saw. Every sum but `Code` and `ExitClass` is `#[non_exhaustive]`, with its members in `ALL` or methods; those two are closed for good, as a ninth exit class would change what every script sees. `MadeAs`, an act's or a read's `as`, is closed on the wire too: a reader refuses any form but a seat and `owner`, naming both, so that nothing is read as the owner's that did not say so; a signal's, `AgentSeat`, is a seat alone. A word that holds a space is spelt with `_`.
- **Every reason is a member of `Reason`, in `src/reason.rs` alone,** with its one code, its texts, in `src/reason/texts.rs`, and the keys of its details, so no two crates name one reason; its constructor is on `Refusal`, under `src/refusal`, so a refusal made here carries the plane's message and fix, and one read carries what the line carried.
- **A known reason travels with its code, its `answers` and its declared keys, each key's text not empty,** its keys fixed when it is added, as a reader refuses a known reason lacking one; an undeclared key is accepted, a member it carries kept. Held by the schema's clauses and `src/pairing.rs`.
- **An HTTP answer carries a refusal as a `Problem`, RFC 9457's form:** `type` its reason's permanent address, under `Problem::PAGES`; `title` its message; then its other fields, and the guard that refused as `rule`; so readers of RFC 9457 and of the wire each read it whole. Held by `tests/wire/problems.rs`.
- **A leaf never makes `internal_error`;** only the program's outermost writer does, so it still prints its one line, with no text of the fault. A setting's value it does not take is `invalid_setting`, never `invalid_value`.
- **A text the wire binds is a type that holds no other:** `Text`, `Path`, `Name`, `Section`, `Natural` and `Digest<T>`, and a writer that gives one wrongly meets `Error`. A pattern binds the whole text, so a newline at its end is refused.
- **A number of 64 bits travels as a `Natural`, a string,** as numbers in A2A's metadata are doubles; a whole number of 64 bits in a free value, `declared` or `content`, lies within ±9007199254740991, held by `check_numbers`, not a library.
- **A typed field's type is one of the closed list `value`, `number`, `timestamp` and `text`, and its value travels as a string:** a `number` is a whole number of 64 bits, since whether one holds a fraction is not decided; a `timestamp` is seconds, as the ledger's time is. Held by `FieldType::admits`.
- **The kernel compares four digests: an act's, binding its id, its content's, for repeats, a selection's and a plan's; the command a fifth.** Each is SHA-256 of a hashed form under one key, `act`, `content`, `selection`, `plan` or `restore_plan`, so no two meet; the act's covers all but its id (`Act::hashed`; §8.1, the model). Held by `tests/wire/digests.rs` on RFC 8785's samples and `fixtures/digests.json`.
- **`Output::new` makes a line no deeper than 127 arrays and objects,** as deep as a reader reads; the crate prints no `Description` alone.
- **The reader says what it expected and what came, in a reader's words,** naming no type of Rust; what the JSON library says of text that is not JSON stays its own. Each of the crate's objects is read from an object alone.
- **A reader ignores a field that it does not know, and does not write it back.** A server is stricter with the body of a request in munus's own form: it refuses such a field. A key given twice is refused in the crate's own objects; inside a free value, the last one wins.
- **A line is written in one form, by `Output::line` and nothing else,** then one `\n`: no space between tokens, a shape's keys in its schema's order, and in a string the characters that `src/line.rs` lists escaped, so every reader sees one line and a terminal no control; a whole number of a shape has no fraction and no exponent.
- **Five things a schema cannot see, which the reader refuses:** a key given twice; half of a surrogate pair or a number past a 64-bit float; a whole number written `5.0` or `1e1`; a line deeper than 127; a free value's whole number past its limit.
- **Every example in `fixtures/<shape>/` is read, and written back byte for byte, or refused:** `valid.ndjson`, `newer.json` and all of `retry/`, which the SDKs read too; `left_out.json`, which this crate alone reads, as `newer.json` with each line written back; `numbers.json`, `invalid.json` with `because` and `rust`, and `act/forms.json`, each act's form the plane reads, with examples of it and of others. Held by `tests/wire/fixtures.rs`, `shapes.rs` and `forms.rs`.
- **`wire` turns on `preserve_order` of `serde_json` for the workspace's build of tests,** as only it keeps a schema's fields in order and a value byte for byte, so no crate may lean on a JSON map's default order.

## Language

Owns:

- **output**: the one JSON value that a command prints, as one line: `ok`, `command`, `args`, then `result`, or `error` and `fix`, then `next_actions`.
- **refusal**: what an output carries when the command was refused: its `error` (the code, the reason, `answers`, the message, the details) and its `fix`.
- **code**: the closed class of a refusal, which sets its exit class.
- **reason**: the plane's own name for a refusal, a member of the one registry. The specification's reason is an addressee's, given when it declines a task, and the plane's refusal there cites its rule.
- **exit class**: one of the eight numbers that a command exits with, each with its meaning.
- **next action**: a command that may follow, written so that it runs as it is; a template, whose parameters are written `<name>`, lives in a leaf's `template`.
- **description**: what `describe` returns, under one key of `Description::KEYS`.
- **leaf**: a command of the tree, as its description declares it in `Leaf`'s fields.
- **level**: of a line of a server's log, `info` or `error`; its `error` is no refusal's.
- **effect**: what a leaf does to the plane: read, signal, act or destructive. Not what an effector performs outside the ledger, which is the specification's.
- **open on the wire**: said of a sum whose member for the unknown keeps the text of a member it does not know.
- **voice**: whose text a string is: the plane's, a rule-maker's or a party's.
- **written form**: the one form in which a line is written.
- **hashed form**: the bytes a digest is taken of: a value in the form of RFC 8785.

Reads from below: nothing.

Never says: envelope, for the output, since an envelope is the typed half of a fact; canonical form, for the written form or the hashed form, since the specification's canonical form is a name's spelling for finding the nearest one.

Synonyms to avoid: response and reply, for output; status, for exit class; error, for a whole refusal, since `error` is the part holding the code, the reason, `answers`, the message and the details.

## Commands

```sh
cargo nextest run -p munus-wire     # the schemas, the registry, the compatibility cases, the examples and the digests
cargo test --doc -p munus-wire      # every public item's example
cargo xtask gen                     # rewrites the schemas and the registry from the types, and refuses a break
cargo package -p munus-wire --list  # what it publishes
```

## Pointers

- [`src/reason.rs`](src/reason.rs), the registry of reasons; [`src/text.rs`](src/text.rs), the spelling of each text; [`src/ledger/`](src/ledger/mod.rs), the kernel's words
- [`schemas/`](schemas/output.v1.json), the committed schemas; [`registry.v1.json`](registry.v1.json), the registry as data
- [`fixtures/`](fixtures/output/valid.ndjson), the examples that every language reads; [`fixtures/failures.json`](fixtures/failures.json), what the Python and TypeScript clients say to do next on each failure of their own, a row for each, which a test of each client reads and this crate does not
- [`tests/wire/compat.rs`](tests/wire/compat.rs), the rules of the compatibility tests
