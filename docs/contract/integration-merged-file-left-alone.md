---
id: integration-merged-file-left-alone
tests:
  - merged_files_must_survive_a_rewrite_unchanged
  - merged_files_must_be_yours_and_not_writable_by_others
  - a_strict_value_of_another_type_names_what_was_expected
behaviors: [integration-install, integration-uninstall]
covers:
  - src/integration.rs::rewritable
  - src/integration.rs::read_merged
  - src/integration.rs::decimal
  - src/integration.rs::changed_number
  - src/integration.rs::faithful
  - src/integration.rs::StrictVisitor::expecting
  - src/integration.rs::StrictVisitor::visit_f64
  - src/integration.rs::StrictVisitor::visit_map
  - src/integration.rs::Strict::deserialize
  - src/integration.rs::StrictVisitor::visit_bool
  - src/integration.rs::StrictVisitor::visit_i64
  - src/integration.rs::StrictVisitor::visit_u64
  - src/integration.rs::StrictVisitor::visit_str
  - src/integration.rs::StrictVisitor::visit_unit
  - src/integration.rs::StrictVisitor::visit_seq
---

# The checks before a rewrite accept a shared configuration file only if the user owns it, others cannot write it and its content stays.

## Contract

- If one of the checks in this list fails for a shared configuration file (`settings.json`,
  `hooks.json`), rotter does not accept the file and gives an error.
- If the file is not owned by the current user, the error is `… is not owned by you; left alone`.
- If the group or other users can write the file (the mode has any bit of `0o022`), the error has a
  note to run `chmod go-w '<path>'`.
- The checks accept a file that the user owns with permissions `0644` or `0600`.
- If a key is repeated anywhere in the file, the error contains `duplicate key`.
- Rotter reads the content with a strict parse and compares it with the result that it writes again.
  If only the way a number is written is different (for example `1e2`) and the value is the same,
  the check accepts the file. If the two values are not the same, the error is
  `… would change when rotter rewrites it; left alone`.
- If the value of a number changes in a rewrite, the error contains
  `the number <number> would change`. Examples are
  `18446744073709551616`, `3.141592653589793238462643383279` and `1E-400`. The same digits in a
  string do not cause this.
- The check accepts a number that keeps its value, also if its form changes. Examples are `-0`,
  `1E3`, `1.50`, `1e+20` and `0.9941414234139935`.
- If the strict reader gets a value of a type that JSON does not have, the error names the type that
  it expected.

## Why

- Other users can change a file that they can write or that the user does not own, and they can put
  a command in it. If rotter writes to such a file, it approves that content.
- When serde_json reads a repeated key, it keeps only the last one. A rewrite can then silently lose
  the settings of the user or of another tool.
- The error message gives the `chmod` command. The user then knows how to repair the problem.
- The name of the expected type is `a JSON value`. A JSON text never gives a value of another type,
  and a file that is not valid JSON stops before the strict reader with `cannot parse …`. For this
  reason the user does not see that message on the command line.
- A number outside the range of a 64-bit integer becomes a floating-point number when rotter reads
  the file. A rewrite then has `1.8446744073709552e+19` in place of `18446744073709551616`. A
  fraction with too many digits loses the last digits. A comparison of two parsed values does not see
  this change, so rotter compares the decimal value of the text.
- Rotter writes the file only after these checks. The tests of this Contract call the checks and write
  no file. The test `merged_settings_keep_every_other_tools_entry` of
  `host-merged-entries-keep-others` asserts that install and uninstall keep a
  file that the checks do not accept. It has three cases: others can write the file, a key is repeated, and the value of a
  number changes.
