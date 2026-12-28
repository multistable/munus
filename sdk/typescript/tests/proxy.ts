// SPDX-License-Identifier: Apache-2.0
/**
 * A proxy on the loopback between a client and the server, for the tests of what a client does
 * when an answer is lost: it binds `127.0.0.1` alone, at a port the system chooses, and passes
 * each call on, one call a connection, asking the server to close it after its answer.
 */

import { connect, createServer } from "node:net";
import type { Server, Socket } from "node:net";

/** The end of an HTTP message's head. */
const HEAD = "\r\n\r\n";

/** One whole HTTP request from the bytes `data`, where they hold one: its head and its body. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- bytes read, never changed
function whole(data: Buffer): { readonly head: string; readonly body: string } | undefined {
  const at = data.indexOf(HEAD);
  if (at < 0) {
    return undefined;
  }
  const head = data.subarray(0, at).toString("latin1");
  const body = data.subarray(at + HEAD.length);
  const length = /^content-length:\s*(?<length>\d+)\s*$/imu.exec(head)?.groups?.["length"];
  if (body.length < Number(length ?? 0)) {
    return undefined;
  }
  return { head, body: body.toString("utf8") };
}

/** What `target` answers `request`: every byte it writes until it closes the connection. */
async function forwarded(target: Readonly<URL>, request: string): Promise<Buffer> {
  const chunks: Buffer[] = [];
  const upstream = connect(Number(target.port), target.hostname, () => {
    // Written, never ended: a server may drop a call whose connection its caller half closed.
    upstream.write(request);
  });
  upstream.on("data", (chunk: Readonly<Buffer>) => {
    chunks.push(Buffer.from(chunk));
  });
  await new Promise<void>((resolve, reject) => {
    upstream.once("end", resolve);
    upstream.once("error", reject);
  });
  return Buffer.concat(chunks);
}

/** Answers `caller` `instead`, a whole HTTP answer, or closes its connection with none. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- a connection, answered
function lost(caller: Socket, instead: string): void {
  if (instead === "") {
    caller.destroy();
  } else {
    caller.end(instead);
  }
}

/**
 * A proxy before a server. It passes each call on and loses the answers of the first `lose` calls,
 * closing the connection with no answer, or answering `instead` where it is set; where `passing` is
 * set, it first answers that many calls; where `held` is set, it passes the next that many calls on
 * to nothing, answering each as it would one it loses; and where `stalled` is set, it passes the
 * next that many on to nothing and answers none while it runs; where `refuses` holds texts, it
 * closes the connection of each call whose body holds them all, at once, passed on to nothing;
 * where `gate` is set, it holds each answer the server gave until the gate opens. It keeps every
 * body it was sent, its request line, when each call came, and the bearer token each came with;
 * where `token` is given, it passes each call on with that token in its place, so that the server
 * takes a token it did not issue.
 */
export class Proxy {
  /** How many calls, after `passing`, have their answer lost. */
  lose: number;
  /** How many calls are answered first, before any is lost. */
  passing = 0;
  /** How many of the next calls are passed on to nothing, each answered `instead`. */
  held = 0;
  /** How many of the next calls are passed on to nothing and answered nothing while it runs. */
  stalled = 0;
  /**
   * The texts of a call it refuses: the connection of a call whose body holds them all is closed at
   * once, and with no text set no call is refused.
   */
  refuses: readonly string[] = [];
  /** A whole HTTP answer, given in place of each answer lost or held; none closes the connection. */
  instead = "";
  /** What each answer the server gave waits for before it is passed back or lost, where set. */
  gate: Promise<void> | undefined;
  /** Each body it was sent, in order. */
  readonly bodies: string[] = [];
  /** The request line of each call it was sent, in order: its method, its path and its query. */
  readonly lines: string[] = [];
  /** When each call came, by `performance.now()`, in milliseconds. */
  readonly times: number[] = [];
  /** The bearer token each call came with. */
  readonly tokens: string[] = [];
  /** Its URL, `http://127.0.0.1:<port>`, once it listens. */
  url = "";
  readonly #target: URL;
  readonly #token: string | undefined;
  readonly #open = new Set<Socket>();
  readonly #waiting: (() => void)[] = [];
  /** How many answers the server has given it, passed back or not. */
  #answers = 0;
  readonly #listener: Server;

