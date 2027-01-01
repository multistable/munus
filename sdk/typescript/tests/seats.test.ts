// SPDX-License-Identifier: Apache-2.0
/**
 * A runtime's seat and an owner's roles, against a live server in development: the take of a seat
 * that registers, its hold, a replica that joins it and a newer start that replaces it; the
 * owner's `rule`; a registration's door and card, the card read by another; and the release of a
 * registration.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { refused } from "../src/errors.ts";
import { named, registered, served } from "./served.ts";

const server = served();

/**
 * A runtime's registration of a prefix reads back as its hold, and a replica presenting its
 * incarnation joins it.
 *
 * Scenario: a runtime registers `review/cases-…`, whose role matches by prefix; it reads the hold
 * its take began; a replica registers presenting incarnation 1.
 *
 * Expected behavior:
 * - the hold reads live at incarnation 1, covering a prefix;
 * - the replica's take lands on the same hold.
 */
test("a registration of a prefix reads as its hold, and a replica joins it", async () => {
  const runtime = server().client(named("runtime"));
  const seat = `review/${named("cases")}`;

  const hold = (await runtime.register(seat)).opened[0]?.fact ?? "";
  const seen = (await runtime.readHold(seat, hold)).hold;
  const joined = (await runtime.register(seat, { incarnation: "1" })).opened[0]?.fact;

  assert.deepEqual([seen?.incarnation, seen?.prefix, joined], ["1", true, hold]);
});

/**
 * Each act of a client whose registration a newer start replaced is refused, and the newer client
 * goes on with its task.
 *
 * Scenario: ana sends bo a task, and bo takes it; another client of bo's registers the same seat;
 * the first answers the task, sends and attends a turn; the second answers it; then the first
 * registers again, and sends.
 *
 * Expected behavior:
 * - the first client's answer, send and attend are each refused `superseded`;
 * - the second client's answer lands, and so does the first's send once it has registered again.
 */
test("a replaced client's acts are refused, and the newer one goes on", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [first, seat] = await registered(server(), "bo");
  const task = (await ana.send(from, seat, "status?")).opened[0]?.fact ?? "";
  await first.take(seat, task);
  const second = server().client(first.principal);

  await second.register(seat);
  const refusals = [
    await first.answer(seat, task, "late").catch((error: unknown) => error),
    await first.send(seat, from, "hi").catch((error: unknown) => error),
    await first.attend(seat, "n-1").catch((error: unknown) => error),
  ];
  await second.answer(seat, task, "green");
  await first.register(seat);
  const back = await first.send(seat, from, "back");

  assert.ok(refusals.every((error) => refused(error, "superseded")));
  assert.notEqual((await second.readTask(seat, task)).task?.ending, undefined);
  assert.equal(back.opened[0]?.kind, "task");
});

/**
 * A client whose registration a newer start replaced, and that sends that registration again under
 * its id, is answered with the hold it began and still acts under the start it had.
 *
 * Scenario: bo's client registers a seat under an id of its own; another client of bo's registers
 * the same seat; the first sends its registration again under the same id; then each sends.
 *
 * Expected behavior:
 * - the registration sent again is answered with the same hold, and names no incarnation;
 * - the first client's send is refused `superseded`, and the second's opens a task.
 */
test("a replaced client that sends its registration again stays replaced", async () => {
  const [, from] = await registered(server(), "ana");
  const [first, seat] = await registered(server(), "bo");
  const mine = named("start");
  const began = await first.register(seat, { id: mine });
  const second = server().client(first.principal);
  await second.register(seat);

  const again = await first.register(seat, { id: mine });
  const late = await first.send(seat, from, "late").catch((error: unknown) => error);
  const on = await second.send(seat, from, "on");

  assert.deepEqual([again.opened, again.incarnation], [began.opened, undefined]);
  assert.ok(refused(late, "superseded"), String(late));
  assert.equal(on.opened[0]?.kind, "task");
});

