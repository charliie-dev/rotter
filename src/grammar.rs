//! Grammars and the loader for installed external grammars. Loading reads and verifies the cache
//! (and, for a local source, the source files it hashes) and dlopens a library; fetching and
//! building live in `install.rs` alone.

use crate::Language;
use crate::config::{
    Kind, Meta, Untrusted, check_symbol, lstat, resolve_trusted, resolve_trusted_entered,
    through_repository, user,
};
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// tree-sitter-yaml with its scanner state bounded to the parser's buffer (csrc/yaml.c, issue
/// #28): the unbounded scanner writes past that buffer on a file nested about 250 levels deep,
/// and the runtime then aborts the process.
pub(crate) mod yaml {
    use std::sync::OnceLock;
    use tree_sitter_language::LanguageFn;

    unsafe extern "C" {
        fn rotter_yaml_language(yaml: *const ()) -> *const ();
        fn rotter_yaml_take_truncated() -> std::ffi::c_int;
    }

    /// The bounded language's address: the C side copies the grammar once, before any parse.
    static ADDRESS: OnceLock<usize> = OnceLock::new();

    extern "C" fn language() -> *const () {
        *ADDRESS.get_or_init(|| {
            // SAFETY: tree-sitter-yaml's function returns its static TSLanguage, and the C side
            // copies it into static storage; OnceLock runs this once.
            unsafe { rotter_yaml_language(tree_sitter_yaml::LANGUAGE.into_raw()()) as usize }
        }) as *const ()
    }

    // SAFETY: `language` returns a pointer to a TSLanguage that lives as long as the process.
    pub(crate) const LANGUAGE: LanguageFn = unsafe { LanguageFn::from_raw(language) };

    /// Whether a scanner state was cut on this thread since the last call; clears it.
    pub(crate) fn take_truncated() -> bool {
        // SAFETY: reads and clears a thread-local int.
        unsafe { rotter_yaml_take_truncated() != 0 }
    }
}

/// Libraries this process has loaded, by path and symbol. A library is never unloaded (see
/// `Grammar::open`), and `rotter mcp` builds new grammars per call: without this a call would
/// open again each external library it uses and leak one more handle. A library's file name
/// carries its grammar's identity, so the same path is the same grammar.
static LOADED: OnceLock<Mutex<HashMap<(PathBuf, String), tree_sitter::Language>>> = OnceLock::new();

/// Where an external grammar's C sources come from: `rotter parser install` builds from them, and
/// a local path is also read, to hash its sources, whenever its library is looked up.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ExternalSource {
    Git {
        url: String,
        revision: String,
        /// Grammar directory inside the checkout; None is the checkout root.
        location: Option<String>,
    },
    /// Absolute directory holding parser.c (relative config values are already resolved).
    Path(PathBuf),
}

enum Source {
    Builtin(tree_sitter::Language),
    External {
        source: ExternalSource,
        symbol: String,
    },
}

