// SPDX-License-Identifier: Apache-2.0
/**
 * Where each entry of the package runs: the main entry, `.`, wherever `fetch` and Web Crypto
 * exist, needing nothing of Node's, as its compile with the web's library alone holds; `./serve`
 * on Node alone, imported by nothing the main entry imports.
 */

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { test } from "node:test";

/** The package's sources. */
const SOURCES = join(import.meta.dirname, "..", "src");

/** Each module specifier a file imports or re-exports from. */
const IMPORTED =
  /^(?:import|export)\b[^;]*?\bfrom\s+"(?<specifier>[^"]+)"|^import\s+"(?<bare>[^"]+)"/gmu;

/** The member's compiler. */
const TSC = join(import.meta.dirname, "..", "node_modules", ".bin", "tsc");

/** The configuration that compiles the main entry with the web's library and no types of Node's. */
const WEB = join(import.meta.dirname, "..", "tsconfig.web.json");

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
 * The main entry compiles with the compiler's web library and no types of Node's: whatever of
 * Node's it named, a module, a global or a type, the compiler would not find.
 *
 * Scenario: the member's compiler over `src/index.ts` and every module it reaches, under
 * `tsconfig.web.json`: the member's own settings, `lib` ES2024 and the DOM, `types` none.
 *
 * Expected behavior:
 * - the compiler exits 0 and prints nothing;
 * - `serve.ts` is not among the modules the main entry reaches, and the client, its errors and its
 *   digest are.
 */
test("the main entry compiles with the web's library and nothing of Node's", () => {
  const files = reached("index.ts");

  const compiled = spawnSync(TSC, ["--project", WEB, "--pretty", "false"], { encoding: "utf8" });

  assert.equal(compiled.status, 0, `${compiled.stdout}${compiled.stderr}`);
  assert.equal(compiled.stdout, "");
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
