// SPDX-License-Identifier: Apache-2.0
/**
 * An act sent again with `again`, as an `Unsure`'s `fix` says: the retry's bytes, under its id, to
 * its own server, space and principal alone, answered with the act's receipt however often it is
 * sent.
 *
 * A retry sent again is an act that may have landed: an earlier call of it, by this client or
 * another, may have been recorded. So an answer that says nothing of its id leaves it unsure,
 * never refused as not recorded: a second 401, as of a token that has lapsed; another service's
 * refusal of 429 or 409, as a proxy's; the wire's refusal of 409 for a reason the client does not
 * know; and a token too long to send. The plane's own refusal, 409, is its decision on the act's
 * id, which it reads first: it is thrown as itself, whether the act is sent again or an attempt of
 * it was lost. A take that `again` settles keeps the hold it began. An abort while an act is out
 * leaves it unsure, and the wire's problem under another type is no problem at all.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { LONGEST_TOKEN } from "../src/attempt.ts";
import { Client } from "../src/client.ts";
import type { ClientOptions } from "../src/client.ts";
import { digestOf } from "../src/digest.ts";
import { refused, unsure } from "../src/errors.ts";
import { Retry } from "../src/retry.ts";
import { Proxy, answered } from "./proxy.ts";
import { said } from "./said.ts";
import { registered, served, unattended } from "./served.ts";

const server = served();

/** The principal whose seat is `seat`, `agent/<principal>`. */
function principalOf(seat: string): string {
  return seat.slice("agent/".length);
}

/** A client of the principal of `seat` at `url`, a proxy's, with the server's token and `options`. */
function through(url: string, seat: string, options: Partial<ClientOptions> = {}): Client {
  return new Client({
    server: url,
    token: () => server().token,
    principal: principalOf(seat),
    ...options,
  });
}

/**
 * The retry of the send from `from` to `to` through `proxy`, which loses every answer until the
 * client's deadline though the server took the act; the proxy then passes answers again.
 */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the proxy is set to pass answers again
async function lost(proxy: Proxy, from: string, to: string): Promise<Retry> {
  const client = through(proxy.url, from, { deadline: 500, pause: 10, longest: 100 });
  const error = await client.send(from, to, "status?").catch((thrown: unknown) => thrown);
  proxy.lose = 0;
  if (!unsure(error)) {
    throw new assert.AssertionError({ message: `the send was not unsure: ${String(error)}` });
  }
  return error.retry;
}

/** A whole answer of `line`, typed a problem, with `problem` as its body. */
function problemOf(line: string, problem: Readonly<Record<string, unknown>>): string {
  return answered(line, "application/problem+json", JSON.stringify(problem));
}

/** The wire's refusal of 409, each of its fields given, of `reason`, typed `type`. */
function refusal(reason: string, type = "application/problem+json"): string {
  const problem = {
    type: `https://w3id.org/munus/reasons/${reason}`,
    status: 409,
    title: "A refusal.",
    code: "refused",
    reason,
    details: {},
    fix: "Read the server's reasons.",
  };
  return answered("409 Conflict", type, JSON.stringify(problem));
}

/** Two seats of their own, ana's and bo's, each registered. */
async function seats(): Promise<[string, string]> {
  const [, from] = await registered(server(), "ana");
  const [, to] = await registered(server(), "bo");
  return [from, to];
}