/// Constructing a Grammar never loads a library; [`Grammar::language`] does so on first use.
pub struct Grammar {
    pub(crate) name: String,
    /// Set for builtins so language-specific rules (shebangs, Rust doc styles) keep working.
    pub(crate) builtin: Option<Language>,
    source: Source,
    ts: OnceLock<Result<tree_sitter::Language, String>>,
    pub(crate) unit_kinds: Vec<String>,
    pub(crate) function_kinds: Vec<String>,
    pub(crate) value_kinds: Vec<String>,
    pub(crate) attribute_kinds: Vec<String>,
    pub(crate) comment_kinds: Vec<String>,
    /// (prefix, label) pairs for externals; builtins use their own rules.
    pub(crate) directives: Vec<(String, String)>,
    /// Whether units using a changed unit's name are added.
    pub(crate) references: bool,
    pub(crate) extensions: Vec<String>,
    pub(crate) filenames: Vec<String>,
    /// Canonical top level of the analysed repository; a cache inside it is refused.
    repo: Option<PathBuf>,
    /// The cache base (`Sources::cache`) installed libraries are looked up under.
    cache: Option<PathBuf>,
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

/// Everything an external definition declares, already validated by the config loader.
pub(crate) struct Definition {
    pub name: String,
    pub source: ExternalSource,
    pub symbol: String,
    pub unit_kinds: Vec<String>,
    pub function_kinds: Vec<String>,
    pub value_kinds: Vec<String>,
    pub attribute_kinds: Vec<String>,
    pub comment_kinds: Vec<String>,
    pub directives: Vec<(String, String)>,
    pub references: bool,
    pub extensions: Vec<String>,
    pub filenames: Vec<String>,
    pub repo: Option<PathBuf>,
    pub cache: Option<PathBuf>,
}

impl Grammar {
    pub fn builtin(language: Language) -> Self {
        Self {
            name: language.name().to_owned(),
            builtin: Some(language),
            source: Source::Builtin(language.ts()),
            ts: OnceLock::new(),
            unit_kinds: strings(language.unit_kinds()),
            function_kinds: strings(language.function_kinds()),
            value_kinds: strings(language.function_value_kinds()),
            attribute_kinds: strings(language.attribute_kinds()),
            comment_kinds: strings(&["comment", "line_comment", "block_comment"]),
            directives: Vec::new(),
            references: !matches!(language, Language::Yaml | Language::Toml),
            extensions: Vec::new(),
            filenames: Vec::new(),
            repo: None,
            cache: None,
        }
    }

