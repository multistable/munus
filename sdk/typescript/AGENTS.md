The TypeScript client, `@munus/client`: the wire's shapes as types, its reasons, its refusal as one error, and an act's digest.
ESM with no dependency at run time, a pnpm project of its own; it speaks munus's HTTP API, and imports nothing of the workspace.

## Rules

- **Its types, its reasons and its examples are what `gen.ts` writes from the wire's schemas, registry and fixtures, never edited,** so that they are the wire's. Held by `tests/generated.test.ts`, which the stage `sdk/typescript` runs whenever `crates/` changes.
- **Every valid and newer example of the wire's fixtures is a value of its generated type,** so that a type the wire outgrew fails where it is compiled. Held by `tsc` over `tests/examples.ts`, in the stage `typescript`.
- **Every file is TypeScript that Node runs by removing its types: relative imports name `.ts`, and no syntax needs a transform,** so that the suite runs the files as written and the build only removes types. Held by `erasableSyntaxOnly` and `rewriteRelativeImportExtensions` in `tsconfig.json`, and by the suite, which Node runs with no build.
- **An act's digest is the wire's, and a number the wire's reader refuses raises its refusal, `malformed`, before anything is sent,** so that a client knows its act's receipt. A whole number is judged on the digits `JSON.stringify` writes for it: one of 64 bits past ±9007199254740991, 2^53 among them, is refused, where Python sends a float. A value is JSON as `JSON.stringify` sends it: `null`, a boolean, a number, a well-formed text, an `Array` with no hole, or a plain object with well-formed keys, neither with a `toJSON` nor a getter; any other, a `Date`, a lone surrogate, raises `TypeError` naming where it is. Held by `tests/digest.test.ts`, against the wire's `fixtures/digests.json`.
- **A refusal is one error, `Refused`, carrying the problem's reason, code, details and fix, and `refused(error, reason?)` knows it from any copy of the package,** so that a caller branches on the reason and never on the message. Held by `tests/errors.test.ts`.
- **The package as a consumer gets it, packed, passes publint and attw, has no dependency at run time, and compiles in a consumer on the compiler's defaults but `strict` and at the strictest, its declarations checked,** so that a published package works where it is installed. Held by `check.ts`, which the stage `typescript` runs last, each fault a `package` finding.
- **Every export states its types,** so that `tsc` writes each declaration from its own file. Held by `isolatedDeclarations`.
- **No promise is left unhandled, by `void` neither,** so that a rejection is never lost unseen. Held by oxlint's type-aware `no-floating-promises`, which excuses only `test` of `node:test`; `tests/planted/held.ts` holds a fault of each type-aware rule in place, so that linting without types finds its directive unused.
- **No package's install script runs, and no version younger than 14 days is installed,** so that installing the tools runs none of their code and a release withdrawn in its first days never arrives. Held by `pnpm-workspace.yaml` and the stage's `--ignore-scripts`.
- **Its tools come from its lock alone, and it states no version of pnpm, and of Node only the oldest its suite is run on,** so that a laptop and CI run the same tools, and the one pin of each (PIN-001) is the one in use. Held by `--frozen-lockfile` and `doctor`, which holds `engines.node` to `>=` the pin `node-floor`.

## Map

- `gen.ts`: writes `src/wire/`, one module of types for each schema, `src/reasons.ts`, and `tests/examples.ts`, from the wire.
- `check.ts`: the package's check: builds `src/` alone, packs it, and judges the tarball; it prints `<path>:<line>: <checker>: <message>` and exits 1 on a fault, 2 where a step could not run.
- `src/`: the package: `json.ts`, a JSON value; `errors.ts`, the refusal; `digest.ts`, an act's digest and a plan's; `index.ts`, the public names and nothing else; `wire/` and `reasons.ts`, generated.
- `tests/`: the suite, one file for each module; `planted/`, faults held in place for the lint, which nothing imports; `consumer/`, the consumer that only `check.ts` compiles, against the packed package, which the member's own compiler and linter leave out.
- `tsconfig.json` checks the sources, the tests, the generator and the check; `tsconfig.build.json` writes `dist/` from `src/` alone; `.oxlintrc.json` turns on oxlint's correctness, suspicious, pedantic and perf rules as errors, type-aware, with an unused directive an error too, lifts from the generated files alone the sizes and the three rules their form trips, and lets `gen.ts` print.

## Language

Reads from below: reason, code, digest, as the wire names them.

## Commands

```sh
pnpm install --frozen-lockfile --ignore-scripts --ignore-pnpmfile   # the locked tools; no install script runs
node gen.ts                                       # writes the types, the reasons and the examples again
node gen.ts --check                               # names each stale file, and exits 1 where one is
node --test --test-timeout=60000 'tests/*.test.ts'   # the suite
pnpm exec tsc -p tsconfig.json                    # the types
pnpm exec oxlint --config .oxlintrc.json --type-aware --deny-warnings .   # the lints, type-aware
pnpm exec prettier --list-different .             # the layout: names each file Prettier would change
node check.ts                                     # the package as a consumer gets it: each fault at its line
cargo xtask verify                                # from the root: all of these, as the stages `typescript` and `sdk/typescript` run them
```

## Pointers

- [The Python client](../python/AGENTS.md), whose calls and rules this client keeps one for one
