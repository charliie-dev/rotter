---
id: shim-opencode-asks-after-a-completed-turn
tests:
  - opencode_reads_only_the_newest_messages
  - opencode_asks_only_after_a_turn_that_completed
  - opencode_tells_rotter_about_a_request_that_was_not_delivered
  - opencode_ignores_the_late_failure_of_an_older_request
  - opencode_keeps_a_failure_that_an_older_stop_overlaps
  - opencode_keeps_its_rules_in_each_order_of_events
behaviors: [shim-opencode-turn]
covers:
  - src/shims/opencode-v4.js::RECENT
  - src/shims/opencode-v4.js::undelivered
  - src/shims/opencode-v4.js::latest
  - src/shims/opencode-v4.js::review
  - src/shims/opencode-v4.js::RotterReview
---

# The opencode shim asks rotter only when the last message is an assistant message that ended a completed turn.

## Contract

- On `session.idle` of a session that has no `parentID`, the shim reads a limited number of the
  newest messages.
  - If these messages hold a user message, the shim does not read all messages.
  - If they hold no user message and the session can have more messages, the shim reads all
    messages.
  - Before the shim sends a continuation prompt, it reads only the newest message again.
- The shim runs rotter only if all of these are true:
  - The last message is an assistant message.
  - It has an `id` and no `error`.
  - It has `time.completed`.
  - `finish` exists and is not `tool-calls` or `unknown`.
  - The last message has no tool part, with two exceptions:
    - a tool part that the provider ran (`metadata.providerExecuted` is `true`)
    - a tool part that OpenCode stopped at a retry (`state.status` is `error`, and
      `state.metadata.interrupted` is `true`)
  - `parentID` is the id of the last user message.
  - That user message has a string `agent`, a string `model.providerID`, and a string
    `model.modelID`.
  - `model.variant` of that user message does not exist or is a string.
- The shim does not run rotter in any of these cases:
  - The turn was canceled, failed, or is not complete.
  - A subtask was canceled (`finish` is `tool-calls`).
  - `finish` is `unknown` or is missing.
  - The message has a tool part that is not one of the two exceptions above. This is also true
    when its `state.status` is `completed`.
  - `parentID` does not match.
  - The last message is a user message.
  - There are no messages.
  - A read of the messages throws an exception.
- If the only tool parts are the two exceptions above, the shim still asks rotter. If the user
  message has no `model.variant`, the shim still asks rotter.
- The continuation prompt has one text part, which contains the text from rotter. It has the
  `agent`, `model.providerID`, and `model.modelID` of the last user message. If that user message
  has `model.variant`, the prompt has the same value in `variant`.
- Take these cases while rotter runs: the user starts another turn and cancels it, or the second
  read fails. The shim asks rotter, but it does not send a continuation prompt.
- A request of rotter is not delivered if the shim does not send the prompt, or if `promptAsync`
  rejects or returns an `error`. At the next stop of that session, the input for rotter has
  `"undelivered": true`. After a delivery, the input does not have this field. If a newer request
  went out before the failure of an older one is known, that failure does not count.
- While the shim does the last read or sends the prompt for the newest request, the input for rotter
  does not have `undelivered`. This is also true if the request before it was not delivered.
- If a newer request goes out while the shim does the last read for an older one, the shim does not
  send the older one.
- The three rules above are true for each order of the events of three stops in one session. The
  events are the start of a stop, the answer of rotter, and the answer or the failure of each read
  and each prompt. In each order, rotter also runs once at a time. One time in each order, a request
  of rotter can also come at the same moment as the end of a different read or prompt.

## Why

- OpenCode also sends `session.idle` after a canceled or failed turn. If the shim treats these as
  complete, it asks for a review of a turn that did not finish.
- If the shim reads only the newest messages, it does not read the whole history at each stop in a
  long conversation. The first read has the `limit` 50, and the last read has the `limit` 1. A
  normal turn reads `50, 1`, and a turn of 60 steps reads `50, all, 1`.
- If the shim injects a prompt after the user stopped or started another turn, it wakes up a
  session that the user does not want. Before the shim sends the prompt, it reads the newest
  message again. If its `id` is not the `id` of the message that rotter reviewed, the shim sends no
  prompt.
- Rotter records a request when it answers. If the shim drops that request and says nothing, nobody
  reviews the report. If the shim says too early that a request is lost, rotter can ask two times
  for the same report. The shim keeps this information in memory only. If OpenCode stops, the
  information is lost.
- A prompt without `agent` runs with the default agent. That agent can have more tool permissions
  than the original turn.
