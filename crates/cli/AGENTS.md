<!-- begin generated line -->
What speaks only the wire.
<!-- end generated line -->
The row `cli`. Its crates import `wire`, `utils` and one another, and never a context.

## Rules

- **Every command prints one line of JSON, written by the wire's `Output::line()` and by nothing else, and exits with its exit class; a server prints its log instead once it listens, an event a line,** so that an agent parses every byte, and every reader of lines reads one. A fault of the program prints `internal_error` and exits `1`, its own text in one note on standard error, as a start of `serve` that its port, data directory, volume or store keeps from listening prints its own reason; a write that fails exits `1` with a note. Only `cli/src/write.rs` writes either stream (OUT-001, `clippy::disallowed_methods`).
- **Every refusal is made by its reason's constructor in `wire`,** so that its message and fix are the plane's text. A reason a leaf needs and the registry lacks is added to `wire` first, never made here.
- **A line the parser refuses carries no `args`; every other output carries them as the line resolved them, a refusal's texts echoed,** so that a reader sees what was asked.
- **A next action is a line the program takes, made from the tree, the registry and the words, never from the caller's text:** it begins `munus `, holds no placeholder and sets no variable, and run back it is refused neither for usage nor as an unknown name. The literal retry of `timed_out` and `internal_error` is the one next action that carries the caller's words, since it asks for the same command again; it is safe because each word is single-quoted where `sh`, `bash` or `zsh` would read it otherwise, and none passes the bounds; it is left out where it would carry the refusal's line past `bound::REFUSAL`. `unsure`'s `munus again <id>` carries the act's id. A name is offered only when it is near (`cli/src/nearest.rs`, §8.1); where none is, the listing: `munus describe` for a name or a path, `munus <path> --help` for an option. A refusal about a setting offers none, its fix says the mend.
- **A line holds at most `bound::WORDS` words, and a word at most `bound::ARGUMENT` characters, or its leaf's longest declared value up to `bound::DIRECTORY` (`serve`'s `--data`), each refused past it before any search, and a path is sought no longer than the tree's longest; a refusal echoes at most `bound::ECHO` characters of any one text of the caller's, `args` among them, cut with `…`; a refusal's line holds at most `bound::REFUSAL` bytes,** so that no line is slow or long at the caller's choice.
- **The reader hands a leaf its options:** the `--name` and `--name <value>` of its template, as `--name value` or `--name=value`, `--` ending them; `missing_option` and `invalid_value` are made from the leaf's `parameters`, never by its code (`cli/src/line/options.rs`), but for values given together that no keyword there declares, which the leaf refuses `invalid_value` before it acts, as `rule` refuses `--eligible any` beside a principal.
- **`<path> --help` prints what `describe <path>` prints, and the root prints the tree,** so that help and description never differ.
- **A person asks for the readable form with `--human`, `MUNUS_OUTPUT=human` or the profile; the flag wins, and a value not understood is refused `invalid_setting`, the flag given or not.** The rendering is made by `cli/src/render.rs` from the output alone; every character of a string, a key too, that `Output::line()` escapes, and every control, is written as its escape, a test holding the two together character by character; colour only adds to its words, and is off under `NO_COLOR` or off a terminal.
- **Every leaf states its time limit, lists `cli::SHARED_REASONS` (`internal_error`, `timed_out`, `invalid_setting`), and states a line of its own, calling its own path, that provokes each other reason it lists but those it names unprovoked (`Command::unprovoked`), which no line `cli::run` runs can give: `serve`'s `port_taken` and its store's refusals, which only a served start gives, and `volume_full`, which only a full volume does; what only a server relays, or a session's world gives a leaf with no `--key`, each held by a session test.** At its limit a leaf is left unfinished while the program prints and exits, so its run must be safe to cut at any step, which no test can hold: a caller of `cli::answer` must exit after `timed_out`.
- **No leaf's path begins with a key of `describe`** (`Description::KEYS`), so that `describe <key> <name>` reads as one.
- **The census holds every leaf of `cli::tree()` through the outermost writer, `cli::run`,** in a test's world with no server, and each of its fourteen checks (`cli/tests/cli/census/checks.rs`) fails on a leaf or a run made wrong for it in `cli/tests/cli/planted.rs`; `refusals` also holds the stated lines themselves, and runs the reader's own refusals, made from the declaration, against every leaf. `internal_error` is held once there. **The process is the host's:** its exit status as the system sees it, its streams, the readable form and colour are held by `munus`'s tests and snapshots, never by the census.
- **A leaf runs in its tree's `World`: environment, working directory, random source and plane; `cli::tree()`'s has none, the program's is `World::system()`.** A session's file lies outside the repository, owner only, each write a draft renamed under its lock; no file, line or argument holds a token or a [credential](../../docs/profile.md). Another live session's file is `no_session`. An act's retry is kept there before its first attempt, and sent again only through `again`.
- **The words `describe` answers are the specification's table of words, §12,** written to `cli/src/words.rs` by an example, never by hand, and held to the table by `cli/tests/cli/words.rs`.

