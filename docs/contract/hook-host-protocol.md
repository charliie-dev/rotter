---
id: hook-host-protocol
tests:
  - grok_stop_blocks_once_per_new_report
  - new_hosts_answer_in_their_own_protocol
  - codex_copilot_and_droid_run_no_git_on_a_continuation_or_a_non_end_turn_stop
  - only_a_host_that_runs_the_hook_in_the_project_falls_back_to_its_directory
  - a_refused_cwd_runs_no_git
behaviors: [hook-block, hook-failure-notice]
covers:
  - src/integration.rs::respond
  - src/integration.rs::stop
  - src/integration.rs::turn_ended
  - src/integration.rs::cwd
  - src/integration.rs::evaluate
  - src/hosts.rs::CLAUDE
  - src/hosts.rs::GROK
  - src/hosts.rs::CODEX
  - src/hosts.rs::COPILOT
  - src/hosts.rs::DROID
  - src/integration.rs::request
---

# The Stop hook of each host reads the input fields of that host and answers in the format and note channel of that host.

## Contract

- When the hook of grok, codex, copilot, or droid asks for a review, stdout is one JSON object with
  the keys `decision` (`block`) and `reason`. The `reason` contains `--skill`.
  - For codex, a note adds the key `systemMessage` to this object. For grok, copilot, and droid,
    the object has no other key.
  - The input field `lastAssistantMessage` does not appear in stdout or in stderr.
- If the same session stops again with the same report, the hook writes no review request. If
  `stop_hook_active` is `true` (`stopHookActive` for grok), the hook also writes no review request.
- If the grok `reason` exists and is not `end_turn` (for example `shutdown` or `channel_closed`),
  the hook writes no review request and runs no git. The same applies if the copilot `stopReason`
  exists and is not `end_turn`.
- A continuation Stop of codex, copilot, or droid also runs no git.
- The cwd must be an absolute path without control characters. If it is not, the hook writes no
  review request and runs no git.
- If grok has no `cwd`, the hook uses `workspaceRoot`. If grok has neither, the hook writes no
  review request and runs no git.
- If claude has no `cwd`, the hook uses the directory of the hook process.
- A note is a message that does not ask for a review (for example, a configuration error). Codex
  writes the note as `systemMessage` in stdout. Grok, copilot, and droid write the note to stderr,
  not in the `decision` output.
- The grok hook writes its stderr note at every Stop. It does not record that it showed the note.

## Why

- Each host accepts only the input fields and output format that its own documentation gives. An
  extra key or a wrong channel can make the host ignore the answer or show it wrongly.
- A Stop caused by the end of a session or by an error does not mean that the agent finished its
  work. A review request or a git command at that time wastes effort and can delay the shutdown.
- The hook process resolves a relative path against its own directory. The grok hook process does
  not run in the project directory.
- Grok does not show stderr. If rotter records the note as shown, the user never sees the message.
- Claude also writes the note as `systemMessage` in stdout. The tests of
  `hook-notices-once-per-session` assert this.
