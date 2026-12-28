// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { test } from "node:test";

import { refused } from "@munus/client";
import { serve } from "@munus/client/serve";

const AGENT = { name: "agent", match: "exact", lease: "none", scope: "key", eligible: "any" };

/**
 * A second message within the minute is refused, and lands once the minute has passed.
 *
 * Scenario: a server whose clock is held, given the role `agent` and a limit of one message a
 * minute; ana sends bo two messages, then the second again a minute on.
 *
 * Expected behavior:
 * - the second is refused by the limit, `burst`, and lands a minute on;
 * - the server's log holds that one refusal.
 */
test("ana sends one message a minute", async () => {
  const served = await serve({ held: true, roles: [AGENT], limits: { burst: "1/1m" } });
  try {
    const ana = served.client("ana");
    await ana.register("agent/ana");
    await served.client("bo").register("agent/bo");

    await ana.send("agent/ana", "agent/bo", "one");
    const second = ana.send("agent/ana", "agent/bo", "two");
    await assert.rejects(second, (error) => refused(error, "burst"));
    await served.moved((await served.now()) + 60);
    await ana.send("agent/ana", "agent/bo", "two");
  } finally {
    await served.stop();
  }

  const refusals = served.log.filter((line) => line["event"] === "act.refused");
  assert.deepEqual(
    refusals.map((line) => line["reason"]),
    ["burst"],
  );
});
