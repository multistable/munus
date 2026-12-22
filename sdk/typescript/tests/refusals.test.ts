// SPDX-License-Identifier: Apache-2.0
/**
 * The plane's refusals, live: each is a `Refused` holding the wire's problem field by field, which
 * `refused(error, reason)` branches on; and a call whose token the server does not take is
 * `Unauthenticated`.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { Client } from "../src/client.ts";
import { notTheShape, refused, unauthenticated, unsure } from "../src/errors.ts";
import { REASONS } from "../src/reasons.ts";
import { listening } from "./listener.ts";
import { Proxy, answered } from "./proxy.ts";
import { said } from "./said.ts";
import { named, registered, served } from "./served.ts";

const server = served();

/** A token of the development form that the server never issued. */
function unissued(): string {
  return `dev_${"0".repeat(32)}`;
}

/**
 * An act made as a seat its principal does not attend is refused `not_holder`, with its fix.
 *
 * Scenario: ana, who registered nowhere, sends as `agent/nobody-here`.
 *
 * Expected behavior:
 * - it is refused `not_holder`, of the code `refused`, status 409, with the registry's fix.
 */
test("an act as a seat its principal does not attend is refused not_holder", async () => {
  const ana = server().client(named("ana"));

  const error = await ana
    .send("agent/nobody-here", "agent/bo", "hi")
    .catch((thrown: unknown) => thrown);

  assert.ok(refused(error, "not_holder"));
  assert.deepEqual([error.code, error.status], ["refused", 409]);
  assert.equal(error.fix, REASONS["not_holder"]?.fix);
});

/**
 * A take of a seat of a role the space does not declare is refused `undeclared`, naming the
 * declared roles nearest the one it gave.
 *
 * Scenario: a principal registers at `agents/x`, a role the owner never declared, beside `agent`.
 *
 * Expected behavior:
 * - it is refused `undeclared`, whose details' `nearest` names `agent`.
 */
test("a take of a seat of a role not declared is refused undeclared, with the nearest", async () => {
  const who = server().client(named("who"));

  const error = await who.register("agents/x").catch((thrown: unknown) => thrown);

  assert.ok(refused(error, "undeclared"));
  const nearest = error.details["nearest"];
  assert.ok(Array.isArray(nearest) && nearest.includes("agent"), JSON.stringify(nearest));
});

/**
 * A take of a task that has already ended is refused `closed`.
 *
 * Scenario: ana sends bo a task; bo takes it and answers it; bo takes it again.
 *
 * Expected behavior:
 * - the second take is refused `closed`.
 */
test("a take of a task that has ended is refused closed", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [bo, to] = await registered(server(), "bo");
  const task = (await ana.send(from, to, "status?")).opened[0]?.fact ?? "";
  await bo.take(to, task);
  await bo.answer(to, task, "done");

  await assert.rejects(bo.take(to, task), (error: unknown) => refused(error, "closed"));
});

/**
 * A call whose token the server does not take is `Unauthenticated`, and no refusal of the plane.
 *
 * Scenario: a client of the server whose token callable gives a token of another server; it reads
 * a task.
 *
 * Expected behavior:
 * - the read fails `Unauthenticated`, which `refused` does not know.
 */
test("a call with a token the server does not take is unauthenticated", async () => {
  const stranger = new Client({ server: server().api, token: unissued, principal: "ana" });

  const error = await stranger.readTask("agent/ana", "task-1").catch((thrown: unknown) => thrown);

  assert.ok(unauthenticated(error));
  assert.ok(!refused(error));
});

/** A problem of another service at a path it does not serve, as a framework writes one. */
const FOREIGN = {
  status: 404,
  type: "application/problem+json",
  body: JSON.stringify({ type: "about:blank", title: "Not Found", status: 404, instance: "/v1" }),
} as const;

