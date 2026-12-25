---
id: units-leading-comments-reach-code
tests:
  - a_comment_that_starts_where_the_unit_ends_trails_it
  - code_after_a_block_comment_on_its_row_is_that_rows_unit
  - a_block_comment_that_ends_on_a_code_row_belongs_to_that_code
  - comments_before_a_unit_on_its_row_lead_it_past_attributes_and_inner_docs
  - leading_comments_on_the_units_row_after_attributes_above_it
  - a_comment_above_follows_through_to_the_code_it_leads
  - a_comment_before_the_topmost_attribute_leads_past_a_blank_line
behaviors: [extract-units]
covers: [src/comments.rs]
---

# Rotter marks a comment before a unit as `leading` and a comment after code as `trailing` for that code.

## Contract

- A unit is a syntax node of a kind that the grammar lists in `units`, for example a function, a
  declaration or a configuration key. A comment that belongs to no unit is a unit itself (a
  comment unit).
- A row is one line of the file. Rows are numbered from 1, as in `range.lines`.
- Rotter selects a unit when it puts the unit in `units` of the report.
- A comment on the same row as the code of a unit and before it is a `leading` comment of that
  unit. An example is `/* c */ fn f`, also when an attribute is between them. If that row
  changed, rotter selects the unit.
- Diff mode is a mode with `--staged`, `--worktree` or `--base`.
- A multi-row block comment that ends on a code row belongs to that code and is `leading`. An
  example is `/* a<newline> b */ fn f`. If its first row changed, rotter also selects the unit.
  This is true in diff mode and in `--full`.
- A comment directly above the unit is also `leading` if comments connect it to the code. The
  connection can go through a comment on the code row, before the code. It can also go through a
  block comment that ends on the code row. If that block comment starts on a row above, each
  comment that starts on that row before it is also `leading`. Rotter lists the `leading`
  comments in source order.
- Take a comment before the topmost attribute of a unit.
  - If the comment starts on a row above the row of that attribute, it is a `leading` comment of
    the unit. This is true also across a blank row and across more attributes.
  - If the comment starts on the row of that attribute, it is in the range of the unit. This is
    true when the code of the unit is on a lower row. Its relation is `inside`. For example,
    `/* c */ #[test]`, a blank row, and then `fn f`.
  - Rotter lists each of these comments one time in diff mode and one time in `--full`.
- A comment that starts after the end of a unit, on the last row of the unit, is a `trailing`
  comment of that unit. The space between them is optional, for example `fn ff() {}// t`.
  `extract-comment-relations` gives the characters that can be between them.
- That comment and the comments above it are not `leading` for the next unit.
- When rotter looks upward for `leading` comments, it stops at an inner doc (`//!`, `/*! */`).
  - The inner doc, a comment on the same row before it, and a comment above it do not belong to the
    unit.
  - A comment on the same row after the inner doc is still `leading`.
  - If a comment above an inner doc changed, rotter selects that comment itself as a comment unit
    (for example a `line_comment`), not the unit below.

## Why

- A comment before code usually explains that code. If one side changed, a review of the other side
  is necessary.
- A comment after code talks about the code before it. If rotter gave it to the next unit, the agent
  compares it with the wrong code.
- An attribute between a comment and code is common (`#[test]`, `#[cfg]`). If rotter did not
  cross it, rotter misses the doc comment.
- An inner doc describes the outer module or the whole file. It does not describe the next item.
