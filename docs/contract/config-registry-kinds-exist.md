---
id: config-registry-kinds-exist
tests:
  - registry_node_kinds_exist_in_the_pinned_grammars
behaviors: [config-registry]
covers:
  - src/registry.toml
  - tests/fixtures/registry/*
---

# Each node kind that the registry names is in the grammar at the pinned revision.

## Contract

- `tests/fixtures/registry/<name>-<revision>.kinds` lists the named node kinds of
  `src/node-types.json` in the grammar directory (`location`) at the pinned revision of a registry
  language. Each line has one kind.
- Each kind in `units`, `functions`, `function_values`, `attributes` and `comments` of the registry
  is in the list of its language. `comment` is in each list.
- If a revision in the registry changes, the test fails until a list for the new revision exists.

## Why

- Rotter does not compare a kind with the grammar that it loads. A wrong kind gives a report without
  the units of that kind, and the report is complete.
- The lists are in the repository, so the test uses no network. To make a list, read
  that file at the new revision and write each `type` that has `named: true`.
