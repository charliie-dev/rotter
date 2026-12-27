---
id: hook-state-files-private
tests:
  - state_files_behind_a_link_are_neither_read_nor_written
  - a_fifo_state_file_does_not_hang_the_hook
  - a_state_file_is_a_regular_file_of_the_user_that_others_cannot_write
behaviors: [hook-block, hook-loop-cap, hook-state-fail-closed]
covers:
  - src/integration.rs::state_file
  - src/integration.rs::private_file
  - src/integration.rs::lock_count
  - src/grammar.rs::OPEN_FLAGS
  - src/grammar.rs::O_NOFOLLOW
  - src/grammar.rs::O_NONBLOCK
---

# The Stop hook uses only a regular state file that others cannot write, and does not follow a link or wait for a FIFO.

## Contract

- Rotter uses a state file (a count file, or a record of a last block or of a note) only if it is a
  regular file of the current user and the group and other users cannot write it. Permissions `0644`
  are acceptable.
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
- If other users can write a count file, they can reset the count each time. This removes the limit
  of `hook-loop-cap`.
