// SPDX-License-Identifier: Apache-2.0
/**
 * The test helper, `serve`: it starts the program a caller names, or the one `MUNUS_BIN` names, in
 * development, answers once it is ready, and stops it; a program it cannot use is said, naming
 * nothing of what the program printed.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { serve } from "../src/serve.ts";

/** The program the stage names, which the suite runs. */
const PROGRAM = process.env["MUNUS_BIN"] ?? "";

/**
 * A server the helper started answers a client's call, and once stopped answers none.
 *
 * Scenario: `serve` with the program given by its option; ana registers her seat, and reads it;
 * the server is stopped; a client of it made before reads the seat again.
 *
 * Expected behavior:
 * - the server's `api` and `a2a` are URLs on 127.0.0.1, and its token is not empty;
 * - ana's read shows her seat;
 * - after the stop, the read fails `Unreachable`: nothing serves the port.
 */
test("a server the helper started answers, and once stopped answers nothing", async () => {
  const served = await serve({ program: PROGRAM });
  const ana = served.client("ana", { deadline: 200, pause: 10, longest: 10 });
  let stopped = false;
  try {
    await ana.register("agent/ana");
    const seen = await ana.read("agent/ana", { seat: "agent/ana" });
    assert.match(served.api, /^http:\/\/127\.0\.0\.1:\d+$/u);
    assert.match(served.a2a, /^http:\/\/127\.0\.0\.1:\d+$/u);
    assert.notEqual(served.token, "");
    assert.ok(seen.seat !== undefined);
    await served.stop();
    stopped = true;
    await assert.rejects(ana.read("agent/ana", { seat: "agent/ana" }), { name: "Unreachable" });
  } finally {
    if (!stopped) {
      await served.stop();
    }
  }
});

/**
 * A server whose clock the helper holds moves only when a test moves it.
 *
 * Scenario: `serve` with `held`, the program from `MUNUS_BIN`; the clock moved to where it is,
 * then a minute on.
 *
 * Expected behavior:
 * - the second move answers the first's time and sixty seconds.
 */
test("a held clock moves only when a test moves it", async () => {
  const served = await serve({ held: true });
  try {
    const now = await served.moved(0);
    const later = await served.moved(now + 60);

    assert.equal(later, now + 60);
  } finally {
    await served.stop();
  }
});

/**
 * A program the helper cannot use is said: none named, one that ends before it is ready, and one
 * whose first line is not `server.ready`, none of what it printed in the words.
 *
 * Scenario: `serve` with an empty program and `MUNUS_BIN` unset in the options' stead; with
 * `false`, which ends at once; and with `echo`, which prints its arguments, `serve --port 0`.
 *
 * Expected behavior:
 * - the first rejects naming `program` and `MUNUS_BIN`;
 * - the second says the program ended before it was ready;
 * - the third says its first line was not `server.ready`, and not what the line held.
 */
test("a program the helper cannot use is said, naming nothing it printed", async () => {
  await assert.rejects(serve({ program: "" }), /`program`, or set `MUNUS_BIN`/u);
  await assert.rejects(serve({ program: "/usr/bin/false" }), /ended before it said it was ready/u);
  await assert.rejects(serve({ program: "/bin/echo" }), (error: unknown) => {
    assert.ok(error instanceof Error);
    assert.match(error.message, /first line was not `server.ready`/u);
    assert.ok(!error.message.includes("--port"));
    return true;
  });
});
