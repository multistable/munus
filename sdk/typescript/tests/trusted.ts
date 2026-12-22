// SPDX-License-Identifier: Apache-2.0
/**
 * Calls over `https` in a process that trusts the test's authority: `tests/https.test.ts` runs this
 * file with `node --test` in a child whose `NODE_EXTRA_CA_CERTS` names the authority's certificate
 * and whose `MUNUS_TEST_AUTHORITY` names the folder that holds it and its key; the suite's pattern
 * does not run it alone. A front the authority certifies is called as over `http`; one whose
 * certificate is for another name, or out of its dates, is `Untrusted` at once, sent nothing and
 * never sent again, unless an attempt before it may have landed; and a pull so refused owes nothing
 * to its turn's duty.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { Client } from "../src/client.ts";
import { untrusted, unsure } from "../src/errors.ts";
import { Proxy } from "./proxy.ts";
import { served } from "./served.ts";
import { Front, leafOf, read } from "./tls.ts";
import type { Authority, Issued } from "./tls.ts";
import { calls, principalOf, sent } from "./turns.ts";

const server = served();

/** The authority the child's process trusts, as `tests/https.test.ts` kept it. */
function trusted(): Promise<Authority> {
  const folder = process.env["MUNUS_TEST_AUTHORITY"];
  if (folder === undefined) {
    throw new Error("run by `tests/https.test.ts`, which names the authority's folder");
  }
  return read(folder);
}

/** A client of `url` as ana, its deadline short. */
function anaAt(url: string): Client {
  return new Client({
    server: url,
    token: () => server().token,
    principal: "ana",
    deadline: 300,
    pause: 10,
    longest: 50,
  });
}

/**
 * A server whose certificate the process trusts is called as over `http`, by name or at its
 * address, a read and an act.
 *
 * Scenario: a front before the suite's server, its certificate issued by the trusted authority for
 * `localhost` and `127.0.0.1`; ana registers at her seat through it at `https://localhost:<port>`,
 * then reads her seat there and at `https://127.0.0.1:<port>`.
 *
 * Expected behavior:
 * - the registration answers its receipt, and the seat reads held;
 * - each read answers as the server's own client reads it.
 */
test("a server whose certificate is trusted is called as over http", async () => {
  const front = await Front.start(server().api, leafOf(await trusted()));
  const port = new URL(front.url).port;
  try {
    const [byName, byAddress] = [anaAt(front.url), anaAt(`https://127.0.0.1:${port}`)];
    const receipt = await byName.register("agent/ana");
    const seen = await Promise.all(
      [byName, byAddress].map((ana) => ana.read("agent/ana", { seat: "agent/ana" })),
    );
    const own = await server().client("ana").read("agent/ana", { seat: "agent/ana" });

    assert.equal(typeof receipt.id, "string");
    assert.ok(own.seat !== undefined);
    assert.deepEqual(seen, [own, own]);
  } finally {
    await front.close();
  }
});

/**
 * A certificate the trusted authority issued for another name, or out of its dates, is
 * `Untrusted` at once, for a read and an act, each sent once.
 *
 * Scenario: two fronts before the suite's server: one whose certificate is for `other.example`,
 * one whose certificate held until yesterday; ana reads her seat through each, then registers.
 *
 * Expected behavior:
 * - each call is `Untrusted`, never `Unsure`, its `why` naming `ERR_TLS_CERT_ALTNAME_INVALID` for
 *   the first front and `CERT_HAS_EXPIRED` for the second;
 * - each front took two connections, one a call.
 */
