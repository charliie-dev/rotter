---
id: install-hook-never-builds
tests:
  - hook_never_builds_and_uses_installed_grammars
  - fifo_parser_source_does_not_block_the_hook
behaviors: [parser-install, hook-failure-notice]
covers:
  - src/grammar.rs::Grammar::language
  - src/grammar.rs::Grammar::library
  - src/grammar.rs::read_inputs
  - src/grammar.rs::read_input
  - src/grammar.rs::OPEN_FLAGS
  - src/integration.rs::evaluate
  - src/integration.rs::verdict
---

# The Stop hook uses only the installed external grammars, never compiles one, and does not hang when it reads a source.

## Contract

- If an external language is not installed, `rotter hook claude-stop` does not run `cc`. It exits
  with status 0 and prints a note that a file `could not be analysed`.
- After the installation, the extraction gets units and comments for both the before and the after
  side, with the range and `changed`. The hook asks for a review one time. If the same report comes
  a second time, the hook prints nothing.
- If the `parser.c` of a local source is a FIFO, rotter does not wait on it. It does not accept the
  file at once because it is not a regular file. The hook prints a note `could not be analysed`. The
  extraction report gives `parser_not_installed` for that file.

## Why

- The hook runs automatically each time an agent ends a turn, and the user did not agree to a
  compile. Only the `parser install` command that the user runs on purpose can download or compile.
- A read of a FIFO waits without end. If the hook hangs, the host waits until its own timeout.
- If there is no grammar, the agent must still know that rotter did not analyze a file. But rotter
  does not block the agent.
- `read_input` opens the file with `O_NONBLOCK | O_NOFOLLOW` and accepts only a regular file. For
  Claude and Codex, the note is a `systemMessage`. For the other hosts, it goes to stderr.
