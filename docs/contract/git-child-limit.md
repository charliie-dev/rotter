---
id: git-child-limit
tests:
  - a_git_child_is_stopped_at_the_limit_of_the_run
  - a_cancellation_stops_a_git_child_that_runs
  - a_child_that_closes_its_output_is_stopped_too
  - the_wait_after_the_input_ends_with_the_server
  - a_stopped_git_is_not_taken_for_a_missing_revision
  - a_git_child_gets_all_its_input_and_gives_all_its_output
  - a_git_that_blocks_ends_the_hook_with_a_note
  - mcp_answers_the_next_request_after_it_cancels_a_blocked_git
  - mcp_starts_in_a_repository_whose_configuration_blocks_git
  - a_request_that_still_runs_long_after_the_input_ended_is_cancelled
behaviors: [extract-deadline, hook-run-budget, mcp-server, mcp-roots, mcp-stdin-close]
covers:
  - src/git.rs::GIT_GRACE
  - src/git.rs::GIT_MIN_RUN
  - src/git.rs::finish
  - src/git.rs::finish::read
  - src/git.rs::git_in
  - src/git.rs::Stop::reason
  - src/git.rs::Git::new
  - src/git.rs::Git::stop_at
  - src/git.rs::Git::stopped
  - src/git.rs::before_commit
  - src/git.rs::drop_stat_only
  - src/git.rs::Run::load
  - src/git.rs::extract_with
  - src/integration.rs::MIN_HOOK_TIMEOUT
  - src/integration.rs::run_budget
  - src/integration.rs::shortened
  - src/integration.rs::installed_timeout
  - src/integration.rs::evaluate
  - src/main.rs::MCP_START_LIMIT
  - src/main.rs::mcp_roots
  - src/main.rs::extract_parsed
  - src/main.rs::mcp_extract
  - src/mcp.rs::AFTER_INPUT
  - src/mcp.rs::serve
  - src/mcp.rs::serve_until
  - src/mcp.rs::cancel_after
  - src/mcp.rs::read_lines
---

# Rotter stops a git child process when the time limit of the run ends or the caller cancels the run.

## Contract

- A repository can make git wait without end. An example is a FIFO with the name `.gitignore`: git
  waits for a program that writes to it.
- In a hook, a git child process can run until 5 seconds after the extraction time limit (see
  `hook-run-budget`). Rotter then stops it. But each git child process can run for 1 second, also
  after that time.
  - If that git call reads the content or the id of one file, this file gets the status
    `read_error`, and the report is incomplete.
  - If that git call only finds out if the content of a file changed, rotter treats the file as
    changed and continues.
  - If it is another git call, the extraction ends with an error. Examples are the list of the
    changed files and the line comparison of one file. The hook asks for no review, and its note
    contains `extract failed` and `timed out`.
- Before rotter can load the configuration, git must give the top level of the repository. The time
  limit of that git call comes from the installed timeout, or from `--timeout` of a shim, but from
  60 seconds at most.
- The limit applies until the process ends, also if git closes its output before that.
- `git version` has no limit. It does not read the repository.
- If the client cancels an MCP extract, rotter stops the git child process of that extract, but not
  before that process is 1 second old. The server then answers the next request.
- 10 minutes after stdin closes, the MCP server cancels each request that has no answer yet. These
  are the request that runs and the requests in the queue. If two of them have the same id, which
  JSON-RPC does not permit, rotter cancels only the last one. If the server ends before that, it
  does not wait.
- When `rotter mcp` starts without `--root`, git has 5 seconds to find the repository. If git is
  slower, the root is the working directory.
- Rotter stops the process that it started, and not a process that this one started. The git that
  rotter starts for these calls is one process.
- `rotter extract` on the command line has no time limit for git.
- A git child process gets its full input, and rotter reads its full output. This is true also if
  they are larger than the buffer of a pipe.

## Why

- The host kills a hook at its timeout. The git child process of a killed rotter continues to run,
  so rotter must stop it before that.
- The extraction time limit is soft: rotter completes the file that is in work. This can take more
  git calls, so git gets 5 seconds more. The hook keeps back 15 seconds from the timeout of the
  host, so these 5 seconds are available. If the timeout of the host is 5 seconds or less, the
  host can stop rotter first.
- A usual git call takes much less than 1 second. A run that is over can thus still give a report
  that names the files it skipped.
- The MCP server runs one request at a time. One git that waits without end blocks each later
  request.
- A client that stops can close stdin and send no cancellation. A git that waits without end must
  not keep the server in operation.
- Git stays in the process group of rotter. In its own group, it does not get the Ctrl-C of the
  terminal, so it continues after the user stops `rotter extract`.
- A person at the command line can stop rotter. A limit there stops a slow but correct `git diff` in
  a very large repository.
