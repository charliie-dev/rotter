---
id: extract-file-side-status
tests:
  - unreadable_inputs_make_the_report_incomplete
  - a_file_that_is_not_utf8_is_incomplete
  - nul_bytes_make_the_file_incomplete
  - non_utf8_paths_are_reported_by_their_bytes_and_not_analysed
  - a_shebang_is_decided_from_the_first_4096_bytes
  - a_file_out_of_scope_is_read_only_up_to_the_deciding_bytes
behaviors: [extract-exit-codes, extract-non-utf8-path]
covers: [src/git.rs, src/lib.rs]
---

# Rotter marks a file that it cannot fully analyze with a status and makes the report incomplete, but only lists a file not in scope.

## Contract

- Each file has a `status` for the before side and for the after side. Each item in `files` has
  its own `complete`. `complete` of the report is `true` only if `complete` of each file is `true`.
  Some statuses make `complete` of the file and of the report `false`. Examples:
  - `partial`: the file has a syntax error.
  - `unsupported_dialect`: the shebang points to a shell that rotter does not support, such as zsh,
    or the shebang of a `.sh` file names another program.
  - `contains_nul`: the content contains NUL.
  - `not_utf8`: the content is not UTF-8.
  - `non_utf8_path`: the file is in scope, and its path is not UTF-8. Rotter decides the scope
    first: a path that is not UTF-8 and not in scope has the status `not_in_scope`. `path` shows
    the replacement character U+FFFD. `detail` lists the original bytes in escaped form, as
    `path bytes: a\x80.go`.
- Rotter analyzes a `#!/bin/sh` script with the Bash grammar. The status is `ok` and `dialect` is
  `sh-parsed-as-bash`. The comment `# Prints one.` above the function `p` is `leading` for the unit
  `p`.
- A file not in scope has the status `not_in_scope`, and `complete` of that file is `true`. Examples
  are a `.md` file, and a file without extension whose first line is not a shebang (also if the
  path is not UTF-8).
- For a file without extension, rotter decides the language from the first line, cut at 4096
  bytes. A side from the disk and a side from Git both use these bytes. If the first line is
  longer, both use only the part in them, so an equal first line gives both sides the same
  language decision.
- To decide the language of a working-tree file by its first line, rotter reads only the first 4096
  bytes. If the file is not in scope, this step reads no more.

## Why

- The reader of the report must see the difference between "the file has no relevant comments" and
  "rotter did not analyze the file".
- Tree-sitter stops at a NUL. If rotter does not mark the file, it silently skips the rest of the
  file.
- A non-UTF-8 path that rotter shows with replacement characters can look the same as another path.
  Only the original bytes can tell them apart.
- A big file that is not in scope is thus not read to the end just to decide the scope. The check
  for a change of only stat data can still read the full file before this step.
- A side from Git uses the same cut. A long first line thus cannot give the two sides different
  languages.
- Not in scope is not a failure. It must not make the exit status 1.
