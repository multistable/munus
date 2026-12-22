// SPDX-License-Identifier: Apache-2.0
/**
 * A door that serves bells and wakes' calls at one URL reads what came with one call, `Door.came`,
 * against a server whose clock is held: a bell and a call munus made come back as their case; the
 * token and the digest are judged before the body is read, so a body from a sender the door does
 * not let in changes nothing it is told and is neither read nor hashed; the body's kind is told by
 * the rule of §8.4, read literally; a body the reader cannot read, or a digest that is no text of
 * base64, is its kind's refusal, never another exception; each refusal says what Python's says,
 * word for word; and the README's door answers as its checks say.
 */

import assert from "node:assert/strict";
import { test } from "node:test";
import type { TestContext } from "node:test";

import { Door, called, reply } from "../src/door.ts";
import type { Came } from "../src/door.ts";
import { doorRefused } from "../src/errors.ts";
import type { Rang } from "./doorway.ts";
import { bytes, digested, doorway, fields, laptop, opened, text } from "./doorway.ts";
import "./resolving.ts";
import { registered, served } from "./served.ts";

const server = served(true);

/**
 * A body nested deeper than Python's reader of JSON takes, which Node's reads: its parser does
 * not give up at depth, so the door refuses it for its shape.
 */
const NESTED = bytes(`${"[".repeat(1_000_000)}${"]".repeat(1_000_000)}`);

/** A bell and a wake's call munus made at a door, each as it came, and what they name. */
interface Rung {
  readonly bell: Rang;
  readonly call: Rang;
  readonly moment: number;
  readonly task: string;
  readonly region: string;
}

/** The bell and the call, once made. */
let made: Rung | undefined;

/** The bell and the call, being made. */
let making: Promise<Rung> | undefined;

/**
 * A bell and a call munus made at a door that reads each with `Door.came`, answering the bell
 * `taken` and the call `ok`: a send to a region whose card says it may be woken, asking a wake,
 * the clock moved a second on; made once, by the file's first test.
 */
async function make(): Promise<Rung> {
  const [ana, seat] = await registered(server(), "ana");
  const moment = (await server().moved(0)) + 1;
  const checked = new Door({ verified: laptop, now: () => moment });
  const way = await doorway(async ({ headers, body }) => {
    const came = await checked.came(headers, body);
    switch (came.kind) {
      case "bell":
        return [200, reply("taken")];
      case "call":
        return [200, called()];
    }
  });
  try {
    const [, region] = await opened(server(), way, true);
    const sent = await ana.send(seat, region, "wake up", { wake: true });
    await server().moved(moment);
    const came = await way.bells(2);
    const call = came.find((one) => text(one.body).includes('"wake"'));
    const bell = came.find((one) => !text(one.body).includes('"wake"'));
    assert.deepEqual(way.answered, [200, 200]);
    if (bell === undefined || call === undefined) {
      throw new Error("munus rang no bell and no call");
    }
    made = { bell, call, moment, task: sent.opened[0]?.fact ?? "", region };
    return made;
  } finally {
    await way.close();
  }
}

/** The bell and the call munus made, made by the first test that asks. */
async function rung(): Promise<Rung> {
  making ??= make();
  const came = await making;
  return came;
}

/** A door whose clock reads the moment the bell and the call came. */
function door(verified: (token: string | undefined) => boolean = laptop): Door {
  return new Door({ verified, now: () => made?.moment ?? Number.NaN });
}

/** A check that lets in only the token `the-plane`. */
function plane(token: string | undefined): boolean {
  return token === "the-plane";
}

/** `rang` with a body that is its own with `field` given `value`, and that body's digest. */
function given(rang: Rang, field: "attempt" | "counts_until", value: string): Rang {
  return digested(rang.headers, bytes(JSON.stringify({ ...fields(rang), [field]: value })));
}

/** `rang` with its body after a UTF-8 byte order mark, `EF BB BF`, and that body's digest. */
function marked(rang: Rang): Rang {
  return digested(rang.headers, Uint8Array.of(0xef, 0xbb, 0xbf, ...rang.body));
}

/** `rang` with its `content-digest` a value that is not ASCII. */
function accented(rang: Rang): Rang {
  return { headers: { ...rang.headers, "content-digest": "sha-256=:é:" }, body: rang.body };
}

