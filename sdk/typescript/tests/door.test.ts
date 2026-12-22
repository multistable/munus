// SPDX-License-Identifier: Apache-2.0
/**
 * A door's side of a bell and of a wake's call, against a server whose clock is held: a bell that
 * passes the door's checks is answered with a reply, which munus reads; one that fails a check is
 * answered with the refusal's status, which munus reads as no reply; each check refuses what it is
 * for; and a wake's call, made where the runtime's card says it may be woken, passes the same
 * checks and is answered `ok`. Beside them, the door's comparison of a digest.
 */

import assert from "node:assert/strict";
import type { IncomingHttpHeaders } from "node:http";
import { test } from "node:test";

import { Door, called, reply, same } from "../src/door.ts";
import { DoorRefused, doorRefused } from "../src/errors.ts";
import type { Bell } from "../src/wire/bell.ts";
import type { Call } from "../src/wire/call.ts";
import type { Handler, Rang } from "./doorway.ts";
import { bytes, digested, doorway, fields, laptop, opened, taken, text } from "./doorway.ts";
import { registered, served } from "./served.ts";

const server = served(true);

/** A check that lets in only the token `the-plane`. */
function plane(token: string | undefined): boolean {
  return token === "the-plane";
}

/** A door whose check is `verified` and whose clock reads `now`. */
function at(now: number, verified: (token: string | undefined) => boolean = laptop): Door {
  return new Door({ verified, now: () => now });
}

/** The first task a receipt opened. */
function fact(receipt: { readonly opened: readonly { readonly fact: string }[] }): string {
  return receipt.opened[0]?.fact ?? "";
}

/** The `counts_until` of what came, as a number. */
function until(rang: Rang): number {
  return Number(fields(rang)["counts_until"]);
}

/** What a refusal says of itself: what it refused, by which check, and its status. */
function said(error: unknown): unknown {
  return doorRefused(error) ? [error.what, error.check, error.status] : error;
}

/** What reading `came` with `read` is refused as, or `undefined` where it passes. */
async function refusedAs(read: Promise<Bell | Call>): Promise<unknown> {
  try {
    await read;
  } catch (error) {
    return said(error);
  }
  return undefined;
}

/**
 * A doorway's handler: the door's checks of each bell, then `word` as its reply, or the refusal's
 * status where a check refuses it.
 */
function answering(door: Door, word: "taken" | "refused" | "gone"): Handler {
  return async (rang) => {
    try {
      await door.bell(rang.headers, rang.body);
    } catch (error) {
      if (error instanceof DoorRefused) {
        return [error.status, "{}"];
      }
      throw error;
    }
    return [200, reply(word)];
  };
}

/**
 * The calls a doorway's handler took, and the handler: each wake's call checked and answered
 * `ok`, each bell checked and answered `taken`, and a refused one answered its status.
 */
function waking(door: Door): [Call[], Handler] {
  const calls: Call[] = [];
  return [
    calls,
    async (rang) => {
      try {
        if (text(rang.body).includes('"wake"')) {
          calls.push(await door.call(rang.headers, rang.body));
          return [200, called()];
        }
        await door.bell(rang.headers, rang.body);
      } catch (error) {
        if (error instanceof DoorRefused) {
          return [error.status, "{}"];
        }
        throw error;
      }
      return [200, reply("taken")];
    },
  ];
}

/**
 * A bell that passes the door's checks and is answered `taken` gives the runtime the task, which
 * its turn pulls and answers, and the sender's wait sees it end.
 *
 * Scenario: a runtime registers a region and opens its door; ana sends a task to a key of it; the
 * clock moves a second on, and the door checks the bell and answers `taken`; once the task reads
 * `taken`, the runtime's turn at the key pulls it and answers it; ana waits on the task.
 *
 * Expected behavior:
 * - the door got one bell, of the task at the key, its first attempt, answered 200;
 * - the turn's pull showed ana's message;
 * - ana's wait answers `ended`, the task closed, completed by its answer.
 */
