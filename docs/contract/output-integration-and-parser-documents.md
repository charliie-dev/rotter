---
id: output-integration-and-parser-documents
tests:
  - integration_and_parser_list_documents
behaviors: [output-json, integration-install, integration-uninstall, parser-list]
covers:
  - src/integration.rs::IntegrationResult::new
  - src/integration.rs::IntegrationResult::json
  - src/integration.rs::install_owned
  - src/integration.rs::uninstall_owned
  - src/hosts.rs::GROK
  - src/install.rs::list_json
  - src/install.rs::list
  - src/render.rs::or_dash
  - src/render.rs::table
  - src/render.rs::integration
  - src/render.rs::parsers
  - src/main.rs::document
  - src/main.rs::finish
  - src/registry.toml
  - src/config.rs::registry_names
  - src/integration.rs::owned_file
---

# `integration install|uninstall` and `parser list` each print one JSON document with the fixed fields `tool` and `schema`.

## Contract

- The Grok home directory (`$GROK_HOME`, or `~/.grok`) exists. It belongs to the user, and the group
  and other users cannot write to it. No configuration file is present.
- `integration install grok` and `integration uninstall grok` print JSON with `schema` set to
  `rotter.integration/1`. The only fields are `tool`, `schema`, `host`, `action`, `result`, `path`
  and `notes`. The exit status is 0.
- Two install commands in a row give the `result` values `installed` and `already_installed`. Then
  two uninstall commands in a row give `removed` and `not_installed`. The `action` is `install` or
  `uninstall`. The `path` is `<Grok home>/hooks/rotter.json`. The `notes` is an empty array.
- When the Grok hook is not installed, `integration install grok --pretty` prints only one line:
  `grok  installed  <path>`.
- `parser list` prints JSON with `schema` set to `rotter.parsers/1`. The `parsers` array is not
  empty. The keys of each item are `name`, `enabled`, `installed`, `path`, `source` and `detail`, in
  this order.
- If there is no configuration file, the python item of the built-in grammar registry has
  `enabled: false`, `installed: false`, `path: null` and `source: null`. Its `detail` is
  `add "python" to languages in config.toml`.
- The first line of `parser list --pretty` starts with `name `. The python row shows `available`
  and `-`.

## Why

- The `result` shows the difference between "rotter did the work now" and "it was already so". A
  program that runs the command again can see the difference.
- The fields are fixed, so a program that reads these two documents does not have to guess the
  format.
- For a grammar that is not turned on, the detail shows how to turn it on. The user does not have to
  look in other documents.