/** A door whose clock reads a second past `rang`'s `counts_until`. */
function past(rang: Rang): Door {
  return new Door({ verified: laptop, now: () => Number(fields(rang)["counts_until"]) + 1 });
}

/** `rang`'s body with its `attempt` changed, its digest left as it was. */
function changed(rang: Rang): Uint8Array {
  return bytes(text(rang.body).replace('"1"', '"2"'));
}

/** Whether two bodies hold the same bytes. */
function equal(left: Readonly<Uint8Array>, right: Readonly<Uint8Array>): boolean {
  return left.length === right.length && left.every((byte, at) => byte === right[at]);
}

/** What reading with `read` is refused as, `[what, check, status, why]`; the throw where none. */
async function refusal(read: Promise<unknown>): Promise<readonly unknown[]> {
  try {
    await read;
  } catch (error) {
    if (doorRefused(error)) {
      return [error.what, error.check, error.status, error.why];
    }
    throw error;
  }
  throw new assert.AssertionError({ message: "the door let it in" });
}

/** The refusal of `rang` by each of `readers`, each of its own door, in order. */
function refusedBy(
  rang: Rang,
  ...readers: readonly ("bell" | "call" | "came")[]
): Promise<(readonly unknown[])[]> {
  return Promise.all(readers.map((reader) => refusal(door()[reader](rang.headers, rang.body))));
}

/**
 * What the door does with `bodies`, in order: `hash` for each call of `crypto.subtle.digest` given
 * one of their bytes, `parse` for each call of `JSON.parse` given one of their texts. The two are
 * the whole process's, so any other call, of anything else meanwhile, passes uncounted. Each is
 * mocked for the test alone and restored at its end; after a restore `crypto.subtle` keeps an own
 * `digest` property holding the original, and the mock wraps whatever is there when the test
 * starts, so a test that uses it passes in any order. Where `deep`, a parse of one of the texts
 * throws as a reader that gives up for depth does.
 */
function observed(
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the test's own, whose mocks it restores
  t: TestContext,
  bodies: readonly Readonly<Uint8Array>[],
  deep = false,
): string[] {
  const seen: string[] = [];
  const digest = crypto.subtle.digest.bind(crypto.subtle);
  const parse = JSON.parse.bind(JSON);
  const texts = new Set(bodies.map((body) => text(body)));
  t.mock.method(crypto.subtle, "digest", async (algorithm: string, data: Readonly<Uint8Array>) => {
    if (bodies.some((body) => equal(body, data))) {
      seen.push("hash");
    }
    const hashed = await digest(algorithm, data);
    return hashed;
  });
  t.mock.method(JSON, "parse", (source: string): unknown => {
    if (!texts.has(source)) {
      return parse(source);
    }
    seen.push("parse");
    if (deep) {
      throw new RangeError("Maximum call stack size exceeded");
    }
    return parse(source);
  });
  return seen;
}

/**
 * A bell and a call that munus made at one door, each well made and admitted, come back from
 * `Door.came` as their case of the sum, with every field.
 *
 * Scenario: the bell and the call munus made, read again with `Door.came` by the door's clock at
 * the moment they came.
 *
 * Expected behavior:
 * - the bell is the case `bell`, its `hand`, `task`, `address`, `attempt` and `counts_until` its
 *   body's, the task the one sent and the address the region's;
 * - the call is the case `call`, its `wake`, `address`, `attempt` and `counts_until` its body's,
 *   the wake the task and the address the region.
 */
test("a bell and a call munus made come back as their case with every field", async () => {
  const { bell, call, task, region } = await rung();

  const came: Came[] = [
    await door().came(bell.headers, bell.body),
    await door().came(call.headers, call.body),
  ];

  assert.deepEqual(came, [
    { kind: "bell", bell: fields(bell) },
    { kind: "call", call: fields(call) },
  ]);
  assert.deepEqual(Object.keys(fields(bell)).toSorted(), [
    "address",
    "attempt",
    "counts_until",
    "hand",
    "task",
  ]);
  assert.deepEqual([fields(bell)["task"], fields(bell)["address"]], [task, region]);
  assert.deepEqual(
    [fields(call)["wake"], fields(call)["address"], fields(call)["attempt"]],
    [task, region, "1"],
  );
});

