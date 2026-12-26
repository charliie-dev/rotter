---
id: release-files-and-order
tests:
  - the_release_workflow_makes_the_files_that_the_readme_lists
behaviors: []
covers: [.github/workflows/release.yml]
---

# A release has the files, the archive content and the certificate identity that the README tells, and nothing is public before the verification.

## Contract

- The files of a release are the files in the table of the README. The release workflow makes each
  of them, or it runs the task `release-sbom` that makes them.
- There is one archive for each of these targets: `aarch64-apple-darwin`, `x86_64-unknown-linux-gnu`
  and `aarch64-unknown-linux-gnu`.
- The root of the archive has the files that the README lists.
- The certificate identity in the README names `.github/workflows/release.yml` and the tag.
- The release starts as a draft. Only the job `publish` makes it public, and that job runs only
  after the job `verify` succeeds.
- The tag is `v` and the version in `Cargo.toml`, and its commit is on `main`. A vulnerability of
  high or critical severity that has a fix stops the release. No test asserts these two sentences.

## Why

- After the first release, packslip, mise and the commands of the README use these names. A new name
  breaks each of them.
- If the workflow file gets another name, the identity in the certificate changes, and the check of
  the user fails.
- A user must not get a release that did not pass the check of the signatures and the digests.
