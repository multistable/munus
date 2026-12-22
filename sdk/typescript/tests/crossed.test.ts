// SPDX-License-Identifier: Apache-2.0
/**
 * A retry crosses languages: the wire's retries (`crates/wire/fixtures/retry/`), which every
 * client reads, are read and written back in the wire's one shape, byte for byte; one a client of
 * an earlier release kept, the Python client's with its `digest` and the TypeScript client's with
 * `principal` `null`, is read, hashes to its own digest here, and is sent again by `again` and
 * settled with its receipt; an invalid one is refused; and a retry names its server in the one
 * written form the wire's table of servers gives, whichever spelling either side was made with.
 *
 * The first newer retry was written once, offline, by the Python client of an earlier release,
 * sending `agent/ana` to `agent/bo` the content `{"text": "é\u2028", "most": 2**53 - 1,
 * "zero": -0.0, "nested": [[1, [2.5, "b"]], []], "\ufb01": "ligature", "\U0001F600": "face"}`,
 * with `deadline=4102444800` and `id="c-crossed"`: a non-ASCII letter, a line separator, the
 * largest whole number a double holds, a negative zero, nested lists, and two keys whose order by
 * UTF-16 is not their order by code point.
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import { Client } from "../src/client.ts";
import { digestOf } from "../src/digest.ts";
import type { Fields } from "../src/digest.ts";
import { Retry } from "../src/retry.ts";
import { served } from "./served.ts";

const server = served();

/** The text of the wire's retry fixture `file`. */
function fixture(file: string): string {
  return readFileSync(
    join(import.meta.dirname, "..", "..", "..", "crates", "wire", "fixtures", "retry", file),
    "utf8",
  );
}

/** The wire's valid retries, one a line, split on `\n` alone: a line separator is no line's end. */
const VALID = fixture("valid.ndjson")
  .split("\n")
  .filter((line) => line !== "");

/** A retry a client of an earlier release or a later version wrote, and the one shape it is written back in. */
interface Newer {
  readonly example: string;
  readonly written_back: string;
}

/** The wire's newer retries. */
// oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the wire's own fixture, which its tests hold to this shape
const NEWER = JSON.parse(fixture("newer.json")) as readonly Newer[];

/** The wire's invalid retries, each with why every client refuses it. */
// oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the wire's own fixture, which its tests hold to this shape
const INVALID = JSON.parse(fixture("invalid.json")) as readonly { readonly example: string }[];

/** The wire's table of servers: each URL read and the one form it is written in, and each refused. */
// oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the wire's own fixture, which the Rust client's tests hold to this shape
const SERVERS = JSON.parse(fixture("servers.json")) as {
  readonly read: readonly { readonly url: string; readonly written: string }[];
  readonly refused: readonly string[];
};

/** The act whose bytes `body` are, as JSON reads them. */
function actOf(body: string): Fields {
  const act: unknown = JSON.parse(body);
  assert.ok(typeof act === "object" && act !== null && !Array.isArray(act));
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- an act's fields as JSON gave them, which the digest judges
  return act as Fields;
}

/** `text`, a retry's JSON, with its `server` set to `url`. */
function at(text: string, url: string): string {
  const read: unknown = JSON.parse(text);
  assert.ok(typeof read === "object" && read !== null && !Array.isArray(read));
  return JSON.stringify({ ...read, server: url });
}

/**
 * Every valid retry of the wire is read and written back byte for byte, its digest its body's.
 *
 * Scenario: the wire's valid retries, among them one whose act's content holds a letter outside
 * ASCII, a quote, a backslash, a control character, a line separator, a character outside the
 * basic plane and DEL, and one whose body has a newline and a tab between its tokens.
 *
 * Expected behavior:
 * - each is written back by `JSON.stringify` as the line it was read from;
 * - each one's digest is its body's.
 */
test("every valid retry of the wire is written back byte for byte", async () => {
  const retries = await Promise.all(VALID.map((line) => Retry.fromJSON(line)));

  assert.deepEqual(
    retries.map((retry) => JSON.stringify(retry)),
    VALID,
  );
  const digests = await Promise.all(retries.map((retry) => digestOf(actOf(retry.body))));
  assert.deepEqual(
    retries.map((retry) => retry.digest),
    digests,
  );
  assert.equal(VALID.length, 4);
});

/**
 * A retry a client kept before is written back in the one shape, and one the Python client wrote
 * hashes to its own digest.
 *
 * Scenario: the wire's newer retries: the Python client's of an earlier release, with its
 * `digest` and its spaces; the TypeScript client's, with `principal` `null`; and one with a field
 * this version does not know.
 *
 * Expected behavior:
 * - each is written back as its line written back;
 * - the Python client's keeps the digest it was kept with, which is its body's here.
 */
