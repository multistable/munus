// SPDX-License-Identifier: Apache-2.0
/**
 * Deep imports, which the package's exports refuse: each directive is itself an error where its
 * import resolves, whether by the file's path in the package or by its path under `dist/`.
 */

// @ts-expect-error a module of the package that its exports do not name, by its path in the package
export { canonical } from "@munus/client/dist/digest.js";
// @ts-expect-error a module of the package that its exports do not name, by its path under `dist/`
export { refused } from "@munus/client/errors.js";
