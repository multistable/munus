// SPDX-License-Identifier: Apache-2.0
/**
 * Certificates and a TLS front for the suite, on Node's own modules and nothing fetched: an
 * authority and the certificates it issues, their DER written here by hand and signed by
 * `node:crypto` (P-256, ECDSA with SHA-256), each made afresh for a test and written only to a
 * temporary folder; and a front on `127.0.0.1` that ends TLS before a plain server, as a gateway
 * does before munus, and counts the connections it takes.
 */

import { createPrivateKey, generateKeyPairSync, randomBytes, sign } from "node:crypto";
import type { KeyObject } from "node:crypto";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { connect } from "node:net";
import type { Socket } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createServer } from "node:tls";
import type { Server } from "node:tls";

/** A certificate and its private key, each as PEM. */
export interface Issued {
  readonly certificate: string;
  readonly key: string;
}

/** An authority: its certificate and key, and the name it issues under. */
export interface Authority extends Issued {
  readonly name: string;
}

/** What a certificate an authority issues names and when it holds, beside its defaults. */
export interface Leaf {
  /** The host names it is for: `localhost` where none are given. */
  readonly names?: readonly string[];
  /** The addresses it is for, each IPv4: `127.0.0.1` where neither names nor addresses are given. */
  readonly addresses?: readonly (readonly number[])[];
  /** When it starts to hold, an hour ago where none is given. */
  readonly from?: Date;
  /** When it stops holding, a day from now where none is given. */
  readonly until?: Date;
}

/** A DER length, short or long form. */
function length(size: number): number[] {
  if (size < 0x80) {
    return [size];
  }
  const bytes: number[] = [];
  for (let rest = size; rest > 0; rest = Math.floor(rest / 256)) {
    bytes.unshift(rest % 256);
  }
  return [0x80 + bytes.length, ...bytes];
}

/** One DER value: its tag, its length, and `parts` as its content. */
function der(tag: number, ...parts: readonly Readonly<Uint8Array>[]): Buffer {
  const content = Buffer.concat(parts);
  return Buffer.concat([Buffer.from([tag, ...length(content.length)]), content]);
}

/** A DER `SEQUENCE` of `parts`. */
function sequence(...parts: readonly Readonly<Uint8Array>[]): Buffer {
  return der(0x30, ...parts);
}

/** A DER object identifier, from its dotted text. */
function identifier(dotted: string): Buffer {
  const [first = 0, second = 0, ...rest] = dotted.split(".").map(Number);
  const bytes = [40 * first + second];
  for (const arc of rest) {
    const groups = [arc % 128];
    for (let high = Math.floor(arc / 128); high > 0; high = Math.floor(high / 128)) {
      groups.unshift(0x80 + (high % 128));
    }
    bytes.push(...groups);
  }
  return der(0x06, Buffer.from(bytes));
}

/** A name of one common name, `common`. */
function named(common: string): Buffer {
  return sequence(der(0x31, sequence(identifier("2.5.4.3"), der(0x0c, Buffer.from(common)))));
}

/** A `UTCTime` of `at`, to the second. */
function time(at: Readonly<Date>): Buffer {
  const text = `${at.toISOString().replaceAll(/[-:T]/gu, "").slice(2, 14)}Z`;
  return der(0x17, Buffer.from(text));
}

/** The signature's algorithm: ECDSA with SHA-256. */
const ECDSA_SHA256 = sequence(identifier("1.2.840.10045.4.3.2"));

/** A DER `BOOLEAN` true. */
const TRUE = der(0x01, Buffer.from([0xff]));

/** An extension: its identifier, whether it is critical, and its value. */
function extension(id: string, critical: boolean, value: Readonly<Uint8Array>): Buffer {
  return sequence(identifier(id), ...(critical ? [TRUE] : []), der(0x04, value));
}

/** An authority's extensions: a certificate authority that signs certificates. */
function authorityExtensions(): Buffer[] {
  return [
    extension("2.5.29.19", true, sequence(TRUE)),
    extension("2.5.29.15", true, der(0x03, Buffer.from([0x01, 0x06]))),
  ];
}

/** A server's extensions: no authority, for TLS servers, at the names and addresses `leaf` gives. */
function serverExtensions(leaf: Leaf): Buffer[] {
  const names = leaf.names ?? (leaf.addresses === undefined ? ["localhost"] : []);
  const addresses = leaf.addresses ?? (leaf.names === undefined ? [[127, 0, 0, 1]] : []);
  return [
    extension("2.5.29.19", true, sequence()),
    extension("2.5.29.15", true, der(0x03, Buffer.from([0x07, 0x80]))),
    extension("2.5.29.37", false, sequence(identifier("1.3.6.1.5.5.7.3.1"))),
    extension(
      "2.5.29.17",
      false,
      sequence(
        ...names.map((name) => der(0x82, Buffer.from(name))),
        ...addresses.map((address) => der(0x87, Buffer.from(address))),
      ),
    ),
  ];
}

/** `bytes` as PEM of `label`. */
function pem(label: string, bytes: Readonly<Buffer>): string {
  const lines = bytes.toString("base64").match(/.{1,64}/gu) ?? [];
  return `-----BEGIN ${label}-----\n${lines.join("\n")}\n-----END ${label}-----\n`;
}

