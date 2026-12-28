// SPDX-License-Identifier: Apache-2.0
/**
 * Resolves the package's own name to its sources, whose version `stamped.ts` gives, so that the
 * README's first screen, `tests/consumer/readme.ts`, runs as a consumer writes it, with no build:
 * `node --import ./tests/resolving.ts tests/consumer/readme.ts`.
 */

import { registerHooks } from "node:module";

import "./stamped.ts";

/** Each of the package's entries, by the name a consumer imports, and the source it is. */
const ENTRIES: Readonly<Record<string, string>> = {
  "@munus/client": new URL("../src/index.ts", import.meta.url).href,
  "@munus/client/serve": new URL("../src/serve.ts", import.meta.url).href,
};

registerHooks({
  resolve: (specifier, context, next) => next(ENTRIES[specifier] ?? specifier, context),
});
