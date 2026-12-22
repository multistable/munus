// SPDX-License-Identifier: Apache-2.0
/**
 * A plan against a live server in development (§5): a send that states `plan`, recorded as a gated
 * act that sends nothing; its read, which shows its form; its apply by the digest of that form,
 * which this client computes, sending what it holds; an apply whose pass failed thrown as the
 * refusal `plan_ended` with how the plan ended and the apply's receipt, and a retry of it thrown
 * the same, by `apply` or by `again`; an expiry stated on a send that is no plan refused before it is sent; and an apply made
 * under the hold of its seat, which a newer start at that seat fences. The Python client's
 * `test_plans.py`, ported.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { digestOfPlan } from "../src/digest.ts";
import { Client } from "../src/client.ts";
import { refused, unsure } from "../src/errors.ts";
import type { Receipt } from "../src/wire/receipt.ts";
import type { Seen } from "../src/wire/seen.ts";
import { Proxy } from "./proxy.ts";
import { registered, served, unattended } from "./served.ts";

const server = served();

/** The gated act a plan's receipt names in `opened`, its one fact. */
function gatedOf(receipt: Receipt): string {
  const [fact, ...more] = receipt.opened;
  assert.ok(fact?.kind === "gated_act" && more.length === 0, JSON.stringify(receipt));
  return fact.fact;
}

/** What `call` threw, or what it answered where it threw nothing. */
async function thrown(call: Promise<unknown>): Promise<unknown> {
  const answered = await call.catch((error: unknown) => error);
  return answered;
}

/** The ledger's time now and `seconds` on, in whole seconds. */
function on(seconds: number): number {
  return Math.floor(Date.now() / 1000) + seconds;
}

/**
 * A plan sends nothing until its author applies it; its read shows its form, and the apply of the
 * digest this client computes from that form sends what it holds.
 *
 * Scenario: ana, bo and cy each register at their own seat; ana plans `status?` to bo and cy as a
 * list, in a conversation she names `weekly`, with a deadline a day after it expires, an hour on,
 * so that its form states two pairs; she reads its gated act, and applies the plan that read
 * shows; then she waits, for no seconds, on the message the apply opened (§5, §4.7).
 *
 * Expected behavior:
 * - the plan's receipt names its gated act alone, and its plan the digest of two tasks, expiring at
 *   the instant stated; nothing waits at bo's seat;
 * - the read shows the act waiting for `apply`, and its form, whose digest is the plan's;
 * - the apply opens one message, and the wait on it lists a task at bo's seat and one at cy's,
 *   each by its id.
 */
test("a plan is read and applied by the digest of the form its read shows", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, bo] = await registered(server(), "bo");
  const [, cy] = await registered(server(), "cy");
  const expires = on(3600);

  const planned = await ana.send(from, [bo, cy], "status?", {
    context: "weekly",
    deadline: expires + 86_400,
    plan: true,
    expires,
  });
  const waiting = await unattended(server(), bo);
  const seen = await ana.readGated(from, gatedOf(planned));
  const applied = await ana.applyRead(from, seen);
  const [message, ...more] = applied.opened;
  const listed = await ana.wait(from, { message: message?.fact ?? "" }, { seconds: 0 });

  assert.deepEqual([planned.plan?.count, planned.plan?.expires], ["2", String(expires)]);
  assert.equal(waiting, "0");
  assert.deepEqual([seen.gated?.state, seen.gated?.waits], ["waiting", "apply"]);
  const form = seen.gated?.plan?.form;
  assert.equal(form === undefined ? "" : await digestOfPlan(form), planned.plan?.digest);
  assert.deepEqual([message?.kind, more.length], ["message", 0]);
  assert.deepEqual(
    listed.seen.map((each) => [each.task?.to, each.task?.id?.startsWith("task-")]),
    [
      [bo, true],
      [cy, true],
    ],
  );
});

/**
 * What is applied is the form that was read: `applyRead` hashes the form it is given, so a read
 * whose form was altered after it came names another plan, which the plane refuses, and nothing is
 * sent.
 *
 * Scenario: ana, bo and cy each register at their own seat; ana plans `status?` to bo and cy as a
 * list and reads its gated act; she applies that read with the list of its form reversed (§5).
 *
 * Expected behavior:
 * - the apply throws `Refused`, `plan_digest`;
 * - nothing waits at bo's seat or at cy's.
 */
test("an apply of a read whose form was altered is refused plan_digest, sending nothing", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, bo] = await registered(server(), "bo");
  const [, cy] = await registered(server(), "cy");
  const planned = await ana.send(from, [bo, cy], "status?", { plan: true });
  const seen = await ana.readGated(from, gatedOf(planned));
  const { gated } = seen;
  const form = gated?.plan?.form;
  assert.ok(gated?.plan !== undefined && form !== undefined, JSON.stringify(seen));
  const plan = { ...gated.plan, form: { ...form, to: form.to.toReversed() } };
  const altered: Seen = { gated: { ...gated, plan } };

  const applied = await thrown(ana.applyRead(from, altered));
  const waiting = [await unattended(server(), bo), await unattended(server(), cy)];

  assert.ok(refused(applied, "plan_digest"), String(applied));
  assert.deepEqual(waiting, ["0", "0"]);
});