/**
 * A sender the door does not let in is told the same, whatever body it sends, and the door does
 * no work on that body.
 *
 * Scenario: a door whose check wants a token reads, from a sender with none, a body that is no
 * JSON, one nested deeper than Python's reader takes, and the call munus made; each body with its
 * own digest, so that only the token fails; the door's hash and parse of those bodies observed.
 *
 * Expected behavior:
 * - each is refused as a bell, `unsigned`, status 401, with the same `why`: the body changes
 *   nothing the sender is told;
 * - the door neither parsed nor hashed any of the three bodies.
 */
test("the token is judged before the body is read", async (t) => {
  const { call } = await rung();
  const sent = [bytes("not json"), NESTED, call.body].map((body) => digested(call.headers, body));
  const seen = observed(
    t,
    sent.map((one) => one.body),
  );

  const told: (readonly unknown[])[] = [];
  for (const one of sent) {
    // oxlint-disable-next-line no-await-in-loop -- each read in turn, as the observer counts
    told.push(await refusal(door(plane).came(one.headers, one.body)));
  }

  assert.deepEqual(
    new Set(told.map((one) => JSON.stringify(one))),
    new Set([
      JSON.stringify([
        "bell",
        "unsigned",
        401,
        "the bell's or call's bearer token is not one this door lets in",
      ]),
    ]),
  );
  assert.deepEqual(seen, []);
});

/**
 * A body whose digest is not its own is refused as altered, whichever kind it is, and the door
 * hashes it and never reads it.
 *
 * Scenario: the call's body and the bell's body, each sent with the other's digest, and a body
 * that is no JSON sent with the bell's; the door's hash and parse of those bodies observed.
 *
 * Expected behavior:
 * - each is refused as a bell, `altered`, with the same status and `why`;
 * - the door hashed each body once and parsed none of them.
 */
test("a wrong digest is refused before the body's kind is read", async (t) => {
  const { bell, call } = await rung();
  const sent = [
    { headers: bell.headers, body: call.body },
    { headers: call.headers, body: bell.body },
    { headers: bell.headers, body: bytes("not json") },
  ];
  const seen = observed(
    t,
    sent.map((one) => one.body),
  );

  const told: (readonly unknown[])[] = [];
  for (const one of sent) {
    // oxlint-disable-next-line no-await-in-loop -- each read in turn, as the observer counts
    told.push(await refusal(door().came(one.headers, one.body)));
  }

  const why = "the bell's or call's `content-digest` is missing or is not its body's";
  assert.deepEqual(
    told,
    sent.map(() => ["bell", "altered", 400, why]),
  );
  assert.deepEqual(seen, ["hash", "hash", "hash"]);
});

/**
 * What the door does with a body it lets in: one hash, then one parse, so that the record the
 * token and digest tests hold empty is one the door's code still writes to, whichever test
 * restored the two before.
 *
 * Scenario: the bell and the call munus made, each admitted and well made, read with
 * `Door.came`; the door's hash and parse of those bodies observed.
 *
 * Expected behavior:
 * - the bell comes back the case `bell` and the call the case `call`;
 * - the door hashed each body once and then parsed it once, in that order.
 */
test("an admitted bell and call are each hashed once then parsed once", async (t) => {
  const { bell, call } = await rung();
  const seen = observed(t, [bell.body, call.body]);

  const kinds = [
    (await door().came(bell.headers, bell.body)).kind,
    (await door().came(call.headers, call.body)).kind,
  ];

  assert.deepEqual(kinds, ["bell", "call"]);
  assert.deepEqual(seen, ["hash", "parse", "hash", "parse"]);
});

/**
 * A body's kind is told by the rule of §8.4 read literally: a call names `wake` and no `hand`;
 * anything else is checked as a bell, which names `hand` and `task` and no `wake`.
 *
 * Scenario: from a sender the door lets in, each with its own digest: a body that is a list; one
 * that names both `wake` and `hand`, the bell's fields and the call's all given; one that names
 * neither; and one that names `wake` and no `hand` but lacks the call's `attempt`.
 *
 * Expected behavior:
 * - the list, the one naming both and the one naming neither are refused as a bell, `malformed`;
 * - the one naming `wake` alone is refused as a call, `malformed`, for its `attempt`.
 */
