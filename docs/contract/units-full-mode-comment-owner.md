---
id: units-full-mode-comment-owner
tests:
  - full_mode_reports_a_lone_comment_unit_with_itself_inside
  - a_full_mode_comment_with_no_other_relation_is_nearby
  - full_mode_gives_a_comment_before_code_on_its_row_to_that_code
behaviors: [extract-full]
covers:
  - src/comments.rs::full_units
  - src/comments.rs::File::standalone
  - src/comments.rs::File::in_file_region
  - src/comments.rs::File::node_at_row
  - src/comments.rs::File::unit_for
  - src/comments.rs::File::leading_on_row
  - src/comments.rs::File::trailing
  - src/comments.rs::File::related
  - src/comments.rs::File::follow
  - src/comments.rs::File::follow_from
  - src/comments.rs::File::unit_json
  - src/comments.rs::File::comment_json
---

# In `--full` mode rotter lists each comment under the unit that owns it, and a comment with no unit becomes a unit itself.

## Contract

- [docs/terms.md](../terms.md) defines unit, row, gap, diff mode, selected unit and the other terms.
- In `--full`, a comment on a row with code goes to the unit of the first code on that row.
  - If the comment is before the code, the relation is `leading`.
  - If the comment starts after the code, see the `nearby` rule below.
- An inner doc, and a comment before it on its row, do not belong to the code after it. This is
  true also when an attribute is between them. The rule `units-inner-docs-describe-the-file` has
  the details.
- If no unit holds the inner doc, the inner doc becomes a unit of its own (`block_comment` for
  `/*! */`).
- Take a file with `// lone`, a blank row, and then `fn f`. No unit holds the comment, and it has
  no owner unit. If a comment has no owner unit and no other comment maps to its comment unit,
  rotter lists that one comment with the relation `inside`.
- If other comments map to a comment unit, each comment keeps its own relation. For
  `/* a */ /* b */` the relations are `inside` and `trailing`. For `/* a */ /* b<newline> b */`
  they are `leading` and `inside`. This is true also if only one other comment maps to the unit.
- If rotter lists a comment under a unit, and the comment has none of these relations with the
  unit, the relation is `nearby`. The relations are `leading`, `inside`, `trailing` and
  `enclosing_leading`. For example, in `fn ff() {} fn gg() {} // c` the row of `// c` maps to
  `ff`, and `gg` is between `ff` and the comment. Rotter lists `// c` under `ff` with the
  relation `nearby`.

## Why

- `--full` starts from the comments. Each comment must be in the report, also when it belongs to
  no code.
- If a comment is its own unit, rotter lists it as `inside`. The agent can then see where the
  comment to review is.
- `nearby` tells the agent that the comment is only close in position. The comment does not
  always describe this unit.
