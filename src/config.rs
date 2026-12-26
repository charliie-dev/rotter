//! `$XDG_CONFIG_HOME/rotter/config.toml`: parse limit, external languages and overrides.
//!
//! The file is only read from the user's own config directory, never from a repository or the
//! working directory, and only when every directory and symlink leading to it is trusted.

use crate::grammar::{Definition, ExternalSource, Grammar};
use crate::{Language, Languages};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub const DEFAULT_PARSE_TIMEOUT: u64 = 60;
const MAX_PARSE_TIMEOUT: u64 = 3600;
const MAX_SYMLINK_HOPS: usize = 40;
const BUILTIN_NAMES: [&str; 8] = ["go", "lua", "nix", "bash", "sh", "yaml", "toml", "rust"];
const BUILTIN_EXTENSIONS: [&str; 15] = [
    "go", "lua", "nix", "rs", "yaml", "yml", "toml", "bash", "sh", "zsh", "ksh", "dash", "fish",
    "csh", "tcsh",
];

pub(crate) fn absolute_var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

pub(crate) fn home() -> Option<PathBuf> {
    absolute_var("HOME")
}

/// Every directory one run takes from its environment, and PATH: on the hook path this is the
/// only source of them (no function below it reads the environment). The binary builds it with
/// [`Sources::from_env`] or, for hosts whose project configuration can set the hook's
/// environment, [`Sources::injectable`]; the host's `injectable` flag alone chooses, and nothing
/// in the environment or a file does.
#[derive(Clone, Debug)]
pub struct Sources {
    pub(crate) home: Option<PathBuf>,
    /// The base of `rotter/config.toml` (`$XDG_CONFIG_HOME`).
    pub(crate) config: Option<PathBuf>,
    /// The base of `rotter/parsers` (`$XDG_CACHE_HOME`).
    pub(crate) cache: Option<PathBuf>,
    /// rotter's own state directory.
    pub(crate) state: Option<PathBuf>,
    /// The temp root private scratch directories are made in.
    pub(crate) temp: PathBuf,
    pub(crate) path: Option<OsString>,
    /// Absolute host directory variables (`CLAUDE_CONFIG_DIR`, `GROK_HOME`, …).
    pub(crate) vars: Vec<(&'static str, PathBuf)>,
}

impl Sources {
    /// The process environment, absolute values only: `$XDG_*` first, then `$HOME/...`;
    /// `$ROTTER_STATE_DIR` before `$XDG_STATE_HOME/rotter`.
    pub fn from_env() -> Self {
        let home = home();
        let under = |dir: &str| home.as_ref().map(|home| home.join(dir));
        Self {
            config: absolute_var("XDG_CONFIG_HOME").or_else(|| under(".config")),
            cache: absolute_var("XDG_CACHE_HOME").or_else(|| under(".cache")),
            state: absolute_var("ROTTER_STATE_DIR").or_else(|| {
                absolute_var("XDG_STATE_HOME")
                    .or_else(|| under(".local/state"))
                    .map(|base| base.join("rotter"))
            }),
            temp: std::env::temp_dir(),
            path: std::env::var_os("PATH"),
            vars: crate::hosts::HOSTS
                .iter()
                .filter_map(|host| {
                    let name = host.dir_var?;
                    Some((name, absolute_var(name)?))
                })
                .collect(),
            home,
        }
    }

    /// For hosts whose project configuration reaches the hook's environment: HOME from the
    /// password database (an absolute `pw_dir`, else none), the XDG defaults under it, `/tmp` as
    /// the temp root, and no host directory variables; HOME, XDG_*, ROTTER_* and TMPDIR from the
    /// process are ignored. PATH is still read: the git resolution filters it.
    pub fn injectable() -> Self {
        Self::injectable_at(passwd_home())
    }

    fn injectable_at(home: Option<PathBuf>) -> Self {
        let under = |dir: &str| home.as_ref().map(|home| home.join(dir));
        Self {
            config: under(".config"),
            cache: under(".cache"),
            state: under(".local/state/rotter"),
            temp: PathBuf::from("/tmp"),
            path: std::env::var_os("PATH"),
            vars: Vec::new(),
            home,
        }
    }

    pub fn for_host(host: &crate::hosts::Host) -> Self {
        if host.injectable {
            Self::injectable()
        } else {
            Self::from_env()
        }
    }

    pub(crate) fn var(&self, name: &str) -> Option<&Path> {
        self.vars
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, path)| path.as_path())
    }
}

pub fn location(sources: &Sources) -> Option<PathBuf> {
    sources
        .config
        .as_ref()
        .map(|base| base.join("rotter").join("config.toml"))
}

#[derive(Clone, Debug)]
pub struct Config {
    pub parse_timeout_seconds: u64,
    /// Enabled external grammars in precedence order.
    pub externals: Vec<Arc<Grammar>>,
    /// `[overrides]` glob and language name, in file order.
    pub overrides: Vec<(String, String)>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            parse_timeout_seconds: DEFAULT_PARSE_TIMEOUT,
            externals: Vec::new(),
            overrides: Vec::new(),
        }
    }
}

impl Config {
    pub fn parse_timeout(&self) -> Duration {
        Duration::from_secs(self.parse_timeout_seconds)
    }

    pub fn languages(&self) -> Languages {
        Languages::new(self.externals.clone())
    }

    /// `[overrides]` as `Options.languages` entries; names were checked when parsing.
    pub fn override_languages(&self, grammars: &Languages) -> Vec<(String, Arc<Grammar>, String)> {
        self.overrides
            .iter()
            .filter_map(|(pattern, name)| {
                let (grammar, dialect) = grammars.by_name(name)?;
                Some((pattern.clone(), grammar, dialect))
            })
            .collect()
    }
}

/// A usable config (the default when there is none) and why the file was not used, if it wasn't.
#[derive(Debug, Default)]
pub struct Loaded {
    pub config: Config,
    pub note: Option<String>,
}

impl Loaded {
    fn off(note: String) -> Self {
        Self {
            config: Config::default(),
            note: Some(format!("{note}; external languages disabled")),
        }
    }
}

