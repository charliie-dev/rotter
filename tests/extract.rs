use rotter::json::Json;
use rotter::{Mode, Options, Report, extract};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// The git rotter picks from PATH, so the setup and the extraction use the same one; the first
/// `git` on PATH can be one rotter refuses (a group-writable Homebrew `bin`).
fn git_program() -> &'static Path {
    static GIT: OnceLock<PathBuf> = OnceLock::new();
    GIT.get_or_init(|| {
        rotter::trusted_git(std::env::var_os("PATH").as_deref()).expect("a trusted git on PATH")
    })
}

struct Repo(PathBuf, Vec<(String, Arc<rotter::Grammar>, String)>);

impl Repo {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "rotter-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        let repo = Self(path, Vec::new());
        repo.git(&["init", "-q", "-b", "main"]);
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new(git_program())
            .arg("-C")
            .arg(&self.0)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_NAME", "test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn write(&self, path: &str, content: &str) {
        let full = self.0.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", "commit"]);
    }

    fn extract(&self, mode: Mode, include_untracked: bool) -> Report {
        self.extract_in(&self.0, mode, include_untracked, &[])
    }

    fn extract_in(
        &self,
        dir: &Path,
        mode: Mode,
        include_untracked: bool,
        paths: &[&str],
    ) -> Report {
        let mut options = Options::new(mode);
        options.include_untracked = include_untracked;
        options.paths = paths.iter().map(|path| path.to_string()).collect();
        options.languages = self.1.clone();
        let report = extract(dir, &options).unwrap();
        self.check_ranges(&report.json);
        report
    }

    fn check_ranges(&self, report: &Json) {
        for file in report.get("files").as_arr() {
            for key in ["before", "after"] {
                let side = file.get(key);
                if !matches!(side.get("status").as_str(), Some("ok" | "partial")) {
                    continue;
                }
                let blob = side.get("blob").as_str().unwrap();
                let content = if key == "after" && report.get("after").as_str() == Some("worktree")
                {
                    fs::read_to_string(self.0.join(side.get("path").as_str().unwrap())).unwrap()
                } else {
                    self.git(&["cat-file", "blob", blob])
                };
                let hashed = Command::new("git")
                    .args(["hash-object", "--no-filters", "--stdin"])
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::piped())
                    .spawn()
                    .and_then(|mut child| {
                        use std::io::Write;
                        child.stdin.take().unwrap().write_all(content.as_bytes())?;
                        child.wait_with_output()
                    })
                    .unwrap();
                assert_eq!(String::from_utf8(hashed.stdout).unwrap().trim(), blob);
                for unit in side.get("units").as_arr() {
                    check_text(&content, unit);
                    for comment in unit.get("comments").as_arr() {
                        check_text(&content, comment);
                    }
                }
            }
        }
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn new_paths(report: &Json) -> Vec<&str> {
    (report.get("files").as_arr().iter())
        .map(|file| file.get("new_path").as_str().unwrap())
        .collect()
}

fn check_text(content: &str, item: &Json) {
    let range = item.get("range");
    let bytes = range.get("bytes").as_arr();
    let lines = range.get("lines").as_arr();
    let (start, end) = (
        bytes[0].as_u64().unwrap() as usize,
        bytes[1].as_u64().unwrap() as usize,
    );
    let text = item.get("text").as_str().unwrap();
    if item.get("text_truncated").as_bool() == Some(true) {
        assert!(content[start..end].starts_with(text) && text.len() < end - start);
    } else {
        assert_eq!(&content[start..end], text);
    }
    let line_of = |offset: usize| content[..offset].matches('\n').count() + 1;
    assert_eq!(lines[0].as_u64().unwrap() as usize, line_of(start));
    let last = content[start..end].trim_end_matches('\n');
    assert_eq!(
        lines[1].as_u64().unwrap() as usize,
        line_of(start + last.len())
    );
}

fn file<'a>(report: &'a Json, path: &str) -> &'a Json {
    report
        .get("files")
        .as_arr()
        .iter()
        .find(|file| {
            file.get("new_path").as_str() == Some(path)
                || file.get("old_path").as_str() == Some(path)
        })
        .unwrap_or_else(|| panic!("no file {path} in {report}"))
}

fn unit<'a>(side: &'a Json, name: &str) -> &'a Json {
    side.get("units")
        .as_arr()
        .iter()
        .find(|unit| unit.get("name").as_str() == Some(name))
        .unwrap_or_else(|| panic!("no unit {name} in {side}"))
}

fn comment<'a>(unit: &'a Json, text: &str) -> (&'a str, bool, Option<&'a str>) {
    let found = unit
        .get("comments")
        .as_arr()
        .iter()
        .find(|comment| comment.get("text").as_str().map(str::trim_end) == Some(text))
        .unwrap_or_else(|| panic!("no comment {text:?} in {unit}"));
    (
        found.get("relation").as_str().unwrap(),
        found.get("changed").as_bool().unwrap(),
        found.get("directive").as_str(),
    )
}

fn has_comment(unit: &Json, text: &str) -> bool {
    unit.get("comments")
        .as_arr()
        .iter()
        .any(|comment| comment.get("text").as_str().map(str::trim_end) == Some(text))
}

#[test]
fn unchanged_leading_comment_far_from_a_code_change_is_reported() {
    let repo = Repo::new();
    let body = "\tvalue += 0\n".repeat(80);
    repo.write(
        "count.go",
        &format!("package p\n\n// Count returns one.\nfunc Count() int {{\n\tvalue := 0\n{body}\treturn value + 1\n}}\n"),
    );
    repo.commit();
    repo.write(
        "count.go",
        &format!("package p\n\n// Count returns one.\nfunc Count() int {{\n\tvalue := 0\n{body}\treturn value + 2\n}}\n"),
    );
    let report = repo.extract(Mode::Worktree, false);
    assert!(report.complete);
    let after = file(&report.json, "count.go").get("after");
    let count = unit(after, "Count");
    assert_eq!(count.get("changed_lines").as_arr(), [Json::Num(86)]);
    assert_eq!(
        comment(count, "// Count returns one."),
        ("leading", false, None)
    );
}

#[test]
fn comment_only_change_maps_to_the_documented_unit() {
    let repo = Repo::new();
    repo.write(
        "lib.rs",
        "/// Adds one.\n#[inline]\nfn add(x: i32) -> i32 {\n    x + 1\n}\n",
    );
    repo.commit();
    repo.write(
        "lib.rs",
        "/// Adds two.\n#[inline]\nfn add(x: i32) -> i32 {\n    x + 1\n}\n",
    );
    let report = repo.extract(Mode::Worktree, false);
    let after = file(&report.json, "lib.rs").get("after");
    let add = unit(after, "add");
    assert_eq!(
        add.get("range").get("lines").as_arr(),
        [Json::Num(2), Json::Num(5)]
    );
    assert_eq!(comment(add, "/// Adds two."), ("leading", true, None));
    assert!(
        add.get("text")
            .as_str()
            .unwrap()
            .starts_with("#[inline]\nfn add"),
        "{add}"
    );
}

#[test]
fn seven_languages_relate_leading_inside_trailing_and_enclosing_comments() {
    let repo = Repo::new();
    let files = [
        (
            "a.go",
            "package p\n\n// T is a type.\ntype T struct {\n\t// A field.\n\tA int // trailing\n}\n\n// F does it.\n//\n//go:noinline\nfunc (t T) F() int {\n\t// inner\n\treturn 1\n}\n",
        ),
        (
            "a.lua",
            "local M = {}\n--- Adds.\n---@param a number\nfunction M.add(a)\n  -- inner\n  return a + 1\nend\nreturn M\n",
        ),
        (
            "a.nix",
            "{ pkgs, ... }:\n{\n  # the name\n  name = \"x\"; # trailing\n  nested = {\n    # inner\n    a = 1;\n  };\n}\n",
        ),
        (
            "a.sh",
            "#!/usr/bin/env bash\n# shellcheck disable=SC2034\n# greet prints\ngreet() {\n  # inner\n  echo hi # trailing\n}\n",
        ),
        (
            "a.yaml",
            "# top\na:\n  # before b\n  b: 1 # trailing\n  c: 2\n",
        ),
        (
            "a.toml",
            "# top\nx = 1\n# before table\n[t]\n# before k\nk = 2 # trailing\n",
        ),
        (
            "a.rs",
            "//! Module docs.\n\n/// Holder.\nstruct S {\n    /// Count.\n    n: u32, // trailing\n}\n\nimpl S {\n    /// Returns one.\n    fn one(&self) -> u32 {\n        // inner\n        1\n    }\n}\n",
        ),
    ];
    for (path, content) in files {
        repo.write(path, content);
    }
    repo.commit();
    let edits = [
        ("a.go", "return 1", "return 2"),
        ("a.go", "A int", "A int64"),
        ("a.lua", "a + 1", "a + 2"),
        ("a.nix", "\"x\"", "\"y\""),
        ("a.nix", "a = 1", "a = 2"),
        ("a.sh", "echo hi", "echo bye"),
        ("a.yaml", "b: 1", "b: 2"),
        ("a.toml", "k = 2", "k = 3"),
        ("a.rs", "n: u32", "n: u64"),
        ("a.rs", "        1\n", "        2\n"),
    ];
    for (path, from, to) in edits {
        let full = repo.0.join(path);
        let content = fs::read_to_string(&full).unwrap();
        assert!(content.contains(from), "{path}: {from}");
        fs::write(full, content.replacen(from, to, 1)).unwrap();
    }
    let report = repo.extract(Mode::Worktree, false);
    assert!(report.complete, "{}", report.json);
    let after = |path| file(&report.json, path).get("after");

    let go = after("a.go");
    let method = unit(go, "F");
    assert_eq!(
        comment(method, "// F does it.\n//"),
        ("leading", false, None)
    );
    assert_eq!(
        comment(method, "//go:noinline"),
        ("leading", false, Some("go_directive"))
    );
    assert_eq!(comment(method, "// inner"), ("inside", false, None));
    let field = unit(go, "A");
    assert_eq!(comment(field, "// A field."), ("leading", false, None));
    assert_eq!(comment(field, "// trailing"), ("trailing", true, None));
    assert_eq!(
        comment(field, "// T is a type."),
        ("enclosing_leading", false, None)
    );

    let lua = unit(after("a.lua"), "M.add");
    assert_eq!(comment(lua, "--- Adds."), ("leading", false, None));
    assert_eq!(
        comment(lua, "---@param a number"),
        ("leading", false, Some("lua_annotation"))
    );
    assert_eq!(comment(lua, "-- inner"), ("inside", false, None));

    let nix = after("a.nix");
    let name = unit(nix, "name");
    assert_eq!(comment(name, "# the name"), ("leading", false, None));
    assert_eq!(comment(name, "# trailing"), ("trailing", true, None));
    let a = unit(nix, "a");
    assert_eq!(comment(a, "# inner"), ("leading", false, None));

    let bash = unit(after("a.sh"), "greet");
    assert_eq!(
        comment(bash, "# shellcheck disable=SC2034"),
        ("leading", false, Some("shellcheck_directive"))
    );
    assert_eq!(comment(bash, "# greet prints"), ("leading", false, None));
    assert_eq!(comment(bash, "# trailing"), ("inside", true, None));
    assert!(!has_comment(bash, "#!/usr/bin/env bash"));

    let yaml = unit(after("a.yaml"), "b");
    assert_eq!(comment(yaml, "# before b"), ("leading", false, None));
    assert_eq!(comment(yaml, "# trailing"), ("trailing", true, None));
    assert_eq!(comment(yaml, "# top"), ("enclosing_leading", false, None));

    let toml = unit(after("a.toml"), "k");
    assert_eq!(comment(toml, "# before k"), ("leading", false, None));
    assert_eq!(comment(toml, "# trailing"), ("inside", true, None));
    assert_eq!(
        comment(toml, "# before table"),
        ("enclosing_leading", false, None)
    );

    let rust = after("a.rs");
    let one = unit(rust, "one");
    assert_eq!(comment(one, "/// Returns one."), ("leading", false, None));
    assert_eq!(comment(one, "// inner"), ("inside", false, None));
    assert!(!has_comment(one, "//! Module docs."));
    let n = unit(rust, "n");
    assert_eq!(comment(n, "/// Count."), ("leading", false, None));
    assert_eq!(
        comment(n, "/// Holder."),
        ("enclosing_leading", false, None)
    );
    assert_eq!(comment(n, "// trailing"), ("trailing", true, None));
}

