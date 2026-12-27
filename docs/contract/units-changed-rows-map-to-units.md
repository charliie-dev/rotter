---
id: units-changed-rows-map-to-units
tests:
  - selections_merge_into_their_container_and_references_reach_users_above
  - a_nested_selection_that_starts_with_its_container_is_printed_once
  - a_node_ending_at_column_zero_of_a_later_row_ends_on_the_row_before
  - a_changed_row_that_starts_with_a_line_comment_in_a_crlf_file
behaviors: [extract-units]
covers:
  - src/comments.rs::last_row_of
  - src/comments.rs::units
  - src/comments.rs::File::line
  - src/comments.rs::File::node_at_row
  - src/comments.rs::File::unit_for
  - src/comments.rs::File::unit_across
  - src/comments.rs::File::node_range
  - src/comments.rs::File::unit_json
  - src/comments.rs::last_row
  - src/comments.rs::File::unit_or_top_level
---

# Rotter maps each changed row and each gap to its unit and prints a nested selection once, as the outermost unit.

## Contract

- [docs/terms.md](../terms.md) defines unit, row, gap, diff mode, selected unit and the other terms.
- Rotter maps each changed row to the unit of the first code on that row. If the row holds only
  comments, rotter maps the row to the unit of those comments (see
  `units-leading-comments-reach-code`).
- Rotter maps a gap to the unit to which both adjacent rows map. A row of a `leading` comment maps
  to its unit, also if it is not in the range of the unit. If the two rows map to different units,
  rotter maps the gap to the innermost unit that holds both rows. Rotter lists the gap in
  `gaps_between_lines`. The rule that makes a diff hunk a gap is in `git-zero-count-hunk-is-gap`.
- In diff mode, if a selected unit is inside another selected unit, rotter prints only the outer
  unit. Rotter moves the changed rows and gaps of the inner unit into `changed_lines` and
  `gaps_between_lines` of the outer unit. The decision to search for users uses the changed rows of
  each unit before this move (see `units-references-need-a-code-change`).
- If a selected unit ends at the same byte as a selected unit that holds it, the inner unit is
  still inside the outer unit. Rotter prints only the outer unit. For example, the first row of a
  Go `type X struct {…}` maps to the `type_declaration`, and the last row maps to the inner
  `type_spec`. Rotter prints one `type_declaration`.
- The same is true if the two units start at the same byte. For example, the first entry of a YAML
  file starts where the document starts. If rotter selects both, it prints only the document.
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
