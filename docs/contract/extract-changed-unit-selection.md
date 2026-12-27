---
id: extract-changed-unit-selection
tests:
  - comment_only_change_maps_to_the_documented_unit
  - deleted_function_is_reported_on_the_before_side
  - removed_lines_inside_a_function_select_the_after_function
  - removed_doc_line_selects_the_documented_unit_on_both_sides
  - a_change_inside_a_function_selects_the_function_not_its_declarations
  - a_change_across_a_header_and_its_body_is_one_unit
  - an_added_blank_line_inside_a_function_selects_the_function
  - removed_lines_select_the_enclosing_unit_not_the_next_member
  - changed_file_level_comments_are_their_own_unit_right_above_code
  - function_values_are_units_and_keep_their_leading_comments
behaviors: [extract-units]
covers:
  - src/comments.rs::units
  - src/comments.rs::File::new
  - src/comments.rs::File::node_at_row
  - src/comments.rs::File::chain
  - src/comments.rs::File::unit_for
  - src/comments.rs::File::follow
  - src/comments.rs::File::follow_from
  - src/comments.rs::File::step
  - src/comments.rs::File::unit_below
  - src/comments.rs::File::unit_across
  - src/comments.rs::File::topmost
  - src/comments.rs::File::start_byte
  - src/comments.rs::File::in_file_region
  - src/comments.rs::File::file_level
  - src/comments.rs::File::comment_json
  - src/comments.rs::File::unit_json
  - src/comments.rs::File::is_unit
  - src/lib.rs::Language::unit_kinds
  - src/lib.rs::Language::function_kinds
  - src/lib.rs::Language::function_value_kinds
  - src/lib.rs::Language::attribute_kinds
  - src/comments.rs::directive
---

# Rotter selects the innermost unit at each changed line, and shows only the outer unit when one selected unit is in another.

## Contract

- For each changed line, rotter selects the innermost unit that holds the first code on that line
  (see `units-changed-rows-map-to-units`). A function is one unit: a change in a function body (also
  a single added blank line) selects the function, not a unit in the body. `changed_lines` lists the
  changed lines of the after side.
- In diff mode, if one selected unit is in another selected unit, the report shows only the outer
  unit. Its `changed_lines` contains the changed lines of both.
- If one change covers both the start of a declaration and its body, rotter selects one unit.
  `changed_lines` lists all changed lines.
- If a change only deletes lines, the after side selects the unit that contains the place of
  deletion. `changed_lines` is empty. `gaps_between_lines` lists the two lines around the deletion
  (for example `[[5, 6]]`). Rotter does not select the next member after the deletion.
- If no unit contains the place of the deletion (for example a comment before `package`), the after
  side has no unit for this change.
- If a change deletes a whole function, the before side lists the function and its comment
  (`changed: true`). `units` of the after side is empty.
- If a change is only in a doc comment, rotter selects the unit that the comment describes. A Rust
  unit starts at its attribute line, and its `text` also starts at that line.
  - If the change edits a line of the comment, the comment on the after side has `changed: true`.
  - If the change only deletes a line of the comment, the comment on the before side has
    `changed: true`. The comment on the after side has `changed: false`, and
    `gaps_between_lines` shows the place of the deletion (for example `[[1, 2]]`).
- A changed file-level comment is a unit of its own. File-level comments are the `//!` inner doc, a
  shebang, and a plain comment above a file-level comment. The `kind` of the unit ends with
  `comment`, and the comment is `inside` that unit with `changed: true`. A shebang also has
  `directive: "shebang"`. Rotter does not give such a comment to the code below it.
- If code assigns a function value to a variable or field (Lua `M.h = function`, Go
  `var H = func`, Nix `f = x: ...`), a change in its body selects one unit. Rotter selects
  the assignment as one unit. That unit has the leading comment above the assignment.

## Why

- A comment describes the whole function or declaration. If rotter selects only an inner local
  variable, it misses the comment that must have a review.
- A change that only deletes lines has no after line number. `gaps_between_lines` is the only way
  for the agent to find the place of deletion.
- Other code can refer to the comments of deleted code, or they can leave a remainder. The before
  side shows the agent what the change deleted.
- A file-level comment describes the whole file. If rotter gives it to the first function, it
  misleads the review.