/**
 * A client that registered a seat twice, the first hold released, and was then replaced stays
 * replaced when it sends both registrations again, the ended hold's first.
 *
 * Scenario: bo's client registers a seat, releases it and registers it again, each under an id of
 * its own; another client of bo's registers the seat; the first sends its two registrations again
 * in their order, then sends.
 *
 * Expected behavior:
 * - the send is refused `superseded`.
 */
test("a replaced client that sends both its registrations again stays replaced", async () => {
  const [, from] = await registered(server(), "ana");
  const [first, seat] = await registered(server(), "bo");
  const [one, two] = [named("start"), named("start")];
  const ended = (await first.register(seat, { id: one })).opened[0]?.fact ?? "";
  await first.release(seat, { hold: ended });
  await first.register(seat, { id: two });
  await server().client(first.principal).register(seat);

  await first.register(seat, { id: one });
  await first.register(seat, { id: two });
  const late = await first.send(seat, from, "late").catch((error: unknown) => error);

  assert.ok(refused(late, "superseded"), String(late));
});

/**
 * A client whose hold ended, and that sends again, under its id, the registration by which another
 * client began the next hold, acts under that hold, though the answer names no incarnation.
 *
 * Scenario: bo's client registers a seat and releases it; a second client of bo's registers it
 * under an id, and a third starts anew; the first sends the second's registration under its id,
 * then sends.
 *
 * Expected behavior:
 * - the registration's answer names no incarnation;
 * - the send opens a task.
 */
test("a client told no start of a later hold acts under it", async () => {
  const [, from] = await registered(server(), "ana");
  const [first, seat] = await registered(server(), "bo");
  const ended = (await first.register(seat)).opened[0]?.fact ?? "";
  await first.release(seat, { hold: ended });
  const theirs = named("start");
  await server().client(first.principal).register(seat, { id: theirs });
  await server().client(first.principal).register(seat);

  const again = await first.register(seat, { id: theirs });
  const on = await first.send(seat, from, "on");

  assert.equal(again.incarnation, undefined);
  assert.equal(on.opened[0]?.kind, "task");
});

/**
 * A take of a seat says no start it is made under, though its client registered a seat above it:
 * it is judged as any take, and the seat that registration covers is full.
 *
 * Scenario: a runtime registers `review/cases-…`, whose role matches by prefix; then a seat under
 * it.
 *
 * Expected behavior:
 * - the second take is refused `full`.
 */
test("a take of a seat under one registered says no start", async () => {
  const runtime = server().client(named("runtime"));
  const seat = `review/${named("cases")}`;
  await runtime.register(seat);

  await assert.rejects(runtime.register(`${seat}/c1`), (error: unknown) => refused(error, "full"));
});

/**
 * A role the owner declares for named principals admits each of them and no other, and a later
 * rule of the role naming another replaces them, ending no hold.
 *
 * Scenario: the owner rules a role of its own, keyed, eligible to ana and bo, in that order; ana
 * registers one of its seats, bo another, then cy a third; the owner rules the role again,
 * eligible to cy alone; cy registers again, ana a fourth seat, and ana reads the hold she began.
 *
 * Expected behavior:
 * - ana's take lands and so does bo's;
 * - cy's first take is refused `not_eligible`, with its words;
 * - after the second rule, cy's take lands, and ana's is refused `not_eligible`;
 * - ana's first hold still reads live.
 */
test("a rule naming principals admits each alone, and a later rule replaces them", async () => {
  const role = `desk${crypto.randomUUID().slice(0, 8)}`;
  const [anaName, boName, cyName] = ["ana", "bo", "cy"].map((who) => named(who));
  const owner = server().client("owner");
  const [ana, bo, cy] = [anaName, boName, cyName].map((who) => server().client(who));

  await owner.rule(role, { eligible: [anaName ?? "", boName ?? ""], scope: "key" });
  const held = (await ana?.register(`${role}/a`))?.opened[0]?.fact ?? "";
  await bo?.register(`${role}/b`);
  const before = await cy?.register(`${role}/c`).catch((error: unknown) => error);
  await owner.rule(role, { eligible: [cyName ?? ""] });
  await cy?.register(`${role}/c`);
  const after = await ana?.register(`${role}/d`).catch((error: unknown) => error);
  const seen = (await ana?.readHold(`${role}/a`, held))?.hold;

  assert.equal(
    refused(before, "not_eligible") ? before.why : before,
    "The role does not admit the principal that would take its seat.",
  );
  assert.ok(refused(after, "not_eligible"));
  assert.equal(seen?.live, true);
});

