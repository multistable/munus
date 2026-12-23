// SPDX-License-Identifier: Apache-2.0
/**
 * The member's generator: writes its types from the wire's published schemas, its reasons from the
 * wire's registry, and its examples from the wire's fixtures, never by hand: `src/wire/`, one module
 * for each schema of `crates/wire/schemas/`, and its `index.ts`; `src/reasons.ts`, from
 * `crates/wire/registry.v1.json`; and `tests/examples.ts`, each valid and newer example of
 * `crates/wire/fixtures/` given to its type, which the compiler checks.
 *
 * Run from `sdk/typescript`: `node gen.ts` writes them; `node gen.ts --check` writes nothing, names
 * each file that differs from what it would write, and exits 1 where one does. The suite runs the
 * same check (`tests/generated.test.ts`).
 *
 * The mapping is the Python client's generator's, rule for rule: a schema's object of named
 * properties is an `interface`, a property it does not require optional; a sum of constants is a
 * union of literals; any other sum the union of its branches' types, a keyed branch named for its
 * key; a list an array; an object of free keys an index signature; and what a schema leaves open
 * `Json`. Where a sum's branches are each keyed by one property, each names the others' keys as
 * `never`, so that an object of two keys is none of them; and an open branch of free keys names
 * them so too. A name open on the wire, a member or any other text, keeps its members as literals
 * beside `string & {}`. Each definition keeps the schema's description as its comment. The output
 * depends on the wire's files alone, in a fixed order.
 */

import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  realpathSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, relative } from "node:path";

/** A value of JSON, as a schema or a fixture holds it, never changed once read. */
export type Value =
  null | boolean | number | string | readonly Value[] | { readonly [key: string]: Value };

/** A schema, or a part of one, as read. */
export type Schema = { readonly [key: string]: Value };

const HERE: string = import.meta.dirname;
const WIRE: string = join(HERE, "..", "..", "crates", "wire");
// Split, so that `reuse` does not read this line as a licence of the generator's own.
const HEADER: string = ["// SPDX", "-License-Identifier: Apache-2.0"].join("");

/** Each scalar type of a schema, as TypeScript names it. */
const SCALARS: ReadonlyMap<string, string> = new Map([
  ["string", "string"],
  ["integer", "number"],
  ["number", "number"],
  ["boolean", "boolean"],
  ["null", "null"],
]);

/** The JSON value that the file at `path` holds. */
function read(path: string): Value {
  return parse(readFileSync(path, "utf8"));
}

/** The JSON value that `text` writes. */
function parse(text: string): Value {
  const value: unknown = JSON.parse(text);
  if (!isValue(value)) {
    throw new TypeError("JSON's parser gave what is no value of JSON");
  }
  return value;
}

/** Whether `value` is a value of JSON, as JSON's parser gives one. */
function isValue(value: unknown): value is Value {
  if (value === null || ["boolean", "number", "string"].includes(typeof value)) {
    return true;
  }
  if (Array.isArray(value)) {
    return value.every((item) => isValue(item));
  }
  return typeof value === "object" && Object.values(value).every((item) => isValue(item));
}

/** Whether `value` is a list of values. */
function isList(value: Value | undefined): value is readonly Value[] {
  return Array.isArray(value);
}

/** `value` as a text: itself where it is one, else as JSON writes it. */
function textOf(value: Value | undefined): string {
  return typeof value === "string" ? value : JSON.stringify(value ?? null);
}

/** The text of the file at `path`, or none where there is no such file. */
function readIfAny(path: string): string | undefined {
  return existsSync(path) ? readFileSync(path, "utf8") : undefined;
}

/** `text`, a name of the wire, in the form of a type's name. */
function camel(text: string): string {
  return text
    .replaceAll("-", "_")
    .split("_")
    .filter((part) => part !== "")
    .map((part) => part.slice(0, 1).toUpperCase() + part.slice(1))
    .join("");
}

