// SPDX-License-Identifier: Apache-2.0
/** The client's public names, and nothing else: the wire's shapes as types, and its reasons. */

export type { Json } from "./json.ts";
export type * as Wire from "./wire/index.ts";
export type { Code, Reason, Registered } from "./reasons.ts";
export { EXIT_CLASSES, REASONS } from "./reasons.ts";
