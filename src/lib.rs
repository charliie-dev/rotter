mod comments;
pub mod config;
mod git;
mod grammar;
pub mod hosts;
pub mod install;
pub mod integration;
pub mod json;
pub mod mcp;
pub mod render;

pub use comments::{Change, error_lines, full_units, units};
pub use git::{
    Git, Mode, Options, Report, common_dir, extract, extract_with, git_dir, one_git_dir,
    registered_worktree, toplevel, trusted_git,
};
pub use grammar::{ExternalSource, Grammar, Languages};

use std::collections::HashSet;
use std::fmt;
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Language {
    Go,
    Lua,
    Nix,
    Bash,
    Yaml,
    Toml,
    Rust,
}

impl Language {
    pub fn from_name(name: &str) -> Option<(Self, &'static str)> {
        Some(match name {
            "go" => (Self::Go, "go-by-override"),
            "lua" => (Self::Lua, "lua-by-override"),
            "nix" => (Self::Nix, "nix-by-override"),
            "bash" => (Self::Bash, "bash-by-override"),
            "sh" => (Self::Bash, "sh-parsed-as-bash-by-override"),
            "yaml" => (Self::Yaml, "yaml-by-override"),
            "toml" => (Self::Toml, "toml-by-override"),
            "rust" => (Self::Rust, "rust-by-override"),
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Go => "go",
            Self::Lua => "lua",
            Self::Nix => "nix",
            Self::Bash => "bash",
            Self::Yaml => "yaml",
            Self::Toml => "toml",
            Self::Rust => "rust",
        }
    }

    pub(crate) fn ts(self) -> tree_sitter::Language {
        match self {
            Self::Go => tree_sitter_go::LANGUAGE,
            Self::Lua => tree_sitter_lua::LANGUAGE,
            Self::Nix => tree_sitter_nix::LANGUAGE,
            Self::Bash => tree_sitter_bash::LANGUAGE,
            Self::Yaml => grammar::yaml::LANGUAGE,
            Self::Toml => tree_sitter_toml_ng::LANGUAGE,
            Self::Rust => tree_sitter_rust::LANGUAGE,
        }
        .into()
    }

    /// Node kinds treated as a unit that comments can belong to.
    pub(crate) fn unit_kinds(self) -> &'static [&'static str] {
        match self {
            Self::Go => &[
                "function_declaration",
                "method_declaration",
                "type_declaration",
                "type_spec",
                "type_alias",
                "field_declaration",
                "method_elem",
                "const_declaration",
                "const_spec",
                "var_declaration",
                "var_spec",
                "import_declaration",
            ],
            Self::Lua => &[
                "function_declaration",
                "variable_declaration",
                "assignment_statement",
                "field",
            ],
            Self::Nix => &["binding", "inherit", "inherit_from"],
            Self::Bash => &["function_definition"],
            Self::Yaml => &["block_mapping_pair", "block_sequence_item", "flow_pair"],
            Self::Toml => &["pair", "table", "table_array_element"],
            Self::Rust => &[
                "function_item",
                "function_signature_item",
                "struct_item",
                "enum_item",
                "union_item",
                "enum_variant",
                "field_declaration",
                "impl_item",
                "trait_item",
                "mod_item",
                "const_item",
                "static_item",
                "type_item",
                "macro_definition",
                "use_declaration",
            ],
        }
    }

    /// Unit kinds whose bodies are one unit: smaller units nested inside them are ignored.
    pub(crate) fn function_kinds(self) -> &'static [&'static str] {
        match self {
            Self::Go => &["function_declaration", "method_declaration"],
            Self::Lua => &["function_declaration"],
            Self::Bash => &["function_definition"],
            Self::Rust => &["function_item"],
            Self::Nix | Self::Yaml | Self::Toml => &[],
        }
    }

    /// Function values (closures, lambdas); inside a unit they make that unit the function.
    pub(crate) fn function_value_kinds(self) -> &'static [&'static str] {
        match self {
            Self::Go => &["func_literal"],
            Self::Lua => &["function_definition"],
            Self::Nix => &["function_expression"],
            Self::Rust => &["closure_expression"],
            Self::Bash | Self::Yaml | Self::Toml => &[],
        }
    }

    /// Lines of these kinds may sit between a leading comment and its unit.
    pub(crate) fn attribute_kinds(self) -> &'static [&'static str] {
        match self {
            Self::Rust => &["attribute_item"],
            _ => &[],
        }
    }
}

