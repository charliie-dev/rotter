---
id: config-firmlink-into-repository-is-off
tests:
  - a_config_in_the_repository_named_through_a_firmlink_is_off
behaviors: [config-trust]
covers:
  - src/config.rs::through_repository
---

# On macOS, a configuration file in the analyzed repository is off, also if a firmlink names its path.

## Contract

- `/System/Volumes/Data` is a firmlink: another name for the same data volume. If the path of the
  configuration file starts with it and leads to a file in the analyzed repository, rotter turns the
  configuration file off. The result is the same as in `config-off-inside-repository`.

## Why

- A firmlink is not a symbolic link, so a comparison of paths does not find the repository. Rotter
  compares the device and the inode of the directories.
- The test compiles only on macOS, so this Contract has no `covers`: on other platforms, the test
  cannot run. Thus no hook reminds you of this Contract when you edit `src/config.rs`.
