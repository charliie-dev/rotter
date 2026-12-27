---
id: output-pretty-documents
tests:
  - status_renders_aligned_and_inert
  - integration_renders_its_result_and_notes
  - parser_list_renders_rows_with_sources_and_details
  - parser_install_renders_results_and_the_notice
behaviors: [output-pretty]
covers:
  - src/render.rs::hidden
  - src/render.rs::push
  - src/render.rs::clean
  - src/render.rs::RED
  - src/render.rs::GREEN
  - src/render.rs::YELLOW
  - src/render.rs::Style::paint
  - src/render.rs::table
  - src/render.rs::or_dash
  - src/render.rs::status
  - src/render.rs::integration
  - src/render.rs::parsers
  - src/render.rs::parser_install
---

# `--pretty` prints the documents of status, integration, parser list and parser install as aligned tables, and control characters in values never appear as they are.

## Contract

- Each column is as wide as its longest value, and the header is a value too. There are at least
  two spaces between columns. A field that has no value shows `-`. The three rows after the empty
  line of the status table are a separate table.
- `integration status`:
  - The header is `host`, `support`, `state`, `path`. Each host has one row.
  - If `state` is not `installed` or `not_installed`, the next line prints `detail` with two spaces
    of indent.
  - Each item of `notes` has its own line with two spaces of indent.
  - After one empty line, rotter prints three rows: `grok compat`, `git` and `executable`.
- `integration install|uninstall` prints one row, `<host>  <result>  <path>`. Each item of `notes`
  has its own line with two spaces of indent.
- `parser list`:
  - The header is `name`, `state`, `path`.
  - If `installed` is true, the `state` is `installed`. If `enabled` is true and `installed` is
    false, the `state` is `not installed`. If both are false, the `state` is `available`.
  - If there is a `source`, rotter prints the line `  source <source>`. If there is a `detail`,
    rotter prints it on its own line with two spaces of indent.
- `parser install`:
  - Each grammar has one row, `<name>  <result>  <path or ->`. If there is a `detail`, rotter prints
    it on the next line with two spaces of indent.
  - Before each item of `notes`, rotter prints one empty line.
- When rotter uses color, these values have these colors. Other values can have colors too:
  - status `installed`: green (SGR 32)
  - `compat` `found`: yellow (33)
  - `compat` `unknown`: red (31)
  - integration `removed`: green
  - parser install `installed`: green
  - parser install `failed`: red
- After you remove the SGR sequences, the status output is the same as the output without color.
- Rotter applies the one-line rules of `output-pretty-sanitize` to each value that comes from data.
  Examples are a host id, a path, a detail, a note, a grammar name and a source. Rotter shows
  control characters, bidi control characters, zero-width characters and newlines as `\u{…}`.
  When a value has such characters, the output has the same number of lines as when the value is
  plain text. This is true with or without color.

## Why

- Aligned columns show the state of each host or grammar at a glance.
- The configuration file of a host, or the error output of cc or git, can have terminal control
  sequences. When rotter shows them as `\u{…}`, they cannot move the cursor, change the title,
  write to the clipboard or change the screen.
- Rotter escapes the newline, so one value cannot make a false extra row.
- Color is only an extra style. The content does not change when you remove it.