test("a retry kept before is written back in the one shape", async () => {
  const retries = await Promise.all(NEWER.map(({ example }) => Retry.fromJSON(example)));
  const [python] = NEWER;
  assert.ok(python !== undefined);
  const published: unknown = JSON.parse(python.example);
  assert.ok(typeof published === "object" && published !== null);

  assert.deepEqual(
    retries.map((retry) => JSON.stringify(retry)),
    NEWER.map(({ written_back: back }) => back),
  );
  assert.equal(retries[0]?.digest, Reflect.get(published, "digest"));
  assert.equal(NEWER.length, 3);
});

/**
 * Every invalid retry of the wire is refused.
 *
 * Scenario: the wire's invalid retries: a list, each required field missing, a field of no text,
 * an empty text, a body that is no JSON, no object, no act with an id, an id alone with none of
 * the other fields every act holds, or the act of another id.
 *
 * Expected behavior:
 * - each rejects, with a `TypeError` naming what is wrong.
 */
test("every invalid retry of the wire is refused", async () => {
  await Promise.all(
    INVALID.map(({ example }) => assert.rejects(Retry.fromJSON(example), TypeError, example)),
  );
  assert.equal(INVALID.length, 14);
});

/**
 * A retry names its server in the one written form the wire's table gives, and one whose server
 * is no server's URL is refused, naming the field.
 *
 * Scenario: the first valid retry, its `server` set in turn to each URL of the wire's table of
 * servers, those read and those refused, among them a name outside ASCII, a name with `%`, an
 * IPv6 address with a zone, and a host the URL's parse would take for an IPv4 address written
 * otherwise than as four decimal numbers; each also as the server a client is made with. Beside
 * them, a spelling the table leaves out, since another language's reader writes it otherwise: an
 * IPv4 address written in IPv6.
 *
 * Expected behavior:
 * - each URL read is the retry's server in the form the table writes it; the address in IPv6 as
 *   the WHATWG URL writes it, in hexadecimal;
 * - each URL refused rejects with a `TypeError` naming `server`, and quoting nothing of the text;
 *   a client made with it throws `RangeError`.
 */
test("a retry names its server in the one written form the wire's table gives", async () => {
  const [first = ""] = VALID;
  const own = [{ url: "http://[::FFFF:127.0.0.1]:7117", written: "http://[::ffff:7f00:1]:7117" }];

  const rows = [...SERVERS.read, ...own];

  const read = await Promise.all(
    rows.map(async ({ url }) => (await Retry.fromJSON(at(first, url))).server),
  );

  assert.deepEqual(
    read,
    rows.map(({ written }) => written),
  );
  await Promise.all(
    SERVERS.refused.map((url) =>
      assert.rejects(Retry.fromJSON(at(first, url)), (error: unknown) => {
        assert.ok(error instanceof TypeError && error.message.includes("`server`"));
        assert.ok(url === "" || !error.message.includes(url), url);
        return true;
      }),
    ),
  );
  for (const url of SERVERS.refused) {
    assert.throws(() => new Client({ server: url, token: () => "t" }), RangeError, url);
  }
  assert.deepEqual([SERVERS.read.length, SERVERS.refused.length], [16, 43]);
});

/**
 * A retry the Python client wrote is sent again by `again`, its bytes as written, and settled with
 * the receipt of its id and digest, by a client made with another spelling of the server's URL.
 *
 * Scenario: the file's server, with ana at `agent/ana` and bo at `agent/bo`; the Python client's
 * retry, its `server` set to that server's URL, and nothing else changed; ana's client, made with
 * that URL in upper case and with a last `/`, sends it again.
 *
 * Expected behavior:
 * - the retry names the server as the server's URL writes it;
 * - the receipt names the retry's id and digest, opening one task.
 */
test("a retry python wrote is sent again and settled", async () => {
  await server().client("ana").register("agent/ana");
  await server().client("bo").register("agent/bo");
  const [python] = NEWER;
  assert.ok(python !== undefined);
  const retry = await Retry.fromJSON(at(python.example, server().api));
  const spelled = new Client({
    server: `${server().api.replace("http://", "HTTP://")}/`,
    token: () => server().token,
    principal: "ana",
  });

  const receipt = await spelled.again(retry);

  assert.equal(retry.server, server().api);
  assert.deepEqual([receipt.id, receipt.digest], [retry.id, retry.digest]);
  assert.equal(receipt.opened?.length, 1);
});
