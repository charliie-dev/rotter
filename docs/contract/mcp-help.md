---
id: mcp-help
tests:
  - mcp_help_prints_the_usage
behaviors: [mcp-server]
covers: [src/main.rs]
---

# `rotter mcp --help` prints the usage on stdout and stops with exit status 0.

## Contract

- `rotter mcp --help` prints the usage on stdout. The usage has `rotter mcp [--root <dir>]...`. The
  exit status is 0.

## Why

- Before a user sets up an MCP client, the user must know how to use `--root`. The help text must
  not make the process wait for MCP messages.
- The code looks for `--help` and `-h` in all arguments of `rotter mcp`, also in the place of a
  `--root` value. Thus `rotter mcp --root --help` prints the usage. The code returns before it
  reads stdin, so rotter does not start the server. The test checks only `--help`, and its stdin is
  empty. No test guards `-h`, the position of the flag or the stdin rule yet.
