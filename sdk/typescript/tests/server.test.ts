// SPDX-License-Identifier: Apache-2.0
/**
 * The server a client calls, by the URL as it parses: `https://` to any host, and plain `http://`
 * to this machine alone, its host `127.0.0.1`, `[::1]` or `localhost`; any other text is refused
 * before the token is read, in words that repeat none of it, and so is a port `fetch` itself
 * refuses to call.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { origin } from "../src/server.ts";
import { Client } from "../src/client.ts";
import { said } from "./said.ts";
import { served } from "./served.ts";

const server = served();

/** The secret a test writes into a server's URL, kept out of the literal, where a scanner would read it as one. */
const PLANTED = "planted";

/** What the client says of a server it does not call. */
const SAID = "a server is `https://<host>[:<port>]`, or `http://<host>[:<port>]` on this machine";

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
 * A server's URL that the client does not call, a secret in it, is refused before its token is
 * read, in words that repeat none of it: one in plain `http` not on this machine, and one that is
 * no such URL.
 *
 * Scenario: a client made with a text that holds `planted`, its token's callable counting its
 * reads: as the password in a URL with no port, with one, with no host, and after an `@` of its
 * own; in a query; in a fragment; in an address that is none; in a path; as the host of a URL of
 * another scheme; beside a space, a tab, a control character or DEL in the host or the port, or
 * white space at either end, an `https` URL among them; as the whole text; as a host of another
 * machine in plain `http`; and a URL of a private network, or of another address of the loopback,
 * with no secret in it.
 *
 * Expected behavior:
 * - each throws `RangeError`, saying what a server is;
 * - `planted` is not in what it says, nor in anything behind it;
 * - the token was never read.
 */
test("a server in plain http not on this machine is refused, saying nothing of the text", () => {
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
    "http://10.0.0.1:7117",
    "http://127.0.0.2:7117",
    "http://127.0.0.1:0",
    "http://127.0.0.1:65536",
  ];

  let reads = 0;
  const refusals = written.map((url) =>
    refusal(url, () => {
      reads += 1;
      return "t";
    }),
  );

  for (const [index, error] of refusals.entries()) {
    assert.ok(error instanceof RangeError, written[index]);
    assert.ok(said(error).includes(SAID), written[index]);
    assert.ok(!said(error).includes(PLANTED), written[index]);
  }
  assert.equal(reads, 0);
});

/** What the constructor threw for `url`, its token `token`; `null` where it made a client. */
function refusal(url: string, token: () => string = () => "t"): unknown {
  try {
    // oxlint-disable-next-line no-new -- the constructor's refusal is what is tested
    new Client({ server: url, token });
  } catch (error) {
    return error;
  }
  return null;
}

/**
 * A server written `https` is called at any host, port 443 where it names none; and one in plain
 * `http` is judged by its host as the URL parses, as `fetch` will call it: a text the parse makes
 * `127.0.0.1`, `[::1]` or `localhost` is this machine.
 *
 * Scenario: the origin of `https://` URLs of a name, a name and a port with a closing slash, and
 * addresses of IPv4 and IPv6; of `http://127.0.0.1`, `http://LOCALHOST:7117` and
 * `http://[0:0:0:0:0:0:0:1]`.
 *
 * Expected behavior:
 * - each `https` URL is its host at its port, 443 where none is named;
 * - each `http` URL is the host the parse gives, at its port, 80 where none is named.
 */
test("a server written https is called at any host, and http at a host that parses as this machine", () => {
  const origins = [
    "https://munus.example",
    "https://munus.example:8443/",
    "https://203.0.113.7",
    "https://[2001:db8::7]:9443",
    "http://127.0.0.1",
    "http://LOCALHOST:7117",
    "http://[0:0:0:0:0:0:0:1]",
  ].map((url) => origin(url));

  assert.deepEqual(origins, [
    "https://munus.example:443",
    "https://munus.example:8443",
    "https://203.0.113.7:443",
    "https://[2001:db8::7]:9443",
    "http://127.0.0.1:80",
    "http://localhost:7117",
    "http://[::1]:80",
  ]);
});

/**
 * A plain `http` URL that only looks like this machine is refused, as is one whose parse would
 * drop or change what its text says: the host is judged as `fetch` will call it, and the text as
 * written.
 *
 * Scenario: the constructor given `http://localhost.example`, `http://127.0.0.1.example`, a user's
 * part before `localhost`, `localhost` as a user's part before another host, an empty query, an
 * empty fragment, a path of a dot, a backslash for the slashes, a space at the end, and `https`
 * with a user's part or a control character at its end; and hosts the parse would read as this
 * machine though their text is not plain: `127.0.0.1` short, octal, hexadecimal, as one number
 * or with a last dot, `localhost` with a `%` escape, and in full-width letters.
 *
 * Expected behavior:
 * - each throws `RangeError`, saying what a server is.
 */
test("a URL that only looks like this machine, or that its parse would change, is refused", () => {
  const written = [
    "http://localhost.example:7117",
    "http://127.0.0.1.example:7117",
    "http://ana@localhost:7117",
    "http://localhost:7117@munus.example",
    "http://127.0.0.1:7117/?",
    "http://127.0.0.1:7117/#",
    "http://127.0.0.1:7117/./",
    "http:\\\\localhost:7117",
    "http://127.0.0.1:7117 ",
    "https://ana@munus.example",
    "https://munus.example\u0001",
    "http://127.1:7117",
    "http://0177.0.0.1:7117",
    "http://0x7f.1:7117",
    "http://2130706433:7117",
    "http://127.0.0.1.:7117",
    "http://loc%61lhost:7117",
    "http://\uFF4C\uFF4F\uFF43\uFF41\uFF4C\uFF48\uFF4F\uFF53\uFF54:7117",
  ];

  const refusals = written.map((url) => refusal(url));

  for (const [index, error] of refusals.entries()) {
    assert.ok(error instanceof RangeError, written[index]);
    assert.ok(said(error).includes(SAID), written[index]);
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