/**
 * An act that landed is settled by `again` with its receipt, and its seat holds it once.
 *
 * Scenario: ana sends bo a task under an id she gives; she sends it again with `again`, from a
 * retry of the same bytes, as an `Unsure` would hold it, twice; then from one made by hand whose
 * `server` spells her client's otherwise, its scheme in upper case and a closing `/`.
 *
 * Expected behavior:
 * - each `again` answers the first receipt, the one spelled otherwise too;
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

  const spelled = new Retry({
    server: `${ana.server.replace(/^http:/u, "HTTP:")}/`,
    space: retry.space,
    principal: retry.principal,
    id: retry.id,
    digest: retry.digest,
    body: retry.body,
  });

  const settled = [await ana.again(retry), await ana.again(retry), await ana.again(spelled)];

  assert.deepEqual(settled, [first, first, first]);
  assert.equal(await unattended(server(), to), "1");
});

/**
 * A retry is sent again only by a client of its own server, space and principal: any other is
 * refused before anything is sent.
 *
 * Scenario: a retry of ana's, kept for the suite's server, space `dev`; `again` by bo's client of
 * the same server, by ana's client of another space, and by ana's client of the same address
 * named `localhost`, which a call would reach and which would answer the act's receipt.
 *
 * Expected behavior:
 * - each throws `RangeError`, saying a retry is sent again only to its own server, space and
 *   principal; so the client of `localhost` sent nothing, since a call would have been answered.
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
  const named = new Client({
    server: server().api.replace("127.0.0.1", "localhost"),
    token: () => server().token,
    ...(ana.principal === undefined ? {} : { principal: ana.principal }),
  });
  const others = [server().client("bo"), server().client(ana.principal, { space: "other" }), named];

  const refusals = await Promise.all(
    others.map((other) => other.again(retry).catch((error: unknown) => error)),
  );

  assert.equal(refusals.length, 3);
  assert.ok(server().api.includes("127.0.0.1"), server().api);
  for (const error of refusals) {
    assert.ok(error instanceof RangeError, String(error));
    assert.match(error.message, /only to its own server, space and principal/u);
  }
});

/**
 * A retry whose token the server does not take, read twice, is unsure, not unauthenticated.
 *
 * Scenario: ana's send to bo lands, every answer lost, and hands back its retry; she sends it
 * again with an issuer that mints only tokens the server never issued.
 *
 * Expected behavior:
 * - `again` fails `Unsure` with the same retry, after two attempts;
 * - one task waits at bo's seat.
 */
test("a retry answered 401 twice is unsure", async () => {
  const [from, to] = await seats();
  const proxy = await Proxy.start(server().api, 1000);
  try {
    const retry = await lost(proxy, from, to);
    const passed = proxy.bodies.length;
    const stranger = new Client({
      server: proxy.url,
      token: () => `dev_${"0".repeat(32)}`,
      principal: principalOf(from),
    });

    const error = await stranger.again(retry).catch((thrown: unknown) => thrown);

    assert.ok(unsure(error) && error.retry === retry, String(error));
    assert.equal(proxy.bodies.length, passed + 2);
    assert.equal(await unattended(server(), to), "1");
  } finally {
    await proxy.close();
  }
});

/**
 * A retry answered 429 by another service, a refusal that says nothing of its id, is unsure, never
 * refused and never decided as nothing landed.
 *
 * Scenario: ana's send to bo lands, every answer lost, and hands back its retry; she sends it
 * again through the same proxy, which now passes no call on and answers every call 429, typed a
 * problem of its status, `rate`, of the code `refused`, as a limit in front of the server gives:
 * another service's problem, not the wire's.
 *
 * Expected behavior:
 * - `again` fails `Unsure` with the same retry, saying it may have landed;
 * - one task waits at bo's seat.
 */
test("a retry refused 429 is unsure", async () => {
  const [from, to] = await seats();
  const proxy = await Proxy.start(server().api, 1000);
  try {
    const retry = await lost(proxy, from, to);
    proxy.held = 1000;
    proxy.instead = problemOf("429 Too Many Requests", {
      status: 429,
      code: "refused",
      reason: "rate",
    });

    const error = await through(proxy.url, from)
      .again(retry)
      .catch((thrown: unknown) => thrown);

    assert.ok(unsure(error) && error.retry === retry, String(error));
    assert.match(error.why, /may have landed/u);
    assert.equal(await unattended(server(), to), "1");
  } finally {
    await proxy.close();
  }
});

/**
 * A retry answered 409 with a problem that is not the wire's refusal, which something in front of
 * the server gave having read no id, is unsure, not refused.
 *
 * Scenario: ana's send to bo lands, every answer lost, and hands back its retry; she sends it
 * again through the same proxy, which now passes no call on and answers every call 409 with RFC
 * 9457's bare problem, `about:blank`, `Conflict`: another service's problem, not the wire's.
 *
 * Expected behavior:
 * - `again` fails `Unsure` with the same retry;
 * - one task waits at bo's seat.
 */
test("a retry refused 409 by a proxy is unsure", async () => {
  const [from, to] = await seats();
  const proxy = await Proxy.start(server().api, 1000);
  try {
    const retry = await lost(proxy, from, to);
    proxy.held = 1000;
    proxy.instead = problemOf("409 Conflict", {
      type: "about:blank",
      title: "Conflict",
      status: 409,
    });

    const error = await through(proxy.url, from)
      .again(retry)
      .catch((thrown: unknown) => thrown);

    assert.ok(unsure(error) && error.retry === retry, String(error));
    assert.equal(await unattended(server(), to), "1");
  } finally {
    await proxy.close();
  }
});

