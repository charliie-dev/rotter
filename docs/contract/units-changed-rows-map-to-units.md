---
id: units-changed-rows-map-to-units
tests:
  - selections_merge_into_their_container_and_references_reach_users_above
  - a_node_ending_at_column_zero_of_a_later_row_ends_on_the_row_before
  - a_changed_row_that_starts_with_a_line_comment_in_a_crlf_file
behaviors: [extract-units]
covers: [src/comments.rs]
---

# Rotter maps each changed row and each gap to its unit and prints a nested selection once, as the outermost unit.

## Contract

- A unit is a syntax node of a kind that the grammar lists in `units`, for example a function, a
  declaration or a configuration key. A comment that belongs to no unit is a unit itself (a
  comment unit).
- A row is one line of the file. Rows are numbered from 1, as in `range.lines`.
- Rotter maps each changed row to the unit of the first code on that row. If the row holds only
  comments, rotter maps the row to the unit of those comments (see
  `units-leading-comments-reach-code`).
- A gap is a position between two adjacent rows of one side. At a gap, lines exist only on the
  other side. Rotter maps a gap to the innermost unit that holds both adjacent rows. Rotter lists
  the gap in `gaps_between_lines`. The rule that makes a diff hunk a gap is in
  `git-zero-count-hunk-is-gap`.
- Rotter selects a unit when a changed row, a gap or a changed name maps to it. A kept unit is a
  selected changed unit that is not inside another selected changed unit.
- If a selected unit is inside another selected unit, rotter prints only the outer unit. Rotter
  moves the changed rows and gaps of the inner unit into `changed_lines` and
  `gaps_between_lines` of the outer unit. The decision to search for users uses the changed rows
  of each unit before this move (see `units-references-need-a-code-change`).
- If a selected unit ends at the same byte as a selected unit that holds it, the inner unit is
  still inside the outer unit. Rotter prints only the outer unit. For example, the first row of a
  Go `type X struct {…}` maps to the `type_declaration`, and the last row maps to the inner
  `type_spec`. Rotter prints one `type_declaration`.
- If a node ends at column 0 of a later row (for example a Rust doc comment that includes the
  line break), the last row of the node is the row before. Otherwise, the last row is the row where
  the node ends. This last row is the end of `range.lines`, and rotter uses it to map rows to
  units.
- In a CRLF file, the token of a line comment includes the `\r`. A changed row that starts with
  such a comment maps to the same unit as in an LF file. This is the function below the comment,
  or the function that holds the comment (Rust and Bash).

## Why

- The text of the outer unit already includes the inner unit. If rotter prints both, the same
  code appears twice.
- The token of a Rust doc comment includes the line break. If rotter used the end row, rotter
  counts the comment in the next row and selects the wrong unit.
- The `\r` of a CRLF file must not change the result. If it did, a repository with Windows line
  endings gets a different report from the same repository with LF.
