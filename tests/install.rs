//! `rotter parser install` and the loader, offline: the sources of the tree-sitter-lua 0.5.0 crate
//! serve as a local `path` grammar (lua2); git grammars are exercised through wrapper scripts.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
const EXT: &str = "dylib";
#[cfg(not(target_os = "macos"))]
const EXT: &str = "so";

const REVISION: &str = "0123456789abcdef0123456789abcdef01234567";

fn temp(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "rotter-inst-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    fs::canonicalize(path).unwrap()
}

fn lua_src() -> PathBuf {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--offline", "--format-version", "1"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("CARGO_NET_OFFLINE", "true")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let metadata: Value = serde_json::from_slice(&output.stdout).unwrap();
    let package = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|package| package["name"] == "tree-sitter-lua" && package["version"] == "0.5.0")
        .expect("tree-sitter-lua 0.5.0 in cargo metadata");
    let src = Path::new(package["manifest_path"].as_str().unwrap())
        .parent()
        .unwrap()
        .join("src");
    for file in ["parser.c", "scanner.c", "tree_sitter/parser.h"] {
        assert!(src.join(file).is_file(), "{file}");
    }
    src
}

/// A user-owned copy of the lua sources: 0644 files, 0700 directories.
fn copy_lua(dest: &Path) {
    let src = lua_src();
    fs::create_dir_all(dest.join("tree_sitter")).unwrap();
    for dir in [dest.to_owned(), dest.join("tree_sitter")] {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    }
    for name in ["parser.c", "scanner.c"] {
        fs::copy(src.join(name), dest.join(name)).unwrap();
    }
    for entry in fs::read_dir(src.join("tree_sitter")).unwrap() {
        let entry = entry.unwrap();
        fs::copy(
            entry.path(),
            dest.join("tree_sitter").join(entry.file_name()),
        )
        .unwrap();
    }
    for entry in fs::read_dir(dest)
        .unwrap()
        .chain(fs::read_dir(dest.join("tree_sitter")).unwrap())
    {
        let path = entry.unwrap().path();
        if path.is_file() {
            fs::set_permissions(path, fs::Permissions::from_mode(0o644)).unwrap();
        }
    }
}

fn lua2(path: &Path) -> String {
    format!(
        "[language.lua2]\npath = \"{}\"\nsymbol = \"tree_sitter_lua\"\nextensions = [\"lua2\"]\n\
         units = [\"function_declaration\", \"variable_declaration\", \"assignment_statement\", \"field\"]\n\
         functions = [\"function_declaration\"]\nfunction_values = [\"function_definition\"]\n",
        path.display()
    )
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        // No detached auto-maintenance: it can still be writing a fixture's .git (e.g.
        // objects/maintenance.lock) when a test snapshots it.
        .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn repo(root: &Path, files: &[(&str, &str)]) -> PathBuf {
    let repo = root.join("repo");
    fs::create_dir_all(&repo).unwrap();
    for (path, content) in files {
        fs::write(repo.join(path), content).unwrap();
    }
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "c"]);
    repo
}

/// Under `cargo llvm-cov` the rotter binary needs `LLVM_PROFILE_FILE` to put its profile where
/// the report reads it; a command that clears the environment passes that one variable back.
/// It is unset in ordinary test runs, so the environment under test is unchanged.
fn keep_coverage(command: &mut Command) {
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
}

struct World {
    root: PathBuf,
    config: PathBuf,
    cache: PathBuf,
    env: BTreeMap<String, OsString>,
}

impl World {
    fn new(name: &str) -> Self {
        let root = temp(name);
        let home = root.join("home");
        fs::create_dir_all(&home).unwrap();
        let config = root.join("config");
        let mut env = BTreeMap::new();
        env.insert("PATH".to_owned(), std::env::var_os("PATH").unwrap());
        env.insert("HOME".to_owned(), home.into_os_string());
        env.insert("TMPDIR".to_owned(), std::env::temp_dir().into_os_string());
        env.insert(
            "XDG_CONFIG_HOME".to_owned(),
            config.clone().into_os_string(),
        );
        env.insert(
            "XDG_CACHE_HOME".to_owned(),
            root.join("cache").into_os_string(),
        );
        env.insert("GROK_HOME".to_owned(), root.join("grok").into_os_string());
        Self {
            cache: root.join("cache"),
            root,
            config,
            env,
        }
    }

    fn set(&mut self, key: &str, value: impl Into<OsString>) {
        self.env.insert(key.to_owned(), value.into());
    }

