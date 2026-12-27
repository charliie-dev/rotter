---
id: host-unsupported-refused
tests:
  - unsupported_hosts_are_named_and_refused
behaviors: [integration-unsupported]
covers:
  - src/hosts.rs::UNSUPPORTED
  - src/integration.rs::target
  - src/integration.rs::status
---

# `integration install` stops with exit status 2 for a host that rotter does not support, and `status` gives the reason.

## Contract

- If the user runs `integration install` for omp, kilo, hermes, mastracode, devin, cursor, or
  antigravity-cli, the exit status is 2. The message contains `<host> is not supported: `. Rotter
  writes no file.
- In `integration status`, these hosts have `support` set to `unsupported`, `state` set to null,
  and a `detail` that is a non-empty reason. For omp, kilo, and hermes, `detail` is exactly
  `not supported yet (TODO)`.

## Why

- If rotter cannot find the hook interface that a host documents, or that interface does not
  apply, an installed hook can fail to run. It can also run in a way that rotter cannot control.
- When the user sees the reason, the user knows that the lack of support is on purpose and that the
  install did not fail.
