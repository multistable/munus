// SPDX-License-Identifier: Apache-2.0
/**
 * What a call to munus fails with: the plane's refusal, as the wire's problem says it, one class
 * whose `reason` names it, and `refused`, the branch a program takes on it.
 */

import type { Json } from "./json.ts";
import type { Code } from "./reasons.ts";
import type { OpenReason, Problem, Reason } from "./wire/problem.ts";

/** The mark of an error of this package, by which `refused` knows one of another copy of it. */
const MARK = Symbol.for("munus.error");

/** A call to munus that came to no answer of the shape it asked for. */
export class MunusError extends Error {
  constructor(message: string) {
    super(message);
    this.name = new.target.name;
    Object.defineProperty(this, MARK, { value: true });
  }
}

/**
 * The plane refused the call: the problem it answered, field by field. `reason` names the refusal
 * and `code` its class, which a program branches on; `details` holds its facts by name; `fix` says
 * what to do; `rule` names the guard that refused, where one did. A refusal the client gives
 * before anything is sent has no status.
 */
export class Refused extends MunusError {
  readonly problem: Problem | Omit<Problem, "status">;
  readonly status: number | undefined;
  readonly code: Code;
  readonly reason: OpenReason;
  readonly details: { readonly [key: string]: Json };
  readonly fix: string;
  readonly rule: string | undefined;
  readonly page: string;

  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the wire's problem as JSON gives it, whose open reason the rule reads as mutable
  constructor(problem: Problem | Omit<Problem, "status">) {
    super(`${problem.reason}: ${problem.title} ${problem.fix}`);
    this.problem = problem;
    this.status = "status" in problem ? problem.status : undefined;
    this.code = problem.code;
    this.reason = problem.reason;
    this.details = problem.details;
    this.fix = problem.fix;
    this.rule = problem.rule;
    this.page = problem.type;
  }
}

/**
 * Whether `error` is the plane's refusal, of `reason` where one is named: a `Refused` of this copy
 * of the package or of another, which `instanceof` would not know.
 */
export function refused(error: unknown, reason?: Reason): error is Refused {
  if (typeof error !== "object" || error === null || !(MARK in error) || !("problem" in error)) {
    return false;
  }
  return reason === undefined || Reflect.get(error, "reason") === reason;
}
