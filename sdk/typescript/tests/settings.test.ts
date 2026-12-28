// SPDX-License-Identifier: Apache-2.0
/**
 * What a test gives its munus: roles and limits, which stand before the first call, or are refused
 * by name; and nothing of the shell's variables.
 */

import assert from "node:assert/strict";
import { chmodSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import { refused } from "../src/errors.ts";
import type { Refused } from "../src/errors.ts";
import { serve } from "../src/serve.ts";
import type { ServeOptions } from "../src/serve.ts";
import { MUNUS, folderOf, ran, said, script, servedTo, serving, setting } from "./programs.ts";

/** Two roles as the setting `charter.roles` takes them, each naming its five fields. */
const ROLES = [
  { name: "agent", match: "exact", lease: "none", scope: "key", eligible: "any" },
  { name: "desk", match: "exact", lease: "none", scope: "key", eligible: ["bo"] },
] as const;

/** What a refusal's message says of the variables that give the server its settings. */
const GIVEN =
  "`serve` gives `roles` as `MUNUS_CHARTER_ROLES` and `limits` as `MUNUS_CHARTER_LIMITS`:";

/** The refusal that `promise` rejects with, or an error of the test's where there is none. */
async function refusal(promise: Promise<unknown>): Promise<Refused> {
  try {
    await promise;
  } catch (error) {
    if (refused(error)) {
      return error;
    }
    throw error;
  }
  throw new Error("nothing was refused");
}

/**
 * A server's roles and limits are those its test gives, from the first call, and its clock is held
 * beside them.
 *
 * Scenario: a server given the roles `agent`, open to any principal, and `desk`, to bo alone, and a
 * burst of two messages a minute, its clock held. With no rule of the owner's, ana and bo register
 * at `agent`; ana sends bo three messages, the clock then moves a minute on, and she sends the
 * third again. The owner makes a `rule` of `agent`, and one of the burst.
 *
 * Expected behavior:
 * - ana's third message is refused by the burst, and lands a minute on;
 * - bo registers at `desk`, and ana is refused `not_eligible`;
 * - the owner's rules are refused `chartered` and `limit_chartered`;
 * - the log's lines after the first say that each role and the burst were declared.
 */
test("the roles and the limits a test gives stand before its first call", async (t) => {
  folderOf(t);
  const options = { program: MUNUS, held: true, roles: ROLES, limits: { burst: "2/1m" } };
  const served = await servedTo(t, options);
  const [ana, bo, owner] = [served.client("ana"), served.client("bo"), served.client("owner")];
  await ana.register("agent/ana");
  await bo.register("agent/bo");
  await bo.register("desk/bo");

  const keptOut = await refusal(ana.register("desk/ana"));
  await ana.send("agent/ana", "agent/bo", "one");
  await ana.send("agent/ana", "agent/bo", "two");
  const burst = await refusal(ana.send("agent/ana", "agent/bo", "three"));
  await served.moved((await served.now()) + 60);
  await ana.send("agent/ana", "agent/bo", "three");
  const role = await refusal(owner.rule("agent", { eligible: ["ana"], scope: "key" }));
  const limit = await refusal(
    owner.act({ act: "rule", as: "owner", declared: [["limit", [["burst", "9/1m"]]]] }),
  );

  assert.deepEqual(
    [keptOut, burst, role, limit].map(({ reason }) => reason),
    ["not_eligible", "burst", "chartered", "limit_chartered"],
  );
  assert.deepEqual(
    served.log
      .slice(1, 4)
      .map((line) => [line["role"], line["limit"], line["value"], line["change"]]),
    [
      ["agent", undefined, undefined, "declared"],
      ["desk", undefined, undefined, "declared"],
      [undefined, "burst", "2/1m", "declared"],
    ],
  );
});

/**
 * A role or a limit that the server does not take rejects with the server's own refusal, with the
 * change it asks for.
 *
 * Scenario: a role that gives its name alone; a limit of no known name; and one whose value is in
 * another form, beside a list of no roles.
 *
 * Expected behavior:
 * - `serve` rejects with `Refused`, of the reason `settings_refused`, whose details name the setting
 *   and the change, and whose message ends with that change;
 * - no folder is left.
 */
test("a role or a limit the server does not take is refused by name", async (t) => {
  const made = folderOf(t);
  const given: readonly ServeOptions[] = [
    { roles: [{ name: "agent" }] },
    { limits: { bursts: "2/1m" } },
    { roles: [], limits: { burst: "two" } },
  ];

  const errors = await Promise.all(
    given.map((options) => refusal(serve({ ...options, program: MUNUS }))),
  );

  assert.deepEqual(
    errors.map(({ reason, answers, details }) => [reason, answers, details["setting"]]),
    [
      ["settings_refused", "operator", "charter.roles"],
      ["settings_refused", "operator", "charter.limits"],
      ["settings_refused", "operator", "charter.limits"],
    ],
  );
  const changes = errors.map(({ details: { change } }) =>
    typeof change === "string" ? change : "",
  );
  assert.match(changes[0] ?? "", /each giving each of `name`, `match`, `lease`, `scope`/u);
  assert.match(changes[1] ?? "", /in place of `bursts` in `charter\.limits`/u);
  assert.match(changes[2] ?? "", /^Give `burst` of `charter\.limits` a count in a window/u);
  assert.deepEqual(
    errors.map(({ message }) => message.split("\n").slice(1)),
    changes.map((change) => [`${GIVEN} ${change}`]),
  );
  assert.deepEqual(readdirSync(made), []);
});

/**
 * The refusal of a setting is given where the folder cannot be removed, and so is that said.
 *
 * Scenario: a program that takes from the folder above its own the right to change it, and refuses
 * its start for a limit, as munus does.
 *
 * Expected behavior:
 * - `serve` rejects with `Refused`, whose message is the refusal, the change, and the system's
 *   error.
 */
test("a refused setting says what its stop could not do", async (t) => {
  const made = folderOf(t);
  t.after(() => {
    chmodSync(made, 0o700);
  });
  const error = {
    code: "generic",
    reason: "settings_refused",
    message: "No.",
    details: { change: "Give another." },
  };
  const line = JSON.stringify({ ok: false, error, fix: "Start again." });
  const program = serving(`chmod 500 "$PWD/.."; echo '${line}'; exit 1`);

  const { message } = await refusal(serve({ program, limits: { burst: "two" } }));

  const [left = ""] = readdirSync(made);
  const [says, change, unremoved = "", ...more] = message.split("\n");
  assert.equal(says, "settings_refused: No. Start again.");
  assert.equal(change, `${GIVEN} Give another.`);
  assert.match(unremoved, /^EACCES: permission denied/u);
  assert.ok(unremoved.endsWith(`'${join(made, left)}'`), unremoved);
  assert.deepEqual(more, []);
});

/**
 * A role or a limit that JSON has no form for is a `TypeError`, and starts nothing.
 *
 * Scenario: a role whose `eligible` is a set, not a number, or endless; and a limit that is each.
 *
 * Expected behavior:
 * - `serve` rejects with a `TypeError`, its words asserted whole, naming the option;
 * - the program was not run, and no folder is made.
 */
test("what is no JSON is refused before anything starts", async (t) => {
  const made = folderOf(t);
  const program = script('touch "$0.served"');
  const values = [new Set(["ana"]), Number.NaN, Number.POSITIVE_INFINITY];

  const words = await Promise.all(
    values.flatMap((value) => {
      // @ts-expect-error a set is no value of JSON, which a program with no types may still give
      const roles: ServeOptions = { program, roles: [{ ...ROLES[0], eligible: value }] };
      // @ts-expect-error nor is a number a limit's value
      const limits: ServeOptions = { program, limits: { burst: value } };
      return [said(serve(roles)), said(serve(limits))];
    }),
  );

  const ends = "holds what JSON has no form for, and `serve` gives it to the server as JSON";
  assert.deepEqual(
    words,
    values.flatMap(() => [`TypeError: \`roles\` ${ends}`, `TypeError: \`limits\` ${ends}`]),
  );
  await assert.rejects(ran(program), { code: "ENOENT" });
  assert.deepEqual(readdirSync(made), []);
});

/**
 * The server reads none of the shell's `MUNUS_` variables.
 *
 * Scenario: a shell whose `MUNUS_` variables ask for production, another space, a held clock, prose
 * and a store in a folder.
 *
 * Expected behavior:
 * - the owner's rule of a role lands in the space `dev`;
 * - `/v1/clock` is no route, 404: the clock is the system's.
 */
test("a variable of the shell's changes nothing of the server", async (t) => {
  folderOf(t);
  const shell = {
    MODE: "production",
    SPACE: "other",
    CLOCK: "held",
    OUTPUT: "human",
    STORE_KIND: "directory",
    STORE_DATA: "/nowhere",
  };
  for (const [name, value] of Object.entries(shell)) {
    setting(t, `MUNUS_${name}`, value);
  }
  const served = await servedTo(t, { program: MUNUS });

  const receipt = await served.client("owner").rule("agent", { eligible: "any", scope: "key" });
  const unrouted = await fetch(`${served.api}/v1/clock`, {
    method: "POST",
    headers: { authorization: `Bearer ${served.token}`, "munus-principal": "owner" },
    body: '{"to":"0"}',
  });

  assert.deepEqual(receipt.opened, []);
  assert.equal(unrouted.status, 404);
});
