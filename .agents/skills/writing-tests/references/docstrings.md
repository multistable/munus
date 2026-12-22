# A test says its scenario

Every test carries a docstring that says what it holds, the situation it
sets up, and each outcome it asserts, in one form for every language. This
file gives the form, what each part holds, and three tests of the tree
written in it.

## Why

A test that fails is read by someone who did not write it: a reviewer, or an
agent sent to mend a red run. That reader must decide whether the test is
wrong or the code is, and decides it from the docstring. The scenario is the
precondition, and the expected behavior is the contract: when the scenario
holds and an item fails, the code is wrong; when the scenario no longer
describes what the code is given, the test is. A name alone cannot carry
that, and a body says what is asserted, never why.

## The skeleton

Copy it, and fill each part:

```rust
/// <one sentence: what the test holds, the sentence its name abbreviates>
///
/// Scenario: <the situation: what is given, in the words of the crate's hub>
///
/// Expected behavior:
/// - <an outcome the body asserts>;
/// - <the last outcome the body asserts>.
#[test]
fn <the_sentence_in_snake_case>() {
```

The docstring sits above the test's attributes: above `#[test]`, and above
any `#[expect]` or `#[should_panic]` beside it. In a model's test, the same
three parts are the function's `"""` docstring; in a TypeScript member's
test, the `/** … */` just above its `test(`.

The two labels are written exactly `Scenario:` and `Expected behavior:`,
with that spelling and that case, in Rust as in Python and TypeScript. The
three parts come in that order, a blank line between each. `verify` holds the
parts and their order in Rust's and TypeScript's tests as `TEST-005`; the
items' punctuation, and whether each item is asserted, are the review's.

## What each part holds, and what it must not

| Part | It holds | It never holds |
|---|---|---|
| the first line | one sentence that says what the test holds: the sentence its name abbreviates | a description of the code under test, or "Tests that…" |
| `Scenario:` | one paragraph on the situation: what is given, in the words of the crate's hub | the code's steps, the test's own variables, or what the code does with what it is given |
| `Expected behavior:` | a list, one item for each outcome the body asserts | an outcome that no assertion of the body holds, or a wish ("should", "ideally") |

- **The list goes both ways.** Every listed outcome is asserted in the body,
  and every assertion of the body stands under a listed outcome. Read the
  docstring and the body side by side: each item points at an assertion,
  and each assertion at an item. An assertion's message is not an outcome
  of its own.
- **The scenario is the situation, never the steps.** "the root holds no
  `deny.toml`" is a situation; "the test writes a file and runs `verify`" is
  a step, and the body already says it.
- **Each item is closed with `;`, and the last with a full stop.** An item
  continued on a second line is indented by two spaces, so that rustdoc and
  Clippy read it as one item.
- **A docstring changes with its test.** An assertion added or removed, or a
  situation changed, changes the docstring in the same commit.

## What the scenario says, by kind of test

| The test | Its `Scenario:` names |
|---|---|
| a case replayed from a recording | what the case plants, and never the case's path, since the body names the file and a path stated twice goes stale in silence when the case is renamed: "a recorded change grows the hub of `munus` to 597 tokens, under its allowance of 600 and past the 2% a grown hub keeps free." |
| a loop over a table of cases | the members of the table, what is fixed and what varies from case to case; its expected behavior says what holds of every case (the third example below) |
| a property | what is generated, from what, and with which seed: "any registry of up to eight codes, generated from a fixed seed, and the same registry with one code taken out." |

## A helper, a fake, a doc test

A helper, a fake or a constant beside the tests owes an ordinary one-line
doc, which says what it returns or holds, and no labels. Read
`registry_found` in `crates/wire/tests/wire/breaks.rs`:

```rust
/// Returns what `registry_breaks` finds in the registry against the registry with one change.
fn registry_found(change: impl FnOnce(&mut Value)) -> Vec<String> {
```

A doc test is an example of the item it documents, and owes none: the item's
doc comment around it is its text.

## A test of a rule of the specification

A test that holds a rule of `docs/spec/kernel.md` names its section in the
scenario, so that a reader goes to the text and not to the code to decide
who is wrong:

```rust
/// Each word of the table of words has exactly one type, and each type's word is in the table.
///
/// Scenario: the table of words of §12, read from `docs/spec/kernel.md` as the
/// repository holds it, and the kernel's `WORDS`, each word with its type.
///
/// Expected behavior:
/// - the table read is the one of §12;
/// - no word lacks a type or has two, and no type's word is missing from the
///   table.
#[test]
fn each_word_of_the_table_has_exactly_one_type_and_each_type_s_word_is_in_the_table() {
```

