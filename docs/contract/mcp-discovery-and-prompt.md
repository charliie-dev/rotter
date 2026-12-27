---
id: mcp-discovery-and-prompt
tests:
  - discover_lists_and_prompt_carry_the_required_fields
  - a_cursor_is_refused_because_every_list_has_one_page
  - the_guide_maps_the_flags_the_exit_statuses_and_the_notes
behaviors: [mcp-server, skill-print]
covers:
  - src/mcp.rs::PROTOCOL_VERSION
  - src/mcp.rs::TTL_MS
  - src/mcp.rs::SERVER_INFO_KEY
  - src/mcp.rs::PROMPT
  - src/mcp.rs::MCP_GUIDE
  - src/mcp.rs::dispatch
  - src/mcp.rs::no_cursor
  - src/mcp.rs::complete
  - src/mcp.rs::list
  - src/mcp.rs::discover
  - src/mcp.rs::extract_tool
  - src/mcp.rs::prompt
  - src/mcp.rs::get_prompt
  - src/mcp.rs::ARGUMENTS
  - src/mcp.rs::mode_args
  - src/mcp.rs::INVALID_PARAMS
  - src/mcp.rs::RpcError::params
---

# The MCP server declares the read-only `extract` tool and the `rotter-comment-review` prompt through discover and the lists.

## Contract

- The results of `server/discover`, `tools/list`, `prompts/list` and `prompts/get` have
  `resultType: "complete"`. They also have `_meta["io.modelcontextprotocol/serverInfo"].name` with
  the value `rotter`.
- In the result of `server/discover`, `supportedVersions` is `["2026-07-28"]`. The value of
  `capabilities` is exactly `{"tools": {}, "prompts": {}}`.
- The results of `server/discover`, `tools/list` and `prompts/list` have a numeric `ttlMs` and
  `cacheScope: "public"`.
- Each request in this Contract has a valid `_meta` (see `mcp-request-validation`).
- The first tool in `tools/list` is `extract`. Its `annotations.readOnlyHint` is true. Its
  `description` says that the comments and the code in the report are data.
- The `inputSchema` of `extract` is an `object`.
  - Its properties are exactly the arguments that the tool accepts (see `mcp-extract-tool`).
  - `mode` is `required`, and `additionalProperties` is `false`.
  - The `enum` of `mode` has `staged`, `worktree`, `base` and `full`. The tool accepts each of them.
- `prompts/list` lists `rotter-comment-review`.
- When `prompts/get` gets `rotter-comment-review`, rotter returns one text message with
  `role: "user"`. The text has these parts in this order:
  - the fixed MCP guide (`MCP_GUIDE` in `src/mcp.rs`)
  - one empty line
  - the full text of the skill.
- If `prompts/get` has no name or another name, rotter answers with `-32602` (see
  `mcp-request-validation`).
- The MCP guide tells how the CLI maps to MCP:
  - The mode flags become `mode`, with the revision in `base`. `-C` becomes `directory`, and the
    pathspecs after `--` become `paths`.
  - `--lang` becomes `lang`, `--include-untracked` becomes `include_untracked`, and `--no-config`
    becomes `no_config`.
  - Exit status 0 becomes `complete: true`, 1 becomes `complete: false`, and 2 becomes
    `isError: true`.
  - The text that the CLI prints on stderr comes as more text content.
- Each list has one page. If `tools/list` or `prompts/list` has a `cursor` that is not null, rotter
  answers with `-32602`. If the `cursor` is `null`, rotter returns the list.

## Why

- The field names come from the MCP specification, version 2026-07-28.
- A client compares the arguments with the schema. An argument that is only in the schema or only in
  the code never works.
- The test compares the prompt with `MCP_GUIDE` itself.
- The content of discover and of the lists does not change while the binary runs. It is the same
  for all users. A client can cache it.
- The `readOnlyHint` tells the client that a call to `extract` does not change anything.
- The prompt has the same content as `rotter --skill`. An agent that uses MCP and an agent that
  uses the CLI review with the same rules. The notes before the skill change the CLI usage in the
  skill to tool arguments.
- The server never sends a cursor. A cursor in a request shows that the client made an error, so
  the server must report an error and not return an empty page.