#[test]
fn deleted_function_is_reported_on_the_before_side() {
    let repo = Repo::new();
    repo.write(
        "a.rs",
        "/// Keep.\nfn keep() {}\n\n/// Gone.\nfn gone() {}\n",
    );
    repo.commit();
    repo.write("a.rs", "/// Keep.\nfn keep() {}\n");
    let report = repo.extract(Mode::Worktree, false);
    let entry = file(&report.json, "a.rs");
    let gone = unit(entry.get("before"), "gone");
    assert_eq!(comment(gone, "/// Gone."), ("leading", true, None));
    assert_eq!(entry.get("after").get("units").as_arr(), []);
}

#[test]
fn removed_lines_inside_a_function_select_the_after_function() {
    let repo = Repo::new();
    repo.write("a.go", "package p\n\n// Sum adds a and b.\nfunc Sum(a, b int) int {\n\ts := a\n\ts += b\n\treturn s\n}\n");
    repo.commit();
    repo.write(
        "a.go",
        "package p\n\n// Sum adds a and b.\nfunc Sum(a, b int) int {\n\ts := a\n\treturn s\n}\n",
    );
    let report = repo.extract(Mode::Worktree, false);
    let sum = unit(file(&report.json, "a.go").get("after"), "Sum");
    assert_eq!(sum.get("changed_lines").as_arr(), []);
    assert_eq!(
        sum.get("gaps_between_lines").as_arr(),
        [Json::Arr(vec![Json::Num(5), Json::Num(6)])]
    );
    assert_eq!(
        comment(sum, "// Sum adds a and b."),
        ("leading", false, None)
    );
}

#[test]
fn removed_doc_line_selects_the_documented_unit_on_both_sides() {
    let repo = Repo::new();
    repo.write(
        "a.rs",
        "/// Adds.\n/// Never panics.\n/// Returns x + 1.\nfn add(x: u8) -> u8 {\n    x + 1\n}\n",
    );
    repo.commit();
    repo.write(
        "a.rs",
        "/// Adds.\n/// Returns x + 1.\nfn add(x: u8) -> u8 {\n    x + 1\n}\n",
    );
    let report = repo.extract(Mode::Worktree, false);
    let entry = file(&report.json, "a.rs");
    assert_eq!(
        comment(
            unit(entry.get("before"), "add"),
            "/// Adds.\n/// Never panics.\n/// Returns x + 1."
        ),
        ("leading", true, None)
    );
    let after = unit(entry.get("after"), "add");
    assert_eq!(
        after.get("gaps_between_lines").as_arr(),
        [Json::Arr(vec![Json::Num(1), Json::Num(2)])]
    );
    assert_eq!(
        comment(after, "/// Adds.\n/// Returns x + 1."),
        ("leading", false, None)
    );
}

#[test]
fn file_deletion_addition_and_rename_keep_paths() {
    let repo = Repo::new();
    repo.write("old.lua", "-- Old.\nlocal x = 1\nreturn x\n");
    repo.write(
        "moved name.toml",
        "# Moved.\nname = \"a\"\nother = 1\nthird = 2\n",
    );
    repo.commit();
    fs::remove_file(repo.0.join("old.lua")).unwrap();
    fs::create_dir(repo.0.join("dir")).unwrap();
    repo.git(&["mv", "moved name.toml", "dir/new näme.toml"]);
    repo.write(
        "dir/new näme.toml",
        "# Moved.\nname = \"b\"\nother = 1\nthird = 2\n",
    );
    repo.write("new.nix", "# New.\n{ a = 1; }\n");
    repo.git(&["add", "new.nix"]);
    let report = repo.extract(Mode::Worktree, false);
    assert!(report.complete);

    let old = file(&report.json, "old.lua");
    assert_eq!(old.get("change").as_str(), Some("deleted"));
    assert_eq!(old.get("after"), &Json::Null);
    assert!(has_comment(
        &old.get("before").get("units").as_arr()[0],
        "-- Old."
    ));

    let moved = file(&report.json, "dir/new näme.toml");
    assert_eq!(moved.get("change").as_str(), Some("renamed"));
    assert_eq!(moved.get("old_path").as_str(), Some("moved name.toml"));
    assert_eq!(
        moved.get("before").get("path").as_str(),
        Some("moved name.toml")
    );
    assert_eq!(
        comment(unit(moved.get("after"), "name"), "# Moved."),
        ("leading", false, None)
    );

    let new = file(&report.json, "new.nix");
    assert_eq!(new.get("change").as_str(), Some("added"));
    assert_eq!(new.get("before"), &Json::Null);
}

#[test]
fn staged_and_worktree_modes_compare_different_snapshots() {
    let repo = Repo::new();
    repo.write("a.yaml", "# A.\na: 1\n# B.\nb: 1\n");
    repo.commit();
    repo.write("a.yaml", "# A.\na: 2\n# B.\nb: 1\n");
    repo.git(&["add", "a.yaml"]);
    repo.write("a.yaml", "# A.\na: 2\n# B.\nb: 2\n");

    let staged = repo.extract(Mode::Staged, false);
    assert_eq!(staged.json.get("after").as_str(), Some("index"));
    let after = file(&staged.json, "a.yaml").get("after");
    assert_eq!(after.get("units").as_arr().len(), 1);
    unit(after, "a");

    let worktree = repo.extract(Mode::Worktree, false);
    let after = file(&worktree.json, "a.yaml").get("after");
    assert_eq!(after.get("units").as_arr().len(), 2);
    assert_eq!(comment(unit(after, "b"), "# B."), ("leading", false, None));
}

#[test]
fn repository_without_head_uses_an_empty_before_snapshot() {
    let repo = Repo::new();
    repo.write("a.sh", "#!/bin/bash\n# Hi.\nhi() { echo hi; }\n");
    repo.git(&["add", "a.sh"]);
    let report = repo.extract(Mode::Staged, false);
    assert_eq!(
        report.json.get("before").get("empty_initial").as_bool(),
        Some(true)
    );
    assert_eq!(report.json.get("before").get("commit"), &Json::Null);
    let entry = file(&report.json, "a.sh");
    assert_eq!(entry.get("change").as_str(), Some("added"));
    assert_eq!(
        comment(unit(entry.get("after"), "hi"), "# Hi."),
        ("leading", true, None)
    );
}

#[test]
fn base_mode_requires_a_resolvable_revision() {
    let repo = Repo::new();
    repo.write("a.toml", "a = 1\n");
    repo.commit();
    let first = repo.git(&["rev-parse", "HEAD"]);
    repo.write("a.toml", "a = 2\n");
    repo.commit();
    repo.write("a.toml", "a = 3\n");
    let options = |rev: &str| Options::new(Mode::Base(rev.to_owned()));
    assert!(extract(&repo.0, &options("missing")).is_err());
    assert!(extract(&repo.0, &options("--output=x")).is_err());
    let report = repo.extract(Mode::Base(first.trim().to_owned()), false);
    assert_eq!(
        report.json.get("before").get("commit").as_str(),
        Some(first.trim())
    );
    let entry = file(&report.json, "a.toml");
    assert!(
        entry.get("before").get("units").as_arr()[0]
            .get("text")
            .as_str()
            == Some("a = 1")
    );
    assert!(
        entry.get("after").get("units").as_arr()[0]
            .get("text")
            .as_str()
            == Some("a = 3")
    );
}

#[test]
fn untracked_files_are_listed_unless_explicitly_included() {
    let repo = Repo::new();
    repo.write("tracked.go", "package p\n");
    repo.write(".gitignore", "ignored.go\n");
    repo.commit();
    repo.write("new.go", "package p\n\n// F.\nfunc F() {}\n");
    repo.write("ignored.go", "package p\n");

    let excluded = repo.extract(Mode::Worktree, false);
    assert_eq!(excluded.json.get("files").as_arr(), []);
    let untracked = excluded.json.get("untracked");
    assert_eq!(untracked.get("included").as_bool(), Some(false));
    assert_eq!(
        untracked.get("not_covered").as_arr(),
        [Json::Str("new.go".into())]
    );

    let included = repo.extract(Mode::Worktree, true);
    let entry = file(&included.json, "new.go");
    assert_eq!(entry.get("change").as_str(), Some("untracked_added"));
    assert_eq!(
        comment(unit(entry.get("after"), "F"), "// F."),
        ("leading", true, None)
    );
    assert!(
        included
            .json
            .get("files")
            .as_arr()
            .iter()
            .all(|file| file.get("new_path").as_str() != Some("ignored.go"))
    );
}

