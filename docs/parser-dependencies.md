# Parser dependency check

Check date: 2026-09-18. These parts are from a later check (2026-12-26):

- the Toolchain section
- the first two rows of the table
- the links to the source of the runtime
- the list at the end

This page records the pinned versions and the static sources that the tests for seven languages use.
The results and the scope that is not verified yet are in [PLAN.md](../PLAN.md). This round did not
include a full supply-chain audit.

## Toolchain

The Rust stable release manifest lists `1.101.0`, with the release date 2026-12-24. For
`aarch64-apple-darwin`, the manifest marks rustc, Cargo, the standard library, rustfmt, Clippy,
`llvm-tools-preview` and `rust-src` as available. The project pins this version in `mise.toml`. It
uses the minimal profile with these components:

- `rustfmt`
- `clippy`
- `llvm-tools-preview`: the LLVM profile tools that `cargo-llvm-cov` runs
- `rust-src`: the standard library sources that the Rust extractor of CodeQL needs to expand std
  macros such as `format!` and `assert_eq!`

Source: the
[Rust 1.101.0 release manifest](https://static.rust-lang.org/dist/channel-rust-1.101.0.toml). The
evidence is the component entries, for example `available = true` in
`[pkg.rustc.target.aarch64-apple-darwin]`. This is official release information. It does not prove
that the installation on this machine succeeded.

## Adopted packages and sources

The versions and the repository fields come from crates.io. This round checked each revision against
the `.cargo_vcs_info.json` file in the `.crate` file of its version. All the packages below show the
MIT license. The results of the fixed tests do not prove that all syntax is verified.

| Purpose | Package version | Source revision |
| --- | --- | --- |
| Runtime / Rust binding | `tree-sitter = 0.27.3` | [a1e0746](https://github.com/tree-sitter/tree-sitter/tree/a1e07467b9bcfffe154936c496450ef0f7c0e80a/lib) |
| Language type | `tree-sitter-language = 0.1.9` | [10eb5ac](https://github.com/tree-sitter/tree-sitter/tree/10eb5ac119eec9cb4267a8e035066473983f5f3a/crates/language) |
| Go | `tree-sitter-go = 0.25.0` | [1547678](https://github.com/tree-sitter/tree-sitter-go/tree/1547678a9da59885853f5f5cc8a99cc203fa2e2c) |
| Lua | `tree-sitter-lua = 0.5.0` | [10fe005](https://github.com/tree-sitter-grammars/tree-sitter-lua/tree/10fe0054734eec83049514ea2e718b2a56acd0c9) |
| Nix | `tree-sitter-nix = 0.3.0` | [ea1d87f](https://github.com/nix-community/tree-sitter-nix/tree/ea1d87f7996be1329ef6555dcacfa63a69bd55c6) |
| Bash | `tree-sitter-bash = 0.25.1` | [a06c2e4](https://github.com/tree-sitter/tree-sitter-bash/tree/a06c2e4415e9bc0346c6b86d401879ffb44058f7) |
| YAML | `tree-sitter-yaml = 0.7.2` | [7708026](https://github.com/tree-sitter-grammars/tree-sitter-yaml/tree/7708026449bed86239b1cd5bce6e3c34dbca6415) |
| TOML | `tree-sitter-toml-ng = 0.7.0` | [64b5683](https://github.com/tree-sitter-grammars/tree-sitter-toml/tree/64b56832c2cffe41758f28e05c756a3a98d16f41) |
| Rust | `tree-sitter-rust = 0.24.2` | [e2bee85](https://github.com/tree-sitter/tree-sitter-rust/tree/e2bee853694a1d3e0f6ef308fe3674542fec95d7) |

The source of this Lua version is `tree-sitter-grammars/tree-sitter-lua`. It is different from the
candidate source that the original handoff lists. The TOML package this time is
`tree-sitter-toml-ng`. Check the crate name. Do not decide it from the repository name alone.

## Checked interfaces and build requirements

- The Rust binding of each of the seven grammars gives `pub const LANGUAGE: LanguageFn`. For
  example, see Go in
  [`bindings/rust/lib.rs:30–36`](https://github.com/tree-sitter/tree-sitter-go/blob/1547678a9da59885853f5f5cc8a99cc203fa2e2c/bindings/rust/lib.rs#L30-L36).
- The runtime uses `Parser::set_language` to check the grammar ABI. `Parser::parse` returns
  `Option<Tree>`. Source: `MIN_COMPATIBLE_LANGUAGE_VERSION..=LANGUAGE_VERSION` in
  [`lib/binding_rust/lib.rs:778–784`](https://github.com/tree-sitter/tree-sitter/blob/a1e07467b9bcfffe154936c496450ef0f7c0e80a/lib/binding_rust/lib.rs#L778-L784),
  and `pub fn parse` in
  [`:926–932`](https://github.com/tree-sitter/tree-sitter/blob/a1e07467b9bcfffe154936c496450ef0f7c0e80a/lib/binding_rust/lib.rs#L926-L932).
- The row and column of a `Point` start at zero. Their type is `usize`. Source:
  [`lib/binding_rust/lib.rs:101–106`](https://github.com/tree-sitter/tree-sitter/blob/a1e07467b9bcfffe154936c496450ef0f7c0e80a/lib/binding_rust/lib.rs#L101-L106).
- The default feature of the runtime is `std`. This round does not turn on `wasm` or `bindgen`. The
  `[features]` section of the `Cargo.toml` in the package sets `default = ["std"]`. Only `wasm` uses
  `wasmtime-c-api`.
- The runtime and the grammars compile C code. The sources include `.file(src_path.join("lib.c"))`
  and `.compile("tree-sitter")` in
  [`lib/binding_rust/build.rs:44–59`](https://github.com/tree-sitter/tree-sitter/blob/a1e07467b9bcfffe154936c496450ef0f7c0e80a/lib/binding_rust/build.rs#L44-L59).
  They also include the `bindings/rust/build.rs` of each grammar. Git, a C compiler and the system
  SDK are prerequisites on the build machine. This machine already has Apple Git and Clang, and
  this round did not install or replace them. mise manages the Rust development tools.

## Comment nodes

The `src/node-types.json` file of each package declares the nodes below. The tests must also check
the real source text, the ranges and the syntax errors.

| Language | Node of a complete comment | Note |
| --- | --- | --- |
| Go, Nix, Bash, YAML, TOML | `comment` | Do not count a marker inside a string as a comment. |
| Lua | `comment` | `comment_content` is a content child node. Do not count it as another comment. |
| Rust | `line_comment`, `block_comment` | `doc_comment` and the markers of inner and outer doc comments are child nodes. Do not count them again. |

The tests keep the original range of the grammar. They do not force the same line-break rule on all
grammars. In the single-line comment cases of this round, the ranges for Go, Nix, Bash and Rust
include the trailing CR. The ranges for Lua, YAML and TOML do not include it. The range of a Rust
single-line doc comment also includes the LF in the test source. See the source text, the byte range
and the Point assertions in `tests/parsers.rs:166–223`.

This stage verified only the parser and the source ranges. The items that were future work at that
time are done now:

- the mapping of a Git diff (`src/git.rs`)
- the full rules for the relation of a comment (`src/comments.rs`)
- the skill for semantic verification (`skills/rotter-comment-review/SKILL.md`)
- the hooks for automatic review in Claude Code, Codex, Grok Build and pi (`src/hosts.rs`,
  `src/integration.rs` and the shims in `src/shims/`)
