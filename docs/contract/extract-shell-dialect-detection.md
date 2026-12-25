---
id: extract-shell-dialect-detection
tests:
  - shell_extensions_and_shebangs_choose_the_bash_grammar_or_an_unsupported_dialect
behaviors: [extract-shell-dialects]
covers: [src/lib.rs]
---

# Rotter uses the extension and the shebang to parse a shell script with the Bash grammar, mark an unsupported dialect, or skip the script.

## Contract

- The rules in this list are for a configuration without external grammars. An external grammar can
  recognize a file that is not in scope here (see `config-detection-order`).
- Results that depend only on the extension:
  - `.bash`: rotter parses it with the Bash grammar, and `dialect` is `bash`.
  - `.dash`: rotter parses it with the Bash grammar, and `dialect` is `dash-parsed-as-bash`.
  - `.zsh`, `.ksh`, `.fish`, `.csh`, and `.tcsh` have the status `unsupported_dialect`.
  - For `.sh` and for files without extension, rotter also reads the first line.
- If the first line is not a shebang, rotter parses a `.sh` file with Bash, and `dialect` is
  `bash-assumed`. A file without extension is then not in scope.
- A file with an extension that is not built-in (for example `.txt`) is not in scope.
- The interpreter of a shebang is the last segment of the path:
  - `bash`: `dialect` is `bash`.
  - `sh`, `dash`, and `ash`: rotter parses them with Bash. `dialect` is `sh-parsed-as-bash`,
    `dash-parsed-as-bash`, and `ash-parsed-as-bash`, in that order.
  - `zsh`, `ksh`, `mksh`, `fish`, `csh`, and `tcsh` have the status `unsupported_dialect`. This
    is also true for a `.sh` file.
- If the interpreter is `env`, rotter takes the command that `env` runs:
  - It skips options that start with `-` and each word that contains `=`.
  - It skips `-u`, `--unset`, `-C`, `--chdir`, and `-P` together with their arguments.
  - It skips `-S` as it skips other options. Then it reads the words after `-S` one at a time.
  - If it finds no command (such as `#!/usr/bin/env -u`), the file is not in scope.
- If the interpreter is `busybox` and the first argument is `sh`, `ash`, or `bash`, `dialect` is
  `ash-parsed-as-bash`. For other applets, or with no argument, the file is not in scope.

## Why

- The syntax of the POSIX sh family is mostly a subset of Bash. The Bash grammar finds the units
  and comments. `dialect` shows the real shell, so the reader knows that the result is an
  approximation.
- The Bash grammar cannot parse the syntax of zsh, ksh, and similar shells. An unsupported dialect
  mark is better than wrong units.
- `env` and busybox are common shebang forms. Rotter must find the real interpreter. The `bash`
  applet of BusyBox is really ash.
