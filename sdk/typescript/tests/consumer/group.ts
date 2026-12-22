// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { after, test } from "node:test";

import { serve } from "@munus/client/serve";

const served = await serve();
after(() => served.stop());

const owner = served.client("owner");
const ana = served.client("ana");

/**
 * Ana plans a notice to two deals, reads the plan, applies what she read, and follows the notice
 * by its message.
 *
 * Scenario: the owner lets any principal register as an `agent`; ana registers; she plans a notice
 * to `agent/d-101` and `agent/d-102`, reads the plan, applies it, and waits for no seconds on the
 * message it opened.
 *
 * Expected behavior:
 * - the plan's read lists the two deals in the order given;
 * - the wait lists a task at each deal, in that order, each still waiting for its runtime.
 */
test("ana plans a notice to two deals, applies what she read, and follows its message", async () => {
  await owner.rule("agent", { eligible: "any", scope: "key" });
  await ana.register("agent/ana");
  const deals = ["agent/d-101", "agent/d-102"];

  const planned = await ana.send("agent/ana", deals, "Carrier X paused quotes.", { plan: true });
  const seen = await ana.readGated("agent/ana", planned.opened[0]?.fact ?? "");
  const applied = await ana.applyRead("agent/ana", seen);
  const message = applied.opened[0]?.fact ?? "";
  const report = await ana.wait("agent/ana", { message }, { seconds: 0 });

  assert.deepEqual(seen.gated?.plan?.form?.to, deals);
  assert.deepEqual(
    report.seen.map((each) => [each.task?.to, each.task?.position]),
    deals.map((deal) => [deal, "waiting"]),
  );
});
