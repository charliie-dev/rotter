---
id: extract-comment-relations
tests:
  - unchanged_leading_comment_far_from_a_code_change_is_reported
  - seven_languages_relate_leading_inside_trailing_and_enclosing_comments
  - leading_comments_reach_past_stacked_attributes
  - comment_relations_and_merges_keep_their_conditions
  - each_builtin_directive_has_its_label
behaviors: [extract-units]
covers:
  - src/comments.rs::File::related
  - src/comments.rs::File::leading
  - src/comments.rs::File::leading_on_row
  - src/comments.rs::File::trailing
  - src/comments.rs::File::enclosing
  - src/comments.rs::File::joins
  - src/comments.rs::File::comment_json
  - src/comments.rs::File::unit_json
  - src/comments.rs::File::new
  - src/comments.rs::File::topmost
  - src/comments.rs::File::start_byte
  - src/comments.rs::File::standalone
  - src/comments.rs::File::file_level
  - src/comments.rs::File::in_file_region
  - src/comments.rs::comment_style
  - src/comments.rs::directive
  - src/comments.rs::File::opens_row
  - src/comments.rs::File::is_unit
  - src/lib.rs::Language::unit_kinds
  - src/lib.rs::Language::attribute_kinds
---

# Rotter gives the comments of a changed unit the relation leading, inside, trailing, or enclosing_leading in seven built-in languages.

## Contract

- In Go, Lua, Nix, Bash, YAML, TOML and Rust, rotter gives each comment of a changed unit one
  `relation`. If a comment matches two items of this list, rotter uses the first item:
  - `leading`: the comment is directly above the unit. Rust attribute lines can be between the
    comment and the unit, and comments can be between the attributes. If a comment is below an
    attribute and a blank row is between the comment and the unit, it is `inside`. A comment after
    an attribute on the same row (`#[inline] // c`) is also `inside` if the code of the unit is on a
    row below the comment.
  - `inside`: the comment is in the byte range of the unit. The grammar sets this range, so a
    comment at the end of a line can be `inside` (for example TOML `k = 3 # trailing`, or
    `echo bye # trailing` in a Bash function).
  - `trailing`: the comment starts after the end of the unit, on the last line of the unit. Only
    white space, `,` or `;` is between the unit and the comment (for example Go `A int64 //
    trailing`).
  - `enclosing_leading`: the comment is `leading` for a unit that contains the changed unit, at any
    level (for example a struct, a YAML mapping or a TOML table).
- Rotter lists an unchanged leading comment with `changed: false` even if it is far from the
  changed line. For example, the comment is above a function, and the changed line is more than 80
  lines below the comment. A comment on a changed line is `changed: true`.
- Rotter merges line comments into one block (for example `// F does it.\n//`). These conditions
  must be true:
  - The comments have the same `style`.
  - Each comment is on a line with no code.
  - The lines of the comments are adjacent.
  - None of the comments is a directive.
- These comments get `directive`:
  - A Go comment that starts with `//go:`, `//line `, `//export `, `// +build`, `//nolint` or
    `//lint:` (`go_directive`).
  - A Lua comment that starts with `---@` (`lua_annotation`).
  - A Bash comment that starts with `#`, any white space or none, and `shellcheck `
    (`shellcheck_directive`).
  - A YAML comment that starts with `# yaml-language-server:` (`yaml_language_server`).
  - A TOML comment that starts with `#:schema` (`toml_schema`).
- Rotter does not merge these comments with plain comments.
- Rotter does not attach a shebang or a Rust `//!` module doc at the top of a file to the code
  item after it.

## Why

- The comments that become stale most easily are the description comments that nobody changed with
  the code. The agent must check leading comments far from the change too.
- `relation` tells the agent if a comment describes the unit itself, a part of it, or the outer
  structure that contains it.
- A directive is an instruction for a tool, not a description. If rotter mixes it with plain
  comments, the agent treats it as a stale description and deletes or changes it.
