# SPDX-License-Identifier: Apache-2.0
"""Writes the client's typed models from the wire's published schemas, and its refusals from the
wire's registry of reasons, never by hand: `src/munus_client/wire/`, one module for each schema of
`crates/wire/schemas/`, and `src/munus_client/reasons.py`, from `crates/wire/registry.v1.json`.

Run from `sdk/python`: `uv run python gen.py` writes them; `uv run python gen.py --check` writes
nothing, names each file that differs from what it would write, and exits 1 where one does. The
suite runs the same check (`tests/test_generated.py`).

A schema's object of named properties is a `TypedDict`, written in the functional form so that a
property such as `as` keeps its name, a property it does not require `NotRequired`; a sum of
constants is a `Literal`; any other sum a `Union`, a keyed branch named for its key; a list a
`list`; an object of free keys a `dict`; and what a schema leaves open `Any`. Each definition keeps
the schema's description as its comment. The output depends on the schemas alone, in a fixed order.
"""

from __future__ import annotations

import json
import keyword
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
WIRE = HERE.parent.parent / "crates" / "wire"
OUT = HERE / "src" / "munus_client"
# Split, so that `reuse` does not read this line as a licence of the generator's own.
HEADER = "# SPDX" + "-License-Identifier: Apache-2.0\n"


def camel(text: str) -> str:
    """`text`, a name of the wire, in the form of a class's name."""
    return "".join(part[:1].upper() + part[1:] for part in text.replace("-", "_").split("_") if part)


def literal(value: object) -> str:
    """`value`, a constant of a schema, as Python writes it in a `Literal`."""
    return json.dumps(value) if isinstance(value, str) else repr(value)


def comment(text: str | None) -> list[str]:
    """`text` as comment lines of at most 100 characters."""
    if not text:
        return []
    lines, line = [], "#"
    for word in " ".join(text.split()).split(" "):
        if len(line) + 1 + len(word) > 100 and line != "#":
            lines.append(line)
            line = "#"
        line += " " + word
    lines.append(line)
    return lines


