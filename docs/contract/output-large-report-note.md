---
id: output-large-report-note
tests:
  - only_a_report_over_five_mib_gets_a_size_note
behaviors: [output-size-note]
covers:
  - src/main.rs::LARGE_REPORT
  - src/main.rs::size_note
  - src/main.rs::mcp_extract
  - src/main.rs::extract_command
  - src/mcp.rs::call_tool
---

# Rotter makes a size note only for an extraction report that is larger than 5 MiB.

## Contract

- Rotter makes a note only when the length of the report text is more than 5 MiB (5 × 2^20
  bytes). If the length is exactly 5 MiB or less, rotter makes no note.
- The note is `report is <N> MiB; consider limiting it with <way>`. `N` is the number of MiB with
  the decimals cut off. For example, 5 MiB and 1 byte gives 5.
- `<way>` is the text that the caller gives, with no change, for example `-- <pathspec>` or `paths`.

## Why

- A report that is too large fills the context of the agent. The note tells the user that a
  pathspec can make the scope smaller.
- The CLI and MCP limit the scope in different ways. The note must show the way that the caller can
  really use.
- The test checks only the function that makes the note, and not where a user sees the note.

## Not guarded

- The CLI gives `-- <pathspec>` and prints the note on stderr as `rotter: <note>`. It measures the
  text that it prints, that is the JSON or the `--pretty` text.
- The MCP tool gives `paths` and adds the note as one more text content of the result. It measures
  the JSON text.