/// Loads the config for a run in `repo` (None: no repository comparison). `Err` is an invalid
/// or unreadable config; a missing file gives the defaults and an untrusted one the defaults with
/// a note.
pub fn load(repo: Option<&Path>, sources: &Sources) -> Result<Loaded, String> {
    let Some(path) = location(sources) else {
        return Ok(Loaded::off(
            "no config location (HOME and XDG_CONFIG_HOME are unset or relative)".to_owned(),
        ));
    };
    let (resolved, entered) = match trusted_file_entered(&path, user(), &lstat) {
        Ok(found) => found,
        Err(Untrusted::Missing) => return Ok(Loaded::default()),
        // No file at all: nothing is disabled, so an untrusted ancestor is not worth a note.
        Err(Untrusted::Refused(_))
            if fs::symlink_metadata(&path)
                .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound) =>
        {
            return Ok(Loaded::default());
        }
        Err(Untrusted::Refused(why)) => {
            return Ok(Loaded::off(format!(
                "config {} refused: {why}",
                path.display()
            )));
        }
    };
    if let Some(repo) = repo
        && through_repository(&entered, repo)
    {
        return Ok(Loaded::off(format!(
            "config {} is inside the repository {} or reached through it; it is off for this \
             repository",
            path.display(),
            repo.display()
        )));
    }
    let text = fs::read_to_string(&resolved)
        .map_err(|error| format!("cannot read {}: {error}", resolved.display()))?;
    // Relative paths are relative to the config directory the user knows, not to wherever a
    // linked config file (e.g. one in /nix/store) really lives.
    let base = path.parent().unwrap_or(Path::new("/"));
    let repo = repo.map(|repo| fs::canonicalize(repo).unwrap_or_else(|_| repo.to_owned()));
    let config = parse_in(&text, base, repo.as_deref(), sources.cache.as_deref())
        .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(Loaded { config, note: None })
}

/// Whether a path was reached through `repo`: one of the directories [`resolve_trusted_entered`]
/// entered on the way to it is `repo` itself, compared by `(st_dev, st_ino)` so that any
/// spelling counts (a link from outside, a firmlink such as /System/Volumes/Data on macOS, a
/// letter-case variant). A walk into the repository enters its root before anything inside it.
/// Whoever controls that directory chooses where the path leads. A directory or `repo` that
/// cannot be stat'ed counts as the repository.
pub(crate) fn through_repository(entered: &[PathBuf], repo: &Path) -> bool {
    let identity = |path: &Path| fs::metadata(path).map(|meta| (meta.dev(), meta.ino()));
    let repo = identity(repo);
    entered.iter().any(|dir| match (identity(dir), &repo) {
        (Ok(dir), Ok(repo)) => dir == *repo,
        _ => true,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    parse_timeout_seconds: Option<u64>,
    #[serde(default)]
    languages: Vec<String>,
    #[serde(default)]
    language: BTreeMap<String, toml::Spanned<RawLanguage>>,
    #[serde(default)]
    overrides: BTreeMap<String, toml::Spanned<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLanguage {
    url: Option<String>,
    revision: Option<String>,
    location: Option<String>,
    path: Option<String>,
    symbol: String,
    #[serde(default)]
    extensions: Vec<String>,
    #[serde(default)]
    filenames: Vec<String>,
    units: Vec<String>,
    #[serde(default)]
    functions: Vec<String>,
    #[serde(default)]
    function_values: Vec<String>,
    #[serde(default)]
    attributes: Vec<String>,
    #[serde(default = "default_comments")]
    comments: Vec<String>,
    /// Comment prefix → directive label.
    #[serde(default)]
    directives: BTreeMap<String, String>,
    #[serde(default = "default_references")]
    references: bool,
}

fn default_comments() -> Vec<String> {
    vec!["comment".to_owned()]
}

fn default_references() -> bool {
    true
}

fn is_identifier(text: &str) -> bool {
    text.starts_with(|first: char| first.is_ascii_lowercase())
        && text
            .chars()
            .all(|next| next.is_ascii_lowercase() || next.is_ascii_digit() || next == '_')
}

pub(crate) fn check_name(name: &str) -> Result<(), String> {
    if !is_identifier(name) {
        return Err(format!(
            "language name {name:?} must match ^[a-z][a-z0-9_]*$"
        ));
    }
    if BUILTIN_NAMES.contains(&name) {
        return Err(format!("language name {name:?} is a builtin language"));
    }
    Ok(())
}

pub(crate) fn check_url(url: &str) -> Result<(), String> {
    if url.starts_with('-')
        || !url.starts_with("https://")
        || url
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return Err(format!(
            "url {url:?} must start with https:// and contain no whitespace or control characters"
        ));
    }
    Ok(())
}

pub(crate) fn check_revision(revision: &str) -> Result<(), String> {
    if revision.len() != 40
        || !revision
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(format!(
            "revision {revision:?} must be a full 40-character lowercase commit id"
        ));
    }
    Ok(())
}

pub(crate) fn check_symbol(symbol: &str) -> Result<(), String> {
    let rest = symbol.strip_prefix("tree_sitter_").unwrap_or_default();
    if rest.is_empty()
        || !rest
            .chars()
            .all(|next| next.is_ascii_lowercase() || next.is_ascii_digit() || next == '_')
        || symbol.contains("_external_scanner_")
    {
        return Err(format!(
            "symbol {symbol:?} must match ^tree_sitter_[a-z0-9_]+$ and not name a scanner function"
        ));
    }
    Ok(())
}

pub(crate) fn check_location(location: &str) -> Result<(), String> {
    if location.contains('\0')
        || location
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(format!(
            "location {location:?} must be a relative path of plain directory names"
        ));
    }
    Ok(())
}

fn check_extension(extension: &str) -> Result<(), String> {
    if extension.is_empty() || extension.contains(['/', '\0']) {
        return Err(format!(
            "extension {extension:?} must be non-empty without / or NUL"
        ));
    }
    if BUILTIN_EXTENSIONS.contains(&extension) {
        return Err(format!(
            "extension {extension:?} belongs to a builtin language"
        ));
    }
    Ok(())
}

fn check_filename(pattern: &str) -> Result<(), String> {
    if pattern.contains(['/', '\0'])
        || pattern.contains("**")
        || pattern.chars().all(|character| "*?".contains(character))
    {
        return Err(format!(
            "filename {pattern:?} must be a base name or base-name glob with a literal character, \
             without /, NUL or **"
        ));
    }
    Ok(())
}

/// Registry entries: git grammars pinned by commit; `languages = [..]` enables them.
const REGISTRY: &str = include_str!("registry.toml");

fn registry() -> BTreeMap<String, RawLanguage> {
    toml::from_str(REGISTRY).expect("the bundled registry is valid")
}

pub fn registry_names() -> Vec<String> {
    registry().into_keys().collect()
}

/// Relative `path` values resolve against `base`.
#[cfg(test)]
pub(crate) fn parse(text: &str, base: &Path) -> Result<Config, String> {
    parse_in(text, base, None, None)
}