class Module:
    """One schema's module: its definitions, in the order written."""

    def __init__(self, schema: dict) -> None:
        self.schema = schema
        self.defs = schema.get("$defs", {})
        self.written: dict[str, list[str]] = {}
        self.order: list[str] = []

    def name_of(self, ref: str) -> str:
        """The class a `$ref` of the schema names, written once its definition is."""
        name = ref.rsplit("/", 1)[-1]
        if name not in self.written and name not in self.order:
            self.order.append(name)
            self.written[name] = []
            self.written[name] = self.define(name, self.defs[name])
        return name

    def define(self, name: str, schema: dict) -> list[str]:
        """The lines that define `name` as `schema` says."""
        lines = comment(schema.get("description"))
        properties = schema.get("properties")
        if schema.get("type") == "object" and properties:
            required = set(schema.get("required", []))
            fields = []
            for key, value in properties.items():
                kind = self.kind(value, name + camel(key))
                if key not in required:
                    kind = f"NotRequired[{kind}]"
                fields.append(f"    {json.dumps(key)}: {kind},")
            return lines + [f"{name} = TypedDict(", f"    {json.dumps(name)},", "    {", *[
                "    " + field for field in fields
            ], "    },", ")"]
        return lines + [f"{name}: TypeAlias = {self.kind(schema, name)}"]

    def hoisted(self, name: str, schema: dict) -> str:
        """A class for an object written inline, named `name`, defined beside the others."""
        if name not in self.written:
            self.order.append(name)
            self.written[name] = []
            self.written[name] = self.define(name, schema)
        return name

    def kind(self, schema: object, name: str) -> str:
        """The type of `schema`, inline, with what it names defined; `name` names what it hoists."""
        if schema is True or schema == {} or not isinstance(schema, dict):
            return "Any"
        if "$ref" in schema:
            return json.dumps(self.name_of(schema["$ref"]))
        if "const" in schema:
            return f"Literal[{literal(schema['const'])}]"
        if "enum" in schema:
            return "Literal[" + ", ".join(literal(value) for value in schema["enum"]) + "]"
        branches = schema.get("oneOf") or schema.get("anyOf")
        if branches is not None:
            return self.union(branches, name)
        kind = schema.get("type")
        if isinstance(kind, list):
            return "Union[" + ", ".join(self.kind({**schema, "type": one}, name) for one in kind) + "]"
        if kind == "object":
            if schema.get("properties"):
                return json.dumps(self.hoisted(name, schema))
            free = schema.get("additionalProperties", True)
            return f"dict[str, {self.kind(free, name + 'Value')}]"
        if kind == "array":
            return f"list[{self.kind(schema.get('items', True), name + 'Item')}]"
        return {"string": "str", "integer": "int", "number": "float", "boolean": "bool", "null": "None"}.get(
            kind, "Any"
        )

    def union(self, branches: list, name: str) -> str:
        """The type of a sum of `branches`: one `Literal` of its constants, else a `Union`."""
        constants = [branch.get("const") for branch in branches if isinstance(branch, dict)]
        if all(isinstance(branch, dict) and "const" in branch for branch in branches):
            return "Literal[" + ", ".join(literal(value) for value in constants) + "]"
        kinds = []
        for at, branch in enumerate(branches):
            keyed = (
                isinstance(branch, dict)
                and branch.get("type") == "object"
                and len(branch.get("properties", {})) == 1
            )
            nested = isinstance(branch, dict) and ("oneOf" in branch or "anyOf" in branch)
            if keyed:
                hoist = name + camel(next(iter(branch["properties"])))
            elif nested:
                hoist = name
            else:
                hoist = name + str(at + 1)
            kind = self.kind(branch, hoist)
            if kind not in kinds:
                kinds.append(kind)
        return kinds[0] if len(kinds) == 1 else "Union[" + ", ".join(kinds) + "]"

    def render(self, title: str, source: str) -> str:
        """The module's text."""
        top = self.kind(self.schema, title) if not self.schema.get("properties") else None
        if self.schema.get("properties"):
            self.order.append(title)
            self.written[title] = self.define(title, self.schema)
        elif top != json.dumps(title):
            self.order.append(title)
            self.written[title] = comment(self.schema.get("description")) + [f"{title}: TypeAlias = {top}"]
        body = "\n\n".join("\n".join(self.written[name]) for name in self.order)
        doc = " ".join((self.schema.get("description") or title).split())
        return (
            HEADER
            + f"# Generated by `sdk/python/gen.py` from `crates/wire/schemas/{source}`: run it again, never edit.\n"
            + f'"""{doc}"""\n\n'
            + "from __future__ import annotations\n\n"
            + "from typing import Any, Literal, NotRequired, TypeAlias, TypedDict, Union\n\n"
            + "__all__ = ["
            + ", ".join(json.dumps(name) for name in self.order)
            + "]\n\n"
            + body
            + "\n"
        )


def module_name(source: str) -> str:
    """The module a schema's file is written to: its name before its version."""
    name = source.split(".")[0]
    return name + "_" if keyword.iskeyword(name) else name


def models() -> dict[Path, str]:
    """Every module of `wire/`, by its path, with its text."""
    written: dict[Path, str] = {}
    names = []
    for path in sorted((WIRE / "schemas").glob("*.json")):
        schema = json.loads(path.read_text())
        name = module_name(path.name)
        names.append((name, schema.get("title", camel(name))))
        written[OUT / "wire" / f"{name}.py"] = Module(schema).render(schema.get("title", camel(name)), path.name)
    lines = [
        HEADER.rstrip("\n"),
        "# Generated by `sdk/python/gen.py` from `crates/wire/schemas/`: run it again, never edit.",
        '"""The wire\'s shapes as typed models: one module for each of its published schemas."""',
        "",
        "from . import " + ", ".join(name for name, _ in names),
        "",
        "__all__ = [" + ", ".join(json.dumps(name) for name, _ in names) + "]",
        "",
    ]
    written[OUT / "wire" / "__init__.py"] = "\n".join(lines)
    return written


def spelling() -> str:
    """The spelling of a member's name, as the wire's open sums hold it: the pattern of the text
    `OpenAnswers` takes in `problem.v1`."""
    problem = json.loads((WIRE / "schemas" / "problem.v1.json").read_text())
    branches = problem["$defs"]["OpenAnswers"]["anyOf"]
    return next(branch["pattern"] for branch in branches if "pattern" in branch)


