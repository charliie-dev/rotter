---
id: output-extract-json-golden
tests:
  - default_extract_output_is_byte_identical_to_head
behaviors: [output-json, extract-exit-codes]
covers:
  - src/git.rs::Side::status
  - src/git.rs::parse_status
  - src/git.rs::change_kind
  - src/git.rs::hunks_json
  - src/git.rs::toplevel
  - src/git.rs::extract_with
  - src/git.rs::report_json
  - src/git.rs::Run::load
  - src/git.rs::Run::file
  - src/git.rs::Run::side_json
  - src/comments.rs::File::range
  - src/comments.rs::File::node_range
  - src/comments.rs::File::comment_json
  - src/comments.rs::File::unit_json
  - src/json.rs::Json::write
  - src/json.rs::Json::is_scalar
  - src/json.rs::write_inline
  - src/json.rs::write_block
  - src/json.rs::pad
  - src/json.rs::write_str
  - src/main.rs::main
  - src/main.rs::extract_command
  - tests/fixtures/output/*.json
  - src/json.rs::Json::fmt
---

# `rotter extract` without `--pretty` prints JSON that is byte for byte the same as the fixed golden files.

## Contract

- `rotter extract --base HEAD~1` prints JSON on stdout. This JSON has the real path of the
  repository. The test replaces each copy of this path, in its JSON-escaped form, with `@REPO@`.
  After this replacement, the JSON is byte for byte the same as the golden file of the same case:
  `complete.json`, `partial.json` or `injection.json` in `tests/fixtures/output/`.
- The three cases are:
  - `complete.json`: a change, a rename and a delete, and one text file that rotter does not analyze
    (the status `not_in_scope`). The exit status is 0.
  - `partial.json`: one file with a syntax error. The exit status is 1.
  - `injection.json`: a path and an untracked file name that contain control characters, bidi
    characters and newlines. A comment contains control characters and bidi characters. One file
    has CRLF line ends. The exit status is 0.
- After the replacement, the JSON has no `/private`, no `/var/folders`, no path of the system
  temporary directory and no name of a test directory. Thus rotter writes the repository path
  only as its real path, and it writes no path of its temporary files.
- If the path of the repository is longer or shorter, the JSON is the same after the
  replacement.

## Why

- The test makes each test repository with a fixed author, committer and date, so the commit ids in
  the report do not change. No configuration file is present.
- After rotter adds output features such as `--pretty`, the content and the bytes of the default
  JSON must not change. Then the programs that read the JSON do not break.
- The golden test accepts only one replacement. So a change in a field, in the order or in the
  way of escape makes the comparison fail.
