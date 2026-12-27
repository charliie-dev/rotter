---
id: grammar-debug-shows-name
tests:
  - a_grammar_debugs_as_its_name
behaviors: []
covers:
  - src/grammar.rs::Grammar::fmt
  - src/lib.rs::Language::name
---

# The debug text of a grammar shows only the name of its language.

## Contract

- The result of `format!("{:?}", grammar)` is `Grammar { name: "<name>", .. }`. For the built-in Go
  grammar, the result is `Grammar { name: "go", .. }`.
- The output does not show the loaded tree-sitter language or any other field.

## Why

- When `Grammar` appears in test output (for example in a failed `assert`), the name is enough to
  find the language.
- The loaded language is a pointer into a library. If rotter prints it, the output has no meaning
  and is not stable.
