---
id: hook-notices-once-per-session
tests:
  - short_installed_timeout_reports_timeouts_once
  - invalid_config_warns_once_and_still_reviews_builtins
  - config_notes_are_announced_once_per_session
  - an_incomplete_report_with_units_is_noted_without_a_comment_and_reviewed_with_one
  - a_note_of_the_hook_has_no_raw_control_character
behaviors: [hook-failure-notice]
covers:
  - src/integration.rs::evaluate
  - src/integration.rs::verdict
  - src/integration.rs::hook_config
  - src/integration.rs::request
  - src/integration.rs::respond
  - src/integration.rs::first_time
  - src/integration.rs::record
  - src/integration.rs::seen
  - src/hosts.rs::CLAUDE
  - src/integration.rs::commented_units
---

# The Stop hook of Claude shows analysis failures and configuration errors in a `systemMessage`, and does not repeat the last message in a session.

## Contract

- This applies to claude, which shows notes in a `systemMessage`. Take a report that has no units,
  in which one or more changed files have no complete analysis (in the test, the time limit is 0).
  - The hook does not ask for a review.
  - It prints a `systemMessage` that contains `could not be analysed`.
  - It records the fingerprint of the report in `<state>/claude-stop-errors/<session>`.
  - If the same session stops again with the same report, the hook prints nothing.
- An incomplete report can have units. If no unit has a comment, the hook does the same as for a
  report without units. If a unit has a comment, the hook asks for a review, and the `reason`
  contains `report complete: false`. In the test, the incomplete report has a syntax error.
- If the configuration file is not valid (for example, `parse_timeout_seconds = 0`), the hook
  still analyzes with the built-in languages. If a unit in the report has a comment, the hook prints
  `{"decision":"block",…}`. The `systemMessage` starts with `rotter: config error: ` and ends with
  `; external languages disabled`.
  - The extraction command in the `reason` then has `--no-config`, so it does not stop with the same
    error. The `reason` also tells the agent to tell the user about the configuration file.
- Each note goes through the rules of `output-pretty-sanitize` for a one-line value.
- The hook records the configuration note for each session.
  - In one session, the hook does not print a note that is the same as the last note that it
    printed. Later requests have no `systemMessage`.
  - Another session gets the note once more.
  - If the content of the note changes (for example, to another invalid value), the hook shows
    the note once more.

## Why

- A note can have error text of git, and that text can have names from the repository.
- A report without units gives the agent nothing to review. The note tells the user that the
  analysis did not end.
- The hook records the configuration note in `<state>/claude-stop-notes/<session>`. The tests of
  `host-s0-installations-carry-over` name this path.
- A configuration error must not stop the review of the built-in languages.
- Most hosts do not show the note to the user. The agent can.
- If the hook repeats the same note at every Stop, the notes fill the screen of the user.
- The hook records a note only if it has a state directory. Without a state directory, the hook
  shows the note at each Stop.
- The hook remembers only the last note. If the notes go A, B, A, the hook shows the second A.
