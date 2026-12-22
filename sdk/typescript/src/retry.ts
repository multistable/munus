// SPDX-License-Identifier: Apache-2.0
/**
 * An act's retry: the act's text as it was first sent, with the server, the space and the
 * principal it was sent to, its id and its digest, so that it is sent again byte for byte, under
 * its id, by this process or by a later one that reads it back (`toJSON`, `Retry.fromJSON`), in
 * the JSON the Python client's `Retry` writes and reads. It holds the act whole, the message's
 * content among it, so it is as private as the message.
 */

/** A retry's fields, as `Retry` holds them. */
export interface Kept {
  /** The server's URL, as the client was made with it. */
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

/** The fields a retry is written with, `principal` `null` where none is stated. */
const FIELDS = ["server", "space", "id", "digest", "body"] as const;

/** An act to send again exactly as it was first sent. */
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

  /** The retry as JSON gives it, to keep until it is sent again: `JSON.stringify` writes it. */
  toJSON(): {
    server: string;
    space: string;
    principal: string | null;
    id: string;
    digest: string;
    body: string;
  } {
    const { server, space, principal, id, digest, body } = this;
    return { server, space, principal: principal ?? null, id, digest, body };
  }

  /**
   * The retry that `text` holds, as `JSON.stringify` of a retry or the Python client's `to_json`
   * writes it. Throws `SyntaxError` for text that is not JSON, and `TypeError` for JSON that is
   * not a retry's, naming the field.
   */
  static fromJSON(text: string): Retry {
    const read: unknown = JSON.parse(text);
    if (typeof read !== "object" || read === null || Array.isArray(read)) {
      throw new TypeError("a retry is a JSON object of its six fields");
    }
    const texts = FIELDS.map((name) => {
      const value: unknown = Reflect.get(read, name);
      if (typeof value !== "string") {
        throw new TypeError(`a retry's \`${name}\` is a text`);
      }
      return value;
    });
    const principal: unknown = Reflect.get(read, "principal");
    if (principal !== null && typeof principal !== "string") {
      throw new TypeError("a retry's `principal` is a text, or `null` where none is stated");
    }
    const [server = "", space = "", id = "", digest = "", body = ""] = texts;
    return new Retry({ server, space, principal: principal ?? undefined, id, digest, body });
  }
}
