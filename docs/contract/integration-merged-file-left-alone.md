---
id: integration-merged-file-left-alone
tests:
  - merged_files_must_survive_a_rewrite_unchanged
  - merged_files_must_be_yours_and_not_writable_by_others
  - a_strict_value_of_another_type_names_what_was_expected
behaviors: [integration-install, integration-uninstall]
covers: [src/integration.rs]
---

# Rotter rewrites a shared configuration file only if the user owns it, others cannot write it and the content stays the same.

## Contract

- If a shared configuration file that rotter must write (`settings.json`, `hooks.json`) is not owned
  by the current user, rotter reports `… is not owned by you; left alone` and does not rewrite it.
- If the group or other users can write the file (the mode has any bit of `0o022`), rotter reports
  an error with a note to run `chmod go-w '<path>'`, and does not rewrite it.
- Rotter can rewrite a file that the user owns with permissions `0644` or `0600`.
- If a key is repeated anywhere in the file, rotter reports an error that contains `duplicate key`
  and does not rewrite it.
- Rotter reads the content with a strict parse and compares it with the result that it writes again.
  If only the way a number is written is different (for example `1e2`) and the value is the same,
  rotter can rewrite the file.
- If the file holds a number that does not fit in 64 bits, rotter reports an error that contains
  `a number that does not fit in 64 bits`. Examples are `18446744073709551616` and
  `-9223372036854775809`. Rotter then does not rewrite the file. The same digits in a string do not
  cause this.
- The strict reader names `a JSON value` as the expected type when it gets a value of another type.
  A JSON text never gives such a value.

## Why

- Other users can change a file that they can write or that the user does not own, and they can put
  a command in it. If rotter writes to such a file, it approves that content.
- When serde_json reads a repeated key, it keeps only the last one. A rewrite can then silently lose
  the settings of the user or of another tool.
- The error message gives the `chmod` command. The user then knows how to repair the problem.
- The two JSON values must be the same. If they are different, rotter does not rewrite the file. It
  reports `… would change when rotter rewrites it; left alone`. No test guards this yet.
- A file that is not valid JSON stops before the strict reader with `cannot parse …`. For this
  reason the user does not see the message about `a JSON value` on the command line.
- A number outside the range of a 64-bit integer becomes a floating-point number when rotter reads
  the file. A rewrite then has `1.8446744073709552e+19` in place of `18446744073709551616`. The
  comparison does not see this change, because both values come from the same reader.
- For the same reason, rotter does not accept a float of that size, such as `1e20` or
  `-9223372036854775808.0`. No test guards this yet.
- The test of `host-merged-entries-keep-others` that uses such a number asserts that install and
  uninstall both keep the file.
- A fraction with more digits than a 64-bit float can hold still loses the last digits in a
  rewrite. No test guards this yet.