test("a bell that passes the checks answered taken hands the task to the runtime's turn", async () => {
  const [ana, seat] = await registered(server(), "ana");
  const moment = (await server().moved(0)) + 1;
  const door = await doorway(answering(at(moment), "taken"));
  let shown: unknown;
  try {
    const [runtime, region] = await opened(server(), door);
    const task = fact(await ana.send(seat, `${region}/k1`, "status?"));
    const taking = taken(ana, seat, task);
    await server().moved(moment);
    const [rang] = await door.bells(1);
    await taking;
    await runtime.turn(`${region}/k1`).run(async (turn) => {
      shown = (await turn.pull([task])).shown[0]?.message.text;
      await turn.answer(task, "done");
    });
    const waited = await ana.waitTask(seat, task, { seconds: 0 });
    const bell = fields(rang ?? { headers: {}, body: bytes("{}") });
    const seen = waited.seen[0]?.task;

    assert.deepEqual([bell["task"], bell["address"], bell["attempt"]], [task, `${region}/k1`, "1"]);
    assert.deepEqual([waited.waited, seen?.ending, seen?.detail], ["ended", "completed", "answer"]);
  } finally {
    await door.close();
  }
  assert.deepEqual(door.answered, [200]);
  assert.equal(shown, "status?");
});

/**
 * Each of the door's checks refuses a bell munus rang, changed in what that check is for.
 *
 * Scenario: a bell is rung at a door that takes it; then the door's checks read it again, as it
 * came and changed: its body altered; its digest left out; a check that wants a token; an
 * `authorization` that is not a bearer token, or bears none, to a check that lets no token in; a
 * body of another shape with its own digest; and the door's clock at and past `counts_until`.
 *
 * Expected behavior:
 * - as it came, and at `counts_until`, it passes, the bell's fields read back;
 * - altered, and with no digest, refused `altered`, status 400;
 * - to the check that wants a token, refused `unsigned`, status 401;
 * - with an `authorization` that bears no token, `unsigned` though the check lets none in;
 * - of another shape, `malformed`, status 400;
 * - past `counts_until`, `stale`, status 409.
 */
test("each check refuses what it is for in a bell munus rang", async () => {
  const [ana, seat] = await registered(server(), "ana");
  const moment = (await server().moved(0)) + 1;
  const door = await doorway(answering(at(moment), "taken"));
  let task = "";
  let rang: Rang | undefined;
  try {
    const [, region] = await opened(server(), door);
    task = fact(await ana.send(seat, `${region}/k1`, "status?"));
    await server().moved(moment);
    [rang] = await door.bells(1);
  } finally {
    await door.close();
  }
  const { headers, body } = rang ?? { headers: {}, body: bytes("") };
  const last = until({ headers, body });
  const altered = bytes(text(body).replaceAll(task, "task-0"));
  const other = digested(headers, bytes('{"hand":"h","task":"t"}'));
  const undigested: IncomingHttpHeaders = { ...headers, "content-digest": undefined };
  const borne = (authorization: string): IncomingHttpHeaders => ({ ...headers, authorization });

  assert.equal((await at(moment).bell(headers, body)).task, task);
  assert.equal((await at(last).bell(headers, body)).counts_until, String(last));
  assert.deepEqual(
    [
      await refusedAs(at(moment).bell(headers, altered)),
      await refusedAs(at(moment).bell(undigested, body)),
      await refusedAs(at(moment, plane).bell(headers, body)),
      await refusedAs(at(moment).bell(borne(`Basic ${"x".repeat(8)}`), body)),
      await refusedAs(at(moment).bell(borne("Bearer "), body)),
      await refusedAs(at(moment).bell(other.headers, other.body)),
      await refusedAs(at(last + 1).bell(headers, body)),
    ],
    [
      ["bell", "altered", 400],
      ["bell", "altered", 400],
      ["bell", "unsigned", 401],
      ["bell", "unsigned", 401],
      ["bell", "unsigned", 401],
      ["bell", "malformed", 400],
      ["bell", "stale", 409],
    ],
  );
});