test("a body is a call where it names wake and no hand and else is checked as a bell", async () => {
  const { bell, call } = await rung();
  const bodies = [
    "[1, 2]",
    JSON.stringify({ ...fields(bell), ...fields(call) }),
    '{"task": "t", "address": "a"}',
    JSON.stringify({ ...fields(call), attempt: "" }),
  ];

  const told: (readonly unknown[])[] = [];
  for (const body of bodies) {
    const one = digested(bell.headers, bytes(body));
    // oxlint-disable-next-line no-await-in-loop -- each read in turn
    told.push(await refusal(door().came(one.headers, one.body)));
  }

  assert.deepEqual(
    told.map((one) => one.slice(0, 2)),
    [
      ["bell", "malformed"],
      ["bell", "malformed"],
      ["bell", "malformed"],
      ["call", "malformed"],
    ],
  );
  assert.match(String(told[1]?.[3]), /`wake`/u);
  assert.match(String(told[3]?.[3]), /`attempt`/u);
});

/**
 * A body from a sender the door lets in that is past what the door reads is the malformed refusal
 * of `bell`, of `call` and of `came`, never another exception.
 *
 * Scenario: each with its own digest, a body nested deeper than Python's reader takes and the
 * single byte `0xff`, which is no UTF-8, each read by each of the three; the bell and then the call
 * munus made after a byte order mark, which the reader does not skip, and with its `counts_until`
 * given more digits than the reader reads, each read by its kind's reader and by `came`.
 *
 * Expected behavior:
 * - the nested body and the byte are refused `malformed` as a bell by `bell` and `came`, as a call
 *   by `call`, the byte's `why` saying the body cannot be read as JSON;
 * - the marked bell is refused `malformed` as a bell by `bell` and `came`, the marked call as a call
 *   by `call` and as a bell by `came`, whose kind is not yet read, each `why` saying the body
 *   cannot be read as JSON;
 * - the long bell is refused `malformed` as a bell by `bell` and `came`, the long call as a call by
 *   `call` and `came`, each for its `counts_until`.
 */
test("an admitted body past what the reader reads is malformed from each reader", async () => {
  const { bell, call } = await rung();
  const nines = "9".repeat(5000);

  const groups = await Promise.all([
    refusedBy(digested(bell.headers, NESTED), "bell", "call", "came"),
    refusedBy(digested(bell.headers, Uint8Array.of(0xff)), "bell", "call", "came"),
    refusedBy(marked(bell), "bell", "came"),
    refusedBy(marked(call), "call", "came"),
    refusedBy(given(bell, "counts_until", nines), "bell", "came"),
    refusedBy(given(call, "counts_until", nines), "call", "came"),
  ]);
  const told = groups.flat();

  assert.deepEqual(
    groups.map((group) => group.map(([what, check]) => `${String(what)} ${String(check)}`)),
    [
      ["bell malformed", "call malformed", "bell malformed"],
      ["bell malformed", "call malformed", "bell malformed"],
      ["bell malformed", "bell malformed"],
      ["call malformed", "bell malformed"],
      ["bell malformed", "bell malformed"],
      ["call malformed", "call malformed"],
    ],
  );
  assert.deepEqual(
    told.slice(3, 10).map((one) => String(one[3]).split(": ")[0]),
    [
      "the bell's body cannot be read as JSON",
      "the call's body cannot be read as JSON",
      "the body cannot be read as JSON",
      "the bell's body cannot be read as JSON",
      "the body cannot be read as JSON",
      "the call's body cannot be read as JSON",
      "the body cannot be read as JSON",
    ],
  );
  assert.deepEqual(
    told.slice(10).map((one) => one[3]),
    [
      "the bell's `counts_until` has more digits than the reader reads",
      "the bell's `counts_until` has more digits than the reader reads",
      "the call's `counts_until` has more digits than the reader reads",
      "the call's `counts_until` has more digits than the reader reads",
    ],
  );
});

/**
 * A count is read up to 2^53−1, the most a number of JavaScript holds whole, and refused past it.
 *
 * Scenario: the bell and the call munus made, each with its own digest, its `attempt` given first
 * as 9007199254740991 and then as 9007199254740992; each read by its kind's reader and by `came`.
 *
 * Expected behavior:
 * - at 9007199254740991 each passes as its kind, its `attempt` read back as given;
 * - at 9007199254740992 each is refused `malformed` as its kind, its `why` saying its `attempt`
 *   has more digits than the reader reads.
 */
