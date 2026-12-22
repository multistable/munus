// SPDX-License-Identifier: Apache-2.0
/**
 * What a call to munus fails with: six kinds under one base, each saying what happened and what
 * to do next as fields; the plane's refusal, the wire's problem field by field; and the branch a
 * program takes on each, which knows an error of another copy of the package too.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import {
  DoorRefused,
  MunusError,
  NotTheShape,
  Refused,
  Unauthenticated,
  Unreachable,
  Unsure,
  UnseenTasks,
  Untrusted,
  doorRefused,
  notTheShape,
  refused,
  unauthenticated,
  unreachable,
  unseenTasks,
  unsure,
  untrusted,
} from "../src/errors.ts";
import type { Failure, Kind } from "../src/errors.ts";
import { Client } from "../src/client.ts";
import { Retry } from "../src/retry.ts";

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
  const others = [new Error("lost"), new Unauthenticated("no answer"), "not_held"];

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

/** A retry of an act, as an act left unsure hands it back. */
const RETRY = new Retry({
  server: "http://127.0.0.1:7117",
  space: "dev",
  principal: "ana",
  id: "c-1",
  digest: "sha256:00",
  body: "{}",
});

/** What a program does with each kind of failure: one arm of a `switch` over `kind` each, reading its own fields. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- an error, whose fields `Error` leaves mutable
function handled(failure: Failure): string {
  switch (failure.kind) {
    case "refused":
      return `branch on ${failure.reason}`;
    case "unsure":
      return `send ${failure.retry.id} again`;
    case "unauthenticated":
      return `give another token: ${failure.why}`;
    case "not_the_shape":
      return `check the server's URL: ${failure.status}`;
    case "unreachable":
      return `make the call again: ${failure.why}`;
    case "untrusted":
      return `trust the server's authority: ${failure.why}`;
  }
}

/**
 * Each failure is one of six kinds, which a `switch` over `kind` names in full, and says what
 * happened and what to do next as fields, not only in its message.
 *
 * Scenario: one error of each kind: a refusal of a send to a seat not held; an act left unsure,
 * its answer lost; a token refused twice; an answer of status 404 that is no shape of the call;
 * a read that came to no answer; a server whose certificate is not trusted.
 *
 * Expected behavior:
 * - their kinds are the six, in that order, each with its own arm;
 * - each has a `why` and a `fix`, neither empty, and is a `MunusError` and an `Error`;
 * - the unsure act holds its retry and says to send it again with `again`.
 */
test("each failure is one of six kinds, and says what happened and what to do as fields", () => {
  const errors: readonly Failure[] = [
    new Refused(NOT_HELD),
    new Unsure(RETRY, "no whole answer"),
    new Unauthenticated("the server did not take the call's token, read twice"),
    new NotTheShape(404, "<html>"),
    new Unreachable("no connection: ECONNREFUSED"),
    new Untrusted(
      "the server's certificate is not one this client trusts for its host: CERT_HAS_EXPIRED",
    ),
  ];

  const kinds: Kind[] = errors.map((error) => error.kind);

  assert.deepEqual(kinds, [
    "refused",
    "unsure",
    "unauthenticated",
    "not_the_shape",
    "unreachable",
    "untrusted",
  ]);
  assert.equal(new Set(errors.map((error) => handled(error))).size, 6);
  for (const error of errors) {
    assert.ok(error.why !== "" && error.fix !== "", error.name);
    assert.ok(error instanceof MunusError && error instanceof Error);
  }
  const [, left] = errors;
  assert.ok(left instanceof Unsure);
  assert.equal(left.retry, RETRY);
  assert.match(left.fix, /client\.again\(error\.retry\)/u);
});

/**
 * Each kind's predicate knows its errors, of this copy of the package or another, and no other
 * kind's.
 *
 * Scenario: an error of each of the seven kinds the client makes itself, a turn's end that handed
 * back tasks and a door's refusal among them, and an error of another copy of the package for
 * each, marked as this package marks its errors and holding its kind.
 *
 * Expected behavior:
 * - `unsure`, `unauthenticated`, `notTheShape`, `unreachable`, `untrusted`, `unseenTasks` and
 *   `doorRefused` each answer true for the two of their kind, and false for every other.
 */
test("each kind's predicate knows its errors, whichever copy of the package made them", () => {
  const mine = [
    new Unsure(RETRY, "lost"),
    new Unauthenticated("twice"),
    new NotTheShape(404, ""),
    new Unreachable("no connection"),
    new Untrusted("not trusted"),
    new UnseenTasks(
      new Client({ server: "http://127.0.0.1:7117", token: () => "" }).turn("agent/bo"),
      [],
    ),
    new DoorRefused("bell", "unsigned", "the bell's bearer token is not one this door lets in"),
  ];
  const theirs = mine.map((error) =>
    Object.defineProperty(
      Object.assign(new Error(error.message), { kind: error.kind }),
      Symbol.for("munus.error"),
      { value: true },
    ),
  );
  const predicates = [
    unsure,
    unauthenticated,
    notTheShape,
    unreachable,
    untrusted,
    unseenTasks,
    doorRefused,
  ];

  const answers = predicates.map((known) => [...mine, ...theirs].map((error) => known(error)));

  const expected = predicates.map((_, row) =>
    [...mine, ...theirs].map((_error, column) => column % mine.length === row),
  );
  assert.deepEqual(answers, expected);
});
