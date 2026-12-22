// SPDX-License-Identifier: Apache-2.0
/**
 * A consumer's use of the package, compiled by the package's check against the packed package
 * under each configuration here: every public name, and the wire's open sums, whose declarations
 * the compiler checks too.
 */

import {
  canonical,
  digestOf,
  digestOfPlan,
  EXIT_CLASSES,
  MunusError,
  REASONS,
  Refused,
  refused,
} from "@munus/client";
import type { Code, Json, Reason, Registered, Wire } from "@munus/client";

/** A task's id, read from a thing a read names, as a consumer narrows the wire's keyed sum. */
export function taskOf(thing: Wire.read.Thing): string | undefined {
  return thing.task;
}

/** What the digest of a send, and a plan's, answer, or the fix of the refusal of a number. */
export async function digests(act: Wire.act.Act, plan: Json): Promise<string[]> {
  try {
    return [await digestOf(act), await digestOfPlan(plan), canonical({ act: "send" })];
  } catch (error) {
    if (refused(error, "malformed") && error instanceof Refused) {
      return [error.fix];
    }
    throw error instanceof MunusError ? error : new MunusError(String(error));
  }
}

/** The exit class of a reason's code, as the command line gives it. */
export function exitOf(reason: Reason): number | undefined {
  const registered: Registered | undefined = REASONS[reason];
  const code: Code | undefined = registered?.code;
  return code === undefined ? undefined : EXIT_CLASSES[code];
}

/** What a wait saw first of a task, by the wire's open sum of what is seen. */
export function seenFirst(waited: Wire.waited.Waited): Wire.seen.Seen | undefined {
  return "seen" in waited ? waited.seen[0] : undefined;
}
