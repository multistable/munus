// SPDX-License-Identifier: Apache-2.0
/**
 * A call that comes to no answer: a port nothing serves is tried again until the deadline, having
 * sent nothing; an address that takes the call and never answers is waited on for the timeout and
 * what the call holds, then tried again; and what Node says of a failed `fetch` is sorted into
 * nothing sent, nowhere to send it, or perhaps sent. A host that cannot be reached is said at
 * once; on this machine no host is such, so that is shown on what Node says of one.
 */

import assert from "node:assert/strict";
import { createServer } from "node:net";
import type { Server, Socket } from "node:net";
import { test } from "node:test";

import { Missed, missed } from "../src/missed.ts";
import { Client } from "../src/client.ts";
import { unreachable, unsure } from "../src/errors.ts";
import { listening as answering } from "./listener.ts";

/** A client of `server` that pauses at most 10 ms between attempts, with the timing given. */
function client(server: string, timing: Readonly<{ timeout?: number; deadline: number }>): Client {
  return new Client({
    server,
    token: () => "dev_0123",
    principal: "ana",
    pause: 10,
    longest: 10,
    ...timing,
  });
}

/** A listener on the loopback, its port, and the connections it took. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- a listener of Node's, which hands each connection on as its own
async function listening(onConnection: (socket: Socket) => void): Promise<[Server, number]> {
  const server = createServer(onConnection);
  await new Promise<void>((resolve) => {
    server.listen(0, "127.0.0.1", resolve);
  });
  const address = server.address();
  return [server, typeof address === "object" && address !== null ? address.port : 0];
}

/** A port of the loopback that nothing serves: one a listener held and gave back. */
async function closed(): Promise<number> {
  const [server, port] = await listening((socket) => {
    socket.destroy();
  });
  await new Promise((resolve) => {
    server.close(resolve);
  });
  return port;
}

/** A failed `fetch` as Node gives it, its cause naming `code`. */
function failed(...codes: readonly string[]): TypeError {
  const each = codes.map((code) => Object.assign(new Error(code), { code }));
  const cause = each.length === 1 ? each[0] : new AggregateError(each);
  return new TypeError("fetch failed", { cause });
}

/**
 * A port nothing serves is tried again until the deadline: a read then fails `Unreachable`,
 * saying no connection was made, and an act `Unsure`, its retry handed back.
 *
 * Scenario: a port of the loopback that nothing serves, written as `127.0.0.1` and as
 * `localhost`, whose name gives two addresses; a client of each whose deadline is 300 ms reads a
 * seat; a client of the first sends an act.
 *
 * Expected behavior:
 * - each read fails `Unreachable`, saying `no connection` and `ECONNREFUSED`, once a next pause
 *   would pass its deadline: after 250 ms at least;
 * - the act fails `Unsure`, holding its retry.
 */
test("a port nothing serves is tried again until the deadline", async () => {
  const port = await closed();
  const servers = [`http://127.0.0.1:${port}`, `http://localhost:${port}`];

  const reads = await Promise.all(
    servers.map(async (server) => {
      const began = performance.now();
      const error = await client(server, { deadline: 300 })
        .read("agent/ana", { seat: "agent/ana" })
        .catch((thrown: unknown) => thrown);
      return [error, performance.now() - began] as const;
    }),
  );
  const act = await client(servers[0] ?? "", { deadline: 300 })
    .act({ act: "attend", as: { seat: "agent/ana" }, declared: [] })
    .catch((thrown: unknown) => thrown);

  for (const [error, took] of reads) {
    assert.ok(unreachable(error), String(error));
    assert.match(error.why, /^no connection: ECONNREFUSED/u);
    assert.ok(took >= 250, `${took} ms`);
  }
  assert.ok(unsure(act), String(act));
  assert.notEqual(act.retry.id, "");
});

/**
 * An address that takes the call and never answers is waited on for the client's timeout and the
 * time the call holds, then tried again until the deadline: `fetch` does not say when it has
 * connected, so the timeout bounds the whole attempt.
 *
 * Scenario: a listener on the loopback that takes each connection and never answers; a client
 * whose timeout is 200 ms and deadline 500 ms reads a seat, then sends an act.
 *
 * Expected behavior:
 * - the read fails `Unreachable`, saying no whole answer came within 0.2 s, and the act `Unsure`;
 * - each within 3 s, the listener having taken two connections of each at least.
 */
test("an address that never answers is waited on for the timeout, then tried again", async () => {
  const taken: Socket[] = [];
  const [server, port] = await listening((socket) => {
    taken.push(socket);
  });
  const made = client(`http://127.0.0.1:${port}`, { timeout: 200, deadline: 500 });
  try {
    const began = performance.now();
    const read = await made
      .read("agent/ana", { seat: "agent/ana" })
      .catch((thrown: unknown) => thrown);
    const reads = taken.length;
    const act = await made
      .act({ act: "attend", as: { seat: "agent/ana" }, declared: [] })
      .catch((thrown: unknown) => thrown);

    assert.ok(unreachable(read), String(read));
    assert.equal(read.why, "no whole answer within 0.2 s");
    assert.ok(unsure(act), String(act));
    assert.ok(performance.now() - began < 3000);
    assert.ok(reads >= 2 && taken.length - reads >= 2, `${reads}, ${taken.length}`);
  } finally {
    for (const socket of taken) {
      socket.destroy();
    }
    server.close();
  }
});

