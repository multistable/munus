// SPDX-License-Identifier: Apache-2.0
/**
 * The bearer token, read from the caller's callable at every attempt: a call answered 401 reads
 * the token again and is sent once more, a second 401 failing `Unauthenticated`. A token past
 * `LONGEST_TOKEN`, or one a header cannot carry, is refused before anything is sent, in words
 * that hold none of it. An act sent again after a lost answer carries the token read for that
 * attempt, and one too long then leaves the act unsure.
 */

import assert from "node:assert/strict";
import { createServer } from "node:net";
import { test } from "node:test";

import { LONGEST_TOKEN } from "../src/attempt.ts";
import { Client } from "../src/client.ts";
import { unauthenticated, unreachable, unsure } from "../src/errors.ts";
import { listening } from "./listener.ts";
import { Proxy } from "./proxy.ts";
import { said } from "./said.ts";
import { registered, served, unattended } from "./served.ts";

const server = served();

/** A token of the development form that the server never issued. */
function unissued(): string {
  return `dev_${"0".repeat(32)}`;
}

/** A caller's issuer that mints `tokens` in turn, the last again once they run out, keeping in `tokens` those not yet minted. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the issuer takes the tokens it mints out of the list, which the test reads after
function issuer(tokens: string[]): () => string {
  return () => (tokens.length > 1 ? (tokens.shift() ?? "") : (tokens[0] ?? ""));
}

/** A port of the loopback that nothing serves: one a listener held and gave back. */
async function closed(): Promise<number> {
  const listener = createServer((socket) => {
    socket.destroy();
  });
  await new Promise<void>((resolve) => {
    listener.listen(0, "127.0.0.1", resolve);
  });
  const address = listener.address();
  await new Promise((resolve) => {
    listener.close(resolve);
  });
  return typeof address === "object" && address !== null ? address.port : 0;
}

/** Ana's principal and seat, and bo's seat, each registered. */
async function seats(): Promise<[string, string, string]> {
  const [ana, from] = await registered(server(), "ana");
  const [, to] = await registered(server(), "bo");
  return [ana.principal ?? "", from, to];
}

/**
 * A token that lapsed between its minting and its arrival is minted again, once.
 *
 * Scenario: ana's issuer mints a token the server never issued, then the server's own; she sends
 * bo a task, then reads her seat, each with a fresh issuer.
 *
 * Expected behavior:
 * - the act lands once: one task waits at bo's seat, and the issuer minted both tokens;
 * - the read answers her seat, and the issuer minted both tokens.
 */
test("a call answered 401 reads the token again and is sent once more", async () => {
  const [ana, from, to] = await seats();
  const sent = [unissued(), server().token];
  const read = [unissued(), server().token];

  await new Client({ server: server().api, token: issuer(sent), principal: ana }).send(
    from,
    to,
    "status?",
  );
  const seen = await new Client({ server: server().api, token: issuer(read), principal: ana }).read(
    from,
    { seat: from },
  );

  assert.equal(await unattended(server(), to), "1");
  assert.deepEqual(sent, [server().token]);
  assert.ok(seen.seat !== undefined);
  assert.deepEqual(read, [server().token]);
});

/**
 * A call answered 401 twice fails `Unauthenticated`, having read the token twice and no more, and
 * holding none of it in what it says.
 *
 * Scenario: ana's issuer mints only tokens the server never issued, each its own; she sends bo a
 * task, then reads her seat.
 *
 * Expected behavior:
 * - each fails `Unauthenticated`, whose words hold no token minted;
 * - the issuer was read twice for each, once for its first attempt and once after the first 401;
 * - no task waits at bo's seat.
 */
test("a second 401 is unauthenticated after two attempts", async () => {
  const [ana, from, to] = await seats();
  const minted: string[] = [];
  const mint = (): string => {
    minted.push(`dev_${crypto.randomUUID().replaceAll("-", "")}`);
    return minted.at(-1) ?? "";
  };
  const client = new Client({ server: server().api, token: mint, principal: ana });

  const toSend = await client.send(from, to, "status?").catch((error: unknown) => error);
  const afterSend = minted.length;
  const toRead = await client.read(from, { seat: from }).catch((error: unknown) => error);

  assert.ok(unauthenticated(toSend) && unauthenticated(toRead));
  assert.deepEqual([afterSend, minted.length], [2, 4]);
  const words = said(toSend) + said(toRead);
  assert.deepEqual(
    minted.filter((token) => words.includes(token)),
    [],
  );
  assert.equal(await unattended(server(), to), "0");
});