/** `text` as the lines of a doc comment of at most 100 characters. */
function comment(text: Value | undefined): string[] {
  if (typeof text !== "string" || text.trim() === "") {
    return [];
  }
  const words = text.split(/\s+/u).filter((word) => word !== "");
  const lines: string[] = [];
  let line = " *";
  for (const word of words) {
    if (line.length + 1 + word.length > 100 && line !== " *") {
      lines.push(line);
      line = " *";
    }
    line += ` ${word}`;
  }
  lines.push(line);
  return ["/**", ...lines.map((each) => each.replaceAll("*/", "*\\/")), " */"];
}

/**
 * `value` as a literal of TypeScript, as JSON writes it but with U+2028 and U+2029 escaped: JSON
 * leaves them bare in a string, where the compiler counts each as a line's end, and a finding on
 * any line after it would name a line below the one a reader sees.
 */
function literal(value: Value | undefined): string {
  return JSON.stringify(value ?? null)
    .replaceAll("\u2028", "\\u2028")
    .replaceAll("\u2029", "\\u2029");
}

/** `key` as a property's name: bare where it is an identifier, else quoted. */
function property(key: string): string {
  return /^[A-Za-z_$][\w$]*$/u.test(key) ? key : literal(key);
}

/** `value` as a schema: an object, else none. */
function schemaOf(value: Value | undefined): Schema | undefined {
  return typeof value === "object" && value !== null && !isList(value) ? value : undefined;
}

/** `value` as a list of values: a list, else none. */
function listOf(value: Value | undefined): readonly Value[] | undefined {
  return isList(value) ? value : undefined;
}

/** The one key of an object of one property, which a keyed branch of a sum is; else none. */
function keyOf(branch: Value): string | undefined {
  const schema = schemaOf(branch);
  const properties = schemaOf(schema?.["properties"]);
  const keys = properties === undefined ? [] : Object.keys(properties);
  return schema?.["type"] === "object" && keys.length === 1 ? keys[0] : undefined;
}

/** The keys of every keyed branch of `branches`, those of a nested sum's too. */
function keysOf(branches: readonly Value[]): string[] {
  const keys: string[] = [];
  for (const branch of branches) {
    const nested = schemaOf(branch);
    const inner = listOf(nested?.["oneOf"]) ?? listOf(nested?.["anyOf"]);
    for (const key of inner === undefined ? [keyOf(branch)] : keysOf(inner)) {
      if (key !== undefined && !keys.includes(key)) {
        keys.push(key);
      }
    }
  }
  return keys;
}

/** The named properties of `schema`, where it names any. */
function propertiesOf(schema: Schema): Schema | undefined {
  const properties = schemaOf(schema["properties"]);
  return properties !== undefined && Object.keys(properties).length > 0 ? properties : undefined;
}

/** The lines that name each of `keys` as a property an object of this kind never holds. */
function never(keys: readonly string[], held: readonly string[]): string[] {
  return keys.filter((key) => !held.includes(key)).map((key) => `  ${property(key)}?: never;`);
}

/** One schema's module: its definitions, in the order written. */
class Module {
  readonly schema: Schema;
  readonly file: string;
  readonly defs: Schema;
  readonly written: Map<string, string[]> = new Map();
  readonly order: string[] = [];

  constructor(schema: Schema, file: string) {
    this.schema = schema;
    this.file = file;
    this.defs = schemaOf(schema["$defs"]) ?? {};
  }

  /** The type a `$ref` of the schema names, written once its definition is; throws where none is. */
  nameOf(ref: string): string {
    const name = ref.slice(ref.lastIndexOf("/") + 1);
    const definition = schemaOf(this.defs[name]);
    if (definition === undefined) {
      throw new Error(
        `The reference \`${ref}\` of \`crates/wire/schemas/${this.file}\` names no definition of its \`$defs\`.`,
      );
    }
    return this.hoisted(name, definition, []);
  }

  /** The lines that define `name` as `schema` says, never holding any of `others`. */
  define(name: string, schema: Schema, others: readonly string[]): string[] {
    const lines = comment(schema["description"]);
    const properties = propertiesOf(schema);
    if (schema["type"] === "object" && properties !== undefined) {
      const required = new Set((listOf(schema["required"]) ?? []).map((key) => textOf(key)));
      const fields = Object.entries(properties).map(([key, value]: readonly [string, Value]) => {
        const optional = required.has(key) ? "" : "?";
        return `  ${property(key)}${optional}: ${this.kind(value, name + camel(key), [])};`;
      });
      return [
        ...lines,
        `export interface ${name} {`,
        ...fields,
        ...never(others, Object.keys(properties)),
        "}",
      ];
    }
    return [...lines, `export type ${name} = ${this.kind(schema, name, others)};`];
  }