#[test]
fn untracked_nested_repository_is_not_covered_even_when_included() {
    let repo = Repo::new();
    repo.write("tracked.go", "package p\n");
    repo.commit();
    repo.write("nested/a.go", "package p\n");
    let nested = Command::new("git")
        .args(["init", "-q"])
        .arg(repo.0.join("nested"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status()
        .unwrap();
    assert!(nested.success());
    repo.write("new.go", "package p\n");

    for include in [false, true] {
        let report = repo.extract(Mode::Worktree, include);
        assert!(report.complete, "include {include}");
        let paths: Vec<_> = report
            .json
            .get("files")
            .as_arr()
            .iter()
            .map(|file| file.get("new_path").as_str().unwrap().to_owned())
            .collect();
        let not_covered = report.json.get("untracked").get("not_covered").as_arr();
        if include {
            assert_eq!(paths, ["new.go"]);
            assert_eq!(not_covered, [Json::Str("nested/".into())]);
        } else {
            assert!(paths.is_empty());
            assert_eq!(
                not_covered,
                [Json::Str("nested/".into()), Json::Str("new.go".into())]
            );
        }
    }
}

#[test]
fn stat_only_check_stops_at_the_run_deadline() {
    let repo = Repo::new();
    repo.write("a.go", "package p\n");
    repo.commit();
    fs::File::options()
        .write(true)
        .open(repo.0.join("a.go"))
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000))
        .unwrap();
    assert_eq!(
        repo.extract(Mode::Worktree, false)
            .json
            .get("files")
            .as_arr(),
        []
    );

    let mut options = Options::new(Mode::Worktree);
    options.deadline = Some(std::time::Instant::now());
    let report = extract(&repo.0, &options).unwrap();
    assert!(!report.complete, "kept unchecked once the deadline passed");
    assert_eq!(
        report.json.get("files").as_arr()[0]
            .get("new_path")
            .as_str(),
        Some("a.go")
    );

    let mut options = Options::new(Mode::Worktree);
    options.cancel = Some(Arc::new(std::sync::atomic::AtomicBool::new(true)));
    let report = extract(&repo.0, &options).unwrap();
    assert_eq!(
        report.json.get("files").as_arr().len(),
        1,
        "kept unchecked once the run was cancelled"
    );
}

#[test]
fn a_cancelled_run_skips_the_files_it_has_not_started() {
    let repo = Repo::new();
    repo.write("a.go", "package p\n");
    repo.commit();
    repo.write("a.go", "package p\n\n// F.\nfunc F() {}\n");
    let mut options = Options::new(Mode::Worktree);
    options.cancel = Some(Arc::new(std::sync::atomic::AtomicBool::new(true)));
    let report = extract(&repo.0, &options).unwrap();
    assert!(!report.complete);
    let file = &report.json.get("files").as_arr()[0];
    assert_eq!(
        file.get("after").get("status").as_str(),
        Some("parse_timeout"),
        "{file}"
    );
    options.cancel = Some(Arc::new(std::sync::atomic::AtomicBool::new(false)));
    assert!(extract(&repo.0, &options).unwrap().complete);
}

#[test]
fn full_mode_does_not_read_through_a_symlinked_directory() {
    let repo = Repo::new();
    repo.write("d/x.go", "package p\n\n// F.\nfunc F() {}\n");
    repo.commit();
    let outside = repo.0.with_extension("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(
        outside.join("x.go"),
        "package p\n\n// SECRET outside the repository.\nfunc F() {}\n",
    )
    .unwrap();
    fs::remove_dir_all(repo.0.join("d")).unwrap();
    std::os::unix::fs::symlink(&outside, repo.0.join("d")).unwrap();
    let report = repo.extract(Mode::Full, false);
    let text = report.json.to_string();
    assert!(!text.contains("SECRET"), "{text}");
    let file = &report.json.get("files").as_arr()[0];
    assert_eq!(
        file.get("after").get("status").as_str(),
        Some("skipped_symlink"),
        "{file}"
    );
    fs::remove_dir_all(&outside).unwrap();
}

#[test]
fn a_path_the_index_lists_outside_the_working_tree_is_not_read() {
    let repo = Repo::new();
    let name = format!(
        "{}-outside.go",
        repo.0.file_name().unwrap().to_str().unwrap()
    );
    let outside = repo.0.parent().unwrap().join(&name);
    fs::write(
        &outside,
        "package p\n\n// SECRET outside the repository.\nfunc F() {}\n",
    )
    .unwrap();
    repo.write(&format!("zz/{name}"), "package p\n");
    repo.git(&["add", "-A"]);
    // Git refuses `..` in a path it adds, so the index is rewritten: same length, and a zero
    // trailing hash, which git does not verify.
    let index_path = repo.0.join(".git/index");
    let mut index = fs::read(&index_path).unwrap();
    let legit = format!("zz/{name}").into_bytes();
    let at = index
        .windows(legit.len())
        .position(|window| window == legit.as_slice())
        .unwrap();
    index[at..at + 2].copy_from_slice(b"..");
    let len = index.len();
    index[len - 20..].fill(0);
    fs::write(&index_path, &index).unwrap();
    assert!(repo.git(&["ls-files"]).contains(&format!("../{name}")));

    let report = repo.extract(Mode::Full, false);
    let text = report.json.to_string();
    assert!(!text.contains("SECRET"), "{text}");
    assert!(!report.complete);
    let file = &report.json.get("files").as_arr()[0];
    assert_eq!(
        file.get("after").get("status").as_str(),
        Some("read_error"),
        "{file}"
    );

    // Whether something exists where the path leads does not show in the report.
    fs::remove_file(&outside).unwrap();
    let without = repo.extract(Mode::Full, false);
    assert_eq!(
        without.json.to_string(),
        text,
        "the same report without the outside file"
    );
}

#[test]
fn a_top_level_other_than_the_expected_one_is_refused() {
    let repo = Repo::new();
    repo.write("a.go", "package p\n");
    repo.commit();
    let mut options = Options::new(Mode::Worktree);
    options.expect_top = Some(PathBuf::from("/elsewhere"));
    let Err(error) = extract(&repo.0, &options) else {
        panic!("a different top level was accepted");
    };
    assert!(error.contains("not the checked repository"), "{error}");
    options.expect_top = Some(repo.0.canonicalize().unwrap());
    assert!(extract(&repo.0, &options).is_ok());
}

#[test]
fn stat_only_check_needs_no_room_in_tmpdir() {
    let repo = Repo::new();
    repo.write("a.go", &format!("package p\n{}", "// x\n".repeat(20_000)));
    repo.commit();
    fs::File::options()
        .write(true)
        .open(repo.0.join("a.go"))
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000))
        .unwrap();
    // Files rotter writes are capped at 16 blocks, far below a.go; SIGXFSZ is ignored so a write
    // past the cap fails with EFBIG instead of killing rotter.
    let output = Command::new("/bin/sh")
        .arg("-c")
        .arg("trap '' XFSZ; ulimit -f 16; exec \"$0\" extract --worktree")
        .arg(env!("CARGO_BIN_EXE_rotter"))
        .current_dir(&repo.0)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["files"], serde_json::json!([]), "{report}");
}

#[test]
fn inter_hunk_context_from_git_config_does_not_widen_hunks() {
    let repo = Repo::new();
    let source = |a: u8, c: u8| {
        format!(
            "package p\n\nfunc A() int {{\n\treturn {a}\n}}\n\nfunc B() int {{\n\treturn 2\n}}\n\n\
             func C() int {{\n\treturn {c}\n}}\n"
        )
    };
    repo.write("a.go", &source(1, 3));
    repo.commit();
    repo.write("a.go", &source(4, 5));
    let config = repo.0.join(".git/user-config");
    fs::write(
        &config,
        "[diff]\n\tinterHunkContext = 10\n\texternal = /usr/bin/false\n\tnoprefix = true\n\
         [color]\n\tui = always\n\tdiff = always\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rotter"))
        .args(["extract", "--worktree"])
        .current_dir(&repo.0)
        .env("GIT_CONFIG_GLOBAL", &config)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["files"][0]["hunks"],
        serde_json::json!([
            { "before": [4, 1], "after": [4, 1] },
            { "before": [12, 1], "after": [12, 1] }
        ])
    );
}