/**
 * An apply whose pass failed is recorded, and ends its plan: it throws the refusal `plan_ended`
 * with the state a read of the plan shows and the failed check's values, keeping the apply's
 * receipt; a retry under its id throws the same; a new apply of the plan throws `plan_ended` with
 * the state alone.
 *
 * Scenario: ana and bo register; ana plans `status?` to bo and to `agnet/k2`, a seat of a role no
 * one declared, and applies it; she sends the apply again under its id; then applies the plan anew;
 * and reads its gated act (§5).
 *
 * Expected behavior:
 * - the apply throws `Refused`, `plan_ended`, with no status, its details the state `undeclared`,
 *   the nearest role, `agent`, and the address that names no declared role, `agnet/k2`, and its
 *   receipt names the plan's gated act and how it ended;
 * - its retry throws the same details and the same receipt;
 * - the new apply throws `plan_ended` with the state `undeclared` alone, and no receipt;
 * - the read shows the plan ended `undeclared`.
 */
test("an apply whose pass failed throws plan_ended with its values and its receipt", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, bo] = await registered(server(), "bo");
  const planned = await ana.send(from, [bo, "agnet/k2"], "status?", { plan: true });
  const plan = planned.plan?.digest ?? "";
  const id = `apply-${crypto.randomUUID()}`;

  const first = await thrown(ana.apply(from, plan, { id }));
  const retried = await thrown(ana.apply(from, plan, { id }));
  const anew = await thrown(ana.apply(from, plan));
  const seen = await ana.readGated(from, gatedOf(planned));

  assert.ok(refused(first, "plan_ended"), String(first));
  assert.equal(first.status, undefined);
  assert.deepEqual(first.details, { state: "undeclared", nearest: ["agent"], address: "agnet/k2" });
  const { receipt } = first;
  assert.deepEqual(
    [receipt?.ended?.gated, receipt?.ended?.ending],
    [gatedOf(planned), "undeclared"],
  );
  assert.ok(refused(retried, "plan_ended"), String(retried));
  assert.deepEqual([retried.details, retried.receipt], [first.details, receipt]);
  assert.ok(refused(anew, "plan_ended"), String(anew));
  assert.deepEqual([anew.details, anew.receipt], [{ state: "undeclared" }, undefined]);
  assert.deepEqual([seen.gated?.state, seen.gated?.ending], ["ended", "undeclared"]);
});

/**
 * `again` answers an apply as `apply` does: a retry of an apply whose pass failed throws
 * `plan_ended` with its values and the apply's receipt, never the receipt alone.
 *
 * Scenario: ana and bo register; ana plans `status?` to bo and to `agnet/k2`, a seat of a role no
 * one declared; she applies it through a proxy that passes each call on and loses every answer, so
 * the apply is unsure; the proxy then passes answers, and she sends its retry again (§5).
 *
 * Expected behavior:
 * - the apply throws `Unsure`;
 * - the retry throws `Refused`, `plan_ended`, its details the state `undeclared`, the nearest
 *   role, `agent`, and the address `agnet/k2`, and its receipt that of the retry's id, naming the
 *   plan's gated act and how it ended.
 */
test("an apply left unsure whose pass failed throws plan_ended when sent again", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, bo] = await registered(server(), "bo");
  const planned = await ana.send(from, [bo, "agnet/k2"], "status?", { plan: true });
  const proxy = await Proxy.start(server().api, 1_000_000);
  try {
    const through = new Client({
      server: proxy.url,
      token: () => server().token,
      principal: from.slice("agent/".length),
      deadline: 500,
      pause: 10,
      longest: 100,
    });

    const applied = await thrown(through.apply(from, planned.plan?.digest ?? ""));
    proxy.lose = 0;
    assert.ok(unsure(applied), String(applied));
    const again = await thrown(through.again(applied.retry));

    assert.ok(refused(again, "plan_ended"), String(again));
    assert.deepEqual(again.details, {
      state: "undeclared",
      nearest: ["agent"],
      address: "agnet/k2",
    });
    const { receipt } = again;
    assert.deepEqual(
      [receipt?.id, receipt?.ended?.gated, receipt?.ended?.ending],
      [applied.retry.id, gatedOf(planned), "undeclared"],
    );
  } finally {
    await proxy.close();
  }
});

/**
 * An expiry stated on a send that is no plan, and an apply of a read that shows no plan, are
 * refused before anything is sent.
 *
 * Scenario: ana and bo register; ana sends bo `status?` with an expiry and no `plan`; then applies
 * a read of nothing.
 *
 * Expected behavior:
 * - each throws `RangeError`, saying what is missing; bo's seat is served nothing.
 */
test("an expiry on a send that is no plan and a read with no form are refused before any call", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, bo] = await registered(server(), "bo");

  const unplanned = await thrown(ana.send(from, bo, "status?", { expires: 4600 }));
  const formless = await thrown(ana.applyRead(from, { nothing: {} }));

  assert.ok(unplanned instanceof RangeError && /only as a plan/u.test(unplanned.message));
  assert.ok(formless instanceof RangeError && /shows its plan/u.test(formless.message));
  assert.equal(await unattended(server(), bo), "0");
});

/**
 * An apply is made under the hold this client began at its seat, as a send is: once another start
 * at that seat replaced it, the apply is refused, and the plan sends nothing.
 *
 * Scenario: ana and bo register; ana plans `status?` to bo; another client of ana's starts anew at
 * her seat; ana's first client applies the plan's digest (§3.3, rule 3; §5).
 *
 * Expected behavior:
 * - the apply throws `Refused`, `superseded`;
 * - nothing waits at bo's seat.
 */
test("an apply is made under its seat's hold, which a newer start fences", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, bo] = await registered(server(), "bo");
  const planned = await ana.send(from, [bo], "status?", { plan: true, expires: on(3600) });
  await server()
    .client(from.replace(/^agent\//u, ""))
    .register(from);

  const fenced = await thrown(ana.apply(from, planned.plan?.digest ?? ""));

  assert.ok(refused(fenced, "superseded"), String(fenced));
  assert.equal(await unattended(server(), bo), "0");
});
