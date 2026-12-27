---
id: extract-lang-override-sets-language
tests:
  - language_overrides_cover_helpers_without_a_shebang
  - the_first_matching_lang_entry_sets_the_language
behaviors: [extract-lang-override]
covers:
  - src/git.rs::Run::detect
  - src/git.rs::Run::load
  - src/lib.rs::Language::from_name
  - src/lib.rs::Languages::detect_content
  - src/grammar.rs::Languages::by_name
  - src/lib.rs::glob_match
---

# A language override makes rotter analyze a file without extension or shebang in the given language and mark the dialect `<lang>-by-override`.

## Contract

- Without an override, a file with no extension and no shebang (for example `tasks/lib/helper`) has
  the status `not_in_scope`.
- If the path of a file matches a glob in the override list, rotter analyzes the file in the
  language of that glob.
- The status of an overridden side is `ok`, and `dialect` is `<lang>-by-override` (for example
  `bash-by-override`). For `sh`, see `extract-lang-override-glob`.
- A comment directly above a changed unit is `leading` for that unit, also in a file whose
  extension is not in scope (for example `# Port.` above `port: 2` in `conf/x.txt` with the
  override `yaml`).
- If two globs match a path, the first entry of the list sets the language.

## Why

- A shell helper that other scripts source often has no extension and no shebang. Without an
  override, nobody ever reviews it.
- `dialect` shows the source of the override. The reader then knows that the user set the language
  and that rotter did not detect it.
- The override list is `Options.languages` of the library API.
