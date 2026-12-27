---
id: grammar-builtin-unchanged-comment
tests:
  - lua_keeps_an_unchanged_comment
  - nix_keeps_an_unchanged_comment
  - bash_keeps_an_unchanged_comment
  - yaml_keeps_an_unchanged_comment
  - toml_keeps_an_unchanged_comment
  - rust_keeps_an_unchanged_comment
  - go_parses_a_comment_far_from_a_changed_return_value
  - go_keeps_an_unchanged_comment_when_the_function_body_changes
behaviors: [extract-units]
covers:
  - src/lib.rs::Language::ts
  - src/lib.rs::parse
  - src/lib.rs::parse_partial
  - Cargo.toml
  - tests/fixtures/*/before/sample.*
  - tests/fixtures/*/after/sample.*
---

# When the code changes one value, the grammars of the seven built-in languages find the same unchanged comment before and after the change.

## Contract

- Take the two files `tests/fixtures/<language>/before/sample.<extension>` and
  `tests/fixtures/<language>/after/sample.<extension>`. They differ in one value (the first `1`
  becomes `2`).
  - `rotter::parse` parses both files without an error.
  - Each file has exactly one comment node. For the two Go files, see `## Not guarded`.
  - The original text, the byte range and the start and end line and column of the comment are the
    same in both files.
- This is true for Go, Lua, Nix, Bash, YAML, TOML and Rust.
- If the Go function has 64 more lines before the changed return line, both files still have exactly
  one comment, `// Returns one.`. The position does not change.
- In the Go fixture, the comment is the second named child of the root node (index 1). The
  `function_declaration` is the next named child (index 2).

## Why

- `extract` maps the changed lines of each side to units and comments (`units` in
  `src/comments.rs`). If a grammar gives a wrong position for a comment, rotter can connect the
  comment to the wrong unit.
- A comment can be far from the change. If the grammar does not find it, a change in the body of a
  function makes rotter miss the description above the function.
- The tests check the nodes of the grammar. They do not check how `extract` connects a comment to a
  unit.

## Not guarded

- Each of the two Go fixture files has exactly one comment node.
