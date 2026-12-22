// SPDX-License-Identifier: Apache-2.0
/**
 * An act's digest, to which its id is bound (§9, clause 3), as the wire computes it: the SHA-256
 * of the act's hashed form, `{"act": …}` holding every field of the act but its id and whether a
 * send asks for a wake, as the reference model's send digest leaves it out, its content replaced by
 * `content_digest`, the SHA-256 of `{"content": …}`, each in the canonical JSON of RFC 8785. A
 * receipt names the digest of the act it records, so the client knows its own act's receipt by it.
 *
 * A number is hashed as the wire's reader reads it in the JSON the client sends, which
 * `JSON.stringify` writes, then written as ECMAScript writes a double. A whole number below 10^21
 * is written in plain digits, which the reader reads as a whole number: within ±9007199254740991
 * it is itself, and past 64 bits the nearest double; one of 64 bits past ±9007199254740991, which a
 * double cannot tell from its neighbours, has no digest. Python sends such a double, 2^53 say, as
 * a float; JavaScript's one kind of number cannot. A number JSON cannot hold has none either.
 * Either raises the refusal the wire gives the act, `malformed`. Of several, it names the one the
 * reader names, judging them in the reader's order: the act in the order `JSON.stringify` writes
 * it, a number the parser refuses where it is met, the content's whole numbers once the content is
 * read, and those of what the act states once the whole act is read. Nothing was sent, so the
 * refusal has no status; its page is its reason's. A key whose value is `undefined`, which
 * `JSON.stringify` leaves out, is left out here too.
 */

import { Refused } from "./errors.ts";
import { REASONS } from "./reasons.ts";
import type { Registered } from "./reasons.ts";
import type { Act } from "./wire/act.ts";

/** A value of JSON as the digest reads it, never changing it; a key of `undefined` is none. */
export type Value = null | boolean | number | string | readonly Value[] | Fields;

/** An object of JSON as the digest reads it, an act's fields say; a key of `undefined` is none. */
export type Fields = { readonly [key: string]: Value | undefined };

/** The largest whole number that a free value holds as a JSON number: 2^53 − 1. */
const LARGEST = 2n ** 53n - 1n;

/** The least whole number that the wire's reader reads as one, of 64 bits signed: −2^63. */
const LEAST = -(2n ** 63n);

/** The first whole number past those the wire's reader reads as one, of 64 bits unsigned: 2^64. */
const PAST = 2n ** 64n;

/** The least whole number that `JSON.stringify` writes with an exponent, not in plain digits. */
const EXPONENT = 1e21;

/** The base of each reason's permanent address, as the wire's problem names it. */
const PAGES = "https://w3id.org/munus/reasons/";

/** The fields of an act that its hashed form leaves out. */
const UNHASHED: ReadonlySet<string> = new Set(["id", "content", "wake", "under"]);

/** The registry's `malformed`, the refusal the wire gives an act whose reader refuses a number. */
const MALFORMED: Registered = REASONS["malformed"] ?? unregistered("malformed");

/** Stops where the registry holds no reason `name`, which the generated files would. */
function unregistered(name: string): never {
  throw new Error(
    `The registry holds no reason \`${name}\`: run \`node gen.ts\` in \`sdk/typescript\`.`,
  );
}

/**
 * `value` in the canonical JSON of RFC 8785: keys in the order of their UTF-16 code units, no
 * space, a number as ECMAScript writes it. Throws `Refused` (`malformed`) for a number that the
 * wire's reader refuses, the one it names of `value` read alone, as a content is (`judge`).
 */
export function canonical(value: Value): string {
  judge(value);
  return written(value);
}

/** `value` in the canonical JSON of RFC 8785, the first number the reader refuses refused. */
function written(value: Value): string {
  if (value === null || typeof value === "boolean" || typeof value === "string") {
    return JSON.stringify(value);
  }
  if (typeof value === "number") {
    return number(value);
  }
  if (isList(value)) {
    return `[${value.map((item) => written(item)).join(",")}]`;
  }
  const fields = present(value).toSorted(([one], [other]) => (one < other ? -1 : 1));
  return `{${fields.map(([key, item]) => `${JSON.stringify(key)}:${written(item)}`).join(",")}}`;
}

/** Whether `value` is a list, which `Array.isArray` does not tell a readonly one by its type. */
function isList(value: Value): value is readonly Value[] {
  return Array.isArray(value);
}

/**
 * The keys of `value` and their values, in the order `JSON.stringify` writes them, each of
 * `undefined` left out. Throws `TypeError` for a value that JSON has no form of.
 */
function present(value: object): (readonly [string, Value])[] {
  const kept: (readonly [string, Value])[] = [];
  for (const key of Object.keys(value)) {
    const item: unknown = Reflect.get(value, key);
    if (item === undefined) {
      continue;
    }
    if (!isValue(item)) {
      throw new TypeError(`The value of \`${key}\` has no form in JSON.`);
    }
    kept.push([key, item]);
  }
  return kept;
}

