---
id: extract-partial-on-syntax-error
tests:
  - syntax_errors_keep_the_units_that_parsed
behaviors: [extract-partial]
covers:
  - src/git.rs::parse_status
  - src/git.rs::Run::side_json
  - src/comments.rs::error_lines
  - src/comments.rs::Errors::add
  - src/comments.rs::Errors::finish
  - src/comments.rs::Errors::touches
  - src/comments.rs::File::scan
  - src/comments.rs::File::overlaps_error
  - src/comments.rs::File::new
  - src/comments.rs::File::unit_json
  - src/comments.rs::File::comment_json
---

# When a file has a syntax error, rotter still lists the units that it can parse with their comments and marks that side `partial`.

## Contract

- If a file has a syntax error, `status` of that side is `partial`. `detail` contains `line`, and
  `complete` of the report is `false`.
- Rotter still lists a changed unit that does not overlap the error. Its `overlaps_syntax_error` is
  `false`, and its leading comment has `relation: "leading"`.

## Why

- Real scripts often have parts that Tree-sitter cannot parse. If rotter dropped the whole file
  because of this, the changed functions get no review.
- `partial` and the overlap flag tell the reader which results can be inaccurate.
