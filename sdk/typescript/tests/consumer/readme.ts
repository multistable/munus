// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { after, test } from "node:test";

import { refused } from "@munus/client";
import { serve } from "@munus/client/serve";

// `munus serve` in development, the program `MUNUS_BIN` names, at a port the system chooses.
const served = await serve();
after(() => served.stop());

const owner = served.client("owner");
const ana = served.client("ana");
const bo = served.client("bo");

/**
 * Bo answers the task ana sent, and ana's wait gives her the answer.
 *
 * Scenario: the owner lets any principal register as an `agent`; ana and bo register; ana sends
 * bo a task, which bo takes and answers.
 *
 * Expected behavior:
 * - ana's wait on the task gives bo's answer, `all well`;
 * - the task is closed: bo cannot take it again.
 */
test("ana sends bo a task, and bo answers it", async () => {
  await owner.rule("agent", { eligible: "any", scope: "key" });
  await ana.register("agent/ana");
  await bo.register("agent/bo");

  const receipt = await ana.send("agent/ana", "agent/bo", "status?");
  const task = receipt.opened?.[0]?.fact ?? "";
  await bo.take("agent/bo", task);
  await bo.answer("agent/bo", task, "all well");
  const waited = await ana.waitTask("agent/ana", task, { seconds: 0 });

  assert.equal(waited.answer?.text, "all well");
  await assert.rejects(bo.take("agent/bo", task), (error) => refused(error, "closed"));
});
