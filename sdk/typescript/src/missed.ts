// SPDX-License-Identifier: Apache-2.0
/**
 * What a failed `fetch` says of an attempt. Node says why in the error's `cause`, and only some
 * causes say that nothing was sent: a connection refused, a name server's "try again", or a
 * connection that timed out; a host with no address, or no route to it, cannot be reached, and is
 * said at once; and a certificate the runtime does not trust for the server's host ends the
 * handshake before the request is written, and is said at once. Of the codes Node lists for a
 * certificate, `OUT_OF_MEM` alone is left out: it is this process's memory, not the certificate's
 * fault, so it goes where any failure not known goes. Any other failure, and each on a
 * runtime that names no cause, may have been sent, which only ever leaves an act unsure where it
 * was refused, and `again` settles that. A TLS failure of another kind is one of these: `fetch`
 * does not say whether it struck before the request left, so it is never told as nothing sent.
 */

/** What Node names of a connection that was never made: nothing was sent, and it is tried again. */
const UNSENT: ReadonlySet<string> = new Set([
  "ECONNREFUSED",
  "EAI_AGAIN",
  "UND_ERR_CONNECT_TIMEOUT",
]);

/** What Node names of a host that cannot be reached: nothing was sent, and it is never tried again. */
const NOWHERE: ReadonlySet<string> = new Set(["ENOTFOUND", "EHOSTUNREACH", "ENETUNREACH"]);

/**
 * What Node names of a certificate it does not trust for the server's host, as its `tls` page
 * lists them ("X509 certificate error codes", in Node 22 and 26 alike), and the host its
 * certificate does not name (`ERR_TLS_CERT_ALTNAME_INVALID`, its errors page): the handshake
 * failed, so nothing was sent, and it is never tried again. The page's `OUT_OF_MEM` is not here:
 * it says this process ran out of memory, no fault of the certificate, and may pass, so it is
 * made again as a failure not known is.
 */
const CERTIFICATE: ReadonlySet<string> = new Set([
  "UNABLE_TO_GET_ISSUER_CERT",
  "UNABLE_TO_GET_CRL",
  "UNABLE_TO_DECRYPT_CERT_SIGNATURE",
  "UNABLE_TO_DECRYPT_CRL_SIGNATURE",
  "UNABLE_TO_DECODE_ISSUER_PUBLIC_KEY",
  "CERT_SIGNATURE_FAILURE",
  "CRL_SIGNATURE_FAILURE",
  "CERT_NOT_YET_VALID",
  "CERT_HAS_EXPIRED",
  "CRL_NOT_YET_VALID",
  "CRL_HAS_EXPIRED",
  "ERROR_IN_CERT_NOT_BEFORE_FIELD",
  "ERROR_IN_CERT_NOT_AFTER_FIELD",
  "ERROR_IN_CRL_LAST_UPDATE_FIELD",
  "ERROR_IN_CRL_NEXT_UPDATE_FIELD",
  "DEPTH_ZERO_SELF_SIGNED_CERT",
  "SELF_SIGNED_CERT_IN_CHAIN",
  "UNABLE_TO_GET_ISSUER_CERT_LOCALLY",
  "UNABLE_TO_VERIFY_LEAF_SIGNATURE",
  "CERT_CHAIN_TOO_LONG",
  "CERT_REVOKED",
  "INVALID_CA",
  "PATH_LENGTH_EXCEEDED",
  "INVALID_PURPOSE",
  "CERT_UNTRUSTED",
  "CERT_REJECTED",
  "HOSTNAME_MISMATCH",
  "ERR_TLS_CERT_ALTNAME_INVALID",
]);

/** The OpenSSL library Node names, in a cause's `library`, of a failure of TLS itself. */
const TLS = "SSL routines";

/**
 * No whole answer came: `reached` where the call may have reached the server, `nowhere` where its
 * host cannot be reached, and `untrusted` where the server's certificate was not trusted.
 */
export class Missed extends Error {
  readonly reached: boolean;
  readonly nowhere: boolean;
  readonly untrusted: boolean;

  constructor(why: string, reached: boolean, nowhere = false, untrusted = false) {
    super(why);
    this.reached = reached;
    this.nowhere = nowhere;
    this.untrusted = untrusted;
  }
}

/** The causes Node names in `error`: its own, or each of an `AggregateError`'s. */
function causes(error: unknown): unknown[] {
  const cause: unknown = error instanceof Error ? error.cause : undefined;
  return cause instanceof AggregateError ? cause.errors : [cause];
}

/** The text `field` of `cause` holds, or the empty text. */
function said(cause: unknown, field: string): string {
  const value: unknown =
    typeof cause === "object" && cause !== null ? Reflect.get(cause, field) : undefined;
  return typeof value === "string" ? value : "";
}

/**
 * What `error`, a failed `fetch` not aborted by its caller, says of the call: a certificate not
 * trusted where every cause Node names is one; nothing sent where every cause says no connection
 * was made, and nowhere where each says the host cannot be reached; else that it may have been
 * sent, as where no cause is named, in words that say so of TLS where every cause is a failure of
 * TLS itself.
 */
export function missed(error: unknown, timeout: number): Missed {
  if (error instanceof DOMException && error.name === "TimeoutError") {
    return new Missed(`no whole answer within ${timeout / 1000} s`, true);
  }
  const each = causes(error);
  const named = each.map((cause) => said(cause, "code"));
  if (named.length > 0 && named.every((code) => CERTIFICATE.has(code))) {
    const why = `the server's certificate is not one this client trusts for its host: ${named.join(", ")}`;
    return new Missed(why, false, false, true);
  }
  if (named.every((code) => NOWHERE.has(code))) {
    return new Missed(`the host cannot be reached: ${named.join(", ")}`, false, true);
  }
  if (named.every((code) => UNSENT.has(code) || NOWHERE.has(code))) {
    return new Missed(`no connection: ${named.join(", ")}`, false);
  }
  const codes = named.filter((code) => code !== "").join(", ");
  if (each.every((cause) => said(cause, "library") === TLS)) {
    const why = `no whole answer: TLS failed (${codes}); where every call fails so, the port may not be the server's \`https\` port`;
    return new Missed(why, true);
  }
  return new Missed(codes === "" ? "no whole answer" : `no whole answer: ${codes}`, true);
}
