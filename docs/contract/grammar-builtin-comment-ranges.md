---
id: grammar-builtin-comment-ranges
tests:
  - utf8_columns_and_crlf_ranges_are_exact
behaviors: [extract-ranges]
covers:
  - src/lib.rs::Language::ts
  - src/lib.rs::parse
  - src/lib.rs::parse_partial
  - Cargo.toml
---

# The seven built-in grammars report comment ranges in UTF-8 bytes, with a fixed rule for the CR of a CRLF in each language.

## Contract

- The byte range and the columns of a comment node count UTF-8 bytes. The letter `é` uses two bytes,
  and the columns after it move by two bytes. In the test, the lines and the columns start at 0.
- For a line that ends with CRLF:
  - The line-comment range includes the CR in Go, Nix, Bash and Rust.
  - The line-comment range does not include the CR in Lua, YAML and TOML.
- The original text in the byte range of each comment node is equal to the expected comment text.

## Why

- `range.bytes`, `range.lines` and `text` are public promises. The byte offsets and the columns
  count UTF-8 bytes, and `text` is the original text. The positions from the grammar must agree with
  this definition.
- Each grammar decides in its own way if the CR of a Windows line ending belongs to the comment. A
  fixed rule lets a test find a change when the grammar is upgraded.
