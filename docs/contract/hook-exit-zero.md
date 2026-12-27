---
id: hook-exit-zero
tests:
  - every_hook_name_exits_zero
  - unknown_hooks_and_failing_binaries_never_block
  - a_yaml_file_too_deep_for_its_grammar_still_lets_the_hook_exit_0
behaviors: [hook-exit-zero]
covers:
  - src/main.rs::hook
  - src/main.rs::utf8_args
  - src/main.rs::main
  - src/main.rs::output_flags
  - src/integration.rs::command
  - src/integration.rs::respond
  - src/lib.rs::checked
  - src/lib.rs::parse_with_stop
  - csrc/yaml.c::serialize
  - csrc/yaml.c::rotter_yaml_take_truncated
  - src/grammar.rs::language
  - src/grammar.rs::take_truncated
---

# Every `rotter hook …` command stops with exit status 0, and the installed commands also return 0 when the binary fails.

## Contract

- If `rotter hook` gets an unknown name (`bogus`, `Claude`, `cursor`, `mastracode`, `kilo`), no
  name, or extra arguments, the exit status is 0 and stdout is empty. stderr contains
  `unknown hook`.
- If an argument is not UTF-8, the exit status is 0 and stdout is empty.
- If a known hook name (claude, grok, codex, copilot, droid, pi, letta, opencode) gets input that
  rotter cannot parse, the exit status is 0. stdout and stderr are both empty.
- This is also true when the command has `--timeout` with a value that is not a positive integer
  (for example `x` or `0`). Rotter does not treat such a value as an error. It ignores the value.
- If a file has nesting so deep that the scanner of the YAML grammar cannot handle it (for example,
  253 levels), the hook still stops with exit status 0.
- Each command that install writes for a host without a shim ends with ` || true`. The test takes
  the commands of claude and grok. If the binary in the command exits with status 2, and `/bin/sh
  -c` runs the command, the exit status is 0 and stdout is empty.

## Why

- The host treats a hook exit status that is not 0 as a failure or as a signal to continue. A
  problem in rotter must not interrupt or change the turn of the user.
- The host can also call an old or broken binary. The ` || true` makes sure that such a binary
  cannot force a continuation with its exit status.
- When the parser aborts, the process stops, and no panic guard can catch the abort. The parser
  must therefore stop deep YAML itself.

## Not guarded

- Valid input with an empty session also gives exit status 0. The test `the_loop_cap_fails_closed`
  of `hook-loop-cap` runs this input, but it asserts only that stdout is empty.
- With input that rotter cannot parse, the names `claude-stop` and `grok-stop` also give exit
  status 0.
