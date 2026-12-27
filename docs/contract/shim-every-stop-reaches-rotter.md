---
id: shim-every-stop-reaches-rotter
tests:
  - shims_leave_the_cap_to_rotter_and_run_one_at_a_time
  - shims_run_one_stop_at_a_time_per_session_only
  - opencode_re_prompts_are_capped_across_the_turns_they_start
behaviors: [hook-loop-cap]
covers:
  - src/shims/pi-v2.ts
  - src/shims/letta-v2.js::inFlight
  - src/shims/letta-v2.js::review
  - src/shims/letta-v2.js::activate
  - src/shims/opencode-v4.js::inFlight
  - src/shims/opencode-v4.js::review
  - src/shims/opencode-v4.js::RotterReview
---

# The shim gives each stop of a completed turn to rotter, keeps no count, and runs rotter once at a time for each session.

## Contract

- The shim does not count. Take a case where rotter answers "ask, ask, do not ask" because of the
  limit. The shim still gives the next stop to rotter. The answer of rotter alone decides the
  order of the continuation prompts.
- A session can stop again while rotter runs for that session. Then rotter does not run for this
  stop, and the shim does not ask for a continuation.
- If different sessions stop at the same time, rotter runs once for each session.
- For opencode, the shim sends the injected continuation prompt after it releases the mark "one run
  at a time" for that session. When the turn that the prompt starts ends, `session.idle` therefore
  still goes to rotter.
  - In the test, rotter asks at the first two idle events. Because of the limit, rotter does not
    ask at the third idle.
  - The result is 3 idle events, 3 runs of rotter, and 2 continuation prompts.
- For opencode, if the shim fails to send the continuation prompt (the promise rejects), no error
  reaches OpenCode. For the next stop, see `shim-opencode-asks-after-a-completed-turn`.

## Why

- The count of the limit is on the disk of rotter, and it fails closed. If the shim counts again,
  it stays silent one time more than rotter does.
- If rotter runs two times at once for one session, it asks for two continuations for the same
  report.
- Suppose the whole shim ran only once at a time. A stop of another session in that time then gets
  no review.
- opencode does not wait for the handler of a plugin. An unhandled rejection becomes an error of
  OpenCode itself.
