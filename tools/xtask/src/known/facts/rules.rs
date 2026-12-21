// SPDX-License-Identifier: Apache-2.0
//! The rules that ast-grep runs to read the facts of [`super`], each
//! `<language>-<fact>`, in a module of their own.

use std::borrow::Cow;
use std::path::Path;

/// The rules that ast-grep runs to read the facts, each `<language>-<fact>`.
/// A test is read by the text by which `TEST-005` and `TEST-017` read one,
/// which `tests/verify/weakened.rs` holds equal: under an attribute whose
/// path ends in `test`, or under a `cfg_attr` that gives one after its
/// condition, three deep (`cfg-attr-test-1` to `-3`), never a fourth; and
/// never inside a block.
// jscpd:ignore-start: each rule of ast-grep states its attributes in full, since a rule's `utils` are its own
pub const RULES: &str = r#"id: rust-file
language: Rust
rule:
  any: [{ kind: source_file }, { kind: ERROR }]
  not:
    inside:
      stopBy: end
      any: [{ kind: source_file }, { kind: ERROR }]
---
id: rust-test
language: Rust
utils:
  cfg-attr-test-3:
    kind: token_tree
    has:
      kind: identifier
      regex: ^test$
      follows: { stopBy: end, regex: '^,$' }
      not: { precedes: { regex: '^::$' } }
  cfg-attr-test-2:
    kind: token_tree
    any:
      - matches: cfg-attr-test-3
      - has:
          kind: token_tree
          matches: cfg-attr-test-3
          follows: { kind: identifier, regex: ^cfg_attr$, follows: { stopBy: end, regex: '^,$' } }
  cfg-attr-test-1:
    kind: token_tree
    any:
      - matches: cfg-attr-test-3
      - has:
          kind: token_tree
          matches: cfg-attr-test-2
          follows: { kind: identifier, regex: ^cfg_attr$, follows: { stopBy: end, regex: '^,$' } }
rule:
  kind: function_item
  has:
    field: name
    pattern: $NAME
  any:
    - kind: function_item
      follows:
        stopBy:
          not:
            any: [{ kind: attribute_item }, { kind: line_comment }, { kind: block_comment }]
        kind: attribute_item
        regex: ^#\[([A-Za-z0-9_]+::)*test(\((?s:.*)\))?\]$
    - kind: function_item
      follows:
        stopBy:
          not:
            any: [{ kind: attribute_item }, { kind: line_comment }, { kind: block_comment }]
        kind: attribute_item
        has:
          kind: attribute
          all:
            - has: { kind: identifier, regex: ^cfg_attr$ }
            - has: { field: arguments, matches: cfg-attr-test-1 }
  not:
    inside:
      kind: block
      stopBy: end
---
id: rust-scope
language: Rust
rule:
  kind: mod_item
  has:
    field: name
    pattern: $NAME
---
id: rust-declared
language: Rust
rule:
  kind: mod_item
  not:
    has: { field: body, kind: declaration_list }
  has:
    field: name
    pattern: $NAME
---
id: rust-deep
language: Rust
rule:
  kind: mod_item
  not:
    has: { field: body, kind: declaration_list }
  inside:
    stopBy: end
    not:
      any: [{ kind: source_file }, { kind: ERROR }]
---
id: rust-skip
language: Rust
rule:
  any: [{ kind: function_item }, { kind: mod_item }]
  follows:
    stopBy:
      not:
        any: [{ kind: attribute_item }, { kind: line_comment }, { kind: block_comment }]
    kind: attribute_item
    has:
      kind: attribute
      any:
        - has: { kind: identifier, regex: ^ignore$ }
        - all:
            - has: { kind: identifier, regex: ^cfg_attr$ }
            - has: { field: arguments, has: { kind: identifier, regex: ^ignore$ } }
        - all:
            - has: { kind: identifier, regex: ^cfg$ }
            - has: { field: arguments, kind: token_tree }
    not:
      regex: ^#\[cfg\(test\)\]$
---
id: rust-skip-file
language: Rust
rule:
  kind: inner_attribute_item
  inside: { kind: source_file }
  has:
    kind: attribute
    any:
      - all:
          - has: { kind: identifier, regex: ^cfg_attr$ }
          - has: { field: arguments, has: { kind: identifier, regex: ^cfg$ } }
      - all:
          - has: { kind: identifier, regex: ^cfg$ }
          - has: { field: arguments, kind: token_tree }
  not:
    regex: ^#!\[cfg\(test\)\]$
---
id: rust-skip-inner
language: Rust
rule:
  kind: inner_attribute_item
  any:
    - inside: { kind: declaration_list, inside: { kind: mod_item } }
    - inside: { kind: block, inside: { kind: function_item } }
  has:
    kind: attribute
    any:
      - has: { kind: identifier, regex: ^ignore$ }
      - all:
          - has: { kind: identifier, regex: ^cfg_attr$ }
          - has: { field: arguments, has: { kind: identifier, regex: ^(ignore|cfg)$ } }
      - all:
          - has: { kind: identifier, regex: ^cfg$ }
          - has: { field: arguments, kind: token_tree }
  not:
    regex: ^#!\[cfg\(test\)\]$
