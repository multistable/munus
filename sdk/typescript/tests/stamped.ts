// SPDX-License-Identifier: Apache-2.0
/**
 * The client's version, as a release gives it: the release stamps the program's version in the
 * package's `package.json`, where the repository's says `0.0.0`. Imported, or named to Node's
 * `--import`, this file answers a `require` of that page with the version stamped, so that `serve`
 * holds the suite's munus to the version of the workspace that built it; without it, `serve` starts
 * none.
 */

import { readFileSync } from "node:fs";
import { registerHooks } from "node:module";

/** The version of the workspace's packages, which the release stamps and the program says. */
export const OWN: string = versionOf(
  readFileSync(new URL("../../../Cargo.toml", import.meta.url), "utf8"),
);

/** The package's `package.json`. */
const PAGE = new URL("../package.json", import.meta.url);

/** The version that `[workspace.package]` of `manifest` states. */
function versionOf(manifest: string): string {
  const stated = /^\[workspace\.package\]\nversion = "(?<version>[^"]+)"$/mu.exec(manifest);
  const version = stated?.groups?.["version"];
  if (version === undefined) {
    throw new Error("the root `Cargo.toml` states no version first under `[workspace.package]`");
  }
  return version;
}

/** `package.json` as a release that stamps `version` writes it. */
export function stamped(version: string): string {
  return readFileSync(PAGE, "utf8").replace('"version": "0.0.0"', `"version": "${version}"`);
}

registerHooks({
  load: (url, context, next) =>
    url === PAGE.href
      ? { format: "json", source: stamped(OWN), shortCircuit: true }
      : next(url, context),
});
