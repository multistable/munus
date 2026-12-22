// SPDX-License-Identifier: Apache-2.0
/**
 * An act's digest and a plan's as the wire computes them: the known answers that every language
 * reproduces, read from the wire's own file; a number written as ECMAScript writes a double; a
 * whole number judged by the wire's rule on the digits `JSON.stringify` writes for it, refused as
 * the wire refuses it or read as the double the wire reads; and, of several numbers the reader
 * refuses, the one it names first named.
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import { canonical, digestOf, digestOfPlan, isValue, sha256 } from "../src/digest.ts";
import type { Fields, Value } from "../src/digest.ts";
import { Refused } from "../src/errors.ts";
import { REASONS } from "../src/reasons.ts";
import type { Act } from "../src/wire/act.ts";

/** `source` read as JSON, which must be a value of it. */
function parsed(source: string): Value {
  const value: unknown = JSON.parse(source);
  if (!isValue(value)) {
    throw new TypeError("JSON's parser gave what is no value of JSON");
  }
  return value;
}

/** Whether `value` is a list, which `Array.isArray` does not tell a readonly one by its type. */
function isList(value: Value | undefined): value is readonly Value[] {
  return Array.isArray(value);
}

/** `value`, which must be an object of JSON. */
function fields(value: Value | undefined): Fields {
  if (typeof value !== "object" || value === null || isList(value)) {
    throw new TypeError("not an object of JSON");
  }
  return value;
}

/** `value`, which must be a list of JSON. */
function list(value: Value | undefined): readonly Value[] {
  if (!isList(value)) {
    throw new TypeError("not a list of JSON");
  }
  return value;
}

/** `value`, which must be a text. */
function text(value: Value | undefined): string {
  if (typeof value !== "string") {
    throw new TypeError("not a text");
  }
  return value;
}

/** The known answers of `crates/wire/fixtures/digests.json`, which every language reproduces. */
const ANSWERS: Fields = fields(
  parsed(
    readFileSync(
      join(import.meta.dirname, "..", "..", "..", "crates", "wire", "fixtures", "digests.json"),
      "utf8",
    ),
  ),
);

/** The group `name` of the known answers, each an object. */
function answers(name: string): readonly Fields[] {
  return list(ANSWERS[name]).map((answer) => fields(answer));
}

/** What a refusal says the wire's reader said of a whole number past ±9007199254740991. */
function past(spelt: string): string {
  return `the number \`${spelt}\` is a whole number past ±9007199254740991, which travels as a string`;
}

/** The hashed form of `value` held as a content, `{"content": …}`. */
function hashed(value: Value): string {
  return canonical({ content: value });
}

/** The refusal that writing `write` gives, which must be one. */
function refusal(write: () => unknown): Refused {
  try {
    write();
  } catch (error) {
    if (error instanceof Refused) {
      return error;
    }
    throw error;
  }
  throw new assert.AssertionError({ message: "nothing was refused" });
}

/** The refusal that the promise `made` makes rejects with, which must be one. */
async function rejection(made: () => Promise<unknown>): Promise<Refused> {
  try {
    await made();
  } catch (error) {
    if (error instanceof Refused) {
      return error;
    }
    throw error;
  }
  throw new assert.AssertionError({ message: "nothing was refused" });
}

/** A sample of the RFC's numbers: its double, and its hashed form, none where JSON cannot hold it. */
interface Sample {
  readonly double: number;
  readonly answer: string | null;
}

/** What the refusal of `value`, held as a content, says the wire's reader said of it. */
function said(value: Value): unknown {
  return refusal(() => hashed(value)).details["said"];
}

