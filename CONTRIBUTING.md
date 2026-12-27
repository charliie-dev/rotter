# How to contribute to rotter

Thank you for your help. Pull requests are welcome.

## Which pull request to open

| Your change | What to do |
| --- | --- |
| A bug fix, also in the core code | Open a pull request directly. |
| A change outside the core code: documents, tests, CI and tools | Open a pull request directly. |
| A new feature, or a change to what rotter does | Open a Contract pull request first. |

The core code is `src/`, `csrc/` and `skills/`. If you are not sure which row applies, ask in an
issue.

A change to a limit or an exclusion of a check, or to an opengrep rule, is different. For this
change, ask in an issue first.
The Contract [check-limits-change-by-agreement](docs/contract/check-limits-change-by-agreement.md)
lists the files. It also applies to a license in `about.toml`, and to a configuration file or an
ignore file for Trivy or Grype.

A bug fix makes rotter do what its Contract or its documents say. If your fix must change a rule in
a Contract, it is a change to what rotter does.

## Features: the Contract comes first

A Contract is a short document in [docs/contract/](docs/contract/). It states one rule that rotter
keeps, and it lists the tests that guard the rule.

1. Open a pull request that changes only files in `docs/contract/`. Write one Contract for each
   rule, with `tests: []`. If users can see the new behavior, add it to
   [behaviors.md](docs/contract/behaviors.md).
2. Wait for the review. The maintainer can ask for changes, or can decide not to accept
   the feature.
3. Start the implementation only after the maintainer approves the pull request.
4. Push the code and the tests to the same pull request. Put the name of each test in the `tests`
   list of its Contract.

If a rule in the Contract must change during the implementation, tell the maintainer in the pull
request. Then wait for a new approval.

This is the form of a Contract:

```markdown
---
id: the-file-name-without-md
tests: []
behaviors: [an-id-from-behaviors-md]
covers: [src/file.rs::Type::method]
---

# One full sentence that states the rule.

## Contract

- What rotter does, in statements that a test can check.

## Why

- The reason for the rule.

## Not guarded

- A rule that is true today and that no test in the `tests` list asserts.
```

`## Not guarded` is optional. If a test in the list asserts the rule, put the rule in `## Contract`.
Put a detail of the implementation that a user cannot see in `## Why`, also when a test asserts it.

The first word of the id names the area of the rule. For example, `install` is `parser install`, and
`host` is `rotter integration`. `integration` is the code in `src/integration.rs`, for `rotter
integration` and for the hook. A few ids do not follow this.

[docs/terms.md](docs/terms.md) defines the terms that more than one Contract uses. Use them, and do
not define them again. [docs/hosts.md](docs/hosts.md) has the facts for each host.

`behaviors` and `covers` are optional. `covers` lists the code that the Contract applies to. An
entry is a file, a glob, or one name in a file: `src/git.rs::Git::prepare`. For Rust code, write
the names of the functions and constants that decide a statement of the Contract. Each file and each
name must exist. The hooks of the imp plugin show the Contract to a coding agent that changes this
code.

When the tests exist, replace `tests: []` with this form, because the test of the documents accepts
no other form:

```yaml
tests:
  - the_name_of_the_first_test
  - the_name_of_the_second_test
```

## Set up your machine

Rotter runs on macOS and Linux. You must have Git, a C compiler and [mise](https://mise.jdx.dev/).
Then install the pinned tools:

```sh
mise install
```

If you change the tools in `mise.toml`, run `mise run lock`. Then commit `mise.lock` too.

The [README](README.md#development-environment) gives more details.

## Before you open a pull request

After each code change, run the fast checks. They also format the code:

```sh
mise run verify
```

`verify` does not run the tests. To run them, use `mise run test`.

Before each commit, run all the checks:

```sh
mise run verify-full
```

If you change only documents, run this command in place of `verify` and `verify-full`:

```sh
mise exec -- cargo test --locked --test docs
```

After the last commit, always run the Contract check. It compares your commits with `main`:

```sh
MISE_EXPERIMENTAL=1 mise run imp:check --base main
```

If you cannot run a check, write which one in the pull request. CI runs most of them, but it does
not run the format check, Clippy or CodeQL.

If a check fails, correct the code or add a test. Do not change a limit or an exclusion of a check,
or an opengrep rule, before the maintainer agrees. The same is true for each other change that the
Contract above names.

## Rules for the change

- Keep one topic in each pull request.
- Add a test to a bug fix. The test must fail without the fix.
- Put the name of each new test in the `tests` list of exactly one Contract. If no Contract has
  the rule, write a new one.
- Write documents in English. Obey the rules in [docs/ste.md](docs/ste.md).
- Write commit messages as [Conventional Commits](https://www.conventionalcommits.org/), for example
  `fix(hook): keep the exit status`.
- In the pull request, write what changes, why, and how you tested it.

## The review

CI examines each pull request, and GitHub Copilot can also add comments. Answer each comment:
correct the problem, or explain why the code is right. The maintainer makes the
final decision and merges the pull request.

## Report a bug

Open an [issue](https://github.com/charliie-dev/rotter/issues) with this information:

- the output of `rotter --version` and, for a build from the source, the commit
- your operating system and the output of `git --version`
- the command that you ran, and a small example that shows the problem
- the result that you expected, and the result that you got

Remove private code and secrets from the output before you post it.

If the bug is a security problem, do not open a public issue. Send a
[private report](https://github.com/charliie-dev/rotter/security/advisories/new) on GitHub, or send
an email to <mail@charliie.dev>.

## License

Rotter has the [Apache License 2.0](LICENSE). Your contribution has the same license, as section 5
of the license states.
