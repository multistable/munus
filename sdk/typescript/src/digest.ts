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
 *
 * The digest takes a value only where its canonical form is that of what `JSON.stringify` sends
 * for it, read back, and whose texts are well formed (`valued`): any other, a `Date`, a list with
 * a hole, an instance of a class, a lone surrogate, a value that holds itself, has no digest, and
 * raises `TypeError` naming where it is, before anything is hashed. An object whose reads differ
 * from one read to the next, as a `Proxy`'s may, cannot be held to that: it is refused where a
 * read gives what is no value, and one whose every read gives a value is hashed as one of them.
 * Numbers alone raise the wire's refusal.
 */

import { Refused } from "./errors.ts";
import type { Json } from "./json.ts";
import { REASONS } from "./reasons.ts";
import type { Act } from "./wire/act.ts";
import type { Problem, Reason } from "./wire/problem.ts";
import type { Plan } from "./wire/receipt.ts";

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

/** Stops where the registry holds no reason `name`, which the generated files would. */
function unregistered(name: string): never {
  throw new Error(
    `The registry holds no reason \`${name}\`: run \`node gen.ts\` in \`sdk/typescript\`.`,
  );
}

/**
 * `value` in the canonical JSON of RFC 8785: keys in the order of their UTF-16 code units, no
 * space, a number as ECMAScript writes it. Throws `TypeError` for what is no value (`valued`), and
 * `Refused` (`malformed`) for a number that the wire's reader refuses, the one it names of `value`
 * read alone, as a content is (`judge`).
 */
export function canonical(value: Value): string {
  return canonicalAt(value, "value");
}

/** `value`, found at `at`, in the canonical JSON of RFC 8785, as `canonical` writes it. */
function canonicalAt(value: Value, at: string): string {
  valued(value, at);
  judge(value, at);
  return written(value, at);
}

/** `value`, found at `at`, in the canonical JSON of RFC 8785. */
function written(value: Value, at: string): string {
  if (value === null || typeof value === "boolean" || typeof value === "string") {
    return JSON.stringify(value);
  }
  if (typeof value === "number") {
    return number(value);
  }
  if (isList(value)) {
    return `[${items(value, at)
      .map((item, index) => written(item, `${at}[${index}]`))
      .join(",")}]`;
  }
  const fields = present(value, at).toSorted(([one], [other]) => (one < other ? -1 : 1));
  const pairs = fields.map(
    ([key, item]) => `${JSON.stringify(key)}:${written(item, `${at}.${key}`)}`,
  );
  return `{${pairs.join(",")}}`;
}

/** Whether `value` is a list, which `Array.isArray` does not tell a readonly one by its type. */
function isList(value: Value): value is readonly Value[] {
  return Array.isArray(value);
}

/**
 * The keys of `value`, an object found at `at`, and their values as `JSON.stringify` reads them,
 * in the order it writes them, each of `undefined` left out. Throws `TypeError` where a read gives
 * what is no value (`valued`), though the field held one when it was judged.
 */
function present(value: object, at: string): (readonly [string, Value])[] {
  const kept: (readonly [string, Value])[] = [];
  for (const key of Object.keys(value)) {
    const item: unknown = Reflect.get(value, key);
    if (item !== undefined) {
      valued(item, `${at}.${key}`);
      kept.push([key, item]);
    }
  }
  return kept;
}

/**
 * The items of `value`, a list found at `at`, as `JSON.stringify` reads them. Throws `TypeError`
 * where a read gives what is no value (`valued`), though the item held one when it was judged.
 */
function items(value: readonly Value[], at: string): Value[] {
  return Array.from({ length: value.length }, (_, index) => {
    const item: unknown = Reflect.get(value, index);
    valued(item, `${at}[${index}]`);
    return item;
  });
}

/** Whether `value` is a value of JSON as the digest takes one (`valued`). */
export function isValue(value: unknown): value is Value {
  try {
    valued(value, "value");
  } catch (error) {
    if (error instanceof TypeError) {
      return false;
    }
    throw error;
  }
  return true;
}

