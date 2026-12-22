// SPDX-License-Identifier: Apache-2.0
/**
 * Three faults held in place, each silenced on its line by the one directive that names its rule
 * or its code, so that the rule cannot be switched off unseen: a directive that silences nothing
 * is itself refused, by oxlint (`reportUnusedDisableDirectives`) or by the compiler (TS2578). The
 * stage `typescript` reads this file as it reads the member's own; nothing imports it. An export
 * that states no type is not held here: the compiler's directive does not silence what isolated
 * declarations refuse.
 */

/** A closed sum of two members. */
type Planted = "one" | "two";

/** A promise left unhandled by `void`, which type-aware linting alone refuses. */
export function voided(): void {
  // oxlint-disable-next-line typescript/no-floating-promises -- planted: a voided promise, refused while type-aware linting is on
  void Promise.resolve();
}

/** A switch over a closed sum that misses an arm and names no default. */
export function missed(planted: Planted): string {
  // oxlint-disable-next-line typescript/switch-exhaustiveness-check -- planted: the arm `two` missing, refused while the check is on
  switch (planted) {
    case "one":
      return "one";
  }
  return "none";
}

// @ts-expect-error planted: an enum, which a file that Node runs by removing its types cannot hold (TS1294)
enum Held {
  One = 1,
}

/** The enum, so that it is used. */
export const HELD: number = Held.One;
