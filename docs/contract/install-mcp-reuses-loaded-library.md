---
id: install-mcp-reuses-loaded-library
tests:
  - mcp_keeps_using_the_library_it_loaded
behaviors: [parser-loaded-once]
covers:
  - src/grammar.rs::LOADED
  - src/grammar.rs::Grammar::load
  - src/grammar.rs::Grammar::open
---

# `rotter mcp` reuses the external grammar library that it loaded in the same process.

## Contract

- After `rotter mcp` parsed a file with an external grammar, a new file can replace the library on
  disk with a rename. This does not change later parses in the same process. The next `extract`
  still has the status `ok`. When its input closes, the server exits with a success status.
- A new process uses the file that is on disk at that time. In the test, that file is not a valid
  library, so the status of the file is not `ok`.

## Why

- Rotter cannot unload a library that it loaded. A second load of the same path wastes resources.
- `parser install` puts a new library in place with a rename. A server that runs for a long time
  must not fail in the middle of a request because of this.
- In one process, rotter loads a library path with a symbol one time only. The test cannot tell the
  cache of rotter from the cache of the dynamic loader.
