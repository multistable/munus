// SPDX-License-Identifier: Apache-2.0
/**
 * An act sent again with `again`, as an `Unsure`'s `fix` says: the retry's bytes, under its id, to
 * its own server, space and principal alone, answered with the act's receipt however often it is
 * sent. (A retry whose answer was lost needs a proxy that loses it: the next pull request's.)
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { digestOf } from "../src/digest.ts";
import { Retry } from "../src/retry.ts";
import { registered, served, unattended } from "./served.ts";

const server = served();

/**
 * An act that landed is settled by `again` with its receipt, and its seat holds it once.
 *
 * Scenario: ana sends bo a task under an id she gives; she sends it again with `again`, from a
 * retry of the same bytes, as an `Unsure` would hold it, twice.
 *
 * Expected behavior:
 * - each `again` answers the first receipt;
 * - one task waits at bo's seat.
 */
test("an act that landed is settled by again with its receipt", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, to] = await registered(server(), "bo");
  const act = {
    id: `c-${crypto.randomUUID()}`,
    act: "send",
    as: { seat: from },
    declared: [to],
    content: "status?",
  };
  const first = await ana.act(act);
  const retry = new Retry({
    server: ana.server,
    space: ana.space,
    principal: ana.principal,
    id: act.id,
    digest: await digestOf(act),
    body: JSON.stringify(act),
  });

  const settled = [await ana.again(retry), await ana.again(retry)];

  assert.deepEqual(settled, [first, first]);
  assert.equal(await unattended(server(), to), "1");
});

/**
 * A retry is sent again only by a client of its own server, space and principal: any other is
 * refused before anything is sent.
 *
 * Scenario: a retry of ana's, kept for the suite's server, space `dev`; `again` by bo's client of
 * the same server, and by ana's client of another space.
 *
 * Expected behavior:
 * - each throws `RangeError`, saying a retry is sent again only to its own server, space and
 *   principal.
 */
test("a retry kept for another server, space or principal is refused", async () => {
  const [ana, from] = await registered(server(), "ana");
  const act = { id: "c-1", act: "attend", as: { seat: from }, declared: ["u1"] };
  const retry = new Retry({
    server: ana.server,
    space: ana.space,
    principal: ana.principal,
    id: act.id,
    digest: await digestOf(act),
    body: JSON.stringify(act),
  });
  const others = [server().client("bo"), server().client(ana.principal, { space: "other" })];

  const refusals = await Promise.all(
    others.map((other) => other.again(retry).catch((error: unknown) => error)),
  );

  for (const error of refusals) {
    assert.ok(error instanceof RangeError, String(error));
    assert.match(error.message, /only to its own server, space and principal/u);
  }
});
