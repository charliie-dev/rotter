---
id: grammar-builtin-syntax-error
tests:
  - malformed_input_is_a_syntax_error_for_every_language
behaviors: []
covers:
  - src/lib.rs::Language::ts
  - src/lib.rs::parse
  - Cargo.toml
---

# For source code with a syntax error in a built-in language, the strict parse of the library API gives a syntax error and no tree.

## Contract

- The strict parse is the function `rotter::parse`. If tree-sitter reports a syntax error in the
  tree, it returns `Err(ParseError::Syntax)`. It does not return the tree.
- This is true for Go, Lua, Nix, Bash, YAML, TOML and Rust. Examples are a bracket that is not
  closed, a setting with no value, and an `if` that does not end.

## Why

- A YAML file that is nested too deep gives `TooDeep` before rotter looks for a syntax error (see
  parser-yaml-depth-limit). If tree-sitter does not accept the grammar, `parse` gives `GrammarLoad`.
- A program that calls `parse` must know the difference between a complete parse and a parse with a
  syntax error. It must not get a tree with errors and think that the tree is complete.
- tree-sitter makes a tree even when it finds an error. Rotter must check the tree (`has_error()` of
  the root node) and change it to an error.
- `rotter extract` does not use this function. It keeps such a tree (see
  `extract-partial-on-syntax-error`).