test("a count is read up to 2^53−1 and is malformed past it", async () => {
  const { bell, call } = await rung();
  const [edge, over] = ["9007199254740991", "9007199254740992"];
  const [edgeBell, edgeCall] = [given(bell, "attempt", edge), given(call, "attempt", edge)];

  const read = [
    await door().bell(edgeBell.headers, edgeBell.body),
    await door().came(edgeBell.headers, edgeBell.body),
    await door().call(edgeCall.headers, edgeCall.body),
    await door().came(edgeCall.headers, edgeCall.body),
  ];
  const told = [
    ...(await refusedBy(given(bell, "attempt", over), "bell", "came")),
    ...(await refusedBy(given(call, "attempt", over), "call", "came")),
  ];

  assert.deepEqual(read, [
    fields(edgeBell),
    { kind: "bell", bell: fields(edgeBell) },
    fields(edgeCall),
    { kind: "call", call: fields(edgeCall) },
  ]);
  assert.equal(fields(edgeBell)["attempt"], edge);
  assert.deepEqual(
    told.map((one) => one.join(" ")),
    [
      "bell malformed 400 the bell's `attempt` has more digits than the reader reads",
      "bell malformed 400 the bell's `attempt` has more digits than the reader reads",
      "call malformed 400 the call's `attempt` has more digits than the reader reads",
      "call malformed 400 the call's `attempt` has more digits than the reader reads",
    ],
  );
});

/**
 * The reader of JSON giving up for depth is the body's kind's malformed refusal, whatever the
 * engine takes, so the depth is held on every engine the client runs on.
 *
 * Scenario: `JSON.parse` made to throw `RangeError` for the bodies of the bell and the call munus
 * made, as a reader that gives up at depth throws; each read by its kind's reader and by `came`.
 *
 * Expected behavior:
 * - the bell is refused `malformed` as a bell by `bell` and by `came`, the call as a call by `call`
 *   and as a bell by `came`, whose kind is not yet read;
 * - each `why` says that the body cannot be read as JSON.
 */
test("a reader that gives up for depth is its kind's malformed refusal", async (t) => {
  const { bell, call } = await rung();
  observed(t, [bell.body, call.body], true);

  const told = [
    await refusal(door().bell(bell.headers, bell.body)),
    await refusal(door().came(bell.headers, bell.body)),
    await refusal(door().call(call.headers, call.body)),
    await refusal(door().came(call.headers, call.body)),
  ];

  assert.deepEqual(told, [
    [
      "bell",
      "malformed",
      400,
      "the bell's body cannot be read as JSON: Maximum call stack size exceeded",
    ],
    ["bell", "malformed", 400, "the body cannot be read as JSON: Maximum call stack size exceeded"],
    [
      "call",
      "malformed",
      400,
      "the call's body cannot be read as JSON: Maximum call stack size exceeded",
    ],
    ["bell", "malformed", 400, "the body cannot be read as JSON: Maximum call stack size exceeded"],
  ]);
});

/**
 * A `content-digest` whose value holds a character that is not ASCII is no digest of the body, so
 * the bell or call is refused as altered, never another exception.
 *
 * Scenario: the bell and the call munus made, each with its `content-digest` replaced by
 * `sha-256=:é:`; read by its kind's reader and by `came`.
 *
 * Expected behavior:
 * - the bell is refused `altered` as a bell by `bell` and by `came`; the call as a call by `call`
 *   and as a bell by `came`; each with status 400.
 */
test("a digest that is no ASCII text is refused as altered", async () => {
  const { bell, call } = await rung();
  const [b, c] = [accented(bell), accented(call)];

  const told = [
    await refusal(door().bell(b.headers, b.body)),
    await refusal(door().came(b.headers, b.body)),
    await refusal(door().call(c.headers, c.body)),
    await refusal(door().came(c.headers, c.body)),
  ];

  assert.deepEqual(
    told.map((one) => one.slice(0, 3)),
    [
      ["bell", "altered", 400],
      ["bell", "altered", 400],
      ["call", "altered", 400],
      ["bell", "altered", 400],
    ],
  );
});

/**
 * A bell and a call read after their `counts_until` are each refused as stale, by their kind.
 *
 * Scenario: the bell and the call munus made, read with `Door.came` by a clock a second past each
 * one's `counts_until`.
 *
 * Expected behavior:
 * - the bell is refused `stale` as a bell, the call as a call, each with status 409.
 */
