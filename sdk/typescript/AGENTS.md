The TypeScript client, `@munus/client`: its calls, the wire's shapes as types, its reasons, its failures as errors, and an act's digest.
ESM with no dependency at run time, a pnpm project of its own; it speaks munus's HTTP API, and imports nothing of the workspace. Its main entry runs wherever `fetch` and Web Crypto do; `@munus/client/serve`, which starts `munus serve` for a test, on Node alone.

## Rules

- **Its types, its reasons and its examples are what `gen.ts` writes from the wire's schemas, registry and fixtures, never edited,** so that they are the wire's. Held by `tests/generated.test.ts`, which the stage `sdk/typescript` runs whenever `crates/` changes.
- **Every valid and newer example of the wire's fixtures is a value of its generated type,** so that a type the wire outgrew fails where it is compiled. Held by `tsc` over `tests/examples.ts`, in the stage `typescript`.
- **Every file is TypeScript that Node runs by removing its types: relative imports name `.ts`, and no syntax needs a transform,** so that the suite runs the files as written and the build only removes types. Held by `erasableSyntaxOnly` and `rewriteRelativeImportExtensions` in `tsconfig.json`, and by the suite, which Node runs with no build.
- **An act's digest is the wire's, and a number the wire's reader refuses raises its refusal, `malformed`, before anything is sent,** so that a client knows its act's receipt. A whole number is judged on the digits `JSON.stringify` writes for it: one of 64 bits past ±9007199254740991, 2^53 among them, is refused, where Python sends a float. A value `JSON.stringify` would change, a `Date`, a hole, a getter, a lone surrogate, raises `TypeError` naming where it is. Held by `tests/digest.test.ts`, against the wire's `fixtures/digests.json`.
- **A call fails with one of five errors, each a `MunusError` whose `kind`, `why` and `fix` are fields: `Refused`, the plane's refusal, carrying the problem's reason, code, details and fix; `Unsure`, an act that may have landed, with its retry; `Unauthenticated`; `NotTheShape`; `Unreachable`. Each kind's predicate, `refused(error, reason?)` among them, knows it from any copy of the package,** so that a caller branches on the kind and the reason, never on the message. Another service's problem is no refusal: `NotTheShape`, or `Unsure` where an act may have landed. A mistake of the caller's, found before anything is sent, is a `RangeError` or a `TypeError` naming it. Held by `tests/errors.test.ts` and `tests/refusals.test.ts`.
- **An act carries the id made before its first attempt, and every attempt sends the bytes its digest was made of; a call that sent nothing is sent again until its deadline, and an act that may have landed and is not answered fails `Unsure` with its `Retry`, which `again` sends again, to its own server, space and principal alone,** so that a lost answer never lands an act twice. An attempt that sends nothing throws what stopped it, or leaves the act unsure after one that may have landed; `src/missed.ts` sorts what a failed `fetch` says. The timeout bounds a whole attempt, as `fetch` does not say when it connected. A `Retry-After` is waited, never past the deadline; each attempt of a wait asks for its whole seconds left. Held by `tests/calls.test.ts`, `again`, `retries`, `wait`, `crossed` and `connect`.
- **A turn's pull owes what it named once an attempt may have reached the plane, a fact in a cell `called` sets (`src/turn.ts`),** so that an `attend` ends only what its runtime saw. Held by `tests/turn.test.ts`, `duty`, `owed` and `carry`.
- **The token is the caller's callable's, read at every attempt, a first 401 sending the call once more with it read again; one a header cannot carry, or past `LONGEST_TOKEN`, is refused before anything is sent, and no error says a token or a server's URL,** so that an issuer's token is fresh and no log holds a secret. Held by `tests/tokens.test.ts`.
- **A server is `http://` on this machine, by the URL's text: `127.0.0.1`, `[::1]` or `localhost`; any other is refused, `https` among them until the client calls over TLS, as is a port `fetch` refuses to call, naming it,** so that a token never leaves the machine in clear. Held by `tests/server.test.ts`.
- **The main entry imports nothing of Node's and reads none of its globals, and it and its declarations compile with no types of Node's; `@munus/client/serve` alone imports Node's modules,** so that the client runs wherever `fetch` does. Held by `tests/entries.test.ts` and `check.ts`'s consumer.
- **Its tests call `munus serve` itself, the program `MUNUS_BIN` names, started by `@munus/client/serve` in development on `127.0.0.1` at a port the system chooses,** never a fake of the wire. The stage `sdk/typescript` names the program the workspace's tests build. What ends the program is the README's. Held by `tests/served.ts` and `tests/serve.test.ts`.
- **The package as a consumer gets it, packed, passes publint and attw, has no dependency at run time, and compiles in each consumer `check.ts` names, its declarations checked,** so that a published package works where it is installed. Held by `check.ts`, which the stage `typescript` runs last, each fault a `package` finding.
- **Every export states its types,** so that `tsc` writes each declaration alone. Held by `isolatedDeclarations`.
- **No promise is left unhandled, by `void` neither,** so that a rejection is never lost unseen. Held by oxlint's type-aware `no-floating-promises`, which excuses only `test` of `node:test`; `tests/planted/held.ts` holds a fault of each type-aware rule in place, so that linting without types finds its directive unused.
- **No package's install script runs, and no version younger than 14 days is installed,** so that installing the tools runs none of their code and a release withdrawn in its first days never arrives. Held by `pnpm-workspace.yaml` and the stage's `--ignore-scripts`.
- **Its tools come from its lock alone, and it states no version of pnpm, and of Node only the oldest its suite is run on,** so that a laptop and CI run the same tools, and the one pin of each (PIN-001) is the one in use. Held by `--frozen-lockfile`, `doctor`, which holds `engines.node` to `>=` the pin `node-floor`, and `ci floor`, CI's suite on that Node alone. Dependabot ignores majors of `@types/node` in its npm entry, which reaches this member alone as `/site` has none; it moves with the entry if they are split.

