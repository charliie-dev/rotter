---
id: mcp-request-validation
tests:
  - versions_meta_and_legacy_initialize_are_refused
  - requests_without_jsonrpc_get_errors_and_responses_without_an_id_get_nothing
  - malformed_messages_get_errors_without_an_id_and_notifications_get_nothing
  - string_and_negative_ids_are_answered_with_the_same_id
  - a_wrong_prompt_tool_or_params_is_an_invalid_params_error
behaviors: [mcp-server]
covers:
  - src/mcp.rs::PROTOCOL_VERSION
  - src/mcp.rs::PARSE_ERROR
  - src/mcp.rs::INVALID_REQUEST
  - src/mcp.rs::METHOD_NOT_FOUND
  - src/mcp.rs::INVALID_PARAMS
  - src/mcp.rs::UNSUPPORTED_PROTOCOL_VERSION
  - src/mcp.rs::VERSION_KEY
  - src/mcp.rs::CAPABILITIES_KEY
  - src/mcp.rs::RpcError::params
  - src/mcp.rs::read_lines
  - src/mcp.rs::is_request_id
  - src/mcp.rs::handle
  - src/mcp.rs::error_response
  - src/mcp.rs::dispatch
  - src/mcp.rs::check_meta
  - src/mcp.rs::get_prompt
  - src/mcp.rs::call_tool
  - src/mcp.rs::PROMPT
---

# The MCP server answers an invalid message with the JSON-RPC error that names its cause and sends no response to a notification or a response.

## Contract

- Each line is one message. Rotter removes the ASCII white space at the start and the end of the
  line. It skips an empty line. CR is ASCII white space, so rotter removes the CR of a CRLF line.
- If a line is not JSON, or is not UTF-8, rotter answers with `-32700` and no `id`. Then rotter
  reads the next line.
- For these messages rotter answers with `-32600` and no `id`:
  - a message that is not an object, for example `[1]`
  - the empty object `{}`
  - a request with an `id` that is null
  - a message with no `id` whose `method` is not a string.
- If a message has a string or integer `id` but no `"jsonrpc": "2.0"`, rotter answers with
  `-32600` and the same `id`. An example is a message that has only an `id`.
- Rotter sends no response to these messages:
  - a response, that is, a message with no `method` and with `result` or `error`
  - a notification with no `id`, for example `notifications/whatever`.
- A string id and a negative integer id are valid. The response has the same id.
- Rotter first compares the method with `initialize`. For `initialize`, it answers with `-32601`,
  also when `_meta` is missing. The error message names the supported protocol version. The
  `data.supported` is `["2026-07-28"]`.
- For each other method, rotter checks `_meta` before it compares the method.
- If the version in `params._meta["io.modelcontextprotocol/protocolVersion"]` is a string other
  than `2026-07-28`, rotter answers with `-32022`. The `message` is
  `Unsupported protocol version`. The `data` is
  `{"supported": ["2026-07-28"], "requested": <the requested version>}`. An unknown method such as
  `resources/list` also gets `-32022`.
- If `_meta` is missing, or if `_meta` has no `io.modelcontextprotocol/clientCapabilities` object,
  rotter answers with `-32602`.
- If `_meta` has no version string, rotter also answers with `-32602`. The `message` names the key
  `io.modelcontextprotocol/protocolVersion`. A version that is a number has no version string.
- Rotter also answers with `-32602` in these cases:
  - `params` is not an object.
  - `prompts/get` has no name or a name that is not `rotter-comment-review`.
  - `tools/call` has no name or a name that is not `extract`.
- For `ping` with a valid `_meta`, rotter answers with `-32601`. Protocol 2026-07-28 has no
  `ping`.

## Why

- From the error code, a client must see three cases. The format of the message is wrong, the
  version is wrong, or the method does not exist.
- The MCP schema says that an error response must not have an id when rotter cannot read the id.
  When rotter can read the id, it gives the id back so that the client can find the request.
- The server sends no requests, so it gets no response to a request. A response to a response or
  to a notification breaks JSON-RPC.
- A client that knows only the old `initialize` cannot change to the new protocol by itself. The
  error message is the only information that the client can show to the user.
- One bad line of input must not stop the whole server.
