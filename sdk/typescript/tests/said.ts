// SPDX-License-Identifier: Apache-2.0
/**
 * Everything an error says, for a test that holds a secret out of it: its text, each of its own
 * fields, its JSON, and the same of each error behind it, by its `cause`.
 */

/** `value` as text: itself where it is one, else its JSON, else what `String` gives. */
function written(value: unknown): string {
  if (typeof value === "string") {
    return value;
  }
  try {
    return JSON.stringify(value) ?? String(value);
  } catch {
    return String(value);
  }
}

/** Everything `error` says: its text, each own field, its JSON, and so of each `cause` behind it. */
export function said(error: unknown): string {
  const words: string[] = [];
  const seen = new Set<unknown>();
  let behind: unknown = error;
  while (typeof behind === "object" && behind !== null && !seen.has(behind)) {
    seen.add(behind);
    words.push(behind instanceof Error ? String(behind) : "", written(behind));
    for (const key of Reflect.ownKeys(behind)) {
      words.push(written(Reflect.get(behind, key)));
    }
    behind = Reflect.get(behind, "cause");
  }
  if (words.length === 0) {
    words.push(written(error));
  }
  return words.join("\n");
}