/** Whether `value` is a value of JSON, at every depth; a key of `undefined` is none. */
export function isValue(value: unknown): value is Value {
  if (value === null || ["boolean", "number", "string"].includes(typeof value)) {
    return true;
  }
  if (Array.isArray(value)) {
    return value.every((item: unknown) => isValue(item));
  }
  if (typeof value !== "object") {
    return false;
  }
  return Object.keys(value).every((key) => {
    const item: unknown = Reflect.get(value, key);
    return item === undefined || isValue(item);
  });
}

/**
 * The number `value` as the wire's reader reads it and the hashed form writes it. Throws for one
 * JSON cannot hold, saying what the reader says of how Python's `json` writes it, and for a whole
 * number written in plain digits that the reader reads as one of 64 bits past ±9007199254740991.
 */
function number(value: number): string {
  if (!Number.isFinite(value)) {
    // What the reader says of `NaN`, `Infinity` and `-Infinity`, as Python's `json` writes them.
    throw refusal(value < 0 ? "invalid number" : "expected value");
  }
  const spelt = String(value);
  const read = whole(value);
  if (read === undefined || (-LARGEST <= read && read <= LARGEST) || read < LEAST || read >= PAST) {
    return spelt;
  }
  throw refusal(
    `the number \`${spelt}\` is a whole number past ±9007199254740991, which travels as a string`,
  );
}

/** The whole number the reader reads where `JSON.stringify` writes `value` in plain digits. */
function whole(value: number): bigint | undefined {
  return Number.isInteger(value) && Math.abs(value) < EXPONENT ? BigInt(String(value)) : undefined;
}

/**
 * Throws the refusal the wire gives `act`, where its reader refuses a number of it, naming the one
 * the reader names: it reads the act in the order `JSON.stringify` writes it, refusing a number
 * the parser refuses where it meets it, and judges the whole numbers of the content once it has
 * read the content, and those of what the act states once it has read the whole act.
 */
function judged(fields: readonly (readonly [string, Value])[]): void {
  for (const [key, value] of fields) {
    parsed(value);
    if (key === "content") {
      limited(value);
    }
  }
  limited(fields.find(([key]) => key === "declared")?.[1] ?? []);
}

/** Throws the refusal the wire gives `value`, read alone as a content is. */
function judge(value: Value): void {
  parsed(value);
  limited(value);
}

/** Throws what the reader says of the first number of `value` that its parser refuses. */
function parsed(value: Value): void {
  for (const held of numbers(value)) {
    if (!Number.isFinite(held)) {
      number(held);
    }
  }
}

/** Throws what the reader says of the first whole number of 64 bits of `value` past the limit. */
function limited(value: Value): void {
  for (const held of numbers(value)) {
    const read = whole(held);
    if (read !== undefined && LEAST <= read && read < PAST) {
      number(held);
    }
  }
}

/** Each number `value` holds, in the order `JSON.stringify` writes it. */
function* numbers(value: Value): Generator<number> {
  if (typeof value === "number") {
    yield value;
  } else if (isList(value)) {
    for (const item of value) {
      yield* numbers(item);
    }
  } else if (value !== null && typeof value === "object") {
    for (const [, item] of present(value)) {
      yield* numbers(item);
    }
  }
}

/** The refusal the wire gives an act whose reader says `said` of it, without the place in the line. */
function refusal(said: string): Refused {
  return new Refused({
    type: PAGES + "malformed",
    title: MALFORMED.message,
    code: MALFORMED.code,
    reason: "malformed",
    details: { said },
    fix: MALFORMED.fix,
  });
}

/** The digest of `text`, as the wire writes one: `sha256:` and 64 hexadecimal digits. */
export async function sha256(text: string): Promise<string> {
  const bytes = new Uint8Array(
    await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text)),
  );
  return `sha256:${Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("")}`;
}

/**
 * The digest of `act`, an act as the wire spells it: its type, or its fields as JSON gives them.
 * Rejects with `Refused` (`malformed`) where the act holds a number that the wire's reader
 * refuses, the one it names (`judged`), and with `TypeError` where a field has no form in JSON.
 */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the wire's act as JSON gives it, whose open names the rule reads as mutable
export async function digestOf(act: Act | Fields): Promise<string> {
  const fields = present(act);
  judged(fields);
  const hashed = new Map(fields.filter(([key]) => !UNHASHED.has(key)));
  const content = fields.find(([key]) => key === "content");
  if (content !== undefined) {
    hashed.set("content_digest", await sha256(canonical({ content: content[1] })));
  }
  return sha256(canonical({ act: Object.fromEntries(hashed) }));
}

/**
 * The digest of a plan whose form is `form`, as a read of its gated act shows it (§5): the digest
 * an `apply` of that plan names.
 */
export async function digestOfPlan(form: Value): Promise<string> {
  const hashed = canonical({ plan: form });
  const digest = await sha256(hashed);
  return digest;
}
