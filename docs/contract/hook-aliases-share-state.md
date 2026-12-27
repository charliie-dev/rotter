---
id: hook-aliases-share-state
tests:
  - hook_aliases_share_one_counter_and_one_dedupe_slot
behaviors: [hook-aliases, hook-loop-cap, hook-block]
covers:
  - src/hosts.rs::by_hook
  - src/hosts.rs::CLAUDE
  - src/hosts.rs::GROK
  - src/integration.rs::counter_dir
  - src/integration.rs::slot
  - src/integration.rs::evaluate
---

# The two hook names of a host share one counter and one deduplication file.

## Contract

- An alias and the canonical name of a host (`claude` and `claude-stop`, `grok` and `grok-stop`)
  share one counter and one deduplication file. Rotter names both with the canonical hook name.
  - In the test, no Stop writes a note. The state directory then contains only two directories:
    `<hook>` and `<hook>-count`.
  - A note can add the directories `<hook>-errors` and `<hook>-notes` (refer to
    `hook-notices-once-per-session`). They are not count directories.

## Why

- If the two names of one host each have a count, a user can go around the limit when the two
  names alternate.
- If the two names each have a deduplication file, the hook can ask two times for the same report.
