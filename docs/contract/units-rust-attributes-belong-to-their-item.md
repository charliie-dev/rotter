---
id: units-rust-attributes-belong-to-their-item
tests:
  - a_changed_attribute_row_shows_in_the_unit_it_decorates
  - a_unit_starts_at_an_attribute_on_its_own_row
  - an_attribute_after_code_on_its_row_maps_to_no_item_it_does_not_reach
  - an_attribute_on_a_line_of_code_does_not_extend_the_next_unit
  - what_lies_between_an_attribute_and_its_code_past_a_blank_line_is_that_codes
  - a_unit_range_starts_after_a_node_that_only_ends_on_its_first_row
behaviors: [extract-units, extract-ranges]
covers:
  - src/comments.rs::File::new
  - src/comments.rs::File::scan
  - src/comments.rs::File::topmost
  - src/comments.rs::File::leads_row
  - src/comments.rs::File::after_comments
  - src/comments.rs::File::start_byte
  - src/comments.rs::File::decorated
  - src/comments.rs::File::follow
  - src/comments.rs::File::step
  - src/comments.rs::File::decorated_row
  - src/comments.rs::File::decorated_across
  - src/comments.rs::File::leading
  - src/comments.rs::File::node_range
  - src/comments.rs::File::covered
  - src/comments.rs::File::start_row
  - src/comments.rs::File::unit_or_top_level
  - src/comments.rs::File::row_of
  - src/lib.rs::Language::attribute_kinds
  - src/comments.rs::File::unit_across
  - src/comments.rs::File::follow_from
---

# Rotter counts a Rust attribute as part of the item that it decorates, but not an attribute that follows other code.

## Contract

- [docs/terms.md](../terms.md) defines unit, row, gap, diff mode, selected unit and the other terms.
- Rotter counts an attribute as part of the next unit only if no code is before the attribute on
  its row. This row is the row where the attribute starts. An attribute is on a row above the code
  if it starts on an earlier row than the code of the unit.
- Take such attributes on rows above the code of the unit. The range of the unit (`range.bytes`,
  `text`) starts on the row of the topmost one. It starts at the first character that starts on
  that row. This character is the attribute, or a comment before the attribute on that row.
  This is true also when a blank row or a doc comment is between the attribute and the code.
- An attribute on the same row as the code is also in the range (`#[inline] fn f`, `#[a] #[b] fn
  f`). This is true in diff mode (`--staged`, `--worktree` or `--base`) and in `--full`.
- If a row of an attribute changed, rotter selects the item that the attribute decorates. This
  includes an attribute that spans several rows.
- A comment between an attribute and its item belongs to that item. `extract-comment-relations`
  gives its relation. A gap between the
  attribute and the item (next to a blank row) also maps to that item.
- Take a comment on the same row as an attribute and before it:
  - If the code of the unit is also on this row (`/* c */ #[inline] fn f`), the comment is not in
    the range, because the range starts at the attribute. But it is still `leading`.
  - If the attribute is on a row above the code (`/* c */ #[inline]`, and `fn ff` on the next
    row), the comment is in the range.
- An attribute that follows code on the same row (`fn g() {} #[a]`) does not extend the next
  unit. These parts do not belong to the next item:
  - that attribute
  - its continuation rows
  - the names in it
  - the comments after it
- An attribute on a row that also holds the code that it decorates (`#[inline] fn f() {}`) does
  not extend the next unit. A comment above that row is not a comment of the next unit.
- The range of the next item starts at the first attribute or code that starts on its row. A node
  that starts on a higher row does not move the start of the range upward. Examples: the end of an
  attribute that follows code (`)]`), and the end of a multi-row inner doc.
- In two cases, rotter does not connect an attribute to an item:
  - No code follows the attribute before the end of the file.
  - An inner doc is between the attribute and the item.

  In both cases, a doc comment above the attribute becomes a comment unit.
- A comment below the code that an attribute decorates does not belong to that code. If no unit
  follows the comment, the comment is a comment unit.
- The range of a field of a struct does not start at the attributes or at the doc comments of
  that struct.

## Why

- An attribute changes the behavior of an item (`#[cfg]`, `#[test]`). If it changed, the review must
  see the comments of that item.
- The row of an attribute that follows other code belongs to that code. If rotter counted it in
  the next item, the range includes text that does not belong to it.
- The range must agree with `text`. If rotter counts the attribute, that decides the start of
  `range.bytes`.