/// Result of mapping a path (and optionally its first line) to a grammar.
#[derive(Clone, Debug)]
pub enum Detected {
    Supported(Arc<Grammar>, String),
    UnsupportedDialect(String),
    NotInScope,
    /// The extension alone is not enough; call [`Languages::detect_content`] with the first line.
    NeedsContent,
}

/// The last segment of a path; none if the path ends with `/`, because it then names no program.
fn basename(word: &str) -> Option<&str> {
    word.rsplit('/').next().filter(|name| !name.is_empty())
}

/// The command `env` runs. The operand of BSD's `-P` (altpath) goes with its option; words after
/// `-S` are read like any other.
fn env_command<'a>(words: &mut impl Iterator<Item = &'a str>) -> Option<&'a str> {
    while let Some(word) = words.next() {
        if matches!(word, "-u" | "--unset" | "-C" | "--chdir" | "-P") {
            words.next();
        } else if !word.starts_with('-') && !word.contains('=') {
            return Some(word);
        }
    }
    None
}

impl Languages {
    fn supported(&self, language: Language, dialect: &str) -> Detected {
        Detected::Supported(self.builtin(language), dialect.to_owned())
    }

    /// Builtin extensions win; external file names and then extensions come after them.
    pub fn detect_path(&self, path: &Path) -> Detected {
        let Some(extension) = path.extension() else {
            return Detected::NeedsContent;
        };
        match extension.to_str().unwrap_or_default() {
            "go" => self.supported(Language::Go, "go"),
            "lua" => self.supported(Language::Lua, "lua"),
            "nix" => self.supported(Language::Nix, "nix"),
            "rs" => self.supported(Language::Rust, "rust"),
            "yaml" | "yml" => self.supported(Language::Yaml, "yaml"),
            "toml" => self.supported(Language::Toml, "toml"),
            "bash" => self.supported(Language::Bash, "bash"),
            "sh" => Detected::NeedsContent,
            "dash" => self.supported(Language::Bash, "dash-parsed-as-bash"),
            dialect @ ("zsh" | "ksh" | "fish" | "csh" | "tcsh") => {
                Detected::UnsupportedDialect(dialect.to_owned())
            }
            _ => self.detect_external(path),
        }
    }

    /// Decides shell scripts by shebang. POSIX sh family scripts are parsed with the Bash grammar;
    /// Bash-only syntax in them is not reported. Without a builtin match the external file names
    /// and extensions decide; a `.sh` file that they do not take is an unsupported dialect, so that
    /// the report says that nobody read it.
    pub fn detect_content(&self, path: &Path, first_line: &str) -> Detected {
        let is_sh = path.extension().is_some_and(|extension| extension == "sh");
        // A shebang without a program is none: the shell reads the file itself.
        let mut words = first_line
            .strip_prefix("#!")
            .unwrap_or_default()
            .split_whitespace();
        let Some(mut interpreter) = words.next().and_then(basename) else {
            return if is_sh {
                self.supported(Language::Bash, "bash-assumed")
            } else {
                self.detect_external(path)
            };
        };
        let other = |interpreter: &str| match self.detect_external(path) {
            Detected::NotInScope if is_sh => Detected::UnsupportedDialect(interpreter.to_owned()),
            found => found,
        };
        if interpreter == "env" {
            interpreter = env_command(&mut words)
                .and_then(basename)
                .unwrap_or(interpreter);
        }
        // A version can follow the name: `bash5`, `bash-5.2`, `ksh93`, `busybox-1.36`.
        let version = |c: char| c.is_ascii_digit() || c == '.' || c == '-';
        let name = interpreter.trim_end_matches(version);
        if name == "busybox" {
            // BusyBox runs the applet its first argument names. Its `bash` applet is ash too
            // (BASH_IS_ASH).
            return match words.next().and_then(basename) {
                Some("sh" | "ash" | "bash") => self.supported(Language::Bash, "ash-parsed-as-bash"),
                applet => other(applet.unwrap_or(interpreter)),
            };
        }
        match name {
            "bash" => self.supported(Language::Bash, "bash"),
            "sh" => self.supported(Language::Bash, "sh-parsed-as-bash"),
            "dash" => self.supported(Language::Bash, "dash-parsed-as-bash"),
            "ash" => self.supported(Language::Bash, "ash-parsed-as-bash"),
            dialect @ ("zsh" | "ksh" | "mksh" | "fish" | "csh" | "tcsh") => {
                Detected::UnsupportedDialect(dialect.to_owned())
            }
            _ => other(interpreter),
        }
    }