That is the first test of `crates/contexts/plane/domain/kernel/src/shape/tests.rs`.

## Three tests of the tree, in the form

Each is a test on `main`, whole, written in this form.

**The tool**, from `tools/xtask/tests/verify/contract.rs`:

```rust
/// `verify` on a clean tree exits zero and prints no finding.
///
/// Scenario: the fake machine stands outside a git repository, so every stage
/// runs, and each program it starts answers as it does on a clean tree; one
/// model of the tree has a project of its own.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - it prints nothing on standard output;
/// - every line it prints on standard error is a note;
/// - it runs the model's tests, through `uv run --locked pytest`.
#[test]
fn verify_on_a_clean_tree_exits_zero_and_prints_no_finding() {
    let fake = Fake::clean();

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, Vec::<String>::new());
    assert!(run.err.iter().all(|line| line.starts_with("note: ")));
    assert!(
        fake.ran("uv run --locked pytest"),
        "the one model with a project is tested"
    );
}
```

**The wire**, from `crates/wire/tests/wire/breaks.rs`. First a docstring for
it written badly:

```rust
/// Tests the exit classes of the registry.
///
/// Scenario: calls `registry_found` with a closure that removes the first
/// code, then one that sets `exit_class` to 4, and compares the results.
///
/// Expected behavior:
/// - the code's exit class is checked
/// - it should not break
```

Its first line names the code under test, not a claim. Its scenario is the
test's steps and variables, not the situation. Its first item is no outcome,
its second is a wish that no assertion holds, the assertion that a code
which leaves is a break stands under no item, and neither item is closed.
Mended, the whole test reads:

```rust
/// A code that leaves the registry, or changes its exit class, breaks the registry.
///
/// Scenario: a registry of two codes, `usage` and `not_found`, and two
/// reasons, held against itself after one change: once with the code `usage`
/// taken out, once with the exit class of `not_found` changed from 3 to 4.
///
/// Expected behavior:
/// - without `usage`, the one break found is that the code `usage` leaves the
///   registry;
/// - with `not_found` at 4, the one break found is that the code `not_found`
///   changes its exit class from 3 to 4.
#[test]
fn a_code_that_leaves_or_changes_its_exit_class_breaks_the_registry() {
    assert_eq!(
        registry_found(|registry| {
            registry["codes"].as_array_mut().unwrap().remove(0);
        }),
        ["the code \"usage\" leaves the registry."]
    );
    assert_eq!(
        registry_found(|registry| registry["codes"][1]["exit_class"] = json!(4)),
        ["the code \"not_found\" changes its exit class from 3 to 4."]
    );
}
```

**A table of cases**, from `tools/xtask/src/stages/guides/class.rs`:

```rust
/// Each place has the class of the list, and a crate the class of its words.
///
/// Scenario: a workspace of five crates, `wire`, `cli`, `kernel`, `egress`
/// under `utils` and the tool `xtask`, and a table of folders, each with the
/// class its hub has: the root, the workspace hub, rows, a context and its
/// layer, crates with words of their own and without, a folder inside a
/// crate, members, and folders where no hub belongs. What varies is the
/// folder.
///
/// Expected behavior:
/// - each folder of the table has the class beside it, and none where no hub
///   belongs.
#[test]
fn each_place_has_the_class_of_the_list_and_a_crate_by_its_words() {
    let crates = crates();
    let cases = [
        ("", Some(Class::Root)),
        ("crates", Some(Class::Workspace)),
        ("crates/contexts", Some(Class::MapHub)),
        ("crates/contexts/plane", Some(Class::LanguageHub)),
        ("crates/contexts/plane/domain", Some(Class::MapHub)),
        (
            "crates/contexts/plane/domain/kernel",
            Some(Class::LanguageHub),
        ),
        (
            "crates/contexts/plane/domain/kernel/src/s4",
            Some(Class::MapHub),
        ),
        ("crates/wire", Some(Class::LanguageHub)),
        ("crates/cli", Some(Class::LanguageHub)),
        ("crates/cli/cli", Some(Class::Hub)),
        ("crates/utils", Some(Class::Hub)),
        ("crates/utils/egress", Some(Class::Hub)),
        ("tools", Some(Class::LanguageHub)),
        ("tools/xtask", None),
        ("site", Some(Class::Hub)),
        ("sdk", Some(Class::MapHub)),
        ("models/reference", None),
        ("LICENSES", None),
    ];
    for (folder, expected) in cases {
        assert_eq!(class(folder, &crates), expected, "{folder}");
    }
}
```

