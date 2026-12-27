---
id: hook-loop-cap
tests:
  - the_loop_cap_fails_closed
  - concurrent_stops_respect_the_remaining_capacity
  - an_untrusted_state_directory_is_reported_not_silent
  - hook_aliases_share_one_counter_and_one_dedupe_slot
  - the_loop_cap_allows_two_requests_then_one_silent_stop
  - concurrent_stops_never_lose_a_count
  - a_state_file_is_a_regular_file_of_the_user_that_others_cannot_write
  - injectable_sources_have_no_state_without_a_home
behaviors: [hook-loop-cap, hook-state-fail-closed]
covers: [src/integration.rs, src/hosts.rs, src/config.rs, src/install.rs]
---

# The Stop hook asks for at most 2 reviews in a row for each host and session, and asks for none if it cannot count.

## Contract

- For each host and session, the hook asks for at most 2 reviews in a row. The third Stop writes no
  review request instead, and rotter sets the count to zero. A Stop that has no review request to
  send also sets the count to zero. This is also true if the Stop has no report. After that, two
  requests are possible again.
- A reset makes the content of the count file empty. An empty count file means a count of 0.
- The counts of different hosts and different sessions do not change each other.
- Each host and each session has a count file `<state>/<hook name>-count/<session>` with permissions
  `0600`. `<state>` is the state directory. The hook name is the name in `rotter hook <name>`, for
  example `claude-stop`.
- Stops that run at the same time count one after the other with a file lock, and no count is lost.
  In the test, the Stops have different reports.
  - If the count is 1 and two Stops come at the same time, only one can ask.
  - If the count is 0 and two Stops come at the same time, both can ask. The file content becomes
    `2\n`.
  - If the count is 2 and three Stops come at the same time, two of them can ask. The first
    Stop sets the count to zero.
- Rotter has no state directory if `ROTTER_STATE_DIR`, `XDG_STATE_HOME` and `HOME` give no absolute
  path. This is different from a state directory that does not exist on disk.
- `Sources::injectable_at` gives no state directory if it gets no home directory.
- If rotter has no state directory, the hook does not ask for a review (it fails closed).
- If the session id is not usable (refer to `integration-hook-session-id`), the hook does not ask
  for a review (it fails closed), and it writes no note.
- In each of these cases the hook does not ask for a review (it fails closed):
  - The location of the count file is a directory.
  - The group or other users can write the count file.
  - Rotter cannot write or search the state directory.
  - The state directory is a symbolic link to a location that does not exist (the error contains
    `vanished`).
  - The group or other users can write the state directory, for example with mode 0770 (the error
    contains `writable by other users`).
- In each of these cases, the hook also writes a message that contains `review request withheld`
  in the note channel of the host. If rotter has no state directory, the hook writes no such
  message.
- If the same state directory changes to mode 0700, the hook asks for a review again (refer to
  `hook-block-once-per-report`).
- If the count file is not empty and its content is not decimal digits and one newline (for example
  `x\n`, `+1\n` or `1`), the hook does not ask for a review. It writes a note that contains
  `review request withheld`, the path of the file and `is damaged; delete it`. After a reset, the
  hook can ask again. If the report has a new review request, the hook does not change the file.
- If the state directory does not exist, the first Stop that asks makes it, one level at a time. A
  reset does not create a file or a directory.
- Rotter uses a state file (a count file, or a record of a last block or of a note) only if it is a
  regular file of the current user and the group and other users cannot write it. Permissions `0644`
  are acceptable.
- An alias and the canonical name of a host (`claude` and `claude-stop`, `grok` and `grok-stop`)
  share one counter and one deduplication file. Rotter names both with the canonical hook name.
  - In the test, no Stop writes a note. The state directory then contains only two directories:
    `<hook>` and `<hook>-count`.
  - A note can add the directories `<hook>-errors` and `<hook>-notes` (refer to
    `hook-notices-once-per-session`). They are not count directories.

## Why

- The prompt that rotter injects can look like a message of the user. Without a limit, the agent
  can get requests to continue without end.
- If the hook asks when it cannot read the count, the limit has no effect. One request fewer is
  better.
- If a broken state directory causes only silence, the user does not know that the reviews
  stopped.
- If the two names of one host each have a count, a user can go around the limit when the two
  names alternate.
- One session can start two hooks at the same time (for example Grok and its Claude-compatible
  entry). The count must be correct also when they run in parallel.
- If other users can write a state file, they can reset the count each time. This removes the
  limit.
- A Stop with nothing to ask resets the count. The hook then ends the chain of requests of the host.
  A Stop that rotter holds back because it cannot count is different, and it does not reset the
  count.
- Rotter makes a missing state directory with mode `0700`.
- For Pi, Letta and OpenCode, `Sources::injectable` gives `Sources::injectable_at` the home
  directory from the password database (see `config-injectable-sources`). No test guards a missing
  home directory in `Sources::injectable` yet.
