---
id: output-closed-stdout-keeps-exit-status
tests:
  - a_closed_stdout_keeps_the_earned_exit_status
behaviors: [output-errors]
covers:
  - src/main.rs::emit
  - src/main.rs::main
  - src/main.rs::extract_command
---

# Rotter keeps its exit status when the reader closes stdout early.

## Contract

- The reader of stdout can close the pipe before rotter writes its output. Then a write gives
  `EPIPE`. The test closes the reader before rotter starts.
- For `--skill` and `--help` in this condition, rotter does not panic and prints nothing on stderr.
  The exit status is 0.
- For `extract` with a report that is not complete, the exit status is 1. The closed stdout causes
  no message on stderr.

## Why

- A reader that takes only the first lines and then closes the pipe is normal use. It is not an
  error.
- Thus the result must not change, and rotter must not print noise.
- The function `emit` in `src/main.rs` gives the exit status that the command has when the write
  succeeds.
- This rule is for the commands that write through `emit`. The command `rotter mcp` is different:
  if its write fails, it prints `rotter: mcp: <error>` and stops with exit status 2.
- A command such as `extract` can print a note on stderr before it writes the report.