/// [`parse`] for a run in the canonical repository `repo` (a cache inside it is refused), with
/// installed grammars looked up under the cache base `cache`.
fn parse_in(
    text: &str,
    base: &Path,
    repo: Option<&Path>,
    cache: Option<&Path>,
) -> Result<Config, String> {
    let raw: RawConfig = toml::from_str(text).map_err(|error| error.to_string())?;
    let parse_timeout_seconds = raw.parse_timeout_seconds.unwrap_or(DEFAULT_PARSE_TIMEOUT);
    if !(1..=MAX_PARSE_TIMEOUT).contains(&parse_timeout_seconds) {
        return Err(format!(
            "parse_timeout_seconds must be between 1 and {MAX_PARSE_TIMEOUT}, not {parse_timeout_seconds}"
        ));
    }
    let mut tables: Vec<_> = raw.language.into_iter().collect();
    tables.sort_by_key(|(_, table)| table.span().start);
    // Config tables in file order, then enabled registry entries in `languages` order.
    let mut definitions: Vec<(String, String, RawLanguage)> = tables
        .into_iter()
        .map(|(name, table)| (format!("[language.{name}]"), name, table.into_inner()))
        .collect();
    let mut registry = registry();
    for name in raw.languages {
        if definitions.iter().any(|(_, known, _)| *known == name) {
            return Err(format!(
                "languages: {name:?} is enabled twice or also defined as [language.{name}]"
            ));
        }
        let entry = registry.remove(&name).ok_or_else(|| {
            format!(
                "languages: {name:?} is not in the registry (available: {})",
                registry_names().join(", ")
            )
        })?;
        definitions.push((format!("languages: {name}"), name, entry));
    }
    let mut externals: Vec<Arc<Grammar>> = Vec::new();
    for (context, name, table) in definitions {
        let mut grammar =
            definition(&name, table, base).map_err(|error| format!("{context}: {error}"))?;
        grammar.repo = repo.map(Path::to_owned);
        grammar.cache = cache.map(Path::to_owned);
        for other in &externals {
            if let Some(extension) = grammar
                .extensions
                .iter()
                .find(|extension| other.extensions.contains(extension))
            {
                return Err(format!(
                    "extension {extension:?} is claimed by both {} and {name}",
                    other.name
                ));
            }
            if let Some(pattern) = grammar
                .filenames
                .iter()
                .find(|pattern| other.filenames.contains(pattern))
            {
                return Err(format!(
                    "filename {pattern:?} is claimed by both {} and {name}",
                    other.name
                ));
            }
        }
        externals.push(Arc::new(Grammar::external(grammar)));
    }
    let mut overrides: Vec<_> = raw.overrides.into_iter().collect();
    overrides.sort_by_key(|(_, name)| name.span().start);
    let overrides = overrides
        .into_iter()
        .map(|(pattern, name)| {
            let name = name.into_inner();
            let known = Language::from_name(&name).is_some()
                || externals.iter().any(|grammar| grammar.name == name);
            if pattern.is_empty() || !known {
                return Err(format!(
                    "[overrides]: {pattern:?} = {name:?} needs a glob and a builtin or enabled language"
                ));
            }
            Ok((pattern, name))
        })
        .collect::<Result<_, _>>()?;
    Ok(Config {
        parse_timeout_seconds,
        externals,
        overrides,
    })
}

fn definition(name: &str, raw: RawLanguage, base: &Path) -> Result<Definition, String> {
    check_name(name)?;
    let source = match (raw.path, raw.url) {
        (Some(path), None) if raw.revision.is_none() && raw.location.is_none() => {
            if path.is_empty() || path.contains('\0') {
                return Err(format!("path {path:?} must be a non-empty path"));
            }
            ExternalSource::Path(base.join(path))
        }
        (None, Some(url)) => {
            check_url(&url)?;
            let revision = raw.revision.ok_or("url needs a revision")?;
            check_revision(&revision)?;
            if let Some(location) = &raw.location {
                check_location(location)?;
            }
            ExternalSource::Git {
                url,
                revision,
                location: raw.location,
            }
        }
        _ => {
            return Err(
                "set either path, or url with revision (and optionally location)".to_owned(),
            );
        }
    };
    check_symbol(&raw.symbol)?;
    for extension in &raw.extensions {
        check_extension(extension)?;
    }
    for pattern in &raw.filenames {
        check_filename(pattern)?;
    }
    if raw.units.is_empty() {
        return Err("units must list at least one node kind".to_owned());
    }
    let kinds = [
        &raw.units,
        &raw.functions,
        &raw.function_values,
        &raw.attributes,
        &raw.comments,
    ];
    if kinds
        .iter()
        .flat_map(|kinds| kinds.iter())
        .any(String::is_empty)
    {
        return Err("node kinds must not be empty".to_owned());
    }
    if let Some((prefix, label)) = raw
        .directives
        .iter()
        .find(|(prefix, label)| prefix.is_empty() || !is_identifier(label))
    {
        return Err(format!(
            "directive {prefix:?} = {label:?} needs a prefix and a label matching ^[a-z][a-z0-9_]*$"
        ));
    }
    Ok(Definition {
        name: name.to_owned(),
        source,
        symbol: raw.symbol,
        unit_kinds: raw.units,
        function_kinds: raw.functions,
        value_kinds: raw.function_values,
        attribute_kinds: raw.attributes,
        comment_kinds: raw.comments,
        directives: raw.directives.into_iter().collect(),
        references: raw.references,
        extensions: raw.extensions,
        filenames: raw.filenames,
        repo: None,
        cache: None,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    File,
    Dir,
    Symlink,
    Other,
}

/// What the trust checks read from `lstat`; tests inject owners and modes through this.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Meta {
    pub kind: Kind,
    pub uid: u32,
    pub mode: u32,
}

impl Meta {
    pub(crate) fn of(meta: &fs::Metadata) -> Self {
        let kind = meta.file_type();
        Meta {
            kind: if kind.is_symlink() {
                Kind::Symlink
            } else if kind.is_dir() {
                Kind::Dir
            } else if kind.is_file() {
                Kind::File
            } else {
                Kind::Other
            },
            uid: meta.uid(),
            mode: meta.mode(),
        }
    }
}

pub(crate) fn lstat(path: &Path) -> io::Result<Meta> {
    fs::symlink_metadata(path).map(|meta| Meta::of(&meta))
}

/// `struct passwd` from `<pwd.h>`; only `dir` is read, the other fields fix the layout.
#[repr(C)]
#[allow(dead_code)]
struct Passwd {
    name: *mut std::ffi::c_char,
    passwd: *mut std::ffi::c_char,
    uid: u32,
    gid: u32,
    #[cfg(target_os = "macos")]
    change: i64,
    #[cfg(target_os = "macos")]
    class: *mut std::ffi::c_char,
    gecos: *mut std::ffi::c_char,
    dir: *mut std::ffi::c_char,
    shell: *mut std::ffi::c_char,
    #[cfg(target_os = "macos")]
    expire: i64,
}
// ponytail: struct passwd laid out per OS without a libc dependency, like O_NOFOLLOW in grammar.rs.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
compile_error!("struct passwd is not known for this target");

unsafe extern "C" {
    safe fn geteuid() -> u32;
    fn getpwuid_r(
        uid: u32,
        pwd: *mut Passwd,
        buf: *mut std::ffi::c_char,
        len: usize,
        result: *mut *mut Passwd,
    ) -> i32;
}

pub(crate) fn user() -> u32 {
    geteuid()
}

/// The effective user's home from the password database (`getpwuid_r`), never `$HOME`; None
/// when there is no entry or `pw_dir` is not absolute.
fn passwd_home() -> Option<PathBuf> {
    home_from(getpwuid_dir)
}

const ERANGE: i32 = 34;

/// The home from `lookup` (a [`getpwuid_dir`]), asked with a 16 KiB buffer that doubles while the
/// entry does not fit (ERANGE), up to 1 MiB; only an absolute directory counts. A fixed number
/// of tries, so no change to the sizes can make it loop forever.
fn home_from(mut lookup: impl FnMut(usize) -> Result<Option<Vec<u8>>, i32>) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    for shift in 14..=20 {
        match lookup(1 << shift) {
            Err(ERANGE) => {}
            Err(_) => return None,
            Ok(dir) => {
                let dir = PathBuf::from(OsStr::from_bytes(&dir?));
                return dir.is_absolute().then_some(dir);
            }
        }
    }
    None
}

