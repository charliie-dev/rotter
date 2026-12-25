---
id: output-large-report-note
tests:
  - only_a_report_over_five_mib_gets_a_size_note
behaviors: [output-size-note]
covers: [src/main.rs]
---

# Rotter makes a size note only for an extraction report that is larger than 5 MiB.

## Contract

- Rotter makes a note only when the length of the report text is more than 5 MiB (5 × 2^20
  bytes). If the length is exactly 5 MiB or less, rotter makes no note.
- The note is `report is <N> MiB; consider limiting it with <way>`. `N` is the number of MiB with
  the decimals cut off. For example, 5 MiB and 1 byte gives 5.
- The function that makes the note gets `<way>` from the code that calls it. The function writes
  `<way>` into the note with no change, for example `-- <pathspec>` or `paths`.
- The test checks only this function. It does not check where the CLI or the MCP tool shows the
  note.

## Why

- The CLI code gives `-- <pathspec>` and prints the note on stderr as `rotter: <note>`. The MCP code
  gives `paths` and adds the note as one more text content of the result. The CLI measures the text
  that it prints, that is the JSON or the `--pretty` text. The MCP code measures the JSON text.
- A report that is too large fills the context of the agent. The note tells the user that a
  pathspec can make the scope smaller.
- The CLI and MCP limit the scope in different ways. The note must show the way that the caller can
  really use.