/**
 * A retry answered 409 with the wire's refusal for a reason this client's registry does not know
 * is unsure, not refused: the client cannot tell it from a body something in front of the server
 * wrote.
 *
 * Scenario: ana's send to bo lands, every answer lost, and hands back its retry; she sends it
 * again through the same proxy, which now passes no call on and answers every call 409 with a
 * problem that gives each of the wire's fields, of the reason `unheard`, which the registry does
 * not name.
 *
 * Expected behavior:
 * - `again` fails `Unsure` with the same retry;
 * - one task waits at bo's seat.
 */
test("a retry refused 409 for a reason the client does not know is unsure", async () => {
  const [from, to] = await seats();
  const proxy = await Proxy.start(server().api, 1000);
  try {
    const retry = await lost(proxy, from, to);
    proxy.held = 1000;
    proxy.instead = refusal("unheard");

    const error = await through(proxy.url, from)
      .again(retry)
      .catch((thrown: unknown) => thrown);

    assert.ok(unsure(error) && error.retry === retry, String(error));
    assert.ok(!refused(error));
    assert.equal(await unattended(server(), to), "1");
  } finally {
    await proxy.close();
  }
});

/**
 * A retry whose token is past `LONGEST_TOKEN` bytes is unsure, not refused as unsent: nothing of
 * this call is sent, but an earlier one may have landed.
 *
 * Scenario: ana's send to bo lands, every answer lost, and hands back its retry; she sends it
 * again with an issuer that mints a token a byte past `LONGEST_TOKEN`.
 *
 * Expected behavior:
 * - `again` fails `Unsure` with the same retry, naming the bound and nothing of the token;
 * - the proxy passed no call of it;
 * - one task waits at bo's seat.
 */
test("a retry whose token is too long to send is unsure", async () => {
  const [from, to] = await seats();
  const proxy = await Proxy.start(server().api, 1000);
  try {
    const retry = await lost(proxy, from, to);
    const passed = proxy.bodies.length;
    const long = new Client({
      server: proxy.url,
      token: () => "Q".repeat(LONGEST_TOKEN + 1),
      principal: principalOf(from),
    });

    const error = await long.again(retry).catch((thrown: unknown) => thrown);

    assert.ok(unsure(error) && error.retry === retry, String(error));
    assert.ok(error.why.includes(String(LONGEST_TOKEN)) && !said(error).includes("QQ"));
    assert.equal(proxy.bodies.length, passed);
    assert.equal(await unattended(server(), to), "1");
  } finally {
    await proxy.close();
  }
});

/**
 * Bo's client through `proxy`, short of deadline, registered at his seat `seat`, and then replaced
 * there by a start anew of another client of his.
 */
async function replaced(url: string, seat: string): Promise<Client> {
  const client = through(url, seat, { deadline: 1000, pause: 10, longest: 100 });
  await client.register(seat);
  await server().client(principalOf(seat)).register(seat);
  return client;
}

/**
 * A retry the plane refuses `superseded` is that refusal, its decision on the act's id, though an
 * earlier call of it may have landed.
 *
 * Scenario: bo's client registers at his seat through a proxy, and another client of his starts
 * anew there; the proxy then passes no call on and answers none, and bo sends ana a task, which
 * hands back its retry; with the proxy passing calls again, he sends the retry again.
 *
 * Expected behavior:
 * - the send fails `Unsure`, and `again` is refused `superseded`;
 * - nothing waits at ana's seat.
 */
test("a retry refused superseded is refused superseded", async () => {
  const [to, at] = await seats();
  const proxy = await Proxy.start(server().api, 0);
  try {
    const bo = await replaced(proxy.url, at);
    proxy.held = 1000;
    const error = await bo.send(at, to, "status?").catch((thrown: unknown) => thrown);
    proxy.held = 0;
    assert.ok(unsure(error), String(error));

    const again = await bo.again(error.retry).catch((thrown: unknown) => thrown);

    assert.ok(refused(again, "superseded"), String(again));
    assert.equal(await unattended(server(), to), "0");
  } finally {
    await proxy.close();
  }
});

/**
 * An act whose first attempt was lost, which may have landed, and whose next the plane refuses, is
 * that refusal, not `Unsure`.
 *
 * Scenario: bo's client registers at his seat through a proxy, and another client of his starts
 * anew there; the proxy passes the next call on to nothing and answers none, and bo sends ana a
 * task, its second attempt passed on.
 *
 * Expected behavior:
 * - the send is refused `superseded`, after two attempts of the same bytes;
 * - nothing waits at ana's seat.
 */
