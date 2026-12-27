---
id: git-parse-timeout-detail
tests:
  - a_timeout_names_the_run_budget_only_when_it_was_shorter_than_the_limit
behaviors: [parse-timeout]
covers:
  - src/git.rs::timeout_detail
  - src/git.rs::Run::side_json
  - src/git.rs::Options::new
  - src/config.rs::DEFAULT_PARSE_TIMEOUT
---

# When the parse of a file times out, rotter says in `detail` if the time limit of the whole run or `parse_timeout_seconds` stopped it.

## Contract

- Before rotter parses a file, it sets the time for this parse: the shorter of
  `parse_timeout_seconds` (default 60) and the time that remains for the run.
- If the parse stops at this time, and this time was shorter than `parse_timeout_seconds`, `detail`
  is `stopped: the run's time budget ran out during this file`.
- If the parse stops at this time, and this time was equal to or longer than
  `parse_timeout_seconds`, `detail` starts with `stopped after <limit in seconds> s;`.
- `detail` is the field of the side (`before` or `after`) whose parse stopped. For a side that
  rotter did not start, see `extract-deadline-and-cancel`.

## Why

- A hook has a soft time limit for the whole run. When that limit ends, a higher
  `parse_timeout_seconds` does not help, so the message must not tell the user to change it.
- If the limit for each file caused the stop, the user must know where to change it.

## Not guarded

- After `stopped after <limit in seconds> s;`, the message gives the name of the setting and the
  location of the configuration file. `$XDG_CONFIG_HOME` is literal text in the message.
