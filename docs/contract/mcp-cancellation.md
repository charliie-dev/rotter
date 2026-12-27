---
id: mcp-cancellation
tests:
  - a_cancellation_of_the_running_request_sets_its_flag_at_once
  - a_cancelled_request_gets_no_response
  - a_cancellation_drops_only_the_request_with_that_exact_id
  - only_a_cancellation_notification_cancels
  - a_cancellation_of_an_unknown_request_is_ignored
  - a_cancellation_of_an_answered_request_has_no_effect
  - skipping_a_cancelled_request_keeps_the_entry_of_a_new_one_with_its_id
  - an_id_reused_after_a_cancellation_names_only_the_new_request
  - a_request_cancelled_while_queued_never_runs
  - mcp_cancellation_stops_a_running_extract
behaviors: [mcp-server]
covers:
  - src/mcp.rs::serve_until
  - src/mcp.rs::read_lines
  - src/mcp.rs::id_key
  - src/mcp.rs::is_request_id
  - src/mcp.rs::request_key
  - src/mcp.rs::cancellation
  - src/mcp.rs::handle
  - src/main.rs::mcp_extract
  - src/git.rs::Options::cancelled
  - src/git.rs::Run::deadline_passed
  - src/git.rs::Run::load
  - src/git.rs::extract_with
  - src/mcp.rs::dispatch
  - src/mcp.rs::check_meta
  - src/mcp.rs::INVALID_PARAMS
  - src/mcp.rs::RpcError::params
---

# The MCP server sends no response to a cancelled request, does not run a queued one, and stops an extract that runs.

## Contract

- Each request in this Contract has a valid `_meta` (see `mcp-request-validation`), except the
  message that has an `id` and the method `notifications/cancelled`.
- A cancellation is a `notifications/cancelled` message with no `id`. Its `params.requestId` names a
  request that rotter already read and did not answer. In this case rotter sends no response to
  that request.
- If the request is in the queue when the client cancels it, rotter does not run it.
- If the request runs when the client cancels it:
  - Rotter sets the cancellation flag of the request while the request runs. It does not wait for
    the request to finish.
  - An extract skips the files that did not start. In a repository of 300 files, a cancelled `full`
    extract starts fewer than 300 files.
- Rotter answers each request that it reads after the cancellation.
- The id must match exactly. The string `"1"` does not cancel the request with the integer id `1`.
- Other notifications do not cancel a request. An example is `notifications/progress` with a
  `requestId`. A message that has an `id` and the method `notifications/cancelled` is a request.
  Rotter answers it and cancels no request. This message has no `_meta`, so the answer is the
  error `-32602` for a missing `_meta`, and not the error for an unknown method.
- If a cancellation names a request that rotter did not read, or that it already answered, rotter
  ignores it. A later request with the same id gets an answer.
- If a new request uses an id that a client cancelled before, the new request has its own
  cancellation state:
  - When rotter skips the earlier cancelled request in the queue, it does not clear the state of
    the new request.
  - A later cancellation of the id cancels the new request. The cancellation reaches the new
    request also when that request already runs.

## Why

- Rotter reads the input lines in a separate thread, also while it runs a request. It runs the
  requests one at a time, in the order that it reads them. A request that rotter read and did not
  start is in the queue. Rotter keeps one cancellation flag for each request that it read and did
  not answer. A cancellation sets the flag of the request that it names.
- After a cancellation, an extract that runs reads no other file side (see
  `extract-deadline-and-cancel`). It completes the parse of the sides that it already read, because
  the parse limit does not use the cancel flag.
- In `full` mode, rotter runs `git hash-object` one time for each file that it starts. The test
  counts these runs.
- MCP says that a cancelled request gets no response. The client does not wait for the result, so a
  response looks like an unexpected message.
- When rotter does not run a queued request and stops an extract early, it saves the time of an
  extraction in a large repository.
- In JSON-RPC, 1 and `"1"` are different ids.
- A client can use an id again after a cancellation, so the cancellation of the old request must
  not change the new request.
