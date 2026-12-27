---
id: integration-hook-session-id
tests:
  - session_ids_are_mapped_or_missing
behaviors: [hook-block, hook-loop-cap, hook-state-fail-closed]
covers:
  - src/integration.rs::session
  - src/hosts.rs::CLAUDE
  - src/hosts.rs::GROK
  - src/hosts.rs::CODEX
  - src/hosts.rs::COPILOT
  - src/hosts.rs::DROID
  - src/hosts.rs::PI
  - src/hosts.rs::LETTA
  - src/hosts.rs::OPENCODE
---

# The Stop hook changes the host session id to a unique file name, and treats an unsafe id as no session id.

## Contract

- Rotter reads the session id from a fixed list of keys for each host. Claude can read
  `session_id`, and Grok can read `sessionId`.
- Rotter keeps these characters as they are: `A-Z`, `a-z`, `0-9`, `.`, `_` and `-`. It writes each
  other byte as `%XX` with uppercase hexadecimal digits. This includes `%` itself and each byte of a
  non-ASCII character (`é` becomes `%C3%A9`).
- Different ids always give different file names. If an id contains only characters that rotter
  keeps, the file name is the id itself.
- Rotter treats these cases as no session id:
  - The id is an empty string, `.` or `..`.
  - The original id is longer than 255 bytes.
  - The changed id is longer than 255 bytes.
  - No key of the host has a string value.
- An id of exactly 255 bytes is still usable.

## Why

- The session id becomes a file name in the state directory. If it contains `/` or `..`, the hook
  can write outside the directory.
- The change must be one-to-one. If it is not, two sessions share the same count or the same record
  of duplicates.
- Without a session id, rotter cannot count, so it cannot obey the loop cap. For this reason it does
  not ask for a review at all.

## Not guarded

- Claude and Grok read `session_id` first and `sessionId` second. Copilot reads `sessionId` first
  and `session_id` second. The other hosts read only `session_id`. If the value of a key is not a
  string, rotter tries the next key.
- On a file system that ignores case, two ids that differ only in ASCII case use the same file.
