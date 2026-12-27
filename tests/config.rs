use rotter::{Mode, Options, extract};
use serde_json::Value;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const LUA2: &str = r#"[language.lua2]
path = "lua-src"
symbol = "tree_sitter_lua"
extensions = ["lua2"]
units = ["function_declaration", "variable_declaration", "assignment_statement", "field"]
functions = ["function_declaration"]
function_values = ["function_definition"]
"#;

fn temp(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "rotter-cfg-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn repo(files: &[(&str, &str)]) -> PathBuf {
    let repo = temp("repo");
    for (path, content) in files {
        fs::write(repo.join(path), content).unwrap();
    }
    git(&repo, &["init", "-q", "-b", "main"]);
    // -f: git still reads the user's own ignore file, which can match a sample.
    git(&repo, &["add", "-A", "-f"]);
    git(&repo, &["commit", "-q", "-m", "c"]);
    repo
}

fn write_config(xdg: &Path, text: &str) -> PathBuf {
    fs::create_dir_all(xdg.join("rotter")).unwrap();
    let path = xdg.join("rotter/config.toml");
    fs::write(&path, text).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    path
}

struct Run {
    code: i32,
    report: Value,
    stderr: String,
}

impl Run {
    fn after(&self, path: &str) -> &Value {
        let file = self.report["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|file| file["new_path"] == path)
            .unwrap_or_else(|| panic!("no {path} in {}", self.report));
        &file["after"]
    }

    fn status(&self, path: &str) -> &str {
        self.after(path)["status"].as_str().unwrap()
    }
}

fn extract_cli(repo: &Path, args: &[&str], env: &[(&str, Option<&Path>)], cwd: &Path) -> Run {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rotter"));
    command
        .args(["extract", "--full", "-C"])
        .arg(repo)
        .args(args)
        .current_dir(cwd);
    for (key, value) in env {
        match value {
            Some(value) => command.env(key, value),
            None => command.env_remove(key),
        };
    }
    let output = command.output().unwrap();
    Run {
        code: output.status.code().unwrap(),
        report: serde_json::from_slice(&output.stdout).unwrap_or(Value::Null),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
}

fn xdg_env(xdg: &Path) -> [(&'static str, Option<&Path>); 2] {
    [
        ("XDG_CONFIG_HOME", Some(xdg)),
        ("XDG_CACHE_HOME", Some(xdg)),
    ]
}

#[test]
fn enabled_external_without_library_is_parser_not_installed() {
    let repo = repo(&[
        ("a.lua2", "-- A.\nlocal a = 1\n"),
        ("b.txt", "-- B.\nlocal b = 1\n"),
        ("c.lua", "-- C.\nlocal c = 1\n"),
        ("e.lua", "# E.\ne() { :; }\n"),
        ("f.lua", "-- F.\nlocal f = 1\n"),
        ("README.md", "# readme\n"),
    ]);
    let xdg = temp("xdg");
    write_config(
        &xdg,
        &format!("{LUA2}\n[overrides]\n\"c.lua\" = \"lua2\"\n\"e.lua\" = \"lua2\"\n"),
    );
    let run = extract_cli(
        &repo,
        &["--lang", "b.txt=lua2", "--lang", "e.lua=bash"],
        &xdg_env(&xdg),
        &repo,
    );
    assert_eq!(run.code, 1, "{}", run.stderr);
    for (path, dialect) in [
        ("a.lua2", "lua2"),
        ("b.txt", "lua2-by-override"),
        ("c.lua", "lua2-by-override"),
    ] {
        let side = run.after(path);
        assert_eq!(side["status"], "parser_not_installed", "{path}: {side}");
        assert_eq!(side["language"], "lua2");
        assert_eq!(side["dialect"], dialect, "{path}");
        let detail = side["detail"].as_str().unwrap();
        assert!(detail.contains("rotter parser install lua2"), "{detail}");
        assert!(detail.contains("user approval"), "{detail}");
    }
    // --lang beats [overrides], which beats builtin extensions.
    assert_eq!(run.after("e.lua")["dialect"], "bash-by-override");
    assert_eq!(run.status("e.lua"), "ok");
    assert_eq!(run.status("f.lua"), "ok");
    assert_eq!(run.status("README.md"), "not_in_scope");
    assert_eq!(run.report["complete"], false);

    let plain = extract_cli(&repo, &[], &xdg_env(&xdg), &repo);
    assert_eq!(plain.status("b.txt"), "not_in_scope");
    let unknown = extract_cli(&repo, &["--lang", "b.txt=lua3"], &xdg_env(&xdg), &repo);
    assert_eq!(unknown.code, 2);
    assert!(unknown.stderr.contains("unknown --lang language: lua3"));
    for dir in [repo, xdg] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn invalid_config_is_an_error() {
    let repo = repo(&[("a.go", "package p\n")]);
    let xdg = temp("xdg");
    for text in [
        "parse_timeout_seconds = 3601\n".to_owned(),
        "parse_timeout_seconds = \"60\"\n".to_owned(),
        LUA2.replace("[\"lua2\"]", "[\"lua\"]"),
        "[overrides]\n\"*.go\" = \"python\"\n".to_owned(),
    ] {
        write_config(&xdg, &text);
        let run = extract_cli(&repo, &[], &xdg_env(&xdg), &repo);
        assert_eq!(run.code, 2, "{text}");
        assert!(run.stderr.contains("config.toml"), "{}", run.stderr);
    }
    for dir in [repo, xdg] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn parser_install_stops_at_a_refused_config_and_parser_list_does_not() {
    let xdg = temp("xdg");
    let path = write_config(&xdg, LUA2);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o664)).unwrap();
    let parser = |command: &str| {
        Command::new(env!("CARGO_BIN_EXE_rotter"))
            .args(["parser", command])
            .current_dir(&xdg)
            .envs([("XDG_CONFIG_HOME", &xdg), ("XDG_CACHE_HOME", &xdg)])
            .output()
            .unwrap()
    };
    let note = format!("config {} refused: ", path.display());
    let (install, list) = (parser("install"), parser("list"));
    for output in [&install, &list] {
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(&note), "{stderr}");
    }
    // The note is the error itself: rotter does not go on to look for grammars to install.
    let error = String::from_utf8_lossy(&install.stderr);
    assert_eq!(error.lines().count(), 1, "{error}");
    assert!(error.starts_with(&format!("rotter: {note}")), "{error}");
    assert_eq!(install.status.code(), Some(2));
    assert!(install.stdout.is_empty(), "{install:?}");
    assert!(!xdg.join("rotter/parsers").exists());
    assert_eq!(list.status.code(), Some(0));
    assert!(!String::from_utf8_lossy(&list.stdout).contains("lua2"));
    fs::remove_dir_all(xdg).unwrap();
}

#[test]
fn untrusted_or_repository_config_is_ignored_with_a_note() {
    let repo = repo(&[("a.lua2", "-- A.\nlocal a = 1\n")]);
    let xdg = temp("xdg");
    let path = write_config(&xdg, LUA2);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o664)).unwrap();
    let run = extract_cli(&repo, &[], &xdg_env(&xdg), &repo);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stderr.contains("refused"), "{}", run.stderr);
    assert!(run.stderr.contains("external languages disabled"));
    assert_eq!(run.status("a.lua2"), "not_in_scope");

    let inside = repo.join(".config");
    write_config(&inside, LUA2);
    let run = extract_cli(&repo, &[], &xdg_env(&inside), &repo);
    assert!(
        run.stderr.contains("inside the repository"),
        "{}",
        run.stderr
    );
    assert_eq!(run.status("a.lua2"), "not_in_scope");
    let linked = temp("linked");
    fs::create_dir_all(linked.join("rotter")).unwrap();
    symlink(
        inside.join("rotter/config.toml"),
        linked.join("rotter/config.toml"),
    )
    .unwrap();
    let run = extract_cli(&repo, &[], &xdg_env(&linked), &repo);
    assert!(
        run.stderr.contains("inside the repository"),
        "{}",
        run.stderr
    );
    assert_eq!(run.status("a.lua2"), "not_in_scope");
    for dir in [repo, xdg, linked] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn a_config_directory_linked_into_the_repository_is_off() {
    let repo = repo(&[("a.lua2", "-- A.\nlocal a = 1\n")]);
    // The file the repository's link points at is outside it and trusted.
    let outside = temp("outside");
    let target = write_config(&outside, LUA2);
    fs::create_dir(repo.join("cfgdir")).unwrap();
    symlink(&target, repo.join("cfgdir/config.toml")).unwrap();
    let xdg = temp("xdg");
    symlink(repo.join("cfgdir"), xdg.join("rotter")).unwrap();
    let run = extract_cli(&repo, &[], &xdg_env(&xdg), &repo);
    assert!(
        run.stderr.contains("inside the repository"),
        "{}",
        run.stderr
    );
    assert_eq!(run.status("a.lua2"), "not_in_scope");
    for dir in [repo, outside, xdg] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn a_repository_link_reached_through_an_alias_of_the_repository_turns_the_config_off() {
    let repo = repo(&[("a.lua2", "-- A.\nlocal a = 1\n")]);
    // The repository's `cfglink` chooses the config directory, which is outside and trusted;
    // the config path names the repository only through `alias`, a link from outside.
    let outside = temp("outside");
    write_config(&outside, LUA2);
    symlink(&outside, repo.join("cfglink")).unwrap();
    let aliases = temp("alias");
    let alias = aliases.join("repo");
    symlink(&repo, &alias).unwrap();
    let run = extract_cli(&repo, &[], &xdg_env(&alias.join("cfglink")), &repo);
    assert!(
        run.stderr.contains("inside the repository"),
        "{}",
        run.stderr
    );
    assert_eq!(run.status("a.lua2"), "not_in_scope");
    for dir in [repo, outside, aliases] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn a_directory_link_in_the_repository_anywhere_on_the_way_turns_the_config_off() {
    // Canonical, so that no alias of the temporary directory (/var on macOS) adds links to the
    // 35-link chain below.
    let repo = fs::canonicalize(repo(&[("a.lua2", "-- A.\nlocal a = 1\n")])).unwrap();
    // The config is outside and trusted; each path reaches it through a link kept in the
    // repository that is not on the path itself, only on a link target.
    let outside = fs::canonicalize(temp("outside")).unwrap();
    write_config(&outside, LUA2);
    let links = fs::canonicalize(temp("links")).unwrap();
    symlink(&outside, repo.join("cfglink")).unwrap();
    symlink(repo.join("cfglink"), links.join("home")).unwrap();
    symlink(outside.join("rotter"), repo.join("rotter-cfg")).unwrap();
    fs::create_dir(links.join("dir")).unwrap();
    symlink(repo.join("rotter-cfg"), links.join("dir/rotter")).unwrap();
    // The same through 35 links, more than macOS resolves in one realpath (MAXSYMLINKS is 32) and
    // within the 40 links rotter follows.
    fs::create_dir(links.join("chain")).unwrap();
    symlink(outside.join("rotter"), repo.join("c34")).unwrap();
    for hop in 1..34 {
        symlink(format!("c{}", hop + 1), repo.join(format!("c{hop}"))).unwrap();
    }
    symlink(repo.join("c1"), links.join("chain/rotter")).unwrap();
    for xdg in ["home", "dir", "chain"].map(|name| links.join(name)) {
        let run = extract_cli(&repo, &[], &xdg_env(&xdg), &repo);
        assert!(
            run.stderr.contains("reached through it"),
            "{}: {}",
            xdg.display(),
            run.stderr
        );
        assert_eq!(run.status("a.lua2"), "not_in_scope", "{}", xdg.display());
    }
    for dir in [repo, outside, links] {
        fs::remove_dir_all(dir).unwrap();
    }
}

/// /System/Volumes/Data on macOS is a firmlink, not a symlink: no path comparison sees the
/// repository through it, only the directory's identity.
#[cfg(target_os = "macos")]
#[test]
fn a_config_in_the_repository_named_through_a_firmlink_is_off() {
    let repo = fs::canonicalize(repo(&[("a.lua2", "-- A.\nlocal a = 1\n")])).unwrap();
    write_config(&repo.join(".config"), LUA2);
    let data = Path::new("/System/Volumes/Data");
    let xdg = data.join(repo.strip_prefix("/").unwrap()).join(".config");
    let run = extract_cli(&repo, &[], &xdg_env(&xdg), &repo);
    assert!(
        run.stderr.contains("inside the repository"),
        "{}",
        run.stderr
    );
    assert_eq!(run.status("a.lua2"), "not_in_scope");
    fs::remove_dir_all(repo).unwrap();
}

#[test]
fn the_outer_repository_of_a_nested_repository_does_not_turn_the_config_off() {
    let outer = repo(&[("x.txt", "x\n")]);
    write_config(&outer.join(".config"), LUA2);
    let inner = outer.join("inner");
    fs::create_dir(&inner).unwrap();
    fs::write(inner.join("a.lua2"), "-- A.\nlocal a = 1\n").unwrap();
    git(&inner, &["init", "-q", "-b", "main"]);
    git(&inner, &["add", "-A"]);
    git(&inner, &["commit", "-q", "-m", "c"]);
    let run = extract_cli(&inner, &[], &xdg_env(&outer.join(".config")), &inner);
    assert!(
        !run.stderr.contains("inside the repository"),
        "{}",
        run.stderr
    );
    assert_eq!(
        run.status("a.lua2"),
        "parser_not_installed",
        "{}",
        run.stderr
    );
    fs::remove_dir_all(outer).unwrap();
}

#[test]
fn a_link_kept_in_the_repository_on_the_way_to_the_config_turns_it_off() {
    let repo = repo(&[("a.lua2", "-- A.\nlocal a = 1\n")]);
    // The config directory and the final file are outside; only the middle link is inside.
    let outside = temp("outside");
    let target = write_config(&outside, LUA2);
    symlink(&target, repo.join("x")).unwrap();
    let xdg = temp("xdg");
    fs::create_dir(xdg.join("rotter")).unwrap();
    // Relative, so the hop must be resolved against the link's own directory.
    let relative = Path::new("../..").join(repo.file_name().unwrap()).join("x");
    symlink(&relative, xdg.join("rotter/config.toml")).unwrap();
    let run = extract_cli(&repo, &[], &xdg_env(&xdg), &repo);
    assert!(
        run.stderr.contains("inside the repository"),
        "{}",
        run.stderr
    );
    assert_eq!(run.status("a.lua2"), "not_in_scope");
    for dir in [repo, outside, xdg] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn a_missing_config_under_an_untrusted_directory_is_not_a_note() {
    let repo = repo(&[("a.go", "package p\n"), ("a.lua2", "local a = 1\n")]);
    let xdg = temp("xdg");
    fs::set_permissions(&xdg, fs::Permissions::from_mode(0o775)).unwrap();
    let run = extract_cli(&repo, &[], &xdg_env(&xdg), &repo);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(!run.stderr.contains("refused"), "{}", run.stderr);
    let config = write_config(&xdg, LUA2);
    let run = extract_cli(&repo, &[], &xdg_env(&xdg), &repo);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let refused = format!("config {} refused: ", config.display());
    assert!(run.stderr.contains(&refused), "{}", run.stderr);
    assert!(
        run.stderr.ends_with("; external languages disabled\n"),
        "{}",
        run.stderr
    );
    assert_eq!(run.status("a.go"), "ok");
    assert_eq!(run.status("a.lua2"), "not_in_scope");
    for dir in [repo, xdg] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn relative_language_paths_are_relative_to_the_config_directory() {
    // Like home-manager: the config directory holds a link to a file kept elsewhere.
    let store = temp("store");
    let stored = store.join("cfg.toml");
    fs::write(&stored, LUA2).unwrap();
    fs::set_permissions(&stored, fs::Permissions::from_mode(0o644)).unwrap();
    let xdg = temp("xdg");
    fs::create_dir(xdg.join("rotter")).unwrap();
    symlink(&stored, xdg.join("rotter/config.toml")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rotter"))
        .args(["parser", "list"])
        .env("XDG_CONFIG_HOME", &xdg)
        .env("XDG_CACHE_HOME", &xdg)
        .output()
        .unwrap();
    let list: Value = serde_json::from_slice(&output.stdout).unwrap();
    let lua2 = list["parsers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|parser| parser["name"] == "lua2")
        .unwrap_or_else(|| panic!("{list}"));
    assert_eq!(
        lua2["source"],
        xdg.join("rotter/lua-src").display().to_string(),
        "{lua2}"
    );
    for dir in [store, xdg] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn relative_xdg_config_home_is_ignored() {
    let repo = repo(&[("a.lua2", "-- A.\nlocal a = 1\n")]);
    let home = temp("home");
    write_config(&home.join(".config"), LUA2);
    // Used if the relative value were honoured: an invalid config in the working directory.
    write_config(&repo.join("rel"), "parse_timeout_seconds = 0\n");
    let env = [
        ("HOME", Some(home.as_path())),
        ("XDG_CONFIG_HOME", Some(Path::new("rel"))),
    ];
    let run = extract_cli(&repo, &[], &env, &repo);
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(run.status("a.lua2"), "parser_not_installed");
    for dir in [repo, home] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn without_home_no_config_is_read_from_the_working_directory() {
    let repo = repo(&[("a.lua2", "-- A.\nlocal a = 1\n")]);
    let cwd = temp("cwd");
    write_config(&cwd.join(".config"), LUA2);
    fs::create_dir_all(cwd.join(".cache/rotter/parsers")).unwrap();
    fs::write(
        cwd.join(".cache/rotter/parsers/lua2.dylib"),
        "not a library",
    )
    .unwrap();
    let env = [
        ("HOME", None),
        ("XDG_CONFIG_HOME", None),
        ("XDG_CACHE_HOME", None),
    ];
    let run = extract_cli(&repo, &[], &env, &cwd);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stderr.contains("no config location"), "{}", run.stderr);
    assert_eq!(run.status("a.lua2"), "not_in_scope");
    for dir in [repo, cwd] {
        fs::remove_dir_all(dir).unwrap();
    }
}

fn options(mode: Mode) -> Options {
    let mut options = Options::new(mode);
    options.include_untracked = true;
    options
}

#[test]
fn a_yaml_file_too_deep_for_its_grammar_is_reported_and_the_rest_extracted() {
    // Issue #28: the scanner of a file nested 253 deep aborted the whole process.
    let deep: String = (0..253)
        .map(|level| format!("{}k{level}:\n", "  ".repeat(level)))
        .chain([format!("{}v: 1\n", "  ".repeat(253))])
        .collect();
    let shallow = "# note\nk: 1\n";
    let repo = repo(&[("a.yaml", shallow), ("b.yaml", &deep), ("c.yaml", shallow)]);
    let report = extract(&repo, &options(Mode::Full)).unwrap();
    assert!(!report.complete);
    let after = |path: &str| {
        report
            .json
            .get("files")
            .as_arr()
            .iter()
            .find(|file| file.get("new_path").as_str() == Some(path))
            .unwrap()
            .get("after")
            .clone()
    };
    assert_eq!(after("b.yaml").get("status").as_str(), Some("parse_error"));
    assert_eq!(
        after("b.yaml").get("detail").as_str(),
        Some("source is nested too deep for the grammar")
    );
    for path in ["a.yaml", "c.yaml"] {
        assert_eq!(after(path).get("status").as_str(), Some("ok"), "{path}");
    }
    fs::remove_dir_all(repo).unwrap();
}

#[test]
fn zero_parse_timeout_reports_every_in_scope_side() {
    let repo = repo(&[
        ("a.go", "package p\n\n// F.\nfunc F() {}\n"),
        ("b.lua", "-- G.\nlocal function g() end\n"),
        ("README.md", "# readme\n"),
    ]);
    let status = |report: &rotter::Report, path: &str| {
        let file = report
            .json
            .get("files")
            .as_arr()
            .iter()
            .find(|file| file.get("new_path").as_str() == Some(path))
            .unwrap();
        file.get("after").get("status").as_str().unwrap().to_owned()
    };
    let mut timed = options(Mode::Full);
    timed.parse_timeout = Duration::ZERO;
    let report = extract(&repo, &timed).unwrap();
    assert!(!report.complete);
    assert_eq!(status(&report, "a.go"), "parse_timeout");
    assert_eq!(status(&report, "b.lua"), "parse_timeout");
    assert_eq!(status(&report, "README.md"), "not_in_scope");
    let detail = report.json.get("files").as_arr()[1]
        .get("after")
        .get("detail");
    assert!(
        detail.as_str().unwrap().contains("parse_timeout_seconds"),
        "{detail}"
    );

    let report = extract(&repo, &options(Mode::Full)).unwrap();
    assert!(report.complete, "{}", report.json);
    assert_eq!(status(&report, "a.go"), "ok");
    assert_eq!(
        report.json.get("files").as_arr()[1]
            .get("after")
            .get("units")
            .as_arr()
            .len(),
        1
    );
    fs::remove_dir_all(repo).unwrap();
}

#[test]
fn passed_run_deadline_skips_remaining_files() {
    let repo = repo(&[
        ("a.go", "package p\n\n// F.\nfunc F() {}\n"),
        ("b.lua", "-- G.\nlocal function g() end\n"),
    ]);
    fs::write(
        repo.join("a.go"),
        "package p\n\n// F.\nfunc F() { _ = 1 }\n",
    )
    .unwrap();
    fs::write(
        repo.join("b.lua"),
        "-- G.\nlocal function g() return 1 end\n",
    )
    .unwrap();
    let mut late = options(Mode::Worktree);
    late.deadline = Some(Instant::now());
    let report = extract(&repo, &late).unwrap();
    assert!(!report.complete);
    let files = report.json.get("files").as_arr();
    assert_eq!(files.len(), 2);
    for file in files {
        for side in ["before", "after"] {
            assert_eq!(
                file.get(side).get("status").as_str(),
                Some("parse_timeout"),
                "{file}"
            );
            assert_eq!(
                file.get(side).get("detail").as_str(),
                Some("skipped: the run's time budget ran out before this file"),
            );
        }
        assert!(file.get("hunks").as_arr().is_empty(), "no diff was run");
    }
    fs::remove_dir_all(repo).unwrap();
}

#[test]
fn statuses_of_the_sides_after_a_passed_run_deadline() {
    let repo = repo(&[
        ("a.go", "package p\n"),
        ("gone.lua", "-- G.\n"),
        ("n.md", "one\n"),
        ("script", "#!/bin/sh\necho 1\n"),
    ]);
    symlink("a.go", repo.join("l")).unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "link"]);
    fs::write(repo.join("a.go"), "package p\n// F.\n").unwrap();
    fs::write(repo.join("n.md"), "two\n").unwrap();
    fs::write(repo.join("script"), "#!/bin/sh\necho 2\n").unwrap();
    fs::write(repo.join("new.go"), "package p\n").unwrap();
    fs::remove_file(repo.join("gone.lua")).unwrap();
    fs::remove_file(repo.join("l")).unwrap();
    symlink("n.md", repo.join("l")).unwrap();
    git(&repo, &["add", "-A"]);
    let sub = format!("160000,{},sub", "1".repeat(40));
    git(&repo, &["update-index", "--add", "--cacheinfo", &sub]);
    let mut late = options(Mode::Staged);
    late.deadline = Some(Instant::now());
    let report = extract(&repo, &late).unwrap();
    let files = report.json.get("files").as_arr();
    let statuses = |path: &str| {
        let file = files
            .iter()
            .find(|file| {
                file.get("new_path").as_str() == Some(path)
                    || file.get("old_path").as_str() == Some(path)
            })
            .unwrap_or_else(|| panic!("no {path} in {}", report.json));
        ["before", "after"].map(|side| file.get(side).get("status").as_str().map(str::to_owned))
    };
    assert!(
        files
            .iter()
            .all(|file| file.get("hunks").as_arr().is_empty()),
        "{}",
        report.json
    );
    let timeout = || Some("parse_timeout".to_owned());
    let skipped = |status: &str| Some(status.to_owned());
    assert_eq!(statuses("a.go"), [timeout(), timeout()]);
    assert_eq!(statuses("script"), [timeout(), timeout()]);
    assert_eq!(statuses("new.go"), [None, timeout()]);
    assert_eq!(statuses("gone.lua"), [timeout(), None]);
    assert_eq!(
        statuses("n.md"),
        [skipped("not_in_scope"), skipped("not_in_scope")]
    );
    assert_eq!(
        statuses("l"),
        [skipped("skipped_symlink"), skipped("skipped_symlink")]
    );
    assert_eq!(statuses("sub"), [None, skipped("skipped_submodule")]);
    fs::remove_dir_all(repo).unwrap();
}

#[test]
fn a_dialect_a_conflict_and_an_untracked_link_after_a_passed_run_deadline() {
    let repo = repo(&[("a.zsh", "echo 1\n"), ("c.go", "package p\n")]);
    let blob = |text: &str| {
        fs::write(repo.join("blob"), text).unwrap();
        let output = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["hash-object", "-w", "blob"])
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        fs::remove_file(repo.join("blob")).unwrap();
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    fs::write(repo.join("a.zsh"), "echo 2\n").unwrap();
    git(&repo, &["add", "-A"]);
    let stages: String = [(1, "package p\n"), (2, "package q\n"), (3, "package r\n")]
        .map(|(stage, text)| format!("100644 {} {stage}\tc.go\n", blob(text)))
        .concat();
    git(&repo, &["rm", "-q", "--cached", "c.go"]);
    let mut index = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["update-index", "--index-info"])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut index.stdin.take().unwrap(), stages.as_bytes()).unwrap();
    assert!(index.wait().unwrap().success());
    symlink("a.zsh", repo.join("link.go")).unwrap();
    symlink("a.zsh", repo.join("link.md")).unwrap();
    symlink("a.zsh", repo.join("link")).unwrap();
    let after = |mode: Mode, path: &str| {
        let mut late = options(mode);
        late.include_untracked = true;
        late.deadline = Some(Instant::now());
        let report = extract(&repo, &late).unwrap();
        let files = report.json.get("files").as_arr();
        let file = files
            .iter()
            .find(|file| file.get("new_path").as_str() == Some(path))
            .unwrap_or_else(|| panic!("no {path} in {}", report.json));
        assert!(file.get("hunks").as_arr().is_empty(), "{path}");
        file.get("after").get("status").as_str().map(str::to_owned)
    };
    let timeout = Some("parse_timeout".to_owned());
    assert_eq!(after(Mode::Staged, "a.zsh"), timeout);
    assert_eq!(after(Mode::Staged, "c.go"), Some("unmerged".to_owned()));
    assert_eq!(after(Mode::Worktree, "c.go"), timeout);
    assert_eq!(after(Mode::Worktree, "link.go"), timeout);
    assert_eq!(after(Mode::Worktree, "link"), timeout);
    assert_eq!(
        after(Mode::Worktree, "link.md"),
        Some("not_in_scope".to_owned())
    );
    fs::remove_dir_all(repo).unwrap();
}