  /** A type named `name`, defined once beside the others: a definition, or an object inline. */
  hoisted(name: string, schema: Schema, others: readonly string[]): string {
    if (!this.written.has(name)) {
      this.order.push(name);
      this.written.set(name, []);
      this.written.set(name, this.define(name, schema, others));
    }
    return name;
  }

  /** The type of `value`, inline, with what it names defined; `name` names what it hoists. */
  kind(value: Value, name: string, others: readonly string[]): string {
    const schema = schemaOf(value);
    if (schema === undefined || Object.keys(schema).length === 0) {
      return "Json";
    }
    const ref = schema["$ref"];
    if (typeof ref === "string") {
      return this.nameOf(ref);
    }
    if ("const" in schema) {
      return literal(schema["const"]);
    }
    const members = listOf(schema["enum"]);
    if (members !== undefined) {
      return members.map((member) => literal(member)).join(" | ");
    }
    const branches = listOf(schema["oneOf"]) ?? listOf(schema["anyOf"]);
    if (branches !== undefined) {
      return this.union(branches, name, others);
    }
    const type = schema["type"];
    const types = listOf(type);
    if (types !== undefined) {
      return types.map((one) => this.kind({ ...schema, type: one }, name, others)).join(" | ");
    }
    if (type === "object") {
      if (propertiesOf(schema) !== undefined) {
        return this.hoisted(name, schema, others);
      }
      const free = schema["additionalProperties"] ?? true;
      const each = this.kind(free === true ? {} : free, `${name}Value`, []);
      const held = never(others, []).map((line) => line.trim());
      // Beside a key it never holds, the index is `unknown`: without `exactOptionalPropertyTypes`
      // a consumer reads each such key as `undefined`, which an index of `Json` would refuse
      // (TS2411).
      const fields = [`[key: string]: ${held.length > 0 ? "unknown" : each};`, ...held];
      return `{ ${fields.join(" ")} }`;
    }
    if (type === "array") {
      const item = this.kind(schema["items"] ?? {}, `${name}Item`, []);
      return /^[\w.]+$/u.test(item) ? `${item}[]` : `(${item})[]`;
    }
    return typeof type === "string" ? (SCALARS.get(type) ?? "Json") : "Json";
  }

  /** The type of a sum of `branches`: the union of its constants, else of its branches' types. */
  union(branches: readonly Value[], name: string, others: readonly string[]): string {
    if (
      branches.every(
        (branch) => schemaOf(branch) !== undefined && "const" in (schemaOf(branch) ?? {}),
      )
    ) {
      return branches.map((branch) => literal(schemaOf(branch)?.["const"])).join(" | ");
    }
    const keys = [...others, ...keysOf(branches).filter((key) => !others.includes(key))];
    const kinds: string[] = [];
    branches.forEach((branch, at) => {
      const key = keyOf(branch);
      const nested = schemaOf(branch);
      const inner = nested !== undefined && ("oneOf" in nested || "anyOf" in nested);
      let hoist = `${name}${at + 1}`;
      if (key !== undefined) {
        hoist = name + camel(key);
      } else if (inner) {
        hoist = name;
      }
      const kind = this.kind(branch, hoist, keys.length > 1 || others.length > 0 ? keys : []);
      if (!kinds.includes(kind)) {
        kinds.push(kind);
      }
    });
    if (kinds.length === 1) {
      return kinds[0] ?? "Json";
    }
    // A text beside named members is an open name: `string & {}` keeps the members' literals.
    return kinds.map((kind) => (kind === "string" ? "(string & {})" : kind)).join(" | ");
  }

