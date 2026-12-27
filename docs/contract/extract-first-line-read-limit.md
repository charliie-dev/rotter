---
id: extract-first-line-read-limit
tests:
  - a_shebang_is_decided_from_the_first_4096_bytes
  - a_file_out_of_scope_is_read_only_up_to_the_deciding_bytes
behaviors: [extract-shell-dialects, language-detection]
covers:
  - src/git.rs::DECIDING_BYTES
  - src/git.rs::first_line
  - src/git.rs::Run::read_deciding
  - src/git.rs::Run::read_disk
  - src/git.rs::Run::load
---

# To decide the language of a file by its first line, rotter uses only the first 4096 bytes.

## Contract

- For a file without extension, rotter decides the language from the first line, cut at 4096
  bytes. A side from the disk and a side from Git both use these bytes. If the first line is
  longer, both use only the part in them, so an equal first line gives both sides the same
  language decision.
- To decide the language of a working-tree file by its first line, rotter reads only the first 4096
  bytes. If the file is not in scope, this step reads no more.

## Why

- A big file that is not in scope is thus not read to the end just to decide the scope. The check
  for a change of only stat data can still read the full file before this step.
- A side from Git uses the same cut. A long first line thus cannot give the two sides different
  languages.
