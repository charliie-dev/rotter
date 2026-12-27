---
id: check-limits-change-by-agreement
tests: []
covers:
  - deny.toml
  - about.toml
  - .cargo/mutants.toml
  - .opengrep/**
  - .codeql/suppressions.json
  - tests/faults/faults.toml
---

# The limits and the exclusions of the checks change only after the maintainer agrees, and the reason is next to each change.

## Contract

- These files hold limits and exclusions of the checks:
  - `deny.toml`: the advisories, licenses, crates and sources that cargo-deny accepts
  - `about.toml`: the licenses that cargo-about accepts, the licenses that the file gives for single
    crates, and the crates that cargo-about ignores
  - `.cargo/mutants.toml`: the mutants that cargo-mutants does not test
  - `.opengrep/`: the opengrep rules of rotter, and the files that each rule excludes
  - `.codeql/suppressions.json`: the CodeQL alerts that are false positives
  - `tests/faults/faults.toml`: the faults that a test must find, and the guards that it leaves out
  - `mise.toml`: only the CRAP limit, the alert filter of the `codeql` task, and the scan limits of
    the `release-sbom` task (the vulnerabilities for which Trivy and Grype stop a release)
- Before a limit, an exclusion, an opengrep rule or a license in these files changes, the maintainer
  agrees to the change. A new fault does not need this agreement. The removal of a fault does.
- The maintainer also agrees before the repository gets a configuration file or an ignore file for
  Trivy or Grype, and before such a file changes. Examples are `.trivyignore`, `trivy.yaml` and
  `.grype.yaml`.
- The reason is next to the change: in a comment, or in the `reason` field of
  `.codeql/suppressions.json`.

## Why

- A weaker limit makes each later change pass with less proof, and no check fails because of it.
- A reader who finds an exclusion without a reason cannot know if it is still correct.
- A release contains the code of other projects. A license that nobody examined can add an
  obligation that the release does not meet.
- cargo-about does not find each license of some crates. `about.toml` gives the correct licenses for
  them, so a wrong entry can remove a license text from the release archive.
- No test guards this Contract, because a program cannot see if the maintainer agreed. A reviewer
  makes sure of it. The `covers` list lets the hooks of the imp plugin show this Contract to an
  agent that edits one of these files.
- Trivy and Grype read their configuration files and ignore files from the repository without an
  option in `mise.toml`. Such a file can hide a vulnerability from the scans. The repository has no
  such file today, so `covers` cannot list one. If the repository gets one, a separate pull request
  adds the file to `covers`.
- `mise.toml` is not in `covers`, because this Contract applies to only three parts of it. Most of
  its other parts are the pinned tools and the tasks.
- `imp:check` accepts a changed Contract without tests only if each changed file is a Markdown file
  or is in `docs/` or `.github/`. A change to this Contract goes in such a pull request.
