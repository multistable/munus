// SPDX-License-Identifier: Apache-2.0
/**
 * The server a client calls, as its constructor takes it: the URL's rule, and the origin every
 * route is under. A server is `https://` at any host, trusted as the runtime trusts it; or plain
 * `http://` on this machine alone, its host as the URL parses `127.0.0.1`, `[::1]` or `localhost`,
 * so that a token never crosses the network in clear. The Python and Rust clients also take plain
 * `http` to a private network's address, which they check at the address they connect to; `fetch`
 * gives no such address, so this client takes this machine alone, by the URL's own parse, the one
 * `fetch` makes. The text is judged as written too: what the parse would drop or change, white
 * space, a control character, a user's part, a query, a fragment, a path, is refused.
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

/** The hosts of this machine that a server in plain `http` may have, as the URL parses them. */
const HERE: ReadonlySet<string> = new Set(["127.0.0.1", "[::1]", "localhost"]);

/**
 * What a text that names a server never holds: white space and a control character, which the
 * URL's parse drops or reads otherwise; a user's part, a query, a fragment; a backslash, which the
 * parse reads as a slash.
 */
const UNTAKEN = /[\s\p{Cc}@?#\\]/u;

/** What a server is, and what to do with plain `http` to another host; nothing of the text. */
const SERVER =
  "a server is `https://<host>[:<port>]`, or `http://<host>[:<port>]` on this machine, its host `127.0.0.1`, `[::1]` or `localhost`, with no user, path, query or fragment: for plain `http` to another host, write `https://` or reach the server through a port-forward on this machine, as this client cannot check that an address is private";

/** `server` as the URL it parses to, where it is one a client calls; else nothing. */
function parsed(server: string): URL | undefined {
  if (UNTAKEN.test(server) || !/^https?:\/\/[^/]+\/?$/u.test(server)) {
    return undefined;
  }
  let url: URL;
  try {
    url = new URL(server);
  } catch {
    return undefined;
  }
  const scheme = url.protocol === "https:" || (url.protocol === "http:" && HERE.has(url.hostname));
  return scheme && url.pathname === "/" ? url : undefined;
}

/**
 * The origin of `server`, `<scheme>://<host>:<port>`: a URL `https://<host>[:<port>]`, port 443
 * where it names none, or `http://<host>[:<port>]` whose host parses as `127.0.0.1`, `[::1]` or
 * `localhost`, port 80 where it names none. Throws `RangeError` for any other text, and for a port
 * that is not from 1 to 65535, saying what a server is and nothing of the text, which may hold a
 * secret; and for a port that `fetch` refuses to call, naming it.
 */
export function origin(server: string): string {
  const url = parsed(server);
  const port =
    url === undefined
      ? 0
      : Number(url.port === "" ? (url.protocol === "https:" ? 443 : 80) : url.port);
  if (url === undefined || port < 1 || port > 65_535) {
    throw new RangeError(SERVER);
  }
  if (BLOCKED.has(port)) {
    throw new RangeError(
      `the port ${port} is one \`fetch\` refuses to call, as the Fetch standard blocks it: serve munus on another`,
    );
  }
  return `${url.protocol}//${url.hostname}:${port}`;
}