/**
 * Every number of RFC 8785's Appendix B that JavaScript can send is written in the hashed form as
 * the wire writes it.
 *
 * Scenario: the 26 doubles of the known answers, by their bits, each held as a content: zero and
 * minus zero, the least and the largest of each sign, 2^53 and its negative, 2^68, the edges where
 * the form turns to an exponent, and a value rounded to even; two of them, not a number and
 * infinity, which JSON cannot hold.
 *
 * Expected behavior:
 * - the answers hold 26 samples;
 * - each of the 22 that JSON holds, but 2^53 and its negative, is written as the answer writes it,
 *   under the key `content`;
 * - 2^53 and its negative, which `JSON.stringify` writes in plain digits that the wire's reader
 *   reads as a whole number past ±9007199254740991, are refused saying so;
 * - not a number and infinity are refused.
 */
test("every number of the rfc's samples that javascript can send is written as the wire writes it", () => {
  const samples = answers("numbers").map((sample): Sample => {
    const answer = sample["hashed"];
    return {
      double: Buffer.from(text(sample["bits"]), "hex").readDoubleBE(0),
      answer: answer === null ? null : text(answer),
    };
  });

  const written = samples.map(({ double, answer }) => {
    if (answer === null || Math.abs(double) === 2 ** 53) {
      return said(double);
    }
    return hashed(double) === `{"content":${answer}}` ? "as answered" : hashed(double);
  });

  assert.equal(samples.length, 26);
  assert.deepEqual(
    written,
    samples.map(({ double, answer }) => {
      if (answer === null) {
        return "expected value";
      }
      return Math.abs(double) === 2 ** 53 ? past(String(double)) : "as answered";
    }),
  );
});

/**
 * RFC 8785's samples of escaping and of the order of keys are written as the wire writes them.
 *
 * Scenario: the known answers' two JSON texts: the RFC's sample of section 3.2.2, whose numbers
 * are spelt loosely and whose string holds escapes of every kind, and its sample of section
 * 3.2.3, whose keys a carriage return, a digit, a C1 control, a Latin letter, the euro sign, an
 * emoji and a Hebrew letter; each read as `JSON.parse` reads it, then held as a content.
 *
 * Expected behavior:
 * - each is written as the answer writes it, under the key `content`.
 */
test("the rfc's samples of escaping and of the order of keys are written as the wire writes them", () => {
  const written = answers("values").map((sample) => hashed(parsed(text(sample["example"]))));

  assert.deepEqual(
    written,
    answers("values").map((sample) => `{"content":${text(sample["hashed"])}}`),
  );
});

/**
 * Every act of the known answers has the digests every language reproduces.
 *
 * Scenario: the known answers' eight acts, each read as `JSON.parse` reads it, with its hashed
 * form and the two digests; among them a content that nests an object and holds
 * 9007199254740991, keys UTF-16 orders otherwise than UTF-8, and the same content with its keys
 * in another order.
 *
 * Expected behavior:
 * - each act's digest is the answer's, which is the digest of the answer's hashed form;
 * - each content's digest is the answer's, and an act with no content has none.
 */
test("every act of the known answers has the digests every language reproduces", async () => {
  const acts = answers("acts").map((answer) => fields(parsed(text(answer["act"]))));

  const computed = await Promise.all(
    acts.map(async (act) => {
      const content = act["content"];
      return [await digestOf(act), content === undefined ? null : await sha256(hashed(content))];
    }),
  );

  assert.deepEqual(
    computed,
    answers("acts").map((answer) => [answer["digest"], answer["content_digest"]]),
  );
  assert.deepEqual(
    await Promise.all(answers("acts").map((answer) => sha256(text(answer["hashed"])))),
    answers("acts").map((answer) => answer["digest"]),
  );
});

/**
 * Every plan of the known answers has the digest every language reproduces, computed from its
 * form alone.
 *
 * Scenario: the known answers' four plans, with their hashed forms and digests: a plan to three
 * seats, the same with its seats in another order, one that states nothing, and one to a seat
 * whose name is not ASCII.
 *
 * Expected behavior:
 * - each plan's digest is the answer's, which is the digest of the answer's hashed form, so that
 *   the two plans whose seats differ in order differ.
 */
