// SPDX-License-Identifier: Apache-2.0
//! The rules of the house, each by its lint id: the ten rules held from the
//! first commit, the map's, and the guides'.

use super::{Entry, Fix};

registered! {
    /// Names a rule of the house by its lint id.
    House {
        /// `GUIDE-001`.
        Guide001 => Entry {
            id: "GUIDE-001",
            rule: "Every link, path and code name a hub names resolves, every word of the house form whose family the registry holds names an entry, and every hub is reached from the root hub by links.",
            reason: "so that what an agent reads leads to what is there",
            fix: Fix::Said("Name the present path or item, name the lint that holds the rule, or remove the line when the thing is gone."),
            held: &["tools/xtask/src/stages/guides/claims.rs"],
            case: case!("guides/claims.txt"),
            shown: None,
        },
        /// `GUIDE-002`.
        Guide002 => Entry {
            id: "GUIDE-002",
            rule: "Each hub holds its class's allowance in lines and tokens of four characters, a hub the change grew ends 2% under it, the allowances along a chain add up to 7,800 tokens at most, the hubs of a chain hold 32 KiB at most, and a skill's index holds 300 lines and 5,000 tokens at most.",
            reason: "so that every hub on the way to the file an agent works on, and the index of each skill it loads, is read whole",
            fix: Fix::Said("Bring the guide within its allowance without dropping what is true and needed: move each fact to its one home, or say it in fewer words."),
            held: &["tools/xtask/src/stages/guides/budget.rs", "tools/xtask/src/stages/guides/class.rs"],
            case: case!("guides/over-allowance.txt"),
            shown: None,
        },
        /// `GUIDE-003`.
        Guide003 => Entry {
            id: "GUIDE-003",
            rule: "Every crate, every folder between a crate and the root and every member has a hub, each a header and then `## Rules`, `## Map`, `## Language`, `## Commands` and `## Pointers` in that order, none beyond them, `## Language` where its class asks and nowhere else, and the markers of its generated lines.",
            reason: "so that every folder an agent works in has a hub of one shape",
            fix: Fix::Said("Write the missing hub, or put its sections in the fixed order, and run `cargo xtask gen` for its generated lines."),
            held: &["tools/xtask/src/stages/guides/shape.rs", "tools/xtask/src/stages/guides/tree.rs", "tools/xtask/src/stages/guides/class.rs"],
            case: case!("guides/sections.txt"),
            shown: None,
        },
        /// `GUIDE-004`.
        Guide004 => Entry {
            id: "GUIDE-004",
            rule: "Every folder under `.agents/skills/` holds an index, `SKILL.md`, whose front matter states the folder's name as its one `name`, and that name is none of `COMMAND_NAMES`, the names Claude Code keeps for commands of its own, whatever its case.",
            reason: "because an agent loads a skill by its name, and Claude Code can load its own command in place of a skill under a name it keeps",
            fix: Fix::Said("Give the skill one name that says what it is for, as its folder's name and as its `name`; when Claude Code keeps a name that `COMMAND_NAMES` lacks, add it there."),
            held: &["tools/xtask/src/stages/guides/skills.rs", "tools/xtask/src/stages/guides/tree.rs"],
            case: case!("guides/skill-name.txt"),
            shown: None,
        },
        /// `KNOWN-001`.
        Known001 => Entry {
            id: "KNOWN-001",
            rule: "An entry added to `known.toml`, or a `size` raised, is a finding until a `Known-Finding` trailer of the change names it with a reason.",
            reason: "so that the list of known findings only shrinks unless a change says why",
            fix: Fix::Said("Remove the entry and mend the finding, or name it in the commit's last paragraph: `Known-Finding: <LINT> \"<key>\" <reason>`."),
            held: &["tools/xtask/src/known/growth.rs"],
            case: case!("known/known-new.txt"),
            shown: None,
        },
        /// `LINTS-001`.
        Lints001 => Entry {
            id: "LINTS-001",
            rule: "Every crate's `[lints]` table holds `workspace = true` and nothing else.",
            reason: "so that every lint of the workspace reaches every crate",
            fix: Fix::Said("Make the crate's `[lints]` table hold `workspace = true` and nothing else."),
            held: &["tools/xtask/src/rules/inherit.rs"],
            case: "tools/xtask/tests/verify/rules.rs::a_crate_whose_own_lints_do_not_inherit_is_refused",
            shown: None,
        },
        /// `LINTS-002`.
        Lints002 => Entry {
            id: "LINTS-002",
            rule: "No inner `#![allow]` and no `ast-grep-ignore` comment silences a lint: a suppression is `#[expect(lint, reason = \"…\")]` on the item where the lint fires; in TypeScript, `// oxlint-disable-next-line <rule> -- <reason>` on the line before it, or `// @ts-expect-error <reason>`, and no `oxlint-disable` of a whole file or block and no `eslint-disable`; a `@ts-expect-error`, `@ts-ignore` or `@ts-nocheck`, in each spelling the compiler reads, says its reason after its name, in words.",
            reason: "so that a suppression is judged where it sits and fails once it is stale",
            fix: Fix::Said("Put `#[expect(lint, reason = \"...\")]` on the item where the lint fires, or in TypeScript `// oxlint-disable-next-line <rule> -- <reason>` on the line before it; write `// @ts-expect-error <reason>`, `// @ts-ignore <reason>` or `// @ts-nocheck <reason>`; remove an inner `allow`, a whole file's `oxlint-disable` and an `eslint-disable`."),
            held: &[
                rule!("lints-002"),
                rule!("lints-002-typescript"),
                "tools/xtask/src/rules/structural.rs",
            ],
            case: case!("known/reader-suppressed.txt"),
            shown: None,
        },
        /// `MAP-001`.
        Map001 => Entry {
            id: "MAP-001",
            rule: "A crate imports only what `crates/map.toml` lets its row and its layer import, and in its tests its context's fakes and suites too.",
            reason: "so that dependencies run in one direction",
            fix: Fix::Said("Remove the dependency, or move the crate or the thing it needs to where the map lets the import run."),
            held: &["tools/xtask/src/map/judge.rs"],
            case: case!("map/map-001.txt"),
            shown: None,
        },
        /// `MAP-002`.
        Map002 => Entry {
            id: "MAP-002",
            rule: "Every crate sits in its row's folder, a context's crate in a layer and a tool in `tools/` as the map lists it, its package is `munus-` and its folder's name, the program's `munus` and a tool's its folder's name, and `members` of the root `Cargo.toml` names each once, by its folder; a tool imports only what the map lists for it, and its tests alone what the map lists for them, another tool only there, and a tool with such a list has no example and no bench; no crate of the rows imports a tool.",
            reason: "so that a path says where a crate stands",
            fix: Fix::Said("Move the crate into the folder of its row, context and layer, name its package for that folder, and name the folder once in `members`."),
            held: &[
                "tools/xtask/src/map/place.rs",
                "tools/xtask/src/map/judge.rs",
                "tools/xtask/src/map/judge/tools.rs",
            ],
            case: case!("map/map-002-places.txt"),
            shown: None,
        },
        /// `MAP-003`.
        Map003 => Entry {
            id: "MAP-003",
            rule: "`connectors` and `cli` never import a context, and no row imports a row the map says it never imports.",
            reason: "because the clients' side reaches the server only through `wire`",
            fix: Fix::Said("Remove the import, and reach the server through `wire`."),
            held: &["tools/xtask/src/map/judge.rs"],
            case: case!("map/map-003.txt"),
            shown: None,
        },
        /// `MAP-004`.
        Map004 => Entry {
            id: "MAP-004",
            rule: "A crate that imports nothing, `kernel` among them, has no dependency at all, in its tests either.",
            reason: "so that the domain's core stays pure",
            fix: Fix::Said("Remove the dependency, and write what it gave inside the crate or leave it to a crate above."),
            held: &["tools/xtask/src/map/judge.rs"],
            case: case!("map/map-004.txt"),
            shown: None,
        },
        /// `MAP-005`.
        Map005 => Entry {
            id: "MAP-005",
            rule: "`wire` and `cel` import nothing of the workspace.",
            reason: "so that the published language and the formal language stand alone",
            fix: Fix::Said("Remove the workspace dependency, and move what it gave into the crate."),
            held: &["tools/xtask/src/map/judge.rs"],
            case: case!("map/map-005.txt"),
            shown: None,
        },
        /// `MAP-006`.
        Map006 => Entry {
            id: "MAP-006",
            rule: "A supplier enters through the one adapter that wraps it: one `[bans] deny` line of `deny.toml` for each, with its wrapper.",
            reason: "so that no second way to a supplier enters unseen",
            fix: Fix::Said("Reach the supplier through its adapter, or name the new adapter as its wrapper in `deny.toml`."),
            held: &["tools/xtask/src/stages/dependencies/deny.rs", "deny.toml"],
            case: case!("deny/deny-supplier.txt"),
            shown: None,
        },
        /// `MAP-007`.
        Map007 => Entry {
            id: "MAP-007",
            rule: "Only a host imports `infrastructure`, save the tests of the plane's `application` and `api` layers and of `search`, which may depend on `store-embedded`.",
            reason: "because infrastructure is the only way in for a supplier, one adapter each",
            fix: Fix::Said("Depend on the port in place of the adapter, and let a host choose the adapter."),
            held: &["tools/xtask/src/map/judge.rs"],
            case: case!("map/map-007.txt"),
            shown: None,
        },
        /// `MAP-009`.
        Map009 => Entry {
            id: "MAP-009",
            rule: "In the kernel, `shape` names `crate` only as `crate::shape`, a section's folder names no decider's, no `use` ends at an ancestor of its file, and the root file declares its folders and nothing else.",
            reason: "so that a section never reaches a decider",
            fix: Fix::Said("Name what a module uses by the folder that holds it, and keep the root file to the declarations of the folders."),
            held: &[rule!("map-009"), rule!("map-009-shape-root"), rule!("map-009-sections"), rule!("map-009-root")],
            case: case!("kernel/map-009-section.txt"),
            shown: None,
        },
        /// `MAP-011`.
        Map011 => Entry {
            id: "MAP-011",
            rule: "Inside every crate but `kernel`, modules depend in one direction: no modules under one parent use one another in a circle.",
            reason: "so that each module can be read and changed from the bottom up",
            fix: Fix::Said("Move what the two modules share into a module that both use, so that the uses run one way."),
            held: &["tools/xtask/src/map/modules/mod.rs"],
            case: case!("map/map-011.txt"),
            shown: None,
        },
        /// `MAP-012`.
        Map012 => Entry {
            id: "MAP-012",
            rule: "A fake or a suite is only ever a test's dependency, and never that of a crate with an example or a bench.",
            reason: "because it stands in for the outside world or checks adapters, and no program ships it",
            fix: Fix::Said("Move the dependency to `[dev-dependencies]`, and give the example or the bench a crate of its own."),
            held: &["tools/xtask/src/map/judge.rs"],
            case: case!("map/map-012.txt"),
            shown: None,
        },
        /// `NAME-005`.
        Name005 => Entry {
            id: "NAME-005",
            rule: "A function takes no `bool` parameter: an enum names the choice.",
            reason: "so that a call says what it chooses",
            fix: Fix::Said("Replace the `bool` parameter with an enum of two named cases."),
            held: &["clippy.toml", "Cargo.toml"],
            case: "tools/xtask/tests/verify/lints.rs::every_planted_fault_is_one_finding_with_its_fix_and_the_run_exits_one",
            shown: Some("clippy::fn_params_excessive_bools"),
        },
        /// `OUT-001`.
        Out001 => Entry {
            id: "OUT-001",
            rule: "Nothing prints but the one output: only the command that owns it writes standard output or standard error.",
            reason: "so that output parses and a log carries no content",
            fix: Fix::Said("Return what the code has to say to the command that owns the output, and let it write."),
            held: &["clippy.toml", "Cargo.toml"],
            case: "tools/xtask/tests/verify/lints.rs::every_planted_fault_is_one_finding_with_its_fix_and_the_run_exits_one",
            shown: Some("clippy::disallowed_methods"),
        },
        /// `OUT-003`.
        Out003 => Entry {
            id: "OUT-003",
            rule: "A generated file breaks no client written against its copy at the base, by its generator's own rules.",
            reason: "so that an older client reads what a newer server writes",
            fix: Fix::Said("Change the source so that the generated file stays readable by a client of the base, or say the break in a change of its own."),
            held: &["tools/xtask/src/gen/report.rs"],
            case: case!("gen/by-hand.txt"),
            shown: None,
        },
        /// `PIN-001`.
        Pin001 => Entry {
            id: "PIN-001",
            rule: "Each tool that `verify` runs has one pin in one home, the compiler's in `rust-toolchain.toml`, every other in `[package.metadata.pins]` of `tools/xtask/Cargo.toml`, Node's exact version and pnpm's among them; no project's `package.json` names a package manager or a version of pnpm; and the version in use is the pinned one.",
            reason: "so that a laptop and CI run one version",
            fix: Fix::Said("Install the pinned version, or change the pin in its one home."),
            held: &["tools/xtask/src/doctor.rs"],
            case: case!("kernel/toolchain-unnamed.txt"),
            shown: None,
        },
        /// `PIN-002`.
        Pin002 => Entry {
            id: "PIN-002",
            rule: "`Cargo.lock` fits every manifest of the workspace, and `cargo xtask verify` never writes it: where it does not fit, `cargo xtask` stops with cargo's own error before the tool starts, and the built tool's `verify` and the stop hook with this finding.",
            reason: "so that what is built and tested is what the lockfile names",
            fix: Fix::Said("Run `cargo metadata --format-version 1 --offline` at the root; where a crate it needs is not on the machine, run the same command without `--offline`. Then commit the `Cargo.lock` it writes."),
            held: &["tools/xtask/src/doctor/lockfile.rs", ".cargo/config.toml", "tools/xtask/src/args/hook/stop.rs"],
            case: case!("lockfile/stale.txt"),
            shown: None,
        },
        /// `PORT-001`.
        Port001 => Entry {
            id: "PORT-001",
            rule: "Ports arrive as one value, and there is no global slot.",
            reason: "so that a test sees every port it uses",
            fix: Fix::Note(include_str!("../../rules/ast-grep/rules/port-001.yml")),
            held: &[rule!("port-001")],
            case: rule_cases!("port-001"),
            shown: None,
        },
        /// `STRUCT-001`.
        Struct001 => Entry {
            id: "STRUCT-001",
            rule: "A file holds at most 500 lines besides its tests' docstrings.",
            reason: "so that each file is read in one sitting",
            fix: Fix::Said("Move a part of the file into a module of its own."),
            held: &["tools/xtask/src/rules/size.rs"],
            case: case!("known/known-size-grown.txt"),
            shown: None,
        },
        /// `STRUCT-006`.
        Struct006 => Entry {
            id: "STRUCT-006",
            rule: "A folder holds at most 15 modules.",
            reason: "so that each folder is read in one sitting",
            fix: Fix::Said("Group related modules into a folder of their own."),
            held: &["tools/xtask/src/rules/size.rs"],
            case: "tools/xtask/tests/verify/rules.rs::a_file_past_500_lines_and_a_folder_past_15_modules_are_found",
            shown: None,
        },
        /// `SUM-001`.
        Sum001 => Entry {
            id: "SUM-001",
            rule: "The kernel reads a position by a `match` that names every case of its sum.",
            reason: "so that a case added later stops the build where it is not handled",
            fix: Fix::Note(include_str!("../../rules/ast-grep/rules/sum-001.yml")),
            held: &[rule!("sum-001")],
            case: case!("kernel/sum-001.txt"),
            shown: None,
        },
        /// `TEST-002`.
        Test002 => Entry {
            id: "TEST-002",
            rule: "A unit test names no file system, network, process or environment, and reads no clock and sleeps through no disallowed method; a unit test in `src/` is any item under a `cfg` that names `test` for the tests alone, a file or module that `#![cfg(test)]` marks, a test function, or a test module's own file, `tests.rs` or one under `tests/`, apart from a store's tests on a real file (`kills.rs`, `scratch.rs`); such a module named bare, as `use super::*` brings it, counts, and the build's `env!` does not.",
            reason: "so that a failure repeats on every machine",
            fix: Fix::Said("Pass what the code reaches in as a port, as one value, and give the test a fake of it."),
            held: &[
                rule!("test-002"),
                rule!("test-002-files"),
                "tools/xtask/src/rules/ast-grep/utils/names-the-machine.yml",
                "tools/xtask/src/rules/ast-grep/utils/in-a-unit-test.yml",
                "tools/xtask/src/rules/ast-grep/utils/cfg-attr-test.yml",
                "tools/xtask/src/rules/ast-grep/utils/cfg-test.yml",
                "tools/xtask/src/rules/ast-grep/utils/test-attribute.yml",
                "clippy.toml",
            ],
            case: rule_cases!("test-002"),
            shown: None,
        },
        /// `TEST-005`.
        Test005 => Entry {
            id: "TEST-005",
            rule: "Every test's doc holds a first line that says what it holds, a paragraph that opens with `Scenario:`, and `Expected behavior:` with a list of what must come of it.",
            reason: "so that every test says its scenario",
            fix: Fix::Said("Write the doc in three parts, in this order: a first line, a `Scenario:` paragraph, and `Expected behavior:` followed by its list."),
            held: &["tools/xtask/src/rules/docstring.rs", "tools/xtask/src/rules/form.rs"],
            case: case!("docstrings/no-doc.txt"),
            shown: None,
        },
        /// `TEST-016`.
        Test016 => Entry {
            id: "TEST-016",
            rule: "A test removed, skipped, loosened, renamed or unhooked, or a test switched off by a configuration, is a finding until a `Test-Change` trailer names it with a reason.",
            reason: "so that coverage never falls in silence",
            fix: Fix::Said("Restore the test, or name it in the commit's last paragraph: `Test-Change: <path>::<test> <reason>`."),
            held: &[
                "tools/xtask/src/known/weakened.rs",
                "tools/xtask/src/known/configured.rs",
                "tools/xtask/src/ci/kept.rs",
            ],
            case: case!("known/test-removed.txt"),
            shown: None,
        },
        /// `TEST-017`.
        Test017 => Entry {
            id: "TEST-017",
            rule: "Every test asserts something in its own body.",
            reason: "so that a test that cannot fail is never counted",
            fix: Fix::Note(include_str!("../../rules/ast-grep/rules/test-017.yml")),
            held: &[rule!("test-017")],
            case: rule_cases!("test-017"),
            shown: None,
        },
        /// `TEST-027`.
        Test027 => Entry {
            id: "TEST-027",
            rule: "A test runs within 4 seconds, timed again alone before it is found.",
            reason: "so that a slow test is found when it lands",
            fix: Fix::Said("Make the test faster: pass the clock in as a parameter, wait on no real time, and do the work it repeats once."),
            held: &["tools/xtask/src/rules/time.rs"],
            case: "tools/xtask/tests/verify/rules.rs::a_test_past_4_seconds_alone_too_is_found_at_its_function",
            shown: None,
        },
        /// `TEST-028`.
        Test028 => Entry {
            id: "TEST-028",
            rule: "A test names a path outside its crate, as a literal, only in a form `verify` sees: an include, a module's `#[path]` outside any module with a body, or a path joined to its crate's folder in one call, each macro named alone or by a path, and each a plain string with no escape that climbs only by a leading run of `../`; in an integration test no other string climbs out of where it starts or spells `.` or `/` by an escape or beside a line continuation, and no `concat!` joins parts of a path; in any test no include's path is built by a macro, the crate's folder is named in no other macro's arguments, and no `parent` or `ancestors` climbs, by a method, `Path::parent` or `<Path>::parent`, in code or among a macro's arguments, nor `Path` under another name, and no `cfg_attr` gives a module's path; a unit test is any item under a `cfg` that names `test` for the tests alone, a file or module that `#![cfg(test)]` marks, a test function, its attribute given alone or by a `cfg_attr`, or a test module's own file known by its name, which no `#[path]` moves; a path built at run time, or spelled to hide it, is not held, since CI runs every test.",
            reason: "so that a change to a file a test reads runs that test",
            fix: Fix::Said("Join the file, or the folder that holds it, to the crate's folder by one plain written path, `Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"../../spec/vectors\")`, or include it; climb by no variable, escape, `parent` or `ancestors`."),
            held: &[
                rule!("test-028"),
                rule!("test-028-unit"),
                rule!("test-028-unit-files"),
                "tools/xtask/src/rules/ast-grep/utils/read-unseen.yml",
                "tools/xtask/src/rules/ast-grep/utils/written.yml",
                "tools/xtask/src/rules/ast-grep/utils/cfg-test.yml",
                "tools/xtask/src/rules/ast-grep/utils/test-attribute.yml",
                "tools/xtask/src/rules/ast-grep/utils/in-a-unit-test.yml",
                "tools/xtask/src/rules/ast-grep/utils/cfg-attr-test.yml",
                "tools/xtask/src/change/reads.rs",
            ],
            case: rule_cases!("test-028"),
            shown: None,
        },
        /// `TEST-029`.
        Test029 => Entry {
            id: "TEST-029",
            rule: "A TypeScript member's test is a call of `test`, or of `test.skip`, `test.todo` or `test.only`, standing as a statement at its file's top level and named by a plain string: no `describe`, `it` or `suite`, no subtest, no test behind a condition, in a function or a group or within an expression, no test named by a template or a value, and no import from `node:test` that calls a test or a group by another name, or takes the module's default by another name than `test`, or its namespace.",
            reason: "because the stage, `TEST-016` and `TEST-005` read a test of that shape alone, and a test of another that never ran would be reported by nothing",
            fix: Fix::Said("Write each test as `test(\"<name>\", …)`, a statement at its file's top level named by a plain string: no `describe`, `it` or subtest, no test behind a condition or in a function, and `test` imported by its own name."),
            held: &[
                rule!("test-029-groups"),
                rule!("test-029-nested"),
                rule!("test-029-subtest"),
                rule!("test-029-name"),
                rule!("test-029-import"),
            ],
            case: rule_cases!("test-029-nested"),
            shown: None,
        },
    }
}
