// SPDX-License-Identifier: Apache-2.0
/**
 * Who can clear a refusal, `Refused.answers`, read as every reader of the wire reads it: the member
 * the problem carries as a member's name, one a later version adds kept as its text; where it
 * carries none or what is no member's name, a known reason's own, and `undefined` for a reason the
 * registry does not know; each from the wire's examples of a problem and of a refusal's line, which
 * every client reads, answered to a read by a listener on the loopback, and never another failure
 * for it.
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import { Client } from "../src/client.ts";
import { Refused } from "../src/errors.ts";
import { NAME, REASONS } from "../src/reasons.ts";
import { listening } from "./listener.ts";

/** The members this version knows, which a reason of the registry names one of. */
const MEMBERS: ReadonlySet<string> = new Set(["caller", "owner", "operator"]);

/** The text of the wire's fixture `file`, under `crates/wire/fixtures/`. */
function fixture(...file: readonly string[]): string {
  return readFileSync(
    join(import.meta.dirname, "..", "..", "..", "crates", "wire", "fixtures", ...file),
    "utf8",
  );
}

/** The lines of `text`, one value of JSON each. */
function lines(text: string): readonly string[] {
  return text.split("\n").filter((line) => line !== "");
}

/** `value`'s fields where it is a JSON object, else none. */
function fieldsOf(value: unknown): Readonly<Record<string, unknown>> | undefined {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return undefined;
  }
  return Object.fromEntries(Object.entries(value));
}

/**
 * Each problem of the wire's examples as the text a server answers, the valid ones and the newer
 * ones, and each refusal's line of its valid outputs made the problem a server would answer: its
 * error's fields, its title the message; a `transient` one is left out, as a read tries it again
 * rather than failing on it.
 */
function examples(): readonly string[] {
  const valid = lines(fixture("problem", "valid.ndjson"));
  const cases: unknown = JSON.parse(fixture("problem", "newer.json"));
  const newer = (Array.isArray(cases) ? cases : []).map((one: unknown) =>
    String(fieldsOf(one)?.["example"]),
  );
  const outputs = lines(fixture("output", "valid.ndjson")).flatMap((line) => {
    const output = fieldsOf(JSON.parse(line));
    const error = fieldsOf(output?.["error"]);
    if (output === undefined || error === undefined || error["code"] === "transient") {
      return [];
    }
    const { message, ...fields } = error;
    const page = `https://w3id.org/munus/reasons/${String(fields["reason"])}`;
    const fix = output["fix"] ?? "";
    return [JSON.stringify({ ...fields, type: page, status: 409, title: message, fix })];
  });
  return [...valid, ...newer, ...outputs];
}

/**
 * Who can clear the refusal the problem `text` gives, by the wire's rule: the member it carries as
 * a member's name, or, where it carries none or anything else, its reason's own where the registry
 * knows it.
 */
function member(text: string): string | undefined {
  const problem = fieldsOf(JSON.parse(text));
  const carried = problem?.["answers"];
  if (typeof carried === "string" && NAME.test(carried)) {
    return carried;
  }
  const reason = String(problem?.["reason"]);
  return Object.hasOwn(REASONS, reason) ? REASONS[reason]?.answers : undefined;
}

/** What a read fails with where a listener answers it the problem `text`, at its status. */
async function answered(text: string): Promise<unknown> {
  const status = Number(fieldsOf(JSON.parse(text))?.["status"]);
  const listener = await listening({ status, type: "application/problem+json", body: text });
  const client = new Client({
    server: listener.url,
    token: () => "dev_0123",
    principal: "ana",
    pause: 10,
    longest: 10,
    deadline: 300,
  });
  try {
    return await client.read("agent/ana", { seat: "agent/ana" }).then(
      () => undefined,
      (error: unknown) => error,
    );
  } finally {
    await listener.close();
  }
}

/**
 * Each refusal of the wire's examples says who can clear it as its line does.
 *
 * Scenario: a listener answers a read with each problem of the wire's examples, as the text the
 * wire gives: the valid and newer problems, among them `pair` carrying `owner`, `pair` carrying a
 * member this version does not know, `pair` carrying an object and `Owner`, neither a member's
 * name, and a reason it does not know carrying none; and each refusal's line of the valid outputs
 * that is not `transient`, made a problem.
 *
 * Expected behavior:
 * - each read fails `Refused`, never another failure for its member;
 * - its `answers` is the member its line carries, a later one as its text; `pair`'s own, `caller`,
 *   for the object and `Owner`; or `undefined` where it carries none for a reason the registry
 *   does not know.
 */
test("each refusal of the wire's examples gives the member its line carries", async () => {
  const texts = examples();
  const members = new Set<string | undefined>();
  for (const text of texts) {
    const failure = await answered(text);
    assert.ok(failure instanceof Refused, text);
    assert.equal(failure.answers, member(text), text);
    members.add(failure.answers);
  }

  assert.ok(texts.length > 10);
  assert.ok(texts.some((text) => text.includes('"answers":{')));
  assert.ok(members.has("owner"));
  assert.ok(members.has("a_later_member"));
  assert.ok(members.has(undefined));
  assert.ok(!members.has("Owner"));
});

/**
 * A refusal whose problem carries no member, as an older server writes it, gives its reason's.
 *
 * Scenario: for each reason of `REASONS`, a problem with no `answers`; and one of a reason the
 * registry does not know, with none.
 *
 * Expected behavior:
 * - each known reason's refusal gives the member its entry names, one of `caller`, `owner` and
 *   `operator`;
 * - the unknown reason's gives `undefined`.
 */
test("a known reason whose problem carries no member gives its own", () => {
  for (const [name, reason] of Object.entries(REASONS)) {
    const refusal = new Refused({
      type: `https://w3id.org/munus/reasons/${name}`,
      status: 409,
      title: reason.message,
      code: reason.code,
      reason: name,
      details: {},
      fix: reason.fix,
    });

    assert.equal(refusal.answers, reason.answers, name);
    assert.ok(MEMBERS.has(reason.answers), name);
  }

  const later = new Refused({
    type: "https://example.org/a_later_reason",
    status: 409,
    title: "A later refusal.",
    code: "refused",
    reason: "a_later_reason",
    details: {},
    fix: "Do as a later version says.",
  });
  assert.equal(later.answers, undefined);
});