/// One `getpwuid_r` call for the effective user with a `size`-byte buffer: its error code, or
/// the entry's `pw_dir` (None without an entry or a directory).
fn getpwuid_dir(size: usize) -> Result<Option<Vec<u8>>, i32> {
    let mut buffer = vec![0 as std::ffi::c_char; size];
    // SAFETY: all-null pointers and zero integers are a valid `struct passwd`.
    let mut entry: Passwd = unsafe { std::mem::zeroed() };
    let mut result: *mut Passwd = std::ptr::null_mut();
    // SAFETY: the buffer and its length match, and the pointers live across the call.
    let code = unsafe {
        getpwuid_r(
            user(),
            &mut entry,
            buffer.as_mut_ptr(),
            buffer.len(),
            &mut result,
        )
    };
    match code {
        0 => {}
        code => return Err(code),
    }
    // Without an entry `result` stays null, whatever the call left in `entry`.
    if result.is_null() {
        return Ok(None);
    }
    Ok(std::ptr::NonNull::new(entry.dir).map(|dir| {
        // SAFETY: with an entry, a non-null pw_dir is a NUL-terminated string inside `buffer`.
        unsafe { std::ffi::CStr::from_ptr(dir.as_ptr()) }
            .to_bytes()
            .to_vec()
    }))
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Untrusted {
    /// A component does not exist (every component before it was trusted).
    Missing,
    Refused(String),
}

/// StrictModes: owned by the user or root, and not writable by others unless root-owned sticky.
fn safe_dir(meta: Meta, user: u32) -> bool {
    (meta.uid == user || meta.uid == 0)
        && (meta.mode & 0o022 == 0 || (meta.uid == 0 && meta.mode & 0o1000 != 0))
}

/// Resolves an absolute path one component at a time from `/`, following symlinks itself. Every
/// directory traversed (including symlink targets and the final component when it is a directory)
/// must pass [`safe_dir`], and every symlink followed must be owned by the user or root. The
/// result contains no symlinks; callers use only it afterwards. `user` is normally [`user()`]
/// and `lstat` [`lstat()`]; tests inject owners and modes.
pub(crate) fn resolve_trusted(
    path: &Path,
    user: u32,
    lstat: &dyn Fn(&Path) -> io::Result<Meta>,
) -> Result<PathBuf, Untrusted> {
    resolve_trusted_entered(path, user, lstat).map(|(resolved, _)| resolved)
}

/// [`resolve_trusted`], with every directory it entered below `/`, in order: the directories
/// on `path` and on every link target it followed, each without links.
pub(crate) fn resolve_trusted_entered(
    path: &Path,
    user: u32,
    lstat: &dyn Fn(&Path) -> io::Result<Meta>,
) -> Result<(PathBuf, Vec<PathBuf>), Untrusted> {
    let refuse = |at: &Path, why: &str| Untrusted::Refused(format!("{}: {why}", at.display()));
    if !path.is_absolute() {
        return Err(refuse(path, "not an absolute path"));
    }
    let stat = |at: &Path| {
        lstat(at).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => Untrusted::Missing,
            _ => refuse(at, &error.to_string()),
        })
    };
    let check_dir = |at: &Path, meta: Meta| {
        if safe_dir(meta, user) {
            Ok(())
        } else {
            Err(refuse(
                at,
                "directory is owned by another user or writable by other users",
            ))
        }
    };
    // Components still to resolve, next one last; ".." (never a normal name) means the parent.
    let mut pending: Vec<OsString> = Vec::new();
    let mut resolved = PathBuf::from("/");
    let push = |pending: &mut Vec<OsString>, target: &Path| {
        for component in target.components().rev() {
            match component {
                Component::Normal(name) => pending.push(name.to_owned()),
                Component::ParentDir => pending.push("..".into()),
                Component::RootDir | Component::CurDir | Component::Prefix(_) => {}
            }
        }
    };
    check_dir(&resolved, stat(&resolved)?)?;
    push(&mut pending, path);
    let mut entered = Vec::new();
    let mut hops = 0;
    while let Some(name) = pending.pop() {
        if name == ".." {
            // The prefix is already resolved and checked, so popping it is exact.
            resolved.pop();
            continue;
        }
        let next = resolved.join(&name);
        let meta = stat(&next)?;
        match meta.kind {
            Kind::Symlink => {
                hops += 1;
                if hops > MAX_SYMLINK_HOPS {
                    return Err(refuse(path, "too many symbolic links"));
                }
                if meta.uid != user && meta.uid != 0 {
                    return Err(refuse(&next, "symbolic link owned by another user"));
                }
                let target =
                    fs::read_link(&next).map_err(|error| refuse(&next, &error.to_string()))?;
                if target.is_absolute() {
                    resolved = PathBuf::from("/");
                }
                // A relative target resolves against the directory holding the link.
                push(&mut pending, &target);
            }
            Kind::Dir => {
                check_dir(&next, meta)?;
                entered.push(next.clone());
                resolved = next;
            }
            _ if pending.is_empty() => resolved = next,
            _ => return Err(refuse(&next, "not a directory")),
        }
    }
    Ok((resolved, entered))
}

/// [`resolve_trusted`], then the file itself: regular, owned by the user or root, not writable by
/// group or others.
pub(crate) fn trusted_file(
    path: &Path,
    user: u32,
    lstat: &dyn Fn(&Path) -> io::Result<Meta>,
) -> Result<PathBuf, Untrusted> {
    trusted_file_entered(path, user, lstat).map(|(resolved, _)| resolved)
}