  /** The module's text. */
  render(title: string, source: string): string {
    if (propertiesOf(this.schema) === undefined) {
      const top = this.kind(this.schema, title, []);
      if (top !== title) {
        this.order.push(title);
        this.written.set(title, [
          ...comment(this.schema["description"]),
          `export type ${title} = ${top};`,
        ]);
      }
    } else {
      this.order.push(title);
      this.written.set(title, this.define(title, this.schema, []));
    }
    const body = this.order.map((name) => (this.written.get(name) ?? []).join("\n")).join("\n\n");
    const doc = textOf(this.schema["description"] ?? title)
      .split(/\s+/u)
      .join(" ");
    const json = body.includes("Json") ? ['import type { Json } from "../json.ts";', ""] : [];
    return [
      HEADER,
      `// Generated by \`sdk/typescript/gen.ts\` from \`crates/wire/schemas/${source}\`: run it again, never edit.`,
      ...comment(doc),
      "",
      ...json,
      body,
      "",
    ].join("\n");
  }
}

/** The module a schema's file is written to: its name before its version. */
function moduleName(source: string): string {
  return source.split(".")[0] ?? source;
}

/** The wire's schemas, by their file's name, in order. */
function schemas(): [string, Schema][] {
  return readdirSync(join(WIRE, "schemas"))
    .filter((file) => file.endsWith(".json"))
    .toSorted()
    .map((file) => [file, schemaOf(read(join(WIRE, "schemas", file))) ?? {}]);
}

/** The title of a schema: its own, else its module's name as a type's. */
function titleOf(file: string, schema: Schema): string {
  const title = schema["title"];
  return typeof title === "string" ? title : camel(moduleName(file));
}

/** The text of the module of `wire/` that the schema `file` of `crates/wire/schemas/` writes. */
export function moduleOf(file: string, schema: Schema): string {
  return new Module(schema, file).render(titleOf(file, schema), file);
}

/** Every module of `wire/`, by its path, with its text. */
function models(): Map<string, string> {
  const files = new Map<string, string>();
  const names: string[] = [];
  for (const [file, schema] of schemas()) {
    const name = moduleName(file);
    names.push(name);
    files.set(join(HERE, "src", "wire", `${name}.ts`), moduleOf(file, schema));
  }
  files.set(
    join(HERE, "src", "wire", "index.ts"),
    [
      HEADER,
      "// Generated by `sdk/typescript/gen.ts` from `crates/wire/schemas/`: run it again, never edit.",
      "/** The wire's shapes as types: one module for each of its published schemas. */",
      "",
      ...names.map((name) => `export type * as ${name} from "./${name}.ts";`),
      "",
    ].join("\n"),
  );
  return files;
}

/** `value`, a text of the registry, as a literal of TypeScript. */
function quoted(value: Value | undefined): string {
  return literal(textOf(value));
}

/** The keys of `value`, an object of the registry, as a list of TypeScript's. */
function keyList(value: Value | undefined): string {
  const named = Object.keys(schemaOf(value) ?? {}).map((key) => literal(key));
  return `[${named.join(", ")}]`;
}

/**
 * The spelling of a member's name, as the wire's open sums hold it: the pattern of the text
 * `OpenAnswers` takes in `problem.v1`, written as a regular expression.
 */
function spelling(): string {
  const problem = schemaOf(read(join(WIRE, "schemas", "problem.v1.json")));
  const open = schemaOf(schemaOf(problem?.["$defs"])?.["OpenAnswers"]);
  const text = (listOf(open?.["anyOf"]) ?? []).map((branch) => schemaOf(branch)?.["pattern"]);
  const pattern = text.find((each) => typeof each === "string");
  if (typeof pattern !== "string" || pattern.includes("/")) {
    throw new TypeError("`problem.v1` gives `OpenAnswers` no pattern a regular expression holds");
  }
  return `/${pattern}/u`;
}

