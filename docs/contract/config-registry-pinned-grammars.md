---
id: config-registry-pinned-grammars
tests:
  - registry_entries_are_valid_pinned_git_grammars
  - registry_languages_keep_the_order_of_languages
behaviors: [config-registry]
covers:
  - src/registry.toml
  - src/config.rs::REGISTRY
  - src/config.rs::registry
  - src/config.rs::parse_in
---

# The registry in rotter has only GitHub grammars pinned to a commit, and rotter puts them after the custom languages when `languages` turns them on.

## Contract

- The registry is the file `src/registry.toml` in rotter. A custom language is a `[language.<name>]`
  table in the configuration file.
- The registry has five languages: `dockerfile`, `hcl`, `javascript`, `python` and `typescript`.
- For each registry language:
  - `url` starts with `https://github.com/`.
  - `revision` is a commit id of 40 characters.
  - `symbol` is `tree_sitter_<name>`.
  - For `typescript`, `location` is `typescript`.
- If the configuration file turns on registry languages with `languages = [...]`, the order of the
  external languages is:
  1. the `[language.*]` tables
  2. the registry languages, in the order of `languages`
- If a custom language declares an extension that a registry language that is turned on also
  declares (for example `py` and `python`), the configuration file is not valid.

## Why

- A pinned commit makes `rotter parser install` get the same grammar source each time.
- For `filenames`, the first language in the order wins (see `config-detection-order`).
- Custom languages come first, so rotter matches the definition of the user before it matches a
  definition that is part of rotter.