/**
 * A problem that is not munus's, as another service on this machine answers a call it does not
 * serve, is no refusal of the plane: it is `NotTheShape`, at once, for a read and for an act on its
 * first attempt, since a 4xx of another service recorded nothing.
 *
 * Scenario: a listener that answers every call 404, typed a problem, as a framework does at a path
 * it does not serve: a type, a title and a status, none of the wire's fields; a client of it whose
 * deadline is 2 s reads a task, then sends an act whose id is `c-foreign`.
 *
 * Expected behavior:
 * - the read is `NotTheShape`, of status 404 and the listener's body, and no `Refused`;
 * - the act is `NotTheShape` alike, holding no retry and saying nothing of its id;
 * - the listener took one call of each: nothing was tried again.
 */
test("a problem that is not munus's is not the call's shape, never a refusal", async () => {
  const other = await listening(FOREIGN);
  try {
    const client = new Client({ server: other.url, token: () => "t", deadline: 2000, pause: 10 });

    const read = await client.readTask("agent/ana", "task-1").catch((error: unknown) => error);
    const afterRead = other.calls();
    const act = await client
      .act({ id: "c-foreign", act: "attend", as: { seat: "agent/ana" }, declared: ["u1"] })
      .catch((error: unknown) => error);

    assert.ok(notTheShape(read) && read.status === 404 && read.body === FOREIGN.body, String(read));
    assert.ok(notTheShape(act) && act.status === 404 && act.body === FOREIGN.body, String(act));
    assert.ok(!refused(read) && !refused(act));
    assert.ok(!Object.hasOwn(act, "retry") && !said(act).includes("c-foreign"));
    assert.deepEqual([afterRead, other.calls()], [1, 2]);
  } finally {
    await other.close();
  }
});

/**
 * An act that another service answers with a 4xx problem after an attempt that may have landed is
 * `Unsure`, with its retry: the attempt before may have reached munus.
 *
 * Scenario: a listener that answers a first call 503, as text, and every call after with another
 * service's 404 problem; a client of it whose deadline is 2 s sends an act.
 *
 * Expected behavior:
 * - the act is `Unsure`, holding the act's retry, and no `Refused`;
 * - the listener took two calls.
 */
test("an act answered by another service's problem after it may have landed is unsure", async () => {
  const other = await listening([{ status: 503, type: "text/plain", body: "busy" }, FOREIGN]);
  try {
    const client = new Client({ server: other.url, token: () => "t", deadline: 2000, pause: 10 });

    const act = await client
      .act({ id: "c-foreign", act: "attend", as: { seat: "agent/ana" }, declared: ["u1"] })
      .catch((error: unknown) => error);

    assert.ok(unsure(act) && act.retry.id === "c-foreign", String(act));
    assert.ok(!refused(act));
    assert.equal(other.calls(), 2);
  } finally {
    await other.close();
  }
});

/** Bodies of a 200 that are JSON and no object, so the answer of no call. */
const SHAPELESS = ["null", "5", '"x"', "true", "[]"] as const;

/** A proxy before the server that answers every call a 200 of `body`, passing none on. */
async function shapeless(body: string): Promise<Proxy> {
  const proxy = await Proxy.start(server().api, 0);
  proxy.held = Number.MAX_SAFE_INTEGER;
  proxy.instead = answered("200 OK", "application/json", body);
  return proxy;
}

/** A client of `proxy` whose deadline is 300 ms. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the proxy the client calls through
function through(proxy: Proxy): Client {
  return new Client({ server: proxy.url, token: () => "t", deadline: 300, pause: 10, longest: 50 });
}

/** What `call` came to: the status and body of a `NotTheShape`, or what else it gave or threw. */
function verdict(call: Promise<unknown>): Promise<string> {
  return call.then(
    (value) => `answered ${JSON.stringify(value)}`,
    (error: unknown) => (notTheShape(error) ? `${error.status} ${error.body}` : String(error)),
  );
}

/**
 * A 200 whose body is JSON but no object is none of the wire's answers, so a signal, a read and a
 * wait each fail `NotTheShape` at once, holding the body as it came, and nothing else is thrown.
 *
 * Scenario: for each of `null`, `5`, `"x"`, `true` and `[]`, a proxy that answers every call a 200
 * of that body, typed JSON, passing none on; a client of it signals a cursor, reads a task, and
 * waits on the task for no seconds.
 *
 * Expected behavior:
 * - each call is `NotTheShape`, known by `notTheShape`, of status 200 and the body's text;
 * - each proxy heard three calls: nothing was tried again.
 */