/**
 * Throws `TypeError` where `value`, found at `at`, is no value of JSON as the digest takes one,
 * whose canonical form is that of what `JSON.stringify` sends for it, read back. A value is `null`,
 * a boolean, a number or a well-formed text, holding no lone surrogate, which the wire's reader
 * refuses; a list, an `Array` with no hole, each item a value; or a plain
 * object, of a literal or with no prototype, each own enumerable key well formed and holding a
 * value, or
 * `undefined`, which is left out as `JSON.stringify` leaves it. Neither a list nor an object has a
 * `toJSON` that `JSON.stringify` would call, nor a field read by a getter, nor holds itself: `on`
 * holds the lists and objects on the path to `value`, each with where it was met, so that one held
 * twice side by side, which `JSON.stringify` sends twice, is still a value.
 */
function valued(
  value: unknown,
  at: string,
  on: readonly (readonly [unknown, string])[] = [],
): asserts value is Value {
  if (typeof value === "string" && !value.isWellFormed()) {
    throw unsent(at, "a text that is not well formed, holding a lone surrogate");
  }
  if (["boolean", "number", "string"].includes(typeof value) || value === null) {
    return;
  }
  if (typeof value !== "object") {
    const what = value === undefined ? "`undefined`" : `a ${typeof value}`;
    throw unsent(at, `${what}, which JSON leaves out or cannot send`);
  }
  const first = on.find(([held]) => held === value)?.[1];
  if (first !== undefined) {
    throw unsent(at, `\`${first}\` again, a value that holds itself, which JSON cannot send`);
  }
  if (typeof Reflect.get(value, "toJSON") === "function") {
    throw unsent(at, "an object with a `toJSON`, which `JSON.stringify` calls");
  }
  const path = [...on, [value, at] as const];
  if (Array.isArray(value)) {
    for (let index = 0; index < value.length; index += 1) {
      valued(field(value, String(index), `${at}[${index}]`), `${at}[${index}]`, path);
    }
    return;
  }
  const prototype: unknown = Object.getPrototypeOf(value);
  if (prototype !== Object.prototype && prototype !== null) {
    throw unsent(at, "an instance of a class, not a plain object, which JSON sends as it chooses");
  }
  for (const key of Object.keys(value)) {
    if (!key.isWellFormed()) {
      throw unsent(`${at}[${JSON.stringify(key)}]`, "a key that is not well formed");
    }
    const item = field(value, key, `${at}.${key}`);
    if (item !== undefined) {
      valued(item, `${at}.${key}`, path);
    }
  }
}

/** The value of `value`'s own field `key`, found at `at`, which must be one of data. */
function field(value: object, key: string, at: string): unknown {
  const held = Object.getOwnPropertyDescriptor(value, key);
  if (held === undefined) {
    throw unsent(at, "a hole in a list, which `JSON.stringify` sends as `null`");
  }
  if (!("value" in held)) {
    throw unsent(at, "a field read by a getter, which may give each reader another value");
  }
  const item: unknown = held.value;
  return item;
}

/** The error for what is found at `at`, `what`, which has no digest. */
function unsent(at: string, what: string): TypeError {
  return new TypeError(`\`${at}\` has no digest: it is ${what}.`);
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
    parsed(value, `act.${key}`);
    if (key === "content") {
      limited(value, "act.content");
    }
  }
  limited(fields.find(([key]) => key === "declared")?.[1] ?? [], "act.declared");
}

/** Throws the refusal the wire gives `value`, found at `at`, read alone as a content is. */
function judge(value: Value, at: string): void {
  parsed(value, at);
  limited(value, at);
}

/** Throws what the reader says of the first number of `value`, at `at`, that its parser refuses. */
function parsed(value: Value, at: string): void {
  for (const held of numbers(value, at)) {
    if (!Number.isFinite(held)) {
      number(held);
    }
  }
}

/**
 * Throws what the reader says of the first whole number of 64 bits of `value`, at `at`, past the
 * limit.
 */
function limited(value: Value, at: string): void {
  for (const held of numbers(value, at)) {
    const read = whole(held);
    if (read !== undefined && LEAST <= read && read < PAST) {
      number(held);
    }
  }
}

/** Each number `value`, found at `at`, holds, in the order `JSON.stringify` writes it. */
function* numbers(value: Value, at: string): Generator<number> {
  if (typeof value === "number") {
    yield value;
  } else if (isList(value)) {
    for (const [index, item] of items(value, at).entries()) {
      yield* numbers(item, `${at}[${index}]`);
    }
  } else if (value !== null && typeof value === "object") {
    for (const [key, item] of present(value, at)) {
      yield* numbers(item, `${at}.${key}`);
    }
  }
}

