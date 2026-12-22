// SPDX-License-Identifier: Apache-2.0
/**
 * The door's side of a bell and of a wake's call (§8.4): the checks a door makes of a bell munus
 * rang, or of a call it made, and the answer it gives. The door is the caller's own route, in
 * whatever server it runs; this module reads what came and writes what goes back, and calls
 * nothing. It needs only Web Crypto, so it runs wherever `fetch` does.
 *
 * **The checks**, in order, each throwing a `DoorRefused` that names its `check`:
 *
 * 1. its `authorization` is a bearer token the caller's `verified` lets in, or is absent and
 *    `verified` lets none in, as a server on a laptop rings (`unsigned`): in a cluster, munus's
 *    workload token; any other `authorization` is refused, never read as none;
 * 2. its `content-digest`, `sha-256=:<base64>:` as RFC 9530 writes it, is its body's (`altered`):
 *    the body arrived as it was sent. The digest is no signature, since it is not keyed: the token
 *    alone says the bell is munus's, so a door takes the bell's task and address as a hint, and
 *    the pull of its turn as what it holds;
 * 3. its body is its kind's shape (`malformed`);
 * 4. its `counts_until` has not passed by the door's clock, in the store's seconds (`stale`): an
 *    answer past it counts for nothing.
 *
 * A door that a check refuses answers the refusal's `status`, which munus reads as no answer, and
 * does nothing it asks; munus rings, or calls, again on its schedule. A bell that passes is
 * answered with status 200 and `reply(...)`: `taken`, the runtime has the task in hand and will
 * pull it in a turn; `refused`, it declines it; or `gone`, its key is gone at this door for the
 * registration's life. A wake's call that passes (§8.4, rule 7) is answered with status 200 and
 * `called()`: a turn will run at the address. A wake is owed only where the runtime's own card
 * says it may be woken, so a door that answers bells alone must not say so.
 *
 * **Which to use.** A door that serves one kind reads it with `Door.bell` or `Door.call`. A door
 * that serves both at one URL reads what came with `Door.came` and switches on the case it returns;
 * it never reads the body itself to tell which came. `came` checks the token and the digest first,
 * refusing as a bell, whose `why` names "the bell's or call's" token or digest: nothing is said of
 * a kind not yet read. Only then is the body read, once, and its kind told by the rule of §8.4: a
 * call is an object that names `wake` and no `hand`; anything else is checked as a bell. A body
 * that cannot be read is its kind's `malformed`, from any of the three.
 *
 * **Where it differs from the Python client's door**, by intent; none is to be mended back:
 *
 * - a body is a `Uint8Array` alone, a text a `TypeError`: a decoded text is not the bytes the
 *   digest was made of;
 * - a `now()` that is not finite is a `RangeError`: Python's reads `NaN` as a time no bell is past,
 *   so every stale bell would read fresh;
 * - a count is read up to 2^53−1, where Python's bounds its digits: past it a number of JavaScript
 *   is no longer whole, so the bound is on the value;
 * - a header given twice is joined by `, `, as HTTP joins it, where Python's takes a `Mapping`: a
 *   `Headers` gives both values joined, and so does Node's server for most headers (of two
 *   `authorization`s it keeps the first);
 * - a body that is not UTF-8, or starts with a byte order mark, is `malformed`, where Python's
 *   reader detects UTF-16, UTF-32 and the mark: munus writes plain UTF-8, and the difference only
 *   refuses.
 */

import { DoorRefused } from "./errors.ts";
import type { Bell } from "./wire/bell.ts";
import type { Call } from "./wire/call.ts";
import type { Reply } from "./wire/rung.ts";

/** The content type of an answer to a bell or a call. */
export const REPLY_TYPE = "application/json";

/** What a door is made with: its check of a token, and its clock. */
export interface DoorOptions {
  /**
   * Whether a bearer token, or `undefined` where none came, is one the door lets in: the
   * comparison of the secret, in the caller's hands.
   */
  readonly verified: (token: string | undefined) => boolean | Promise<boolean>;
  /** The door's time, in the store's seconds; a fraction is read as it is. */
  readonly now: () => number;
}

/** The headers of what came, as a `Request` holds them, or as Node's `IncomingMessage` does. */
export type DoorHeaders =
  Headers | Readonly<Record<string, string | readonly string[] | undefined>>;

/**
 * What came to a door that serves bells and calls at one URL, once every check passes: one of two
 * cases, which a `switch` on `kind` names in full.
 */
export type Came =
  { readonly kind: "bell"; readonly bell: Bell } | { readonly kind: "call"; readonly call: Call };

/** The two kinds of what comes to a door. */
type What = "bell" | "call";

/** Only the digits of ASCII, at least one. */
const DIGITS = /^[0-9]+$/u;

/** A door's checks of the bells and calls munus rings it with. */
export class Door {
  readonly #verified: DoorOptions["verified"];
  readonly #now: DoorOptions["now"];

  constructor(options: DoorOptions) {
    this.#verified = options.verified;
    this.#now = options.now;
  }

