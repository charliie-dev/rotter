---
id: integration-shim-hook-response
tests:
  - shim_hosts_answer_in_the_shim_protocol_and_are_capped
behaviors: [hook-block, hook-loop-cap, hook-state-fail-closed]
covers:
  - src/integration.rs::respond
  - src/integration.rs::evaluate
  - src/integration.rs::request
  - src/integration.rs::session
  - src/integration.rs::MAX_REQUESTS
  - src/integration.rs::allow_request
  - src/integration.rs::verdict
  - src/integration.rs::forget
---

# The Stop hook of a shim host asks only with `{"continue":<message>}` and follows the same loop cap and silence conditions as the other hosts.

## Contract

- If the hook of Pi, Letta or OpenCode asks for a review, the JSON on stdout has one key only:
  `continue`. Its value is the review request, and it contains `rotter found <N> changed code unit`.
  If there is no note, stderr is empty.
- If each report is new, four Stops in a row give this result in order: request, request, silence,
  request.
- In these cases stdout and stderr have no content:
  - The input is not JSON.
  - There is no session id.
  - The session id is `..` or an empty string.
  - The session id is longer than 255 bytes.
- If the session id is exactly 255 bytes, the hook asks for a review.
- If there is no state directory, the hook does not ask for a review.
- After a request, the hook is silent for the same report. If the input then has
  `"undelivered": true`, the hook asks one more time for that report.

## Why

- A shim ignores stderr. It accepts any JSON object whose `continue` value is a string.
- Rotter is responsible for the loop cap and the shim does not count. For this reason rotter must
  also limit the shim hosts.
- If rotter cannot count, it does not ask. The agent is then not pulled back without end.