/// `rotter extract --worktree` in `dir` of the repository, with `config` as the user's git
/// configuration.
fn extract_with_config(repo: &Repo, dir: &str, config: &str) -> serde_json::Value {
    let path = repo.0.join(".git/user-config");
    fs::write(&path, config).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rotter"))
        .args(["extract", "--worktree"])
        .current_dir(repo.0.join(dir))
        .env("GIT_CONFIG_GLOBAL", &path)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{config}: {output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn attributes_from_git_config_do_not_change_hunks() {
    let repo = Repo::new();
    repo.write("a.go", "package p\n\nfunc A() int {\n\treturn 1\n}\n");
    repo.commit();
    repo.write("a.go", "package p\n\nfunc A() int {\n\treturn 2\n}\n");
    let attributes = repo.0.join(".git/user-attributes");
    let config = format!(
        "[core]\n\tattributesFile = {}\n[diff \"same\"]\n\ttextconv = \"echo same #\"\n",
        attributes.display()
    );
    // The first makes git treat each file as binary, the second makes both sides the same text.
    for line in ["* -diff\n", "* diff=same\n"] {
        fs::write(&attributes, line).unwrap();
        let report = extract_with_config(&repo, ".", &config);
        assert_eq!(
            report["files"][0]["hunks"],
            serde_json::json!([{ "before": [4, 1], "after": [4, 1] }]),
            "{line}"
        );
    }
}

#[test]
fn diff_relative_in_git_config_does_not_limit_the_report() {
    let repo = Repo::new();
    for path in ["a.go", "sub/b.go"] {
        repo.write(path, "package p\n");
    }
    repo.commit();
    for path in ["a.go", "sub/b.go"] {
        repo.write(path, "package q\n");
    }
    let report = extract_with_config(&repo, "sub", "[diff]\n\trelative = true\n");
    let paths: Vec<_> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["new_path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["a.go", "sub/b.go"]);
}

/// The blob has CRLF. A hash through the conversion of the user's configuration would be the one of
/// the text with LF, and the untouched file would stay in the report.
#[test]
fn line_end_conversion_does_not_keep_a_file_with_only_a_stat_change() {
    let repo = Repo::new();
    repo.write("a.go", "package p\r\n");
    repo.commit();
    fs::File::options()
        .write(true)
        .open(repo.0.join("a.go"))
        .unwrap()
        .set_modified(
            std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000),
        )
        .unwrap();
    let report = extract_with_config(&repo, ".", "[core]\n\tautocrlf = input\n");
    assert_eq!(report["files"], serde_json::json!([]));
}

#[test]
fn a_file_that_is_not_utf8_is_incomplete() {
    let repo = Repo::new();
    repo.write("a.go", "package p\n");
    repo.commit();
    fs::write(repo.0.join("a.go"), b"package p\n\n// caf\xe9\n").unwrap();
    let report = repo.extract(Mode::Worktree, false);
    assert!(!report.complete);
    let after = file(&report.json, "a.go").get("after");
    assert_eq!(after.get("status").as_str(), Some("not_utf8"));
}

#[test]
fn unicode_crlf_and_special_file_names_keep_exact_ranges() {
    let repo = Repo::new();
    repo.write(
        "dir with space/é.rs",
        "// Café ☕ returns one.\r\nfn café() -> u8 {\r\n    1\r\n}\r\n",
    );
    repo.commit();
    repo.write(
        "dir with space/é.rs",
        "// Café ☕ returns one.\r\nfn café() -> u8 {\r\n    2\r\n}\r\n",
    );
    let report = repo.extract(Mode::Worktree, false);
    assert!(report.complete);
    let cafe = unit(
        file(&report.json, "dir with space/é.rs").get("after"),
        "café",
    );
    assert_eq!(
        comment(cafe, "// Café ☕ returns one."),
        ("leading", false, None)
    );
}

#[test]
fn unreadable_inputs_make_the_report_incomplete() {
    let repo = Repo::new();
    repo.write("ok.go", "package p\n");
    repo.write("posix.sh", "#!/bin/sh\n# Prints one.\np() { echo 1; }\n");
    repo.write("z.sh", "#!/bin/zsh\necho 1\n");
    repo.write("notes.md", "# notes\n");
    repo.commit();
    repo.write("ok.go", "package p\nfunc broken( {\n");
    repo.write("posix.sh", "#!/bin/sh\n# Prints one.\np() { echo 2; }\n");
    repo.write("z.sh", "#!/bin/zsh\necho 2\n");
    repo.write("notes.md", "# changed\n");
    let report = repo.extract(Mode::Worktree, false);
    assert!(!report.complete);
    let status = |path, key| {
        file(&report.json, path)
            .get(key)
            .get("status")
            .as_str()
            .map(str::to_owned)
    };
    assert_eq!(status("ok.go", "after").as_deref(), Some("partial"));
    assert_eq!(
        status("z.sh", "after").as_deref(),
        Some("unsupported_dialect")
    );
    assert_eq!(
        file(&report.json, "z.sh").get("complete").as_bool(),
        Some(false)
    );
    let posix = file(&report.json, "posix.sh").get("after");
    assert_eq!(posix.get("status").as_str(), Some("ok"));
    assert_eq!(posix.get("dialect").as_str(), Some("sh-parsed-as-bash"));
    assert_eq!(
        comment(unit(posix, "p"), "# Prints one."),
        ("leading", false, None)
    );
    assert_eq!(status("notes.md", "after").as_deref(), Some("not_in_scope"));
    assert_eq!(
        file(&report.json, "notes.md").get("complete").as_bool(),
        Some(true)
    );
}

#[test]
fn extraction_does_not_modify_the_repository() {
    let repo = Repo::new();
    repo.write("a.go", "package p\n\n// F.\nfunc F() int { return 1 }\n");
    repo.commit();
    repo.write("a.go", "package p\n\n// F.\nfunc F() int { return 2 }\n");
    repo.write("b.go", "package p\n");
    repo.git(&["add", "b.go"]);
    repo.write("c.go", "package p\n");
    let snapshot = || {
        (
            fs::read(repo.0.join(".git/index")).unwrap(),
            repo.git(&["status", "--porcelain=v2", "-z", "--untracked-files=all"]),
            fs::read_to_string(repo.0.join("a.go")).unwrap(),
            list(&repo.0),
        )
    };
    // A stat-dirty tracked file makes `git diff <tree>` want to refresh the index.
    fs::File::options()
        .write(true)
        .open(repo.0.join("a.go"))
        .unwrap()
        .set_modified(
            std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000),
        )
        .unwrap();
    let before = snapshot();
    for mode in [Mode::Staged, Mode::Worktree, Mode::Base("HEAD".into())] {
        let untracked = !matches!(mode, Mode::Staged);
        repo.extract(mode, untracked);
    }
    assert_eq!(before, snapshot());
}

fn list(dir: &Path) -> Vec<(PathBuf, u64)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let meta = entry.metadata().unwrap();
        if meta.is_dir() {
            found.extend(list(&entry.path()));
        } else {
            found.push((entry.path(), meta.len()));
        }
    }
    found.sort();
    found
}

