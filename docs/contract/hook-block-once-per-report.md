---
id: hook-block-once-per-report
tests:
  - stop_hook_blocks_once_per_new_report
  - native_and_compat_registrations_ask_once
  - a_block_that_cannot_be_written_is_not_recorded
  - a_note_that_cannot_be_written_does_not_lose_the_block
  - stop_hook_is_silent_when_no_unit_has_a_comment
  - a_unit_with_a_comment_on_both_sides_counts_once
  - hook_commands_quote_the_repository_path
  - the_fingerprint_depends_on_the_repository_and_not_on_the_cwd
  - double_registration_asks_once_per_unchanged_report
  - a_fingerprint_is_the_same_in_each_version
behaviors: [hook-block, hook-state-fail-closed]
covers:
  - src/integration.rs::evaluate
  - src/integration.rs::verdict
  - src/integration.rs::commented_units
  - src/integration.rs::request
  - src/integration.rs::respond
  - src/integration.rs::stop
  - src/integration.rs::slot
  - src/integration.rs::fingerprint
  - src/integration.rs::seen
  - src/integration.rs::record
  - src/integration.rs::forget
  - src/integration.rs::shell_quote
  - src/grammar.rs::fnv1a
---

# The Stop hook asks for a review when a unit in the report has a comment, once for each new report in a session.

## Contract

- Take a working tree of the repository at the cwd (untracked files included) that has changes
  from `HEAD`. If at least one unit in the report has a comment, the Stop hook
  writes `{"decision":"block","reason":…}` to stdout. The report is the JSON of
  `rotter extract --worktree --include-untracked` for the cwd.
- A report in which no unit has a comment does not block and does not change the record. In the
  test, stdout is empty.
- The request tells how many units have a comment. In one file, a unit with the same kind and name
  before and after the change counts one time.
- If there are no changes, the hook writes no review request. If the cwd is not in a git
  repository, the hook also writes no review request. In both cases the tests show an empty stdout.
- The `reason` contains two commands: `'<rotter path>' extract --worktree --include-untracked -C
  '<cwd>'` and `'<rotter path>' --skill`. `<cwd>` is the cwd from the input. Both paths are in
  single quotes. A repository path that contains `;` is therefore one argument. If the
  configuration file is not valid, see `hook-notices-once-per-session`.
- For each session, each host records one fingerprint of its last block, in
  `<state>/<hook>/<session>`. If the new report has the same fingerprint as the record of any host,
  the hook does not ask again. If the report changes (for example, one more untracked file), the
  hook asks again.
- The fingerprint is a hash of the extraction report. The cwd is not in it. The same repository with
  another cwd does not ask again. The same changes in a repository at another path ask again.
- The hash is FNV-1a with 64 bits, written as 16 hexadecimal digits. Each release of rotter gives
  the same fingerprint for the same text, so an update of rotter does not make old records useless.
- Grok can also run the Claude hook from `~/.claude/settings.json` (its Claude-compatible entry).
  For the same report, the native Grok hook and this entry ask one time only. If they get different
  reports, each asks one time. If the reports do not change after that, they do not ask again.
- The timeout of the compatible hook can be too short. Its report then has no units and is
  incomplete. The compatible hook writes a note that contains `could not be analysed`. It does not
  change a recorded fingerprint. The native hook does not ask again for the report that it recorded.
- If there is one host only and the report goes from A to B and back to A, the hook asks for A
  again. If the other host blocked A last, the hook does not ask when the report is A again.
- The hook records the fingerprint only after it writes the request to stdout. If the write fails
  (for example, with EPIPE), the hook does not record it, and the next Stop asks again.
- If the hook has a note for stderr and that write fails, the hook still writes the request.
- If the input of a shim host has `"undelivered": true`, the hook deletes the fingerprint that this
  host recorded for the session. It then asks again for the same report.
- Without a state directory the hook asks for no review (refer to `hook-loop-cap`).

## Why

- A repeated request for the same report makes the agent continue again and again on content that
  it already reviewed.
- Grok runs its own hook and the Claude hook at the same time. A comparison across hosts makes the
  same report ask one time only.
- If rotter records a request that the host did not receive, nobody reviews that report.
- A record of only the last block is simple. The cost is one extra request when the report changes
  back and forth.
- The agent runs the commands in a shell. A path without quotes lets the shell read special
  characters in the path as part of the command.
- The review skill does not report a missing comment. A review of a report without any comment only
  costs the agent one turn.
- If the input field `stop_hook_active` or `stopHookActive` is `true`, the host started a
  continuation, and the hook writes no review request. The tests of `hook-host-protocol` assert
  this.

## Not guarded

- In one file, two different units with the same kind and name can count one time, for example `new`
  in two `impl` blocks. This occurs if one is only on the before side and the other is only on the
  after side. It changes only the number in the request.
- The code also puts the top level of the repository in the hash. The report has the `repository`
  field with the same path, so no test can fail on this.
