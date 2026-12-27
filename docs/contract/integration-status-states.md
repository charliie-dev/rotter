---
id: integration-status-states
tests:
  - several_entries_for_this_binary_are_a_mismatch_not_another_binary
  - a_shim_rendered_from_an_older_template_is_a_mismatch
behaviors: [integration-status]
covers:
  - src/integration.rs::describe
  - src/integration.rs::ours
  - src/integration.rs::merged_status
  - src/integration.rs::owned_status
  - src/integration.rs::shim_status
  - src/integration.rs::shim_installed
  - src/integration.rs::entry_ours
  - src/integration.rs::our_entries
---

# `integration status` tells the difference between a wrong installation of this binary and an installation of another binary.

## Contract

- If the hook file of the host (for example `settings.json` of Claude) has more than one rotter
  entry and all of them belong to this binary (current form or old form), the status is `mismatch`.
  `detail` is the text below, with the real values for N and the host.

  ```text
  installed <N> times; run `rotter integration install <host>`
  ```
- If at least one rotter entry belongs to another rotter binary, the status is `other_binary`.
  `detail` is `installed for another binary: ` followed by the commands of those entries.
- If the shim has the path of this binary and an older template version made it, the status is
  `mismatch`. If the current template made it and both the path and the timeout match, the status is
  `installed`.

## Why

- A new run of install merges the repeated entries into one entry. For this reason `detail` gives
  the command that repairs the problem.
- An entry of another binary means that the user can have two copies of rotter. The user must see
  which copy it is.
- A shim from an old template still runs, but it does not have the fixes of the new version. For
  this reason the status asks for a new installation.
