// SPDX-License-Identifier: Apache-2.0
/**
 * Who can clear a refusal, `Refused.answers`, read as every reader of the wire reads it: the member
 * the problem carries as a member's name, one a later version adds kept as its text; where it
 * carries none or what is no member's name, a known reason's own, and `undefined` for a reason the
 * registry does not know; each from the wire's
 * examples of a problem and of a refusal's line, which every client reads, and never another
 * failure for it.
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import { Refused } from "../src/errors.ts";
import { NAME, REASONS } from "../src/reasons.ts";
import type { Problem } from "../src/wire/problem.ts";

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

/** A problem a later version wrote, and the one shape it is written back in. */
interface Newer {
  readonly example: string;
}

/** A line of the wire's valid outputs, of which a refusal's carries `error` and `fix`. */
interface Output {
  readonly error?: Omit<Problem, "type" | "status" | "title" | "fix"> & {
    readonly message: string;
  };
  readonly fix?: string;
}

/**
 * Each problem of the wire's examples, the valid ones and the newer ones, and each refusal's line
 * of its valid outputs made the problem a server would answer: its error's fields, its title the
 * message.
 */
function examples(): readonly Problem[] {
  const valid = lines(fixture("problem", "valid.ndjson")).map(
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the wire's own fixtures, which its tests hold to this shape
    (line) => JSON.parse(line) as Problem,
  );
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the wire's own fixture, which its tests hold to this shape
  const cases = JSON.parse(fixture("problem", "newer.json")) as readonly Newer[];
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the wire's own fixtures, which its tests hold to this shape
  const newer = cases.map((one) => JSON.parse(one.example) as Problem);
  const outputs = lines(fixture("output", "valid.ndjson")).flatMap((line): Problem[] => {
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the wire's own fixtures, which its tests hold to this shape
    const output = JSON.parse(line) as Output;
    if (output.error === undefined) {
      return [];
    }
    const { message, ...error } = output.error;
    const page = `https://w3id.org/munus/reasons/${error.reason}`;
    return [{ ...error, type: page, status: 409, title: message, fix: output.fix ?? "" }];
  });
  return [...valid, ...newer, ...outputs];
}

/**
 * Who can clear the refusal `problem` gives, by the wire's rule: the member it carries as a
 * member's name, or, where it carries none or anything else, its reason's own where the registry
 * knows it.
 */
function member(problem: Problem): string | undefined {
  const carried: unknown = problem.answers;
  if (typeof carried === "string" && NAME.test(carried)) {
    return carried;
  }
  return Object.hasOwn(REASONS, problem.reason) ? REASONS[problem.reason]?.answers : undefined;
}

/**
 * Each refusal of the wire's examples says who can clear it as its line does.
 *
 * Scenario: the wire's problems, valid and newer, among them `pair` carrying `owner`, `pair`
 * carrying a member this version does not know, `pair` carrying an object and `Owner`, neither a
 * member's name, and a reason it does not know carrying none; and each refusal's line of its
 * valid outputs, made a problem.
 *
 * Expected behavior:
 * - each is a `Refused` whose `answers` is the member its line carries, a later one as its text;
 *   `pair`'s own, `caller`, for the object and `Owner`; or `undefined` where it carries none for
 *   a reason the registry does not know.
 */
test("each refusal of the wire's examples gives the member its line carries", () => {
  const problems = examples();
  const answered = new Set(
    problems.map((problem) => {
      const refusal = new Refused(problem);
      assert.equal(refusal.kind, "refused");
      assert.equal(refusal.answers, member(problem), JSON.stringify(problem));
      return refusal.answers;
    }),
  );

  assert.ok(problems.length > 10);
  assert.ok(answered.has("owner"));
  assert.ok(answered.has("a_later_member"));
  assert.ok(answered.has(undefined));
  assert.ok(!answered.has("Owner"));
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
