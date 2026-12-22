// SPDX-License-Identifier: Apache-2.0
/**
 * What a call to munus fails with: the plane's refusal, the wire's problem field by field, and the
 * one branch a program takes on it, `refused`, which knows a refusal of another copy of the
 * package too.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { MunusError, Refused, refused } from "../src/errors.ts";

/** The problem the plane answers a send to a seat that is not held. */
const NOT_HELD = {
  type: "https://w3id.org/munus/reasons/not_held",
  status: 409,
  title: "The seat is not held.",
  code: "refused",
  reason: "not_held",
  details: { seat: "agent/bo" },
  fix: "Take the seat first.",
  rule: "R12",
} as const;

/**
 * A refusal holds the problem the plane answered, field by field, and says it in its message.
 *
 * Scenario: a refusal made of the problem of a send to a seat that is not held, of status 409,
 * which names its rule; and one made of the same problem without its status and rule, as a
 * refusal the client gives before anything is sent.
 *
 * Expected behavior:
 * - the first holds its status, code, reason, details, fix, rule and page, its problem whole, and
 *   the message `not_held: The seat is not held. Take the seat first.`;
 * - it is a `MunusError` and an `Error`;
 * - the second has no status and no rule.
 */
test("a refusal holds its problem field by field, and one made before sending has no status", () => {
  const { status: _status, rule: _rule, ...unsent } = NOT_HELD;

  const sent = new Refused(NOT_HELD);
  const before = new Refused(unsent);

  assert.deepEqual(
    [sent.status, sent.code, sent.reason, sent.details, sent.fix, sent.rule, sent.page],
    [
      409,
      "refused",
      "not_held",
      { seat: "agent/bo" },
      "Take the seat first.",
      "R12",
      "https://w3id.org/munus/reasons/not_held",
    ],
  );
  assert.deepEqual(sent.problem, NOT_HELD);
  assert.equal(sent.message, "not_held: The seat is not held. Take the seat first.");
  assert.ok(sent instanceof MunusError && sent instanceof Error);
  assert.deepEqual([before.status, before.rule], [undefined, undefined]);
});

/**
 * `refused` answers whether an error is the plane's refusal, of a reason where one is named,
 * whichever copy of the package made it.
 *
 * Scenario: the refusal of a send to a seat not held; an error of another copy of the package,
 * marked as this package marks its errors, holding the same problem; a plain `Error`; a
 * `MunusError` that is no refusal; and a value that is no error.
 *
 * Expected behavior:
 * - the refusal is refused, and refused for `not_held`, not for `malformed`;
 * - so is the other copy's;
 * - the plain error, the `MunusError` and the value are not.
 */
test("refused knows the plane's refusal, of its reason, whichever copy of the package made it", () => {
  const mine = new Refused(NOT_HELD);
  const theirs = Object.defineProperty(
    Object.assign(new Error("not_held"), { problem: NOT_HELD, reason: "not_held" }),
    Symbol.for("munus.error"),
    { value: true },
  );
  const others = [new Error("lost"), new MunusError("no answer"), "not_held"];

  const answers = [mine, theirs].map((error: unknown) => [
    refused(error),
    refused(error, "not_held"),
    refused(error, "malformed"),
  ]);

  assert.deepEqual(answers, [
    [true, true, false],
    [true, true, false],
  ]);
  assert.deepEqual(
    others.map((error: unknown) => refused(error)),
    [false, false, false],
  );
});