test("a 200 whose body is no JSON object is not the shape of a signal, a read or a wait", async () => {
  const told = await Promise.all(
    SHAPELESS.map(async (body) => {
      const proxy = await shapeless(body);
      try {
        const client = through(proxy);
        const cursor = { cursor: { as: { seat: "agent/ana" }, task: "task-1" } };
        return [
          await verdict(client.signal(cursor)),
          await verdict(client.readTask("agent/ana", "task-1")),
          await verdict(client.waitTask("agent/ana", "task-1", { seconds: 0 })),
          proxy.bodies.length,
        ];
      } finally {
        await proxy.close();
      }
    }),
  );

  assert.deepEqual(
    told,
    SHAPELESS.map((body) => [`200 ${body}`, `200 ${body}`, `200 ${body}`, 3]),
  );
});

/**
 * An act answered a 200 whose body is no object at every call is answered no receipt each time:
 * it may have landed, so it is sent again until its deadline and is then `Unsure` with its retry,
 * as an act answered any other answer that is no receipt; the check of a read's answer does not
 * reach it.
 *
 * Scenario: for each of `null`, `5`, `"x"`, `true` and `[]`, a proxy that answers every call a 200
 * of that body, passing none on; a client of it, whose deadline is 300 ms, sends an act of its own
 * id.
 *
 * Expected behavior:
 * - each act is `Unsure`, its retry holding the act's id, and no `NotTheShape`, however many times
 *   it was sent.
 */
test("an act answered a 200 whose body is no JSON object is unsure with its retry", async () => {
  const told = await Promise.all(
    SHAPELESS.map(async (body, at) => {
      const proxy = await shapeless(body);
      try {
        const id = `c-shapeless-${at}`;
        const act = { id, act: "attend", as: { seat: "agent/ana" }, declared: ["u1"] } as const;
        const error = await through(proxy)
          .act(act)
          .catch((thrown: unknown) => thrown);
        const kept = unsure(error) && error.retry.id === id && !notTheShape(error);
        return kept ? "unsure, its retry kept" : String(error);
      } finally {
        await proxy.close();
      }
    }),
  );

  assert.deepEqual(
    told,
    SHAPELESS.map(() => "unsure, its retry kept"),
  );
});

/**
 * An act answered a 200 whose body is no object is answered no receipt: it may have landed, so it
 * is sent again, and the receipt its second send is answered ends it; the check of a read's answer
 * does not reach it.
 *
 * Scenario: for each of `null`, `5`, `"x"`, `true` and `[]`, a proxy that passes ana's first call
 * on to the server and answers it a 200 of that body in the server's place, then stands aside,
 * passing every call on and its answer back; ana sends bo a task of its own text through it.
 *
 * Expected behavior:
 * - each send ends with its own receipt, and no error;
 * - each act was sent exactly twice, the same bytes both times, which name the receipt's id.
 */
test("an act answered a 200 whose body is no JSON object is sent again, and ends with its receipt", async () => {
  const [, from] = await registered(server(), "ana");
  const [, to] = await registered(server(), "bo");
  const told = await Promise.all(
    SHAPELESS.map(async (body, at) => {
      const proxy = await Proxy.start(server().api, 1);
      proxy.instead = answered("200 OK", "application/json", body);
      try {
        const ana = new Client({
          server: proxy.url,
          token: () => server().token,
          principal: from.slice("agent/".length),
          pause: 10,
        });
        const receipt = await ana.send(from, to, `status ${at}?`).catch(String);
        if (typeof receipt === "string") {
          return [receipt];
        }
        const [first, second] = proxy.bodies;
        return [proxy.bodies.length, first === second, first?.includes(`"id":"${receipt.id}"`)];
      } finally {
        await proxy.close();
      }
    }),
  );

  assert.deepEqual(
    told,
    SHAPELESS.map(() => [2, true, true]),
  );
});