pub(crate) fn trusted_file_entered(
    path: &Path,
    user: u32,
    lstat: &dyn Fn(&Path) -> io::Result<Meta>,
) -> Result<(PathBuf, Vec<PathBuf>), Untrusted> {
    let (resolved, entered) = resolve_trusted_entered(path, user, lstat)?;
    let meta = lstat(&resolved)
        .map_err(|error| Untrusted::Refused(format!("{}: {error}", resolved.display())))?;
    if meta.kind != Kind::File {
        return Err(Untrusted::Refused(format!(
            "{} is not a regular file",
            resolved.display()
        )));
    }
    if (meta.uid != user && meta.uid != 0) || meta.mode & 0o022 != 0 {
        return Err(Untrusted::Refused(format!(
            "{} is owned by another user or writable by other users",
            resolved.display()
        )));
    }
    Ok((resolved, entered))
}

#[cfg(test)]
mod tests {
    use super::{
        ERANGE, Kind, Meta, Untrusted, home_from, lstat, parse, passwd_home, resolve_trusted,
        resolve_trusted_entered, through_repository, trusted_file, user,
    };
    use crate::Detected;
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn scripted(
        answer: impl Fn(usize) -> Result<Option<Vec<u8>>, i32>,
    ) -> (Option<PathBuf>, Vec<usize>) {
        let mut sizes = Vec::new();
        let home = home_from(|size| {
            sizes.push(size);
            answer(size)
        });
        (home, sizes)
    }

    #[test]
    fn the_password_database_buffer_doubles_on_erange_up_to_one_mib() {
        let home = |dir: &str| Ok(Some(dir.as_bytes().to_vec()));
        let (found, sizes) = scripted(|size| {
            if size < 1 << 16 {
                Err(ERANGE)
            } else {
                home("/home/u")
            }
        });
        assert_eq!(found, Some(PathBuf::from("/home/u")));
        assert_eq!(sizes, [1 << 14, 1 << 15, 1 << 16]);
        let (found, sizes) = scripted(|_| Err(ERANGE));
        assert_eq!(found, None);
        assert_eq!(
            sizes,
            [
                1 << 14,
                1 << 15,
                1 << 16,
                1 << 17,
                1 << 18,
                1 << 19,
                1 << 20
            ]
        );
        for answer in [Err(5), Ok(None), home("home/u"), home("")] {
            let (found, sizes) = scripted(|_| answer.clone());
            assert_eq!(found, None, "{answer:?}");
            assert_eq!(sizes, [1 << 14], "{answer:?}");
        }
    }

    #[test]
    fn injectable_sources_have_no_state_without_a_home() {
        let sources = super::Sources::injectable_at(None);
        assert_eq!((sources.home, sources.state), (None, None));
    }

    #[test]
    fn the_password_database_gives_the_test_user_an_absolute_home() {
        let home = passwd_home().expect("the user running the tests has a passwd entry");
        assert!(home.is_absolute(), "{}", home.display());
    }

    const LUA2: &str = r#"
[language.lua2]
path = "lua-src"
symbol = "tree_sitter_lua"
extensions = ["lua2"]
units = ["function_declaration"]
"#;