## Map

- `gen.ts`: writes `src/wire/`, one module of types for each schema, `src/reasons.ts`, and `tests/examples.ts`, from the wire.
- `check.ts`: the package's check: builds `src/` alone, packs it, and judges the tarball, each fault at its line.
- `src/`: the package: `client.ts`, the calls; `acts.ts`, each act's and signal's shape and the checks made before sending; `attempt.ts`, one attempt and the verdict on each, the server's URL, the token; `missed.ts`, what a failed `fetch` says of an attempt; `retry.ts`, an act left unsure; `turn.ts`, a runtime's turn; `errors.ts`, the five failures and `UnseenTasks`; `json.ts`, a JSON value; `digest.ts`, an act's digest and a plan's; `index.ts`, the public names and nothing else; `serve.ts`, the entry `@munus/client/serve`; `wire/` and `reasons.ts`, generated.
- `README.md`: for a user with nothing else; `tests/readme.test.ts` runs its first screen, `tests/consumer/readme.ts`.
- `tests/`: the suite, a file for each module or call family, against a server `served.ts` starts once a file; `proxy.ts`, a loopback proxy that loses, replaces or holds answers; `turns.ts`, the turn's helpers; `fixtures/`, Python's `Retry` as JSON; `planted/`, faults held in place for the lint, which nothing imports; `consumer/`, the consumer that only `check.ts` compiles, against the packed package, which the member's own compiler and linter leave out.
- `tsconfig.json` checks every file; `tsconfig.build.json` writes `dist/` from `src/` alone; `tsconfig.web.json` compiles the main entry as the web would; `.oxlintrc.json`, oxlint's rules as errors, type-aware, and what it lifts from the generated files and `gen.ts`.

## Language

Owns:

- **carry**, **duty**, **shown**: a turn's, [as Python's hub defines them](../python/AGENTS.md).
- **failure**: what a call fails with, one of five errors, `Failure`, a closed sum on its `kind`.
- **retry**: an act left unsure, its bytes as first sent, its id and digest, held by `Unsure`, sent again by `Client.again`, which `toJSON` keeps as text.

Reads from below: act, signal, read, turn, cursor, receipt, problem, reason, code, digest, as the wire names them.

## Commands

```sh
pnpm install --frozen-lockfile --ignore-scripts --ignore-pnpmfile  # the locked tools
node gen.ts  # writes the generated files again
node gen.ts --check  # exits 1, naming each stale file
MUNUS_BIN=<munus> node --test --test-timeout=60000 'tests/*.test.ts'  # the suite, against that program
pnpm exec tsc -p tsconfig.json  # the types
pnpm exec oxlint --config .oxlintrc.json --type-aware --deny-warnings .  # the lints, type-aware
pnpm exec prettier --list-different .  # the layout
node check.ts  # the package as a consumer gets it
cargo xtask verify  # from the root: all of these, as CI's stages run them
cargo xtask ci floor  # from the root: the suite on `node-floor`'s Node
```

## Pointers

- [The Python client](../python/AGENTS.md), whose calls and rules this client keeps one for one