/**
 * A door whose clock has passed a bell's `counts_until` refuses it, and munus reads no reply.
 *
 * Scenario: a runtime's door whose clock reads 31 seconds past the hand's time, beyond the door's
 * wait of 30; ana sends a task to a key of it, and the clock moves a second on.
 *
 * Expected behavior:
 * - the door answered the bell 409, its `counts_until` before the door's clock;
 * - the task reads `waiting`: nothing took it.
 */
test("a bell past the time its reply counts is refused and the task stays untaken", async () => {
  const [ana, seat] = await registered(server(), "ana");
  const moment = (await server().moved(0)) + 1;
  const door = await doorway(answering(at(moment + 31), "taken"));
  let rang: Rang | undefined;
  let position: string | undefined;
  try {
    const [, region] = await opened(server(), door);
    const task = fact(await ana.send(seat, `${region}/k1`, "status?"));
    await server().moved(moment);
    [rang] = await door.bells(1);
    position = (await ana.readTask(seat, task)).task?.position;
  } finally {
    await door.close();
  }

  assert.deepEqual(door.answered, [409]);
  assert.ok(until(rang ?? { headers: {}, body: bytes("{}") }) < moment + 31);
  assert.equal(position, "waiting");
});

/**
 * A door's reply `refused` ends the task refused `declined`, and `gone` refused `gone`.
 *
 * Scenario: a runtime's door that answers `refused` for the key `k1` and `gone` for `k2`; ana sends
 * a task to each, and the clock moves a second on.
 *
 * Expected behavior:
 * - each task reads closed, refused: `declined` at `k1`, `gone` at `k2`.
 */
test("a reply of refused or gone ends the task refused with that reason", async () => {
  const [ana, seat] = await registered(server(), "ana");
  const moment = (await server().moved(0)) + 1;
  const checked = at(moment);
  const door = await doorway(async (rang) => {
    const bell = await checked.bell(rang.headers, rang.body);
    return [200, reply(bell.address.endsWith("/k1") ? "refused" : "gone")];
  });
  const ended: unknown[] = [];
  try {
    const [, region] = await opened(server(), door);
    const first = fact(await ana.send(seat, `${region}/k1`, "status?"));
    const second = fact(await ana.send(seat, `${region}/k2`, "status?"));
    await server().moved(moment);
    await door.bells(2);
    for (const task of [first, second]) {
      // oxlint-disable-next-line no-await-in-loop -- each wait in turn
      const seen = (await ana.waitTask(seat, task, { seconds: 5 })).seen[0]?.task;
      ended.push([seen?.ending, seen?.detail]);
    }
  } finally {
    await door.close();
  }

  assert.deepEqual(ended, [
    ["refused", "declined"],
    ["refused", "gone"],
  ]);
});

/**
 * A send that asks for a wake where the runtime's card says it may be woken is granted one, which
 * munus calls at the door; the door checks the call and answers `ok`.
 *
 * Scenario: a runtime registers a region, says on its card that it may be woken, and opens its
 * door; ana sends a task to the region's own seat asking for a wake; the clock moves a second on,
 * and the door answers the bell `taken` and the call `ok` (§8.4, rule 7).
 *
 * Expected behavior:
 * - the receipt says the wake was granted, with no reason;
 * - the door got a bell and a call, both answered 200;
 * - the call names the task as the wake, the region as its address, attempt 1, and an answer
 *   counting until the door's wait of 30 seconds has run out from the pass that called it: the
 *   send's own, or the one at the clock moved on, whichever came first.
 */
