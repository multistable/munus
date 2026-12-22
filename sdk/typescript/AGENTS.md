The TypeScript client, `@munus/client`: the wire's shapes as types, and its reasons.
ESM with no dependency at run time, a pnpm project of its own; it speaks munus's HTTP API, and imports nothing of the workspace.

## Rules

- **Its types, its reasons and its examples are what `gen.ts` writes from the wire's schemas, registry and fixtures, never edited,** so that they are the wire's. Held by `tests/generated.test.ts`, which the stage `sdk/typescript` runs whenever `crates/` changes.
- **Every valid and newer example of the wire's fixtures is a value of its generated type,** so that a type the wire outgrew fails where it is compiled. Held by `tsc` over `tests/examples.ts`, in the stage `typescript`.
- **Every file is TypeScript that Node runs by removing its types: relative imports name `.ts`, and no syntax needs a transform,** so that the suite runs the files as written and the build only removes types. Held by `erasableSyntaxOnly` and `rewriteRelativeImportExtensions` in `tsconfig.json`, and by the suite, which Node runs with no build.
- **Every export states its types,** so that `tsc` writes each declaration from its own file. Held by `isolatedDeclarations`.
- **No promise is left unhandled, by `void` neither,** so that a rejection is never lost unseen. Held by oxlint's type-aware `no-floating-promises`, which excuses only `test` of `node:test`; `tests/planted/held.ts` holds a fault of each type-aware rule in place, so that linting without types finds its directive unused.
- **No package's install script runs, and no version younger than 14 days is installed,** so that installing the tools runs none of their code and a release withdrawn in its first days never arrives. Held by `pnpm-workspace.yaml` and the stage's `--ignore-scripts`.
- **Its tools come from its lock alone, and it states no version of pnpm, and of Node only the oldest its suite is run on,** so that a laptop and CI run the same tools, and the one pin of each (PIN-001) is the one in use. Held by `--frozen-lockfile` and `doctor`, which holds `engines.node` to `>=` the pin `node-floor`.

## Map

- `gen.ts`: writes `src/wire/`, one module of types for each schema, `src/reasons.ts`, and `tests/examples.ts`, from the wire.
- `src/`: the package: `json.ts`, a JSON value; `index.ts`, the public names and nothing else; `wire/` and `reasons.ts`, generated.
- `tests/`: the suite, one file for each module; `planted/`, faults held in place for the lint, which nothing imports.
- `tsconfig.json` checks the sources, the tests and the generator; `tsconfig.build.json` writes `dist/` from `src/` alone; `.oxlintrc.json` turns on oxlint's correctness, suspicious, pedantic and perf rules as errors, type-aware, with an unused directive an error too, lifts from the generated files alone the sizes and the three rules their form trips, and lets `gen.ts` print.

## Language

Reads from below: reason, code, as the wire names them.

## Commands

```sh
pnpm install --frozen-lockfile --ignore-scripts --ignore-pnpmfile   # the locked tools; no install script runs
node gen.ts                                       # writes the types, the reasons and the examples again
node gen.ts --check                               # names each stale file, and exits 1 where one is
node --test --test-timeout=60000 'tests/*.test.ts'   # the suite
pnpm exec tsc -p tsconfig.json                    # the types
pnpm exec oxlint --config .oxlintrc.json --type-aware --deny-warnings .   # the lints, type-aware
pnpm exec prettier --list-different .             # the layout: names each file Prettier would change
cargo xtask verify                                # from the root: all of these, as the stages `typescript` and `sdk/typescript` run them
```

## Pointers

- [The Python client](../python/AGENTS.md), whose calls and rules this client keeps one for one
