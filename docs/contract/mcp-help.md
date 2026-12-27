---
id: mcp-help
tests:
  - mcp_help_prints_the_usage
  - mcp_help_is_found_in_any_position_without_reading_stdin
behaviors: [mcp-server]
covers:
  - src/main.rs::USAGE
  - src/main.rs::mcp_command
---

# `rotter mcp --help` prints the usage on stdout and stops with exit status 0.

## Contract

- `rotter mcp --help` prints the usage on stdout. The usage has `rotter mcp [--root <dir>]...`. The
  exit status is 0.
- `rotter mcp -h` does the same.
- Rotter looks for the flag in all arguments of `rotter mcp`, also in the place of a `--root`
  value. Thus `rotter mcp --root --help` prints the usage.
- Rotter does not read stdin. In the test, a read of stdin fails, and the exit status is still 0.

## Why

- Before a user sets up an MCP client, the user must know how to use `--root`. The help text must
  not make the process wait for MCP messages.