/** The text of `reasons.ts`: the registry's codes and reasons, with each reason's words. */
function reasons(): string {
  const registry = schemaOf(read(join(WIRE, "registry.v1.json"))) ?? {};
  const codes = (listOf(registry["codes"]) ?? []).map((code) => schemaOf(code) ?? {});
  const entries = (listOf(registry["reasons"]) ?? []).map((reason) => schemaOf(reason) ?? {});
  return [
    HEADER,
    "// Generated by `sdk/typescript/gen.ts` from `crates/wire/registry.v1.json`: run it again, never edit.",
    "/**",
    " * The wire's registry of reasons: each refusal the plane or a command gives, with its code, its",
    " * message, its fix, the keys of its details and who can clear it; and the exit class of each code.",
    " */",
    "",
    'import type { OpenAnswers } from "./wire/problem.ts";',
    "",
    "/**",
    " * The spelling of a member's name, as the wire's open sums hold it: a problem's `answers` that is",
    " * not spelt so carries no member.",
    " */",
    `export const NAME: RegExp = ${spelling()};`,
    "",
    "/** A code of the registry, the class of a refusal: closed, as the wire keeps its codes. */",
    `export type Code = ${codes.map((code) => quoted(code["name"])).join(" | ")};`,
    "",
    "/** A reason of the registry, or the name of one that this version does not know. */",
    `export type Reason =\n${entries.map((reason) => `  | ${quoted(reason["name"])}`).join("\n")}\n  | (string & {});`,
    "",
    "/**",
    " * What the registry says of a reason: its code, its message, its fix, its details' keys, those a",
    " * refusal also carries, and who can clear a refusal of it, open, as a later version may add a",
    " * member.",
    " */",
    "export interface Registered {",
    "  readonly code: Code;",
    "  readonly message: string;",
    "  readonly fix: string;",
    "  readonly details: readonly string[];",
    "  readonly also: readonly string[];",
    "  readonly answers: OpenAnswers;",
    "}",
    "",
    "/** The exit class each code sets, by the code's name. */",
    "export const EXIT_CLASSES: { readonly [code in Code]: number } = {",
    ...codes.map((code) => `  ${property(textOf(code["name"]))}: ${textOf(code["exit_class"])},`),
    "};",
    "",
    "/** Every reason of the registry, by its name, in the registry's order. */",
    "export const REASONS: { readonly [reason: string]: Registered } = {",
    ...entries.flatMap((reason) => [
      `  ${property(textOf(reason["name"]))}: {`,
      `    code: ${quoted(reason["code"])},`,
      `    message: ${quoted(reason["message"])},`,
      `    fix: ${quoted(reason["fix"])},`,
      `    details: ${keyList(reason["details"])},`,
      `    also: ${keyList(reason["also"])},`,
      `    answers: ${quoted(reason["answers"])},`,
      "  },",
    ]),
    "};",
    "",
  ].join("\n");
}

/** The fixtures of `shape`, as values: its valid lines, and its newer examples. */
/** The kind of JSON `value` is: `null`, a boolean, a number, a text, a list or an object. */
function kindOf(value: Value | undefined): string {
  if (value === null) {
    return "null";
  }
  return isList(value) ? "list" : typeof value;
}

/**
 * Whether `example`, in each field it shares with `written`, the line this version writes back
 * from it, holds a value of the same kind. A newer example that does not, as one whose `answers`
 * is a list that this version reads as none carried, is no value of its type with fields added,
 * so `of` cannot take it: its reader, not the compiler, is what holds it.
 */
function kindsAgree(example: Value | undefined, written: Value | undefined): boolean {
  const read = schemaOf(example);
  const back = schemaOf(written);
  if (read === undefined || back === undefined) {
    return kindOf(example) === kindOf(written);
  }
  return Object.keys(back).every(
    (key) => !Object.hasOwn(read, key) || kindsAgree(read[key], back[key]),
  );
}

function fixtures(shape: string): { valid: Value[]; newer: Value[]; apart: number } {
  const folder = join(WIRE, "fixtures", shape);
  const files = readdirSync(folder);
  const valid = files.includes("valid.ndjson")
    ? readFileSync(join(folder, "valid.ndjson"), "utf8")
        .split("\n")
        .filter((line) => line.trim() !== "")
        .map((line) => parse(line))
    : [];
  const cases = files.includes("newer.json")
    ? (listOf(read(join(folder, "newer.json"))) ?? []).map((entry) => ({
        example: parse(textOf(schemaOf(entry)?.["example"] ?? null)),
        written: parse(textOf(schemaOf(entry)?.["written_back"] ?? null)),
      }))
    : [];
  const newer = cases.filter((each) => kindsAgree(each.example, each.written));
  return { valid, newer: newer.map((each) => each.example), apart: cases.length - newer.length };
}