  private constructor(server: string, lose: number, token: string | undefined) {
    this.#target = new URL(server);
    this.lose = lose;
    this.#token = token;
    this.#listener = createServer((caller) => {
      this.#took(caller);
    });
  }

  /**
   * Starts a proxy on `127.0.0.1`, at `port`, or one the system chooses, before the server at
   * `server`, losing the answers of the first `lose` calls, with `token` in place of each call's
   * where given.
   */
  static async start(server: string, lose: number, token?: string, port = 0): Promise<Proxy> {
    const proxy = new Proxy(server, lose, token);
    await new Promise<void>((resolve) => {
      proxy.#listener.listen(port, "127.0.0.1", resolve);
    });
    const address = proxy.#listener.address();
    const bound = typeof address === "object" && address !== null ? address.port : 0;
    proxy.url = `http://127.0.0.1:${bound}`;
    return proxy;
  }

  /** Resolves once the proxy has heard `count` calls in all. */
  async heard(count: number): Promise<void> {
    while (this.bodies.length < count) {
      // oxlint-disable-next-line no-await-in-loop -- each call heard is waited for in turn
      await new Promise<void>((resolve) => {
        this.#waiting.push(resolve);
      });
    }
  }

  /** Resolves once the server has given it `count` answers in all, whether or not it passed them back. */
  async answered(count: number): Promise<void> {
    while (this.#answers < count) {
      // oxlint-disable-next-line no-await-in-loop -- each answer is waited for in turn
      await new Promise<void>((resolve) => {
        this.#waiting.push(resolve);
      });
    }
  }

  /** Stops passing calls on, and ends every connection it holds. */
  async close(): Promise<void> {
    for (const socket of this.#open) {
      socket.destroy();
    }
    await new Promise<void>((resolve) => {
      this.#listener.close(() => {
        resolve();
      });
    });
  }

  /** Reads one call from `caller`, then passes it on. */
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- a connection, read and answered
  #took(caller: Socket): void {
    this.#open.add(caller);
    caller.once("close", () => {
      this.#open.delete(caller);
    });
    caller.on("error", () => {
      caller.destroy();
    });
    let data = Buffer.alloc(0);
    const reading = (chunk: Readonly<Buffer>): void => {
      data = Buffer.concat([data, chunk]);
      const request = whole(data);
      if (request !== undefined) {
        caller.off("data", reading);
        this.#passed(caller, request.head, request.body).catch(() => {
          caller.destroy();
        });
      }
    };
    caller.on("data", reading);
  }

  /** Keeps the call of `head` and `body` from `caller`, and answers it as the proxy is set to. */
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- a connection, answered
  async #passed(caller: Socket, head: string, body: string): Promise<void> {
    this.times.push(performance.now());
    this.bodies.push(body);
    this.lines.push(head.split("\r\n", 1)[0] ?? "");
    for (const resolve of this.#waiting.splice(0)) {
      resolve();
    }
    if (this.refuses.length > 0 && this.refuses.every((text) => body.includes(text))) {
      caller.destroy();
      return;
    }
    const request = `${this.#bearing(head)}${HEAD}${body}`;
    if (this.held > 0) {
      this.held -= 1;
      lost(caller, this.instead);
      return;
    }
    if (this.stalled > 0) {
      this.stalled -= 1;
      return;
    }
    const answer = await forwarded(this.#target, request);
    this.#answers += 1;
    for (const resolve of this.#waiting.splice(0)) {
      resolve();
    }
    await this.gate;
    if (this.passing > 0) {
      this.passing -= 1;
    } else if (this.lose > 0) {
      this.lose -= 1;
      lost(caller, this.instead);
      return;
    }
    caller.end(answer);
  }

  /**
   * `head`, its bearer token kept, put in the proxy's token's place where it has one, and the
   * server asked to close the connection after its answer.
   */
  #bearing(head: string): string {
    const lines = head
      .split("\r\n")
      .filter((line) => !/^connection:/iu.test(line))
      .map((line) => {
        const bearer = /^authorization:\s*Bearer (?<token>.*)$/iu.exec(line)?.groups?.["token"];
        if (bearer === undefined) {
          return line;
        }
        this.tokens.push(bearer);
        return this.#token === undefined ? line : `authorization: Bearer ${this.#token}`;
      });
    return [...lines, "connection: close"].join("\r\n");
  }
}

/** A whole HTTP answer of the status line `line` and the type `type`, with `body`, and `more` in its head. */
export function answered(line: string, type: string, body: string, more = ""): string {
  const length = Buffer.byteLength(body);
  return `HTTP/1.1 ${line}\r\ncontent-type: ${type}\r\n${more}content-length: ${length}\r\nconnection: close\r\n\r\n${body}`;
}
