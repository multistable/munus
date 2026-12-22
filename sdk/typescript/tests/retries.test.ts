// SPDX-License-Identifier: Apache-2.0
/**
 * An act's id kept across its attempts: an act whose answer is lost is sent again, the same bytes
 * under the same id, and lands once; an act whose every answer is lost hands back its retry, which
 * sent again lands once; and a retry kept as JSON is the retry it was. A call answered `busy` is
 * tried again no sooner than its `Retry-After` asks, and fails at once where that is past its
 * deadline.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { Client } from "../src/client.ts";
import { digestOf } from "../src/digest.ts";
import type { ClientOptions } from "../src/client.ts";
import { unreachable, unsure } from "../src/errors.ts";
import { Retry } from "../src/retry.ts";
import { Proxy, answered } from "./proxy.ts";
import { registered, served, unattended } from "./served.ts";

const server = served();

/** A client of `principal` at `url`, a proxy's, with the server's token and `options`. */
function through(url: string, principal: string, options: Partial<ClientOptions> = {}): Client {
  return new Client({ server: url, token: () => server().token, principal, ...options });
}

/** The id the act `body` names. */
function idOf(body: string): unknown {
  const act: unknown = JSON.parse(body);
  return typeof act === "object" && act !== null ? Reflect.get(act, "id") : undefined;
}

/** A whole answer `busy`, 503, of the code `transient`, that asks for a pause of `seconds`. */
function busy(seconds: number): string {
  const body = JSON.stringify({ status: 503, code: "transient", reason: "busy" });
  return answered(
    "503 Service Unavailable",
    "application/problem+json",
    body,
    `retry-after: ${seconds}\r\n`,
  );
}

/**
 * An act whose first answer is lost is sent again, the same bytes under the same id, and lands
 * once.
 *
 * Scenario: ana sends bo a task through a proxy that loses the first answer, after the server took
 * the act; the client sends it again, and its answer comes.
 *
 * Expected behavior:
 * - the call answers the act's receipt, opening one task;
 * - the proxy passed two calls, of the same request line and the same bytes, naming the
 *   receipt's id;
 * - one task waits at bo's seat.
 */
test("an act whose answer is lost is sent again under its id and lands once", async () => {
  const [, ana] = await registered(server(), "ana");
  const [, bo] = await registered(server(), "bo");
  const proxy = await Proxy.start(server().api, 1);
  try {
    const receipt = await through(proxy.url, ana.slice("agent/".length), { pause: 10 }).send(
      ana,
      bo,
      "status?",
    );

    const [first, second] = proxy.bodies;
    assert.equal(proxy.bodies.length, 2);
    assert.equal(proxy.lines[0], proxy.lines[1]);
    assert.equal(first, second);
    assert.equal(idOf(first ?? "{}"), receipt.id);
    assert.equal(receipt.opened?.length, 1);
    assert.equal(await unattended(server(), bo), "1");
  } finally {
    await proxy.close();
  }
});

/**
 * An act whose every answer is lost by the client's deadline hands back its retry, which sent
 * again lands once.
 *
 * Scenario: ana sends bo a task through a proxy that loses every answer, the client's deadline
 * half a second; then the proxy passes answers again, and the retry is sent again through it.
 *
 * Expected behavior:
 * - the call fails `Unsure`, whose retry holds the bytes the proxy passed, every attempt the same;
 * - the retry sent again answers the receipt of its id;
 * - one task waits at bo's seat.
 */
test("an act whose every answer is lost hands back its retry, which lands once", async () => {
  const [, ana] = await registered(server(), "ana");
  const [, bo] = await registered(server(), "bo");
  const proxy = await Proxy.start(server().api, 1000);
  try {
    const client = through(proxy.url, ana.slice("agent/".length), {
      deadline: 500,
      pause: 10,
      longest: 100,
    });

    const error = await client.send(ana, bo, "status?").catch((thrown: unknown) => thrown);
    proxy.lose = 0;
    assert.ok(unsure(error), String(error));
    const receipt = await client.again(error.retry);

    assert.deepEqual(new Set(proxy.bodies), new Set([error.retry.body]));
    assert.equal(receipt.id, error.retry.id);
    assert.equal(await unattended(server(), bo), "1");
  } finally {
    await proxy.close();
  }
});

