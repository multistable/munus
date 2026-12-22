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

/** A name a host may be: ASCII letters, digits and `-._~!$&'()*+,;=`, as the Rust client takes. */
const NAME = /^[A-Za-z0-9\-._~!$&'()*+,;=]+$/u;

/** A label that the URL standard reads as a number: digits, or `0x` and hexadecimal digits. */
const NUMBER = /^(?:[0-9]+|0[xX][0-9A-Fa-f]*)$/u;

/** An IPv4 address as four decimal numbers from 0 to 255, each with no leading zero. */
const DOTTED =
  /^(?:(?:25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9]?[0-9])\.){3}(?:25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9]?[0-9])$/u;

/**
 * Whether `host`, as the text writes it outside brackets, is plain, so that every client connects
 * to the host it keeps and the URL's parse changes nothing of it but its case: a name of `NAME`'s
 * characters whose last label, a last dot aside, is no `NUMBER`, or else an address `DOTTED`. A
 * name outside ASCII is refused, so its user writes its `xn--` form; so is a short, octal or
 * hexadecimal IPv4 address, which the URL's parse would read as another address than a resolver.
 */
function plain(host: string): boolean {
  const last = (host.endsWith(".") ? host.slice(0, -1) : host).split(".").pop() ?? "";
  return NAME.test(host) && (!NUMBER.test(last) || DOTTED.test(host));
}

/** What a server is, and what to do with plain `http` to another host; nothing of the text. */
const SERVER =
  "a server is `https://<host>[:<port>]`, or `http://<host>[:<port>]` on this machine, its host `127.0.0.1`, `[::1]` or `localhost`, with no user, path, query or fragment; a host is an IPv6 address in brackets, an IPv4 address of four decimal numbers, or a name of ASCII letters, digits and `-._~!$&'()*+,;=` whose last label is no number, a name outside ASCII written in its `xn--` form: for plain `http` to another host, write `https://` or reach the server through a port-forward on this machine, as this client cannot check that an address is private";

/**
 * `server` as the URL it parses to, with its port, where it is a server's URL at all: `https://` or
 * `http://`, either in any case, a host that is an IPv6 address in brackets or else `plain`, and a
 * port of digits from 1 to 65535 or none, then at most a `/`, as the Rust client reads one; else
 * nothing. What a client calls is `origin`'s.
 */
function spelled(server: string): { readonly url: URL; readonly port: number } | undefined {
  const authority = /^https?:\/\/([^/]+)\/?$/iu.exec(server)?.[1];
  if (UNTAKEN.test(server) || authority === undefined || /:\/?$/u.test(server)) {
    return undefined;
  }
  const host = authority.startsWith("[")
    ? authority.slice(0, authority.indexOf("]") + 1)
    : authority.split(":")[0];
  if (host === undefined || (host.startsWith("[") ? host.includes("%") : !plain(host))) {
    return undefined;
  }
  let url: URL;
  try {
    url = new URL(server);
  } catch {
    return undefined;
  }
  if (url.pathname !== "/" || !(url.protocol === "https:" || url.protocol === "http:")) {
    return undefined;
  }
  const port = url.port === "" ? (url.protocol === "https:" ? 443 : 80) : Number(url.port);
  return port >= 1 && port <= 65_535 ? { url, port } : undefined;
}

/**
 * `server` in its one written form, `<scheme>://<host>:<port>`, as a retry names it: the scheme
 * and the host as the URL parses them, in lower case, and the port always, the scheme's where none
 * is named; nothing where it is no server's URL. The wire's `fixtures/retry/servers.json` holds
 * the spellings every client writes alike.
 */
export function written(server: string): string | undefined {
  const at = spelled(server);
  return at === undefined ? undefined : `${at.url.protocol}//${at.url.hostname}:${at.port}`;
}

/**
 * The origin of `server`, `<scheme>://<host>:<port>`, its one written form (`written`): a URL
 * `https://<host>[:<port>]`, port 443 where it names none, or `http://<host>[:<port>]` whose host
 * parses as `127.0.0.1`, `[::1]` or `localhost`, port 80 where it names none. Throws `RangeError`
 * for any other text, and for a port that is not from 1 to 65535, saying what a server is and
 * nothing of the text, which may hold a secret; and for a port that `fetch` refuses to call,
 * naming it.
 */
export function origin(server: string): string {
  const at = spelled(server);
  if (at === undefined || (at.url.protocol === "http:" && !HERE.has(at.url.hostname))) {
    throw new RangeError(SERVER);
  }
  if (BLOCKED.has(at.port)) {
    throw new RangeError(
      `the port ${at.port} is one \`fetch\` refuses to call, as the Fetch standard blocks it: serve munus on another`,
    );
  }
  return `${at.url.protocol}//${at.url.hostname}:${at.port}`;
}