  /** The bell that `body` carries, with `headers` as they came, once every check passes. */
  async bell(headers: DoorHeaders, body: Readonly<Uint8Array>): Promise<Bell> {
    await this.#admitted(headers, body, "the bell's", "bell");
    return this.#timely(bellOf(parsed(body, "bell's body", "bell")), "bell");
  }

  /** The wake's call that `body` carries, with `headers` as they came, once every check passes. */
  async call(headers: DoorHeaders, body: Readonly<Uint8Array>): Promise<Call> {
    await this.#admitted(headers, body, "the call's", "call");
    return this.#timely(callOf(parsed(body, "call's body", "call")), "call");
  }

  /**
   * What came, with `headers` as they came, at a door that serves bells and calls at one URL: a
   * bell or a wake's call, once every check passes. The token and the digest are judged before
   * the body is read, refusing as a bell; the body is then read once, and its kind's checks refuse
   * as that kind.
   */
  async came(headers: DoorHeaders, body: Readonly<Uint8Array>): Promise<Came> {
    await this.#admitted(headers, body, "the bell's or call's", "bell");
    const value = parsed(body, "body", "bell");
    if (isObject(value) && Object.hasOwn(value, "wake") && !Object.hasOwn(value, "hand")) {
      return { kind: "call", call: this.#timely(callOf(value), "call") };
    }
    if (isObject(value) && Object.hasOwn(value, "wake")) {
      throw new DoorRefused(
        "bell",
        "malformed",
        "the body names both `wake` and `hand`: a bell names no `wake`, a call no `hand`",
      );
    }
    return { kind: "bell", bell: this.#timely(bellOf(value), "bell") };
  }

  /**
   * Passes where `headers` bear a token the door lets in and a digest of `body`; else refuses as
   * `what`, for the first that fails, its `why` saying `whose` it was. Throws `TypeError` where
   * `body` is not bytes, before any check.
   */
  async #admitted(
    headers: DoorHeaders,
    body: Readonly<Uint8Array>,
    whose: string,
    what: What,
  ): Promise<void> {
    if (!(body instanceof Uint8Array)) {
      throw new TypeError(
        "`body` must be the bytes as they came, a `Uint8Array`: a text was decoded once already, so its digest may not be the sender's. Read them with `new Uint8Array(await request.arrayBuffer())`, or a raw body reader.",
      );
    }
    const token = bearer(header(headers, "authorization"));
    if (token === "") {
      throw new DoorRefused(what, "unsigned", `${whose} \`authorization\` is not a bearer token`);
    }
    if (!(await this.#verified(token))) {
      throw new DoorRefused(what, "unsigned", `${whose} bearer token is not one this door lets in`);
    }
    if (!(await digested(header(headers, "content-digest"), body))) {
      throw new DoorRefused(
        what,
        "altered",
        `${whose} \`content-digest\` is missing or is not its body's`,
      );
    }
  }

  /**
   * `came`, of the kind `what`, where its `counts_until` has not passed by the door's clock; else
   * `stale`. Throws `RangeError` where the clock gives no finite number.
   */
  #timely<T extends Bell | Call>(came: T, what: What): T {
    const now = this.#now();
    if (!Number.isFinite(now)) {
      throw new RangeError(
        `\`now\` must give the door's time as a finite number of seconds; it gave ${String(now)}`,
      );
    }
    if (now > Number(came.counts_until)) {
      throw new DoorRefused(
        what,
        "stale",
        `an answer to the ${what} counted until ${came.counts_until}, which has passed`,
      );
    }
    return came;
  }
}

/** The body of a door's answer of status 200 to a bell: its reply, `taken`, `refused` or `gone`. */
export function reply(word: Reply): string {
  return JSON.stringify({ reply: word });
}

/** The body of a door's answer of status 200 to a wake's call: `ok`, a turn will run. */
export function called(): string {
  return JSON.stringify({ reply: "ok" });
}

/**
 * Whether the UTF-8 bytes of the texts `left` and `right` are the same, by an XOR fold that reads
 * every byte of either at equal lengths; a length that differs is no match, and nothing throws.
 * It compares a digest, which is no secret (the header and the body are both the sender's): the
 * fold is the Python client's own care, `hmac.compare_digest`, not a boundary. The secret is the
 * token, which the caller's `verified` compares.
 */
export function same(left: string, right: string): boolean {
  const encoder = new TextEncoder();
  const [these, those] = [encoder.encode(left), encoder.encode(right)];
  if (these.length !== those.length) {
    return false;
  }
  let fold = 0;
  for (const [at, byte] of these.entries()) {
    fold |= byte ^ (those[at] ?? 0);
  }
  return fold === 0;
}

/**
 * The value of the header `name`, of any case, in `headers`; a header given more than once joined
 * by `, `, as HTTP joins it; `undefined` where none came.
 */
function header(headers: DoorHeaders, name: string): string | undefined {
  if (headers instanceof Headers) {
    return headers.get(name) ?? undefined;
  }
  const values = Object.entries(headers)
    .filter(([key, value]) => key.toLowerCase() === name && value !== undefined)
    .flatMap(([, value]) => value ?? []);
  return values.length === 0 ? undefined : values.join(", ");
}

/**
 * The token an `authorization` header bears; `undefined` for none, and an empty text for a header
 * that is not a bearer's or bears nothing, which the door refuses before any check.
 */
function bearer(authorization: string | undefined): string | undefined {
  if (authorization === undefined) {
    return undefined;
  }
  const trimmed = authorization.trim();
  const space = trimmed.indexOf(" ");
  const scheme = space === -1 ? trimmed : trimmed.slice(0, space);
  const token = space === -1 ? "" : trimmed.slice(space + 1);
  return scheme.toLowerCase() === "bearer" ? token.trim() : "";
}

/**
 * Whether `value`, a `content-digest`, holds the SHA-256 of `body`, among any others. A value that
 * is not ASCII holds none: the digest's base64 is ASCII, and the fold compares bytes. The body is
 * hashed only where a value came, as a copy, whose buffer the web's library knows is no shared one.
 */
async function digested(value: string | undefined, body: Readonly<Uint8Array>): Promise<boolean> {
  if (value === undefined) {
    return false;
  }
  const hashed = new Uint8Array(await crypto.subtle.digest("SHA-256", new Uint8Array(body)));
  const expected = btoa(String.fromCodePoint(...hashed));
  for (const member of value.split(",")) {
    const trimmed = member.trim();
    const equals = trimmed.indexOf("=");
    const name = equals === -1 ? trimmed : trimmed.slice(0, equals);
    const given = equals === -1 ? "" : trimmed.slice(equals + 1);
    if (name.trim().toLowerCase() === "sha-256" && given.startsWith(":") && given.endsWith(":")) {
      return same(given.slice(1, -1), expected);
    }
  }
  return false;
}

/**
 * `body` read as JSON, once; else `malformed` as `what`, for bytes that are no UTF-8 or no JSON, or
 * for any throw of the reader, `named` naming the body.
 */
function parsed(body: Readonly<Uint8Array>, named: string, what: What): unknown {
  try {
    const value: unknown = JSON.parse(
      new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(body),
    );
    return value;
  } catch (error) {
    const said = error instanceof Error ? error.message : String(error);
    throw new DoorRefused(what, "malformed", `the ${named} cannot be read as JSON: ${said}`);
  }
}

/** Whether `value` is an object of JSON, not a list. */
function isObject(value: unknown): value is object {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/**
 * `value`, read from a body, as a bell: an object of its fields, each a non-empty text, the
 * attempt and the time whole numbers the reader can read; else `malformed`.
 */
function bellOf(value: unknown): Bell {
  const object = objectOf(value, "bell");
  const bell: Bell = {
    hand: textOf(object, "hand", "bell"),
    task: textOf(object, "task", "bell"),
    address: textOf(object, "address", "bell"),
    attempt: textOf(object, "attempt", "bell"),
    counts_until: textOf(object, "counts_until", "bell"),
  };
  return counted(bell, "bell");
}

/**
 * `value`, read from a body, as a wake's call: an object of its fields, each a non-empty text, the
 * attempt and the time whole numbers the reader can read; else `malformed`.
 */
function callOf(value: unknown): Call {
  const object = objectOf(value, "call");
  const call: Call = {
    wake: textOf(object, "wake", "call"),
    address: textOf(object, "address", "call"),
    attempt: textOf(object, "attempt", "call"),
    counts_until: textOf(object, "counts_until", "call"),
  };
  return counted(call, "call");
}

/** `value` where it is an object, else `malformed` as `what`. */
function objectOf(value: unknown, what: What): object {
  if (!isObject(value)) {
    throw new DoorRefused(what, "malformed", `the ${what}'s body is not an object`);
  }
  return value;
}

/** The field `field` of `object` where it is its own and a non-empty text, else `malformed`. */
function textOf(object: object, field: string, what: What): string {
  const text: unknown = Object.hasOwn(object, field) ? Reflect.get(object, field) : undefined;
  if (typeof text !== "string" || text === "") {
    throw new DoorRefused(what, "malformed", `the ${what} has no \`${field}\``);
  }
  return text;
}

/**
 * `came` where its `attempt` and `counts_until` are whole numbers of ASCII digits, each at most
 * 2^53−1, the most a number of JavaScript holds whole; else `malformed`. Both stay texts.
 */
function counted<T extends Bell | Call>(came: T, what: What): T {
  for (const field of ["attempt", "counts_until"] as const) {
    const text = came[field];
    if (!DIGITS.test(text)) {
      throw new DoorRefused(
        what,
        "malformed",
        `the ${what}'s \`${field}\` is not a whole number: \`${text}\``,
      );
    }
    if (!Number.isSafeInteger(Number(text))) {
      throw new DoorRefused(
        what,
        "malformed",
        `the ${what}'s \`${field}\` has more digits than the reader reads`,
      );
    }
  }
  return came;
}
