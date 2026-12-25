---
id: hook-state-files-private
tests:
  - state_files_behind_a_link_are_neither_read_nor_written
  - a_fifo_state_file_does_not_hang_the_hook
behaviors: [hook-block]
covers: [src/integration.rs]
---

# The Stop hook does not follow a symbolic link at the deduplication file, and does not wait for a FIFO there.

## Contract

- In the tests, the deduplication file `<state>/<hook>/<session>` held the fingerprint of the same
  report before the Stop.
- If the deduplication file is a symbolic link, the hook does not treat it as "already asked". It
  prints `{"decision":"block",…}`. It does not write through the link to the file that the link
  points to.
- If the deduplication file is a FIFO, the hook does not hang. It prints `{"decision":"block",…}`
  and stops.

## Why

- A program that can put a link in the state directory can use it to make rotter overwrite
  another file. It can also fake "already reviewed" so that rotter skips the review.
- If a FIFO has no writer, the open call waits without end. A hung hook delays the turn of the
  host.
- The hook also accepts only a regular state file that the user owns and that others cannot write.
  The Contract `hook-loop-cap` lists the test for this rule.