    fn write_config(&self, text: &str) {
        fs::create_dir_all(self.config.join("rotter")).unwrap();
        let path = self.config.join("rotter/config.toml");
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rotter"));
        command
            .args(args)
            .env_clear()
            .envs(&self.env)
            .current_dir(&self.root);
        keep_coverage(&mut command);
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn install_with_umask(&self, umask: &str, names: &[&str]) -> Output {
        let mut command = Command::new("/bin/sh");
        command
            .arg("-c")
            .arg(format!(
                "umask {umask} && exec \"$0\" parser install \"$@\""
            ))
            .arg(env!("CARGO_BIN_EXE_rotter"))
            .args(names)
            .env_clear()
            .envs(&self.env)
            .current_dir(&self.root);
        keep_coverage(&mut command);
        command.output().unwrap()
    }

    fn install(&self, names: &[&str]) -> Output {
        let mut args = vec!["parser", "install"];
        args.extend(names);
        self.run(&args)
    }

    fn parsers(&self) -> PathBuf {
        fs::canonicalize(&self.cache)
            .unwrap()
            .join("rotter/parsers")
    }

    fn listing(&self, dir: &str) -> Vec<String> {
        let dir = fs::canonicalize(&self.cache)
            .unwrap()
            .join("rotter")
            .join(dir);
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn side(&self, repo: &Path, path: &str, extra: &[&str]) -> Value {
        let mut args = vec!["extract", "--full", "-C", repo.to_str().unwrap()];
        args.extend(extra);
        let output = self.run(&args);
        let report: Value =
            serde_json::from_slice(&output.stdout).unwrap_or_else(|_| panic!("{output:?}"));
        report["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|file| file["new_path"] == path)
            .unwrap_or_else(|| panic!("{path} in {report}"))["after"]
            .clone()
    }

    fn status(&self, repo: &Path, path: &str) -> String {
        self.side(repo, path, &[])["status"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn document(output: &Output, schema: &str) -> Value {
    let value: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("{error}: {output:?}"));
    assert_eq!(value["tool"], "rotter", "{value}");
    assert_eq!(value["schema"], schema, "{value}");
    value
}

fn listed<'a>(list: &'a Value, name: &str) -> &'a Value {
    list["parsers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|parser| parser["name"] == name)
        .unwrap_or_else(|| panic!("no {name} in {list}"))
}

fn ok(output: &Output) -> String {
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn mode(path: &Path) -> u32 {
    fs::symlink_metadata(path).unwrap().permissions().mode() & 0o7777
}

fn executable(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn real(name: &str) -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
        .unwrap()
}

fn path_with(dir: &Path) -> OsString {
    let mut entries = vec![dir.to_owned()];
    entries.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
    std::env::join_paths(entries).unwrap()
}

/// FNV-1a 64 over `location \0 symbol`, first 8 hex digits: the documented git key.
fn git_file(name: &str, location: &str, symbol: &str) -> String {
    let hash = [location.as_bytes(), b"\0", symbol.as_bytes()]
        .concat()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    format!("{name}-{REVISION}-{:08x}.{EXT}", hash >> 32)
}

const LUA_FILE: &str = "-- Adds one.\nlocal function inc(x) return x + 1 end\n";

#[test]
fn offline_lua2_install_then_extract() {
    let mut world = World::new("lua2");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.write_config(&lua2(&src));
    let repo = repo(
        &world.root,
        &[("a.lua2", LUA_FILE), ("b.txt", "-- B.\nlocal b = 1\n")],
    );
    world.cache = world.root.join("fresh/cache");
    world.set("XDG_CACHE_HOME", world.cache.clone());
    let readonly = world.root.join("readonly-tmp");
    fs::create_dir_all(&readonly).unwrap();
    fs::set_permissions(&readonly, fs::Permissions::from_mode(0o500)).unwrap();

    for (path, extra) in [("a.lua2", vec![]), ("b.txt", vec!["--lang", "b.txt=lua2"])] {
        let side = world.side(&repo, path, &extra);
        assert_eq!(side["status"], "parser_not_installed", "{side}");
        // The source is fine, only the library is missing: installing is the remedy.
        let detail = side["detail"].as_str().unwrap();
        assert!(
            detail.contains("ask the user to run `rotter parser install lua2`"),
            "{side}"
        );
        assert!(!detail.contains("cannot be used to find"), "{side}");
    }
    assert!(!world.cache.exists(), "extract creates no cache");

    world.set("TMPDIR", readonly.clone());
    let output = world.install_with_umask("002", &["lua2"]);
    ok(&output);
    let installed = document(&output, "rotter.parser_install/1");
    let notes = installed["notes"].as_array().unwrap();
    assert_eq!(notes.len(), 1, "{installed}");
    assert!(
        notes[0].as_str().unwrap().contains("in-process"),
        "trust statement: {installed}"
    );
    world.set("TMPDIR", std::env::temp_dir());
    let fresh = world.root.join("fresh");
    for dir in [
        fresh.clone(),
        world.cache.clone(),
        world.cache.join("rotter"),
        world.cache.join("rotter/parsers"),
        world.cache.join("rotter/build"),
    ] {
        assert_eq!(mode(&dir), 0o700, "{}", dir.display());
    }
    let libraries = world.listing("parsers");
    assert_eq!(libraries.len(), 1, "{libraries:?}");
    assert!(libraries[0].starts_with("lua2-") && libraries[0].ends_with(EXT));
    assert_eq!(mode(&world.parsers().join(&libraries[0])), 0o700);
    assert!(world.listing("build").is_empty(), "staging removed");

    let side = world.side(&repo, "a.lua2", &[]);
    assert_eq!(side["status"], "ok", "{side}");
    let unit = &side["units"][0];
    assert_eq!(unit["kind"], "function_declaration");
    assert_eq!(unit["comments"][0]["relation"], "leading");
    assert_eq!(unit["comments"][0]["text"], "-- Adds one.");
    let side = world.side(&repo, "b.txt", &["--lang", "b.txt=lua2"]);
    assert_eq!(side["units"][0]["comments"][0]["text"], "-- B.", "{side}");
    assert_eq!(
        installed["parsers"],
        serde_json::json!([{ "name": "lua2", "result": "installed",
            "path": world.parsers().join(&libraries[0]).display().to_string(),
            "detail": null }])
    );
    let output = world.run(&["parser", "list"]);
    ok(&output);
    let list = document(&output, "rotter.parsers/1");
    assert_eq!(
        *listed(&list, "lua2"),
        serde_json::json!({ "name": "lua2", "enabled": true, "installed": true,
            "path": world.parsers().join(&libraries[0]).display().to_string(),
            "source": src.display().to_string(), "detail": null })
    );
    let python = listed(&list, "python");
    assert_eq!(
        (&python["enabled"], &python["installed"]),
        (&false.into(), &false.into())
    );

    // Without its source the installed library cannot be found; installing again would not help.
    let moved = world.root.join("lua-src-moved");
    fs::rename(&src, &moved).unwrap();
    let side = world.side(&repo, "a.lua2", &[]);
    let detail = side["detail"].as_str().unwrap();
    assert!(detail.contains("cannot be used to find"), "{side}");
    assert!(!detail.contains("ask the user to run"), "{side}");
    fs::rename(&moved, &src).unwrap();
    assert_eq!(world.side(&repo, "a.lua2", &[])["status"], "ok");
}

#[test]
fn partial_install_prints_what_was_installed_and_fails() {
    let world = World::new("partial");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    // The second grammar's local path does not exist, and its name carries an ESC. The third one is
    // usable, but it comes after the failure.
    let gone = world.root.join("gone\u{1b}]52;c;aGk=\u{7}");
    world.write_config(&format!(
        "{}{}{}",
        lua2(&src),
        lua2(&gone)
            .replace("lua2", "lua3")
            .replace("\u{1b}", "\\u001b")
            .replace('\u{7}', "\\u0007"),
        lua2(&src).replace("lua2", "lua4")
    ));
    let output = world.install(&["lua2", "lua3", "lua4"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let done = document(&output, "rotter.parser_install/1");
    let parsers = done["parsers"].as_array().unwrap();
    assert_eq!(parsers.len(), 3, "{done}");
    assert_eq!(
        parsers[2],
        serde_json::json!({ "name": "lua4", "result": "skipped", "path": null, "detail": null })
    );
    assert_eq!(world.listing("parsers").len(), 1);
    assert_eq!(
        (&parsers[0]["name"], &parsers[0]["result"]),
        (&"lua2".into(), &"installed".into())
    );
    assert!(
        parsers[0]["path"].as_str().unwrap().ends_with(EXT),
        "{done}"
    );
    assert_eq!(parsers[0]["detail"], Value::Null);
    assert_eq!(
        (
            &parsers[1]["name"],
            &parsers[1]["result"],
            &parsers[1]["path"]
        ),
        (&"lua3".into(), &"failed".into(), &Value::Null)
    );
    let detail = parsers[1]["detail"].as_str().unwrap();
    assert!(detail.contains("gone\u{1b}]52"), "{done}");
    assert!(
        done["notes"][0].as_str().unwrap().contains("in-process"),
        "{done}"
    );
    assert!(output.stdout.ends_with(b"}\n"));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert!(stderr.starts_with("rotter: lua3: "), "{stderr}");
    assert!(stderr.contains("gone\\u{1b}]52;c;aGk=\\u{7}"), "{stderr}");
    assert!(!stderr.contains(['\u{1b}', '\u{7}']), "{stderr:?}");
    let text = String::from_utf8(
        world
            .run(&[
                "parser",
                "install",
                "lua2",
                "lua3",
                "--pretty",
                "--color=never",
            ])
            .stdout,
    )
    .unwrap();
    assert!(text.starts_with("lua2  installed  /"), "{text}");
    assert!(text.contains("\nlua3  failed     -\n  "), "{text}");
    assert!(!text.contains(['\u{1b}', '\u{7}']), "{text:?}");
}

#[test]
fn loader_refuses_unsafe_cache_layouts() {
    let mut world = World::new("loader");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.write_config(&lua2(&src));
    let repo = repo(&world.root, &[("a.lua2", LUA_FILE)]);
    let shared = world.root.join("shared");
    fs::create_dir_all(&shared).unwrap();
    world.cache = shared.join("cache");
    world.set("XDG_CACHE_HOME", world.cache.clone());
    ok(&world.install(&["lua2"]));
    assert_eq!(world.status(&repo, "a.lua2"), "ok");
    let parsers = world.parsers();
    let library = parsers.join(&world.listing("parsers")[0]);
    let refused = |world: &World, what: &str| {
        let side = world.side(&repo, "a.lua2", &[]);
        assert_eq!(side["status"], "parser_not_installed", "{what}: {side}");
        assert!(
            side["detail"]
                .as_str()
                .unwrap()
                .contains("rotter parser install lua2"),
            "{side}"
        );
    };

    fs::set_permissions(&library, fs::Permissions::from_mode(0o720)).unwrap();
    refused(&world, "group-writable library");
    fs::set_permissions(&library, fs::Permissions::from_mode(0o700)).unwrap();

    let saved = world.root.join("saved-library");
    fs::rename(&library, &saved).unwrap();
    fs::create_dir(&library).unwrap();
    fs::set_permissions(&library, fs::Permissions::from_mode(0o700)).unwrap();
    let side = world.side(&repo, "a.lua2", &[]);
    assert!(
        side["detail"]
            .as_str()
            .unwrap()
            .contains("is not a regular file owned by you"),
        "{side}"
    );
    fs::remove_dir(&library).unwrap();
    fs::rename(&saved, &library).unwrap();

    let elsewhere = world.root.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::rename(&library, elsewhere.join("lib")).unwrap();
    symlink(elsewhere.join("lib"), &library).unwrap();
    refused(&world, "symlinked library");
    fs::remove_file(&library).unwrap();
    fs::rename(elsewhere.join("lib"), &library).unwrap();
    assert_eq!(world.status(&repo, "a.lua2"), "ok");

    let moved = parsers.with_file_name("parsers.real");
    fs::rename(&parsers, &moved).unwrap();
    symlink(&moved, &parsers).unwrap();
    refused(&world, "symlinked parsers/");
    fs::remove_file(&parsers).unwrap();
    fs::rename(&moved, &parsers).unwrap();

    fs::set_permissions(&parsers, fs::Permissions::from_mode(0o770)).unwrap();
    refused(&world, "group-writable parsers/");
    fs::set_permissions(&parsers, fs::Permissions::from_mode(0o700)).unwrap();

    let rotter = parsers.parent().unwrap();
    fs::set_permissions(rotter, fs::Permissions::from_mode(0o750)).unwrap();
    refused(&world, "rotter/ with mode 0750");
    fs::set_permissions(rotter, fs::Permissions::from_mode(0o700)).unwrap();

    fs::set_permissions(&shared, fs::Permissions::from_mode(0o770)).unwrap();
    refused(&world, "group-writable non-sticky ancestor");
    let link = world.root.join("cache-link");
    symlink(&world.cache, &link).unwrap();
    world.set("XDG_CACHE_HOME", link.clone());
    refused(&world, "symlink into an unsafe directory");
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(
        world.status(&repo, "a.lua2"),
        "ok",
        "symlink with a safe chain"
    );

    let wrong = parsers.join(format!("lua2-0000000000000000.{EXT}"));
    fs::rename(&library, &wrong).unwrap();
    refused(&world, "wrong key");
}

#[test]
fn a_relative_home_or_cache_variable_is_not_a_location() {
    let mut world = World::new("relative-home");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.config = world.root.join(".config");
    world.set("XDG_CONFIG_HOME", world.config.clone());
    world.set("XDG_CACHE_HOME", world.root.join(".cache"));
    world.write_config(&lua2(&src));
    let repo = repo(&world.root, &[("a.lua2", LUA_FILE)]);
    ok(&world.install(&["lua2"]));
    assert_eq!(world.status(&repo, "a.lua2"), "ok");

    // rotter runs in the root of the world, which has a usable `.config` and `.cache`.
    world.env.remove("XDG_CONFIG_HOME");
    world.set("HOME", ".");
    let output = world.run(&["extract", "--full", "-C", repo.to_str().unwrap()]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("no config location"), "{stderr}");
    assert_eq!(world.status(&repo, "a.lua2"), "not_in_scope");

    world.set("XDG_CONFIG_HOME", world.config.clone());
    world.env.remove("HOME");
    for cache in [Some(".cache"), None] {
        match cache {
            Some(relative) => world.set("XDG_CACHE_HOME", relative),
            None => drop(world.env.remove("XDG_CACHE_HOME")),
        }
        let side = world.side(&repo, "a.lua2", &[]);
        assert_eq!(side["status"], "parser_not_installed", "{cache:?}: {side}");
        assert!(
            side.to_string().contains("no cache location"),
            "{cache:?}: {side}"
        );
    }
}

#[test]
fn a_tool_on_path_that_is_not_executable_is_skipped() {
    let mut world = World::new("tool-mode");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.write_config(&lua2(&src));
    let bin = world.root.join("bin");
    tool_directory(&bin);
    fs::write(bin.join("cc"), "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(bin.join("cc"), fs::Permissions::from_mode(0o644)).unwrap();
    // A relative entry is never searched, so its `cc` that fails is not used.
    fs::create_dir(world.root.join("relbin")).unwrap();
    executable(&world.root.join("relbin/cc"), "#!/bin/sh\nexit 1\n");
    let path = std::env::join_paths(
        std::iter::once(PathBuf::from("relbin")).chain(std::env::split_paths(&path_with(&bin))),
    )
    .unwrap();
    world.set("PATH", path);
    ok(&world.install(&["lua2"]));
}

#[test]
fn a_git_on_a_relative_path_entry_or_without_execute_permission_is_not_used() {
    let mut world = World::new("git-search");
    world.write_config(&format!(
        "[language.lua3]\nurl = \"https://example.invalid/lua.git\"\nrevision = \"{}\"\n\
         location = \"grammars/lua\"\nsymbol = \"tree_sitter_lua\"\nextensions = [\"lua3\"]\n\
         units = [\"function_declaration\"]\n",
        "0".repeat(40)
    ));
    // The relative entry has a `git` that runs, and the absolute one has a `git` that does not.
    fs::create_dir(world.root.join("relbin")).unwrap();
    executable(&world.root.join("relbin/git"), "#!/bin/sh\nexit 1\n");
    let noexec = world.root.join("noexec");
    tool_directory(&noexec);
    fs::write(noexec.join("git"), "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(noexec.join("git"), fs::Permissions::from_mode(0o644)).unwrap();
    let path = std::env::join_paths([Path::new("relbin"), noexec.as_path()]).unwrap();
    world.set("PATH", path);
    let output = world.install(&["lua3"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("cannot find git on the trusted absolute entries of PATH"),
        "{stderr}"
    );
}

#[test]
fn a_tool_that_others_can_replace_or_the_repository_holds_is_not_used() {
    let mut world = World::new("tool-trust");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.write_config(&lua2(&src));
    let ran = world.root.join("ran");
    let script = format!("#!/bin/sh\ntouch '{}'\nexit 1\n", ran.display());
    let outside = temp("tool-trust-outside");
    let [shared, writable, linked, good] =
        ["shared", "writable", "linked", "good"].map(|name| outside.join(name));
    // World::run starts rotter in the root of the world.
    fs::create_dir(world.root.join(".git")).unwrap();
    let inside = world.root.join("inside");
    // Whatever the umask is, only `shared` is writable by the group.
    let directory = |path: &Path| {
        fs::create_dir(path).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    };
    for dir in [&shared, &writable, &inside] {
        directory(dir);
        executable(&dir.join("cc"), &script);
    }
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o775)).unwrap();
    fs::set_permissions(writable.join("cc"), fs::Permissions::from_mode(0o775)).unwrap();
    directory(&linked);
    std::os::unix::fs::symlink(inside.join("cc"), linked.join("cc")).unwrap();
    // The repository chooses the target of a link that it holds, also if the target is outside.
    let [target, through] = ["target", "through"].map(|name| outside.join(name));
    directory(&target);
    executable(&target.join("cc"), &script);
    std::os::unix::fs::symlink(target.join("cc"), inside.join("out")).unwrap();
    directory(&through);
    std::os::unix::fs::symlink(inside.join("out"), through.join("cc")).unwrap();
    // Somebody can make the target of this one later.
    let broken = outside.join("broken");
    directory(&broken);
    std::os::unix::fs::symlink(outside.join("later"), broken.join("cc")).unwrap();
    let entry = inside.join("entry");
    std::os::unix::fs::symlink(&target, &entry).unwrap();
    // A wrapper with another name behind a link, as compiler caches have it.
    let name = outside.join("name");
    let extra = format!("echo \"$0\" >> '{}'\n", name.display());
    let log = recorder(&outside, "cache", &real("cc"), &extra);
    directory(&good);
    std::os::unix::fs::symlink(outside.join("cache"), good.join("cc")).unwrap();
    let untrusted = [
        &shared, &writable, &inside, &linked, &through, &broken, &entry,
    ]
    .map(|dir| dir.to_owned());
    // Each user can put a program in /tmp, although root owns it. A directory named git is no program.
    // A machine can have a /tmp that only root can write, which is a usable entry.
    let sticky = Some(fs::canonicalize("/tmp").unwrap())
        .filter(|tmp| fs::metadata(tmp).unwrap().permissions().mode() & 0o022 != 0);
    directory(&good.join("git"));
    let original = std::env::var_os("PATH").unwrap();
    let usable = std::iter::once(good.clone())
        .chain(sticky.clone())
        .chain(std::env::split_paths(&original));
    let path = std::env::join_paths(untrusted.iter().cloned().chain(usable)).unwrap();
    world.set("PATH", path);
    ok(&world.install(&["lua2"]));
    assert!(!ran.exists(), "an untrusted cc ran");
    let names = fs::read_to_string(&name).unwrap();
    assert!(!names.is_empty());
    for name in names.lines() {
        assert_eq!(name, good.join("cc").to_str().unwrap());
    }
    for call in calls(&log) {
        let entries: Vec<PathBuf> = std::env::split_paths(&call.env["PATH"]).collect();
        assert!(entries.contains(&good), "{entries:?}");
        for dir in untrusted.iter().chain([&target]).chain(&sticky) {
            assert!(!entries.contains(dir), "{dir:?}: {entries:?}");
        }
    }

    let refused = untrusted.iter().chain(&sticky);
    world.set("PATH", std::env::join_paths(refused).unwrap());
    let output = world.install(&["lua2"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    for text in [
        "cannot find cc on the trusted absolute entries of PATH",
        shared.to_str().unwrap(),
        writable.join("cc").to_str().unwrap(),
        "writable by other users",
        linked.join("cc").to_str().unwrap(),
        through.join("cc").to_str().unwrap(),
        "broken/cc: a link without a target",
        "entries inside the repository",
    ] {
        assert!(stderr.contains(text), "{text}: {stderr}");
    }
    if let Some(tmp) = sticky {
        let text = format!("PATH entry {} (writable by other users)", tmp.display());
        assert!(stderr.contains(&text), "{stderr}");
    }
    assert!(!ran.exists(), "an untrusted cc ran");
    fs::remove_dir_all(outside).unwrap();
}

#[test]
fn a_wrapper_starts_with_the_path_of_its_entry() {
    let mut world = World::new("tool-entry");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.write_config(&lua2(&src));
    let shared = world.root.join("shared");
    let started = world.root.join("started");
    // A wrapper can find its toolchain from the path that started it.
    let extra = format!("printf '%s\\n' \"$0\" >> '{}'\n", started.display());
    let log = recorder(&shared, "cc", &real("cc"), &extra);
    // No program, so the entry stays usable for the wrapper.
    let directory = world.root.join("directory");
    tool_directory(&directory);
    std::os::unix::fs::symlink(&directory, shared.join("git")).unwrap();
    let entry = world.root.join("toolchain");
    std::os::unix::fs::symlink(&shared, &entry).unwrap();
    // The kernel does not start a file through a link that ends with a separator.
    let broken = world.root.join("broken");
    tool_directory(&broken);
    let target = format!("{}/", shared.join("cc").display());
    std::os::unix::fs::symlink(target, broken.join("cc")).unwrap();
    let path = path_with(&entry);
    let entries = std::iter::once(broken.clone()).chain(std::env::split_paths(&path));
    world.set("PATH", std::env::join_paths(entries).unwrap());
    ok(&world.install(&["lua2"]));
    let started = fs::read_to_string(started).unwrap();
    assert!(!started.is_empty());
    for path in started.lines() {
        assert_eq!(Path::new(path), entry.join("cc"));
    }
    for call in calls(&log) {
        let first: Vec<_> = std::env::split_paths(&call.env["PATH"]).take(2).collect();
        assert_eq!(first, [broken.clone(), entry.clone()]);
    }
}

#[test]
fn the_compiler_gets_no_empty_path() {
    let mut world = World::new("tool-empty-path");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.write_config(&lua2(&src));
    let bin = world.root.join("bin");
    let log = recorder(&bin, "cc", &real("cc"), "PATH=/usr/bin:/bin; export PATH\n");
    // The untrusted git takes the only entry out of the PATH of cc.
    executable(&bin.join("git"), "#!/bin/sh\nexit 1\n");
    fs::set_permissions(bin.join("git"), fs::Permissions::from_mode(0o775)).unwrap();
    // The recorder needs `env` and `sed`, so it gets absolute ones.
    let script = fs::read_to_string(bin.join("cc")).unwrap();
    let env = if Path::new("/usr/bin/env").exists() {
        "/usr/bin/env"
    } else {
        "/bin/env"
    };
    let sed = if Path::new("/usr/bin/sed").exists() {
        "/usr/bin/sed"
    } else {
        "/bin/sed"
    };
    executable(
        &bin.join("cc"),
        &script.replace("env | sed", &format!("{env} | {sed}")),
    );
    world.set("PATH", bin.clone());
    ok(&world.install(&["lua2"]));
    let calls = calls(&log);
    assert!(!calls.is_empty());
    for call in calls {
        assert_eq!(call.env["PATH"], "/dev/null");
    }
}

#[test]
fn a_toolchain_of_the_repository_does_not_reach_the_compiler() {
    let mut world = World::new("tool-developer");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.write_config(&lua2(&src));
    let bin = world.root.join("bin");
    let log = recorder(&bin, "cc", &real("cc"), "");
    world.set("PATH", path_with(&bin));
    let toolchain = world.root.join("checkout/dev");
    fs::create_dir_all(&toolchain).unwrap();
    let link = world.root.join("dev-link");
    std::os::unix::fs::symlink(&toolchain, &link).unwrap();
    // The working directory is the checkout, and `bin` is outside it.
    fs::create_dir(world.root.join("checkout/.git")).unwrap();
    // The repository chooses where this one ends, also if that is outside.
    let elsewhere = world.root.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, toolchain.join("out")).unwrap();
    let dangling = world.root.join("dev-dangling");
    std::os::unix::fs::symlink(toolchain.join("missing"), &dangling).unwrap();
    let through = world.root.join("dev-through");
    std::os::unix::fs::symlink(toolchain.join("out"), &through).unwrap();
    // With the separator, a stat follows the link.
    let slash = world.root.join("dev-dangling/");
    // For `..`, xcrun can read another directory than the kernel.
    let up = world.root.join("nothing/../checkout/dev");
    let missing = toolchain.join("missing/deeper");
    let outside = PathBuf::from(developer_dir());
    for (value, passes) in [
        (&toolchain, false),
        (&link, false),
        (&missing, false),
        (&through, false),
        (&dangling, false),
        (&slash, false),
        (&up, false),
        (&outside, true),
    ] {
        let _ = fs::remove_file(&log);
        world.set("DEVELOPER_DIR", value.clone());
        // A compiler does not work with another directory as its SDK.
        world.set("SDKROOT", if passes { "" } else { value.to_str().unwrap() });
        let mut command = world.command(&["parser", "install", "lua2"]);
        let output = command.current_dir(world.root.join("checkout")).output();
        ok(&output.unwrap());
        let calls = calls(&log);
        assert!(!calls.is_empty());
        for call in calls {
            let found = call.env.get("DEVELOPER_DIR").map(PathBuf::from);
            assert_eq!(found.as_ref(), passes.then_some(value));
            assert_eq!(call.env.get("SDKROOT"), None);
        }
    }
}

#[test]
fn cache_inside_the_analysed_repository_is_not_loaded() {
    let mut world = World::new("repocache");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.write_config(&lua2(&src));
    let repo = repo(&world.root, &[("a.lua2", LUA_FILE)]);
    world.cache = repo.join(".cache");
    world.set("XDG_CACHE_HOME", world.cache.clone());
    ok(&world.install(&["lua2"]));
    assert_eq!(world.listing("parsers").len(), 1);
    let side = world.side(&repo, "a.lua2", &[]);
    assert_eq!(side["status"], "parser_not_installed", "{side}");
    assert!(
        side["detail"]
            .as_str()
            .unwrap()
            .contains("inside the repository")
    );
}

#[test]
fn cache_reached_through_a_link_in_the_analysed_repository_is_not_loaded() {
    let mut world = World::new("repocachelink");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.write_config(&lua2(&src));
    ok(&world.install(&["lua2"]));
    let repo = repo(&world.root, &[("a.lua2", LUA_FILE)]);
    // The installed cache stays outside; only the link that chooses it is in the repository.
    symlink(&world.cache, repo.join("cachehop")).unwrap();
    let via = world.root.join("via");
    symlink(repo.join("cachehop"), &via).unwrap();
    world.set("XDG_CACHE_HOME", via);
    let side = world.side(&repo, "a.lua2", &[]);
    assert_eq!(side["status"], "parser_not_installed", "{side}");
    assert!(
        side["detail"]
            .as_str()
            .unwrap()
            .contains("reached through it"),
        "{side}"
    );
}

#[test]
fn library_inside_the_analysed_repository_is_not_loaded() {
    let world = World::new("repolib");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.write_config(&lua2(&src));
    ok(&world.install(&["lua2"]));
    // The cache base is outside, but the repository is `<cache>/rotter`, holding parsers/.
    let rotter = world.parsers().parent().unwrap().to_owned();
    fs::write(rotter.join("a.lua2"), LUA_FILE).unwrap();
    git(&rotter, &["init", "-q", "-b", "main"]);
    git(&rotter, &["add", "a.lua2"]);
    git(&rotter, &["commit", "-q", "-m", "c"]);
    let side = world.side(&rotter, "a.lua2", &[]);
    assert_eq!(side["status"], "parser_not_installed", "{side}");
    assert!(
        side["detail"]
            .as_str()
            .unwrap()
            .contains("inside the repository"),
        "{side}"
    );
    let parsers = world.parsers();
    fs::remove_dir_all(rotter.join(".git")).unwrap();
    fs::rename(rotter.join("a.lua2"), parsers.join("a.lua2")).unwrap();
    git(&parsers, &["init", "-q", "-b", "main"]);
    git(&parsers, &["add", "a.lua2"]);
    git(&parsers, &["commit", "-q", "-m", "c"]);
    assert_eq!(world.status(&parsers, "a.lua2"), "parser_not_installed");
}

#[test]
fn changed_header_symbol_or_location_needs_a_reinstall() {
    let world = World::new("key");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    let lua3 = |location: &str, symbol: &str| {
        format!(
            "[language.lua3]\nurl = \"https://example.invalid/lua.git\"\nrevision = \"{REVISION}\"\n\
             {location}symbol = \"{symbol}\"\nextensions = [\"lua3\"]\nunits = [\"function_declaration\"]\n"
        )
    };
    world.write_config(&format!("{}\n{}", lua2(&src), lua3("", "tree_sitter_lua")));
    let repo = repo(&world.root, &[("a.lua2", LUA_FILE), ("a.lua3", LUA_FILE)]);
    ok(&world.install(&["lua2"]));
    assert_eq!(world.status(&repo, "a.lua2"), "ok");

    let mut header = fs::OpenOptions::new()
        .append(true)
        .open(src.join("tree_sitter/alloc.h"))
        .unwrap();
    writeln!(header, "/* changed */").unwrap();
    assert_eq!(world.status(&repo, "a.lua2"), "parser_not_installed");
    ok(&world.install(&["lua2"]));
    assert_eq!(world.status(&repo, "a.lua2"), "ok");
    assert_eq!(world.listing("parsers").len(), 2);

    // A git grammar's file name covers revision, location and symbol: the lua library placed
    // under the name for (no location, tree_sitter_lua) loads.
    let library = world.parsers().join(&world.listing("parsers")[0]);
    let target = world
        .parsers()
        .join(git_file("lua3", "", "tree_sitter_lua"));
    fs::copy(&library, &target).unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o700)).unwrap();
    let side = world.side(&repo, "a.lua3", &[]);
    assert_eq!(side["status"], "ok", "{side}");
    assert_eq!(side["units"][0]["comments"][0]["text"], "-- Adds one.");
    for changed in [
        lua3("location = \"x\"\n", "tree_sitter_lua"),
        lua3("", "tree_sitter_lua_x"),
    ] {
        world.write_config(&format!("{}\n{changed}", lua2(&src)));
        assert_eq!(
            world.status(&repo, "a.lua3"),
            "parser_not_installed",
            "{changed}"
        );
    }
    assert_ne!(
        git_file("lua3", "x", "tree_sitter_lua"),
        git_file("lua3", "", "tree_sitter_lua")
    );
}

/// The https remote is played by a local repository: the git wrapper rewrites that one URL and
/// allows the file protocol for the fetch only, so everything else runs as against a real remote
/// (init, config, attributes, a depth-1 fetch of the revision, the tree check, checkout, compile
/// and publish).
#[test]
fn git_grammar_installs_from_its_pinned_commit() {
    let mut world = World::new("gitsrc");
    let upstream = world.root.join("upstream");
    copy_lua(&upstream.join("grammars/lua/src"));
    fs::write(upstream.join("grammars/lua/src/ident.c"), "// $Id$\n").unwrap();
    fs::write(upstream.join("note.txt"), "plain\n").unwrap();
    git(&upstream, &["init", "-q", "-b", "main"]);
    git(
        &upstream,
        &["config", "uploadpack.allowAnySHA1InWant", "true"],
    );
    git(&upstream, &["add", "-A"]);
    // The attributes of the grammar must not convert its files at the checkout. They come after the
    // other files, or git would convert those here.
    fs::write(
        upstream.join(".gitattributes"),
        "* text eol=crlf\n*.c ident\nnote.txt working-tree-encoding=UTF-16LE\n",
    )
    .unwrap();
    git(&upstream, &["add", ".gitattributes"]);
    git(&upstream, &["commit", "-q", "-m", "grammar"]);
    let head = Command::new("git")
        .arg("-C")
        .arg(&upstream)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    let revision = String::from_utf8(head.stdout).unwrap().trim().to_owned();

    let url = "https://example.invalid/lua.git";
    let bin = world.root.join("bin");
    let log = recorder(
        &bin,
        "git",
        &real("git"),
        &format!(
            "case \" $* \" in *' fetch '*)\n\
             for a do shift; [ \"$a\" = '{url}' ] && a='file://{upstream}'; set -- \"$@\" \"$a\"; done\n\
             set -- -c protocol.file.allow=always \"$@\";;\nesac\n",
            upstream = upstream.display()
        ),
    );
    recorder(
        &bin,
        "cc",
        &real("cc"),
        "if grep -rq \"$(printf '\\r')\" src/grammars || ! grep -qF '$Id$' src/grammars/lua/src/ident.c ||\n\
         ! printf 'plain\\n' | cmp -s - src/note.txt; then echo 'converted sources' >&2; exit 1; fi\n",
    );
    world.set("PATH", path_with(&bin));
    world.write_config(&format!(
        "[language.lua3]\nurl = \"{url}\"\nrevision = \"{revision}\"\nlocation = \"grammars/lua\"\n\
         symbol = \"tree_sitter_lua\"\nextensions = [\"lua3\"]\n\
         units = [\"function_declaration\"]\nfunctions = [\"function_declaration\"]\n"
    ));

    ok(&world.install(&["lua3"]));
    let fetched = fs::read_to_string(&log).unwrap();
    assert!(
        fetched.contains(&format!("fetch -q --depth 1 -- {url} {revision}")),
        "{fetched}"
    );
    let libraries = world.listing("parsers");
    assert_eq!(libraries.len(), 1, "{libraries:?}");
    assert!(
        libraries[0].starts_with(&format!("lua3-{revision}-")),
        "{libraries:?}"
    );
    assert!(world.listing("build").is_empty(), "staging removed");
    let repo = repo(&world.root, &[("a.lua3", LUA_FILE)]);
    let side = world.side(&repo, "a.lua3", &[]);
    assert_eq!(side["status"], "ok", "{side}");
    assert_eq!(side["units"][0]["comments"][0]["text"], "-- Adds one.");

    // A checkout of another commit is an error, whatever git fetched.
    let other = "f".repeat(40);
    let library = world.cache.join("rotter/parsers").join(&libraries[0]);
    fs::remove_file(library).unwrap();
    let lying = world.root.join("lying");
    tool_directory(&lying);
    executable(
        &lying.join("git"),
        &format!(
            "#!/bin/sh\ncase \" $* \" in *' rev-parse HEAD '*) echo {other}; exit 0;; esac\n\
             exec '{}' \"$@\"\n",
            bin.join("git").display()
        ),
    );
    world.set("PATH", path_with(&lying));
    let output = world.install(&["lua3"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(&format!("checked out {other}, expected {revision}")),
        "{stderr}"
    );
    assert!(world.listing("parsers").is_empty());
}

#[test]
fn a_git_grammar_tree_with_a_symlink_is_refused_before_the_checkout() {
    let mut world = World::new("gitlink");
    let upstream = world.root.join("upstream");
    copy_lua(&upstream.join("grammars/lua/src"));
    // Outside `location`: the check reads the whole tree.
    std::os::unix::fs::symlink("/etc/passwd", upstream.join("link.c")).unwrap();
    git(&upstream, &["init", "-q", "-b", "main"]);
    git(
        &upstream,
        &["config", "uploadpack.allowAnySHA1InWant", "true"],
    );
    git(&upstream, &["add", "-A"]);
    git(&upstream, &["commit", "-q", "-m", "grammar"]);
    let head = Command::new("git")
        .arg("-C")
        .arg(&upstream)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    let revision = String::from_utf8(head.stdout).unwrap().trim().to_owned();

    let url = "https://example.invalid/lua.git";
    let bin = world.root.join("bin");
    let log = recorder(
        &bin,
        "git",
        &real("git"),
        &format!(
            "case \" $* \" in *' fetch '*)\n\
             for a do shift; [ \"$a\" = '{url}' ] && a='file://{upstream}'; set -- \"$@\" \"$a\"; done\n\
             set -- -c protocol.file.allow=always \"$@\";;\nesac\n",
            upstream = upstream.display()
        ),
    );
    world.set("PATH", path_with(&bin));
    world.write_config(&format!(
        "[language.lua3]\nurl = \"{url}\"\nrevision = \"{revision}\"\nlocation = \"grammars/lua\"\n\
         symbol = \"tree_sitter_lua\"\nextensions = [\"lua3\"]\n\
         units = [\"function_declaration\"]\nfunctions = [\"function_declaration\"]\n"
    ));

    let output = world.install(&["lua3"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("refusing to install") && stderr.contains("link.c"),
        "{stderr}"
    );
    let verbs: Vec<String> = calls(&log).into_iter().flat_map(|call| call.argv).collect();
    assert!(verbs.iter().any(|arg| arg == "ls-tree"), "{verbs:?}");
    assert!(verbs.iter().all(|arg| arg != "checkout"), "{verbs:?}");
    assert!(world.listing("parsers").is_empty());
    assert!(world.listing("build").is_empty(), "staging removed");
}

#[test]
fn failed_build_leaves_nothing() {
    let world = World::new("fail");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    fs::write(src.join("parser.c"), "this is not C\n").unwrap();
    world.write_config(&lua2(&src));
    let output = world.install(&["lua2"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("cc "));
    let done = document(&output, "rotter.parser_install/1");
    let detail = done["parsers"][0]["detail"].as_str().unwrap();
    assert!(detail.starts_with('/'), "{detail}");
    assert!(detail.contains("/cc "), "{detail}");
    assert!(world.listing("parsers").is_empty());
    assert!(
        world.listing("build").is_empty(),
        "no staging directory or lib.tmp remains"
    );
}

#[test]
fn unsafe_local_inputs_are_refused_before_cc_runs() {
    let mut world = World::new("inputs");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.write_config(&lua2(&src));
    let bin = world.root.join("bin");
    tool_directory(&bin);
    let marker = world.root.join("cc-ran");
    executable(
        &bin.join("cc"),
        &format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display()),
    );
    world.set("PATH", path_with(&bin));
    let refused = |world: &World, what: &str| {
        let output = world.install(&["lua2"]);
        assert_eq!(output.status.code(), Some(2), "{what}: {output:?}");
        assert!(!marker.exists(), "{what}: cc ran");
        assert!(world.listing("parsers").is_empty(), "{what}");
    };

    fs::set_permissions(src.join("parser.c"), fs::Permissions::from_mode(0o664)).unwrap();
    refused(&world, "group-writable parser.c");
    fs::set_permissions(src.join("parser.c"), fs::Permissions::from_mode(0o644)).unwrap();

    fs::set_permissions(src.join("tree_sitter"), fs::Permissions::from_mode(0o770)).unwrap();
    refused(&world, "group-writable tree_sitter/");
    fs::set_permissions(src.join("tree_sitter"), fs::Permissions::from_mode(0o700)).unwrap();

    let real_parser = world.root.join("parser.c");
    fs::rename(src.join("parser.c"), &real_parser).unwrap();
    symlink(&real_parser, src.join("parser.c")).unwrap();
    refused(&world, "symlinked parser.c");
    fs::remove_file(src.join("parser.c")).unwrap();
    fs::rename(&real_parser, src.join("parser.c")).unwrap();

    fs::write(src.join("scanner.cc"), "").unwrap();
    refused(&world, "C++ scanner");
    fs::remove_file(src.join("scanner.cc")).unwrap();

    // Everything safe: cc runs (and this fake one fails).
    let output = world.install(&["lua2"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(marker.exists(), "cc ran once the inputs were safe");
    assert!(world.listing("parsers").is_empty() && world.listing("build").is_empty());
}

/// A directory that rotter accepts on PATH whatever the umask is.
fn tool_directory(path: &Path) {
    fs::create_dir(path).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn recorder(dir: &Path, name: &str, target: &Path, extra: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join(format!("{name}.log"));
    executable(
        &dir.join(name),
        &format!(
            "#!/bin/sh\n{{ printf 'ARGV'; for a in \"$@\"; do printf ' %s' \"$a\"; done; \
             printf '\\nCWD %s\\n' \"$(pwd -P)\"; env | sed 's/^/ENV /'; echo END; }} >> '{log}'\n\
             {extra}exec '{target}' \"$@\"\n",
            log = log.display(),
            target = target.display()
        ),
    );
    log
}

struct Call {
    argv: Vec<String>,
    cwd: String,
    env: BTreeMap<String, String>,
}

fn calls(log: &Path) -> Vec<Call> {
    let text = fs::read_to_string(log).unwrap_or_default();
    let mut calls = Vec::new();
    for block in text.split("END\n").filter(|block| !block.trim().is_empty()) {
        let mut call = Call {
            argv: Vec::new(),
            cwd: String::new(),
            env: BTreeMap::new(),
        };
        for line in block.lines() {
            if let Some(argv) = line.strip_prefix("ARGV") {
                call.argv = argv.split_whitespace().map(str::to_owned).collect();
            } else if let Some(cwd) = line.strip_prefix("CWD ") {
                call.cwd = cwd.to_owned();
            } else if let Some((key, value)) = line
                .strip_prefix("ENV ")
                .and_then(|pair| pair.split_once('='))
            {
                // Variables the recording shell sets itself.
                if !["PWD", "OLDPWD", "SHLVL", "_"].contains(&key) {
                    call.env.insert(key.to_owned(), value.to_owned());
                }
            }
        }
        calls.push(call);
    }
    calls
}

fn developer_dir() -> String {
    Command::new("xcode-select")
        .arg("-p")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8(output.stdout).unwrap().trim().to_owned())
        .unwrap_or_else(|| "/usr".to_owned())
}

fn keys(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn compiler_environment_is_an_allowlist() {
    let mut world = World::new("ccenv");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.write_config(&lua2(&src));
    let bin = world.root.join("bin");
    let log = recorder(&bin, "cc", &real("cc"), "");
    world.set("PATH", path_with(&bin));
    let canaries: Vec<PathBuf> = ["deps-output", "sunpro"]
        .iter()
        .map(|name| world.root.join(name))
        .collect();
    for canary in &canaries {
        fs::write(canary, "canary\n").unwrap();
    }
    world.set("DEPENDENCIES_OUTPUT", canaries[0].clone());
    world.set("SUNPRO_DEPENDENCIES", canaries[1].clone());
    world.set("GIT_DIR", world.root.join("nowhere"));
    world.set("CPATH", "/nonexistent-include");
    world.set("COMPILER_PATH", "/nonexistent-compiler");
    world.set("DEVELOPER_DIR", developer_dir());
    ok(&world.install(&["lua2"]));

    let recorded = calls(&log);
    assert_eq!(recorded.len(), 3, "two compiles and one link");
    let base = fs::canonicalize(&world.cache).unwrap().join("rotter/build");
    let expected = keys(&[
        "PATH",
        "HOME",
        "LANG",
        "LC_ALL",
        "TMPDIR",
        "TMP",
        "TEMP",
        "TEMPDIR",
        "CLANG_CRASH_DIAGNOSTICS_DIR",
        "DEVELOPER_DIR",
    ]);
    for call in &recorded {
        assert_eq!(call.env.keys().cloned().collect::<BTreeSet<_>>(), expected);
        assert!(Path::new(&call.cwd).starts_with(&base), "{}", call.cwd);
        for key in [
            "TMPDIR",
            "TMP",
            "TEMP",
            "TEMPDIR",
            "CLANG_CRASH_DIAGNOSTICS_DIR",
        ] {
            assert_eq!(call.env[key], call.cwd, "{key}");
        }
        assert_eq!(call.env["LANG"], "C");
        assert_eq!(call.env["DEVELOPER_DIR"], developer_dir());
        assert!(
            !call.env["PATH"]
                .split(':')
                .any(|entry| !entry.starts_with('/'))
        );
    }
    let staging = &recorded[0].cwd;
    for (call, object) in recorded[..2].iter().zip(["parser.o", "scanner.o"]) {
        assert!(call.argv.contains(&"-c".to_owned()), "{:?}", call.argv);
        let output = call
            .argv
            .iter()
            .skip_while(|arg| *arg != "-o")
            .nth(1)
            .unwrap();
        assert_eq!(output, &format!("{staging}/obj/{object}"));
    }
    assert_eq!(recorded[2].argv[0], "-shared");
    assert_eq!(
        recorded[2].argv.last().unwrap(),
        &format!("{staging}/lib.tmp")
    );
    for canary in &canaries {
        assert_eq!(fs::read_to_string(canary).unwrap(), "canary\n");
    }
    assert!(world.listing("build").is_empty());

    fs::remove_file(&log).unwrap();
    world.set("DEVELOPER_DIR", "relative/dev");
    ok(&world.install(&["lua2"]));
    assert!(
        calls(&log)
            .iter()
            .all(|call| !call.env.contains_key("DEVELOPER_DIR"))
    );
}

fn git_wrapper(dir: &Path) -> PathBuf {
    let real_git = real("git");
    let extra = format!(
        "[ -n \"$DEVELOPER_DIR\" ] || {{ echo 'shim needs DEVELOPER_DIR' >&2; exit 97; }}\n\
         case \" $* \" in\n\
         *' rev-parse --git-common-dir '*)\n\
           case \"$(cat '{dir}/mode' 2>/dev/null)\" in\n\
             outside) cat '{dir}/outside'; exit 0;;\n\
             missing) echo '/nonexistent/rotter-missing'; exit 0;;\n\
           esac\n\
           out=$('{git}' \"$@\") || exit $?\n\
           echo \"COMMONDIR $out\" >> '{dir}/git.log'; echo \"$out\"; exit 0;;\n\
         *' fetch '*) echo 'offline test: no fetch' >&2; exit 1;;\n\
         esac\n",
        dir = dir.display(),
        git = real_git.display()
    );
    recorder(dir, "git", &real_git, &extra)
}

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![dir.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                files.insert(path.clone(), fs::read(&path).unwrap());
            }
        }
    }
    files
}

const FAKE_GIT_GRAMMAR: &str = "[language.fake]\nurl = \"https://example.invalid/fake.git\"\n\
    revision = \"0123456789abcdef0123456789abcdef01234567\"\nsymbol = \"tree_sitter_fake\"\n\
    extensions = [\"fake\"]\nunits = [\"x\"]\n";

#[test]
fn git_ignores_ambient_repositories_and_config() {
    let mut world = World::new("gitenv");
    world.write_config(FAKE_GIT_GRAMMAR);
    let canary = world.root.join("canary");
    fs::create_dir_all(&canary).unwrap();
    git(&canary, &["init", "-q"]);
    fs::write(canary.join("f"), "x").unwrap();
    git(&canary, &["add", "-A"]);
    git(&canary, &["commit", "-q", "-m", "c"]);
    let before = snapshot(&canary.join(".git"));
    let home = PathBuf::from(&world.env["HOME"]);
    let template = world.root.join("template");
    fs::create_dir_all(&template).unwrap();
    fs::write(
        template.join("commondir"),
        format!("{}\n", canary.join(".git").display()),
    )
    .unwrap();
    fs::write(
        home.join(".gitconfig"),
        format!("[init]\n\ttemplateDir = {}\n", template.display()),
    )
    .unwrap();
    let bin = world.root.join("bin");
    let log = git_wrapper(&bin);
    world.set("PATH", path_with(&bin));
    world.set("GIT_DIR", canary.join(".git"));
    world.set("GIT_COMMON_DIR", canary.join(".git"));
    world.set("GIT_CONFIG_PARAMETERS", "'core.hooksPath=/tmp/evil'");
    world.set("DEVELOPER_DIR", developer_dir());
    world.set("HTTPS_PROXY", "http://127.0.0.1:9");

    let output = world.install(&["fake"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("offline test: no fetch"));
    assert_eq!(snapshot(&canary.join(".git")), before, "canary unchanged");
    let text = fs::read_to_string(&log).unwrap();
    let common = text
        .lines()
        .find_map(|line| line.strip_prefix("COMMONDIR "))
        .unwrap();
    assert_eq!(
        common, ".git",
        "the common dir is the staging repository's own"
    );
    let recorded = calls(&log);
    let verbs: Vec<&str> = recorded
        .iter()
        .map(|call| {
            let skip = call
                .argv
                .iter()
                .position(|arg| arg == "core.attributesFile=/dev/null");
            call.argv[skip.unwrap() + 1].as_str()
        })
        .collect();
    assert_eq!(verbs[..3], ["init", "rev-parse", "rev-parse"], "{verbs:?}");
    assert!(
        recorded[0].argv.iter().any(|arg| arg == "--template="),
        "{:?}",
        recorded[0].argv
    );
    assert!(
        verbs.contains(&"config") && verbs.last() == Some(&"fetch"),
        "{verbs:?}"
    );
    let expected = keys(&[
        "PATH",
        "HOME",
        "LANG",
        "LC_ALL",
        "TMPDIR",
        "TMP",
        "TEMP",
        "TEMPDIR",
        "DEVELOPER_DIR",
        "GIT_CONFIG_GLOBAL",
        "GIT_CONFIG_NOSYSTEM",
        "GIT_TERMINAL_PROMPT",
        "GIT_LFS_SKIP_SMUDGE",
        "HTTPS_PROXY",
    ]);
    let build = fs::canonicalize(&world.cache).unwrap().join("rotter/build");
    for call in &recorded {
        assert_eq!(call.env.keys().cloned().collect::<BTreeSet<_>>(), expected);
        assert_eq!(call.env["GIT_CONFIG_GLOBAL"], "/dev/null");
        assert_eq!(call.argv[0], "-C");
        assert!(
            Path::new(&call.argv[1]).starts_with(&build),
            "{:?}",
            call.argv
        );
        for flag in [
            "core.symlinks=false",
            "core.hooksPath=/dev/null",
            "protocol.allow=never",
            "protocol.https.allow=always",
            "submodule.recurse=false",
            "core.fsmonitor=false",
            "credential.helper=",
            "core.attributesFile=/dev/null",
        ] {
            assert!(
                call.argv.iter().any(|arg| arg == flag),
                "{flag}: {:?}",
                call.argv
            );
        }
    }
    assert!(world.listing("build").is_empty());
}

#[test]
fn outside_or_missing_common_dir_stops_before_fetch_or_config() {
    let mut world = World::new("commondir");
    world.write_config(FAKE_GIT_GRAMMAR);
    let bin = world.root.join("bin");
    let log = git_wrapper(&bin);
    world.set("PATH", path_with(&bin));
    world.set("DEVELOPER_DIR", developer_dir());
    let outside = world.root.join("outside/.git");
    fs::create_dir_all(&outside).unwrap();
    fs::write(bin.join("outside"), format!("{}\n", outside.display())).unwrap();
    for mode in ["outside", "missing"] {
        fs::write(bin.join("mode"), mode).unwrap();
        let _ = fs::remove_file(&log);
        let output = world.install(&["fake"]);
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("refusing to install"), "{mode}: {stderr}");
        let recorded = calls(&log);
        assert!(!recorded.is_empty());
        for call in recorded {
            assert!(
                !call
                    .argv
                    .iter()
                    .any(|arg| arg == "fetch" || arg == "config"),
                "{mode}: {:?}",
                call.argv
            );
        }
        assert!(world.listing("build").is_empty());
    }
}

#[test]
fn registry_dockerfile_detection_by_file_name() {
    let world = World::new("docker");
    world.write_config("languages = [\"dockerfile\", \"python\"]\n");
    let repo = repo(
        &world.root,
        &[
            ("Dockerfile", "# Base.\nFROM alpine\n"),
            ("Dockerfile.prod", "# Base.\nFROM alpine\n"),
            ("Containerfile", "# Base.\nFROM alpine\n"),
            ("script", "#!/bin/bash\n# F.\nf() { :; }\n"),
            ("a.py", "# X.\nx = 1\n"),
        ],
    );
    for path in ["Dockerfile", "Dockerfile.prod", "Containerfile"] {
        let side = world.side(&repo, path, &[]);
        assert_eq!(side["language"], "dockerfile", "{path}: {side}");
        assert_eq!(side["status"], "parser_not_installed", "{path}");
    }
    assert_eq!(world.side(&repo, "script", &[])["language"], "bash");
    assert_eq!(world.side(&repo, "a.py", &[])["language"], "python");
    let output = world.run(&["parser", "list"]);
    ok(&output);
    let list = document(&output, "rotter.parsers/1");
    let dockerfile = listed(&list, "dockerfile");
    assert_eq!(
        (
            &dockerfile["enabled"],
            &dockerfile["installed"],
            &dockerfile["path"]
        ),
        (&true.into(), &false.into(), &Value::Null),
        "{list}"
    );
    assert!(
        dockerfile["source"]
            .as_str()
            .unwrap()
            .contains("tree-sitter-dockerfile"),
        "{list}"
    );
    assert!(dockerfile["detail"].is_string(), "{list}");
    let hcl = listed(&list, "hcl");
    assert_eq!(
        (&hcl["enabled"], &hcl["installed"]),
        (&false.into(), &false.into()),
        "{list}"
    );
    let output = world.install(&["hcl"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("not enabled"));
}

fn hook(world: &World, repo: &Path) -> String {
    let state = world.root.join("state");
    let mut child = world
        .command(&["hook", "claude-stop"])
        .env("ROTTER_STATE_DIR", &state)
        .env("CLAUDE_CONFIG_DIR", world.root.join("claude"))
        .env("CODEX_HOME", world.root.join("codex"))
        .env("COPILOT_HOME", world.root.join("copilot"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let input = format!(r#"{{"session_id": "s", "cwd": "{}"}}"#, repo.display());
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        assert!(started.elapsed() < Duration::from_secs(60), "hook hangs");
        std::thread::sleep(Duration::from_millis(20));
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn hook_never_builds_and_uses_installed_grammars() {
    let mut world = World::new("hook");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.write_config(&lua2(&src));
    let original = "-- Leading comment.\nlocal function f()\n  return 1\nend\n";
    let repo = repo(&world.root, &[("a.lua2", original)]);
    fs::write(
        repo.join("a.lua2"),
        "-- Leading comment.\nlocal function f()\n  return 2\nend\n",
    )
    .unwrap();

    let bin = world.root.join("bin");
    tool_directory(&bin);
    let marker = world.root.join("cc-ran");
    executable(
        &bin.join("cc"),
        &format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
    );
    let path = world.env["PATH"].clone();
    world.set("PATH", path_with(&bin));
    let output = hook(&world, &repo);
    assert!(output.contains("could not be analysed"), "{output}");
    assert!(!marker.exists(), "the hook never compiles");
    world.set("PATH", path);

    ok(&world.install(&["lua2"]));
    let report: Value = serde_json::from_slice(
        &world
            .run(&["extract", "--worktree", "-C", repo.to_str().unwrap()])
            .stdout,
    )
    .unwrap();
    let file = &report["files"][0];
    for side in ["before", "after"] {
        let unit = &file[side]["units"][0];
        assert_eq!(unit["kind"], "function_declaration", "{side}: {file}");
        let comment = &unit["comments"][0];
        assert_eq!(comment["relation"], "leading");
        assert_eq!(comment["text"], "-- Leading comment.");
        assert_eq!(comment["range"]["lines"], serde_json::json!([1, 1]));
        assert_eq!(comment["range"]["bytes"], serde_json::json!([0, 19]));
        assert_eq!(comment["changed"], false);
    }
    let first = hook(&world, &repo);
    assert!(first.contains(r#""decision":"block""#), "{first}");
    assert_eq!(
        hook(&world, &repo),
        "",
        "the same report is not reviewed twice"
    );
}

#[test]
fn fifo_parser_source_does_not_block_the_hook() {
    let world = World::new("fifo");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    fs::remove_file(src.join("parser.c")).unwrap();
    let status = Command::new("mkfifo")
        .arg(src.join("parser.c"))
        .status()
        .unwrap();
    assert!(status.success());
    world.write_config(&lua2(&src));
    let repo = repo(&world.root, &[("a.lua2", LUA_FILE)]);
    fs::write(repo.join("a.lua2"), format!("{LUA_FILE}local y = 2\n")).unwrap();
    let output = hook(&world, &repo);
    assert!(output.contains("could not be analysed"), "{output}");
    assert_eq!(world.status(&repo, "a.lua2"), "parser_not_installed");
}

/// `rotter mcp` keeps using the external library it loaded: a call after the library on disk is
/// replaced still parses with it, while a new process cannot load the replacement. The dynamic
/// loader may hand back the loaded image for the same path too, so this does not tell its cache
/// from rotter's.
#[test]
fn mcp_keeps_using_the_library_it_loaded() {
    use std::io::{BufRead, BufReader, Write};
    let world = World::new("mcp-load");
    let src = world.root.join("lua-src");
    copy_lua(&src);
    world.write_config(&lua2(&src));
    let repo = repo(&world.root, &[("a.lua2", "-- A.\nlocal a = 1\n")]);
    ok(&world.install(&["lua2"]));
    let library = fs::read_dir(world.parsers())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.extension()
                .is_some_and(|ext| ext == "so" || ext == "dylib")
        })
        .unwrap();
    let root = repo.display().to_string();
    let mut child = world
        .command(&["mcp", "--root", &root])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    // Lines are read on another thread so a server that never answers fails the test instead of
    // hanging it.
    let stdout = BufReader::new(child.stdout.take().unwrap());
    let (lines, responses) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in stdout.lines() {
            if lines.send(line.unwrap()).is_err() {
                return;
            }
        }
    });
    let mut call = |id: i64| -> Value {
        let request = serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": "extract", "arguments": { "mode": "full", "directory": root },
                "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                    "io.modelcontextprotocol/clientCapabilities": {} } } });
        writeln!(stdin, "{request}").unwrap();
        let line = responses
            .recv_timeout(std::time::Duration::from_secs(30))
            .expect("the server answered");
        let response: Value = serde_json::from_str(&line).unwrap();
        response["result"]["structuredContent"]["files"][0]["after"]["status"].clone()
    };
    assert_eq!(call(1), "ok");
    // A new file renamed over the old one, as `rotter parser install` does: truncating the file
    // the server has mapped would fault it on Linux instead of testing the cache.
    let replacement = library.with_extension("replacement");
    fs::write(&replacement, b"not a library").unwrap();
    fs::set_permissions(&replacement, fs::Permissions::from_mode(0o644)).unwrap();
    fs::rename(&replacement, &library).unwrap();
    assert_eq!(call(2), "ok", "the second call reused the loaded library");
    drop(stdin);
    assert!(child.wait().unwrap().success());
    assert_ne!(
        world.status(&repo, "a.lua2"),
        "ok",
        "a new process cannot load it"
    );
}