#[test]
fn cli_requires_an_explicit_mode_and_reports_incomplete_status() {
    let repo = Repo::new();
    repo.write("a.go", "package p\n");
    repo.commit();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_rotter"))
            .args(args)
            .current_dir(&repo.0)
            .output()
            .unwrap()
    };
    let skill = run(&["--skill"]);
    assert_eq!(skill.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(skill.stdout).unwrap(),
        include_str!("../skills/rotter-comment-review/SKILL.md")
    );
    assert_eq!(run(&["extract"]).status.code(), Some(2));
    assert_eq!(
        run(&["extract", "--staged", "--worktree"]).status.code(),
        Some(2)
    );
    assert_eq!(
        run(&["extract", "--staged", "--include-untracked"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(run(&["extract", "--base", "nope"]).status.code(), Some(2));
    assert_eq!(run(&["extract", "--base=nope"]).status.code(), Some(2));
    assert_eq!(run(&["extract", "--base=HEAD"]).status.code(), Some(0));
    let clean = run(&["extract", "--worktree"]);
    assert_eq!(clean.status.code(), Some(0));
    assert!(
        String::from_utf8(clean.stdout)
            .unwrap()
            .contains("\"complete\": true")
    );
    repo.write("a.go", "package p\nfunc broken( {\n");
    let broken = run(&["extract", "--worktree"]);
    assert_eq!(broken.status.code(), Some(1));
    assert!(
        String::from_utf8(broken.stdout)
            .unwrap()
            .contains("\"partial\"")
    );
}

#[test]
fn changed_names_pull_in_same_file_users_with_a_cap() {
    let repo = Repo::new();
    let users: String = (0..25)
        .map(|index| format!("// U{index} runs up to 3 times.\nfunc U{index}() {{ for i := 0; i < maxAttempts; i++ {{}} }}\n\n"))
        .collect();
    repo.write(
        "a.go",
        &format!("package p\n\nconst maxAttempts = 3\n\n{users}"),
    );
    repo.commit();
    repo.write(
        "a.go",
        &format!("package p\n\nconst maxAttempts = 5\n\n{users}"),
    );
    let report = repo.extract(Mode::Worktree, false);
    let units = file(&report.json, "a.go")
        .get("after")
        .get("units")
        .as_arr();
    let changed = unit(file(&report.json, "a.go").get("after"), "maxAttempts");
    assert_eq!(changed.get("selected_by").as_str(), Some("change"));
    assert_eq!(changed.get("omitted_reference_units").as_u64(), Some(5));
    assert_eq!(units.len(), 21);
    let user = unit(file(&report.json, "a.go").get("after"), "U0");
    assert_eq!(user.get("selected_by").as_str(), Some("reference"));
    assert_eq!(user.get("referenced_name").as_str(), Some("maxAttempts"));
    assert_eq!(
        comment(user, "// U0 runs up to 3 times."),
        ("leading", false, None)
    );
}

#[test]
fn changed_file_level_comments_are_their_own_unit_right_above_code() {
    let repo = Repo::new();
    repo.write("a.rs", "//! Crate docs.\nfn f() {}\n");
    repo.write("a.sh", "#!/usr/bin/env bash\nf() {\n  echo hi\n}\n");
    repo.write("b.rs", "// Regular.\n//! Inner.\nfn g() {}\n");
    repo.commit();
    repo.write("a.rs", "//! Changed crate docs.\nfn f() {}\n");
    repo.write("a.sh", "#!/bin/bash\nf() {\n  echo hi\n}\n");
    // A regular comment above a file-level one does not attach to the code below either.
    repo.write("b.rs", "// Changed regular.\n//! Inner.\nfn g() {}\n");
    let report = repo.extract(Mode::Worktree, false);
    for (path, text, directive) in [
        ("a.rs", "//! Changed crate docs.", None),
        ("a.sh", "#!/bin/bash", Some("shebang")),
        ("b.rs", "// Changed regular.", None),
    ] {
        let units = file(&report.json, path).get("after").get("units").as_arr();
        let [only] = units else {
            panic!("{path}: {units:?}");
        };
        assert!(
            only.get("kind")
                .as_str()
                .is_some_and(|kind| kind.ends_with("comment")),
            "{path}: {only}"
        );
        assert_eq!(only.get("changed_lines").as_arr()[0].as_u64(), Some(1));
        assert_eq!(comment(only, text), ("inside", true, directive), "{path}");
    }
}

#[test]
fn units_another_changed_unit_picks_up_are_not_counted_as_omitted() {
    let repo = Repo::new();
    // Two changed methods named Run: the second picks up the users past the first one's cap.
    let users: String = (0..25)
        .map(|index| format!("func U{index}() {{ _ = Run }}\n\n"))
        .collect();
    let source = |value: u8| {
        format!(
            "package p\n\ntype A struct{{}}\ntype B struct{{}}\n\nfunc (A) Run() int {{ return {value} }}\n\nfunc (B) Run() int {{ return {value} }}\n\n{users}"
        )
    };
    repo.write("a.go", &source(3));
    repo.commit();
    repo.write("a.go", &source(5));
    let report = repo.extract(Mode::Worktree, false);
    let units = file(&report.json, "a.go")
        .get("after")
        .get("units")
        .as_arr();
    assert_eq!(units.len(), 27);
    for run in units
        .iter()
        .filter(|unit| unit.get("name").as_str() == Some("Run"))
    {
        assert_eq!(
            run.get("omitted_reference_units").as_u64(),
            Some(0),
            "{run}"
        );
    }
}

#[test]
fn an_omitted_unit_stays_counted_when_only_a_nested_unit_is_selected() {
    let repo = Repo::new();
    // foo's 20 users fill its cap; `outer` uses foo too, and bar selects only the `inner`
    // function nested in it, which does not show outer's use of foo. Either declaration order.
    let users: String = (0..20)
        .map(|index| format!("fn u{index}() -> u8 {{ foo() }}\n"))
        .collect();
    let outer = "fn outer() -> u8 {\n    let x = foo();\n    fn inner() -> u8 { bar() }\n    x + inner()\n}\n";
    let source = |first: &str, second: &str, value: u8| {
        format!(
            "pub fn {first}() -> u8 {{ {value} }}\npub fn {second}() -> u8 {{ {value} }}\n{users}{outer}"
        )
    };
    repo.write("a.rs", &source("foo", "bar", 1));
    repo.write("b.rs", &source("bar", "foo", 1));
    repo.commit();
    repo.write("a.rs", &source("foo", "bar", 2));
    repo.write("b.rs", &source("bar", "foo", 2));
    let report = repo.extract(Mode::Worktree, false);
    for path in ["a.rs", "b.rs"] {
        let after = file(&report.json, path).get("after");
        let foo = unit(after, "foo");
        assert_eq!(
            foo.get("omitted_reference_units").as_u64(),
            Some(1),
            "{path}"
        );
        let inner = unit(after, "inner");
        assert_eq!(
            inner.get("selected_by").as_str(),
            Some("reference"),
            "{path}"
        );
    }
}

#[test]
fn a_changed_unit_inside_another_still_pulls_in_its_users() {
    let repo = Repo::new();
    let source = |header: &str, value: u8| {
        format!(
            "struct C;\nimpl{header} C {{\n    fn runner() -> u32 {{ {value} }}\n}}\nfn u1() {{ C::runner(); }}\nfn u2() {{ C::runner(); }}\nfn u3() {{ C::runner(); }}\n"
        )
    };
    repo.write("a.rs", &source("", 1));
    repo.commit();
    // The impl header and runner's body both change: the report keeps the impl.
    repo.write("a.rs", &source("<T>", 2));
    let report = repo.extract(Mode::Worktree, false);
    let after = file(&report.json, "a.rs").get("after");
    let users: Vec<_> = after
        .get("units")
        .as_arr()
        .iter()
        .filter(|unit| unit.get("selected_by").as_str() == Some("reference"))
        .map(|unit| {
            (
                unit.get("name").as_str().unwrap().to_owned(),
                unit.get("referenced_name").as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let expected: Vec<_> = ["u1", "u2", "u3"]
        .iter()
        .map(|name| ((*name).to_owned(), "runner".to_owned()))
        .collect();
    assert_eq!(users, expected, "{after}");
}

#[test]
fn the_declaration_order_does_not_change_which_references_are_shown() {
    let repo = Repo::new();
    let outer = "fn outer() -> u8 {\n    bar();\n    fn inner() -> u8 { foo() }\n    0\n}\n";
    let source = |first: &str, second: &str, value: u8| {
        format!(
            "pub fn {first}() -> u8 {{ {value} }}\npub fn {second}() -> u8 {{ {value} }}\n{outer}"
        )
    };
    repo.write("a.rs", &source("foo", "bar", 1));
    repo.write("b.rs", &source("bar", "foo", 1));
    repo.commit();
    repo.write("a.rs", &source("foo", "bar", 2));
    repo.write("b.rs", &source("bar", "foo", 2));
    let report = repo.extract(Mode::Worktree, false);
    for path in ["a.rs", "b.rs"] {
        let after = file(&report.json, path).get("after");
        let shown: Vec<_> = after
            .get("units")
            .as_arr()
            .iter()
            .filter(|unit| unit.get("selected_by").as_str() == Some("reference"))
            .map(|unit| unit.get("name").as_str().unwrap().to_owned())
            .collect();
        // The enclosing unit shows both uses; the nested one would leave out outer's use of bar.
        assert_eq!(shown, ["outer"], "{path}");
        for name in ["foo", "bar"] {
            let changed = unit(after, name);
            assert_eq!(
                changed.get("omitted_reference_units").as_u64(),
                Some(0),
                "{path} {name}"
            );
        }
    }
}

#[test]
fn a_user_that_holds_the_changed_unit_is_counted_not_shown() {
    let repo = Repo::new();
    // `run!();` sits in mod m itself, so its unit is the mod, which holds the changed run.
    let source =
        |value: u8| format!("mod m {{\n    pub fn run() -> u8 {{ {value} }}\n    run!();\n}}\n");
    repo.write("a.rs", &source(1));
    repo.commit();
    repo.write("a.rs", &source(2));
    let report = repo.extract(Mode::Worktree, false);
    let after = file(&report.json, "a.rs").get("after");
    let units = after.get("units").as_arr();
    assert_eq!(units.len(), 1, "{after}");
    let run = unit(after, "run");
    assert_eq!(
        run.get("omitted_reference_units").as_u64(),
        Some(1),
        "{after}"
    );
}

#[test]
fn nested_omitted_units_are_counted_separately() {
    let repo = Repo::new();
    // Past foo's cap, `outer` and the `inner` nested in it both use foo. With bar changed too,
    // bar selects `inner`, which shows inner's text but not the rest of outer.
    let users: String = (0..20)
        .map(|index| format!("fn u{index}() -> u8 {{ foo() }}\n"))
        .collect();
    let outer =
        "fn outer() -> u8 {\n    fn inner() -> u8 {\n        foo() + bar()\n    }\n    foo()\n}\n";
    let source = |value: u8, with_bar: bool| {
        let bar = if with_bar {
            format!("pub fn bar() -> u8 {{ {value} }}\n")
        } else {
            "pub fn bar() -> u8 { 0 }\n".to_owned()
        };
        format!("pub fn foo() -> u8 {{ {value} }}\n{bar}{users}{outer}")
    };
    repo.write("a.rs", &source(1, true));
    repo.write("b.rs", &source(1, false));
    repo.commit();
    repo.write("a.rs", &source(2, true));
    repo.write("b.rs", &source(2, false));
    let report = repo.extract(Mode::Worktree, false);
    // With bar: only outer is missing. Without: inner and outer both are.
    for (path, omitted) in [("a.rs", 1), ("b.rs", 2)] {
        let foo = unit(file(&report.json, path).get("after"), "foo");
        assert_eq!(
            foo.get("omitted_reference_units").as_u64(),
            Some(omitted),
            "{path}"
        );
    }
}

#[test]
fn omitted_reference_units_are_counted_once_each() {
    let repo = Repo::new();
    // 20 users fill the cap; the 5 after it use the name three times each.
    let users: String = (0..25)
        .map(|index| {
            let uses = if index < 20 { 1 } else { 3 };
            let body = "_ = maxAttempts; ".repeat(uses);
            format!("// U{index} runs.\nfunc U{index}() {{ {body}}}\n\n")
        })
        .collect();
    let source = |value: u8| format!("package p\n\nconst maxAttempts = {value}\n\n{users}");
    repo.write("a.go", &source(3));
    repo.commit();
    repo.write("a.go", &source(5));
    let report = repo.extract(Mode::Worktree, false);
    let after = file(&report.json, "a.go").get("after");
    let changed = unit(after, "maxAttempts");
    assert_eq!(changed.get("omitted_reference_units").as_u64(), Some(5));
    assert_eq!(after.get("units").as_arr().len(), 21);
}

#[test]
fn non_utf8_paths_are_reported_by_their_bytes_and_not_analysed() {
    use std::io::Write;
    let repo = Repo::new();
    repo.write("seed.go", "package a\n\n// F runs.\nfunc F() {}\n");
    let oid = repo
        .git(&["hash-object", "-w", "seed.go"])
        .trim()
        .to_owned();
    // They live only in the index, so no file system has to accept such names.
    let mut entries = Vec::new();
    for byte in [0x80u8, 0x81] {
        entries.extend_from_slice(format!("100644 {oid}\t").as_bytes());
        entries.extend_from_slice(&[b'a', byte, b'.', b'g', b'o', 0]);
    }
    // An extensionless name is decided by its first line (`package a`, no shebang): it stays
    // not_in_scope rather than failing the run.
    entries.extend_from_slice(format!("100644 {oid}\t").as_bytes());
    entries.extend_from_slice(b"NOTES\x80\0");
    let mut child = Command::new("git")
        .arg("-C")
        .arg(&repo.0)
        .args(["update-index", "-z", "--index-info"])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&entries).unwrap();
    assert!(child.wait().unwrap().success());
    let report = repo.extract(Mode::Staged, false);
    assert!(!report.complete);
    let details: Vec<&str> = report
        .json
        .get("files")
        .as_arr()
        .iter()
        .filter(|file| file.get("new_path").as_str() == Some("a\u{fffd}.go"))
        .map(|file| {
            let after = file.get("after");
            assert_eq!(
                after.get("status").as_str(),
                Some("non_utf8_path"),
                "{after}"
            );
            after.get("detail").as_str().unwrap()
        })
        .collect();
    assert_eq!(details, ["path bytes: a\\x80.go", "path bytes: a\\x81.go"]);
    let notes = report
        .json
        .get("files")
        .as_arr()
        .iter()
        .find(|file| file.get("new_path").as_str() == Some("NOTES\u{fffd}"))
        .unwrap();
    assert_eq!(
        notes.get("after").get("status").as_str(),
        Some("not_in_scope")
    );
}

#[test]
fn long_names_still_pull_in_their_users() {
    let repo = Repo::new();
    let long = format!("maxAttempts{}", "X".repeat(80));
    let source = |value: u8| {
        format!("package p\n\nconst {long} = {value}\n\n// U runs.\nfunc U() {{ _ = {long} }}\n")
    };
    repo.write("a.go", &source(3));
    repo.commit();
    repo.write("a.go", &source(5));
    let report = repo.extract(Mode::Worktree, false);
    let after = file(&report.json, "a.go").get("after");
    let shown: String = long.chars().take(80).collect();
    assert_eq!(
        unit(after, &shown).get("selected_by").as_str(),
        Some("change")
    );
    let user = unit(after, "U");
    assert_eq!(user.get("selected_by").as_str(), Some("reference"));
    // JSON names stay at 80 characters; matching used the full one.
    assert_eq!(user.get("referenced_name").as_str(), Some(shown.as_str()));
}

#[test]
fn a_name_of_one_character_has_no_reference_units() {
    let source = |value: &str| format!("package p\n\nconst a = {value}\n\nfunc U() {{ _ = a }}\n");
    let (_repo, report) = changed("a.go", &source("1"), &source("2"));
    let after = file(&report.json, "a.go").get("after");
    assert_eq!(unit_names(after), ["a"]);
}

#[test]
fn function_values_are_units_and_keep_their_leading_comments() {
    let repo = Repo::new();
    repo.write(
        "a.lua",
        "local M = {}\n-- M.h doc.\nM.h = function()\n  local x = 1\n  return x\nend\nreturn M\n",
    );
    repo.write(
        "a.go",
        "package p\n\n// H doc.\nvar H = func() int {\n\tvar x = 1\n\treturn x\n}\n",
    );
    repo.write(
        "a.nix",
        "{ pkgs }:\n{\n  # f doc.\n  f = x: let a = 9; in x;\n}\n",
    );
    repo.commit();
    for (path, from, to) in [
        ("a.lua", "x = 1", "x = 2"),
        ("a.go", "x = 1", "x = 2"),
        ("a.nix", "a = 9", "a = 8"),
    ] {
        let content = fs::read_to_string(repo.0.join(path)).unwrap();
        repo.write(path, &content.replacen(from, to, 1));
    }
    let report = repo.extract(Mode::Worktree, false);
    for (path, text) in [
        ("a.lua", "-- M.h doc."),
        ("a.go", "// H doc."),
        ("a.nix", "# f doc."),
    ] {
        let units = file(&report.json, path).get("after").get("units").as_arr();
        assert_eq!(units.len(), 1, "{path}");
        assert_eq!(comment(&units[0], text), ("leading", false, None), "{path}");
    }
}

#[test]
fn nul_bytes_make_the_file_incomplete() {
    let repo = Repo::new();
    repo.write("a.yaml", "# note \0 here\nk: 1\n");
    repo.commit();
    repo.write("a.yaml", "# note \0 here\nk: 2\n");
    let report = repo.extract(Mode::Worktree, false);
    assert!(!report.complete);
    let entry = file(&report.json, "a.yaml");
    assert_eq!(
        entry.get("after").get("status").as_str(),
        Some("contains_nul")
    );
}

/// A repository where `merge other` stopped on a conflict in `a.go`.
fn conflicted_repo() -> Repo {
    let repo = Repo::new();
    repo.write("a.go", "package p\n\nfunc F() int { return 1 }\n");
    repo.commit();
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.write("a.go", "package p\n\nfunc F() int { return 2 }\n");
    repo.commit();
    repo.git(&["checkout", "-q", "main"]);
    repo.write("a.go", "package p\n\nfunc F() int { return 3 }\n");
    repo.commit();
    // The identity the helper gives every commit: without one (no global config, a host
    // name git cannot make an address of) merge stops before it merges anything.
    let merge = Command::new(git_program())
        .args(["-C"])
        .arg(&repo.0)
        .args(["merge", "other"])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .output()
        .unwrap();
    // The merge stopped on a conflict: the index holds unmerged entries. git's message is
    // translated under a non-English locale, so the index is what is checked.
    assert!(!merge.status.success(), "{merge:?}");
    let unmerged = repo.git(&["ls-files", "--unmerged", "--", "a.go"]);
    assert!(!unmerged.trim().is_empty(), "{merge:?}");
    repo
}

#[test]
fn unmerged_paths_are_reported_even_without_a_diff_record() {
    for resolution in ["ours", "deleted"] {
        let repo = conflicted_repo();
        match resolution {
            "ours" => repo.write("a.go", &repo.git(&["show", "HEAD:a.go"])),
            _ => fs::remove_file(repo.0.join("a.go")).unwrap(),
        }
        for mode in [Mode::Worktree, Mode::Base("HEAD".into())] {
            let report = repo.extract(mode, false);
            assert!(!report.complete, "{resolution}");
            assert_eq!(
                file(&report.json, "a.go").get("change").as_str(),
                Some("unmerged")
            );
        }
    }
}

#[test]
fn syntax_errors_keep_the_units_that_parsed() {
    let repo = Repo::new();
    let script = |value: &str| {
        format!(
            "#!/usr/bin/env bash\n# Deploys to REMOTE.\ndeploy() {{\n  echo {value}\n}}\nREMOTE=\"${{REMOTE:?ERROR: $HOST not found for $ENV (run: tf --env=$ENV)}}\"\n"
        )
    };
    repo.write("deploy", &script("1"));
    repo.commit();
    repo.write("deploy", &script("2"));
    let report = repo.extract(Mode::Worktree, false);
    assert!(!report.complete);
    let after = file(&report.json, "deploy").get("after");
    assert_eq!(after.get("status").as_str(), Some("partial"));
    assert!(
        after.get("detail").as_str().unwrap().contains("line"),
        "{after}"
    );
    let deploy = unit(after, "deploy");
    assert_eq!(deploy.get("overlaps_syntax_error").as_bool(), Some(false));
    assert_eq!(
        comment(deploy, "# Deploys to REMOTE."),
        ("leading", false, None)
    );
}

#[test]
fn full_mode_reports_each_comment_once_with_its_own_unit() {
    let repo = Repo::new();
    let long_body = "    x += 1;\n".repeat(100);
    repo.write(
        "src/a.rs",
        &format!("/// Holder.\nstruct S;\n\n/// Impl docs.\nimpl S {{\n    /// One.\n    fn one(&self) -> u8 {{ 1 }} // trailing\n\n    /// Long.\n    fn long(&self) {{\n        let mut x = 0;\n{long_body}    }}\n}}\n"),
    );
    repo.write("conf/b.yaml", "# Top.\na:\n  b: 1 # trailing b\n");
    repo.write("gone.go", "package p\n// Gone.\n");
    repo.write("notes.md", "# not code\n");
    repo.commit();
    fs::remove_file(repo.0.join("gone.go")).unwrap();
    repo.write("new.lua", "-- New.\nlocal x = 1\n");

    let report = repo.extract(Mode::Full, false);
    assert!(report.complete, "{}", report.json);
    assert_eq!(report.json.get("mode").as_str(), Some("full"));
    assert_eq!(report.json.get("before"), &Json::Null);
    assert_eq!(
        new_paths(&report.json),
        ["conf/b.yaml", "notes.md", "src/a.rs"]
    );

    let rust = file(&report.json, "src/a.rs").get("after");
    let implementation = rust
        .get("units")
        .as_arr()
        .iter()
        .find(|unit| unit.get("kind").as_str() == Some("impl_item"))
        .unwrap();
    assert_eq!(
        implementation.get("comments").as_arr().len(),
        1,
        "{implementation}"
    );
    assert_eq!(
        comment(implementation, "/// Impl docs."),
        ("leading", false, None)
    );
    let one = unit(rust, "one");
    assert_eq!(one.get("selected_by").as_str(), Some("full"));
    assert_eq!(comment(one, "/// One."), ("leading", false, None));
    assert_eq!(comment(one, "// trailing"), ("trailing", false, None));
    assert!(!has_comment(one, "/// Impl docs."));
    let long = unit(rust, "long");
    assert_eq!(long.get("text_truncated").as_bool(), Some(true));
    assert_eq!(long.get("range").get("lines").as_arr()[1], Json::Num(112));

    let yaml = file(&report.json, "conf/b.yaml").get("after");
    assert_eq!(comment(unit(yaml, "a"), "# Top."), ("leading", false, None));
    assert_eq!(
        comment(unit(yaml, "b"), "# trailing b"),
        ("trailing", false, None)
    );

    let with_untracked = repo.extract(Mode::Full, true);
    assert_eq!(
        new_paths(&with_untracked.json),
        ["conf/b.yaml", "notes.md", "src/a.rs", "new.lua"]
    );
}

#[test]
fn full_mode_lists_a_deleted_conflict_path_after_the_sorted_paths() {
    let repo = conflicted_repo();
    repo.write("z.go", "package p\n");
    repo.git(&["add", "z.go"]);
    fs::remove_file(repo.0.join("a.go")).unwrap();
    let report = repo.extract(Mode::Full, false);
    assert_eq!(new_paths(&report.json), ["z.go", "a.go"]);
}

#[test]
fn pathspecs_limit_every_mode_relative_to_the_working_directory() {
    let repo = Repo::new();
    repo.write(
        "a/one.go",
        "package a\n\n// One.\nfunc One() int { return 1 }\n",
    );
    repo.write(
        "b/two.go",
        "package b\n\n// Two.\nfunc Two() int { return 2 }\n",
    );
    repo.commit();
    repo.write(
        "a/one.go",
        "package a\n\n// One.\nfunc One() int { return 3 }\n",
    );
    repo.write(
        "b/two.go",
        "package b\n\n// Two.\nfunc Two() int { return 4 }\n",
    );
    let paths = |report: &Report| -> Vec<String> {
        report
            .json
            .get("files")
            .as_arr()
            .iter()
            .map(|file| file.get("new_path").as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        paths(&repo.extract_in(&repo.0, Mode::Worktree, false, &["a"])),
        ["a/one.go"]
    );
    let from_b = repo.0.join("b");
    assert_eq!(
        paths(&repo.extract_in(&from_b, Mode::Worktree, false, &["two.go"])),
        ["b/two.go"]
    );
    assert_eq!(
        paths(&repo.extract_in(&from_b, Mode::Worktree, false, &[])).len(),
        2
    );
    assert_eq!(
        paths(&repo.extract_in(&from_b, Mode::Full, false, &["."])),
        ["b/two.go"]
    );
    let base = Mode::Base("HEAD".to_owned());
    assert_eq!(
        paths(&repo.extract_in(&from_b, base, false, &["two.go"])),
        ["b/two.go"]
    );
    repo.git(&["add", "-A"]);
    assert_eq!(
        paths(&repo.extract_in(&from_b, Mode::Staged, false, &["two.go"])),
        ["b/two.go"]
    );
}

#[test]
fn language_overrides_cover_helpers_without_a_shebang() {
    let mut repo = Repo::new();
    repo.write("tasks/lib/helper", "# Prints one.\nhelper() { echo 1; }\n");
    repo.write("conf/x.txt", "# Port.\nport: 1\n");
    repo.commit();
    repo.write("tasks/lib/helper", "# Prints one.\nhelper() { echo 2; }\n");
    repo.write("conf/x.txt", "# Port.\nport: 2\n");
    let report = repo.extract(Mode::Worktree, false);
    let status = |report: &Report, path| {
        file(&report.json, path)
            .get("after")
            .get("status")
            .as_str()
            .map(str::to_owned)
    };
    assert_eq!(
        status(&report, "tasks/lib/helper").as_deref(),
        Some("not_in_scope")
    );

    for (pattern, name) in [("**/lib/*", "bash"), ("conf/*.txt", "yaml")] {
        let (language, dialect) = rotter::Languages::default().by_name(name).unwrap();
        repo.1.push((pattern.to_owned(), language, dialect));
    }
    let report = repo.extract(Mode::Worktree, false);
    assert!(report.complete, "{}", report.json);
    let helper = file(&report.json, "tasks/lib/helper").get("after");
    assert_eq!(helper.get("dialect").as_str(), Some("bash-by-override"));
    assert_eq!(
        comment(unit(helper, "helper"), "# Prints one."),
        ("leading", false, None)
    );
    let yaml = file(&report.json, "conf/x.txt").get("after");
    assert_eq!(
        comment(unit(yaml, "port"), "# Port."),
        ("leading", false, None)
    );
}

#[test]
fn the_first_matching_lang_entry_sets_the_language() {
    let mut repo = Repo::new();
    repo.write("conf/x.txt", "# Port.\nport: 1\n");
    repo.commit();
    repo.write("conf/x.txt", "# Port.\nport: 2\n");
    let entry = |(pattern, name): (&str, &str)| {
        let (language, dialect) = rotter::Languages::default().by_name(name).unwrap();
        (pattern.to_owned(), language, dialect)
    };
    let (yaml, bash) = (("conf/*", "yaml"), ("**/*.txt", "bash"));
    for (entries, dialect) in [
        ([yaml, bash], "yaml-by-override"),
        ([bash, yaml], "bash-by-override"),
    ] {
        repo.1 = entries.map(entry).into();
        let report = repo.extract(Mode::Worktree, false);
        let after = file(&report.json, "conf/x.txt").get("after");
        assert_eq!(after.get("dialect").as_str(), Some(dialect));
    }
}

fn cli_with_tmp(repo: &Repo, home: &Path, tmp: &Path, args: &[&str]) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rotter"))
        .args(args)
        .current_dir(&repo.0)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("CLAUDE_CONFIG_DIR", home.join("claude"))
        .env("CODEX_HOME", home.join("codex"))
        .env("COPILOT_HOME", home.join("copilot"))
        .env("ROTTER_STATE_DIR", home.join("rotter-state"))
        .env("TMPDIR", tmp)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let started = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        assert!(
            started.elapsed() < std::time::Duration::from_secs(30),
            "rotter hangs"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    child.wait_with_output().unwrap()
}

fn private_temp(name: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::temp_dir().join(format!(
        "rotter-test-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    fs::canonicalize(path).unwrap()
}

#[test]
fn multi_file_worktree_and_staged_diffs_clean_up_their_scratch() {
    let repo = Repo::new();
    let names = ["a.go", "b.go", "c.go"];
    let body = |name: &str, value: u32| {
        format!(
            "package p\n\n// F{name} returns a value.\nfunc F{}() int {{ return {value} }}\n",
            &name[..1]
        )
    };
    for name in names {
        repo.write(name, &body(name, 1));
    }
    repo.commit();
    for name in names {
        repo.write(name, &body(name, 2));
    }
    repo.git(&["add", "-A"]);
    let home = private_temp("scratch-home");
    let tmp = private_temp("scratch-tmp");
    for mode in ["--worktree", "--staged"] {
        let output = cli_with_tmp(&repo, &home, &tmp, &["extract", mode]);
        assert_eq!(output.status.code(), Some(0), "{mode}: {output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let files = report["files"].as_array().unwrap();
        assert_eq!(files.len(), 3, "{mode}: {report}");
        for file in files {
            assert_eq!(file["hunks"].as_array().unwrap().len(), 1, "{file}");
            assert_eq!(
                file["after"]["units"].as_array().unwrap().len(),
                1,
                "{file}"
            );
        }
        assert_eq!(
            fs::read_dir(&tmp).unwrap().count(),
            0,
            "{mode}: scratch and every diff-<n> removed"
        );
    }
    fs::remove_dir_all(home).unwrap();
    fs::remove_dir_all(tmp).unwrap();
}

#[test]
fn unsafe_temp_root_is_refused_before_any_write() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repo::new();
    repo.write("a.go", "package p\n\n// F.\nfunc F() int { return 1 }\n");
    repo.commit();
    repo.write("a.go", "package p\n\n// F.\nfunc F() int { return 2 }\n");
    let home = private_temp("unsafe-home");
    let outside = private_temp("unsafe-outside");
    let canary = outside.join("canary");
    fs::write(&canary, "canary").unwrap();
    let shared = outside.join("shared");
    fs::create_dir(&shared).unwrap();
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o770)).unwrap();
    let index = fs::read(repo.0.join(".git/index")).unwrap();

    let output = cli_with_tmp(&repo, &home, &shared, &["extract", "--worktree"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("TMPDIR") && stderr.contains("refused"),
        "{stderr}"
    );
    assert_eq!(fs::read_dir(&shared).unwrap().count(), 0, "nothing created");
    assert_eq!(fs::read_to_string(&canary).unwrap(), "canary");
    assert_eq!(fs::read(repo.0.join(".git/index")).unwrap(), index);

    let run_hook = |session: &str| {
        let mut hook = Command::new(env!("CARGO_BIN_EXE_rotter"))
            .args(["hook", "claude-stop"])
            .current_dir(&home)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("XDG_CACHE_HOME", home.join("cache"))
            .env("CLAUDE_CONFIG_DIR", home.join("claude"))
            .env("CODEX_HOME", home.join("codex"))
            .env("COPILOT_HOME", home.join("copilot"))
            .env("ROTTER_STATE_DIR", home.join("rotter-state"))
            .env("TMPDIR", &shared)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        {
            use std::io::Write;
            let input = format!(
                r#"{{"session_id": "{session}", "cwd": "{}"}}"#,
                repo.0.display()
            );
            hook.stdin
                .take()
                .unwrap()
                .write_all(input.as_bytes())
                .unwrap();
        }
        let hook = hook.wait_with_output().unwrap();
        assert!(hook.status.success());
        hook.stdout
    };
    let first = run_hook("s");
    let value: serde_json::Value = serde_json::from_slice(&first).unwrap();
    assert!(value.get("decision").is_none(), "{value}");
    assert!(
        value["systemMessage"].as_str().unwrap().contains("TMPDIR"),
        "{value}"
    );
    assert!(
        run_hook("s").is_empty(),
        "same failure is not repeated in a session"
    );
    assert!(!run_hook("t").is_empty(), "a new session is told again");
    assert_eq!(fs::read_dir(&shared).unwrap().count(), 0);
    assert_eq!(fs::read_to_string(&canary).unwrap(), "canary");

    // A temp root whose resolved path contains ':' cannot be a ceiling directory.
    let colon = outside.join("a:b");
    fs::create_dir(&colon).unwrap();
    let output = cli_with_tmp(&repo, &home, &colon, &["extract", "--worktree"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("':'"));
    fs::remove_dir_all(home).unwrap();
    fs::remove_dir_all(outside).unwrap();
}

#[test]
fn fifo_index_fails_fast() {
    let repo = Repo::new();
    repo.write("a.go", "package p\n");
    repo.commit();
    let index = repo.0.join(".git/index");
    fs::remove_file(&index).unwrap();
    assert!(
        Command::new("mkfifo")
            .arg(&index)
            .status()
            .unwrap()
            .success()
    );
    let home = private_temp("fifo-home");
    let tmp = private_temp("fifo-tmp");
    let output = cli_with_tmp(&repo, &home, &tmp, &["extract", "--worktree"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("not a regular file"),
        "{output:?}"
    );
    assert_eq!(fs::read_dir(&tmp).unwrap().count(), 0);
    fs::remove_file(&index).unwrap();
    fs::remove_dir_all(home).unwrap();
    fs::remove_dir_all(tmp).unwrap();
}

fn changed(path: &str, before: &str, after: &str) -> (Repo, Report) {
    let repo = Repo::new();
    repo.write(path, before);
    repo.commit();
    repo.write(path, after);
    let report = repo.extract(Mode::Worktree, false);
    (repo, report)
}

fn unit_names(side: &Json) -> Vec<&str> {
    side.get("units")
        .as_arr()
        .iter()
        .map(|unit| unit.get("name").as_str().unwrap())
        .collect()
}

fn lines(values: &[u64]) -> Vec<Json> {
    values.iter().map(|&value| Json::Num(value as _)).collect()
}

#[test]
fn leading_comments_reach_past_stacked_attributes() {
    let source = |ty: &str| {
        format!(
            "/// Docs.\n#[derive(Debug)]\n// Layout.\n#[repr(C)]\n#[allow(dead_code)]\nstruct S {{ n: {ty} }}\n"
        )
    };
    let (_repo, report) = changed("a.rs", &source("u8"), &source("u16"));
    let after = file(&report.json, "a.rs").get("after");
    assert_eq!(unit_names(after), ["S"]);
    let s = unit(after, "S");
    assert_eq!(comment(s, "/// Docs."), ("leading", false, None));
    assert_eq!(comment(s, "// Layout."), ("leading", false, None));
}

#[test]
fn comment_relations_and_merges_keep_their_conditions() {
    let go = |value: &str| {
        format!(
            "package p\n\ntype T struct {{\n\tA {value};\t// after\n}}\n\nfunc F() {value} {{\n\t// one\n\t// two\n\n\t// apart\n\treturn 1\n}}\n"
        )
    };
    let (_repo, report) = changed("a.go", &go("int"), &go("int64"));
    let after = file(&report.json, "a.go").get("after");
    assert_eq!(
        comment(unit(after, "A"), "// after"),
        ("trailing", true, None)
    );
    let f = unit(after, "F");
    assert_eq!(comment(f, "// one\n\t// two"), ("inside", false, None));
    assert_eq!(comment(f, "// apart"), ("inside", false, None));

    let yaml = |value: &str| format!("# far\na:\n  # near\n  b:\n    c: {value}\n");
    let (_repo, report) = changed("a.yaml", &yaml("1"), &yaml("2"));
    let c = unit(file(&report.json, "a.yaml").get("after"), "c");
    assert_eq!(comment(c, "# near"), ("enclosing_leading", false, None));
    assert_eq!(comment(c, "# far"), ("enclosing_leading", false, None));

    let rust = |ty: &str| {
        format!(
            "//! Module.\nfn first() -> {ty} {{ 1 }}\n\n// Plain.\n/// Doc.\nfn styles() -> {ty} {{ 1 }}\n\n#[inline]\n// Between.\n\nfn blank() -> {ty} {{ 1 }}\n\nfn left() -> {ty} {{ 1 }} fn right() -> {ty} {{ 1 }} // end\n\n#[inline] // Beside.\nfn beside() -> {ty} {{ 1 }}\n"
        )
    };
    let (_repo, report) = changed("a.rs", &rust("u8"), &rust("u16"));
    let after = file(&report.json, "a.rs").get("after");
    assert_eq!(unit(after, "first").get("comments").as_arr(), []);
    let styles = unit(after, "styles");
    assert_eq!(comment(styles, "// Plain."), ("leading", false, None));
    assert_eq!(comment(styles, "/// Doc."), ("leading", false, None));
    let blank = unit(after, "blank");
    assert_eq!(comment(blank, "// Between."), ("inside", false, None));
    assert!(!has_comment(unit(after, "left"), "// end"));
    let beside = unit(after, "beside");
    assert_eq!(comment(beside, "// Beside."), ("inside", false, None));
}

#[test]
fn a_change_inside_a_function_selects_the_function_not_its_declarations() {
    let source = |value: &str| {
        format!("package p\n\n// F doc.\nfunc F() int {{\n\tvar x = {value}\n\treturn x\n}}\n")
    };
    let (_repo, report) = changed("a.go", &source("1"), &source("2"));
    let after = file(&report.json, "a.go").get("after");
    assert_eq!(unit_names(after), ["F"]);
    let f = unit(after, "F");
    assert_eq!(f.get("kind").as_str(), Some("function_declaration"));
    assert_eq!(comment(f, "// F doc."), ("leading", false, None));
}

#[test]
fn full_mode_keeps_block_and_doc_comment_styles() {
    let repo = Repo::new();
    repo.write(
        "a.rs",
        "/* Adds\n   one. */\nfn add() -> u8 { 1 }\n\n/// Doubles.\nfn double() -> u8 { 2 }\n",
    );
    repo.commit();
    let report = repo.extract(Mode::Full, false);
    let after = file(&report.json, "a.rs").get("after");
    assert_eq!(unit_names(after), ["add", "double"]);
    let style = |name: &str, text: &str| {
        unit(after, name)
            .get("comments")
            .as_arr()
            .iter()
            .find(|comment| comment.get("text").as_str() == Some(text))
            .unwrap_or_else(|| panic!("no comment {text:?} on {name}"))
            .get("style")
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(style("add", "/* Adds\n   one. */"), "block");
    assert_eq!(style("double", "/// Doubles.\n"), "doc_outer");
}

#[test]
fn a_two_letter_name_pulls_in_its_users_but_a_comment_change_does_not() {
    let source =
        |value: &str| format!("package p\n\nconst ab = {value}\n\nfunc U() {{ _ = ab }}\n");
    let (_repo, report) = changed("a.go", &source("1"), &source("2"));
    let after = file(&report.json, "a.go").get("after");
    assert_eq!(unit_names(after), ["ab", "U"]);
    let user = unit(after, "U");
    assert_eq!(user.get("selected_by").as_str(), Some("reference"));
    assert_eq!(user.get("referenced_name").as_str(), Some("ab"));

    let source = |doc: &str| {
        format!("package p\n\n// Limit {doc}.\nconst Limit = 3\n\nfunc U() {{ _ = Limit }}\n")
    };
    let (_repo, report) = changed("b.go", &source("caps retries"), &source("caps tries"));
    let after = file(&report.json, "b.go").get("after");
    assert_eq!(unit_names(after), ["Limit"]);
}

#[test]
fn users_on_one_line_are_each_pulled_in() {
    for (path, calls) in [("a.rs", ["bar", "foo"]), ("b.rs", ["foo", "bar"])] {
        let source = |value: &str| {
            format!(
                "pub fn foo() -> u8 {{ {value} }}\npub fn bar() -> u8 {{ {value} }}\nfn u() -> u8 {{ {}() }}fn v() -> u8 {{ {}() }}\n",
                calls[0], calls[1]
            )
        };
        let (_repo, report) = changed(path, &source("1"), &source("2"));
        let after = file(&report.json, path).get("after");
        let mut names = unit_names(after);
        names.sort_unstable();
        assert_eq!(names, ["bar", "foo", "u", "v"], "{path}");
        for name in ["foo", "bar"] {
            assert_eq!(
                unit(after, name).get("omitted_reference_units").as_u64(),
                Some(0),
                "{path} {name}"
            );
        }
    }
}

#[test]
fn a_shell_function_pulls_in_its_callers_but_not_a_string_that_names_it() {
    let source = |word: &str| {
        format!(
            "greet() {{\n  echo {word}\n}}\ncaller() {{\n  greet\n}}\nquoted() {{\n  echo \"greet\"\n}}\n"
        )
    };
    let (_repo, report) = changed("a.sh", &source("hi"), &source("bye"));
    let after = file(&report.json, "a.sh").get("after");
    assert_eq!(unit_names(after), ["greet", "caller"]);
    let caller = unit(after, "caller");
    assert_eq!(caller.get("selected_by").as_str(), Some("reference"));
    assert_eq!(caller.get("referenced_name").as_str(), Some("greet"));
}

#[test]
fn a_change_across_a_header_and_its_body_is_one_unit() {
    let (_repo, report) = changed(
        "a.rs",
        "struct S {\n    n: u8,\n}\n",
        "pub struct S {\n    n: u16,\n}\n",
    );
    let after = file(&report.json, "a.rs").get("after");
    assert_eq!(unit_names(after), ["S"]);
    assert_eq!(
        unit(after, "S").get("changed_lines").as_arr(),
        lines(&[1, 2])
    );
}

#[test]
fn an_added_blank_line_inside_a_function_selects_the_function() {
    let (_repo, report) = changed(
        "a.go",
        "package p\n\n// F doc.\nfunc F() int {\n\tx := 1\n\treturn x\n}\n",
        "package p\n\n// F doc.\nfunc F() int {\n\tx := 1\n\n\treturn x\n}\n",
    );
    let after = file(&report.json, "a.go").get("after");
    assert_eq!(unit_names(after), ["F"]);
    assert_eq!(unit(after, "F").get("changed_lines").as_arr(), lines(&[6]));
}

#[test]
fn removed_lines_select_the_enclosing_unit_not_the_next_member() {
    let (_repo, report) = changed(
        "a.go",
        "// a\npackage p\n\nfunc F() {}\n",
        "package p\n\nfunc F() {}\n",
    );
    assert!(report.complete, "{}", report.json);
    assert_eq!(
        unit_names(file(&report.json, "a.go").get("after")),
        Vec::<&str>::new()
    );

    let (_repo, report) = changed(
        "a.rs",
        "struct S {\n    a: u8,\n    b: u8,\n    c: u8,\n}\n",
        "struct S {\n    a: u8,\n    c: u8,\n}\n",
    );
    let after = file(&report.json, "a.rs").get("after");
    assert_eq!(unit_names(after), ["S"]);
    assert_eq!(
        unit(after, "S").get("gaps_between_lines").as_arr(),
        [Json::Arr(lines(&[2, 3]))]
    );
}

#[test]
fn a_symlink_replaced_by_a_file_is_a_type_change_with_the_link_side_skipped() {
    let repo = Repo::new();
    repo.write("a.go", "package p\n");
    std::os::unix::fs::symlink("a.go", repo.0.join("l.go")).unwrap();
    repo.commit();
    fs::remove_file(repo.0.join("l.go")).unwrap();
    repo.write("l.go", "package p\n\nfunc L() {}\n");
    let report = repo.extract(Mode::Worktree, false);
    let entry = file(&report.json, "l.go");
    assert_eq!(
        entry.get("change").as_str(),
        Some("type_changed"),
        "{entry}"
    );
    assert_eq!(
        entry.get("before").get("status").as_str(),
        Some("skipped_symlink")
    );
    assert_eq!(entry.get("after").get("status").as_str(), Some("ok"));
    assert!(report.complete, "{}", report.json);
}

#[test]
fn a_submodule_entry_is_skipped_on_both_sides() {
    let repo = Repo::new();
    repo.write("a.go", "package p\n");
    repo.commit();
    let first = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("160000,{first},sub"),
    ]);
    repo.git(&["commit", "-q", "-m", "sub"]);
    let second = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&[
        "update-index",
        "--cacheinfo",
        &format!("160000,{second},sub"),
    ]);
    let report = repo.extract(Mode::Staged, false);
    let entry = file(&report.json, "sub");
    for side in ["before", "after"] {
        assert_eq!(
            entry.get(side).get("status").as_str(),
            Some("skipped_submodule"),
            "{side}: {entry}"
        );
    }
    assert!(report.complete, "{}", report.json);
}

#[test]
fn a_shebang_is_decided_from_the_first_4096_bytes() {
    // "#!" and 4090 spaces leave room for "/xyz" or "/zsh" of the interpreter path.
    let pad = " ".repeat(4090);
    for (interpreter, status) in [
        ("/xyz/bash", "not_in_scope"),
        ("/zsh/bash", "unsupported_dialect"),
    ] {
        let line = format!("#!{pad}{interpreter}\n");
        let (_repo, report) = changed(
            "script",
            &format!("{line}echo 1\n"),
            &format!("{line}echo 2\n"),
        );
        let entry = file(&report.json, "script");
        for side in ["before", "after"] {
            let status_of = entry.get(side).get("status");
            assert_eq!(status_of.as_str(), Some(status), "{side} {interpreter}");
        }
    }
}

#[test]
fn an_empty_or_option_like_base_revision_is_refused() {
    let repo = Repo::new();
    repo.write("a.go", "package p\n");
    repo.commit();
    for revision in ["", "-x", "--output=x"] {
        let options = Options::new(Mode::Base(revision.to_owned()));
        let error = extract(&repo.0, &options).err().unwrap();
        assert!(
            error.contains("invalid base revision"),
            "{revision:?}: {error}"
        );
    }
}

#[test]
fn a_renamed_file_with_only_a_new_mtime_is_still_reported() {
    let repo = Repo::new();
    repo.write("a.toml", "k = 1\n");
    repo.commit();
    repo.git(&["mv", "a.toml", "b.toml"]);
    let moved = fs::File::options()
        .write(true)
        .open(repo.0.join("b.toml"))
        .unwrap();
    moved
        .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60))
        .unwrap();
    let report = repo.extract(Mode::Worktree, false);
    let entry = file(&report.json, "b.toml");
    assert_eq!(entry.get("change").as_str(), Some("renamed"), "{entry}");
    assert_eq!(entry.get("old_path").as_str(), Some("a.toml"));
}