test("an act whose first attempt was lost is the plane's refusal", async () => {
  const [to, at] = await seats();
  const proxy = await Proxy.start(server().api, 0);
  try {
    const bo = await replaced(proxy.url, at);
    const passed = proxy.bodies.length;
    proxy.held = 1;

    const error = await bo.send(at, to, "status?").catch((thrown: unknown) => thrown);

    const [first, second] = proxy.bodies.slice(passed);
    assert.ok(refused(error, "superseded"), String(error));
    assert.equal(proxy.bodies.length, passed + 2);
    assert.equal(first, second);
    assert.equal(await unattended(server(), to), "0");
  } finally {
    await proxy.close();
  }
});

/**
 * A take of a seat whose answer was lost, which `again` settles, keeps the hold it began: the
 * client's later acts as the seat are made under it, so that a newer start fences them.
 *
 * Scenario: bo's client registers at his seat through a proxy that loses every answer until the
 * client's deadline, though the server took the take, which hands back its retry; with the proxy
 * passing answers again, he sends the retry again. Another client of his then starts anew at his
 * seat, and bo's first client sends ana a task.
 *
 * Expected behavior:
 * - `again` answers the take's receipt, which opened its hold;
 * - the send is refused `superseded`;
 * - nothing waits at ana's seat.
 */
test("a take settled by again keeps the hold it began", async () => {
  const [to] = await seats();
  const bo = `agent/${crypto.randomUUID().slice(0, 8)}-bo`;
  const proxy = await Proxy.start(server().api, 1000);
  try {
    const client = through(proxy.url, bo, { deadline: 500, pause: 10, longest: 100 });
    const error = await client.register(bo).catch((thrown: unknown) => thrown);
    proxy.lose = 0;
    assert.ok(unsure(error), String(error));
    const receipt = await client.again(error.retry);
    await server().client(principalOf(bo)).register(bo);

    const sent = await client.send(bo, to, "status?").catch((thrown: unknown) => thrown);

    assert.equal(receipt.id, error.retry.id);
    assert.equal(receipt.opened?.length, 1);
    assert.ok(refused(sent, "superseded"), String(sent));
    assert.equal(await unattended(server(), to), "0");
  } finally {
    await proxy.close();
  }
});

/**
 * An abort while an act is out, which may have reached the server, leaves the act unsure, carrying
 * its retry and the caller's reason as its cause.
 *
 * Scenario: ana sends bo a task through a proxy that holds the call and answers nothing; once the
 * proxy has heard it, ana aborts with a reason of her own.
 *
 * Expected behavior:
 * - the send fails `Unsure`, its retry the act's bytes as the proxy heard them, and its `cause`
 *   the caller's reason.
 */
test("an abort while an act is out leaves it unsure, the caller's reason its cause", async () => {
  const [from, to] = await seats();
  const proxy = await Proxy.start(server().api, 0);
  proxy.stalled = 1;
  try {
    const aborting = new AbortController();
    const reason = new Error("the caller stopped");
    const sending = through(proxy.url, from)
      .send(from, to, "status?", { signal: aborting.signal })
      .catch((thrown: unknown) => thrown);
    await proxy.heard(1);
    aborting.abort(reason);

    const error = await sending;

    assert.ok(unsure(error), String(error));
    assert.equal(error.retry.body, proxy.bodies[0]);
    assert.equal(error.cause, reason);
  } finally {
    await proxy.close();
  }
});

/**
 * The wire's refusal written under another type than a problem's is no problem at all, but an
 * answer that is not a receipt: the act is tried again until its deadline and left unsure, never
 * refused. (Another service's problem, typed a problem, is `refusals`'s.)
 *
 * Scenario: ana sends bo a task through a proxy that passes no call on and answers every call 409
 * with the wire's refusal `superseded`, each of its fields given, typed `application/json`; the
 * client's deadline is 300 ms.
 *
 * Expected behavior:
 * - the send fails `Unsure`, with its retry, and is no refusal;
 * - the proxy heard more than one call;
 * - nothing waits at bo's seat.
 */
test("a problem under another type is no refusal", async () => {
  const [from, to] = await seats();
  const proxy = await Proxy.start(server().api, 0);
  proxy.held = 1000;
  proxy.instead = refusal("superseded", "application/json");
  try {
    const client = through(proxy.url, from, { deadline: 300, pause: 10, longest: 50 });

    const error = await client.send(from, to, "status?").catch((thrown: unknown) => thrown);

    assert.ok(unsure(error), String(error));
    assert.ok(!refused(error));
    assert.ok(proxy.bodies.length > 1);
    assert.equal(await unattended(server(), to), "0");
  } finally {
    await proxy.close();
  }
});
