# rotter

## Verify every code change

The tools and tasks are pinned in `mise.toml`; `mise install` installs them. `mise.lock` has the
checksum of each tool except Rust, the `cargo:` tools and crapper, for which it has only the
version. After a change of the tools in `mise.toml`, run `mise run lock` and commit both files. If a
pull request from a branch of this repository has an out-of-date `mise.lock`, the `mise lock`
workflow updates and commits it. Then start the waiting checks with **Approve workflows to run**.

- After every code change, run `mise run verify`: format (`fmt`), compile (`build`), lint (`lint`:
  clippy and arbitre) and fast static analysis (`sast`: opengrep with `.opengrep/` and pinned
  community rules, cargo-deny with `deny.toml`, the license notices with `about.toml`, zizmor).
  Fix everything it reports before going on.
- Before every commit, run `mise run verify-full`: `verify`, then `codeql` (CodeQL security queries
  on the Rust code, the shims' JavaScript and the workflows), `crap` (coverage, then no function
  may score above CRAP 30), `faults` (without any one of the guards that `tests/faults/faults.toml`
  names, a test of its Contract must fail) and `mutants` (every mutant of the change since `main`
  must be caught; a mutant that makes the tests time out counts as caught).
- A failing task is a finding: fix the code or add the missing test. Change a threshold or an
  exclusion (`.cargo/mutants.toml`, `.opengrep/`, `deny.toml`, `about.toml`,
  `.codeql/suppressions.json`, the CRAP limit in the `crap` task, the alert filter in the `codeql`
  task, the scan limits in the `release-sbom` task) only after the user agrees, and write the reason
  next to it. The same applies before you remove a fault from `tests/faults/faults.toml` or leave
  out a guard there. It also applies before you add or change a configuration or ignore file for
  Trivy or Grype.
- Report which tasks ran and how they ended. Never say a task passed without running it.

CI runs its gates on pull requests through one entry workflow, `ci.yml`:

- `contracts` (`imp:check`) runs on every pull request. Its summary page also lists the changed text
  of the Contracts (`imp:obligations`). Read it before a merge: no gate reads that text.
- `docs` (`tests/docs.rs`) runs when a `*.md` file or `release.yml` changes.
- `crap` and `mutants` run when `src/`, `csrc/`, `tests/`, `skills/`, `.cargo/`, `build.rs`,
  `Cargo.toml`, `Cargo.lock`, `mise.toml` or `mise.lock` changes.
- `faults` runs when one of these or a file in `docs/contract/` changes.
- `sast` runs when `src/`, `.opengrep/`, `Cargo.toml`, `Cargo.lock`, `deny.toml`, `about.toml`,
  `about.hbs`, `mise.toml` or `mise.lock` changes. It also runs `release-sbom`, which scans the
  crates with Trivy and Grype. It also runs each week on `main`, because an advisory or a yank can
  come after a merge.
- `workflows` (arbitre, zizmor, `mise lock --check`) runs when `.github/`, `mise.toml` or
  `mise.lock` changes.

A change to `ci.yml` or to the workflow file of a gate also starts that gate. The `ci-gate` job
reports on every pull request. It fails unless the job that picks the gates and every gate it
picked succeed. The ruleset on `main` requires it.
Formatting, Clippy and CodeQL run only locally.