/**
 * A token past `LONGEST_TOKEN` bytes is refused before the call is sent, so an act is never left
 * unsure by the 431 a server answers it; a token of that length is sent.
 *
 * Scenario: ana's issuer mints a token of `LONGEST_TOKEN` bytes that the server never issued, then
 * one a byte longer; she sends bo a task with each.
 *
 * Expected behavior:
 * - the first fails `Unauthenticated`: the server read the token, and did not take it;
 * - the second throws `RangeError`, naming the bound and nothing of the token;
 * - no task waits at bo's seat.
 */
test("a token past the longest is refused before anything is sent", async () => {
  const [ana, from, to] = await seats();
  const client = (token: string): Client =>
    new Client({ server: server().api, token: () => token, principal: ana });

  const whole = await client("Q".repeat(LONGEST_TOKEN))
    .send(from, to, "status?")
    .catch((error: unknown) => error);
  const past = await client("Q".repeat(LONGEST_TOKEN + 1))
    .send(from, to, "status?")
    .catch((error: unknown) => error);

  assert.ok(unauthenticated(whole));
  assert.ok(past instanceof RangeError);
  assert.ok(past.message.includes(String(LONGEST_TOKEN)));
  assert.ok(!said(past).includes("QQ"));
  assert.equal(await unattended(server(), to), "0");
});

/**
 * A token with white space round it, as a file that holds one ends in a newline, is sent without
 * it.
 *
 * Scenario: ana's issuer gives the server's own token between a space and a newline; she reads her
 * seat.
 *
 * Expected behavior:
 * - the read answers her seat.
 */
test("a token read from a file is sent without its newline", async () => {
  const [ana, from] = await seats();
  const client = new Client({
    server: server().api,
    token: () => ` ${server().token}\n`,
    principal: ana,
  });

  const seen = await client.read(from, { seat: from });

  assert.ok(seen.seat !== undefined);
});

/**
 * A token that no header can carry is refused before anything is sent, and nothing of it is in
 * what that says.
 *
 * Scenario: ana's issuer gives a text of two halves with, between them, a newline, a carriage
 * return and a newline, a space, a NUL or a character beyond ASCII; she sends bo a task with each.
 *
 * Expected behavior:
 * - each send throws `RangeError`, saying what a token may not hold;
 * - neither half is in what it says, nor in anything behind it;
 * - no task waits at bo's seat.
 */
test("a token a header cannot carry is refused and never printed", async () => {
  const [ana, from, to] = await seats();
  const halves = ["planted-first", "planted-second"];

  const refusals = await Promise.all(
    ["\n", "\r\n", " ", "\u0000", "\u20AC"].map((inside) =>
      new Client({ server: server().api, token: () => halves.join(inside), principal: ana })
        .send(from, to, "status?")
        .catch((error: unknown) => error),
    ),
  );

  for (const error of refusals) {
    assert.ok(error instanceof RangeError);
    assert.match(said(error), /which a header cannot carry/u);
    assert.deepEqual(
      halves.filter((half) => said(error).includes(half)),
      [],
    );
  }
  assert.equal(await unattended(server(), to), "0");
});

/**
 * A token the caller's callable gives by a promise is awaited, at each attempt as any other.
 *
 * Scenario: ana's issuer answers a promise of the server's own token; she reads her seat.
 *
 * Expected behavior:
 * - the read answers her seat.
 */
test("a token given by a promise is awaited", async () => {
  const [ana, from] = await seats();
  const client = new Client({
    server: server().api,
    token: async () => {
      await Promise.resolve();
      return server().token;
    },
    principal: ana,
  });

  const seen = await client.read(from, { seat: from });

  assert.ok(seen.seat !== undefined);
});

/**
 * An issuer that fails once an attempt may have landed leaves the act unsure, its retry held, and
 * its own error behind; one that fails before anything was sent throws its own error as it is.
 *
 * Scenario: a listener that answers every call 503, which may have let an act land; an issuer that
 * mints a token, then fails; a client of the listener sends an act. Then an issuer that fails at
 * once; another client sends an act.
 *
 * Expected behavior:
 * - the first act is `Unsure`, with its retry, saying the token could not be read after an attempt
 *   that may have landed, the issuer's error as its `cause`, and nothing of the token it minted;
 *   the listener took one call;
 * - the second rejects with the issuer's own error, and the listener took no other call.
 */
