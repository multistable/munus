// SPDX-License-Identifier: Apache-2.0
/**
 * What a failed `fetch` says of an attempt. Node says why in the error's `cause`, and only some
 * causes say that nothing was sent: a connection refused, a name server's "try again", or a
 * connection that timed out; a host with no address, or no route to it, cannot be reached, and is
 * said at once. Any other failure, and each on a runtime that names no cause, may have been sent,
 * which only ever leaves an act unsure where it was refused, and `again` settles that.
 */

/** What Node names of a connection that was never made: nothing was sent, and it is tried again. */
const UNSENT: ReadonlySet<string> = new Set([
  "ECONNREFUSED",
  "EAI_AGAIN",
  "UND_ERR_CONNECT_TIMEOUT",
]);

/** What Node names of a host that cannot be reached: nothing was sent, and it is never tried again. */
const NOWHERE: ReadonlySet<string> = new Set(["ENOTFOUND", "EHOSTUNREACH", "ENETUNREACH"]);

/** No whole answer came: `reached` where the call may have reached the server, `nowhere` where its host cannot be reached. */
export class Missed extends Error {
  readonly reached: boolean;
  readonly nowhere: boolean;

  constructor(why: string, reached: boolean, nowhere = false) {
    super(why);
    this.reached = reached;
    this.nowhere = nowhere;
  }
}

/** The codes Node names in `error`'s cause: its own, or each of an `AggregateError`'s. */
function codes(error: unknown): string[] {
  const cause: unknown = error instanceof Error ? error.cause : undefined;
  const each = cause instanceof AggregateError ? cause.errors : [cause];
  return each.map((one: unknown) => {
    const code: unknown =
      typeof one === "object" && one !== null ? Reflect.get(one, "code") : undefined;
    return typeof code === "string" ? code : "";
  });
}

/**
 * What `error`, a failed `fetch` not aborted by its caller, says of the call: nothing sent where
 * every cause Node names says no connection was made, and nowhere where each says the host cannot
 * be reached; else that it may have been sent, as where no cause is named.
 */
export function missed(error: unknown, timeout: number): Missed {
  if (error instanceof DOMException && error.name === "TimeoutError") {
    return new Missed(`no whole answer within ${timeout / 1000} s`, true);
  }
  const named = codes(error);
  if (named.every((code) => NOWHERE.has(code))) {
    return new Missed(`the host cannot be reached: ${named.join(", ")}`, false, true);
  }
  if (named.every((code) => UNSENT.has(code) || NOWHERE.has(code))) {
    return new Missed(`no connection: ${named.join(", ")}`, false);
  }
  const said = named.filter((code) => code !== "").join(", ");
  return new Missed(said === "" ? "no whole answer" : `no whole answer: ${said}`, true);
}
