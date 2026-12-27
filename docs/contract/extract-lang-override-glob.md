---
id: extract-lang-override-glob
tests:
  - every_builtin_name_is_a_lang_value
  - globs_respect_path_components
behaviors: [extract-lang-override]
covers:
  - src/lib.rs::glob_match
  - src/lib.rs::glob_match::matches
  - src/lib.rs::Language::from_name
---

# An override can name each built-in language, and rotter matches override globs by path component.

## Contract

- An override accepts these built-in names: `go`, `lua`, `nix`, `bash`, `sh`, `yaml`, `toml` and
  `rust`.
  - For `sh`, the language is Bash and `dialect` is `sh-parsed-as-bash-by-override`.
  - For each other name, `dialect` is `<name>-by-override`.
- Rotter matches the glob against the path of the file:
  - `*` and `?` do not cross `/`. `.mise/tasks/lib/*` matches `.mise/tasks/lib/render` and does
    not match `.mise/tasks/lib/sub/render`. `*.sh` does not match `dir/a.sh`.
  - `**` can cross directories, and `**/` can also match zero directories. `**/lib/*` matches
    `lib/render` and does not match `xlib/render`.
  - `?` matches one character. A non-ASCII character also counts as one. `?.go` matches `é.go` and
    does not match `éé.go`.
- This Contract defines only `*`, `**` and `?`. Other glob syntax, for example `[abc]` or `{a,b}`,
  is literal text.
- For the pattern `*a` repeated 30 times, then `*b`, and a path of 200 characters, rotter gets the
  result in 10 seconds or less.

## Why

- The user can set any built-in language with `--lang`, so no built-in name can be missing.
  `Language::from_name` in `src/lib.rs` reads the name.
- `*` does not cross directories and only `**` does. This is the usual glob habit, so the range
  that the user writes does not grow by surprise.
- Globs come from the user and from the configuration file. A tricky pattern must not make rotter
  hang. The match time for a pattern with many `*` is polynomial, not exponential.