    pub(crate) fn external(definition: Definition) -> Self {
        Self {
            name: definition.name,
            builtin: None,
            source: Source::External {
                source: definition.source,
                symbol: definition.symbol,
            },
            ts: OnceLock::new(),
            unit_kinds: definition.unit_kinds,
            function_kinds: definition.function_kinds,
            value_kinds: definition.value_kinds,
            attribute_kinds: definition.attribute_kinds,
            comment_kinds: definition.comment_kinds,
            directives: definition.directives,
            references: definition.references,
            extensions: definition.extensions,
            filenames: definition.filenames,
            repo: definition.repo,
            cache: definition.cache,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where an external grammar is built from and its exported function; None for builtins.
    pub fn external_source(&self) -> Option<(&ExternalSource, &str)> {
        match &self.source {
            Source::Builtin(_) => None,
            Source::External { source, symbol } => Some((source, symbol)),
        }
    }

    pub(crate) fn cache(&self) -> Option<&Path> {
        self.cache.as_deref()
    }

    /// Loaded on first call; the error explains what the user can do.
    pub fn language(&self) -> Result<&tree_sitter::Language, String> {
        self.ts
            .get_or_init(|| match &self.source {
                Source::Builtin(language) => Ok(language.clone()),
                Source::External { symbol, source } => self
                    .load(symbol)
                    .map_err(|why| format!("{why}; {}", self.install_hint(source))),
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    fn install_hint(&self, source: &ExternalSource) -> String {
        match source {
            // The library is found by its source's contents, so a local source that cannot be
            // used hides even an installed one, and installing again would fail the same way.
            ExternalSource::Path(dir) if read_inputs(dir).is_err() => format!(
                "the local source {} of {} cannot be used to find its installed library: fix or \
                 restore it (`rotter parser install {}` needs it too; installing needs user \
                 approval)",
                dir.display(),
                self.name,
                self.name
            ),
            _ => format!(
                "ask the user to run `rotter parser install {}`; installing needs user approval",
                self.name
            ),
        }
    }

    /// The verified path of this external grammar's installed library (nothing is loaded).
    pub(crate) fn library(&self) -> Result<PathBuf, String> {
        let Source::External { source, symbol } = &self.source else {
            return Err(format!("{} is a builtin language", self.name));
        };
        let file = library_file(&self.name, &key(source, symbol)?);
        let parsers = parsers_dir(self.cache.as_deref(), self.repo.as_deref())?;
        let path = parsers.join(file);
        let meta = lstat(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        if meta.kind != Kind::File || meta.uid != user() || meta.mode & 0o022 != 0 {
            return Err(format!(
                "{} is not a regular file owned by you and unwritable by others",
                path.display()
            ));
        }
        Ok(path)
    }

    fn load(&self, symbol: &str) -> Result<tree_sitter::Language, String> {
        let path = self.library()?;
        check_symbol(symbol)?;
        let mut loaded = LOADED
            .get_or_init(Mutex::default)
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let key = (path, symbol.to_owned());
        if let Some(language) = loaded.get(&key) {
            return Ok(language.clone());
        }
        let language = Self::open(&key.0, symbol)?;
        loaded.insert(key, language.clone());
        Ok(language)
    }

    fn open(path: &Path, symbol: &str) -> Result<tree_sitter::Language, String> {
        // SAFETY: the library was built by `rotter parser install` from sources the user enabled,
        // and every directory from / to it is checked; its constructors run here (documented).
        let library = unsafe { libloading::Library::new(path) }
            .map_err(|error| format!("cannot load {}: {error}", path.display()))?;
        // SAFETY: tree-sitter grammars export `const TSLanguage *tree_sitter_<name>(void)`.
        let raw = unsafe {
            let function = library
                .get::<unsafe extern "C" fn() -> *const tree_sitter::ffi::TSLanguage>(symbol)
                .map_err(|error| format!("{} has no {symbol}: {error}", path.display()))?;
            function()
        };
        if raw.is_null() {
            return Err(format!(
                "{symbol} in {} returned no grammar",
                path.display()
            ));
        }
        // Leaked only now: a failure above closes it; the Language pointing into it stays valid.
        std::mem::forget(library);
        // SAFETY: a non-null TSLanguage from the grammar; its ABI is checked by set_language.
        Ok(unsafe { tree_sitter::Language::from_raw(raw) })
    }
}

#[cfg(target_os = "macos")]
const LIBRARY_EXTENSION: &str = "dylib";
#[cfg(not(target_os = "macos"))]
const LIBRARY_EXTENSION: &str = "so";

/// The file name carries the grammar's identity.
pub(crate) fn library_file(name: &str, key: &str) -> String {
    format!("{name}-{key}.{LIBRARY_EXTENSION}")
}

/// Library file names and recorded fingerprints hold this hash, so its output must not change.
pub(crate) fn fnv1a(parts: &[&[u8]]) -> u64 {
    parts
        .iter()
        .flat_map(|part| part.iter())
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
}

/// `<revision>-<h8>` for git grammars (h8 covers location and symbol); for local grammars the
/// hash of every compile input, read now.
fn key(source: &ExternalSource, symbol: &str) -> Result<String, String> {
    match source {
        ExternalSource::Git {
            revision, location, ..
        } => Ok(git_key(
            revision,
            location.as_deref().unwrap_or_default(),
            symbol,
        )),
        ExternalSource::Path(dir) => read_inputs(dir).map(|inputs| inputs_key(&inputs)),
    }
}

pub(crate) fn git_key(revision: &str, location: &str, symbol: &str) -> String {
    let hash = fnv1a(&[location.as_bytes(), b"\0", symbol.as_bytes()]);
    format!("{revision}-{:08x}", hash >> 32)
}

/// Hash of the compile inputs in their (sorted) order, names and lengths included.
pub(crate) fn inputs_key(inputs: &[(String, Vec<u8>)]) -> String {
    let mut parts: Vec<Vec<u8>> = Vec::new();
    for (name, bytes) in inputs {
        parts.push(name.as_bytes().to_vec());
        parts.push((bytes.len() as u64).to_le_bytes().to_vec());
        parts.push(bytes.clone());
    }
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    format!("{:016x}", fnv1a(&parts))
}

pub(crate) fn private_dir(path: &Path) -> Result<(), String> {
    private_dir_of(path, user())
}

fn private_dir_of(path: &Path, user: u32) -> Result<(), String> {
    let meta = lstat(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if meta.kind != Kind::Dir || meta.uid != user || meta.mode & 0o7777 != 0o700 {
        return Err(format!(
            "{} must be a directory owned by you with mode 0700",
            path.display()
        ));
    }
    Ok(())
}

/// The cache base (`Sources::cache`) through [`resolve_trusted`]: free of symlinks, but possibly
/// still a firmlink or letter-case spelling, so compare it with a repository by identity
/// ([`through_repository`]), never by prefix.
pub(crate) fn trusted_cache_base(base: Option<&Path>) -> Result<PathBuf, String> {
    cache_base_entered(base).map(|(resolved, _)| resolved)
}

fn cache_base_entered(base: Option<&Path>) -> Result<(PathBuf, Vec<PathBuf>), String> {
    let base = base.ok_or("no cache location (HOME and XDG_CACHE_HOME are unset or relative)")?;
    resolve_trusted_entered(base, user(), &lstat).map_err(|error| match error {
        Untrusted::Missing => format!("{} does not exist", base.display()),
        Untrusted::Refused(why) => format!("cache {} refused: {why}", base.display()),
    })
}

/// Refused when `repo` is on the way to `parsers/` or is `parsers/` itself, as the repository
/// would choose which libraries are loaded.
fn parsers_dir(cache: Option<&Path>, repo: Option<&Path>) -> Result<PathBuf, String> {
    let (base, mut entered) = cache_base_entered(cache)?;
    let rotter = base.join("rotter");
    private_dir(&rotter)?;
    let parsers = rotter.join("parsers");
    private_dir(&parsers)?;
    entered.extend([rotter, parsers.clone()]);
    if let Some(repo) = repo
        && through_repository(&entered, repo)
    {
        return Err(format!(
            "parsers {} are inside the repository {} or reached through it",
            parsers.display(),
            repo.display()
        ));
    }
    Ok(parsers)
}

#[cfg(target_os = "macos")]
pub(crate) const O_NOFOLLOW: i32 = 0x0100;
#[cfg(target_os = "macos")]
const O_NONBLOCK: i32 = 0x0004;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) const O_NOFOLLOW: i32 = 0o400000;
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub(crate) const O_NOFOLLOW: i32 = 0o100000;
#[cfg(target_os = "linux")]
const O_NONBLOCK: i32 = 0o4000;
pub(crate) const OPEN_FLAGS: i32 = O_NOFOLLOW | O_NONBLOCK;
// ponytail: flag values per target without a libc dependency; add a target's values to port.
#[cfg(not(any(
    target_os = "macos",
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
)))]
compile_error!("O_NOFOLLOW/O_NONBLOCK values are not known for this target");

/// Opens `path` for reading only if lstat shows a regular file; the open never follows a final
/// symlink or blocks on a FIFO, and the descriptor is checked again. None when it is missing.
pub(crate) fn open_regular(path: &Path) -> Result<Option<fs::File>, String> {
    let fail = |error: std::io::Error| format!("cannot read {}: {error}", path.display());
    let not_regular = || format!("{} is not a regular file", path.display());
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(fail(error)),
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(format!(
                "{} is a symbolic link; rotter does not read or write through links (edit the \
                 link's target yourself, or replace the link with a regular file)",
                path.display()
            ));
        }
        Ok(meta) if !meta.is_file() => return Err(not_regular()),
        Ok(_) => {}
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(OPEN_FLAGS)
        .open(path)
        .map_err(fail)?;
    if !file.metadata().map_err(fail)?.is_file() {
        return Err(not_regular());
    }
    Ok(Some(file))
}

/// Creates `path` with mode 0600; an existing entry, including a symlink, is an error.
pub(crate) fn create_private(path: &Path) -> std::io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(O_NOFOLLOW)
        .open(path)
}

pub(crate) fn trusted_input(meta: Meta, user: u32) -> bool {
    meta.kind == Kind::File && (meta.uid == user || meta.uid == 0) && meta.mode & 0o022 == 0
}

/// Reads `name` in `dir`: the directory goes through [`resolve_trusted`], the file is opened by
/// the returned path without following a symlink or blocking on a FIFO, and the open descriptor
/// must pass [`trusted_input`]; the bytes come from that descriptor.
fn read_input(dir: &Path, name: &str) -> Result<Vec<u8>, String> {
    let dir = match resolve_trusted(dir, user(), &lstat) {
        Ok(dir) => dir,
        Err(Untrusted::Missing) => return Err(format!("{} does not exist", dir.display())),
        Err(Untrusted::Refused(why)) => return Err(format!("source refused: {why}")),
    };
    let path = dir.join(name);
    let fail = |error: std::io::Error| format!("{}: {error}", path.display());
    let mut file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(OPEN_FLAGS)
        .open(&path)
        .map_err(fail)?;
    let meta = file.metadata().map_err(fail)?;
    let kind = if meta.is_file() {
        Kind::File
    } else {
        Kind::Other
    };
    if !trusted_input(
        Meta {
            kind,
            uid: meta.uid(),
            mode: meta.mode(),
        },
        user(),
    ) {
        return Err(format!(
            "{} must be a regular file owned by you or root and not writable by others",
            path.display()
        ));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(fail)?;
    Ok(bytes)
}

/// A local grammar's closed list of compile inputs, in sorted order: `parser.c`, `scanner.c`
/// when present and `tree_sitter/*.h`. A C++ scanner is an error.
pub(crate) fn read_inputs(dir: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    if lstat(&dir.join("scanner.cc")).is_ok() {
        return Err(format!("{}: C++ scanners are not supported", dir.display()));
    }
    let mut names = vec!["parser.c".to_owned()];
    if lstat(&dir.join("scanner.c")).is_ok() {
        names.push("scanner.c".to_owned());
    }
    let headers = dir.join("tree_sitter");
    let listed = match resolve_trusted(&headers, user(), &lstat) {
        Ok(resolved) => fs::read_dir(&resolved)
            .map_err(|error| format!("{}: {error}", resolved.display()))?
            .map(|entry| {
                let name = entry.map_err(|error| error.to_string())?.file_name();
                name.into_string()
                    .map_err(|_| format!("{}: non-UTF-8 file name", headers.display()))
            })
            .collect::<Result<Vec<_>, _>>()?,
        Err(Untrusted::Missing) => Vec::new(),
        Err(Untrusted::Refused(why)) => return Err(format!("source refused: {why}")),
    };
    let mut listed: Vec<String> = listed
        .into_iter()
        .filter(|name| name.ends_with(".h"))
        .map(|name| format!("tree_sitter/{name}"))
        .collect();
    listed.sort();
    names.extend(listed);
    names
        .into_iter()
        .map(|name| {
            let (parent, file) = match name.split_once('/') {
                Some((sub, file)) => (dir.join(sub), file),
                None => (dir.to_owned(), name.as_str()),
            };
            let bytes = read_input(&parent, file)?;
            Ok((name, bytes))
        })
        .collect()
}

impl fmt::Debug for Grammar {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Grammar")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// Builtins in `Language` declaration order, so a `Language` indexes them.
const BUILTINS: [Language; 7] = [
    Language::Go,
    Language::Lua,
    Language::Nix,
    Language::Bash,
    Language::Yaml,
    Language::Toml,
    Language::Rust,
];

/// The grammars one run may use: the builtins plus enabled externals in precedence order.
#[derive(Clone, Debug)]
pub struct Languages {
    builtins: Vec<Arc<Grammar>>,
    pub(crate) externals: Vec<Arc<Grammar>>,
}

impl Default for Languages {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl Languages {
    pub fn new(externals: Vec<Arc<Grammar>>) -> Self {
        Self {
            builtins: BUILTINS
                .iter()
                .map(|language| Arc::new(Grammar::builtin(*language)))
                .collect(),
            externals,
        }
    }

    pub(crate) fn builtin(&self, language: Language) -> Arc<Grammar> {
        Arc::clone(&self.builtins[language as usize])
    }

    /// Resolves a `--lang` or `[overrides]` name to a grammar and its dialect label.
    pub fn by_name(&self, name: &str) -> Option<(Arc<Grammar>, String)> {
        if let Some((language, dialect)) = Language::from_name(name) {
            return Some((self.builtin(language), dialect.to_owned()));
        }
        self.externals
            .iter()
            .find(|grammar| grammar.name == name)
            .map(|grammar| (Arc::clone(grammar), format!("{name}-by-override")))
    }
}

#[cfg(test)]
mod tests {
    use super::{git_key, inputs_key, open_regular, private_dir, private_dir_of, trusted_input};
    use crate::config::{Kind, Meta, user};
    use crate::{Grammar, Language};
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn a_grammar_debugs_as_its_name() {
        let go = Grammar::builtin(Language::Go);
        assert_eq!(format!("{go:?}"), "Grammar { name: \"go\", .. }");
    }

    #[test]
    fn only_a_private_directory_and_a_regular_file_are_accepted() {
        let root = std::env::temp_dir().join(format!("rotter-grammar-open-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(private_dir(&root), Ok(()));
        let file = root.join("file");
        fs::write(&file, "x").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(private_dir(&file).is_err(), "a file with mode 0700");
        let mode = |dir: &std::path::Path, mode| {
            fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap()
        };
        for wrong in [0o755, 0o750, 0o701, 0o1700, 0o770] {
            mode(&root, wrong);
            assert!(private_dir(&root).is_err(), "mode {wrong:o}");
        }
        mode(&root, 0o700);
        assert_eq!(private_dir_of(&root, user()), Ok(()));
        let other = user().wrapping_add(1);
        let error = private_dir_of(&root, other).unwrap_err();
        assert!(error.contains("owned by you"), "another owner: {error}");

        assert!(open_regular(&file).unwrap().is_some());
        assert!(open_regular(&root.join("missing")).unwrap().is_none());
        // Below a file: not missing, an error.
        assert!(open_regular(&file.join("x")).is_err());
        let link = root.join("link");
        symlink(&file, &link).unwrap();
        let error = open_regular(&link).unwrap_err();
        assert!(error.contains("is a symbolic link"), "{error}");
        let socket = root.join("socket");
        let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let error = open_regular(&socket).unwrap_err();
        assert!(error.ends_with("is not a regular file"), "{error}");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn inputs_must_be_regular_owned_and_not_writable_by_others() {
        let meta = |kind, uid, mode| Meta { kind, uid, mode };
        assert!(trusted_input(meta(Kind::File, user(), 0o100644), user()));
        assert!(
            trusted_input(meta(Kind::File, 0, 0o100444), user()),
            "root-owned"
        );
        assert!(!trusted_input(meta(Kind::File, 4242, 0o100644), user()));
        assert!(!trusted_input(meta(Kind::File, user(), 0o100664), user()));
        assert!(!trusted_input(meta(Kind::File, user(), 0o100646), user()));
        assert!(!trusted_input(meta(Kind::Other, user(), 0o010644), user()));
    }

    #[test]
    fn keys_cover_location_symbol_and_every_input() {
        let revision = "a".repeat(40);
        let base = git_key(&revision, "", "tree_sitter_x");
        assert!(
            base.starts_with(&format!("{revision}-")) && base.len() == 49,
            "{base}"
        );
        assert_ne!(base, git_key(&revision, "x", "tree_sitter_x"));
        assert_ne!(base, git_key(&revision, "", "tree_sitter_y"));
        // The separator keeps (location, symbol) pairs apart.
        assert_ne!(git_key(&revision, "a", "b"), git_key(&revision, "ab", ""));
        let inputs = |header: &[u8]| {
            vec![
                ("parser.c".to_owned(), b"int x;".to_vec()),
                ("tree_sitter/parser.h".to_owned(), header.to_vec()),
            ]
        };
        assert_eq!(inputs_key(&inputs(b"h")), inputs_key(&inputs(b"h")));
        assert_ne!(inputs_key(&inputs(b"h")), inputs_key(&inputs(b"h2")));
        assert_eq!(inputs_key(&inputs(b"h")).len(), 16);
        let named = |name: &str| inputs_key(&[(name.to_owned(), b"c".to_vec())]);
        assert_ne!(named("x"), named("y"), "the name of an input");
        let split = |first: &[u8], second: &str| {
            inputs_key(&[
                ("a".to_owned(), first.to_vec()),
                (second.to_owned(), Vec::new()),
            ])
        };
        assert_ne!(
            split(b"bc", "d"),
            split(b"b", "cd"),
            "the length of an input"
        );
    }
}
