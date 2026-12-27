---
id: install-registry-filename-languages
tests:
  - registry_dockerfile_detection_by_file_name
behaviors: [parser-list, parser-not-installed]
covers:
  - src/registry.toml
  - src/config.rs::parse_in
  - src/config.rs::registry_names
  - src/lib.rs::Languages::detect_path
  - src/lib.rs::Languages::detect_content
  - src/lib.rs::Languages::detect_external
  - src/install.rs::list
  - src/install.rs::install
  - src/grammar.rs::Grammar::external
  - src/lib.rs::glob_match
---

# Rotter detects by file name a registry language that is turned on and has `filenames`, and `parser list` shows if it is turned on and installed.

## Contract

- If the configuration is `languages = ["dockerfile", "python"]`, the language of `Dockerfile`,
  `Dockerfile.prod` and `Containerfile` is `dockerfile`. If it is not installed, the status is
  `parser_not_installed`.
- A file with a bash shebang and no extension has the language `bash`. `a.py` has the language
  `python`. The file-name language that is turned on does not change this.
- `parser list` shows `dockerfile` with `enabled` set to true, and as not installed. `path` is
  `null`, `source` contains `tree-sitter-dockerfile` and `detail` is a string.
- A registry language that is not turned on, for example `hcl`, is shown as not turned on and not
  installed.
- `parser install hcl` stops with exit status 2. The message says that it is `not enabled`.

## Why

- A file such as a Dockerfile has no fixed extension. Rotter can detect it only by its name.
- A user can turn on a language that rotter detects by file name. Rotter must not change how it
  detects other files by shebang or extension.
- Rotter installs only a language that is turned on. The user then does not download and compile a
  grammar that the user did not choose.
- The registry entry of `dockerfile` in `src/registry.toml` lists these file names: `Dockerfile`,
  `Containerfile`, `Dockerfile.*` and `*.dockerfile`.