test("a stale bell and a stale call are each refused as their own kind", async () => {
  const { bell, call } = await rung();

  const told = [
    await refusal(past(bell).came(bell.headers, bell.body)),
    await refusal(past(call).came(call.headers, call.body)),
  ];

  assert.deepEqual(
    told.map((one) => one.slice(0, 3)),
    [
      ["bell", "stale", 409],
      ["call", "stale", 409],
    ],
  );
});

/**
 * `Door.bell` and `Door.call` read one kind, as before `Door.came`.
 *
 * Scenario: the call munus made read by `bell`, and the bell by `call`.
 *
 * Expected behavior:
 * - `bell` refuses the call as a bell, `malformed`, for its `hand`; `call` refuses the bell as a
 *   call, `malformed`, for its `wake`.
 */
test("bell given a call and call given a bell answer as before", async () => {
  const { bell, call } = await rung();

  const told = [
    await refusal(door().bell(call.headers, call.body)),
    await refusal(door().call(bell.headers, bell.body)),
  ];

  assert.deepEqual(
    told.map((one) => one[3]),
    ["the bell has no `hand`", "the call has no `wake`"],
  );
});

/**
 * Each of the eight refusals, a bell's and a call's for each check, has its status and says its
 * `why` word for word as the Python client's on `main`.
 *
 * Scenario: the bell and the call munus made, each read by its kind's reader: to a check that
 * wants a token; with a body changed and its digest kept; as the other kind, with its own digest;
 * and by a clock a second past its `counts_until`.
 *
 * Expected behavior:
 * - unsigned 401, altered 400, malformed 400 and stale 409, for each kind;
 * - each `why` the Python client's words for that kind and check.
 */
test("each of the eight refusals has Python's status and why", async () => {
  const { bell, call } = await rung();
  const planes = door(plane);
  const [bellUntil, callUntil] = [fields(bell)["counts_until"], fields(call)["counts_until"]];

  const told = [
    await refusal(planes.bell(bell.headers, bell.body)),
    await refusal(door().bell(bell.headers, changed(bell))),
    await refusal(door().bell(call.headers, call.body)),
    await refusal(past(bell).bell(bell.headers, bell.body)),
    await refusal(planes.call(call.headers, call.body)),
    await refusal(door().call(call.headers, changed(call))),
    await refusal(door().call(bell.headers, bell.body)),
    await refusal(past(call).call(call.headers, call.body)),
  ];

  assert.deepEqual(told, [
    ["bell", "unsigned", 401, "the bell's bearer token is not one this door lets in"],
    ["bell", "altered", 400, "the bell's `content-digest` is missing or is not its body's"],
    ["bell", "malformed", 400, "the bell has no `hand`"],
    [
      "bell",
      "stale",
      409,
      `an answer to the bell counted until ${String(bellUntil)}, which has passed`,
    ],
    ["call", "unsigned", 401, "the call's bearer token is not one this door lets in"],
    ["call", "altered", 400, "the call's `content-digest` is missing or is not its body's"],
    ["call", "malformed", 400, "the call has no `wake`"],
    [
      "call",
      "stale",
      409,
      `an answer to the call counted until ${String(callUntil)}, which has passed`,
    ],
  ]);
});

/**
 * Headers come as a `Request` holds them or as Node's server does, and a header given twice is
 * joined as HTTP joins it, so two `authorization`s given to the door bear no token it lets in;
 * Node's server itself keeps the first of two `authorization`s.
 *
 * Scenario: the bell munus made, its headers given as a `Headers`; and given with its
 * `authorization` twice, each a bearer token, to a door whose check lets the token `a` in.
 *
 * Expected behavior:
 * - as a `Headers`, the bell passes;
 * - with two `authorization`s, it is refused as a bell, `unsigned`, status 401.
 */
test("headers come as a Headers or a record and a header given twice is joined", async () => {
  const { bell } = await rung();
  const headers = new Headers();
  for (const [name, value] of Object.entries(bell.headers)) {
    headers.set(name, String(value));
  }
  const twice = { ...bell.headers, authorization: ["Bearer a", "Bearer a"] };

  const passed = await door().bell(headers, bell.body);
  const told = await refusal(door((token) => token === "a").bell(twice, bell.body));

  assert.deepEqual(passed, fields(bell));
  assert.deepEqual(told.slice(0, 3), ["bell", "unsigned", 401]);
});