/** The text of `tests/examples.ts`: each example of the wire's fixtures, given to its type. */
function examples(): string {
  const lines = [
    HEADER,
    "// Generated by `sdk/typescript/gen.ts` from `crates/wire/fixtures/`: run it again, never edit.",
    "/**",
    " * Each valid and newer example of the wire's fixtures, given to the type of its shape, so that",
    " * the compiler refuses a type that the wire outgrew. A valid example `satisfies` its type, which",
    " * refuses a field the type does not name; a newer one is given through `of`, which lets such a",
    " * field through, as a newer server's is. A newer one whose field holds a value of another kind",
    " * than this version writes back, as an `answers` that is no member's name, is no such value and",
    " * is left to its reader's tests.",
    " */",
    "",
    'import type * as Wire from "../src/wire/index.ts";',
    "",
    "/** A function that takes a value of `T`, with any field `T` does not name, and gives it back. */",
    "function of<T>(): <V extends T>(value: V) => V {",
    "  return (value) => value;",
    "}",
  ];
  for (const [file, schema] of schemas()) {
    const name = moduleName(file);
    const type = `Wire.${name}.${titleOf(file, schema)}`;
    const { valid, newer, apart } = fixtures(name);
    if (valid.length + newer.length > 0) {
      const left = apart > 0 ? `, and ${apart} newer of another kind left to its reader` : "";
      lines.push(
        "",
        `// ${name}: ${valid.length} valid and ${newer.length} newer example(s)${left}.`,
        ...valid.map((value) => `(${literal(value)}) satisfies ${type};`),
        ...newer.map((value) => `of<${type}>()(${literal(value)});`),
      );
    }
  }
  lines.push("");
  return lines.join("\n");
}

/** Every file the generator writes, by its path, with its text. */
export function written(): Map<string, string> {
  const every = models();
  every.set(join(HERE, "src", "reasons.ts"), reasons());
  every.set(join(HERE, "tests", "examples.ts"), examples());
  return every;
}

/** Each file that differs from what the generator writes, or is missing, or is left in `wire/`. */
export function stale(): string[] {
  const every = written();
  const found = [...every]
    .filter(([path, text]: readonly [string, string]) => readIfAny(path) !== text)
    .map(([path]: readonly [string, string]) => path);
  const left = readdirSync(join(HERE, "src", "wire"))
    .map((file) => join(HERE, "src", "wire", file))
    .filter((path) => !every.has(path))
    .toSorted();
  return [...found, ...left].map((path) => relative(HERE, path));
}

/** What a run of the generator is asked: to write the files, to check them, or a form it refuses. */
export type Asked =
  | { readonly kind: "write" }
  | { readonly kind: "check" }
  | { readonly kind: "refused"; readonly why: string };

/** What `argv`, the arguments after `gen.ts`, asks: nothing to write, `--check` alone to check. */
export function asked(argv: readonly string[]): Asked {
  if (argv.length === 0) {
    return { kind: "write" };
  }
  if (argv.length === 1 && argv[0] === "--check") {
    return { kind: "check" };
  }
  return {
    kind: "refused",
    why: `\`node gen.ts\` writes the files and \`node gen.ts --check\` checks them; it takes no other argument, so \`${argv.join(" ")}\` wrote nothing.`,
  };
}

/** Writes the generated files, or with `--check` names each stale one; 1 where one is, 2 refused. */
function main(argv: readonly string[]): number {
  const run = asked(argv);
  switch (run.kind) {
    case "refused": {
      console.error(run.why);
      return 2;
    }
    case "check": {
      const differ = stale();
      for (const path of differ) {
        console.log(`${path} is stale: run \`node gen.ts\` in \`sdk/typescript\`.`);
      }
      return differ.length > 0 ? 1 : 0;
    }
    case "write": {
      for (const [path, text] of written()) {
        mkdirSync(dirname(path), { recursive: true });
        writeFileSync(path, text);
      }
      return 0;
    }
  }
}

// Run when run, by its real path or by one through a link, and not when its tests import it.
if (process.argv[1] !== undefined && realpathSync(process.argv[1]) === import.meta.filename) {
  process.exitCode = main(process.argv.slice(2));
}