test("a send that asks for a wake is granted one and the door answers its call ok", async () => {
  const [ana, seat] = await registered(server(), "ana");
  const moment = (await server().moved(0)) + 1;
  const [calls, handler] = waking(at(moment));
  const door = await doorway(handler);
  let region = "";
  let sent: Awaited<ReturnType<typeof ana.send>> | undefined;
  try {
    [, region] = await opened(server(), door, true);
    sent = await ana.send(seat, region, "wake up", { wake: true });
    await server().moved(moment);
    await door.bells(2);
  } finally {
    await door.close();
  }
  const [call] = calls;

  assert.deepEqual(sent?.wake, { decision: "granted" });
  assert.deepEqual(door.answered, [200, 200]);
  assert.equal(calls.length, 1);
  assert.deepEqual(
    [call?.wake, call?.address, call?.attempt],
    [fact(sent ?? { opened: [] }), region, "1"],
  );
  const last = Number(call?.counts_until);
  assert.ok(moment - 1 + 30 <= last && last <= moment + 30, String(last));
});

/**
 * Each of the door's checks refuses a wake's call munus made, changed in what that check is for,
 * with the call's own refusal; and a call is no bell.
 *
 * Scenario: a call is made at a door that answers it `ok`; then the door's checks read it again,
 * as it came and changed: its body altered; a check that wants a token; read as a bell; and the
 * door's clock past `counts_until`.
 *
 * Expected behavior:
 * - as it came, it passes, the call's fields read back;
 * - altered, the call's `altered`; to the check that wants a token, the call's `unsigned`;
 * - read as a bell, the bell's `malformed`: a door that answers bells alone answers no call;
 * - past `counts_until`, the call's `stale`.
 */
test("each check refuses what it is for in a call munus made", async () => {
  const [ana, seat] = await registered(server(), "ana");
  const moment = (await server().moved(0)) + 1;
  const [, handler] = waking(at(moment));
  const door = await doorway(handler);
  let task = "";
  try {
    const [, region] = await opened(server(), door, true);
    task = fact(await ana.send(seat, region, "wake up", { wake: true }));
    await server().moved(moment);
    await door.bells(2);
  } finally {
    await door.close();
  }
  const { headers, body } = door.rung.find((rang) => text(rang.body).includes('"wake"')) ?? {
    headers: {},
    body: bytes(""),
  };
  const last = until({ headers, body });

  assert.equal((await at(moment).call(headers, body)).wake, task);
  assert.deepEqual(
    [
      await refusedAs(at(moment).call(headers, bytes(text(body).replaceAll(task, "task-0")))),
      await refusedAs(at(moment, plane).call(headers, body)),
      await refusedAs(at(moment).bell(headers, body)),
      await refusedAs(at(last + 1).call(headers, body)),
    ],
    [
      ["call", "altered", 400],
      ["call", "unsigned", 401],
      ["bell", "malformed", 400],
      ["call", "stale", 409],
    ],
  );
});

/**
 * The door compares a digest by a fold over every byte at equal lengths, so that two texts are
 * the same only where every byte is, and a length that differs is no match, without throwing.
 *
 * Scenario: a digest's text of base64, compared with itself; with a copy one byte off at each of
 * its places in turn; and with texts one byte shorter, one byte longer and empty.
 *
 * Expected behavior:
 * - itself is the same; every copy one byte off is not;
 * - each text of another length is not, and none throws.
 */
test("the door's comparison of a digest folds every byte and a length that differs is no match", () => {
  const digest = "47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=";
  const offs = Array.from({ length: digest.length }, (_, place) => {
    const off = String.fromCodePoint((digest.codePointAt(place) ?? 0) ^ 1);
    return `${digest.slice(0, place)}${off}${digest.slice(place + 1)}`;
  });

  assert.equal(same(digest, digest), true);
  assert.deepEqual(
    offs.map((off) => same(off, digest)),
    offs.map(() => false),
  );
  assert.deepEqual(
    [same(digest.slice(1), digest), same(`${digest}=`, digest), same("", digest)],
    [false, false, false],
  );
});
