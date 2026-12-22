// SPDX-License-Identifier: Apache-2.0
/**
 * The server a client calls, as its constructor takes it: the URL's rule, and the origin every
 * route is under.
 */

/**
 * The ports the Fetch standard blocks (`fetch.spec.whatwg.org/#port-blocking`), which `fetch`
 * refuses before connecting: a server on one cannot be called.
 */
const BLOCKED: ReadonlySet<number> = new Set([
  1, 7, 9, 11, 13, 15, 17, 19, 20, 21, 22, 23, 25, 37, 42, 43, 53, 69, 77, 79, 87, 95, 101, 102,
  103, 104, 109, 110, 111, 113, 115, 117, 119, 123, 135, 137, 139, 143, 161, 179, 389, 427, 465,
  512, 513, 514, 515, 526, 530, 531, 532, 540, 548, 554, 556, 563, 587, 601, 636, 989, 990, 993,
  995, 1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061, 6000, 6566, 6665, 6666, 6667, 6668,
  6669, 6679, 6697, 10080,
]);

/** A server's URL as the client takes it: `http://` to this machine, by the text alone. */
const SERVER = /^http:\/\/(?:127\.0\.0\.1|\[::1\]|localhost)(?::(?<port>\d{1,5}))?\/?$/u;

/**
 * The origin of `server`, `http://<host>:<port>`: a URL `http://<host>[:<port>]` whose host is
 * `127.0.0.1`, `[::1]` or `localhost`, port 80 where it names none. Throws `RangeError` for any
 * other text, for a port that is not from 1 to 65535, saying what a server is and nothing of the
 * text, which may hold a secret; and for a port that `fetch` refuses to call, naming it.
 */
export function origin(server: string): string {
  const matched = SERVER.exec(server);
  const port = Number(matched?.groups?.["port"] ?? "80");
  if (matched === null || port < 1 || port > 65_535) {
    throw new RangeError(
      "a server is `http://<host>[:<port>]` on this machine, its host `127.0.0.1`, `[::1]` or `localhost`, with no user, path, query or fragment",
    );
  }
  if (BLOCKED.has(port)) {
    throw new RangeError(
      `the port ${port} is one \`fetch\` refuses to call, as the Fetch standard blocks it: serve munus on another`,
    );
  }
  return `${server.replace(/(?::\d+)?\/?$/u, "")}:${port}`;
}