test("every plan of the known answers has the digest every language reproduces", async () => {
  const digests = await Promise.all(
    answers("plans").map((answer) => digestOfPlan(answer["plan"] ?? null)),
  );

  assert.deepEqual(
    digests,
    answers("plans").map((answer) => answer["digest"]),
  );
  assert.deepEqual(
    await Promise.all(answers("plans").map((answer) => sha256(text(answer["hashed"])))),
    digests,
  );
  assert.notEqual(digests[0], digests[1]);
});

/**
 * Every selection of the known answers has the hashed form and the digest every language
 * reproduces.
 *
 * Scenario: the known answers' four selections, each held under the key `selection`.
 *
 * Expected behavior:
 * - each is written as the answer's hashed form, and that form's digest is the answer's.
 */
test("every selection of the known answers has the hashed form every language reproduces", async () => {
  const forms = answers("selections").map((answer) =>
    canonical({ selection: answer["selection"] ?? null }),
  );

  assert.deepEqual(
    forms,
    answers("selections").map((answer) => answer["hashed"]),
  );
  assert.deepEqual(
    await Promise.all(forms.map((form) => sha256(form))),
    answers("selections").map((answer) => answer["digest"]),
  );
});

/**
 * An act's id, whether it asks for a wake, and what it is made under are left out of its hashed
 * form, and its content is held there by the content's digest.
 *
 * Scenario: ana's send to bo of a content; the same send under another id, asking for a wake, made
 * under a hold; and the hashed form written by hand, its content replaced by its digest.
 *
 * Expected behavior:
 * - the two sends have one digest, the digest of the hashed form written by hand.
 */
test("an act's id, wake and hold are left out of its hashed form, and its content is its digest", async () => {
  const send = {
    id: "a1",
    act: "send",
    as: { seat: "agent/ana" },
    declared: ["agent/bo"],
    content: { n: 1 },
  };
  const again = { ...send, id: "a2", wake: true, under: { hold: "h1" } };
  const form = canonical({
    act: {
      act: "send",
      as: { seat: "agent/ana" },
      declared: ["agent/bo"],
      content_digest: await sha256(canonical({ content: { n: 1 } })),
    },
  });

  const digests = [await digestOf(send), await digestOf(again)];

  assert.deepEqual(digests, [await sha256(form), await sha256(form)]);
});

/**
 * A double is written as ECMAScript writes it.
 *
 * Scenario: doubles held as a content: 0.00001 and 0.00000025, below 10^-6, where ECMAScript
 * writes them in decimal or with an exponent of no padding; minus zero; 10^21 and 10^-7, where
 * the form turns to an exponent; and 1, 0.5 and 1e22.
 *
 * Expected behavior:
 * - each is written as ECMAScript writes it: `0.00001`, `2.5e-7`, `0`, `1e+21`, `1e-7`, `1`, `0.5`
 *   and `1e+22`.
 */
test("a double is written as ecmascript writes it", () => {
  const doubles = [1e-5, 2.5e-7, -0, 1e21, 1e-7, 1, 0.5, 1e22];

  const written = doubles.map((double) => hashed(double));

  assert.deepEqual(
    written,
    ["0.00001", "2.5e-7", "0", "1e+21", "1e-7", "1", "0.5", "1e+22"].map(
      (form) => `{"content":${form}}`,
    ),
  );
});

/**
 * A whole number of 64 bits past ±9007199254740991 is refused, as the wire's reader refuses it,
 * judged on the digits `JSON.stringify` writes for it.
 *
 * Scenario: whole numbers held as a content, each alone, nested in a list and in an object: 2^53
 * and its negative; the largest double below 2^64, written `18446744073709550000`; 10^19; the
 * double just above -2^63, written `-9223372036854775000`; and 28073824637542850, a double past
 * 2^53 that Python sends as a float but `JSON.stringify` writes in plain digits; and 2^53 - 1 and
 * its negative, the last within the limit.
 *
 * Expected behavior:
 * - each past the limit, alone or nested, is refused `malformed`, of the registry's code, message
 *   and fix and no status, saying what the wire's reader says of the digits written for it;
 * - those within the limit are written as themselves.
 */
