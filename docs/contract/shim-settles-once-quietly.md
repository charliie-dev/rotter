---
id: shim-settles-once-quietly
tests:
  - shims_answer_although_something_rotter_left_holds_stdout
  - shims_resolve_quietly_whatever_rotter_does
behaviors: [shim-settle]
covers:
  - src/shims/pi-v2.ts
  - src/shims/letta-v2.js::MAX_STDOUT
  - src/shims/letta-v2.js::LINGER_MS
  - src/shims/letta-v2.js::ask
  - src/shims/letta-v2.js::review
  - src/shims/letta-v2.js::activate
  - src/shims/opencode-v4.js::MAX_STDOUT
  - src/shims/opencode-v4.js::LINGER_MS
  - src/shims/opencode-v4.js::ask
  - src/shims/opencode-v4.js::review
  - src/shims/opencode-v4.js::RotterReview
---

# The shim answers the host once, whatever rotter does, throws no exception, and kills the process group of rotter when rotter hangs.

## Contract

- The shim asks for a continuation only if the stdout of rotter parses as JSON and `continue` is a
  string.
- The shim does not ask for a continuation, and leaves no unhandled exception or rejection, in
  each of these cases:
  - Rotter prints nothing.
  - `continue` is not a string.
  - The output is not JSON.
  - Rotter ends before it reads stdin (EPIPE).
  - The binary does not exist (ENOENT).
- The shim does not run rotter, and does not ask for a continuation, in these cases:
  - pi: the `outcome` of the event is not `completed`.
  - letta: `stopReason` is not `end_turn`.
  - opencode: the session has a `parentID` (a child session).
  - All shims: the API of the host throws an exception before the shim starts rotter, or gives no
    working directory. In the test, the API throws for pi and opencode, and letta gets no context.
    For a later failure in opencode, see `shim-opencode-asks-after-a-completed-turn`.
- If rotter hangs, the shim sends one signal to the process group of rotter at its own
  timeout. This ends the grandchild processes in the group too. The shim then does not ask for a
  continuation.
- If stdout is larger than 64 KiB, the shim does not ask for a continuation and sends at most one
  signal. This applies if rotter still runs, and also if a grandchild process makes stdout larger
  after rotter ended. In the second case, the shim also kills the grandchild process that holds
  stdout.
- Take a case where rotter answered and ended, but a grandchild process that stays still holds
  stdout.
  - The shim waits a short time after rotter ended. It then sends one signal to the process group
    and uses the answer. It does not wait for the timeout.
  - The shim kills a grandchild process in the group.
  - A grandchild process that started its own session is not affected.
- The shim answers without a wait for its timeout when one of these occurs:
  - Rotter closes stdout.
  - stdout becomes larger than 64 KiB.
  - The spawn fails.
  - A short time goes by after rotter ends.
- If rotter answers exactly at the timeout, the shim answers once and sends at most one signal.
- If rotter exits and its stdout closes before the shim timeout, the shim sends no signal.

## Why

- pi and letta wait for the handler and have no timeout. If the shim does not answer, the host
  hangs without end.
- The host treats an exception of the handler as an error or swallows it. In opencode, a rejection
  becomes an error of OpenCode itself.
- If the shim kills only rotter, the grandchild processes stay and can live longer than the host.
- The id of a process can be used again after the process ends. The shim therefore sends a signal
  only until it sees the exit of rotter. After that, it sends one signal to the group that the
  grandchild processes keep alive.
- For an answer without a wait for the timeout, the tests use a shim timeout of 10 seconds. The
  answer must reach the host in less than 9 seconds.

## Not guarded

- The signal is SIGKILL. The tests count the signals and do not see which signal it is.
- The wait after rotter ends is 500 ms. The tests fail only if the wait is longer than about 1.2
  seconds.
