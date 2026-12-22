// SPDX-License-Identifier: Apache-2.0
/**
 * Where each entry of the package runs: the main entry, `.`, wherever `fetch` and Web Crypto
 * exist, needing nothing of Node's; `./serve` on Node alone, imported by nothing the main entry
 * imports.
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { test } from "node:test";

/** The package's sources. */
const SOURCES = join(import.meta.dirname, "..", "src");

/** Each module specifier a file imports or re-exports from. */
const IMPORTED =
  /^(?:import|export)\b[^;]*?\bfrom\s+"(?<specifier>[^"]+)"|^import\s+"(?<bare>[^"]+)"/gmu;

/** What only Node gives, by name, which code that runs elsewhere may not read. */
const NODE_ONLY = /\b(?:process|Buffer|require|__dirname|__filename)\b/u;

/** Each file the module `path` imports, by its path, and each specifier that is not a file of the package. */
function imports(path: string): { files: string[]; others: string[] } {
  const files: string[] = [];
  const others: string[] = [];
  for (const found of readFileSync(path, "utf8").matchAll(IMPORTED)) {
    const specifier = found.groups?.["specifier"] ?? found.groups?.["bare"] ?? "";
    if (specifier.startsWith("./") || specifier.startsWith("../")) {
      files.push(join(dirname(path), specifier));
    } else {
      others.push(specifier);
    }
  }
  return { files, others };
}

/** The code of `path` without its comments, which may name anything. */
function code(path: string): string {
  return readFileSync(path, "utf8")
    .replaceAll(/\/\*[\s\S]*?\*\//gu, "")
    .replaceAll(/^\s*\/\/.*$/gmu, "");
}

/** Every file `entry` reaches by its imports, itself among them, from the sources. */
function reached(entry: string): string[] {
  const seen = new Set<string>();
  const next = [join(SOURCES, entry)];
  for (let path = next.pop(); path !== undefined; path = next.pop()) {
    if (!seen.has(path)) {
      seen.add(path);
      next.push(...imports(path).files);
    }
  }
  return [...seen].map((path) => relative(SOURCES, path)).toSorted();
}

/**
 * The main entry's import graph names no module of Node's, or any module but its own files, and
 * none of its files reads what Node alone gives.
 *
 * Scenario: every file `src/index.ts` reaches by its imports and re-exports.
 *
 * Expected behavior:
 * - each specifier any of them names is a file of the package: no `node:` module, no package;
 * - none reads `process`, `Buffer`, `require`, `__dirname` or `__filename`;
 * - `serve.ts` is not among them, and the client, its errors and its digest are.
 */
test("the main entry's import graph names no node: module", () => {
  const files = reached("index.ts");

  const others = files.flatMap((file) => imports(join(SOURCES, file)).others);
  const reading = files.filter((file) => NODE_ONLY.test(code(join(SOURCES, file))));

  assert.deepEqual(others, []);
  assert.deepEqual(reading, []);
  assert.ok(!files.includes("serve.ts"));
  assert.ok(
    ["client.ts", "attempt.ts", "errors.ts", "digest.ts"].every((file) => files.includes(file)),
  );
});

/**
 * `./serve` is a module of the package the main entry does not reach, and the only one that names
 * Node's modules.
 *
 * Scenario: every file of the package's sources that names a module that is not one of its own.
 *
 * Expected behavior:
 * - `serve.ts` alone names any, each a `node:` module.
 */
test("serve alone imports Node's own modules", () => {
  const files = reached("serve.ts");

  const naming = files.filter((file) => imports(join(SOURCES, file)).others.length > 0);

  assert.deepEqual(naming, ["serve.ts"]);
  assert.ok(imports(join(SOURCES, "serve.ts")).others.every((name) => name.startsWith("node:")));
});
