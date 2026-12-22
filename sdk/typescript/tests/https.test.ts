// SPDX-License-Identifier: Apache-2.0
/**
 * A server called over `https`, through a front that ends TLS before `munus serve`: a server whose
 * certificate the process does not trust is `Untrusted` at once, for a read and an act, sent
 * nothing and never sent again; a server that speaks no TLS at an `https` URL fails as a call that
 * may have been sent does, its words naming TLS and the port; and a process that trusts the
 * front's authority by `NODE_EXTRA_CA_CERTS`, as Node reads it when a process starts, calls it as
 * over `http` (`tests/trusted.ts`, run in a child that trusts it).
 */

import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { rm } from "node:fs/promises";
import { join } from "node:path";
import { test } from "node:test";

import { Client } from "../src/client.ts";
import { untrusted, unreachable, unsure } from "../src/errors.ts";
import { served } from "./served.ts";
import { Front, authority, kept, leafOf } from "./tls.ts";

const server = served();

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
 * A server whose certificate this process does not trust is `Untrusted` at once, a read and an
 * act alike: the handshake ended before anything was written, so the act is not unsure.
 *
 * Scenario: a front before the suite's server, its certificate issued by an authority this process
 * does not trust; ana reads her seat through it, then registers there.
 *
 * Expected behavior:
 * - each call is `Untrusted`, its `why` naming Node's `UNABLE_TO_VERIFY_LEAF_SIGNATURE`;
 * - the act is no `Unsure`;
 * - the front took one connection for each call: neither was made again.
 */
test("a server whose certificate is not trusted is Untrusted at once, a read and an act", async () => {
  const front = await Front.start(server().api, leafOf(authority("untrusted authority")));
  const ana = anaAt(front.url);
  let read: unknown;
  let act: unknown;
  try {
    read = await ana.read("agent/ana", { seat: "agent/ana" }).then(
      () => null,
      (error: unknown) => error,
    );
    act = await ana.register("agent/ana").then(
      () => null,
      (error: unknown) => error,
    );
  } finally {
    await front.close();
  }

  for (const thrown of [read, act]) {
    assert.ok(untrusted(thrown), String(thrown));
    assert.match(thrown.why, /UNABLE_TO_VERIFY_LEAF_SIGNATURE/u);
    assert.ok(!unsure(thrown));
  }
  assert.equal(front.connections, 2);
});

/**
 * A server that speaks no TLS at an `https` URL fails as a call that may have been sent: the
 * runtime does not say whether the request left before TLS failed. Its words name TLS, Node's code
 * and the port.
 *
 * Scenario: ana reads her seat, then registers, at the suite's server written `https://`, which
 * speaks plain HTTP there; her deadline is short.
 *
 * Expected behavior:
 * - the read is `Unreachable`, and the act `Unsure` with its retry;
 * - each `why` names TLS, `ERR_SSL_WRONG_VERSION_NUMBER`, and the server's `https` port.
 */
test("a server that speaks no TLS at an https URL is unreachable for a read and unsure for an act", async () => {
  const port = server().api.split(":").at(-1) ?? "";
  const ana = anaAt(`https://127.0.0.1:${port}`);

  const read = await ana.read("agent/ana", { seat: "agent/ana" }).then(
    () => null,
    (error: unknown) => error,
  );
  const act = await ana.register("agent/ana").then(
    () => null,
    (error: unknown) => error,
  );

  assert.ok(unreachable(read), String(read));
  assert.ok(unsure(act), String(act));
  assert.equal(act.retry.server, `https://127.0.0.1:${port}`);
  for (const thrown of [read, act]) {
    assert.match(thrown.why, /TLS failed/u);
    assert.match(thrown.why, /ERR_SSL_WRONG_VERSION_NUMBER/u);
    assert.match(thrown.why, /`https` port/u);
  }
});

/** What `node --test` of `file` gave, in a child whose environment holds `more`: its exit code and its output. */
function tested(file: string, more: Readonly<Record<string, string>>): Promise<[number, string]> {
  const environment: Record<string, string | undefined> = { ...process.env, ...more };
  // A child of a test file that the runner started would report to that runner, not run its own.
  delete environment["NODE_TEST_CONTEXT"];
  // Bounded under the parent test's 60 s: the child's own runner ends a test at 30 s and then
  // stops the servers it started; a child past 45 s in all is ended here, still within the parent.
  // A child ended by a signal could leave its `munus serve` running, so its runner ends it first.
  return new Promise((resolve) => {
    execFile(
      process.execPath,
      ["--test", "--test-timeout=30000", file],
      { env: environment, timeout: 45_000, maxBuffer: 16 * 1024 * 1024 },
      (error, stdout, stderr) => {
        const code = error === null ? 0 : typeof error.code === "number" ? error.code : 1;
        resolve([code, `${stdout}${stderr}`]);
      },
    );
  });
}

/**
 * A process that trusts the front's authority through `NODE_EXTRA_CA_CERTS`, read as it starts,
 * calls the server over `https` as over `http`, and its certificate's every other fault is
 * `Untrusted`.
 *
 * Scenario: an authority written to a temporary folder; `tests/trusted.ts` run by `node --test` in
 * a child whose `NODE_EXTRA_CA_CERTS` names it, the folder handed over in `MUNUS_TEST_AUTHORITY`.
 *
 * Expected behavior:
 * - the child's tests each pass, and it exits 0.
 */
test("a process trusting the front's authority by NODE_EXTRA_CA_CERTS calls it over https", async () => {
  const folder = await kept(authority("munus test authority"));
  let code: number;
  let output: string;
  try {
    [code, output] = await tested(join(import.meta.dirname, "trusted.ts"), {
      NODE_EXTRA_CA_CERTS: join(folder, "authority.pem"),
      MUNUS_TEST_AUTHORITY: folder,
    });
  } finally {
    await rm(folder, { recursive: true, force: true });
  }

  assert.equal(code, 0, output);
});