    fn detect_external(&self, path: &Path) -> Detected {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let extension = path.extension().and_then(|extension| extension.to_str());
        self.externals
            .iter()
            .find(|grammar| {
                grammar
                    .filenames
                    .iter()
                    .any(|pattern| glob_match(pattern, name))
            })
            .or_else(|| {
                self.externals.iter().find(|grammar| {
                    extension.is_some_and(|extension| {
                        grammar.extensions.iter().any(|known| known == extension)
                    })
                })
            })
            .map_or(Detected::NotInScope, |grammar| {
                Detected::Supported(Arc::clone(grammar), grammar.name.clone())
            })
    }
}

/// Matches a repository-relative path: `*` and `?` stay within one path component, `**`
/// crosses components (`**/` also matches no directory).
pub fn glob_match(pattern: &str, path: &str) -> bool {
    // Remembers the (pattern suffix, path suffix) pairs already known not to match, so each
    // pair is tried once: backtracking over several `*` stays polynomial instead of exponential
    // (`*a*a*a…*b` against `aaa…`).
    fn matches(pattern: &[char], path: &[char], failed: &mut HashSet<(usize, usize)>) -> bool {
        let key = (pattern.len(), path.len());
        if failed.contains(&key) {
            return false;
        }
        let found = match pattern {
            [] => path.is_empty(),
            ['*', '*', '/', rest @ ..] => (0..=path.len())
                .filter(|&index| index == 0 || path[index - 1] == '/')
                .any(|index| matches(rest, &path[index..], failed)),
            ['*', '*', rest @ ..] => {
                (0..=path.len()).any(|index| matches(rest, &path[index..], failed))
            }
            ['*', rest @ ..] => (0..=path.len())
                .take_while(|&index| index == 0 || path[index - 1] != '/')
                .any(|index| matches(rest, &path[index..], failed)),
            ['?', rest @ ..] => {
                matches!(path, [first, ..] if *first != '/') && matches(rest, &path[1..], failed)
            }
            [first, rest @ ..] => path.first() == Some(first) && matches(rest, &path[1..], failed),
        };
        if !found {
            failed.insert(key);
        }
        found
    }
    // Chars, not bytes, so `?` consumes one character of a non-ASCII name.
    let pattern: Vec<char> = pattern.chars().collect();
    let path: Vec<char> = path.chars().collect();
    matches(&pattern, &path, &mut HashSet::new())
}

#[derive(Debug)]
pub enum ParseError {
    GrammarLoad(tree_sitter::LanguageError),
    NoTree,
    Syntax,
    Timeout,
    /// The grammar's scanner could not keep its state (a YAML file nested too deep).
    TooDeep,
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GrammarLoad(error) => write!(formatter, "failed to load grammar: {error}"),
            Self::NoTree => formatter.write_str("parser returned no tree"),
            Self::Syntax => formatter.write_str("source contains syntax errors"),
            Self::Timeout => formatter.write_str("parse did not finish before its deadline"),
            Self::TooDeep => formatter.write_str("source is nested too deep for the grammar"),
        }
    }
}

impl std::error::Error for ParseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::GrammarLoad(error) => Some(error),
            Self::NoTree | Self::Syntax | Self::Timeout | Self::TooDeep => None,
        }
    }
}

/// A tree, unless a scanner state was cut while it was parsed: the scanner then lost the levels
/// that did not fit, so the tree is not trusted.
fn checked(tree: Option<tree_sitter::Tree>) -> Result<tree_sitter::Tree, ParseError> {
    if grammar::yaml::take_truncated() {
        return Err(ParseError::TooDeep);
    }
    tree.ok_or(ParseError::NoTree)
}