/**
 * A retry written as JSON reads back as the retry it was, its bytes whole.
 *
 * Scenario: a retry of an act with content, its digest the act's and its principal stated,
 * written by `toJSON` and read by `fromJSON`; and one with no principal, which the JSON leaves
 * out.
 *
 * Expected behavior:
 * - each retry read back equals the retry written, field for field;
 * - the one with no principal is written without the field.
 */
test("a retry kept as json is the retry it was", async () => {
  const act = {
    id: "a1",
    act: "send",
    as: { seat: "agent/ana" },
    declared: ["agent/bo"],
    content: { text: "é\u2028" },
  };
  const body = JSON.stringify(act);
  const digest = await digestOf(act);
  const kept = { server: "http://127.0.0.1:1", space: "dev", id: "a1", digest, body };
  const stated = new Retry({ ...kept, principal: "ana" });
  const unstated = new Retry({ ...kept, principal: undefined });

  const back = await Promise.all(
    [stated, unstated].map((retry) => Retry.fromJSON(JSON.stringify(retry))),
  );

  assert.deepEqual(back, [stated, unstated]);
  assert.ok(!JSON.stringify(unstated).includes("principal"));
});

/**
 * A call answered `busy` with `Retry-After: 1` is tried again no sooner than a second later,
 * though the client's own pause is a hundredth of a second, at most a tenth.
 *
 * Scenario: ana reads her seat through a proxy that answers the first call `busy`, asking for a
 * pause of a second, and passes the next to the server; the client's pause starts at 10 ms and
 * grows to 100 ms at most, its deadline five seconds.
 *
 * Expected behavior:
 * - the read is answered her seat;
 * - the proxy heard two calls, of the same request line and the same bytes, the second no sooner
 *   than a second after the first.
 */
test("a busy answer is tried again no sooner than its retry-after asks", async () => {
  const [, ana] = await registered(server(), "ana");
  const proxy = await Proxy.start(server().api, 1);
  proxy.instead = busy(1);
  try {
    const client = through(proxy.url, ana.slice("agent/".length), {
      deadline: 5000,
      pause: 10,
      longest: 100,
    });

    const seen = await client.read(ana, { seat: ana });

    const [first = 0, second = 0] = proxy.times;
    assert.ok(seen.seat !== undefined);
    assert.equal(proxy.times.length, 2);
    assert.equal(proxy.lines[0], proxy.lines[1]);
    assert.equal(proxy.bodies[0], proxy.bodies[1]);
    assert.ok(second - first >= 1000, String(proxy.times));
  } finally {
    await proxy.close();
  }
});

/**
 * A call answered `busy` with a pause past its deadline fails at once, and is not tried again.
 *
 * Scenario: ana reads her seat through a proxy that answers every call `busy`, asking for a pause
 * of a minute; the client's deadline is a second, and the caller's signal ends the call at five,
 * so that a client that waited the minute fails here, not by the runner's timeout.
 *
 * Expected behavior:
 * - the read fails `Unreachable` within the deadline, never waiting the minute;
 * - the proxy heard one call.
 */
test("a pause asked past the deadline is not waited", async () => {
  const [, ana] = await registered(server(), "ana");
  const proxy = await Proxy.start(server().api, 1000);
  proxy.instead = busy(60);
  try {
    const client = through(proxy.url, ana.slice("agent/".length), {
      deadline: 1000,
      pause: 10,
      longest: 100,
    });
    const began = performance.now();

    const signal = AbortSignal.timeout(5000);
    const error = await client
      .read(ana, { seat: ana }, { signal })
      .catch((thrown: unknown) => thrown);

    assert.ok(unreachable(error), String(error));
    assert.ok(performance.now() - began < 1000);
    assert.equal(proxy.times.length, 1);
  } finally {
    await proxy.close();
  }
});
