---
id: units-inner-docs-describe-the-file
tests:
  - an_inner_doc_before_an_attribute_is_not_inside_the_item
behaviors: [extract-units, extract-full]
covers:
  - src/comments.rs::full_units
  - src/comments.rs::File::new
  - src/comments.rs::File::file_level_on
  - src/comments.rs::File::in_file_region
  - src/comments.rs::File::unit_for
  - src/comments.rs::File::step
  - src/comments.rs::File::unit_below
  - src/comments.rs::File::decorated_row
  - src/comments.rs::File::file_level
  - src/comments.rs::File::leading_on_row
  - src/comments.rs::File::leading
  - src/comments.rs::File::related
  - src/comments.rs::comment_style
  - src/comments.rs::File::comments_ending
  - src/comments.rs::File::follow
  - src/comments.rs::File::follow_from
---

# Rotter treats a Rust inner doc and the comments before it as comments about the file or module, not about the next item.

## Contract

- [docs/terms.md](../terms.md) defines unit, row, gap, diff mode, selected unit and the other terms.
- These comments describe the file, or the module that holds them:
  - the inner doc (`//!`, `/*! */`)
  - a comment on the row of the inner doc, before it
  - a comment above the inner doc, with only comments between them
  - a block comment that starts on a row above and ends on the row of the inner doc, before it

  They are not a `leading` or `inside` comment of the next item. This is true also when an
  attribute or a blank row is between the inner doc and the item.
- If a changed row holds only these comments, rotter does not select the next item. If the row of
  the top comment changed, rotter selects that comment as a comment unit (`line_comment` for
  `// License.`).
- If a changed row holds these comments and an attribute, rotter selects the item that the
  attribute decorates. The `comments` of the item are empty.
- When rotter looks upward for the `leading` comments of an item, it stops at each row of a
  multi-row inner doc (`/*! x<newline> y */ #[a]`). This includes the attribute row where the
  inner doc ends. If the item changed, its `comments` do not include the inner doc or a comment
  above the inner doc.
- In `--full` mode:
  - These comments are not comments of the next item. Rotter does not list them under that item.
  - If such a comment is in the body of a unit, it belongs to that outer unit. For example,
    `/*! F */ mod m { /* b<newline> b */ /*! G */ }` belongs to `m`.
  - If no unit holds such a comment, each comment becomes a unit.
  - A comment on the same row after the last inner doc is still a `leading` comment of the item
    (`/*! i */ /* c */ fn f`).
  - A comment can start after code and end on the row of an inner doc. This comment stays with
    that code. An inner doc that starts after code on its row also stays with that code. Rotter
    lists each of them under the unit of that code.

## Why

- An inner doc is documentation for the outer module. If rotter gave it and the comments above it
  to the first item, the agent compares text about the module with one function.
- The comments before an inner doc can be of different types. If one type went past the inner
  doc, all of these comments go to the item.
- An attribute still belongs to the item that it decorates. If the attribute changed, a review of
  the item is necessary.
