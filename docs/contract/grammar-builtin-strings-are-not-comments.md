---
id: grammar-builtin-strings-are-not-comments
tests:
  - go_string_markers_are_not_comments
  - bash_strings_and_heredocs_are_not_comments
  - lua_long_comments_are_counted_once_and_strings_are_not_comments
  - nix_quoted_and_indented_strings_are_not_comments
  - yaml_strings_and_block_scalars_are_not_comments
  - toml_string_forms_are_not_comments
  - rust_doc_and_nested_comments_are_counted_once_and_strings_are_not_comments
behaviors: [extract-units]
covers:
  - src/lib.rs::Language::ts
  - src/lib.rs::parse
  - src/lib.rs::parse_partial
  - Cargo.toml
---

# The grammars of the seven built-in languages find only real comments, and text in a string that looks like a comment is not one.

## Contract

- `rotter::parse` parses source code with the built-in Go, Lua, Nix, Bash, YAML, TOML and Rust
  grammars. The comment nodes in the tree (`comment`, `line_comment`, `block_comment`) match only
  the real comments in the original text.
- A `//`, a `/* */`, a `#` or a `--` in the content of a string is not a comment. These strings are
  not comments:
  - Go: a `"..."` string.
  - Bash: a single-quoted string and a heredoc with a quoted delimiter (`<<'EOF'`).
  - Lua: a long string `[=[ ]=]` and a normal string.
  - Nix: double-quoted strings and indented strings in `'' ''`.
  - YAML: a double-quoted string and a `|` block scalar.
  - TOML: a basic string, a literal string and a multi-line basic string.
  - Rust: a raw string and a normal string.
- One comment gives one outermost comment node. The test counts the comment nodes from the root, and
  it does not look inside a comment node.
  - A Lua long comment `--[=[ … ]=]` that spans many lines is one node.
  - A Rust nested block comment `/* outer /* inner */ end */` is one node.
  - A Rust `//!` comment, a `///` doc comment and a `/** */` comment are one node each.
- The range of a Rust `//!` or `///` doc line comment includes the LF at the end of the line.

## Why

- The range of an ordinary Rust `//` line comment does not include the LF. The tests in this
  Contract have no ordinary line comment in Rust source. The tests of
  grammar-builtin-unchanged-comment and grammar-builtin-comment-ranges guard this.
- If rotter treats a string as a comment, `extract` lists a comment that does not exist. Rotter then
  asks an agent to review text for which no review is necessary.
- If rotter splits one comment into many nodes, the comment appears more than one time in the
  report.
- Each language has its own string syntax. The behavior of the pinned grammar must be checked for
  each language.