/**
 * A certificate of `subject`, issued by `issuer` or by itself, its extensions `extensions`, holding
 * from `from` until `until`: its PEM, and its key's.
 */
function issued(
  subject: string,
  issuer: Authority | undefined,
  extensions: readonly Readonly<Buffer>[],
  from: Readonly<Date>,
  until: Readonly<Date>,
): Issued {
  const { privateKey, publicKey } = generateKeyPairSync("ec", { namedCurve: "P-256" });
  const body = sequence(
    der(0xa0, der(0x02, Buffer.from([2]))),
    der(0x02, Buffer.concat([Buffer.from([0x01]), randomBytes(8)])),
    ECDSA_SHA256,
    named(issuer?.name ?? subject),
    sequence(time(from), time(until)),
    named(subject),
    publicKey.export({ type: "spki", format: "der" }),
    der(0xa3, sequence(...extensions)),
  );
  const signer: KeyObject = issuer === undefined ? privateKey : createPrivateKey(issuer.key);
  const signature = sign("sha256", body, signer);
  const certificate = sequence(body, ECDSA_SHA256, der(0x03, Buffer.from([0]), signature));
  const key = privateKey.export({ type: "pkcs8", format: "pem" });
  return { certificate: pem("CERTIFICATE", certificate), key: String(key) };
}

/** A new authority named `name`, holding from an hour ago for a day. */
export function authority(name: string): Authority {
  const now = Date.now();
  const made = issued(
    name,
    undefined,
    authorityExtensions(),
    new Date(now - 3_600_000),
    new Date(now + 86_400_000),
  );
  return { ...made, name };
}

/** A server's certificate that `issuer` issues, for what `leaf` names and when. */
export function leafOf(issuer: Authority, leaf: Leaf = {}): Issued {
  const now = Date.now();
  return issued(
    "munus test server",
    issuer,
    serverExtensions(leaf),
    leaf.from ?? new Date(now - 3_600_000),
    leaf.until ?? new Date(now + 86_400_000),
  );
}

/** Writes `issuer` to a new temporary folder, and answers the folder: `authority.pem` and `authority.key`. */
export async function kept(issuer: Authority): Promise<string> {
  const folder = await mkdtemp(join(tmpdir(), "munus-tls-"));
  await writeFile(join(folder, "authority.pem"), issuer.certificate);
  await writeFile(join(folder, "authority.key"), issuer.key);
  await writeFile(join(folder, "authority.name"), issuer.name);
  return folder;
}

/** The authority `kept` wrote to `folder`. */
export async function read(folder: string): Promise<Authority> {
  const [certificate, key, name] = await Promise.all(
    ["authority.pem", "authority.key", "authority.name"].map((file) =>
      readFile(join(folder, file), "utf8"),
    ),
  );
  return { certificate: certificate ?? "", key: key ?? "", name: name ?? "" };
}

/**
 * A front that ends TLS on `127.0.0.1`, at a port the system chooses, with `serving` as its
 * certificate, and passes each connection's bytes to the plain server at `target` and back, as a
 * gateway does. It counts each connection it takes, a handshake that failed among them.
 */
export class Front {
  /** How many connections it has taken. */
  connections = 0;
  /** `https://localhost:<port>`, its URL by name. */
  readonly url: string;
  readonly #server: Server;
  readonly #sockets = new Set<Socket>();

  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the server, closed by the front
  private constructor(server: Server, port: number) {
    this.#server = server;
    this.url = `https://localhost:${port}`;
  }

  /** A front before `target`, `http://<host>:<port>`, serving `serving`. */
  static async start(target: string, serving: Readonly<Issued>): Promise<Front> {
    const at = new URL(target);
    const server = createServer({ cert: serving.certificate, key: serving.key });
    await new Promise<void>((resolve) => {
      server.listen(0, "127.0.0.1", resolve);
    });
    const address = server.address();
    const front = new Front(
      server,
      typeof address === "object" && address !== null ? address.port : 0,
    );
    // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- a connection, kept to be ended
    server.on("connection", (socket: Socket) => {
      front.connections += 1;
      front.#sockets.add(socket);
    });
    server.on("tlsClientError", () => {
      // A handshake that failed: the client has said why, and the front has nothing to add.
    });
    // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- a connection, passed on
    server.on("secureConnection", (caller: Socket) => {
      const upstream = connect(Number(at.port), at.hostname);
      front.#sockets.add(upstream);
      caller.pipe(upstream).pipe(caller);
      const ended = (): void => {
        caller.destroy();
        upstream.destroy();
      };
      caller.once("close", ended);
      upstream.once("close", ended);
      caller.once("error", ended);
      upstream.once("error", ended);
    });
    return front;
  }

  /** Serves `serving` to each handshake from now on. */
  serve(serving: Readonly<Issued>): void {
    this.#server.setSecureContext({ cert: serving.certificate, key: serving.key });
  }

  /** Stops taking connections and ends each it holds. */
  async close(): Promise<void> {
    const closed = new Promise<void>((resolve) => {
      this.#server.close(() => {
        resolve();
      });
    });
    for (const socket of this.#sockets) {
      socket.destroy();
    }
    await closed;
  }
}