test("a whole number of 64 bits past the limit is refused as the wire refuses it", () => {
  const wholes = [2 ** 53, -(2 ** 53), 2 ** 64 - 2048, 1e19, -(2 ** 63) + 1024, 28073824637542850];
  const malformed = REASONS["malformed"];

  const refusals = wholes.flatMap((whole) =>
    [whole, [whole], { count: [1, whole] }].map((held: Value) => {
      const refused = refusal(() => hashed(held));
      return [refused.code, refused.message, refused.fix, refused.status, refused.details["said"]];
    }),
  );

  assert.deepEqual(
    refusals,
    wholes.flatMap((whole) =>
      [1, 2, 3].map(() => [
        malformed?.code,
        `malformed: ${malformed?.message} ${malformed?.fix}`,
        malformed?.fix,
        undefined,
        past(String(whole)),
      ]),
    ),
  );
  assert.deepEqual(
    ["9007199254740992", "18446744073709550000", "10000000000000000000", "-9223372036854775000"],
    [2 ** 53, 2 ** 64 - 2048, 1e19, -(2 ** 63) + 1024].map(String),
  );
  assert.equal(
    hashed([2 ** 53 - 1, -(2 ** 53 - 1)]),
    '{"content":[9007199254740991,-9007199254740991]}',
  );
});

/**
 * A whole number written past 64 bits is hashed as the double the wire's reader reads.
 *
 * Scenario: 2^64, and 2^64 + 1, which is the same double; and -2^63, which `JSON.stringify`
 * writes `-9223372036854776000`, past 64 bits; each held as a content.
 *
 * Expected behavior:
 * - 2^64 and 2^64 + 1 are both written `18446744073709552000`, and -2^63 `-9223372036854776000`.
 */
test("a whole number written past 64 bits is hashed as the double the wire reads", () => {
  const written = [2 ** 64, 2 ** 64 + 1, -(2 ** 63)].map((whole) => hashed(whole));

  assert.deepEqual(written, [
    '{"content":18446744073709552000}',
    '{"content":18446744073709552000}',
    '{"content":-9223372036854776000}',
  ]);
});

/**
 * A number that JSON cannot hold is refused, saying what the reader says of how Python's `json`
 * writes it, as the Python client says.
 *
 * Scenario: not a number, infinity and minus infinity held as a content, which `JSON.stringify`
 * would write `null`.
 *
 * Expected behavior:
 * - each is refused `malformed`, saying `expected value`, `expected value` and `invalid number`.
 */
test("a number that json cannot hold is refused as the wire refuses it", () => {
  const spoken = [Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY].map((held) =>
    said(held),
  );

  assert.deepEqual(spoken, ["expected value", "expected value", "invalid number"]);
});

/**
 * Of several numbers the wire's reader refuses in an act, the client names the one the reader
 * names first, as it reads the act in the order `JSON.stringify` writes it.
 *
 * Scenario: ana's sends to bo, each holding two numbers the reader refuses: a content whose keys
 * are `b` then `a`, holding 2^60 then 2^61, which UTF-16 orders the other way; a content holding
 * 2^60 then not a number; a content holding 2^60 beside a pair that states 2^62; a content
 * holding infinity beside that pair; a content holding 2^60 beside a pair that states not a
 * number, given before the pair, then after it; and the first two contents, each held alone.
 *
 * Expected behavior:
 * - the acts' digests are refused, saying what the reader says of 2^60, in the text's order of keys;
 *   `expected value`, since what the parser refuses comes before a whole number is judged; 2^60,
 *   a content's whole number judged before what the act states; `expected value`, for infinity;
 *   2^60, the content judged once read, before the parser meets the pair after it; and `expected
 *   value`, the pair met before the content;
 * - each content held alone names what the reader says of it: 2^60, then `expected value`.
 */