/**
 * What Node says of a failed `fetch` is sorted three ways: nothing was sent, and the call is made
 * again; the host cannot be reached, and the call is said at once; or the call may have been sent.
 *
 * Scenario: a `fetch` failed as Node fails it: refused; a name server's "try again"; a connect
 * that timed out; refused at both of `localhost`'s addresses; a name with no address; no route to
 * the host or its network; one of `localhost`'s addresses with no address and the other refused;
 * the other side closed after the call; a body cut short, with no cause; and the attempt's own
 * timeout of 200 ms.
 *
 * Expected behavior:
 * - the first four sent nothing, and are not nowhere;
 * - the next three are nowhere, sending nothing;
 * - the mixed one sent nothing, and is not nowhere: one address may yet take it;
 * - the last three may have been sent, the timeout saying 0.2 s.
 */
test("what Node says of a failed fetch is sorted into unsent, nowhere, or perhaps sent", () => {
  const errors: readonly unknown[] = [
    failed("ECONNREFUSED"),
    failed("EAI_AGAIN"),
    failed("UND_ERR_CONNECT_TIMEOUT"),
    failed("ECONNREFUSED", "ECONNREFUSED"),
    failed("ENOTFOUND"),
    failed("EHOSTUNREACH"),
    failed("ENETUNREACH"),
    failed("ENOTFOUND", "ECONNREFUSED"),
    failed("UND_ERR_SOCKET"),
    new TypeError("terminated"),
    new DOMException("The operation was aborted due to timeout", "TimeoutError"),
  ];

  const sorted = errors.map((error) => missed(error, 200));

  assert.ok(sorted.every((one) => one instanceof Missed));
  assert.deepEqual(
    sorted.map((one) => [one.reached, one.nowhere]),
    [
      [false, false],
      [false, false],
      [false, false],
      [false, false],
      [false, true],
      [false, true],
      [false, true],
      [false, false],
      [true, false],
      [true, false],
      [true, false],
    ],
  );
  assert.equal(sorted.at(-1)?.message, "no whole answer within 0.2 s");
});

/**
 * A certificate's fault, by a code Node lists or the host its certificate does not name, is
 * untrusted: nothing was sent, and it is not made again. A code Node lists that is this process's
 * own, its memory run out, is no fault of the certificate: it may have been sent, and is made again.
 *
 * Scenario: a `fetch` failed as Node fails it: the certificate expired; it names another host;
 * its chain ended at an authority not trusted; and this process out of memory as it checked it.
 *
 * Expected behavior:
 * - the first three are untrusted, sending nothing, and not nowhere, each naming its code;
 * - the last is not untrusted, and may have been sent.
 */
test("a certificate's fault is untrusted, and the process's own memory is not", () => {
  const errors: readonly unknown[] = [
    failed("CERT_HAS_EXPIRED"),
    failed("ERR_TLS_CERT_ALTNAME_INVALID"),
    failed("UNABLE_TO_VERIFY_LEAF_SIGNATURE"),
    failed("OUT_OF_MEM"),
  ];

  const sorted = errors.map((error) => missed(error, 200));

  assert.deepEqual(
    sorted.map((one) => [one.untrusted, one.reached, one.nowhere]),
    [
      [true, false, false],
      [true, false, false],
      [true, false, false],
      [false, true, false],
    ],
  );
  assert.match(sorted[1]?.message ?? "", /ERR_TLS_CERT_ALTNAME_INVALID$/u);
});

/** An issuer that gives its token after 200 ms. */
async function slow(): Promise<string> {
  await new Promise((resolve) => {
    setTimeout(resolve, 200);
  });
  return "minted";
}

/**
 * A caller's abort that comes before anything is sent throws the caller's own reason: no attempt
 * may have landed, so the act is not unsure.
 *
 * Scenario: a listener; an issuer that gives its token after 200 ms; a client of the listener sends
 * an act, which the caller aborts at 50 ms.
 *
 * Expected behavior:
 * - the act rejects with the caller's reason itself;
 * - the listener took no call.
 */
test("an abort before anything is sent throws the caller's reason", async () => {
  const other = await answering({ status: 503, type: "text/plain", body: "busy" });
  const reason = new Error("the caller gave up");
  try {
    const caller = new AbortController();
    const sending = new Client({ server: other.url, token: slow })
      .act(
        { act: "attend", as: { seat: "agent/ana" }, declared: ["u1"] },
        { signal: caller.signal },
      )
      .catch((error: unknown) => error);
    setTimeout(() => {
      caller.abort(reason);
    }, 50);

    assert.equal(await sending, reason);
    assert.equal(other.calls(), 0);
  } finally {
    await other.close();
  }
});
