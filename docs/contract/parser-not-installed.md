---
id: parser-not-installed
tests:
  - enabled_external_without_library_is_parser_not_installed
behaviors: [parser-not-installed, extract-lang-override]
covers:
  - src/git.rs::Run::load
  - src/git.rs::Run::detect
  - src/git.rs::Run::file
  - src/grammar.rs::Grammar::language
  - src/grammar.rs::Grammar::install_hint
  - src/grammar.rs::Languages::by_name
  - src/lib.rs::Languages::detect_external
  - src/main.rs::configure
  - src/main.rs::extract_command
  - src/main.rs::lang_arg
---

# If the configuration file turns on an external language but its library is missing, rotter marks the file `parser_not_installed`.

## Contract

- The configuration file passes the trust checks (see config-trusted-path) and is outside the
  analyzed repository. It turns on an external language with `[language.<name>]`, and rotter cannot
  get a library for it. In the test, the local `path` of the language does not exist. Then, for a
  file of this language, the file-side `status` is `parser_not_installed`, and `language` is
  `<name>`.
  - `detail` contains `rotter parser install <name>` and `user approval`.
- If rotter finds the language of the file from the extension of the external language, `dialect`
  is `<name>`. If `--lang` or `[overrides]` names the language, `dialect` is `<name>-by-override`.
- If a file has the status `parser_not_installed`:
  - `complete` in the report is `false`.
  - The exit status of the CLI is 1.
  - Rotter analyzes the other files. In the test, their status is `ok` or `not_in_scope`.
- `--lang` has priority over `[overrides]`, and `[overrides]` has priority over the built-in
  extension. If both name a language for the same file, rotter uses the language of `--lang`.
- If `--lang` and `[overrides]` do not name a language for a file, and rotter finds no language for
  it (see config-detection-order), its status is `not_in_scope`. In the test, this is `b.txt`.
- If the language that `--lang` names is not built-in and is not turned on, the CLI stops with exit
  status 2. The stderr contains `unknown --lang language: <name>`.

## Why

- Case 1: the source of the language is complete, and the cache has no library for it. Then `detail`
  tells the agent to ask the user to run `rotter parser install <name>`. It also says that the
  installation is not possible without user approval.
- Case 2: the local `path` of the language does not exist. Then `detail` tells the user to fix or
  restore the source. It also contains `rotter parser install <name>` and `user approval`.
- The test of `extract-uses-installed-library` asserts case 1. The test of this Contract takes
  case 2.
- Extraction does not download or compile a grammar by itself. Rotter must tell the agent clearly
  what is missing, and that the user must approve the installation.
- A missing grammar for one file must not make the whole extraction fail. But the exit status must
  show that the result is not complete.
- The three sources that name a language have a fixed order, so the result is predictable.
