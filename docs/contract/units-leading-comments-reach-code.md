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
covers:
  - src/comments.rs::File::new
  - src/comments.rs::File::standalone
  - src/comments.rs::File::in_file_region
  - src/comments.rs::File::start_byte
  - src/comments.rs::File::node_at_row
  - src/comments.rs::File::unit_for
  - src/comments.rs::File::follow
  - src/comments.rs::File::step
  - src/comments.rs::File::unit_below
  - src/comments.rs::File::file_level
  - src/comments.rs::File::leading_on_row
  - src/comments.rs::File::leading
  - src/comments.rs::File::trailing
  - src/comments.rs::File::related
  - src/comments.rs::holding_index
  - src/comments.rs::File::covered
  - src/comments.rs::File::opens_row
  - src/comments.rs::File::comments_ending
  - src/comments.rs::File::follow_from
---

# Rotter marks a comment before a unit as `leading` and a comment after code as `trailing` for that code.

## Contract

- [docs/terms.md](../terms.md) defines unit, row, gap, diff mode, selected unit and the other terms.
- A comment on the same row as the code of a unit and before it is a `leading` comment of that
  unit. An example is `/* c */ fn f`, also when an attribute is between them. If that row
  changed, rotter selects the unit.
- A multi-row block comment that ends on a code row belongs to that code and is `leading`. An
  example is `/* a<newline> b */ fn f`. If its first row changed, rotter also selects the unit.
  This is true in diff mode and in `--full`.
- A comment directly above the unit is also `leading` if comments connect it to the code. The
  connection can go through a comment on the code row, before the code. It can also go through a
  block comment that ends on the code row. If that block comment starts on a row above, each
  comment that starts on that row before it is also `leading`. Rotter lists the `leading`
  comments in source order.
- Take a comment before the topmost attribute of a unit.
  - The comment is a `leading` comment of the unit if it starts on a row above that attribute and no
    blank row is between them. This is true also if a blank row is between the attribute and the
    code, and across more attributes. If a blank row is between the comment and the topmost
    attribute, the comment is not a comment of the unit.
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