    fn temp() -> PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rotter-config-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        fs::canonicalize(path).unwrap()
    }

    fn language(body: &str) -> String {
        format!("[language.x]\nsymbol = \"tree_sitter_x\"\nunits = [\"a\"]\n{body}\n")
    }

    const CHILD: &str = "ROTTER_TEST_SOURCES_CHILD";

    /// `Sources::injectable` in a child test process whose environment names other directories
    /// for every variable it must ignore. Only paths are computed: nothing is read or written.
    #[test]
    fn injectable_sources_ignore_the_environment() {
        let evil = "/nonexistent/rotter-evil";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "config::tests::injectable_sources_ignore_the_environment",
                    "--test-threads=1",
                ])
                .env(CHILD, "1")
                .env("HOME", evil)
                .env("XDG_CONFIG_HOME", format!("{evil}/config"))
                .env("XDG_CACHE_HOME", format!("{evil}/cache"))
                .env("XDG_STATE_HOME", format!("{evil}/state"))
                .env("ROTTER_STATE_DIR", format!("{evil}/rotter-state"))
                .env("TMPDIR", format!("{evil}/tmp"))
                .env("CLAUDE_CONFIG_DIR", format!("{evil}/claude"))
                .env("GROK_HOME", format!("{evil}/grok"))
                .env("CODEX_HOME", format!("{evil}/codex"))
                .env("COPILOT_HOME", format!("{evil}/copilot"))
                .env("PI_CODING_AGENT_DIR", format!("{evil}/pi"))
                .env("OPENCODE_CONFIG_DIR", format!("{evil}/opencode"))
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(
                String::from_utf8_lossy(&output.stdout).contains("1 passed"),
                "{output:?}"
            );
            return;
        }
        let injectable = super::Sources::injectable();
        let home = injectable.home.clone().expect("a password database home");
        assert!(home.is_absolute() && !home.starts_with(evil), "{home:?}");
        assert_eq!(injectable.config, Some(home.join(".config")));
        assert_eq!(injectable.cache, Some(home.join(".cache")));
        assert_eq!(injectable.state, Some(home.join(".local/state/rotter")));
        assert_eq!(injectable.temp, Path::new("/tmp"));
        assert!(injectable.vars.is_empty());
        assert_eq!(
            injectable.path,
            std::env::var_os("PATH"),
            "PATH is filtered later"
        );
        // Control: the environment really names the other directories.
        let from_env = super::Sources::from_env();
        assert_eq!(from_env.home.as_deref(), Some(Path::new(evil)));
        assert_eq!(
            from_env.config,
            Some(PathBuf::from(format!("{evil}/config")))
        );
        assert_eq!(from_env.cache, Some(PathBuf::from(format!("{evil}/cache"))));
        assert_eq!(
            from_env.state,
            Some(PathBuf::from(format!("{evil}/rotter-state")))
        );
        assert_eq!(from_env.temp, PathBuf::from(format!("{evil}/tmp")));
        assert_eq!(
            from_env.var("GROK_HOME"),
            Some(Path::new("/nonexistent/rotter-evil/grok"))
        );
        // The flag of the host chooses: only pi, letta and opencode ignore the environment.
        let places = |from: &super::Sources| {
            let bases = [&from.config, &from.cache, &from.state, &from.home].map(Clone::clone);
            (bases, from.temp.clone(), from.vars.clone())
        };
        for host in crate::hosts::HOSTS {
            let expected = match host.id {
                "pi" | "letta" | "opencode" => &injectable,
                _ => &from_env,
            };
            let sources = super::Sources::for_host(host);
            assert!(places(&sources) == places(expected), "{}", host.id);
        }
    }

    #[test]
    fn valid_config_keeps_file_order_and_resolves_paths() {
        let config = parse(
            &format!(
                "parse_timeout_seconds = 5\n{LUA2}\n[language.alpha]\nurl = \"https://example.invalid/g.git\"\n\
                 revision = \"{}\"\nlocation = \"sub/dir\"\nsymbol = \"tree_sitter_alpha\"\n\
                 units = [\"x\"]\n[overrides]\n\"z/*\" = \"lua2\"\n\"a/*\" = \"sh\"\n",
                "0".repeat(40)
            ),
            Path::new("/cfg"),
        )
        .unwrap();
        assert_eq!(config.parse_timeout_seconds, 5);
        let names: Vec<&str> = config.externals.iter().map(|g| g.name()).collect();
        assert_eq!(names, ["lua2", "alpha"]);
        assert!(config.externals[0].references);
        let off = parse(
            &language("path = \"p\"\nreferences = false"),
            Path::new("/"),
        )
        .unwrap();
        assert!(!off.externals[0].references);
        assert_eq!(
            config.overrides,
            [("z/*".into(), "lua2".into()), ("a/*".into(), "sh".into())]
        );
        match config.externals[0].external_source() {
            Some((crate::ExternalSource::Path(path), "tree_sitter_lua")) => {
                assert_eq!(path, Path::new("/cfg/lua-src"));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(parse("", Path::new("/")).unwrap().parse_timeout_seconds, 60);
    }

    #[test]
    fn invalid_values_and_unknown_keys_are_errors() {
        let revision = format!("revision = \"{}\"", "a".repeat(40));
        let git = |url: &str| language(&format!("url = \"{url}\"\n{revision}"));
        let cases = [
            "parse_timeout_seconds = 0".to_owned(),
            "parse_timeout_seconds = -1".to_owned(),
            "parse_timeout_seconds = 3601".to_owned(),
            "parse_timeout_seconds = \"60\"".to_owned(),
            "parse_timeout_seconds = 1.5".to_owned(),
            "unknown = 1".to_owned(),
            language("path = \"p\"\nunknown = 1"),
            "languages = [\"nope\"]".to_owned(),
            "languages = [\"python\", \"python\"]".to_owned(),
            format!(
                "languages = [\"python\"]\n{}",
                LUA2.replace("lua2]", "python]")
            ),
            LUA2.replace("lua2]", "\"../x\"]"),
            LUA2.replace("lua2]", "-x]"),
            LUA2.replace("lua2]", "go]"),
            LUA2.replace("lua2]", "sh]"),
            git("-x"),
            git("--upload-pack=x"),
            git("ext::sh -c x"),
            git("http://example.invalid/g"),
            git("https://example.invalid/a b"),
            git("https://example.invalid/a\\u00a0b"),
            git("https://example.invalid/a\\u0001b"),
            language(&format!(
                "url = \"https://e.invalid\"\nrevision = \"{}\"",
                "a".repeat(39)
            )),
            language("url = \"https://e.invalid\""),
            language(&format!(
                "url = \"https://e.invalid\"\nrevision = \"{}\"",
                "A".repeat(40)
            )),
            language(&format!(
                "url = \"https://e.invalid\"\nrevision = \"{}\"",
                "g".repeat(40)
            )),
            language(&format!(
                "url = \"https://e.invalid\"\n{revision}\nlocation = \"/abs\""
            )),
            language(&format!(
                "url = \"https://e.invalid\"\n{revision}\nlocation = \"a/../b\""
            )),
            language(&format!(
                "url = \"https://e.invalid\"\n{revision}\npath = \"p\""
            )),
            language("path = \"p\"\nrevision = \"x\""),
            LUA2.replace("tree_sitter_lua", "tree_sitter_a b"),
            LUA2.replace("tree_sitter_lua", "tree_sitter_a\\u0000"),
            LUA2.replace("tree_sitter_lua", "tree_sitter_lua_external_scanner_create"),
            LUA2.replace("tree_sitter_lua", "lua"),
            LUA2.replace("\"lua2\"", "\"lua\""),
            LUA2.replace("\"lua2\"", "\"yml\""),
            LUA2.replace("\"lua2\"", "\"a/b\""),
            format!("{LUA2}\n{}", LUA2.replace("lua2]", "lua3]")),
            LUA2.replace("extensions", "filenames = [\"*\"]\nextensions"),
            LUA2.replace("extensions", "filenames = [\"**\"]\nextensions"),
            LUA2.replace("extensions", "filenames = [\"a**b\"]\nextensions"),
            LUA2.replace("extensions", "filenames = [\"*?\"]\nextensions"),
            LUA2.replace("extensions", "filenames = [\"?\"]\nextensions"),
            LUA2.replace("extensions", "filenames = [\"\"]\nextensions"),
            LUA2.replace("extensions", "filenames = [\"a/Dockerfile\"]\nextensions"),
            format!(
                "{}\n{}",
                language("path = \"p\"\nfilenames = [\"Dockerfile.*\"]"),
                language("path = \"p\"\nfilenames = [\"Dockerfile.*\"]").replace("x]", "y]")
            ),
            LUA2.replace("units = [\"function_declaration\"]", "units = []"),
            "[overrides]\n\"*.x\" = \"python\"".to_owned(),
            LUA2.replace("lua2]", "_lua2]"),
            language("path = \"\""),
            language("path = \"p\"\ndirectives = { \"#\" = \"aB\" }"),
            language("path = \"p\"\ndirectives = { \"\" = \"todo\" }"),
        ];
        for case in cases {
            assert!(parse(&case, Path::new("/")).is_err(), "accepted: {case}");
        }
    }

    #[test]
    fn registry_languages_keep_the_order_of_languages() {
        let config = parse(
            &format!("languages = [\"typescript\", \"dockerfile\", \"python\"]\n{LUA2}"),
            Path::new("/"),
        )
        .unwrap();
        let order: Vec<&str> = config.externals.iter().map(|g| g.name()).collect();
        assert_eq!(order, ["lua2", "typescript", "dockerfile", "python"]);
    }

    /// Each fixture is named after the pinned revision and lists the named nodes of its
    /// `src/node-types.json`, so a new pin needs a new list.
    #[test]
    fn registry_node_kinds_exist_in_the_pinned_grammars() {
        let names = super::registry_names();
        let config = parse(&format!("languages = {names:?}\n"), Path::new("/")).unwrap();
        let registry: toml::Table = toml::from_str(super::REGISTRY).unwrap();
        for grammar in &config.externals {
            let name = grammar.name();
            let Some((crate::ExternalSource::Git { revision, .. }, _)) = grammar.external_source()
            else {
                panic!("{name}");
            };
            let list = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/registry")
                .join(format!("{name}-{revision}.kinds"));
            let known = fs::read_to_string(&list).unwrap_or_else(|error| {
                panic!("{}: {error}; make the list for the new pin", list.display())
            });
            let entry = &registry[name];
            let mut kinds = 0;
            for key in [
                "units",
                "functions",
                "function_values",
                "attributes",
                "comments",
            ] {
                let default = toml::Value::Array(Vec::new());
                for kind in entry.get(key).unwrap_or(&default).as_array().unwrap() {
                    let kind = kind.as_str().unwrap();
                    assert!(known.lines().any(|line| line == kind), "{name}: {kind}");
                    kinds += 1;
                }
            }
            assert!(kinds > 0, "{name}");
            assert!(known.lines().any(|line| line == "comment"), "{name}");
        }
    }

    #[test]
    fn registry_entries_are_valid_pinned_git_grammars() {
        let names = super::registry_names();
        assert_eq!(
            names,
            ["dockerfile", "hcl", "javascript", "python", "typescript"]
        );
        let config = parse(&format!("languages = {names:?}\n{LUA2}"), Path::new("/")).unwrap();
        let order: Vec<&str> = config.externals.iter().map(|g| g.name()).collect();
        assert_eq!(
            order,
            [
                "lua2",
                "dockerfile",
                "hcl",
                "javascript",
                "python",
                "typescript"
            ],
            "config tables first, then `languages` order"
        );
        for grammar in &config.externals[1..] {
            match grammar.external_source() {
                Some((crate::ExternalSource::Git { url, revision, .. }, symbol)) => {
                    assert!(url.starts_with("https://github.com/"), "{url}");
                    assert_eq!(revision.len(), 40);
                    assert_eq!(symbol, format!("tree_sitter_{}", grammar.name()));
                }
                other => panic!("{}: {other:?}", grammar.name()),
            }
        }
        match config.externals[5].external_source() {
            Some((crate::ExternalSource::Git { location, .. }, _)) => {
                assert_eq!(location.as_deref(), Some("typescript"));
            }
            other => panic!("{other:?}"),
        }
        let clash = LUA2.replace("\"lua2\"", "\"py\"");
        assert!(
            parse(
                &format!("languages = [\"python\"]\n{clash}"),
                Path::new("/")
            )
            .is_err()
        );
    }

    #[test]
    fn detection_order_builtin_then_filenames_then_extensions() {
        let config = parse(
            r#"
[language.first]
path = "/p"
symbol = "tree_sitter_first"
filenames = ["Dockerfile.*", "Containerfile", "a.go"]
extensions = ["dockerfile", "docker"]
units = ["x"]
[language.second]
path = "/p"
symbol = "tree_sitter_second"
filenames = ["*.dockerfile", "Dockerfile"]
units = ["x"]
"#,
            Path::new("/"),
        )
        .unwrap();
        let languages = config.languages();
        let name = |detected: Detected| match detected {
            Detected::Supported(grammar, _) => grammar.name().to_owned(),
            other => format!("{other:?}"),
        };
        let path = |path: &str| name(languages.detect_path(Path::new(path)));
        assert_eq!(path("Dockerfile.dockerfile"), "first");
        assert_eq!(path("x/Dockerfile.prod"), "first");
        assert_eq!(path("a.docker"), "first", "an external extension");
        assert_eq!(
            path("a.dockerfile"),
            "second",
            "file names before extensions"
        );
        assert_eq!(
            path("a.go"),
            "go",
            "a built-in extension wins over a file name"
        );
        assert_eq!(path("Dockerfile"), "NeedsContent");
        let content =
            |path: &str, line: &str| name(languages.detect_content(Path::new(path), line));
        assert_eq!(content("Dockerfile", "FROM x"), "second");
        assert_eq!(content("Containerfile", "FROM x"), "first");
        for no_shell in [
            "#!/usr/bin/env -u",
            "#!/bin/busybox awk -f",
            "#!/bin/busybox",
        ] {
            assert_eq!(content("Dockerfile", no_shell), "second", "{no_shell}");
        }
        assert_eq!(
            content("Dockerfile", "#!/bin/bash"),
            "bash",
            "builtin shebang wins"
        );
        assert_eq!(content("script", "#!/bin/bash"), "bash");
        assert_eq!(content("script", "plain"), "NotInScope");
        let (grammar, dialect) = languages.by_name("second").unwrap();
        assert_eq!(
            (grammar.name(), dialect.as_str()),
            ("second", "second-by-override")
        );
        assert!(languages.by_name("third").is_none());
        assert!(
            grammar
                .language()
                .unwrap_err()
                .contains("rotter parser install second")
        );
    }

    fn real() -> impl Fn(&Path) -> std::io::Result<Meta> {
        |path| lstat(path)
    }

    fn with(overrides: Vec<(PathBuf, u32, u32)>) -> impl Fn(&Path) -> std::io::Result<Meta> {
        move |path| {
            let mut meta = lstat(path)?;
            if let Some((_, uid, mode)) = overrides.iter().find(|(at, _, _)| at == path) {
                meta.uid = *uid;
                meta.mode = *mode;
            }
            Ok(meta)
        }
    }

    #[test]
    fn resolver_follows_relative_dot_dot_links_physically() {
        let root = temp();
        fs::create_dir_all(root.join("cfg")).unwrap();
        fs::create_dir_all(root.join("x")).unwrap();
        fs::create_dir_all(root.join("real")).unwrap();
        fs::write(root.join("real/config.toml"), "").unwrap();
        symlink("../x/../real/config.toml", root.join("cfg/config.toml")).unwrap();
        fs::create_dir_all(root.join("deep/dir")).unwrap();
        fs::write(root.join("deep/config.toml"), "").unwrap();
        symlink("../deep/dir", root.join("cfg/hop")).unwrap();
        assert_eq!(
            resolve_trusted(&root.join("cfg/hop/../config.toml"), user(), &real()).unwrap(),
            root.join("deep/config.toml"),
            "a `..` after a link goes up from the directory entered, not from the text"
        );
        let resolved = trusted_file(&root.join("cfg/config.toml"), user(), &real()).unwrap();
        assert_eq!(resolved, root.join("real/config.toml"));
        let dotted = root.join("cfg/./../real/config.toml");
        assert_eq!(
            resolve_trusted(&dotted, user(), &real()).unwrap(),
            root.join("real/config.toml")
        );
        assert_eq!(
            resolve_trusted(&root.join("cfg/missing"), user(), &real()),
            Err(Untrusted::Missing)
        );
        symlink("loop", root.join("loop")).unwrap();
        assert!(matches!(
            resolve_trusted(&root.join("loop"), user(), &real()),
            Err(Untrusted::Refused(why)) if why.contains("too many")
        ));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn resolver_refuses_other_users_link_in_sticky_directory() {
        let root = temp();
        fs::create_dir_all(root.join("sticky")).unwrap();
        fs::create_dir_all(root.join("safe")).unwrap();
        fs::write(root.join("safe/payload.toml"), "").unwrap();
        symlink(root.join("safe/payload.toml"), root.join("sticky/link")).unwrap();
        symlink(root.join("sticky/link"), root.join("config.toml")).unwrap();
        let sticky = (root.join("sticky"), 0, 0o41777);
        let refused = with(vec![
            sticky.clone(),
            (root.join("sticky/link"), 4242, 0o120777),
        ]);
        assert!(matches!(
            trusted_file(&root.join("config.toml"), user(), &refused),
            Err(Untrusted::Refused(why)) if why.contains("symbolic link owned by another user")
        ));
        let accepted = with(vec![sticky, (root.join("sticky/link"), user(), 0o120777)]);
        assert_eq!(
            trusted_file(&root.join("config.toml"), user(), &accepted).unwrap(),
            root.join("safe/payload.toml")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn resolver_checks_every_directory_on_a_multi_hop_chain() {
        let root = temp();
        fs::create_dir_all(root.join("x/shared")).unwrap();
        fs::create_dir_all(root.join("safe")).unwrap();
        fs::write(root.join("safe/payload.toml"), "").unwrap();
        symlink(
            root.join("safe/payload.toml"),
            root.join("x/shared/current.toml"),
        )
        .unwrap();
        symlink(root.join("x/shared/current.toml"), root.join("config.toml")).unwrap();
        let config = root.join("config.toml");
        fs::set_permissions(root.join("x/shared"), fs::Permissions::from_mode(0o770)).unwrap();
        assert!(matches!(
            trusted_file(&config, user(), &real()),
            Err(Untrusted::Refused(why)) if why.contains("shared")
        ));
        fs::set_permissions(root.join("x/shared"), fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            trusted_file(&config, user(), &real()).unwrap(),
            root.join("safe/payload.toml")
        );

        let unsafe_dir = with(vec![
            (root.join("x/shared"), user(), 0o40775),
            (root.join("safe/payload.toml"), 0, 0o100444),
        ]);
        assert!(matches!(
            trusted_file(&config, user(), &unsafe_dir),
            Err(Untrusted::Refused(_))
        ));
        let others_write = with(vec![(root.join("x/shared"), user(), 0o40703)]);
        assert!(matches!(
            trusted_file(&config, user(), &others_write),
            Err(Untrusted::Refused(why)) if why.contains("shared")
        ));
        let other_owner = with(vec![(root.join("x/shared"), 4242, 0o40755)]);
        assert!(matches!(
            trusted_file(&config, user(), &other_owner),
            Err(Untrusted::Refused(why)) if why.contains("shared")
        ));
        let root_owner = with(vec![(root.join("x/shared"), 0, 0o40755)]);
        assert_eq!(
            trusted_file(&config, user(), &root_owner).unwrap(),
            root.join("safe/payload.toml")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn up_to_forty_links_are_followed_and_a_file_is_never_a_directory() {
        let root = temp();
        fs::write(root.join("file"), "").unwrap();
        // l0 -> l1 -> ... -> l40 -> file: l1 to l40 take 40 hops, l0 one more.
        symlink(root.join("file"), root.join("l40")).unwrap();
        for n in (0..40).rev() {
            symlink(root.join(format!("l{}", n + 1)), root.join(format!("l{n}"))).unwrap();
        }
        assert_eq!(
            resolve_trusted(&root.join("l1"), user(), &real()),
            Ok(root.join("file"))
        );
        assert!(matches!(
            resolve_trusted(&root.join("l0"), user(), &real()),
            Err(Untrusted::Refused(why)) if why.contains("too many symbolic links")
        ));
        let under = root.join("file/x");
        assert_eq!(
            resolve_trusted(&under, user(), &real()),
            Err(Untrusted::Refused(format!(
                "{}: not a directory",
                root.join("file").display()
            )))
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_directory_or_repository_that_cannot_be_stated_counts_as_the_repository() {
        let root = temp();
        let repo = root.join("repo");
        fs::create_dir(&repo).unwrap();
        let outside = vec![root.clone()];
        assert!(!through_repository(&outside, &repo));
        assert!(through_repository(&[root.clone(), repo.clone()], &repo));
        let (_, entered) = resolve_trusted_entered(&repo, user(), &real()).unwrap();
        assert!(!entered.contains(&PathBuf::from("/")));
        assert!(!through_repository(&entered, Path::new("/")));
        assert!(through_repository(&[root.join("gone")], &repo));
        assert!(through_repository(&outside, &root.join("gone")));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn config_file_must_be_regular_and_not_writable_by_others() {
        let root = temp();
        fs::create_dir_all(root.join("store")).unwrap();
        fs::write(root.join("store/payload.toml"), "").unwrap();
        symlink(root.join("store/payload.toml"), root.join("config.toml")).unwrap();
        let config = root.join("config.toml");
        // Like home-manager: a root-owned 0444 file in a root-owned unwritable store directory.
        let store = with(vec![
            (root.join("store"), 0, 0o40555),
            (root.join("store/payload.toml"), 0, 0o100444),
        ]);
        assert!(trusted_file(&config, user(), &store).is_ok());
        let sticky_store = with(vec![
            (root.join("store"), 0, 0o41777),
            (root.join("store/payload.toml"), 0, 0o100444),
        ]);
        assert!(trusted_file(&config, user(), &sticky_store).is_ok());
        let open_store = with(vec![
            (root.join("store"), 0, 0o40777),
            (root.join("store/payload.toml"), 0, 0o100444),
        ]);
        assert!(trusted_file(&config, user(), &open_store).is_err());
        let foreign = with(vec![(root.join("store/payload.toml"), 4242, 0o100444)]);
        assert!(trusted_file(&config, user(), &foreign).is_err());

        let payload = root.join("store/payload.toml");
        fs::set_permissions(&payload, fs::Permissions::from_mode(0o664)).unwrap();
        assert!(matches!(
            trusted_file(&config, user(), &real()),
            Err(Untrusted::Refused(why)) if why.contains("writable")
        ));
        fs::set_permissions(&payload, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(trusted_file(&config, user(), &real()).is_ok());
        assert!(matches!(
            trusted_file(&root.join("store"), user(), &real()),
            Err(Untrusted::Refused(why)) if why.contains("regular")
        ));
        assert!(
            real()(&root).is_ok_and(|meta| meta.kind == Kind::Dir),
            "sanity: lstat sees directories"
        );
        fs::remove_dir_all(root).unwrap();
    }
}