/** The refusal the wire gives an act whose reader says `said` of it, without the place in the line. */
function refusal(said: string): Refused {
  return new Refused(problem("malformed", { said }));
}

/**
 * The problem of a refusal of the reason `name` that the client gives before anything is sent, as
 * the wire gives it: the registry's code, message and fix, `details`, and its reason's page, with no
 * status.
 */
export function problem(
  name: Reason,
  details: { readonly [key: string]: Json },
): Omit<Problem, "status"> {
  const reason = REASONS[name] ?? unregistered(name);
  return {
    type: PAGES + name,
    title: reason.message,
    code: reason.code,
    reason: name,
    details: { ...details },
    fix: reason.fix,
  };
}

/** The digest of `text`, as the wire writes one: `sha256:` and 64 hexadecimal digits. */
export async function sha256(text: string): Promise<string> {
  const bytes = new Uint8Array(
    await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text)),
  );
  return `sha256:${Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("")}`;
}

/**
 * The digest of `act`, an act as the wire spells it: its type, or its fields as JSON gives them,
 * as it is when asked: it is read once, before anything is awaited (`sendable`). Rejects with
 * `TypeError` where the act, or anything it holds, is no value (`valued`), before anything is
 * hashed; and with `Refused` (`malformed`) where it holds a number that the wire's reader refuses,
 * the one it names (`judged`).
 */
export async function digestOf(act: Act | Fields): Promise<string> {
  const { digest } = sendable(act);
  const answered = await digest;
  return answered;
}

/**
 * `act` as it is sent: `body`, the text `JSON.stringify` writes of it, and `digest`, the digest of
 * what that text reads back as, which no caller holds. The act is read at once, judged a value with
 * no number the wire's reader refuses and then written, so what is hashed is what is sent, whatever
 * changes after. Throws `TypeError` where the act is no value (`valued`) or not an object, naming
 * what it is, and `Refused`
 * (`malformed`) for a number the reader refuses (`judged`).
 */
export function sendable(act: Act | Fields): {
  readonly body: string;
  readonly digest: Promise<string>;
} {
  valued(act, "act");
  if (typeof act !== "object" || act === null || Array.isArray(act)) {
    throw unsent("act", `${kindOf(act)}, and an act is an object`);
  }
  judged(present(act, "act"));
  const body = JSON.stringify(act);
  const read: unknown = JSON.parse(body);
  if (!isFields(read)) {
    throw unsent("act", `${kindOf(read)}, and an act is an object`);
  }
  return { body, digest: hashedAct(read) };
}

/** What `value`, a value JSON reads that is not an object, is, as a refusal names it. */
function kindOf(value: unknown): string {
  if (Array.isArray(value)) {
    return "a list";
  }
  if (value === null) {
    return "`null`";
  }
  return typeof value === "string" ? "a text" : `a ${typeof value}`;
}

/** Whether `value`, read from a text that JSON wrote of an act, is the act's fields. */
function isFields(value: unknown): value is Fields {
  return typeof value === "object" && value !== null && !Array.isArray(value) && isValue(value);
}

/** The digest of `act`, an act's fields that no caller holds, judged already. */
async function hashedAct(act: Fields): Promise<string> {
  const fields = present(act, "act");
  const hashed = new Map(fields.filter(([key]) => !UNHASHED.has(key)));
  const content = fields.find(([key]) => key === "content");
  if (content !== undefined) {
    hashed.set(
      "content_digest",
      await sha256(`{"content":${canonicalAt(content[1], "act.content")}}`),
    );
  }
  return sha256(`{"act":${canonicalAt(Object.fromEntries(hashed), "act")}}`);
}

/**
 * The digest of a plan whose form is `form`, as a read of its gated act shows it (§5): the digest
 * an `apply` of that plan names. Throws `TypeError` where `form` is no value (`valued`).
 */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the wire's form as the generated type gives it, whose fields the rule reads as mutable
export async function digestOfPlan(form: Value | Plan): Promise<string> {
  valued(form, "plan");
  const hashed = canonical({ plan: form });
  const digest = await sha256(hashed);
  return digest;
}