/**
 * A caller's mistake is refused before any check, naming what to mend: a body that is a text,
 * and a clock that gives no finite number; a clock of seconds with a fraction is read as it is.
 *
 * Scenario: the bell munus made, its body given as a text; read by a door whose clock gives
 * `NaN`; and by one whose clock gives the moment it came plus half a second.
 *
 * Expected behavior:
 * - the text is a `TypeError` naming `body` and `request.arrayBuffer()`;
 * - the clock of `NaN` is a `RangeError` naming `now`;
 * - the clock with a fraction reads the bell.
 */
test("a body that is text and a clock of no number are refused before any check", async () => {
  const { bell, moment } = await rung();
  await assert.rejects(
    // @ts-expect-error -- a text, as a caller with no types gives one
    door().bell(bell.headers, text(bell.body)),
    (error) =>
      error instanceof TypeError && /`body`.*request\.arrayBuffer\(\)/su.test(error.message),
  );
  await assert.rejects(
    new Door({ verified: laptop, now: () => Number.NaN }).bell(bell.headers, bell.body),
    (error) => error instanceof RangeError && error.message.startsWith("`now`"),
  );
  const fraction = new Door({ verified: laptop, now: () => moment + 0.5 });
  assert.deepEqual(await fraction.bell(bell.headers, bell.body), fields(bell));
});

/** A request of `rang`, as a server that hands a door a `Request` makes it, `authorization` added where given. */
function requestOf(rang: Rang, authorization?: string): Request {
  const headers = new Headers({ "content-type": "application/json" });
  const digest = rang.headers["content-digest"];
  if (typeof digest === "string") {
    headers.set("content-digest", digest);
  }
  if (authorization !== undefined) {
    headers.set("authorization", authorization);
  }
  return new Request("http://127.0.0.1/bell", {
    method: "POST",
    headers,
    body: new Uint8Array(rang.body),
  });
}

/**
 * The README's door, `tests/consumer/door.ts`, imported as a consumer writes it, the package's
 * name resolved to its sources: letting in `token` alone, its clock reading `moment`.
 */
async function readmeDoor(
  token: string,
  moment: number,
): Promise<(request: Request) => Promise<Response>> {
  const loaded: unknown = await import(new URL("consumer/door.ts", import.meta.url).href);
  const answering: unknown =
    typeof loaded === "object" && loaded !== null ? Reflect.get(loaded, "answering") : undefined;
  if (typeof answering !== "function") {
    throw new TypeError("the README's door exports no `answering`");
  }
  const answer: unknown = Reflect.apply(answering, undefined, [token, () => moment]);
  if (typeof answer !== "function") {
    throw new TypeError("the README's door makes no answer");
  }
  return async (request) => {
    const response: unknown = await Reflect.apply(answer, undefined, [request]);
    if (!(response instanceof Response)) {
      throw new TypeError("the README's door answered no `Response`");
    }
    return response;
  };
}

/**
 * The README's door answers what munus rang as its checks say: what comes with no token is
 * refused, and the bell and the call with the token it lets in are answered.
 *
 * Scenario: the README's door, letting in the token `the-plane` alone, its clock at the moment
 * they came, handed as a `Request` the bell munus made, as it came; then the bell and the call,
 * each with `authorization: Bearer the-plane` added.
 *
 * Expected behavior:
 * - the bell as it came is answered 401;
 * - with the token, the bell is answered 200 `{"reply":"taken"}` and the call 200
 *   `{"reply":"ok"}`, each of the type `application/json`.
 */
test("the readme's door answers what munus rang and refuses a sender it does not let in", async () => {
  const { bell, call, moment } = await rung();
  const answer = await readmeDoor("the-plane", moment);

  const answered = [
    await answer(requestOf(bell)),
    await answer(requestOf(bell, "Bearer the-plane")),
    await answer(requestOf(call, "Bearer the-plane")),
  ];

  assert.deepEqual(
    await Promise.all(
      answered.map(async (one) => [one.status, one.headers.get("content-type"), await one.text()]),
    ),
    [
      [401, "application/json", "{}"],
      [200, "application/json", '{"reply":"taken"}'],
      [200, "application/json", '{"reply":"ok"}'],
    ],
  );
});
