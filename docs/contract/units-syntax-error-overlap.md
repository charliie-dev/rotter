---
id: units-syntax-error-overlap
tests:
  - errors_touch_a_unit_only_when_they_share_a_byte
behaviors: [extract-partial]
covers:
  - src/comments.rs::Errors::add
  - src/comments.rs::Errors::finish
  - src/comments.rs::Errors::touches
  - src/comments.rs::File::scan
  - src/comments.rs::File::overlaps_error
  - src/comments.rs::File::unit_json
  - src/comments.rs::File::new
---

# Rotter marks a unit with `overlaps_syntax_error` only if a syntax error shares a byte with the unit or a zero-length error touches it.

## Contract

- Rotter compares each error with the byte range of the unit (`range.bytes`). The end of the range
  is exclusive.
- If an ERROR node with a length shares at least one byte with the unit, `overlaps_syntax_error`
  is true. An ERROR that ends right before the unit, or starts at the end of the unit, does not
  count.
- A zero-length error (a MISSING node, or an ERROR node with no bytes) touches the unit if it is
  inside the range of the unit or on one of the two boundaries. A position before the start or
  after the end of the unit does not touch it.
- The result does not depend on the order in which rotter finds the errors. A long ERROR that
  starts before the unit and spans the whole unit touches the unit. This is true also if a short
  ERROR starts between the long ERROR and the unit. This is true also if rotter finds the short
  ERROR first.

## Why

- Rotter marks only the units that really overlap. The agent can then trust that the text and the
  range of the other units came from a complete parse.
- A zero-length error means that a token is missing at some position. On the boundary of a unit it
  can also change the end of the unit.
- Rotter finds the errors with a binary search (issue #33). If it missed a long ERROR that
  contains a unit, a broken unit looks normal.
