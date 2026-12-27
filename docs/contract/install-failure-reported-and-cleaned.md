---
id: install-failure-reported-and-cleaned
tests:
  - partial_install_prints_what_was_installed_and_fails
  - failed_build_leaves_nothing
behaviors: [parser-install, output-errors]
covers:
  - src/install.rs::TRUST
  - src/install.rs::install
  - src/install.rs::install_one
  - src/install.rs::ParserInstall::json
  - src/install.rs::Build::run
  - src/install.rs::Staging::drop
  - src/main.rs::document
  - src/main.rs::finish
  - src/render.rs::parser_install
  - src/render.rs::table
  - src/render.rs::or_dash
  - src/render.rs::clean
  - src/main.rs::main
  - src/render.rs::hidden
  - src/render.rs::push
---

# `parser install` exits with status 2 if a grammar fails, still prints the installed and failed grammars, and leaves no file of the failed build.

## Contract

- If the installation of a grammar fails, the exit status is 2. Stdout still has the complete
  `rotter.parser_install/1` document with a final newline.
- In the document, an installed grammar has `result: "installed"`, a `path` and a `detail` of
  `null`. A failed grammar has `result: "failed"`, a `path` of `null` and the cause of the error in
  `detail`.
- Rotter stops at the first grammar that fails. Each later grammar has `result: "skipped"`, and its
  `path` and `detail` are `null`.
- If at least one grammar is installed, `notes` still has the note about in-process execution.
- Stderr has one line only: `rotter: <name>: <error>`. Rotter writes a control character in the
  error as `\u{…}` and does not print it as is.
- `--pretty` prints an aligned table, for example `lua2  installed  /…` and `lua3  failed     -`. It
  also does not print a control character as is.
- If the `cc` compile fails, stderr has the failed `cc ` command. `parsers/` has no new library.
  `build/` has no staging directory and no `lib.tmp`.

## Why

- If only some grammars are installed, the user must know which grammars are ready. For this reason
  rotter prints the document also after a failure.
- The error can contain a path from the configuration file. A control character that rotter prints
  as is can change the behavior of the terminal.
- If a failed compile leaves files in the cache, they can make a person think that the grammar is
  installed.