/**
 * `any`, the bare word, admits every principal; in a list it names a principal so called: on the
 * wire a list is always principals.
 *
 * Scenario: the owner rules a role of its own, keyed, eligible to `["any"]`; ana registers one of
 * its seats; the owner rules the role again, eligible `"any"`; ana registers again.
 *
 * Expected behavior:
 * - under `["any"]`, ana's take is refused `not_eligible`;
 * - under `"any"`, ana's take lands.
 */
test("any alone opens a role, and any in a list names a principal", async () => {
  const role = `open${crypto.randomUUID().slice(0, 8)}`;
  const owner = server().client("owner");
  const ana = server().client(named("ana"));

  await owner.rule(role, { eligible: ["any"], scope: "key" });
  await assert.rejects(ana.register(`${role}/a`), (error: unknown) =>
    refused(error, "not_eligible"),
  );
  await owner.rule(role, { eligible: "any" });
  const receipt = await ana.register(`${role}/a`);

  assert.notDeepEqual(receipt.opened, []);
});

/**
 * `eligible` is `any` or a list of one principal at least: the client refuses another text, and
 * an empty list, before anything is sent.
 *
 * Scenario: the owner rules a role of its own with `eligible` the text `pf:runner-1`, as a caller
 * without the types may give it, then an empty list; then `["ana", "bo"]`; ana registers one of
 * its seats.
 *
 * Expected behavior:
 * - each of the first two throws `RangeError` before it is sent, the first naming the principal as
 *   a list would;
 * - the last rule lands, and ana's take lands under it.
 */
test("a rule whose eligible is another text or names nobody is refused before it is sent", async () => {
  const role = `named${crypto.randomUUID().slice(0, 8)}`;
  const owner = server().client("owner");
  const ana = server().client("ana");
  const text: unknown = "pf:runner-1";

  const refusals = [
    // @ts-expect-error a text for `eligible`, as a caller without the types may give it (TS2322)
    await owner.rule(role, { eligible: text, scope: "key" }).catch((error: unknown) => error),
    await owner.rule(role, { eligible: [], scope: "key" }).catch((error: unknown) => error),
  ];
  await owner.rule(role, { eligible: ["ana", "bo"], scope: "key" });
  const receipt = await ana.register(`${role}/a`);

  assert.ok(refusals.every((error) => error instanceof RangeError));
  assert.match(String(refusals[0]), /a principal is named as \["pf:runner-1"\]/u);
  assert.match(String(refusals[1]), /`eligible` names one principal at least, or is `any`/u);
  assert.notDeepEqual(receipt.opened, []);
});

/**
 * A registration's door and card are kept as its runtime states them.
 *
 * Scenario: a runtime registers `review/cases-…`; it opens its door at a URL on 127.0.0.1 with a
 * wait of 30 seconds and two hands at once, then states its card, a wait of 30 seconds and a hand
 * repeated safe.
 *
 * Expected behavior:
 * - the door is kept at that URL, with that wait and those hands at once;
 * - the card is kept, of the registration.
 */
test("a registration's door and card are kept", async () => {
  const runtime = server().client(named("runtime"));
  const seat = `review/${named("cases")}`;
  const hold = (await runtime.register(seat)).opened[0]?.fact ?? "";

  const door = await runtime.door(hold, "http://127.0.0.1:9/bell", { wait: 30, atOnce: 2 });
  const card = await runtime.card(hold, { wait: 30, repeatSafe: true });

  assert.deepEqual([door.url, door.wait, door.at_once], ["http://127.0.0.1:9/bell", "30", "2"]);
  assert.equal(card.registration, hold);
});

