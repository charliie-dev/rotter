---
id: config-detection-order
tests:
  - detection_order_builtin_then_filenames_then_extensions
behaviors: [language-detection]
covers:
  - src/lib.rs::Languages::detect_path
  - src/lib.rs::Languages::detect_content
  - src/lib.rs::Languages::detect_external
  - src/lib.rs::env_command
  - src/lib.rs::basename
  - src/grammar.rs::Languages::by_name
  - src/grammar.rs::Grammar::install_hint
  - src/grammar.rs::BUILTINS
  - src/config.rs::parse_in
  - src/git.rs::Run::detect
  - src/lib.rs::glob_match
---

# When rotter finds the language of a file, it checks a built-in extension first, then the external `filenames`, then the external `extensions`.

## Contract

- This order applies if no `--lang` entry and no `[overrides]` entry names a language for the file.
- If the file has a built-in extension other than `.sh` (for example `.go`), rotter decides by the
  extension alone. In the test, a `filenames` glob of an external language also matches `a.go`,
  and `a.go` still gives `go`.
- For `.sh`, rotter reads the first line, as it does for a file without extension (see
  `extract-shell-dialect-detection`).
- Rotter reads the first line only for `.sh` and for a file without extension.
- If the extension is not built-in, rotter looks at the `filenames` globs of all external languages
  in configuration order.
  - Configuration order starts with the `[language.*]` tables in the order of the file.
  - If a `filenames` glob matches the file name, rotter uses that language.
  - If no `filenames` glob matches, rotter looks at the `extensions` of the external languages.
  - Example: `a.dockerfile` matches `*.dockerfile` of the later language. Rotter does not use the
    extension `dockerfile` of the earlier language.
- If a file has no extension (for example `Dockerfile`), the path is not enough, and rotter reads
  the first line to decide.
  - If the shebang points to a built-in shell (for example `#!/bin/bash`), rotter uses `bash`. It
    does this even if the file name matches a `filenames` entry of an external language.
  - If the file has no shebang, or if the shebang names no shell (for example `#!/usr/bin/env -u` or
    `#!/bin/busybox awk`), rotter uses the `filenames` of the external languages.
  - If nothing matches, the file is not in scope.
- If the user names an external language (with `--lang` or in `[overrides]`), the dialect is
  `<name>-by-override`. Rotter finds no language for a name that is not built-in and is not turned
  on.
- If the library of an external language is not installed, the load error message contains
  `rotter parser install <name>`.

## Why

- Built-in languages have priority, so an external language that the configuration file turns on
  does not change how rotter analyzes existing files. The exception is `.sh`. If the first line of a
  `.sh` file names an interpreter that is not a shell, the external `filenames` and `extensions`
  take part.
- A file name is more specific than an extension. Rules such as `Dockerfile.*` can therefore win
  over a general extension mapping.
- Two languages cannot declare the same extension (see config-invalid-is-error). For extensions, the
  order of the languages has no effect.
- `--lang` and `[overrides]` act before this detection. They can name an external language for a
  file that has a built-in extension. `Languages::by_name` finds the language for such a name.
- The order of the registry languages that the configuration file turns on is in
  `config-registry-pinned-grammars`.