## Map

<!-- begin generated map -->
- [`cli/`](cli/AGENTS.md): the command tree that speaks the wire: its leaves, the reading of a line, the one renderer and the one writer.
- [`client/`](client/AGENTS.md): the client of munus: it speaks the wire over HTTP to a munus server, an act, a signal, a read or a wait at a time.
- [`kit/`](kit/AGENTS.md): the kit runs journeys of an agent fleet's use through a driver, under faults, and keeps the score.
<!-- end generated map -->

## Language

### cli

Owns:

- **line**: the words after the program's name, which name a leaf by its path and give its arguments.
- **form**: what a reader is given: the one line of JSON, or the rendering.
- **rendering**: the readable form of an output, made from that output alone.
- **time limit**: the longest a leaf runs, its `timeout_seconds`, at which it refuses `timed_out`.
- **census**: the test that reads the whole tree, runs each leaf's examples, refusals and help, and fails each leaf that breaks the contract.

Reads from below: output, refusal, code, reason, exit class, next action, description, leaf, effect, all `wire`'s.

Never says: envelope or response, for the output; status, for the exit class.

### client

Owns:

- **call**: one exchange with a munus server on a route of the API: an act, a signal, a read, a wait, or in development a move of the held clock.
- **attempt**: one sending of a call's bytes, on a connection of its own.
- **failure**: what a call answers when no typed answer came, of one class: refused, unauthenticated, transport, not the shape, or withheld.
- **withheld**: said of a call that the client itself will not send.
- **unsure**: said of an act when no answer to any attempt says whether it was recorded.
- **literal retry**: what an unsure act hands back: its server, its principal, its space, its id and its bytes, sent again as they were.
- **session's seat**: the seat a client fills in what a call is made as, where its caller states nothing.

Reads from below: act, receipt, signal, read, problem, refusal, code, all `wire`'s.

Never says: response, for an answer; error, for a failure.

### kit

Owns:

- **journey**: a short scenario of an agent fleet's use, with its expected outcome, run through a driver and mapped to the invariants it holds.
- **driver**: what a journey asks of one implementation, in the kit's words: in process, through a running program, or an incumbent.
- **invariant**: a property a journey holds, pass or fail, under injected faults, in the kit's words and mapped to §11.
- **run**: one journey through one driver, under nothing or one fault: held, broke or not built.
- **tier**: in process, or through a running munus, the headline.
- **line**: the scoreboard as one line a person reads and one JSON object an agent reads.

Reads from below: nothing.

Never says: vector, for a journey: a vector is the conformance kit's recorded trace, which a replayer judges.

## Commands

```sh
cargo nextest run -p munus-cli                                          # the crate's tests, the census and its planted leaves
cargo nextest run -p munus-cli --test cli -E 'test(/^planted::/)'       # the census alone
cargo nextest run -p munus-client                                       # the client against a scripted server
cargo xtask gen                                                   # rewrites cli/src/words.rs from docs/spec/kernel.md, with the example `words`; `--check` writes nothing
cargo run -q -p munus -- describe --human                         # the program, in the readable form
```

## Pointers

- [The specification](../../docs/spec/kernel.md): §8.1 for the near names, §12 for the words
- [`../wire/AGENTS.md`](../wire/AGENTS.md), the shapes every output is made of