test("of several numbers the reader refuses, the one it names first is named", async () => {
  const sixty = past(String(2 ** 60));
  const keyed = { b: 2 ** 60, a: 2 ** 61 };
  const unparsed = [2 ** 60, Number.NaN];
  const as = { seat: "agent/ana" };
  const sends: readonly (readonly [Fields, string])[] = [
    [{ id: "a1", act: "send", as, declared: ["agent/bo"], content: keyed }, sixty],
    [{ id: "a1", act: "send", as, declared: ["agent/bo"], content: unparsed }, "expected value"],
    [
      {
        id: "a1",
        act: "send",
        as,
        declared: ["agent/bo", ["n", 2 ** 62]],
        content: { n: 2 ** 60 },
      },
      sixty,
    ],
    [
      {
        id: "a1",
        act: "send",
        as,
        declared: ["agent/bo", ["n", 2 ** 62]],
        content: { n: Number.POSITIVE_INFINITY },
      },
      "expected value",
    ],
    [
      {
        id: "a1",
        act: "send",
        as,
        content: { n: 2 ** 60 },
        declared: ["agent/bo", ["n", Number.NaN]],
      },
      sixty,
    ],
    [
      {
        id: "a1",
        act: "send",
        as,
        declared: ["agent/bo", ["n", Number.NaN]],
        content: { n: 2 ** 60 },
      },
      "expected value",
    ],
  ];

  const named = await Promise.all(
    sends.map(async ([act]) => (await rejection(() => digestOf(act))).details["said"]),
  );

  assert.deepEqual(
    named,
    sends.map(([, words]) => words),
  );
  assert.deepEqual([said(keyed), said(unparsed)], [sixty, "expected value"]);
});

/** ana's send to bo, `held` in an open arm of what it states, which the wire's types type `unknown`. */
function holding(held: unknown): Act {
  return {
    id: "a1",
    act: "send",
    as: { seat: "agent/ana" },
    declared: ["agent/bo"],
    capacity: { held },
  };
}

/**
 * What the digest makes of `act`: refused with `TypeError`; or its digest, which is that of what
 * `JSON.stringify` sends for it, read back; or a digest of something else, which no act may have.
 */
async function sent(act: Act): Promise<string> {
  let digest: string;
  try {
    digest = await digestOf(act);
  } catch (error) {
    if (error instanceof TypeError) {
      return "refused";
    }
    throw error;
  }
  const back = fields(parsed(JSON.stringify(act)));
  return digest === (await digestOf(back)) ? "as sent" : `hashed otherwise than sent: ${digest}`;
}

/**
 * Of a value that `JSON.stringify` sends otherwise than it holds it, the digest either is that of
 * what is sent or refuses it with `TypeError`, never hashing something else.
 *
 * Scenario: ana's send to bo holding, in an open arm of the wire's types, each value of the table:
 * a `Date`; an instance of a class with a `toJSON`, and of one without, an `Error`; a `Map`; a boxed number; a list
 * with a hole; a list holding `undefined`; a list with a `toJSON` of its own; an object with no
 * prototype; an object with a getter; an object with a text key named `toJSON` holding a text; a
 * text, and a key, holding a lone surrogate; a bigint; a function; an object whose every read,
 * through a `Proxy`, gives a `Date`, where its field holds `1`; an object that holds itself; and
 * one object held twice side by side, which `JSON.stringify` sends twice.
 *
 * Expected behavior:
 * - each act's digest is refused with `TypeError`, or is the digest of the act `JSON.stringify`
 *   sends, read back;
 * - the object held twice side by side is hashed as it is sent.
 */
