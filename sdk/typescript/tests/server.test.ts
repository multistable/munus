// SPDX-License-Identifier: Apache-2.0
/**
 * The server a client calls: `http://` to this machine alone, by the URL's text, `127.0.0.1`,
 * `[::1]` or `localhost`; any other text is refused, `https` among it until the client calls over
 * TLS, in words that repeat none of it, and so is a port `fetch` itself refuses to call.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { origin } from "../src/attempt.ts";
import { Client } from "../src/client.ts";
import { served } from "./served.ts";

const server = served();

/** The secret a test writes into a server's URL, kept out of the literal, where a scanner would read it as one. */
const PLANTED = "planted";

/** What the client says of a server it does not call. */
const SAID = "a server is `http://<host>[:<port>]` on this machine";

/** What a refusal says, its message and what it holds behind it, every word of it. */
function said(error: unknown): string {
  const words: string[] = [];
  let behind: unknown = error;
  while (behind instanceof Error) {
    words.push(String(behind), behind.stack ?? "");
    behind = behind.cause;
  }
  return words.join("\n");
}

/**
 * A server on this machine is called, at its address or by the name `localhost`, and the URL is
 * kept as it was written.
 *
 * Scenario: the suite's server, at its port, written `http://127.0.0.1:<port>`, the same with a
 * closing slash, and `http://localhost:<port>`; a client of each reads ana's seat.
 *
 * Expected behavior:
 * - each read answers as the server's own client reads it;
 * - each client's `server` is the text it was made with.
 */
test("a server on this machine is called, at its address or by the name localhost", async () => {
  const port = server().api.split(":").at(-1) ?? "";
  const written = [
    `http://127.0.0.1:${port}`,
    `http://127.0.0.1:${port}/`,
    `http://localhost:${port}`,
  ];
  const clients = written.map(
    (url) => new Client({ server: url, token: () => server().token, principal: "ana" }),
  );

  const seen = await Promise.all(
    clients.map((client) => client.read("agent/ana", { seat: "agent/ana" })),
  );
  const own = await server().client("ana").read("agent/ana", { seat: "agent/ana" });

  assert.deepEqual(seen, [own, own, own]);
  assert.deepEqual(
    clients.map((client) => client.server),
    written,
  );
});

/**
 * A server written with no port is called at port 80, as `http` gives it.
 *
 * Scenario: the origin of `http://localhost`, `http://127.0.0.1/` and `http://[::1]`.
 *
 * Expected behavior:
 * - each is the host at port 80.
 */
test("a server written with no port is called at port 80", () => {
  const origins = ["http://localhost", "http://127.0.0.1/", "http://[::1]"].map((url) =>
    origin(url),
  );

  assert.deepEqual(origins, ["http://localhost:80", "http://127.0.0.1:80", "http://[::1]:80"]);
});

/**
 * A server's URL that the client does not call, a secret in it, is refused in words that repeat
 * none of it: one not on this machine, one written `https`, and one that is no such URL.
 *
 * Scenario: a client made with a text that holds `planted`: as the password in a URL with no
 * port, with one, with no host, and after an `@` of its own; in a query; in a fragment; in an
 * address that is none; in a path; as the host of a URL of another scheme; beside a space, a tab,
 * a control character or DEL in the host or the port, or white space at either end; as the whole
 * text; as a host of another machine, by name, and over `https` with a port and without; and a
 * URL of a private network, or of another address of the loopback, with no secret in it.
 *
 * Expected behavior:
 * - each throws `RangeError`, saying what a server is;
 * - `planted` is not in what it says, nor in anything behind it.
 */
test("a server not on this machine, or written https, is refused, saying nothing of the text", () => {
  const written = [
    `http://me:${PLANTED}@127.0.0.1`,
    `http://me:${PLANTED}@127.0.0.1:7117`,
    `http://me:${PLANTED}`,
    `http://me:p@${PLANTED}@127.0.0.1:7117`,
    `http://127.0.0.1:7117/?token=${PLANTED}`,
    `http://127.0.0.1:7117/#${PLANTED}`,
    `http://[${PLANTED}`,
    `http://127.0.0.1:7117/${PLANTED}`,
    `ftp://${PLANTED}:7117`,
    `http://a ${PLANTED}:7117`,
    `http://${PLANTED}:71\t17`,
    `https://${PLANTED}\u0001`,
    `http://${PLANTED}\u007F:7117`,
    ` http://${PLANTED}:7117`,
    `http://${PLANTED}:7117\n`,
    PLANTED,
    `http://${PLANTED}:7117`,
    `https://${PLANTED}:7117`,
    `https://${PLANTED}`,
    "http://10.0.0.1:7117",
    "http://127.0.0.2:7117",
    "http://127.0.0.1:0",
    "http://127.0.0.1:65536",
  ];

  const refusals = written.map((url) => {
    try {
      // oxlint-disable-next-line no-new -- the constructor's refusal is what is tested
      new Client({ server: url, token: () => "t" });
    } catch (error) {
      return error;
    }
    return null;
  });

  for (const [index, error] of refusals.entries()) {
    assert.ok(error instanceof RangeError, written[index]);
    assert.ok(said(error).includes(SAID), written[index]);
    assert.ok(!said(error).includes(PLANTED), written[index]);
  }
});

/**
 * A server on a port that `fetch` refuses to call, as the Fetch standard blocks it, is refused by
 * the constructor, naming the port; and each port the constructor so refuses, `fetch` refuses too.
 *
 * Scenario: every port from 1 to 65535 of `127.0.0.1`, given to the constructor; each it refuses
 * given to `fetch`.
 *
 * Expected behavior:
 * - the constructor refuses 9, 6000, 6665 and 10080 with `RangeError` naming the port, and the
 *   suite server's own port it takes;
 * - `fetch` fails each port the constructor refuses, saying "bad port", having connected nowhere.
 */
test("a port fetch blocks is refused by the constructor, naming it", async () => {
  const refused: number[] = [];
  const words = new Map<number, string>();
  for (let port = 1; port <= 65_535; port += 1) {
    try {
      origin(`http://127.0.0.1:${port}`);
    } catch (error) {
      refused.push(port);
      words.set(port, String(error));
    }
  }

  const fetched = await Promise.all(
    refused.map(async (port) => {
      try {
        await fetch(`http://127.0.0.1:${port}/`, { method: "POST", body: "{}" });
      } catch (error) {
        return error instanceof Error && error.cause instanceof Error ? error.cause.message : "";
      }
      return "answered";
    }),
  );

  const port = Number(server().api.split(":").at(-1));
  assert.ok(
    [9, 6000, 6665, 10_080].every((one) => (words.get(one) ?? "").includes(`port ${one} `)),
  );
  assert.ok(!refused.includes(port));
  assert.deepEqual(new Set(fetched), new Set(["bad port"]));
});