/**
 * A card's words come back whole to a reader who holds no seat there, and a card given again
 * stands in place of the one before, each answered as it then stands.
 *
 * Scenario: bo registers a seat of his own and gives its card with every word and that he may be
 * woken. Ana reads the card; bo gives another that says a version alone, and ana reads it again.
 * Ana also reads the card of an address nobody serves.
 *
 * Expected behavior:
 * - the first card is answered whole, with its registration, and the first read sees every word,
 *   each as given, with `wakeable`, and no registration;
 * - the second is answered, and read, as the version alone, with no `wakeable`;
 * - the address nobody serves reads as `nothing`.
 */
test("a card says what its address is for, and is read by another", async () => {
  const [asker, from] = await registered(server(), "ana");
  const runtime = server().client(named("bo"));
  const seat = `agent/${runtime.principal ?? ""}`;
  const hold = (await runtime.register(seat)).opened[0]?.fact ?? "";
  const skill = { id: "sums", summary: "Adds whole numbers.", tags: ["numbers"] };

  const kept = await runtime.card(hold, {
    wakeable: true,
    name: "Sums",
    summary: "Answers sums.",
    version: "2",
    skills: [skill],
    accepts: ["text/plain"],
    gives: ["text/plain", "application/json"],
  });
  const whole = await asker.readCard(from, seat);
  const keptAgain = await runtime.card(hold, { version: "3" });
  const again = await asker.readCard(from, seat);
  const nobody = await asker.readCard(from, `${seat}-nobody`);

  const stands = {
    name: "Sums",
    summary: "Answers sums.",
    version: "2",
    skills: [skill],
    accepts: ["text/plain"],
    gives: ["text/plain", "application/json"],
    wakeable: true,
  };
  assert.deepEqual(kept, { registration: hold, ...stands });
  assert.deepEqual(whole, { card: stands });
  assert.deepEqual(keptAgain, { registration: hold, version: "3" });
  assert.deepEqual(again, { card: { version: "3" } });
  assert.deepEqual(nobody, { nothing: {} });
});

/**
 * A text given for a card's list is the caller's mistake, refused where it is made and never sent
 * a letter at a time.
 *
 * Scenario: a card that gives a text for each of its three lists, one at a time, as a caller
 * without the types may, of a hold that is no one's.
 *
 * Expected behavior:
 * - each throws `RangeError`, naming the field, and not the server's refusal of the hold.
 */
test("a text for a card's list is refused before anything is sent", async () => {
  const ana = server().client("ana");
  const text: unknown = "text/plain";

  const refusals = await Promise.all(
    ["skills", "accepts", "gives"].map((field) =>
      ana.card("hold-0", { [field]: text }).catch((error: unknown) => error),
    ),
  );

  assert.deepEqual(
    refusals.map((error) => (error instanceof RangeError ? error.message.split(" is ")[0] : error)),
    ["`skills`", "`accepts`", "`gives`"],
  );
});

/**
 * A registration of a prefix ends at its release, and another principal takes the seat.
 *
 * Scenario: one runtime registers a seat under `review`; a second tries to, then the first
 * releases the hold its take began, and the second registers the seat again.
 *
 * Expected behavior:
 * - the second's first try is refused `full`, and its second begins a hold of its own.
 */
test("a released registration leaves its seat to another principal", async () => {
  const [first, second] = [named("runtime"), named("runtime")].map((who) => server().client(who));
  const seat = `review/${named("cases")}`;
  const hold = (await first?.register(seat))?.opened[0]?.fact ?? "";

  await assert.rejects(second?.register(seat) ?? Promise.resolve(), (error: unknown) =>
    refused(error, "full"),
  );
  await first?.release(seat, { hold });
  const anew = (await second?.register(seat))?.opened[0]?.fact;

  assert.notEqual(anew, hold);
});
