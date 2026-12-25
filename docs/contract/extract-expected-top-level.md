---
id: extract-expected-top-level
tests:
  - a_top_level_other_than_the_expected_one_is_refused
behaviors: [mcp-roots]
covers: [src/git.rs, src/main.rs]
---

# When the caller gives an expected repository top level, rotter extracts only if the top level that git reports is the same.

## Contract

- If `Options.expect_top` differs from the repository top level that git reports, the extraction
  stops with an error. The message contains `not the checked repository`.
- If the two are the same, the extraction gives a report and no error.
- Rotter compares `Options.expect_top` with the top level that `git rev-parse --show-toplevel`
  gives. It does not resolve `Options.expect_top`, so the caller must give the real path.

## Why

- The MCP server makes sure that the directory is in `--root` before it starts an extraction.
- Between that check and the extraction, someone can replace the directory with another repository.
- The extraction makes the check again, before it reads any content. This way rotter does not read a
  repository outside the range.
