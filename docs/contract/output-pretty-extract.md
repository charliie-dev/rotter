---
id: output-pretty-extract
tests:
  - pretty_extract_matches_its_goldens
  - extract_renders_every_field_inert
  - a_comment_away_from_its_unit_is_set_off_and_a_complete_file_is_green
  - side_statuses_take_their_colour
  - parse_timeout_and_parser_not_installed_render_their_detail
behaviors: [output-pretty]
covers:
  - src/render.rs::hidden
  - src/render.rs::push
  - src/render.rs::clean
  - src/render.rs::code_lines
  - src/render.rs::DIM
  - src/render.rs::RED
  - src/render.rs::GREEN
  - src/render.rs::YELLOW
  - src/render.rs::Style::paint
  - src/render.rs::status_color
  - src/render.rs::lines_of
  - src/render.rs::unit
  - src/render.rs::extract
  - src/main.rs::output_flags
  - src/main.rs::main
  - src/main.rs::extract_command
  - tests/fixtures/output/*.pretty.txt
  - src/render.rs::finish
  - src/render.rs::text
---

# `rotter extract --pretty` prints the report as text, one section for each file, with numbered lines of code and the same exit status as JSON.

## Contract

- The first line shows the mode, the base and the repository. This Contract gives the first line
  for two modes. In base mode it is
  `base  <rev> (<first 12 characters of the commit>) → worktree  <repository>`. In full mode it is
  `full  worktree  <repository>`.
- Each file has one section. The section starts with `■` and shows:
  - the path, written as `<old> → <new>` for a rename
  - the kind of change, with `N%` if there is a similarity
  - the language
  - the status of the sides. If the two sides have the same status, rotter shows it one time. If
    not, rotter shows each side, for example `before read_error · after partial`.
- If a side has a detail, rotter prints another line, `<side> <status>: <detail>`. Rotter shows the
  detail with the rules of `output-pretty-sanitize` and adds no other words to it. This is the
  same for `parse_timeout` and `parser_not_installed`.
- For each unit, rotter first prints one line. It has the kind, the name if the unit has one, and
  `L<start>–<end>`. If lines of the unit changed, the line also has `changed <lines>`. The line
  numbers are separated by `, `. If the unit has a referenced name, the line also has
  `references <name>`.
- After the unit line, rotter prints these items in order:
  - the outer unit: `in <kind> <name>: <header>`
  - the marks, on one line:
    - `text truncated`, if `text_truncated` is true
    - `<N> more referencing units omitted`, if `omitted_reference_units` is more than 0
    - `overlaps a syntax error`, if `overlaps_syntax_error` is true
    - `changed between lines <a> and <b>`, for each pair `[<a>, <b>]` in `gaps_between_lines`. Such
      a pair shows a change that has lines only on the other side, between line `<a>` and line
      `<b>` of this side. An example is a line that the change removes, on the after side.
- Rotter prints the comment and the code line by line, each with a line number. A changed line has
  `~` after the line number. If two shown lines have line numbers that are not consecutive, rotter
  shows one line `┆` between them. An example is a comment that has other lines between it and its
  unit.
- In code, rotter keeps a tab as it is. It removes one CR at the end of each line and shows each
  other CR as `\u{d}`. It shows other control, bidi and zero-width characters as `\u{…}`, except
  the LF at which it ends a line. When a value has such characters, the output has the same number
  of lines as when the value is plain text.
- Under `untracked, not covered:`, rotter lists the untracked files that it did not analyze. An
  example is an untracked file when `--include-untracked` is not given.
- The last line is `<N> file · <M> unit · complete` or `incomplete`. Rotter writes `files` and
  `units` when the number is not 1.
- When rotter uses color:
  - For a file that rotter analyzed completely, `■` is green. For an incomplete file it is yellow.
  - The side status `ok` is green. `not_in_scope`, `skipped_symlink` and `skipped_submodule` are
    dim. `partial` is yellow.
  - Each other side status is red: `read_error`, `parse_timeout`, `parse_error`,
    `parser_not_installed`, `unsupported_dialect`, `contains_nul`, `not_utf8`,
    `non_utf8_path` and `unmerged`.
  - After you remove the SGR sequences, the output is the same as the output without color.
- When the test runs the rotter binary with `extract --pretty --color=never` on four test
  repositories:
  - The output has no ESC.
  - Rotter prints the real path of the repository. The test replaces each copy of this path in the
    output with `@REPO@`. After this replacement, the output is byte for byte the same as the four
    `.pretty.txt` files `complete`, `partial`, `truncated` and `injection` in
    `tests/fixtures/output/`.
  - The exit statuses are 0, 1, 0 and 0 in this order. They are the same as without `--pretty`.
  - You can put `--pretty` before or after the mode flag.

## Why

- A version for people must let them compare the line numbers and the code at once. They do not
  have to read the JSON.
- The file names, comments and code in a repository are not trusted. Before rotter shows them, it
  must make the control sequences harmless.
- `--pretty` changes only the format. A program that calls rotter can still use the exit status to
  know the result.