test("a value json sends otherwise than it holds is refused, or hashed as it is sent", async () => {
  class Stamped {
    readonly at = 1;
    toJSON(): string {
      return "stamped";
    }
  }
  const holed: number[] = [];
  holed[0] = 1;
  holed[2] = 2;
  const itself: Record<string, unknown> = { a: 1 };
  itself["self"] = itself;
  const twice = { a: 1 };
  const table: Record<string, unknown> = {
    "a date": new Date(0),
    "an instance of a class with toJSON": new Stamped(),
    "an instance of a class without, an error": new Error("e"),
    "a map": new Map([["a", 1]]),
    "a boxed number": new Object(1),
    "a list with a hole": holed,
    "a list holding undefined": [1, undefined, 2],
    "a list with its own toJSON": Object.assign([1, 2], { toJSON: (): string => "list" }),
    "an object with no prototype": { __proto__: null, a: 1 },
    "an object with a getter": {
      get a(): number {
        return 1;
      },
    },
    "a text key named toJSON": { toJSON: "text" },
    "a text with a lone surrogate": "a\uD800b",
    "a key with a lone surrogate": { "\uDC00": 1 },
    "a bigint": 1n,
    "a function": (): number => 1,
    "an object whose reads give a date": new Proxy({ a: 1 }, { get: (): Date => new Date(0) }),
    "a value that holds itself": itself,
    "a value held twice side by side": { one: twice, other: twice },
  };

  const outcomes = await Promise.all(
    Object.entries(table).map(async ([name, held]: readonly [string, unknown]) => [
      name,
      await sent(holding(held)),
    ]),
  );

  assert.deepEqual(
    outcomes.filter(
      ([, outcome]: readonly string[]) => outcome !== "refused" && outcome !== "as sent",
    ),
    [],
  );
  assert.equal(
    outcomes.find(([name]: readonly string[]) => name === "a value held twice side by side")?.[1],
    "as sent",
  );
});

/**
 * A value that holds itself has no digest: it raises `TypeError`, naming where it is met again
 * and where it was met first, never overflowing the stack.
 *
 * Scenario: ana's send to bo whose `capacity` holds `held`, an object whose field `self` holds
 * that object.
 *
 * Expected behavior:
 * - its digest is refused with `TypeError`, whose message names `act.capacity.held.self` and
 *   `act.capacity.held`.
 */
test("a value that holds itself has no digest, naming where it is met again", async () => {
  const held: Record<string, unknown> = {};
  held["self"] = held;

  const refused = digestOf(holding(held));

  await assert.rejects(refused, (error: unknown) => {
    assert.ok(error instanceof TypeError);
    assert.match(
      error.message,
      /^`act\.capacity\.held\.self` has no digest: .*`act\.capacity\.held`/u,
    );
    return true;
  });
});

/**
 * An act typed as the wire's types type it, holding a `Date` in an open arm, which the compiler
 * admits, has no digest: it is refused with `TypeError`, naming where it is.
 *
 * Scenario: ana's send to bo, typed `Act`, whose `capacity` holds `{ lock: new Date(0) }`.
 *
 * Expected behavior:
 * - its digest is refused with `TypeError`, whose message names `act.capacity.lock`.
 */
test("an act holding a date in an open arm has no digest", async () => {
  const act: Act = {
    id: "a1",
    act: "send",
    as: { seat: "agent/ana" },
    declared: ["agent/bo"],
    capacity: { lock: new Date(0) },
  };

  const refused = digestOf(act);

  await assert.rejects(refused, (error: unknown) => {
    assert.ok(error instanceof TypeError);
    assert.match(error.message, /`act\.capacity\.lock`/u);
    return true;
  });
});

/**
 * A text or a key that is not well formed, holding a lone surrogate, has no digest: it raises
 * `TypeError` naming where it is, never the wire's refusal, whose words for it are the reader's.
 *
 * Scenario: ana's send to bo holding, in an open arm, a text with a lone high surrogate, and then
 * an object whose key is a lone low surrogate.
 *
 * Expected behavior:
 * - each digest is refused with `TypeError`, whose message names `act.capacity.held`, the text's
 *   place, then that place and the key as `JSON.stringify` escapes it, `["\udc00"]`.
 */
