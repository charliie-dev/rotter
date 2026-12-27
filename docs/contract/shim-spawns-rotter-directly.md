---
id: shim-spawns-rotter-directly
tests:
  - shims_run_rotter_without_a_shell_with_only_path_and_lang
  - shim_templates_use_only_the_allowed_process_apis
  - a_shim_passes_lang_only_if_the_host_process_has_it
behaviors: [shim-spawn, integration-install]
covers:
  - src/shims/*
---

# The shim runs rotter without a shell, with fixed arguments, only PATH and LANG, and a stdin with only the fields that rotter uses.

## Contract

- In pi under Node and Bun, in letta under Node, and in opencode under Bun, one completed turn
  makes the shim run rotter exactly once. The argv is exactly
  `hook <host> --timeout <timeout of the shim>`.
- If the path of the binary has spaces, quotes, or non-ASCII characters, it is still one argv[0].
- At run time, the environment of rotter has only `PATH` and `LANG`. The shim does not pass
  `LD_PRELOAD`, `DYLD_INSERT_LIBRARIES`, `DEVELOPER_DIR`, `HOME`, `GIT_DIR`, or `ROTTER_STATE_DIR`
  from the host process. In the source, when a template reads `process.env`, it reads only
  `process.env.PATH` and `process.env.LANG`. `LANG` goes to rotter only if the host process has it.
- The stdin of rotter is exactly `{"session_id":…,"cwd":…}`. The one exception is opencode after a
  request that did not reach the session. The input then also has `"undelivered": true` (see
  `shim-opencode-asks-after-a-completed-turn`).
- The cwd is `ctx.cwd` for pi and letta. For opencode, it is the directory that OpenCode gives to
  the plugin.
- If rotter answers `{"continue":<string>}`, the shim gives that string to the host as the
  continuation prompt. For pi, the string is the `content` of one added entry. For letta, it is
  the `continue` value of the result. For opencode, it is the text of the prompt that
  `client.session.promptAsync` sends.
- These rules apply to the source text of each shipped template:
  - The text of each template contains `spawn(` one time only. The call has these arguments: `EXE`,
    the array `["hook", HOST, "--timeout", String(TIMEOUT)]`, and an options object with
    `shell: false`, `detached: true`, `env` and `stdio: ["pipe", "pipe", "ignore"]`.
  - A template does not contain these strings: `exec(`, `execSync`, `execFile`, `spawnSync`,
    `Bun.`, `shell: true`, `eval(`, `Function(`, `require(`, `...process.env`, `env: process.env`.
  - The placeholder for the path and the placeholder for the timeout each appear one time in a
    template. They are in `const EXE = __ROTTER_EXE__;` and `const TIMEOUT = __ROTTER_TIMEOUT__;`.
  - A template sets the host with `const HOST = "<hook name of the host>";`. It limits the length
    of the output that it reads with `const MAX_STDOUT = 65536;`.

## Why

- If a shell runs rotter, it interprets special characters in the path. It also adds one more
  layer of program that the configuration can affect. The shim starts rotter with fixed arguments.
  For this reason the environment or the input of the host cannot put other commands in the command
  line.
- The environment of the host process can come from the `.env` of a project. If the shim passes it
  to rotter, it can change which configuration rotter reads and which git it runs.
- If the shim sends only the fields that rotter uses, the conversation content of the host does
  not go to rotter.
- A template cannot use `eval(` or `require(`. A person can then see the behavior of the template
  directly in the source code.
- The output has a limit. Rotter, or a process that it leaves, then cannot use a large output to
  overload the host.
- A completed turn is one of these events:
  - pi: `agent_before_settle` with outcome `completed`
  - letta: `turn_end` with `stopReason` `end_turn`
  - opencode: `session.idle` of a top-level session
- The test checks that the shim sends no signal when rotter ends normally. The Contract
  `shim-settles-once-quietly` states that rule.
