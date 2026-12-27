---
id: mcp-extract-tool
tests:
  - extract_runs_the_cli_arguments_and_reports_tool_errors_in_the_result
  - notes_follow_the_report_as_text_content
  - cli_args_map_every_mode_and_refuse_mismatches
  - mcp_serves_extract_and_the_skill_until_stdin_closes
  - mcp_stops_with_an_error_when_nobody_reads_its_answers
behaviors: [mcp-server, mcp-stdin-close]
covers:
  - src/mcp.rs::ARGUMENTS
  - src/mcp.rs::cli_args
  - src/mcp.rs::mode_args
  - src/mcp.rs::string_arg
  - src/mcp.rs::strings_arg
  - src/mcp.rs::bool_arg
  - src/mcp.rs::call_tool
  - src/mcp.rs::tool_error
  - src/mcp.rs::complete
  - src/mcp.rs::serve_until
  - src/mcp.rs::MCP_GUIDE
  - src/mcp.rs::get_prompt
  - src/main.rs::SKILL
  - src/main.rs::mcp_extract
  - src/main.rs::mcp_command
  - src/git.rs::report_json
  - src/mcp.rs::INVALID_PARAMS
  - src/mcp.rs::RpcError::params
  - src/mcp.rs::SERVER_INFO_KEY
---

# The MCP `extract` tool changes its arguments to the CLI arguments of `rotter extract` and puts the report, notes and errors in the tool result.

## Contract

- Each request in this Contract has a valid `_meta` (see `mcp-request-validation`).
- Rotter changes the arguments to CLI arguments with these rules. The order is `extract`, the mode,
  `--include-untracked`, `--no-config`, each `--lang` and `-C`. If `paths` is not empty, rotter then
  adds `--` and the pathspecs:
  - If `mode` is `staged`, `worktree` or `full`, rotter uses `--staged`, `--worktree` or `--full`.
    If `mode` is `"base"` and `base` is given, rotter uses `--base <base>`.
  - If `include_untracked` is `true`, rotter uses `--include-untracked`. If `no_config` is `true`,
    it uses `--no-config`.
  - For each item of `lang`, rotter uses `--lang <item>`.
  - If `directory` is given, rotter uses `-C <directory>`.
  - Rotter puts `paths` after `--`. An item that starts with `-` is also a pathspec.
- In these cases rotter does not run the extraction. It returns a tool result with
  `isError: true` and `resultType: "complete"`. The cases are:
  - an argument is not known, for example `colour`
  - `mode` is missing or is not known. If `arguments` is missing or `null`, `mode` is missing
  - `mode` is `"base"` and `base` is not given
  - `base` is given with another mode
  - the type of an argument is wrong, for example `paths` is a string, `include_untracked` is
    `"yes"` or `directory` is a number.

  In each of these cases the text of the result gives the reason. An example is
  `unknown argument: colour`.
- In two cases rotter answers with the protocol error `-32602`:
  - The name of the tool is not `extract`.
  - `arguments` is a value other than an object or `null`.
- If the extraction gives a report, the result has no `isError`:
  - `structuredContent` is the report.
  - `content[0]` is the JSON text of the same report.
  - The notes that the CLI prints on stderr follow in order. Each note is one text content.
  - A report that is not complete (`complete: false`) also gives a result with no `isError`. In the
    test, a changed file has a syntax error.
- If rotter cannot run the extraction, it returns `isError: true` with a text that is not empty. An
  example is a `directory` that does not exist.
- When the test runs the rotter binary as `rotter mcp`:
  - It writes one response on each line of stdout.
  - When stdin closes, rotter answers each request that it read and that the client did not cancel.
    Then it stops with exit status 0. For a request that does not end, see `git-child-limit`.
  - If a write to stdout fails, also for a closed pipe, rotter prints `rotter: mcp: <error>` on
    stderr. Then it stops with exit status 2, also if stdin is still open.
  - `_meta["io.modelcontextprotocol/serverInfo"].version` in the result of `server/discover` is the
    version of the binary.
  - The `schema` of the `extract` report is `rotter.extract.poc/0`.
  - The text of the prompt starts with `You reach rotter through MCP`. It ends with the full text
    of `skills/rotter-comment-review/SKILL.md`.

## Why

- The tests of `mcp-roots` assert the text for a `directory` outside the roots.
- On the CLI, a report that is not complete gives exit status 1 (see
  `extract-cli-mode-and-exit-status`).
- A `directory` that does not exist stops at the check of the roots (see `mcp-roots`). The
  extraction does not start.
- The tool and the CLI use the same code, so the two ways to use rotter give the same report.
- The model can correct an error in the value of an argument. Rotter returns it as a tool result
  so that the model can see the reason. A call to a tool that does not exist is an error of the
  client, so it belongs to the protocol layer.
- An argument that is not valid must not reach the extraction. For example, a pathspec must not
  become a flag by mistake.
- Rotter puts the same report in `structuredContent` and in the text content, so a client that
  reads only the text also gets the report.
- The notes of the CLI are important to an agent too. An example is the note that the
  configuration file is disabled. So rotter puts them in the result.