test("a certificate for another name or out of its dates is Untrusted at once", async () => {
  const issuer = await trusted();
  const day = 86_400_000;
  const faults: [Issued, RegExp][] = [
    [leafOf(issuer, { names: ["other.example"] }), /ERR_TLS_CERT_ALTNAME_INVALID/u],
    [
      leafOf(issuer, { from: new Date(Date.now() - 3 * day), until: new Date(Date.now() - day) }),
      /CERT_HAS_EXPIRED/u,
    ],
  ];
  for (const [serving, code] of faults) {
    // oxlint-disable-next-line no-await-in-loop -- one front after the other
    const front = await Front.start(server().api, serving);
    const ana = anaAt(`https://127.0.0.1:${new URL(front.url).port}`);
    try {
      // oxlint-disable-next-line no-await-in-loop -- the read, then the act
      const thrown = await Promise.all([
        ana.read("agent/ana", { seat: "agent/ana" }).then(
          () => null,
          (error: unknown) => error,
        ),
        ana.register("agent/ana").then(
          () => null,
          (error: unknown) => error,
        ),
      ]);
      for (const error of thrown) {
        assert.ok(untrusted(error), String(error));
        assert.ok(!unsure(error));
        assert.match(error.why, code);
      }
      assert.equal(front.connections, 2);
    } finally {
      // oxlint-disable-next-line no-await-in-loop -- each front is closed before the next
      await front.close();
    }
  }
});

/**
 * A pull whose server's certificate is not trusted sent nothing, so fetched nothing, and owes
 * nothing to its turn's duty.
 *
 * Scenario: ana sends bo two tasks and he takes them; a front before a proxy before the suite's
 * server serves a certificate for another name; bo's turn pulls the first task through it; the
 * front then serves the authority's certificate for this machine, and the turn ends.
 *
 * Expected behavior:
 * - the pull is `Untrusted`;
 * - the end makes the attend alone, through the proxy, and the turn has ended.
 */
test("a pull refused for its certificate owes nothing to the duty", async () => {
  const issuer = await trusted();
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const proxy = await Proxy.start(server().api, 0);
  const front = await Front.start(proxy.url, leafOf(issuer, { names: ["other.example"] }));
  try {
    const bo = new Client({
      server: `https://127.0.0.1:${new URL(front.url).port}`,
      token: () => server().token,
      principal: principalOf(at),
      deadline: 300,
      pause: 10,
      longest: 50,
    });
    const turn = bo.turn(at);
    const pulled = await turn.pull([task]).then(
      () => null,
      (error: unknown) => error,
    );
    front.serve(leafOf(issuer));
    await turn.end();

    assert.ok(untrusted(pulled), String(pulled));
    assert.deepEqual(calls(proxy.bodies), [["attend", [turn.name]]]);
    assert.equal(turn.ended, true);
  } finally {
    await front.close();
    await proxy.close();
  }
});

/**
 * An act whose certificate is refused after an attempt that may have landed is unsure, not
 * untrusted: the refusal says nothing of the attempt before it. So is `again` of its retry, which
 * starts from an attempt that may have landed.
 *
 * Scenario: a front whose certificate the authority issued for this machine, before a proxy that
 * holds the server's answers, before the suite's server; ana, her timeout 100 ms, registers at her
 * seat through it; once the server has answered the call, the front serves a certificate for
 * another name; then ana sends the act's retry again through the same front.
 *
 * Expected behavior:
 * - the act is `Unsure`, its retry the act's, its `why` naming `ERR_TLS_CERT_ALTNAME_INVALID` and
 *   an attempt that may have landed;
 * - `again` of that retry is `Unsure` too, holding the same retry.
 */
test("a certificate refused after an attempt that may have landed leaves the act unsure", async () => {
  const issuer = await trusted();
  const proxy = await Proxy.start(server().api, 0);
  const { promise: gate, resolve: open } = Promise.withResolvers<void>();
  proxy.gate = gate;
  const front = await Front.start(proxy.url, leafOf(issuer));
  try {
    const ana = new Client({
      server: `https://127.0.0.1:${new URL(front.url).port}`,
      token: () => server().token,
      principal: "ana",
      timeout: 100,
      deadline: 2000,
      pause: 10,
      longest: 50,
    });
    const acting = ana.register("agent/ana").then(
      () => null,
      (error: unknown) => error,
    );
    await proxy.answered(1);
    front.serve(leafOf(issuer, { names: ["other.example"] }));
    const act = await acting;
    assert.ok(unsure(act), String(act));
    const again = await ana.again(act.retry).then(
      () => null,
      (error: unknown) => error,
    );

    assert.match(act.why, /ERR_TLS_CERT_ALTNAME_INVALID/u);
    assert.match(act.why, /after an attempt that may have landed/u);
    assert.ok(unsure(again), String(again));
    assert.equal(again.retry.id, act.retry.id);
  } finally {
    open();
    await front.close();
    await proxy.close();
  }
});
