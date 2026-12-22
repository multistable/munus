// SPDX-License-Identifier: Apache-2.0
/**
 * An act's retry: the act's text as it was first sent, with the server, the space and the
 * principal it was sent to, its id and its digest, so that it is sent again byte for byte, under
 * its id, by this process or by a later one that reads it back (`toJSON`, `Retry.fromJSON`), of
 * this client or another. It holds the act whole, the message's content among it, so it is as
 * private as the message.
 *
 * It is kept in the wire's one shape for a retry (`crates/wire/schemas/retry.v1.json`), which
 * every client writes and reads: `server`, its URL in the one written form; `principal`, left out
 * where none is stated; `space`; `id`; and `body`. The digest is not kept: the body gives it again,
 * which is why `Retry.fromJSON` answers a promise. A retry an earlier client kept, with its `digest`
 * and `principal` `null`, as the Python client of an earlier release wrote it, is read too.
 */

import { digestOf } from "./digest.ts";
import type { Fields } from "./digest.ts";
import { written } from "./server.ts";
import type { Act } from "./wire/act.ts";
import type { Retry as Shape } from "./wire/retry.ts";

/** The names of `T`'s fields that are not optional. */
type Needed<T> = { [Name in keyof T]-?: object extends Pick<T, Name> ? never : Name }[keyof T];

/**
 * The fields every act holds, as the wire's `Act` requires them: a body without one of them is no
 * act. Only that each is present is checked, not what it holds; the server reads the rest. Its
 * type holds it to the wire's: it does not build where one is missing or extra.
 */
const NEEDED: Readonly<Record<Needed<Act>, true>> = {
  act: true,
  as: true,
  declared: true,
  id: true,
};

/** The names of the fields every act holds (`NEEDED`). */
const ACT = Object.keys(NEEDED);

/** A retry's fields, as `Retry` holds them. */
export interface Kept {
  /** The server's URL in its one written form, `<scheme>://<host>:<port>`. */
  readonly server: string;
  /** The space it was sent in. */
  readonly space: string;
  /** The principal it was made by, where the client states one. */
  readonly principal: string | undefined;
  /** The act's id, which its author made before it was first sent. */
  readonly id: string;
  /** The act's digest, which its receipt names. */
  readonly digest: string;
  /** The act's text, as it was first sent. */
  readonly body: string;
}

/** The fields a retry is kept with, in their order, each a text that is not empty: `principal` is left out where none is stated. */
const FIELDS = "`server`, `principal`, `space`, `id` and `body`";

/**
 * An act to send again exactly as it was first sent: kept as `JSON.stringify(retry)`, read back
 * as `await Retry.fromJSON(text)`, and sent as `await client.again(retry)`.
 */
export class Retry implements Kept {
  readonly server: string;
  readonly space: string;
  readonly principal: string | undefined;
  readonly id: string;
  readonly digest: string;
  readonly body: string;

  constructor(kept: Kept) {
    this.server = kept.server;
    this.space = kept.space;
    this.principal = kept.principal;
    this.id = kept.id;
    this.digest = kept.digest;
    this.body = kept.body;
  }

  /** The retry in the wire's one shape, to keep until it is sent again: `JSON.stringify` writes it. */
  toJSON(): Shape {
    const { server, principal, space, id, body } = this;
    return principal === undefined
      ? { server, space, id, body }
      : { server, principal, space, id, body };
  }

  /**
   * The retry that `text` holds, as any client keeps it, or as an earlier client kept it: a field
   * it does not know is ignored, an earlier `digest` among them, and the act's digest is made of
   * its body. Throws `SyntaxError` for text that is not JSON, and `TypeError` for JSON that is not
   * a retry's, naming the field: one missing or not a text, an empty text, a server that is no
   * server's URL (saying nothing of the text), or a body that is not the act of its id, or lacks
   * one of the four fields every act holds (present, whatever it holds); and
   * rejects as the act's digest does for a body that holds no value or a number the wire refuses,
   * which no client sends.
   */
  static async fromJSON(text: string): Promise<Retry> {
    const read: unknown = JSON.parse(text);
    if (typeof read !== "object" || read === null || Array.isArray(read)) {
      throw new TypeError(`a retry is a JSON object of its fields: ${FIELDS}`);
    }
    const [server = "", space = "", id = "", body = ""] = (
      ["server", "space", "id", "body"] as const
    ).map((name) => textOf(read, name));
    const stated: unknown = Reflect.get(read, "principal");
    const principal =
      stated === undefined || stated === null ? undefined : textOf(read, "principal");
    const named = written(server);
    if (named === undefined) {
      throw new TypeError(
        "a retry's `server` is no server's URL: `https://<host>[:<port>]` or `http://<host>[:<port>]`, its host an IPv6 address in brackets, an IPv4 address of four decimal numbers from 0 to 255 with no leading zero, or a name of ASCII letters, digits and `-._~!$&'()*+,;=` whose last label is no number, a name outside ASCII written in its `xn--` form",
      );
    }
    const digest = await digestOf(actOf(body, id));
    return new Retry({ server: named, space, principal, id, digest, body });
  }
}

/** The text that `read` holds as `name`; throws `TypeError`, naming the field, where it is missing, no text or empty. */
function textOf(read: object, name: string): string {
  const value: unknown = Reflect.get(read, name);
  if (typeof value !== "string" || value === "") {
    throw new TypeError(`a retry's \`${name}\` is a text that is not empty`);
  }
  return value;
}

/** The act that a retry's `body` is, as JSON reads it; throws `TypeError` where it is no JSON object, one that lacks one of the four fields every act holds (`ACT`), whatever each holds where it is present, or an act of another id than `id`. */
function actOf(body: string, id: string): Fields {
  let act: unknown;
  try {
    act = JSON.parse(body);
  } catch {
    throw new TypeError("the retry's `body` is not an act: it is no JSON");
  }
  if (typeof act !== "object" || act === null || Array.isArray(act)) {
    throw new TypeError("the retry's `body` is not an act: it is no JSON object");
  }
  const lacking = ACT.find((name) => !Object.hasOwn(act, name));
  if (lacking !== undefined) {
    throw new TypeError(
      `the retry's \`body\` is not an act: it lacks \`${lacking}\`, which every act holds`,
    );
  }
  const named: unknown = Reflect.get(act, "id");
  if (named !== id) {
    throw new TypeError(
      `the retry's \`body\` is the act ${JSON.stringify(named) ?? "of no id"}, and its \`id\` is ${JSON.stringify(id)}`,
    );
  }
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- an act's fields as JSON gave them, which the digest judges
  return act as Fields;
}
