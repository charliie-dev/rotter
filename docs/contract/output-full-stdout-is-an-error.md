---
id: output-full-stdout-is-an-error
tests:
  - a_full_stdout_is_an_error
behaviors: [output-errors]
---

# `rotter --skill` and `rotter --version` report an error with exit status 2 when they cannot write their output for a cause other than a closed pipe.

## Contract

- When rotter prints the skill (`--skill`) or the version (`--version`), the write to stdout can
  fail for a cause other than a closed pipe. An example is a full device (`ENOSPC`), as when stdout
  is `/dev/full` on Linux.
- Then rotter prints `cannot write output` on stderr. The exit status is 2.

## Why

- If rotter reports success but the output is not complete, the caller gets an incomplete
  document.
- Thus a real write failure must be an error.
- The code prints `rotter: cannot write output: <cause>`. The test checks only the words
  `cannot write output`.
- The test compiles only on Linux, because `/dev/full` is a Linux device. This Contract has no
  `covers` for that reason: on other platforms, the test cannot run. Thus no hook reminds you of
  this Contract when you edit `src/main.rs`.
- `rotter mcp` does not use this message. If its write fails, it prints `rotter: mcp: <error>`.
