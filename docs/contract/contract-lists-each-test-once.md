---
id: contract-lists-each-test-once
tests:
  - each_test_is_in_exactly_one_contract
  - the_list_check_finds_each_break
  - a_test_in_a_fixtures_directory_does_not_count
covers:
  - docs/contract/*.md
  - tests/docs.rs::tests_in
  - tests/docs.rs::listed_in
  - tests/docs.rs::list_errors
  - tests/docs.rs::texts
  - tests/docs.rs::files_under
---

# Each test of rotter is in the `tests` list of exactly one Contract.

## Contract

- Each function after a `#[test]` line in the Rust files below `src/` and `tests/` is in one `tests`
  list in `docs/contract/`.
- A `#[test]` in a file below a `fixtures` directory does not count.
- No Contract lists a name that is not such a function. No name is in two lists or two times in one
  list. No two tests have the same name.
- The test fails if it cannot read a line that starts with `#[test]` or the function after it. It also
  fails if it cannot read the front matter of a Contract or its `tests` list. A list has one
  `  - name` line for each test, or it is `tests: []`.

## Why

- A test without a Contract guards a rule that no document states. If two Contracts list one test,
  it is not clear which of them owns the rule.
- `imp:check` only makes sure that each listed name exists in a file. It does not find a test that no
  Contract lists, and it does not find a name in two lists.
- `imp:check` also accepts other forms of a list. One form makes this test simple, and an error for
  the others makes sure that no name stays unseen.
- The function must be on the line after `#[test]`, so other attributes go above `#[test]`. One form
  makes the test simple.
- The test reads lines and does not parse Rust. For this reason it also counts a `#[test]` in a block
  comment, and it does not see a test that a macro makes.
- Files in a `fixtures` directory are samples, not tests of rotter.
- A Contract lists a test by its name only, so two tests with the same name are not clear.
- The `docs` job in CI runs this test when a Markdown file changes. The `crap` job runs it
  when a Rust file changes.
