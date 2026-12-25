---
id: extract-uses-installed-library
tests:
  - offline_lua2_install_then_extract
behaviors: [parser-not-installed, parser-install, parser-list]
covers: [src/grammar.rs, src/install.rs, src/git.rs]
---

# An extraction reports `parser_not_installed` for an external language until `parser install` builds its library, and then parses with that library.

## Contract

- If an external language is not installed, the extraction report gives `parser_not_installed` for
  the file. `detail` tells the agent to ask the user to run `rotter parser install <name>`. The
  extraction does not create the cache directory.
- The compiled library is in `parsers/<name>-<key>.<dylib|so>` (`install-library-keyed-by-inputs`
  defines the key) with permissions `0700`. After the installation, rotter removes the staging
  directory in `build/`.
- The output of `parser install` is a `rotter.parser_install/1` document. Each grammar has `name`,
  `result: "installed"`, `path` and `detail: null`. `notes` has one note that the grammar runs in
  the rotter process (`in-process`).
- After the installation, the extraction of the same file has status `ok`, and it gets the units and
  the comments. A file that `--lang` selects also works.
- After the installation, `parser list` shows the grammar as turned on and installed. It shows the
  path of the library and the source. It shows a registry language that is not turned on as not
  turned on and not installed.
- If the local source is removed, `detail` says that the source `cannot be used to find` the
  installed library. It does not ask the user to install again. When the source is back, the status
  is `ok` again.

## Why

- Only `parser install` compiles code. The extraction and the hook only load installed libraries, so
  the extraction cannot create the cache.
- The note says that an installed grammar is C code that runs in the rotter process. The user then
  knows what the installation trusts.
- If the local source is removed, a new installation fails too. For this reason the note asks the
  user to repair the source.