pub fn parse(language: Language, source: &str) -> Result<tree_sitter::Tree, ParseError> {
    let tree = parse_partial(language, source)?;
    if tree.root_node().has_error() {
        return Err(ParseError::Syntax);
    }
    Ok(tree)
}

/// Like [`parse`], but keeps a tree that contains syntax errors so the rest can still be used.
pub fn parse_partial(language: Language, source: &str) -> Result<tree_sitter::Tree, ParseError> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&language.ts())
        .map_err(ParseError::GrammarLoad)?;
    grammar::yaml::take_truncated();
    checked(parser.parse(source, None))
}

/// Parses with a fresh parser (a cancelled one would resume its old parse).
pub(crate) fn parse_with_stop(
    grammar: &Grammar,
    source: &str,
    mut should_stop: impl FnMut() -> bool,
) -> Result<tree_sitter::Tree, ParseError> {
    // Run::load reports grammars that fail to load before anything is parsed.
    let language = grammar.language().map_err(|_| ParseError::NoTree)?;
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(language)
        .map_err(ParseError::GrammarLoad)?;
    let bytes = source.as_bytes();
    let mut progress = |_: &tree_sitter::ParseState| {
        if should_stop() {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    grammar::yaml::take_truncated();
    checked(parser.parse_with_options(
        &mut |index, _| bytes.get(index..).unwrap_or_default(),
        None,
        Some(tree_sitter::ParseOptions::new().progress_callback(&mut progress)),
    ))
}

/// Like [`parse_partial`] for any grammar, cancelled with [`ParseError::Timeout`] after `limit`.
pub fn parse_with_deadline(
    grammar: &Grammar,
    source: &str,
    limit: Duration,
) -> Result<tree_sitter::Tree, ParseError> {
    // An overflowing deadline means none.
    let deadline = Instant::now().checked_add(limit);
    parse_until(grammar, source, || {
        deadline.is_some_and(|deadline| Instant::now() >= deadline)
    })
}

fn parse_until(
    grammar: &Grammar,
    source: &str,
    mut passed: impl FnMut() -> bool,
) -> Result<tree_sitter::Tree, ParseError> {
    // Progress is only checked every 100 operations, so a small file could outrun a zero limit.
    if passed() {
        return Err(ParseError::Timeout);
    }
    match parse_with_stop(grammar, source, &mut passed) {
        Err(ParseError::NoTree) if passed() => Err(ParseError::Timeout),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Grammar, Language, ParseError, glob_match, parse_until, parse_with_deadline,
        parse_with_stop,
    };
    use std::time::Duration;

    fn label(detected: super::Detected) -> String {
        match detected {
            super::Detected::Supported(grammar, dialect) => format!("{}/{dialect}", grammar.name()),
            super::Detected::UnsupportedDialect(dialect) => format!("unsupported {dialect}"),
            super::Detected::NotInScope => "not in scope".to_owned(),
            super::Detected::NeedsContent => "needs content".to_owned(),
        }
    }

    #[test]
    fn shell_extensions_and_shebangs_choose_the_bash_grammar_or_an_unsupported_dialect() {
        let languages = super::Languages::default();
        let path = |name: &str| label(languages.detect_path(std::path::Path::new(name)));
        assert_eq!(path("a.bash"), "bash/bash");
        assert_eq!(path("a.dash"), "bash/dash-parsed-as-bash");
        for dialect in ["zsh", "ksh", "fish", "csh", "tcsh"] {
            assert_eq!(
                path(&format!("a.{dialect}")),
                format!("unsupported {dialect}")
            );
        }
        assert_eq!(path("a.sh"), "needs content");
        let content = |name: &str, line: &str| {
            label(languages.detect_content(std::path::Path::new(name), line))
        };
        assert_eq!(content("a.sh", "echo hi"), "bash/bash-assumed");
        assert_eq!(content("x", "echo hi"), "not in scope");
        assert_eq!(path("a.txt"), "not in scope");
        assert_eq!(content("a.txt", "echo hi"), "not in scope");
        assert_eq!(content("x", "#!/bin/dash"), "bash/dash-parsed-as-bash");
        assert_eq!(content("x", "#!/bin/ash"), "bash/ash-parsed-as-bash");
        assert_eq!(content("x", "#!/bin/busybox sh"), "bash/ash-parsed-as-bash");
        assert_eq!(
            content("x", "#!/bin/busybox ash"),
            "bash/ash-parsed-as-bash"
        );
        assert_eq!(
            content("x", "#!/bin/busybox bash"),
            "bash/ash-parsed-as-bash"
        );
        assert_eq!(
            content("x", "#!/usr/bin/env -S busybox awk -f"),
            "not in scope"
        );
        assert_eq!(content("x", "#!/bin/busybox"), "not in scope");
        assert_eq!(
            content("x", "#!/bin/busybox-1.36 sh"),
            "bash/ash-parsed-as-bash"
        );
        assert_eq!(content("x", "#!/usr/bin/env -S bash -e"), "bash/bash");
        assert_eq!(content("x", "#!/usr/bin/env FOO=1 bash"), "bash/bash");
        assert_eq!(
            content("x", "#!/usr/bin/env -S -u BASH_ENV bash"),
            "bash/bash"
        );
        assert_eq!(
            content("x", "#!/usr/bin/env --unset BASH_ENV bash"),
            "bash/bash"
        );
        assert_eq!(content("x", "#!/usr/bin/env -C /tmp bash"), "bash/bash");
        assert_eq!(
            content("x", "#!/usr/bin/env --chdir /tmp bash"),
            "bash/bash"
        );
        assert_eq!(
            content("x", "#!/usr/bin/env -u FOO sh"),
            "bash/sh-parsed-as-bash"
        );
        assert_eq!(
            content("x", "#!/usr/bin/env -P /usr/local/bin bash"),
            "bash/bash"
        );
        assert_eq!(content("x", "#!/usr/bin/env -u"), "not in scope");
        for dialect in ["zsh", "ksh", "mksh", "fish", "csh", "tcsh"] {
            assert_eq!(
                content("script.sh", &format!("#!/usr/bin/env {dialect}")),
                format!("unsupported {dialect}")
            );
            assert_eq!(
                content("x", &format!("#!/bin/{dialect}")),
                format!("unsupported {dialect}")
            );
        }
        for bash in ["bash5", "bash-5.2"] {
            assert_eq!(
                content("a.sh", &format!("#!/usr/bin/env {bash}")),
                "bash/bash"
            );
            assert_eq!(content("x", &format!("#!/opt/bin/{bash}")), "bash/bash");
        }
        assert_eq!(content("x", "#!/bin/ksh93"), "unsupported ksh");
        assert_eq!(content("a.sh", "#! "), "bash/bash-assumed");
        assert_eq!(content("x", "#!"), "not in scope");
        for directory in ["#!/", "#!/usr/bin/ bash"] {
            assert_eq!(content("a.sh", directory), "bash/bash-assumed");
            assert_eq!(content("x", directory), "not in scope");
        }
        assert_eq!(content("a.sh", "#!/usr/bin/env bin/"), "unsupported env");
        assert_eq!(
            content("a.sh", "#!/bin/busybox bin/"),
            "unsupported busybox"
        );
        for (line, name) in [
            ("#!/usr/bin/sudo bash", "sudo"),
            ("#!/usr/bin/env python3", "python3"),
            ("#!/bin/busybox awk -f", "awk"),
            ("#!/bin/busybox", "busybox"),
            ("#!/usr/bin/env -S", "env"),
        ] {
            assert_eq!(content("a.sh", line), format!("unsupported {name}"));
            assert_eq!(content("x", line), "not in scope");
        }
        assert_eq!(content("x", "#!/usr/bin/env /bin/bash"), "bash/bash");
        assert_eq!(content("x", "#!/usr/bin/env -S /bin/bash -eu"), "bash/bash");
    }

    #[test]
    fn every_builtin_name_is_a_lang_value() {
        for language in [
            Language::Go,
            Language::Lua,
            Language::Nix,
            Language::Bash,
            Language::Yaml,
            Language::Toml,
            Language::Rust,
        ] {
            let dialect = format!("{}-by-override", language.name());
            assert_eq!(
                Language::from_name(language.name()),
                Some((language, dialect.as_str())),
            );
        }
        assert_eq!(
            Language::from_name("sh"),
            Some((Language::Bash, "sh-parsed-as-bash-by-override"))
        );
    }

    #[test]
    fn a_parse_stopped_by_its_deadline_is_a_timeout_and_a_parse_without_a_tree_is_not() {
        let go = Grammar::builtin(Language::Go);
        let source = format!("package p\n{}", "var x = 1\n".repeat(2000));
        // Not passed before the parse, passed at the first progress check.
        let mut calls = 0;
        let stopped = parse_until(&go, &source, || {
            calls += 1;
            calls > 1
        });
        assert!(matches!(stopped, Err(ParseError::Timeout)), "{stopped:?}");
        let missing = Grammar::external(crate::grammar::Definition {
            name: "missing".to_owned(),
            source: crate::grammar::ExternalSource::Path("/nonexistent".into()),
            symbol: "tree_sitter_missing".to_owned(),
            unit_kinds: Vec::new(),
            function_kinds: Vec::new(),
            value_kinds: Vec::new(),
            attribute_kinds: Vec::new(),
            comment_kinds: Vec::new(),
            directives: Vec::new(),
            references: false,
            extensions: Vec::new(),
            filenames: Vec::new(),
            repo: None,
            cache: None,
        });
        let none = parse_until(&missing, &source, || false);
        assert!(matches!(none, Err(ParseError::NoTree)), "{none:?}");
    }

    #[test]
    fn parse_errors_say_what_failed() {
        use std::error::Error;
        let load = ParseError::GrammarLoad(tree_sitter::LanguageError::Version(1));
        let inner = tree_sitter::LanguageError::Version(1).to_string();
        assert_eq!(load.to_string(), format!("failed to load grammar: {inner}"));
        assert_eq!(load.source().map(ToString::to_string), Some(inner));
        for (error, text) in [
            (ParseError::NoTree, "parser returned no tree"),
            (ParseError::Syntax, "source contains syntax errors"),
            (
                ParseError::Timeout,
                "parse did not finish before its deadline",
            ),
        ] {
            assert_eq!(error.to_string(), text);
            assert!(error.source().is_none(), "{text}");
        }
    }

    #[test]
    fn zero_limit_times_out_before_parsing() {
        let go = Grammar::builtin(Language::Go);
        assert!(matches!(
            parse_with_deadline(&go, "package p\n", Duration::ZERO),
            Err(ParseError::Timeout)
        ));
    }

    #[test]
    fn cancelled_parse_leaves_the_next_parse_correct() {
        let go = Grammar::builtin(Language::Go);
        let long: String = (0..1000)
            .map(|index| format!("func f{index}() int {{ return {index} }}\n"))
            .collect();
        let long = format!("package p\n{long}");
        let mut asked = 0;
        let stopped = parse_with_stop(&go, &long, || {
            asked += 1;
            true
        });
        assert!(matches!(stopped, Err(ParseError::NoTree)));
        assert!(asked > 0, "the progress callback ran");
        let tree = parse_with_deadline(&go, "package q\n\nvar x = 1\n", Duration::MAX).unwrap();
        assert!(!tree.root_node().has_error());
        assert_eq!(tree.root_node().kind(), "source_file");
        assert_eq!(tree.root_node().named_child_count(), 2);
    }

    #[test]
    fn globs_respect_path_components() {
        assert!(glob_match(".mise/tasks/lib/*", ".mise/tasks/lib/render"));
        assert!(!glob_match(
            ".mise/tasks/lib/*",
            ".mise/tasks/lib/sub/render"
        ));
        assert!(glob_match("**/lib/*", ".mise/tasks/lib/render"));
        assert!(glob_match("**/lib/*", "lib/render"));
        assert!(!glob_match("**/lib/*", "xlib/render"));
        assert!(glob_match("scripts/**", "scripts/a/b.sh"));
        assert!(glob_match("?.go", "é.go"));
        assert!(!glob_match("?.go", "éé.go"));
        assert!(glob_match("*é.go", "xé.go"));
        // Polynomial takes milliseconds; exponential would never finish. The bound only has to
        // tell the two apart, with room for a loaded machine and coverage instrumentation.
        let pattern = format!("{}*b", "*a".repeat(30));
        let started = std::time::Instant::now();
        assert!(!glob_match(&pattern, &"a".repeat(200)));
        assert!(glob_match(&pattern, &format!("{}b", "a".repeat(200))));
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
        assert!(glob_match("a?c", "abc") && !glob_match("a?c", "a/c"));
        assert!(!glob_match("*.sh", "dir/a.sh"));
        for literal in ["[ab].go", "{a,b}.go"] {
            assert!(glob_match(literal, literal) && !glob_match(literal, "a.go"));
        }
    }

    fn nested_yaml(depth: usize) -> String {
        let mut source: String = (0..depth)
            .map(|level| format!("{}k{level}:\n", "  ".repeat(level)))
            .collect();
        source.push_str(&format!("{}v: 1\n", "  ".repeat(depth)));
        source
    }

    #[test]
    fn the_bounded_yaml_grammar_matches_tree_sitter_yaml() {
        // csrc/yaml.c copies the grammar's TSLanguage: the copy reads the same tables.
        let upstream = tree_sitter::Language::new(tree_sitter_yaml::LANGUAGE);
        let bounded = Language::Yaml.ts();
        assert_eq!(bounded.abi_version(), upstream.abi_version());
        assert_eq!(bounded.node_kind_count(), upstream.node_kind_count());
        assert_eq!(bounded.parse_state_count(), upstream.parse_state_count());
        assert_eq!(bounded.field_count(), upstream.field_count());
        let source = "a: 1\nlist:\n  - x\n  - {k: [1, 2]}\ntext: |\n  line\n\n  more\n# c\n";
        let sexp = |language: &tree_sitter::Language| {
            let mut parser = tree_sitter::Parser::new();
            parser.set_language(language).unwrap();
            parser.parse(source, None).unwrap().root_node().to_sexp()
        };
        assert_eq!(sexp(&bounded), sexp(&upstream));
    }

    #[test]
    fn the_yaml_limit_counts_block_levels_and_not_flow_levels() {
        let sequence = |depth: usize| format!("{}v\n", "- ".repeat(depth));
        let mixed = |depth: usize| {
            let levels: String = (0..depth)
                .map(|level| format!("{}- k:\n", "    ".repeat(level)))
                .collect();
            format!("{levels}{}v: 1\n", "    ".repeat(depth))
        };
        let flow = |depth: usize| format!("{}v{}\n", "[".repeat(depth), "]".repeat(depth));
        for (name, source, fits) in [
            ("sequence", sequence(253), true),
            ("sequence", sequence(254), false),
            ("mixed", mixed(126), true),
            ("mixed", mixed(127), false),
            ("flow", flow(2_000), true),
        ] {
            let grammar = Grammar::builtin(Language::Yaml);
            for parsed in [
                super::parse_partial(Language::Yaml, &source),
                parse_with_deadline(&grammar, &source, Duration::from_secs(60)),
            ] {
                match parsed {
                    Ok(tree) => assert!(fits && !tree.root_node().has_error(), "{name}"),
                    Err(error) => assert!(!fits && matches!(error, ParseError::TooDeep), "{name}"),
                }
            }
        }
    }

    #[test]
    fn yaml_nested_too_deep_for_the_scanner_is_refused_without_aborting() {
        // Issue #28: a mapping nested 253 deep (254 scanner levels with its value) outgrows the
        // parser's buffer, which aborted the process. Each parse path refuses the file instead.
        let grammar = Grammar::builtin(Language::Yaml);
        let shallow = nested_yaml(252);
        assert!(
            !super::parse(Language::Yaml, &shallow)
                .unwrap()
                .root_node()
                .has_error()
        );
        assert!(parse_with_deadline(&grammar, &shallow, Duration::from_secs(60)).is_ok());
        for depth in [253, 254, 300, 2_000] {
            let deep = nested_yaml(depth);
            assert!(
                matches!(
                    super::parse_partial(Language::Yaml, &deep),
                    Err(ParseError::TooDeep)
                ),
                "{depth}"
            );
            assert!(
                matches!(
                    parse_with_deadline(&grammar, &deep, Duration::from_secs(60)),
                    Err(ParseError::TooDeep)
                ),
                "{depth}"
            );
        }
        // The refusal does not carry over to the next parse on the thread.
        assert!(super::parse_partial(Language::Yaml, &shallow).is_ok());
        assert_eq!(
            ParseError::TooDeep.to_string(),
            "source is nested too deep for the grammar"
        );
    }
}