test("an issuer that fails after an attempt that may have landed leaves the act unsure", async () => {
  const other = await listening({ status: 503, type: "text/plain", body: "busy" });
  const down = new Error("the issuer is down");
  let read = 0;
  const failing = (): string => {
    read += 1;
    if (read > 1) {
      throw down;
    }
    return "planted-minted";
  };
  const act = { act: "attend", as: { seat: "agent/ana" }, declared: ["u1"] };
  try {
    const later = await new Client({ server: other.url, token: failing, pause: 10 })
      .act(act)
      .catch((error: unknown) => error);
    const after = other.calls();
    const first = await new Client({
      server: other.url,
      token: () => {
        throw down;
      },
    })
      .act(act)
      .catch((error: unknown) => error);

    assert.ok(unsure(later), String(later));
    assert.notEqual(later.retry.id, "");
    assert.match(later.why, /^the token could not be read, after an attempt that may have landed/u);
    assert.equal(later.cause, down);
    assert.ok(!said(later).includes("planted-minted"));
    assert.equal(after, 1);
    assert.equal(first, down);
    assert.equal(other.calls(), 1);
  } finally {
    await other.close();
  }
});

/**
 * A call that comes to no connection says nothing of its token: neither the read's `Unreachable`
 * nor the act's `Unsure`, nor anything behind them.
 *
 * Scenario: a port of the loopback that nothing serves; a client of it whose token is a planted
 * text and whose deadline is 200 ms reads a seat, then sends an act.
 *
 * Expected behavior:
 * - the read is `Unreachable`, and the act `Unsure`;
 * - the token is in nothing either says.
 */
test("a call that comes to no connection says nothing of its token", async () => {
  const port = await closed();
  const token = `planted-${crypto.randomUUID()}`;
  const client = new Client({
    server: `http://127.0.0.1:${port}`,
    token: () => token,
    deadline: 200,
    pause: 10,
    longest: 10,
  });

  const read = await client
    .read("agent/ana", { seat: "agent/ana" })
    .catch((error: unknown) => error);
  const act = await client
    .act({ act: "attend", as: { seat: "agent/ana" }, declared: ["u1"] })
    .catch((error: unknown) => error);

  assert.ok(unreachable(read), String(read));
  assert.ok(unsure(act), String(act));
  assert.ok(!said(read).includes(token) && !said(act).includes(token));
});

/**
 * Each attempt reads the token again, so an act sent again carries the token minted for it.
 *
 * Scenario: ana's issuer mints `minted-1`, then `minted-2`; she sends bo a task through a proxy
 * that loses the first answer, and that passes each call on with the server's own token.
 *
 * Expected behavior:
 * - the proxy took the first attempt with `minted-1` and the second with `minted-2`;
 * - the act lands once: one task waits at bo's seat.
 */
test("an act sent again after a lost answer carries the token read for that attempt", async () => {
  const [, from] = await registered(server(), "ana");
  const [, to] = await registered(server(), "bo");
  const proxy = await Proxy.start(server().api, 1, server().token);
  try {
    const ana = new Client({
      server: proxy.url,
      token: issuer(["minted-1", "minted-2"]),
      principal: from.slice("agent/".length),
      pause: 10,
    });

    await ana.send(from, to, "status?");

    assert.deepEqual(proxy.tokens, ["minted-1", "minted-2"]);
    assert.equal(await unattended(server(), to), "1");
  } finally {
    await proxy.close();
  }
});

/**
 * Once an attempt may have landed, a token past `LONGEST_TOKEN` bytes leaves the act unsure, with
 * its retry, and never refused as though nothing was sent.
 *
 * Scenario: ana's issuer mints `minted-1`, then a token a byte past `LONGEST_TOKEN`; she sends bo a
 * task through a proxy that loses the first answer, and that passes each call on with the
 * server's own token.
 *
 * Expected behavior:
 * - the send fails `Unsure` with the act's retry, naming the bound and nothing of the token;
 * - the proxy passed one call alone;
 * - the act landed once: one task waits at bo's seat.
 */
test("a token past the longest after a lost answer leaves the act unsure", async () => {
  const [, from] = await registered(server(), "ana");
  const [, to] = await registered(server(), "bo");
  const proxy = await Proxy.start(server().api, 1, server().token);
  try {
    const ana = new Client({
      server: proxy.url,
      token: issuer(["minted-1", "Q".repeat(LONGEST_TOKEN + 1)]),
      principal: from.slice("agent/".length),
      pause: 10,
    });

    const error = await ana.send(from, to, "status?").catch((thrown: unknown) => thrown);

    assert.ok(unsure(error) && error.retry.id !== "", String(error));
    assert.ok(said(error).includes(String(LONGEST_TOKEN)) && !said(error).includes("QQ"));
    assert.equal(proxy.bodies.length, 1);
    assert.equal(await unattended(server(), to), "1");
  } finally {
    await proxy.close();
  }
});
