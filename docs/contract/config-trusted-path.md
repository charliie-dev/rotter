---
id: config-trusted-path
tests:
  - a_missing_config_under_an_untrusted_directory_is_not_a_note
  - resolver_follows_relative_dot_dot_links_physically
  - resolver_refuses_other_users_link_in_sticky_directory
  - resolver_checks_every_directory_on_a_multi_hop_chain
  - up_to_forty_links_are_followed_and_a_file_is_never_a_directory
  - config_file_must_be_regular_and_not_writable_by_others
behaviors: [config-trust]
covers: [src/config.rs]
---

# Rotter uses a configuration file only if each directory and symbolic link from `/` to the file passes the owner and permission checks.

## Contract

- Rotter resolves each part of the path of the configuration file from `/`. Rotter follows the
  symbolic links itself.
  - Rotter does not accept a directory that the group can write (in the test, mode 0770 and mode
    0775). This is true for each directory that rotter enters, and for the directories on a link
    target.
  - A directory that root owns and that has the sticky bit (mode 1777) is an exception.
- Rotter does not accept a symbolic link that belongs to another user. In the test, the link is in a
  sticky directory that root owns.
- Rotter follows at most 40 symbolic links.
  - Rotter does not accept the 41st link. The reason contains `too many symbolic links`.
  - Rotter does not accept a link that points to itself, because the count of links passes 40.
- A relative link target starts at the directory of the link.
- If the path goes through a regular file as if it were a directory, rotter does not accept it. The
  reason ends with `not a directory`.
- If a part of the path does not exist, rotter treats the file as not found.
- The configuration file itself must be a regular file. It must belong to the current user or to
  root. Group and others must not have write permission.
  - Rotter accepts mode 0644. Rotter does not accept mode 0664.
  - Rotter accepts a file from home-manager. It belongs to root, has mode 0444 and is in a store
    directory that root owns and that nobody can write.
- If rotter does not accept the configuration file, rotter uses the default configuration. Rotter
  prints a note on stderr. The note contains `refused`.
- If the configuration file does not exist, rotter uses the default configuration and prints no
  `refused` note. This is also true if a parent directory does not pass the check.

## Why

- A person who can change the configuration file, or a directory or link on its path, can choose the
  grammar library. Rotter compiles and loads that library.
- Rotter follows the links itself, so it can check each directory that it passes. A check of only
  the final real path is not enough.
- The number of links that rotter follows has a limit, so a loop of links cannot make rotter hang.
- If there is no configuration file, nothing is disabled. A note only disturbs the user.
- The owner rule for directories is part of the code: each directory that rotter enters must belong
  to the current user or to root. No test guards this yet: no test puts a directory that another
  user owns on the path. The mask that does not accept a directory also covers write permission of
  other users. No test uses a mode that only other users can write.
- The full note is `config <path> refused: <reason>; external languages disabled`. After it, rotter
  does not stop, and it does the extraction with the default configuration. The test in this
  Contract asserts only `refused`. No test guards the full note or the exit status in this Contract.
- A `..` after a link goes up from the directory that rotter really entered, and not from the text
  of the path. No test guards this yet: in the test, the directories are real, so the text and the
  real path give the same result.