test("a text or a key that is not well formed has no digest", async () => {
  const held: readonly unknown[] = ["a\uD800b", { "\uDC00": 1 }];

  const named = await Promise.all(
    held.map(async (value: unknown) => {
      try {
        await digestOf(holding(value));
      } catch (error) {
        return error instanceof TypeError ? error.message.split(" has no digest")[0] : error;
      }
      return "hashed";
    }),
  );

  assert.deepEqual(named, ["`act.capacity.held`", '`act.capacity.held["\\udc00"]`']);
});

/**
 * Of a whole number past the limit in what the act states and one in a field before it, the one
 * the act states is named, as Python's client names it: the reader judges what the act states
 * once it has read the whole act, before the hashed form is written.
 *
 * Scenario: ana's send to bo with no content, whose `capacity`, before what it states, holds 2^61
 * in an open arm, and which states `["n", 2^62]`.
 *
 * Expected behavior:
 * - the digest is refused `malformed`, saying what the reader says of 2^62, as Python's
 *   `digest.of` says of the same act.
 */
test("a number past the limit in what the act states is named before one in a field before it", async () => {
  const act: Act = {
    id: "a1",
    act: "send",
    as: { seat: "agent/ana" },
    capacity: { held: 2 ** 61 },
    declared: ["agent/bo", ["n", 2 ** 62]],
  };

  const refused = await rejection(() => digestOf(act));

  assert.equal(refused.details["said"], past(String(2 ** 62)));
});

/**
 * The digest is of the value as it was when it was asked: the value is read once, before the
 * digest awaits anything, so a change made on the next line is not in it.
 *
 * Scenario: the digest of an act whose content and capacity are objects is asked, and on the next
 * line both are changed; then the digest of a plan is asked, and its form changed on the next line;
 * each is compared with the digest of an untouched copy of the first state.
 *
 * Expected behavior:
 * - each answers the digest of the value as it was when asked.
 */
test("a digest is of the value as it was asked, whatever changes after", async () => {
  const content = { text: "first" };
  const capacity = { lock: 1 };
  const act = {
    id: "c-1",
    act: "send",
    as: { seat: "agent/ana" },
    declared: ["agent/bo"],
    content,
    capacity,
  };
  const form = { steps: ["one"] };

  const asked = digestOf(act);
  content.text = "second";
  capacity.lock = 2;
  const plan = digestOfPlan(form);
  form.steps.push("two");

  const first = { ...act, content: { text: "first" }, capacity: { lock: 1 } };
  assert.equal(await asked, await digestOf(first));
  assert.equal(await plan, await digestOfPlan({ steps: ["one"] }));
});

/**
 * An act that is not an object has no digest: it is refused with `TypeError`, naming what was
 * given and that an act is an object, as the digest's other refusals say what they found.
 *
 * Scenario: the digest of a list, a text, a number, a boolean and `null`, each given as an act.
 *
 * Expected behavior:
 * - each is refused, saying `act` has no digest, what it is, and that an act is an object.
 */
test("an act that is not an object has no digest, naming what it is", async () => {
  const given: readonly unknown[] = [[1, 2], "send", 1, true, null];

  const refusals = await Promise.all(
    given.map(async (act) => {
      try {
        // @ts-expect-error -- an act that is not an object, as a caller without types may give one (TS2345)
        await digestOf(act);
        return "hashed";
      } catch (error) {
        return error instanceof TypeError ? error.message : String(error);
      }
    }),
  );

  assert.deepEqual(refusals, [
    "`act` has no digest: it is a list, and an act is an object.",
    "`act` has no digest: it is a text, and an act is an object.",
    "`act` has no digest: it is a number, and an act is an object.",
    "`act` has no digest: it is a boolean, and an act is an object.",
    "`act` has no digest: it is `null`, and an act is an object.",
  ]);
});
