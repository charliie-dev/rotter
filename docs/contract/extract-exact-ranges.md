---
id: extract-exact-ranges
tests:
  - unicode_crlf_and_special_file_names_keep_exact_ranges
behaviors: [extract-ranges]
covers:
  - src/comments.rs::File::new
  - src/comments.rs::File::range
  - src/comments.rs::File::node_range
  - src/comments.rs::File::start_byte
  - src/comments.rs::File::comment_json
  - src/comments.rs::File::unit_json
  - src/comments.rs::File::name_line
  - src/comments.rs::last_row_of
  - src/git.rs::Run::load
  - src/git.rs::Run::blob_id
  - src/git.rs::parse_raw
  - src/git.rs::diff_args
---

# Rotter keeps the ranges and text of units and comments exactly equal to the snapshot for multi-byte UTF-8, CRLF, and special file names.

## Contract

- If a path has spaces or non-ASCII characters (for example `dir with space/é.rs`) and the content
  has multi-byte characters and CRLF line ends, the report is complete.
- `range.bytes` of each unit and comment is the UTF-8 byte offset in the snapshot (the end is not
  in the range). If `text_truncated` is `false`, `text` equals the text of the snapshot in that
  range. `range.lines` is a closed range that starts at 1. `blob` equals the id that
  `git hash-object --no-filters` calculates for that snapshot.
- In the test file, the unit `café` has `name: "café"`. Its comment `// Café ☕ returns one.` is
  `leading` with `changed: false`.

## Why

- The agent finds and changes comments by range. If a range is wrong by one byte, the agent changes
  the wrong place.
- If rotter mixes byte offsets with character positions, or rewrites line ends, the ranges are
  correct only for pure ASCII files with LF.