def reasons() -> str:
    """The text of `reasons.py`: each reason of the registry, and an exception class for each."""
    registry = json.loads((WIRE / "registry.v1.json").read_text())
    lines = [
        HEADER.rstrip("\n"),
        "# Generated by `sdk/python/gen.py` from `crates/wire/registry.v1.json`: run it again, never edit.",
        '"""The wire\'s registry of reasons: each refusal the plane or a command gives, with its code,',
        "its message, its fix, the keys of its details and who can clear it; and the exception a refusal",
        'of each raises, a subclass of `Refused` named for its reason, found by `REFUSALS`."""',
        "",
        "from __future__ import annotations",
        "",
        "from dataclasses import dataclass, field",
        "",
        "from .errors import Refused",
        "",
        "#: The spelling of a member's name, as the wire's open sums hold it: a problem's `answers` that",
        "#: is not spelt so carries no member.",
        f"NAME = {json.dumps(spelling())}",
        "",
        "",
        "@dataclass(frozen=True)",
        "class Reason:",
        '    """A reason of the registry: its name, its code, its message, its fix, the keys it declares,',
        '    those it also carries beyond them, and who can clear a refusal of it: `caller`, `owner` or',
        '    `operator`."""',
        "",
        "    name: str",
        "    code: str",
        "    message: str",
        "    fix: str",
        "    details: tuple[str, ...]",
        "    also: tuple[str, ...] = ()",
        "    answers: str = field(kw_only=True)",
        "",
        "",
        "#: The exit class each code sets, by the code's name.",
        "EXIT_CLASSES: dict[str, int] = {",
        *[f"    {json.dumps(code['name'])}: {code['exit_class']}," for code in registry["codes"]],
        "}",
        "",
        "#: Every reason of the registry, by its name, in the registry's order.",
        "REASONS: dict[str, Reason] = {",
    ]
    for reason in registry["reasons"]:
        keys = ", ".join(json.dumps(key) for key in reason["details"])
        also = list(reason.get("also", {}))
        carried = ", ".join(json.dumps(key) for key in also)
        lines += [
            f"    {json.dumps(reason['name'])}: Reason(",
            f"        {json.dumps(reason['name'])},",
            f"        {json.dumps(reason['code'])},",
            f"        {json.dumps(reason['message'])},",
            f"        {json.dumps(reason['fix'])},",
            f"        ({keys}{',' if len(reason['details']) == 1 else ''}),",
            *([f"        ({carried}{',' if len(also) == 1 else ''}),"] if also else []),
            f"        answers={json.dumps(reason['answers'])},",
            "    ),",
        ]
    lines += ["}", ""]
    for reason in registry["reasons"]:
        lines += [
            "",
            f"class {camel(reason['name'])}(Refused):",
            f'    """`{reason["name"]}`: {reason["message"]}"""',
            "",
            f"    reason = {json.dumps(reason['name'])}",
            f"    answers = {json.dumps(reason['answers'])}",
            "",
        ]
    lines += [
        "",
        "#: The exception a refusal of each reason raises, by the reason's name.",
        "REFUSALS: dict[str, type[Refused]] = {",
        *[f"    {json.dumps(reason['name'])}: {camel(reason['name'])}," for reason in registry["reasons"]],
        "}",
        "",
    ]
    return "\n".join(lines)


def written() -> dict[Path, str]:
    """Every file the generator writes, by its path, with its text."""
    every = models()
    every[OUT / "reasons.py"] = reasons()
    return every


def stale() -> list[Path]:
    """Each file that differs from what the generator writes, or is missing."""
    found = [path for path, text in written().items() if not path.exists() or path.read_text() != text]
    kept = set(written())
    found += sorted(path for path in (OUT / "wire").glob("*.py") if path not in kept)
    return found


def main(argv: list[str]) -> int:
    """Writes the generated files, or with `--check` names each stale one; 1 where one is."""
    if argv[1:] == ["--check"]:
        differ = stale()
        for path in differ:
            print(f"{path.relative_to(HERE)} is stale: run `uv run python gen.py` in `sdk/python`.")
        return 1 if differ else 0
    for path, text in written().items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