---
id: rust-oracle
language: Rust
rule:
  any:
    - kind: macro_invocation
      has:
        field: macro
        regex: ^(::)?([A-Za-z0-9_]+::)*(debug_)?assert(_eq|_ne|_matches)?$
    - kind: function_item
      follows:
        stopBy:
          not:
            any: [{ kind: attribute_item }, { kind: line_comment }, { kind: block_comment }]
        kind: attribute_item
        has:
          kind: attribute
          any:
            - has: { kind: identifier, regex: ^should_panic$ }
            - all:
                - has: { kind: identifier, regex: ^cfg_attr$ }
                - has: { field: arguments, has: { kind: identifier, regex: ^should_panic$ } }
---
id: rust-expected
language: Rust
rule:
  kind: function_item
  follows:
    stopBy:
      not:
        any: [{ kind: attribute_item }, { kind: line_comment }, { kind: block_comment }]
    kind: attribute_item
    has:
      kind: attribute
      any:
        - all:
            - has: { kind: identifier, regex: ^should_panic$ }
            - has:
                field: arguments
                regex: 'expected\s*=\s*r?#*"[^"]'
                has: { kind: identifier, regex: ^expected$ }
        - all:
            - has: { kind: identifier, regex: ^cfg_attr$ }
            - has:
                field: arguments
                has:
                  kind: token_tree
                  regex: 'expected\s*=\s*r?#*"[^"]'
                  follows: { kind: identifier, regex: ^should_panic$ }
                  has: { kind: identifier, regex: ^expected$ }
---
id: rust-ignored
language: Rust
rule:
  any: [{ kind: line_comment }, { kind: block_comment }]
  regex: ^[^\p{Alphabetic}]*ast-grep-ign0re
---
id: python-file
language: Python
rule:
  kind: module
---
id: python-test
language: Python
rule:
  kind: function_definition
  has:
    field: name
    regex: ^test
    pattern: $NAME
---
id: python-scope
language: Python
rule:
  kind: class_definition
  has:
    field: name
    pattern: $NAME
---
id: python-skip
language: Python
rule:
  any:
    - kind: decorated_definition
      has:
        kind: decorator
        regex: ^@(\w+\.)*(skip|skipif|skipIf|skipUnless|xfail|expectedFailure)\b
    - kind: call
      has:
        field: function
        regex: (^|\.)(skip|xfail|importorskip|skipTest)$
---
id: python-skip-file
language: Python
rule:
  kind: expression_statement
  regex: \b(skip|skipif|xfail)\b
  inside:
    kind: module
  has:
    kind: assignment
    has:
      field: left
      regex: ^pytestmark$
---
id: python-oracle
language: Python
rule:
  any:
    - kind: assert_statement
    - kind: call
      has:
        field: function
        regex: (^|\.)(assert\w*|raises|warns)$
    - kind: keyword_argument
      has:
        field: name
        regex: ^match$
      inside:
        stopBy: end
        kind: call
        has:
          field: function
          regex: (^|\.)(raises|warns)$
"#;
// jscpd:ignore-end

/// The rules that read a TypeScript file's facts, given to ast-grep beside
/// [`RULES`] only for a scan of a TypeScript file ([`over`]).
// jscpd:ignore-start: as for `RULES`
pub const TYPESCRIPT: &str = r"id: typescript-file
language: TypeScript
rule:
  kind: program
---
id: typescript-test
language: TypeScript
rule:
  kind: call_expression
  inside:
    kind: expression_statement
    inside:
      kind: program
  all:
    - has: { field: function, regex: '^test(\.(skip|todo|only))?$' }
    - has:
        field: arguments
        has: { nthChild: 1, kind: string, pattern: $NAME }
---
id: typescript-skip
language: TypeScript
rule:
  kind: call_expression
  any:
    - has: { field: function, regex: '^test\.(skip|todo|only)$' }
    - all:
        - has: { field: function, regex: ^test$ }
        - has:
            field: arguments
            has:
              kind: object
              has:
                any:
                  - kind: pair
                    has: { field: key, regex: '^(skip|todo|expectFailure)$' }
                    not: { has: { field: value, kind: 'false' } }
                  - kind: shorthand_property_identifier
                    regex: '^(skip|todo|expectFailure)$'
    - all:
        - has: { field: function, regex: '^\w+\.(skip|todo)$' }
        - inside: { kind: expression_statement }
---
id: typescript-oracle
language: TypeScript
rule:
  kind: call_expression
  has: { field: function, regex: '(^|\.)assert(\.\w+)*$' }
---
id: typescript-ignored
language: TypeScript
rule:
  kind: comment
  regex: ^[^\p{Alphabetic}]*ast-grep-ign0re
";
// jscpd:ignore-end

/// The rules for a scan of `files`: [`RULES`], and [`TYPESCRIPT`] beside them
/// when one of the files is a TypeScript file. A scan of no TypeScript file
/// is given [`RULES`] alone, the command that its recorded cases hold.
#[must_use]
pub fn over(files: &[String]) -> Cow<'static, str> {
    if (files.iter()).any(|file| {
        Path::new(file)
            .extension()
            .is_some_and(|extension| extension == "ts")
    }) {
        Cow::Owned(format!("{RULES}---\n{TYPESCRIPT}"))
    } else {
        Cow::Borrowed(RULES)
    }
}
