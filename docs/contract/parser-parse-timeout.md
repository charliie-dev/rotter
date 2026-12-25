---
id: parser-parse-timeout
tests:
  - zero_parse_timeout_reports_every_in_scope_side
  - the_hook_of_every_host_sets_a_run_deadline
behaviors: [parse-timeout]
covers: [src/git.rs, src/lib.rs, src/integration.rs]
---

# When the parse of a file takes longer than `parse_timeout_seconds` (default 60), rotter marks the file as `parse_timeout` and says where to set the limit.

## Contract

- Each in-scope file side has its own parse limit, `parse_timeout_seconds` (default 60). If
  `Options.deadline` leaves less time, the limit is the time that is left.
  - If the parse takes longer, the `status` of that side is `parse_timeout`.
  - If `Options.deadline` is not set, or leaves more time than the limit, `detail` mentions
    `parse_timeout_seconds`.
  - `complete` in the report is `false`.
- If `Options.parse_timeout` is zero, all in-scope file sides are `parse_timeout` (in the test, the
  Go and Lua files). This is true even if the file is small and the parser has no time to check the
  progress. Only the library API can set zero, because the configuration accepts
  `parse_timeout_seconds` only from 1 to 3600.
- A file that is not in scope is still `not_in_scope`. The limit does not change it.
- If a shim gives the hook a `--timeout`, the hook of each host sets `Options.deadline`. See
  `hook-run-budget` for its value.
- If rotter runs the same repository with the default limit, all these files parse to the end. The
  `status` is `ok`, and `complete` is `true`. In the test, the Go file has one unit.

## Why

- One file with a bad structure must not make the extraction wait forever, because a hook has only a
  limited time.
- `detail` names the setting, so the user knows where to change the limit.
- Rotter checks the time limit before the parse starts. A zero limit then always times out, and a
  small file that parses very fast does not escape the check.
- If `Options.deadline` leaves less time than the limit, `detail` says that the time budget of the
  run ran out during this file. It does not mention `parse_timeout_seconds`.
- The hook also sets `Options.deadline` without `--timeout`. The tests
  `short_installed_timeout_reports_timeouts_once` of `hook-notices-once-per-session` and
  `grok_run_budget_comes_from_rotter_json` of `hook-run-budget` assert this for claude and grok.
