mod common;

use common::{document, result, status_host};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

fn temp(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("rotter-hook-{name}-{}", std::process::id()));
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

fn hook(input: &str, state: &Path) -> String {
    hook_with(input, state, &[])
}

fn hook_with(input: &str, state: &Path, env: &[(&str, &str)]) -> String {
    hook_in(input, state, state, env)
}

fn hook_in(input: &str, state: &Path, cwd: &Path, env: &[(&str, &str)]) -> String {
    let output = run_hook("claude-stop", input, state, cwd, env);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn grok(input: &str, state: &Path, env: &[(&str, &str)]) -> (String, String) {
    let output = run_hook("grok-stop", input, state, state, env);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn run_hook(name: &str, input: &str, state: &Path, cwd: &Path, env: &[(&str, &str)]) -> Output {
    run_hook_args(&[name], input, state, cwd, env)
}

fn run_hook_args(
    args: &[&str],
    input: &str,
    state: &Path,
    cwd: &Path,
    env: &[(&str, &str)],
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rotter"));
    command
        .arg("hook")
        .args(args)
        .current_dir(cwd)
        .env("HOME", state.join("home"))
        .env("ROTTER_STATE_DIR", state)
        .env("XDG_CONFIG_HOME", state.join("xdg-config"))
        .env("XDG_CACHE_HOME", state.join("xdg-cache"))
        .env("XDG_STATE_HOME", state.join("xdg-state"))
        .env("CLAUDE_CONFIG_DIR", state.join("claude"))
        .env("GROK_HOME", state.join("grok"))
        .env("CODEX_HOME", state.join("codex"))
        .env("COPILOT_HOME", state.join("copilot"));
    for (key, value) in env {
        command.env(key, value);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    wait(child, "rotter hook")
}

fn wait(mut child: Child, what: &str) -> Output {
    let started = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > std::time::Duration::from_secs(30) {
            let _ = child.kill();
            panic!("{what} hangs");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    child.wait_with_output().unwrap()
}

#[test]
fn stop_hook_blocks_once_per_new_report() {
    let repo = temp("repo");
    let state = temp("state");
    fs::write(
        repo.join("a.go"),
        "package p\n\n// F returns one.\nfunc F() int { return 1 }\n",
    )
    .unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "c"]);
    let input = |active: &str| {
        format!(
            r#"{{"session_id": "s/1", "cwd": "{}", "hook_event_name": "Stop", {active}}}"#,
            repo.display()
        )
    };
    let stop = input(r#""stop_hook_active": false"#);

    assert_eq!(hook(&stop, &state), "", "no changes");
    fs::write(
        repo.join("a.go"),
        "package p\n\n// F returns one.\nfunc F() int { return 2 }\n",
    )
    .unwrap();
    let first = hook(&stop, &state);
    assert!(first.contains(r#""decision":"block""#), "{first}");
    assert!(first.contains("--skill"), "{first}");
    assert!(
        first.contains("rotter found 1 changed code unit"),
        "{first}"
    );
    assert_eq!(hook(&stop, &state), "", "same report is not reviewed twice");
    assert_eq!(hook(&input(r#""stop_hook_active": true"#), &state), "");
    assert_eq!(hook(&input(r#""stopHookActive": true"#), &state), "");

    fs::write(
        repo.join("b.lua"),
        "-- G.\nlocal function g() return 1 end\n",
    )
    .unwrap();
    assert!(
        hook(&stop, &state).contains(r#""decision":"block""#),
        "untracked file"
    );

    let outside = temp("outside");
    let elsewhere = format!(r#"{{"session_id": "s", "cwd": "{}"}}"#, outside.display());
    assert_eq!(hook(&elsewhere, &state), "", "not a git repository");
    fs::remove_dir_all(&outside).unwrap();

    fs::remove_dir_all(&repo).unwrap();
    fs::remove_dir_all(&state).unwrap();
}

#[test]
fn the_fingerprint_depends_on_the_repository_and_not_on_the_cwd() {
    let one = changed_repo("print-one");
    let state = temp("print-state");
    let stop = |repo: &Path| hook(&common::claude_input("s", repo), &state);
    assert!(is_block(&stop(&one)));
    fs::create_dir(one.join("sub")).unwrap();
    assert_eq!(stop(&one.join("sub")), "", "another cwd");
    // The move keeps the commit and the changes, so only the path is new.
    let two = state.join("moved");
    fs::rename(&one, &two).unwrap();
    assert!(is_block(&stop(&two)), "another path");
    for dir in [two, state] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn stop_hook_is_silent_when_no_unit_has_a_comment() {
    let repo = temp("no-comment-repo");
    let state = temp("no-comment-state");
    fs::write(
        repo.join("a.go"),
        "package p\n\nfunc F() int { return 1 }\n",
    )
    .unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "c"]);
    fs::write(
        repo.join("a.go"),
        "package p\n\nfunc F() int { return 2 }\n",
    )
    .unwrap();
    let stop = format!(r#"{{"session_id": "n", "cwd": "{}"}}"#, repo.display());
    assert_eq!(hook(&stop, &state), "", "a unit without a comment");
    assert!(!state.join("claude-stop/n").exists());
    // The same Stop asks once the unit has a comment, so the silence is not a failure.
    fs::write(
        repo.join("a.go"),
        "package p\n\n// F returns two.\nfunc F() int { return 2 }\n",
    )
    .unwrap();
    assert!(is_block(&hook(&stop, &state)));
    fs::remove_dir_all(&repo).unwrap();
    fs::remove_dir_all(&state).unwrap();
}

fn integration(config: &Path, args: &[&str]) -> (i32, String) {
    integration_env(config, args, &[])
}

fn integration_env(config: &Path, args: &[&str], env: &[(&str, Option<&str>)]) -> (i32, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rotter"));
    command.arg("integration").args(args);
    finish_env(config, command, env)
}

fn integration_umask(config: &Path, umask: &str, args: &[&str]) -> (i32, String) {
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(format!("umask {umask} && exec \"$0\" integration \"$@\""))
        .arg(env!("CARGO_BIN_EXE_rotter"))
        .args(args);
    finish(config, command)
}

fn finish(config: &Path, command: Command) -> (i32, String) {
    finish_env(config, command, &[])
}

fn finish_env(config: &Path, mut command: Command, env: &[(&str, Option<&str>)]) -> (i32, String) {
    command
        .current_dir(config)
        .env("HOME", config.join("home"))
        .env("CLAUDE_CONFIG_DIR", config)
        .env("GROK_HOME", config.join("grok"))
        .env("CODEX_HOME", config.join("codex"))
        .env("COPILOT_HOME", config.join("copilot"))
        .env("XDG_CONFIG_HOME", config.join("xdg-config"))
        .env("XDG_CACHE_HOME", config.join("xdg-cache"))
        .env("XDG_STATE_HOME", config.join("xdg-state"));
    for (key, value) in env {
        match value {
            Some(value) => command.env(key, value),
            None => command.env_remove(key),
        };
    }
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    // A test that just copied the binary can still have it open for writing in a child another
    // test thread forked; until that child execs, exec of the copy fails with ETXTBSY.
    let mut tries = 0;
    let child = loop {
        match command.spawn() {
            Err(error) if error.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 50 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            spawned => break spawned.unwrap(),
        }
    };
    let output = wait(child, "rotter integration");
    let text =
        String::from_utf8(output.stdout).unwrap() + &String::from_utf8(output.stderr).unwrap();
    (output.status.code().unwrap(), text)
}

#[test]
fn integration_install_keeps_other_settings_and_is_idempotent() {
    let config = temp("claude");
    let settings = config.join("settings.json");
    let original = r#"{"model": "x", "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "other"}]}], "SessionStart": []}}"#;
    fs::write(&settings, original).unwrap();
    let read = || -> serde_json::Value {
        serde_json::from_str(&fs::read_to_string(&settings).unwrap()).unwrap()
    };
    let ours = |value: &serde_json::Value| -> Vec<String> {
        value["hooks"]["Stop"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|group| group["hooks"].as_array().unwrap().iter())
            .filter_map(|entry| entry["command"].as_str())
            .filter(|command| command.ends_with("hook claude-stop || true"))
            .map(str::to_owned)
            .collect()
    };

    let claude = status_host(&integration(&config, &["status"]).1, "claude");
    assert_eq!(
        (&claude["state"], &claude["detail"]),
        (&"not_installed".into(), &"not installed".into())
    );
    let (code, text) = integration(&config, &["install", "claude"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(result(&text), "installed");
    let installed = read();
    assert_eq!(ours(&installed).len(), 1);
    assert!(ours(&installed)[0].contains(env!("CARGO_BIN_EXE_rotter")));
    assert_eq!(installed["model"], "x");
    assert_eq!(
        installed["hooks"]["Stop"][0]["hooks"][0]["command"],
        "other"
    );
    assert_eq!(
        fs::read_to_string(config.join("settings.json.rotter-bak")).unwrap(),
        original
    );
    let claude = status_host(&integration(&config, &["status"]).1, "claude");
    assert_eq!(
        (&claude["state"], &claude["detail"]),
        (&"installed".into(), &"installed (current)".into())
    );

    assert_eq!(
        result(&integration(&config, &["install", "claude"]).1),
        "already_installed"
    );
    assert_eq!(ours(&read()).len(), 1);

    let (code, text) = integration(&config, &["uninstall", "claude"]);
    assert_eq!(code, 0, "{text}");
    let removed = document(&text, "rotter.integration/1");
    assert_eq!(removed["result"], "removed", "{text}");
    assert_eq!(
        removed["notes"],
        serde_json::json!([format!(
            "removed {}",
            config.join("settings.json.rotter-bak").display()
        )]),
        "{text}"
    );
    assert!(
        !config.join("settings.json.rotter-bak").exists(),
        "backup removed"
    );
    let removed = read();
    assert!(ours(&removed).is_empty());
    assert_eq!(removed["hooks"]["Stop"][0]["hooks"][0]["command"], "other");
    assert_eq!(removed["hooks"]["SessionStart"], serde_json::json!([]));

    assert_eq!(integration(&config, &["install", "codex"]).0, 2);
    fs::write(&settings, "[1]").unwrap();
    assert_eq!(integration(&config, &["install", "claude"]).0, 2);
    assert_eq!(
        fs::read_to_string(&settings).unwrap(),
        "[1]",
        "invalid settings are not rewritten"
    );
    fs::remove_dir_all(&config).unwrap();
}

#[test]
fn an_untrusted_state_directory_is_reported_not_silent() {
    use std::os::unix::fs::PermissionsExt;
    let root = temp("untrusted-state");
    let repo = root.join("repo");
    common::changed_repo(&repo);
    let state = root.join("state");
    fs::create_dir(&state).unwrap();
    let input = common::claude_input("s", &repo);
    for (mode, blocks) in [(0o770, false), (0o700, true)] {
        fs::set_permissions(&state, fs::Permissions::from_mode(mode)).unwrap();
        let output: serde_json::Value = serde_json::from_str(&hook(&input, &state)).unwrap();
        assert_eq!(
            output.get("decision").is_some(),
            blocks,
            "{mode:o}: {output}"
        );
        let message = output["systemMessage"].as_str().unwrap_or_default();
        assert_eq!(
            message.contains("review request withheld"),
            !blocks,
            "{mode:o}: {output}"
        );
    }
    let count = |name: &str| root.join(name).join("claude-stop-count");
    let directory = root.join("directory");
    fs::create_dir_all(count("directory").join("d")).unwrap();
    let shared = root.join("shared");
    fs::create_dir_all(count("shared")).unwrap();
    fs::write(count("shared").join("w"), "").unwrap();
    fs::set_permissions(count("shared").join("w"), fs::Permissions::from_mode(0o622)).unwrap();
    let dangling = root.join("dangling");
    std::os::unix::fs::symlink(root.join("gone"), &dangling).unwrap();
    let closed = root.join("closed");
    fs::create_dir(&closed).unwrap();
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o600)).unwrap();
    for (state, session) in [
        (&directory, "d"),
        (&shared, "w"),
        (&dangling, "x"),
        (&closed, "c"),
    ] {
        let input = common::claude_input(session, &repo);
        let output = hook_in(&input, state, &root, &[]);
        let output: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert!(output.get("decision").is_none(), "{session}: {output}");
        let message = output["systemMessage"].as_str().unwrap_or_default();
        assert!(
            message.contains("review request withheld"),
            "{session}: {output}"
        );
    }
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn state_files_behind_a_link_are_neither_read_nor_written() {
    let root = temp("state-link");
    let repo = root.join("repo");
    common::changed_repo(&repo);
    let state = root.join("state");
    fs::create_dir(&state).unwrap();
    let input = common::claude_input("s", &repo);
    let first = hook(&input, &state);
    assert!(first.contains(r#""decision":"block""#), "{first}");
    // The slot now remembers this report.
    let slot = state.join("claude-stop/s");
    let outside = root.join("outside");
    fs::copy(&slot, &outside).unwrap();
    fs::remove_file(&slot).unwrap();
    std::os::unix::fs::symlink(&outside, &slot).unwrap();
    let before = fs::read_to_string(&outside).unwrap();
    // A link is not trusted as "already asked", and is never written through.
    let again = hook(&input, &state);
    assert!(again.contains(r#""decision":"block""#), "{again}");
    assert_eq!(fs::read_to_string(&outside).unwrap(), before);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_fifo_state_file_does_not_hang_the_hook() {
    let root = temp("state-fifo");
    let repo = root.join("repo");
    common::changed_repo(&repo);
    let state = root.join("state");
    fs::create_dir(&state).unwrap();
    let input = common::claude_input("s", &repo);
    let first = hook(&input, &state);
    assert!(first.contains(r#""decision":"block""#), "{first}");
    let slot = state.join("claude-stop/s");
    fs::remove_file(&slot).unwrap();
    let made = Command::new("mkfifo").arg(&slot).status().unwrap();
    assert!(made.success());
    // `hook` fails the test if the run does not finish promptly.
    let again = hook(&input, &state);
    assert!(again.contains(r#""decision":"block""#), "{again}");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn integration_install_refuses_hooks_of_another_shape() {
    let config = temp("malformed");
    let settings = config.join("settings.json");
    for original in [
        r#"{"model": "x", "hooks": {"Stop": {"hooks": [{"type": "command", "command": "other"}]}}}"#,
        r#"{"hooks": [{"event": "Stop", "command": "other"}]}"#,
    ] {
        fs::write(&settings, original).unwrap();
        let (code, text) = integration(&config, &["install", "claude"]);
        assert_eq!(code, 2, "{text}");
        assert!(text.contains("left alone"), "{text}");
        assert_eq!(fs::read_to_string(&settings).unwrap(), original);
        assert!(!config.join("settings.json.rotter-bak").exists(), "{text}");
    }
    fs::remove_dir_all(&config).unwrap();
}

#[test]
fn integration_install_creates_missing_settings() {
    let config = temp("fresh");
    assert_eq!(integration(&config, &["uninstall", "claude"]).0, 0);
    assert!(
        !config.join("settings.json").exists(),
        "uninstall without settings writes nothing"
    );
    assert_eq!(integration(&config, &["install", "claude"]).0, 0);
    let value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(config.join("settings.json")).unwrap()).unwrap();
    assert_eq!(
        value,
        serde_json::json!({ "hooks": { "Stop": [{ "hooks": [
            { "type": "command", "command": command(), "timeout": 90 }
        ] }] } })
    );
    fs::remove_dir_all(&config).unwrap();
}

fn command() -> String {
    format!(
        "'{}' hook claude-stop || true",
        env!("CARGO_BIN_EXE_rotter")
    )
}

fn seed_settings(dir: &Path, timeout: serde_json::Value) {
    fs::create_dir_all(dir).unwrap();
    let settings = serde_json::json!({ "hooks": { "Stop": [{ "hooks": [
        { "type": "command", "command": command(), "timeout": timeout }
    ] }] } });
    fs::write(dir.join("settings.json"), settings.to_string()).unwrap();
}

fn write_config(xdg: &Path, text: &str) -> PathBuf {
    fs::create_dir_all(xdg.join("rotter")).unwrap();
    let path = xdg.join("rotter/config.toml");
    fs::write(&path, text).unwrap();
    path
}

fn changed_repo(name: &str) -> PathBuf {
    let repo = temp(name);
    fs::write(
        repo.join("a.go"),
        "package p\n\n// F returns one.\nfunc F() int { return 1 }\n",
    )
    .unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "c"]);
    fs::write(
        repo.join("a.go"),
        "package p\n\n// F returns one.\nfunc F() int { return 2 }\n",
    )
    .unwrap();
    repo
}

#[test]
fn short_installed_timeout_reports_timeouts_once() {
    let repo = changed_repo("timeout-repo");
    let state = temp("timeout-state");
    // min(90, 10) - 15 saturates to zero: the run deadline is the hook's start.
    seed_settings(&state.join("claude"), serde_json::json!(10));
    let stop = format!(r#"{{"session_id": "t", "cwd": "{}"}}"#, repo.display());
    let first = hook(&stop, &state);
    let value: serde_json::Value = serde_json::from_str(&first).unwrap();
    assert!(value.get("decision").is_none(), "{first}");
    assert!(
        value["systemMessage"]
            .as_str()
            .unwrap()
            .contains("could not be analysed"),
        "{first}"
    );
    assert!(
        state.join("claude-stop-errors/t").is_file(),
        "dedupe state written"
    );
    assert_eq!(
        hook(&stop, &state),
        "",
        "the same incomplete report is announced once"
    );
    fs::remove_dir_all(&repo).unwrap();
    fs::remove_dir_all(&state).unwrap();
}

#[test]
fn an_incomplete_report_with_units_is_noted_without_a_comment_and_reviewed_with_one() {
    let repo = temp("partial-repo");
    let state = temp("partial-state");
    git(&repo, &["init", "-q", "-b", "main"]);
    fs::write(
        repo.join("a.go"),
        "package p\n\nfunc F() int { return 1 }\n",
    )
    .unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "c"]);
    // The trailing `func (` is a syntax error: the report keeps the units but is not complete.
    fs::write(
        repo.join("a.go"),
        "package p\n\nfunc F() int { return 2 }\n\nfunc (\n",
    )
    .unwrap();
    let stop = common::claude_input("p", &repo);
    let first = hook(&stop, &state);
    assert!(first.contains("could not be analysed"), "{first}");
    assert!(!is_block(&first), "{first}");
    assert!(state.join("claude-stop-errors/p").is_file());
    assert_eq!(hook(&stop, &state), "", "announced once");
    fs::write(
        repo.join("a.go"),
        "package p\n\n// F returns one.\nfunc F() int { return 3 }\n\nfunc (\n",
    )
    .unwrap();
    let blocked = hook(&stop, &state);
    assert!(is_block(&blocked), "{blocked}");
    assert!(blocked.contains("report complete: false"), "{blocked}");
    fs::remove_dir_all(&repo).unwrap();
    fs::remove_dir_all(&state).unwrap();
}

#[test]
fn invalid_config_warns_once_and_still_reviews_builtins() {
    let repo = changed_repo("badconfig-repo");
    let state = temp("badconfig-state");
    write_config(&state.join("xdg-config"), "parse_timeout_seconds = 0\n");
    let stop = format!(r#"{{"session_id": "b", "cwd": "{}"}}"#, repo.display());
    let output = hook(&stop, &state);
    let value: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(value["decision"], "block", "{output}");
    let message = value["systemMessage"].as_str().unwrap();
    assert!(message.starts_with("rotter: config error: "), "{message}");
    assert!(
        message.ends_with("; external languages disabled"),
        "{message}"
    );
    // The command of the request works although the configuration file is not valid.
    let reason = value["reason"].as_str().unwrap();
    assert!(
        reason.contains("configuration file is not valid"),
        "{reason}"
    );
    let command = reason
        .split('`')
        .find(|text| text.contains(" extract "))
        .unwrap();
    let extract = |command: &str| {
        Command::new("/bin/sh")
            .args(["-c", command])
            .env("XDG_CONFIG_HOME", state.join("xdg-config"))
            .output()
            .unwrap()
    };
    let output = extract(command);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let without = command.replace(" --no-config", "");
    assert_ne!(without, command);
    assert_eq!(extract(&without).status.code(), Some(2));
    fs::remove_dir_all(&repo).unwrap();
    fs::remove_dir_all(&state).unwrap();
}

#[test]
fn relative_state_dir_is_ignored() {
    let repo = changed_repo("relstate-repo");
    let state = temp("relstate-state");
    let xdg_state = temp("relstate-xdg");
    let stop = format!(r#"{{"session_id": "r", "cwd": "{}"}}"#, repo.display());
    let xdg = xdg_state.display().to_string();
    let env = [
        ("ROTTER_STATE_DIR", "rel-state"),
        ("XDG_STATE_HOME", xdg.as_str()),
    ];
    assert!(hook_with(&stop, &state, &env).contains(r#""decision":"block""#));
    assert!(xdg_state.join("rotter/claude-stop/r").is_file());
    assert!(!state.join("rel-state").exists() && !repo.join("rel-state").exists());
    assert_eq!(
        hook_with(&stop, &state, &env),
        "",
        "deduped through XDG_STATE_HOME"
    );
    // With no absolute variable, the state is under HOME.
    let home_only = [
        ("ROTTER_STATE_DIR", "rel-state"),
        ("XDG_STATE_HOME", "rel-xdg"),
    ];
    let stop = stop.replace(r#""r""#, r#""h""#);
    assert!(hook_with(&stop, &state, &home_only).contains(r#""decision":"block""#));
    assert!(
        state
            .join("home/.local/state/rotter/claude-stop/h")
            .is_file()
    );
    assert!(!state.join("rel-xdg").exists() && !repo.join("rel-xdg").exists());
    for dir in [repo, state, xdg_state] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn install_sizes_the_timeout_from_the_config() {
    let config = temp("sizing");
    seed_settings(&config, serde_json::json!(60));
    let xdg = config.join("xdg-config");
    let settings = || -> serde_json::Value {
        serde_json::from_str(&fs::read_to_string(config.join("settings.json")).unwrap()).unwrap()
    };
    let ours = |value: &serde_json::Value| -> Vec<serde_json::Value> {
        value["hooks"]["Stop"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|group| group["hooks"].as_array().unwrap().clone())
            .collect()
    };
    let expect = |timeout: u64| {
        let entries = ours(&settings());
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert_eq!(entries[0]["command"].as_str().unwrap(), command());
        assert_eq!(entries[0]["timeout"], timeout);
    };

    let detail = |text: &str| -> String {
        let claude = status_host(text, "claude");
        format!("{} {}", claude["state"], claude["detail"].as_str().unwrap())
    };
    let (_, text) = integration(&config, &["status"]);
    assert!(
        detail(&text).starts_with("\"mismatch\" installed (timeout 60, expected 90)"),
        "{text}"
    );
    assert_eq!(integration(&config, &["install", "claude"]).0, 0);
    expect(90);
    assert_eq!(
        detail(&integration(&config, &["status"]).1),
        "\"installed\" installed (current)"
    );

    let path = write_config(&xdg, "parse_timeout_seconds = 300\n");
    assert!(
        detail(&integration(&config, &["status"]).1)
            .starts_with("\"mismatch\" installed (timeout 90, expected 330)")
    );
    assert_eq!(integration(&config, &["install", "claude"]).0, 0);
    expect(330);
    write_config(&xdg, "parse_timeout_seconds = 120\n");
    assert_eq!(integration(&config, &["install", "claude"]).0, 0);
    expect(150);

    write_config(&xdg, "parse_timeout_seconds = 3600\n");
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o664)).unwrap();
    let (_, text) = integration(&config, &["status"]);
    assert!(
        detail(&text).contains("expected 90") && text.contains("refused"),
        "{text}"
    );
    let (code, text) = integration(&config, &["install", "claude"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("refused"), "{text}");
    expect(90);

    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    write_config(&xdg, "parse_timeout_seconds = 0\n");
    assert_eq!(integration(&config, &["install", "claude"]).0, 2);
    assert_eq!(integration(&config, &["status"]).0, 2);
    expect(90);
    fs::remove_dir_all(&config).unwrap();
}

#[test]
fn install_without_home_or_absolute_claude_dir_writes_nothing() {
    let work = temp("nohome");
    let output = Command::new(env!("CARGO_BIN_EXE_rotter"))
        .args(["integration", "install", "claude"])
        .current_dir(&work)
        .env_remove("HOME")
        .env_remove("XDG_CONFIG_HOME")
        .env("CLAUDE_CONFIG_DIR", "rel-claude")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(fs::read_dir(&work).unwrap().count(), 0, "nothing written");
    fs::remove_dir_all(&work).unwrap();
}

fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::symlink_metadata(path).unwrap().permissions().mode() & 0o7777
}

#[test]
fn install_keeps_private_modes_under_umask_022() {
    use std::os::unix::fs::PermissionsExt;
    let config = temp("modes");
    seed_settings(&config, serde_json::json!(60));
    let settings = config.join("settings.json");
    fs::set_permissions(&settings, fs::Permissions::from_mode(0o600)).unwrap();
    let (code, text) = integration_umask(&config, "022", &["install", "claude"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(mode(&settings), 0o600);
    let backup = config.join("settings.json.rotter-bak");
    assert!(fs::symlink_metadata(&backup).unwrap().is_file());
    assert_eq!(mode(&backup), 0o600);
    // A world-readable original keeps its bits (only the permission bits are copied).
    fs::set_permissions(&settings, fs::Permissions::from_mode(0o644)).unwrap();
    fs::write(&settings, "{}").unwrap();
    assert_eq!(
        integration_umask(&config, "077", &["install", "claude"]).0,
        0
    );
    assert_eq!(mode(&settings), 0o644);
    assert_eq!(mode(&backup), 0o600);
    assert!(!config.join("settings.json.rotter-tmp").exists());
    fs::remove_dir_all(&config).unwrap();
}

#[test]
fn symlinked_backup_or_temporary_is_never_followed() {
    use std::os::unix::fs::symlink;
    let config = temp("links");
    let canary = config.join("canary");
    fs::write(&canary, "canary").unwrap();
    let settings = config.join("settings.json");
    let backup = config.join("settings.json.rotter-bak");
    let temporary = config.join("settings.json.rotter-tmp");
    fs::write(&settings, r#"{"model": "x"}"#).unwrap();

    symlink(&canary, &backup).unwrap();
    let (code, text) = integration(&config, &["install", "claude"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("rotter-bak"), "{text}");
    assert_eq!(fs::read_to_string(&canary).unwrap(), "canary");
    assert_eq!(fs::read_to_string(&settings).unwrap(), r#"{"model": "x"}"#);
    assert!(
        fs::symlink_metadata(&backup)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    fs::remove_file(&backup).unwrap();

    symlink(&canary, &temporary).unwrap();
    let (code, text) = integration(&config, &["install", "claude"]);
    assert_eq!(code, 2, "{text}");
    assert_eq!(fs::read_to_string(&canary).unwrap(), "canary");
    assert_eq!(fs::read_to_string(&settings).unwrap(), r#"{"model": "x"}"#);
    fs::remove_file(&temporary).unwrap();
    fs::write(&temporary, "stale").unwrap();
    assert_eq!(integration(&config, &["install", "claude"]).0, 0);
    assert!(!temporary.exists());

    fs::remove_file(&backup).unwrap();
    symlink(&canary, &backup).unwrap();
    let (code, text) = integration(&config, &["uninstall", "claude"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        document(&text, "rotter.integration/1")["notes"],
        serde_json::json!([format!(
            "left {} alone: it is not a regular file",
            backup.display()
        )]),
        "{text}"
    );
    assert!(
        !fs::read_to_string(&settings)
            .unwrap()
            .contains("claude-stop")
    );
    assert!(
        fs::read_to_string(&settings)
            .unwrap()
            .contains(r#""model": "x""#)
    );
    assert!(
        fs::symlink_metadata(&backup)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read_to_string(&canary).unwrap(), "canary");
    fs::remove_dir_all(&config).unwrap();
}

#[test]
fn uninstall_backup_cleanup_follows_a_successful_read() {
    let config = temp("cleanup");
    let settings = config.join("settings.json");
    let backup = config.join("settings.json.rotter-bak");
    assert_eq!(integration(&config, &["install", "claude"]).0, 0);
    fs::write(&backup, "old").unwrap();
    fs::write(&settings, "{").unwrap();
    assert_eq!(integration(&config, &["uninstall", "claude"]).0, 2);
    assert_eq!(fs::read_to_string(&backup).unwrap(), "old");
    fs::write(&settings, "{}").unwrap();
    let (code, text) = integration(&config, &["uninstall", "claude"]);
    assert_eq!(code, 0, "{text}");
    let done = document(&text, "rotter.integration/1");
    assert_eq!(done["result"], "not_installed", "{text}");
    assert_eq!(
        done["notes"],
        serde_json::json!([format!("removed {}", backup.display())]),
        "{text}"
    );
    assert!(!backup.exists());
    assert_eq!(
        fs::read_to_string(&settings).unwrap(),
        "{}",
        "not rewritten"
    );
    fs::remove_dir_all(&config).unwrap();
}

#[test]
fn fifo_settings_fail_promptly() {
    let config = temp("fifo");
    let settings = config.join("settings.json");
    assert!(
        Command::new("mkfifo")
            .arg(&settings)
            .status()
            .unwrap()
            .success()
    );
    for args in [&["install", "claude"][..], &["uninstall", "claude"]] {
        let (code, text) = integration(&config, args);
        assert_eq!(code, 2, "{args:?}: {text}");
        assert!(text.contains("not a regular file"), "{args:?}: {text}");
    }
    let (code, text) = integration(&config, &["status"]);
    assert_eq!(code, 0, "{text}");
    let claude = status_host(&text, "claude");
    assert_eq!(claude["state"], "error", "{text}");
    assert!(
        claude["detail"]
            .as_str()
            .unwrap()
            .contains("not a regular file"),
        "{text}"
    );
    // The hook falls back to the default timeout instead of blocking.
    let repo = changed_repo("fifo-repo");
    let state = temp("fifo-state");
    fs::create_dir_all(state.join("claude")).unwrap();
    assert!(
        Command::new("mkfifo")
            .arg(state.join("claude/settings.json"))
            .status()
            .unwrap()
            .success()
    );
    let stop = format!(r#"{{"session_id": "f", "cwd": "{}"}}"#, repo.display());
    assert!(hook(&stop, &state).contains(r#""decision":"block""#));
    for dir in [config, repo, state] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn status_prints_a_non_integer_timeout_readably() {
    let config = temp("strtimeout");
    seed_settings(&config, serde_json::json!("60"));
    let (_, text) = integration(&config, &["status"]);
    let claude = status_host(&text, "claude");
    assert_eq!(claude["state"], "mismatch", "{text}");
    assert!(
        claude["detail"]
            .as_str()
            .unwrap()
            .starts_with(r#"installed (timeout "60" (not a number), expected 90)"#),
        "{text}"
    );
    fs::remove_dir_all(&config).unwrap();
}

#[test]
fn hook_commands_quote_the_repository_path() {
    let repo = changed_repo("foo;bar");
    let state = temp("quote-state");
    let stop = serde_json::json!({ "session_id": "q", "cwd": repo }).to_string();
    let output = hook(&stop, &state);
    let value: serde_json::Value = serde_json::from_str(&output).unwrap();
    let reason = value["reason"].as_str().unwrap();
    let exe = format!("'{}'", env!("CARGO_BIN_EXE_rotter"));
    assert!(
        reason.contains(&format!(
            "`{exe} extract --worktree --include-untracked -C '{}'`",
            repo.display()
        )),
        "{reason}"
    );
    assert!(reason.contains(&format!("`{exe} --skill`")), "{reason}");
    fs::remove_dir_all(&repo).unwrap();
    fs::remove_dir_all(&state).unwrap();
}

#[test]
fn relative_path_git_is_never_run() {
    use std::os::unix::fs::PermissionsExt;
    let repo = changed_repo("relgit-repo");
    let state = temp("relgit-state");
    let marker = state.join("fake-git-ran");
    let fake = repo.join("git");
    fs::write(
        &fake,
        format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display()),
    )
    .unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!(".:{}", std::env::var("PATH").unwrap());
    let stop = format!(r#"{{"session_id": "g", "cwd": "{}"}}"#, repo.display());
    let output = hook_in(&stop, &state, &repo, &[("PATH", path.as_str())]);
    assert!(output.contains(r#""decision":"block""#), "{output}");
    assert!(!marker.exists(), "the repository's git was executed");
    fs::remove_dir_all(&repo).unwrap();
    fs::remove_dir_all(&state).unwrap();
}

#[test]
fn config_notes_are_announced_once_per_session() {
    let repo = changed_repo("notes-repo");
    let clean = temp("notes-clean");
    git(&clean, &["init", "-q", "-b", "main"]);
    let state = temp("notes-state");
    write_config(&state.join("xdg-config"), "parse_timeout_seconds = 0\n");
    let input = |cwd: &Path, session: &str| {
        format!(
            r#"{{"session_id": "{session}", "cwd": "{}"}}"#,
            cwd.display()
        )
    };
    let first = hook(&input(&clean, "n"), &state);
    assert!(first.contains("config error"), "{first}");
    assert_eq!(hook(&input(&clean, "n"), &state), "", "note repeated");
    let review = hook(&input(&repo, "n"), &state);
    assert!(review.contains(r#""decision":"block""#), "{review}");
    assert!(!review.contains("systemMessage"), "{review}");
    assert!(hook(&input(&clean, "m"), &state).contains("config error"));
    write_config(&state.join("xdg-config"), "parse_timeout_seconds = 4000\n");
    assert!(hook(&input(&clean, "n"), &state).contains("4000"));
    for dir in [repo, clean, state] {
        fs::remove_dir_all(dir).unwrap();
    }
}

fn grok_command() -> String {
    format!("'{}' hook grok-stop || true", env!("CARGO_BIN_EXE_rotter"))
}

fn grok_document(command: &str, timeout: u64) -> serde_json::Value {
    serde_json::json!({ "hooks": { "Stop": [{ "hooks": [
        { "type": "command", "command": command, "timeout": timeout }
    ] }] } })
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// A canonical temporary directory, so printed paths compare exactly.
fn canonical_temp(name: &str) -> PathBuf {
    fs::canonicalize(temp(name)).unwrap()
}

#[test]
fn grok_install_writes_one_private_file_and_uninstall_removes_it() {
    let root = canonical_temp("grok-install");
    let hooks = root.join("grok/hooks");
    let file = hooks.join("rotter.json");
    fs::create_dir(root.join("grok")).unwrap();
    let (code, text) = integration_umask(&root, "000", &["install", "grok"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(result(&text), "installed", "{text}");
    assert_eq!(
        document(&text, "rotter.integration/1")["path"],
        file.display().to_string()
    );
    assert_eq!(mode(&hooks), 0o700, "missing hooks/ is created private");
    assert_eq!(mode(&file), 0o600, "0600 even under umask 000");
    assert_eq!(read_json(&file), grok_document(&grok_command(), 90));
    let (code, text) = integration(&root, &["install", "grok"]);
    assert_eq!(
        (code, result(&text).as_str()),
        (0, "already_installed"),
        "{text}"
    );

    set_mode(&file, 0o644);
    let xdg = root.join("xdg-config");
    write_config(&xdg, "parse_timeout_seconds = 300\n");
    let (code, text) = integration_umask(&root, "000", &["install", "grok"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(result(&text), "updated", "{text}");
    assert_eq!(read_json(&file), grok_document(&grok_command(), 330));
    assert_eq!(mode(&file), 0o600);

    let temporary = hooks.join("rotter.json.rotter-tmp");
    fs::write(&temporary, "stale").unwrap();
    write_config(&xdg, "");
    assert_eq!(integration(&root, &["install", "grok"]).0, 0);
    assert_eq!(
        read_json(&file)["hooks"]["Stop"][0]["hooks"][0]["timeout"],
        90
    );
    let canary = root.join("canary");
    fs::write(&canary, "canary").unwrap();
    std::os::unix::fs::symlink(&canary, &temporary).unwrap();
    write_config(&xdg, "parse_timeout_seconds = 300\n");
    assert_eq!(integration(&root, &["install", "grok"]).0, 2);
    assert_eq!(fs::read_to_string(&canary).unwrap(), "canary");
    assert_eq!(
        read_json(&file)["hooks"]["Stop"][0]["hooks"][0]["timeout"],
        90
    );
    fs::remove_file(&temporary).unwrap();
    assert_eq!(
        listing(&hooks),
        ["rotter.json"],
        "only rotter.json ends in .json"
    );

    let (code, text) = integration(&root, &["uninstall", "grok"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(result(&text), "removed", "{text}");
    assert!(listing(&hooks).is_empty(), "{:?}", listing(&hooks));
    let (code, text) = integration(&root, &["uninstall", "grok"]);
    assert_eq!(
        (code, result(&text).as_str()),
        (0, "not_installed"),
        "{text}"
    );
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn grok_target_must_exist_and_be_private() {
    let root = canonical_temp("grok-target");
    let grok = root.join("grok");
    let (code, text) = integration(&root, &["install", "grok"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("does not exist"), "{text}");
    assert!(!grok.exists(), "a missing Grok home is never created");

    fs::create_dir(&grok).unwrap();
    set_mode(&grok, 0o775);
    let (code, text) = integration(&root, &["install", "grok"]);
    assert_eq!(code, 2, "{text}");
    assert!(!grok.join("hooks").exists(), "{text}");
    set_mode(&grok, 0o700);
    fs::create_dir(grok.join("hooks")).unwrap();
    set_mode(&grok.join("hooks"), 0o770);
    let (code, text) = integration(&root, &["install", "grok"]);
    assert_eq!(code, 2, "{text}");
    assert!(listing(&grok.join("hooks")).is_empty());
    fs::remove_dir(grok.join("hooks")).unwrap();
    std::os::unix::fs::symlink(&root, grok.join("hooks")).unwrap();
    let (code, text) = integration(&root, &["install", "grok"]);
    assert_eq!(code, 2, "symlinked hooks/: {text}");
    assert!(!root.join("rotter.json").exists());
    fs::remove_file(grok.join("hooks")).unwrap();

    let dot = root.join("home/.grok");
    fs::create_dir_all(&dot).unwrap();
    let relative = [("GROK_HOME", Some("rel-grok"))];
    let (code, text) = integration_env(&root, &["install", "grok"], &relative);
    assert_eq!(code, 0, "{text}");
    assert!(dot.join("hooks/rotter.json").is_file());
    assert!(!root.join("rel-grok").exists() && !grok.join("hooks").exists());
    let neither = [("GROK_HOME", Some("rel-grok")), ("HOME", None)];
    for args in [&["install", "grok"][..], &["uninstall", "grok"]] {
        let (code, text) = integration_env(&root, args, &neither);
        assert_eq!(code, 2, "{args:?}: {text}");
        assert!(text.contains("GROK_HOME"), "{text}");
    }
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn foreign_or_unsafe_rotter_json_is_left_alone() {
    let root = canonical_temp("grok-foreign");
    let hooks = root.join("grok/hooks");
    fs::create_dir_all(&hooks).unwrap();
    let file = hooks.join("rotter.json");
    let ours = grok_document(&grok_command(), 90);
    let mut env = ours.clone();
    env["hooks"]["Stop"][0]["hooks"][0]["env"] = serde_json::json!({ "X": "1" });
    let mut matcher = ours.clone();
    matcher["hooks"]["Stop"][0]["matcher"] = "".into();
    let mut event = ours.clone();
    event["hooks"]["SessionStart"] = ours["hooks"]["Stop"].clone();
    let foreign = serde_json::json!({ "hooks": { "Stop": [{ "hooks": [
        { "type": "command", "command": "other", "timeout": 90 }
    ] }] } });
    let canary = root.join("canary.json");
    for (name, content, file_mode) in [
        ("foreign", foreign.to_string(), 0o600),
        ("env", env.to_string(), 0o600),
        ("matcher", matcher.to_string(), 0o600),
        ("second event", event.to_string(), 0o600),
        ("not json", "{".to_owned(), 0o600),
        ("0666", ours.to_string(), 0o666),
        ("symlink", String::new(), 0o600),
    ] {
        if name == "symlink" {
            fs::write(&canary, ours.to_string()).unwrap();
            std::os::unix::fs::symlink(&canary, &file).unwrap();
        } else {
            fs::write(&file, &content).unwrap();
            set_mode(&file, file_mode);
        }
        for args in [&["install", "grok"][..], &["uninstall", "grok"]] {
            let (code, text) = integration(&root, args);
            assert_eq!(code, 2, "{name} {args:?}: {text}");
        }
        let (code, text) = integration(&root, &["status"]);
        assert_eq!(code, 0, "{name}: {text}");
        let state = if matches!(name, "0666" | "symlink") {
            "error"
        } else {
            "foreign"
        };
        assert_eq!(status_host(&text, "grok")["state"], state, "{name}: {text}");
        if name == "symlink" {
            assert!(fs::symlink_metadata(&file).unwrap().is_symlink());
            assert_eq!(fs::read_to_string(&canary).unwrap(), ours.to_string());
        } else {
            assert_eq!(fs::read_to_string(&file).unwrap(), content, "{name}");
            assert_eq!(mode(&file), file_mode, "{name}");
        }
        fs::remove_file(&file).unwrap();
        assert_eq!(listing(&hooks), Vec::<String>::new(), "{name}");
    }
    fs::remove_dir_all(&root).unwrap();
}

fn host_state(text: &str, id: &str) -> (String, String, String) {
    let host = status_host(text, id);
    let field = |key: &str| host[key].as_str().unwrap_or("null").to_owned();
    (field("state"), field("detail"), field("path"))
}

fn owned(state: &str, detail: &str, path: &Path) -> (String, String, String) {
    (
        state.to_owned(),
        detail.to_owned(),
        path.display().to_string(),
    )
}

#[test]
fn status_reports_each_host_with_its_path() {
    let root = canonical_temp("status");
    fs::create_dir(root.join("grok")).unwrap();
    let settings = root.join("settings.json");
    let file = root.join("grok/hooks/rotter.json");
    let status = || {
        let (code, text) = integration(&root, &["status"]);
        assert_eq!(code, 0, "{text}");
        text
    };
    let text = status();
    assert_eq!(
        host_state(&text, "claude"),
        owned("not_installed", "not installed", &settings)
    );
    assert_eq!(
        host_state(&text, "grok"),
        owned("not_installed", "not installed", &file)
    );
    let status_document = document(&text, "rotter.status/1");
    assert_eq!(status_document["compat"]["state"], "not_found", "{text}");
    assert_eq!(
        status_document["executable"],
        serde_json::json!({ "path": env!("CARGO_BIN_EXE_rotter"), "trusted": true,
            "detail": "safe to register" })
    );

    assert_eq!(integration(&root, &["install", "claude"]).0, 0);
    assert_eq!(integration(&root, &["install", "grok"]).0, 0);
    let text = status();
    assert_eq!(
        host_state(&text, "claude"),
        owned("installed", "installed (current)", &settings)
    );
    assert_eq!(
        host_state(&text, "grok"),
        owned("installed", "installed (current)", &file)
    );

    let edit = |path: &Path, key: &str, value: serde_json::Value| {
        let mut json = read_json(path);
        json["hooks"]["Stop"][0]["hooks"][0][key] = value;
        fs::write(path, json.to_string()).unwrap();
    };
    edit(&settings, "timeout", 5.into());
    edit(&file, "timeout", 5.into());
    let text = status();
    assert_eq!(
        host_state(&text, "claude"),
        owned(
            "mismatch",
            "installed (timeout 5, expected 90); run `rotter integration install claude`",
            &settings
        )
    );
    assert_eq!(
        host_state(&text, "grok"),
        owned(
            "mismatch",
            "installed (timeout 5, expected 90); run `rotter integration install grok`",
            &file
        )
    );
    edit(
        &settings,
        "command",
        "'/else/rotter' hook claude-stop || true".into(),
    );
    edit(
        &file,
        "command",
        "'/else/rotter' hook grok-stop || true".into(),
    );
    let text = status();
    for (id, path) in [("claude", &settings), ("grok", &file)] {
        let (state, detail, shown) = host_state(&text, id);
        assert_eq!(state, "other_binary", "{text}");
        assert!(
            detail.starts_with("installed for another binary: '/else/rotter'"),
            "{text}"
        );
        assert_eq!(shown, path.display().to_string());
    }
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn status_compat_check_is_read_only_and_tolerant() {
    let root = canonical_temp("compat");
    let dot_claude = root.join("home/.claude");
    fs::create_dir_all(&dot_claude).unwrap();
    let literal = dot_claude.join("settings.json");
    let compat = |text: &str| {
        let compat = &document(text, "rotter.status/1")["compat"];
        (
            compat["state"].as_str().unwrap().to_owned(),
            compat["detail"].as_str().unwrap_or("null").to_owned(),
        )
    };
    // (i) $HOME/.claude/settings.json is the Claude settings file and holds the rotter entry.
    let same = dot_claude.display().to_string();
    let same = [("CLAUDE_CONFIG_DIR", Some(same.as_str()))];
    assert_eq!(integration_env(&root, &["install", "claude"], &same).0, 0);
    let (code, text) = integration_env(&root, &["status"], &same);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        compat(&text),
        (
            "found".to_owned(),
            format!(
                "found a Claude entry that Grok's Claude compatibility can pick up (whether \
                 compat is enabled was not checked) ({})",
                literal.display()
            )
        )
    );
    let before = fs::read(&literal).unwrap();
    // (ii) The primary settings are a different, readable file; only the compat path is
    // unreadable or a FIFO.
    fs::write(root.join("settings.json"), "{}").unwrap();
    set_mode(&literal, 0o000);
    let (code, text) = integration(&root, &["status"]);
    assert_eq!(code, 0, "{text}");
    let (state, detail) = compat(&text);
    assert_eq!(state, "unknown", "{text}");
    assert!(
        detail.starts_with("Claude compatibility entry unknown: ")
            && detail.contains("cannot read"),
        "{text}"
    );
    assert_eq!(
        status_host(&text, "claude")["state"],
        "not_installed",
        "{text}"
    );
    set_mode(&literal, 0o600);
    assert_eq!(fs::read(&literal).unwrap(), before, "never written");
    fs::remove_file(&literal).unwrap();
    assert!(
        Command::new("mkfifo")
            .arg(&literal)
            .status()
            .unwrap()
            .success()
    );
    let (code, text) = integration(&root, &["status"]);
    assert_eq!(code, 0, "{text}");
    let (state, detail) = compat(&text);
    assert_eq!(state, "unknown", "{text}");
    assert!(
        detail.starts_with("Claude compatibility entry unknown: ")
            && detail.contains("not a regular file"),
        "{text}"
    );
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_link_that_starts_rotter_is_registered_and_not_its_target() {
    let root = canonical_temp("exe-link");
    let [version, bin] = ["v1", "bin"].map(|name| root.join(name));
    fs::create_dir(&version).unwrap();
    fs::create_dir(&bin).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_rotter"), version.join("rotter")).unwrap();
    let link = bin.join("rotter");
    std::os::unix::fs::symlink(version.join("rotter"), &link).unwrap();
    // finish_env tries again while another thread's child holds the new copy open; the shell below
    // does not.
    let mut first = Command::new(version.join("rotter"));
    first.arg("--version");
    assert_eq!(finish_env(&root, first, &[]).0, 0);
    // finish_env starts it one directory below the root, so the first entry also finds the link.
    let path = format!(
        "../bin:{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap()
    );
    for (name, program) in [("path", "rotter"), ("link", link.to_str().unwrap())] {
        let config = root.join(name);
        fs::create_dir(&config).unwrap();
        // The shell finds the program in the PATH that rotter also gets.
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "exec \"$0\" integration install claude", program]);
        let (code, text) = finish_env(&config, command, &[("PATH", Some(&path))]);
        assert_eq!(code, 0, "{name}: {text}");
        let settings = fs::read_to_string(config.join("settings.json")).unwrap();
        let expected = format!("'{}' hook claude-stop || true", link.display());
        assert!(settings.contains(&expected), "{name}: {settings}");
    }
    // Another name: on Linux the target, which is an entry that each rotter knows.
    if cfg!(target_os = "linux") {
        let other = bin.join("rr");
        std::os::unix::fs::symlink(version.join("rotter"), &other).unwrap();
        let config = root.join("other");
        fs::create_dir(&config).unwrap();
        let mut command = Command::new(&other);
        command.args(["integration", "install", "claude"]);
        let (code, text) = finish_env(&config, command, &[]);
        assert_eq!(code, 0, "{text}");
        let settings = fs::read_to_string(config.join("settings.json")).unwrap();
        let expected = format!("'{}' hook", version.join("rotter").display());
        assert!(settings.contains(&expected), "{settings}");
    }
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn untrusted_executable_is_never_registered() {
    let root = canonical_temp("exe");
    for (dir, dir_mode) in [(root.join("bin$HOME"), 0o700), (root.join("shared"), 0o770)] {
        let work = root.join("work");
        fs::create_dir_all(work.join("grok")).unwrap();
        fs::create_dir(&dir).unwrap();
        let exe = dir.join("rotter");
        fs::copy(env!("CARGO_BIN_EXE_rotter"), &exe).unwrap();
        set_mode(&dir, dir_mode);
        let run = |args: &[&str]| {
            let mut command = Command::new(&exe);
            command.arg("integration").args(args);
            finish(&work, command)
        };
        for name in ["claude", "grok"] {
            let (code, text) = run(&["install", name]);
            assert_eq!(code, 2, "{} {name}: {text}", dir.display());
            assert!(text.contains("refusing to register"), "{text}");
        }
        assert!(!work.join("settings.json").exists());
        assert!(listing(&work.join("grok")).is_empty(), "nothing written");
        let (code, text) = run(&["status"]);
        assert_eq!(code, 0, "{text}");
        let executable = &document(&text, "rotter.status/1")["executable"];
        assert_eq!(executable["trusted"], false, "{text}");
        assert_eq!(executable["path"], exe.display().to_string(), "{text}");
        assert!(
            executable["detail"]
                .as_str()
                .unwrap()
                .starts_with("refusing to register"),
            "{text}"
        );
        set_mode(&dir, 0o700);
        fs::remove_dir_all(&work).unwrap();
    }
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn unknown_hooks_and_failing_binaries_never_block() {
    let root = canonical_temp("unknown");
    for args in [
        &["hook", "bogus"][..],
        &["hook"],
        &["hook", "claude-stop", "x"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_rotter"))
            .args(args)
            .current_dir(&root)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("unknown hook"),
            "{output:?}"
        );
    }
    fs::create_dir(root.join("grok")).unwrap();
    assert_eq!(integration(&root, &["install", "grok"]).0, 0);
    assert_eq!(integration(&root, &["install", "claude"]).0, 0);
    let stub = root.join("stub");
    fs::write(&stub, "#!/bin/sh\nexit 2\n").unwrap();
    set_mode(&stub, 0o755);
    let installed = [
        read_json(&root.join("grok/hooks/rotter.json")),
        read_json(&root.join("settings.json")),
    ];
    for document in installed {
        let command = document["hooks"]["Stop"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap()
            .replace(env!("CARGO_BIN_EXE_rotter"), &stub.display().to_string());
        assert!(command.ends_with(" || true"), "{command}");
        let output = Command::new("/bin/sh")
            .args(["-c", &command])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{command}: {output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
    }
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn install_claude_migrates_the_old_command_form() {
    let config = temp("migrate");
    let old = format!("'{}' hook claude-stop", env!("CARGO_BIN_EXE_rotter"));
    let seed = || {
        let settings = serde_json::json!({ "hooks": { "Stop": [
            { "hooks": [{ "type": "command", "command": "other" }] },
            { "hooks": [{ "type": "command", "command": old, "timeout": 90 }] }
        ] } });
        fs::write(config.join("settings.json"), settings.to_string()).unwrap();
    };
    let commands = || -> Vec<String> {
        read_json(&config.join("settings.json"))["hooks"]["Stop"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|group| group["hooks"].as_array().unwrap().clone())
            .map(|entry| entry["command"].as_str().unwrap().to_owned())
            .collect()
    };
    seed();
    let (state, detail, _) = host_state(&integration(&config, &["status"]).1, "claude");
    assert_eq!(state, "mismatch");
    assert!(
        detail.contains("older command"),
        "status names the old form"
    );
    let (code, text) = integration(&config, &["install", "claude"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(result(&text), "updated", "{text}");
    assert_eq!(commands(), ["other".to_owned(), command()]);
    let (state, detail, _) = host_state(&integration(&config, &["status"]).1, "claude");
    assert_eq!(
        (state.as_str(), detail.as_str()),
        ("installed", "installed (current)")
    );
    seed();
    assert_eq!(integration(&config, &["uninstall", "claude"]).0, 0);
    assert_eq!(commands(), ["other"]);
    fs::remove_dir_all(&config).unwrap();
}

fn grok_input(session: &str, cwd: &Path, extra: serde_json::Value) -> String {
    let mut input = serde_json::json!({
        "hookEventName": "stop",
        "hook_event_name": "Stop",
        "sessionId": session,
        "cwd": cwd,
        "workspaceRoot": cwd,
        "permissionMode": "default",
        "promptId": "p1",
        "stopHookActive": false,
        "lastAssistantMessage": "SECRET-last-message",
        "reason": "end_turn",
    });
    for (key, value) in extra.as_object().unwrap() {
        if value.is_null() {
            input.as_object_mut().unwrap().remove(key);
        } else {
            input[key] = value.clone();
        }
    }
    input.to_string()
}

fn is_block(stdout: &str) -> bool {
    stdout.contains(r#""decision":"block""#)
}

/// A `rotter hook grok-stop` run with these streams; returns what it wrote to a piped stdout.
fn grok_streams(input: &str, state: &Path, stdout: Stdio, stderr: Stdio) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rotter"))
        .args(["hook", "grok-stop"])
        .current_dir(state)
        .env("HOME", state.join("home"))
        .env("ROTTER_STATE_DIR", state)
        .env("XDG_CONFIG_HOME", state.join("xdg-config"))
        .env("XDG_CACHE_HOME", state.join("xdg-cache"))
        .env("XDG_STATE_HOME", state.join("xdg-state"))
        .env("CLAUDE_CONFIG_DIR", state.join("claude"))
        .env("GROK_HOME", state.join("grok"))
        .env("CODEX_HOME", state.join("codex"))
        .env("COPILOT_HOME", state.join("copilot"))
        .stdin(Stdio::piped())
        .stdout(stdout)
        .stderr(stderr)
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    String::from_utf8(output.stdout).unwrap()
}

/// A stream that nobody reads: each write to it fails with EPIPE.
fn unread() -> Stdio {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    writer.into()
}

#[test]
fn a_block_that_cannot_be_written_is_not_recorded() {
    let repo = changed_repo("grok-epipe");
    let state = temp("grok-epipe-state");
    let input = grok_input("e", &repo, serde_json::json!({}));
    grok_streams(&input, &state, unread(), Stdio::null());
    assert!(!state.join("grok-stop/e").exists());
    let (again, _) = grok(&input, &state, &[]);
    assert!(again.contains("\"block\""), "{again}");
}

#[test]
fn a_note_that_cannot_be_written_does_not_lose_the_block() {
    let repo = changed_repo("grok-stderr");
    let state = temp("grok-stderr-state");
    write_config(&state.join("xdg-config"), "parse_timeout_seconds = 0\n");
    let input = grok_input("e", &repo, serde_json::json!({}));
    let stdout = grok_streams(&input, &state, Stdio::piped(), unread());
    assert!(is_block(&stdout), "{stdout:?}");
    for dir in [repo, state] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn grok_stop_blocks_once_per_new_report() {
    use serde_json::json;
    let repo = changed_repo("grok-repo");
    let state = temp("grok-state");
    let input = |session: &str, extra| grok_input(session, &repo, extra);
    let (first, stderr) = grok(&input("g", json!({})), &state, &[]);
    let value: serde_json::Value = serde_json::from_str(&first).unwrap();
    assert_eq!(value["decision"], "block", "{first}");
    assert_eq!(
        value.as_object().unwrap().len(),
        2,
        "only decision and reason: {first}"
    );
    assert!(
        value["reason"].as_str().unwrap().contains("--skill"),
        "{first}"
    );
    assert!(
        !(first.clone() + &stderr).contains("SECRET"),
        "never echoed"
    );
    assert_eq!(stderr, "");
    assert!(state.join("grok-stop/g").is_file());
    assert_eq!(
        grok(&input("g", json!({})), &state, &[]).0,
        "",
        "same report"
    );
    assert_eq!(
        grok(&input("h", json!({ "stopHookActive": true })), &state, &[]).0,
        ""
    );

    // The session-end Stop never runs git.
    let wrapper = state.join("wrapper");
    let log = state.join("git.log");
    let real = common::real_git();
    common::native_git(
        &wrapper,
        &[
            ("log", &log.display().to_string()),
            ("real", &real.display().to_string()),
        ],
    );
    let path = format!("{}:{}", wrapper.display(), std::env::var("PATH").unwrap());
    let env = [("PATH", path.as_str())];
    for reason in ["shutdown", "channel_closed"] {
        let (stdout, stderr) = grok(&input("end", json!({ "reason": reason })), &state, &env);
        assert_eq!(stdout + &stderr, "", "{reason}");
        assert!(!log.exists(), "{reason}: git ran");
    }
    assert!(is_block(&grok(&input("end", json!({})), &state, &env).0));
    assert!(log.exists(), "positive control: the wrapper is used");

    // cwd must be absolute and free of control characters; workspaceRoot is the fallback.
    for cwd in [
        json!("relative/dir"),
        json!(format!("{}\n", repo.display())),
    ] {
        let extra = json!({ "cwd": cwd, "workspaceRoot": null });
        assert_eq!(
            grok(&input("c", extra), &state, &[]),
            (String::new(), String::new())
        );
    }
    let root_only = json!({ "cwd": null });
    assert!(is_block(&grok(&input("w", root_only), &state, &[]).0));

    // Notes go to stderr, never into the decision, and are not marked as announced.
    let clean = temp("grok-clean");
    git(&clean, &["init", "-q", "-b", "main"]);
    write_config(&state.join("xdg-config"), "parse_timeout_seconds = 0\n");
    for _ in 0..2 {
        let (stdout, stderr) = grok(&grok_input("n", &clean, json!({})), &state, &[]);
        assert_eq!(stdout, "");
        assert!(stderr.starts_with("rotter: config error"), "{stderr}");
    }
    let (stdout, stderr) = grok(&input("n", json!({})), &state, &[]);
    assert!(
        is_block(&stdout) && !stdout.contains("systemMessage"),
        "{stdout}"
    );
    assert!(stderr.contains("config error"), "{stderr}");
    for dir in [repo, state, clean] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn native_and_compat_registrations_ask_once() {
    use serde_json::json;
    let repo = changed_repo("double-repo");
    let state = temp("double-state");
    let claude = |input: &str| hook(input, &state);
    let input = grok_input("d1", &repo, json!({}));
    assert!(is_block(&grok(&input, &state, &[]).0));
    assert_eq!(claude(&input), "");
    let input = grok_input("d2", &repo, json!({}));
    assert!(is_block(&claude(&input)));
    assert_eq!(grok(&input, &state, &[]).0, "");

    // The compat hook's short timeout gives a zero-unit timed-out report, which must not make
    // the native report ask again.
    seed_settings(&state.join("claude"), json!(10));
    let turn = grok_input("r", &repo, json!({}));
    let continuation = grok_input("r", &repo, json!({ "stopHookActive": true }));
    let mut blocks = 0;
    for round in 0..3 {
        let native = grok(&turn, &state, &[]).0;
        let compat = claude(&turn);
        blocks += usize::from(is_block(&native)) + usize::from(is_block(&compat));
        assert!(!is_block(&compat), "{compat}");
        if round == 0 {
            assert!(compat.contains("could not be analysed"), "{compat}");
        } else {
            assert_eq!((native.as_str(), compat.as_str()), ("", ""));
        }
        assert_eq!(grok(&continuation, &state, &[]).0, "");
        assert_eq!(claude(&continuation), "");
    }
    assert_eq!(blocks, 1);
    fs::write(
        repo.join("b.lua"),
        "-- G.\nlocal function g() return 1 end\n",
    )
    .unwrap();
    assert!(is_block(&grok(&turn, &state, &[]).0));
    fs::remove_dir_all(&repo).unwrap();
    fs::remove_dir_all(&state).unwrap();
}

#[test]
fn grok_run_budget_comes_from_rotter_json() {
    let repo = changed_repo("grok-budget-repo");
    let state = temp("grok-budget-state");
    let hooks = state.join("grok/hooks");
    fs::create_dir_all(&hooks).unwrap();
    // min(90, 10) - 15 saturates to zero: the run deadline is the hook's start.
    let document = grok_document(&grok_command(), 10);
    fs::write(hooks.join("rotter.json"), document.to_string()).unwrap();
    let input = grok_input("b", &repo, serde_json::json!({}));
    let (stdout, stderr) = grok(&input, &state, &[]);
    assert_eq!(stdout, "");
    assert!(stderr.contains("could not be analysed"), "{stderr}");
    // A FIFO rotter.json does not block the hook: Grok's 600 applies.
    fs::remove_file(hooks.join("rotter.json")).unwrap();
    assert!(
        Command::new("mkfifo")
            .arg(hooks.join("rotter.json"))
            .status()
            .unwrap()
            .success()
    );
    assert!(is_block(&grok(&input, &state, &[]).0));
    fs::remove_dir_all(&repo).unwrap();
    fs::remove_dir_all(&state).unwrap();
}

#[test]
fn only_a_host_that_runs_the_hook_in_the_project_falls_back_to_its_directory() {
    let repo = changed_repo("cwd-fallback");
    let state = temp("cwd-fallback-state");
    // Claude Code runs the hook in the project: without a cwd key, the process's directory.
    let blocked = hook_in(r#"{"session_id": "nf"}"#, &state, &repo, &[]);
    assert!(blocked.contains(r#""decision":"block""#), "{blocked}");
    // A relative cwd is refused, not resolved against the process's directory.
    let relative = hook_in(r#"{"session_id": "rel", "cwd": "."}"#, &state, &repo, &[]);
    assert_eq!(relative, "");
    // So is an absolute one with a control character, though it names a changed repository.
    let control = changed_repo("cwd-\u{1}-control");
    let input = serde_json::json!({ "session_id": "ctl", "cwd": control }).to_string();
    assert_eq!(hook_in(&input, &state, &repo, &[]), "");
    fs::remove_dir_all(&control).unwrap();
    // Grok Build does not, so without a cwd there is nothing to review.
    let input = grok_input(
        "nr",
        &repo,
        serde_json::json!({ "cwd": null, "workspaceRoot": null }),
    );
    let output = run_hook("grok-stop", &input, &state, &repo, &[]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "");
    fs::remove_dir_all(&repo).unwrap();
    fs::remove_dir_all(&state).unwrap();
}

#[test]
fn a_refused_cwd_runs_no_git() {
    let repo = temp("no-git-repo");
    git(&repo, &["init", "-q", "-b", "main"]);
    let control = temp("no-git-\u{1}-control");
    git(&control, &["init", "-q", "-b", "main"]);
    let state = temp("no-git-state");
    let wrapper = state.join("wrapper");
    let log = state.join("git.log");
    let real = common::real_git();
    common::native_git(
        &wrapper,
        &[
            ("log", &log.display().to_string()),
            ("real", &real.display().to_string()),
        ],
    );
    let path = format!("{}:{}", wrapper.display(), std::env::var("PATH").unwrap());
    let env = [("PATH", path.as_str())];
    let claude = |input: serde_json::Value| {
        let output = run_hook("claude-stop", &input.to_string(), &state, &repo, &env);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
    };
    claude(serde_json::json!({ "session_id": "ok", "cwd": repo }));
    assert!(log.exists(), "positive control: the wrapper is used");
    fs::remove_file(&log).unwrap();
    claude(serde_json::json!({ "session_id": "rel", "cwd": "." }));
    claude(serde_json::json!({ "session_id": "ctl", "cwd": control }));
    let input = grok_input(
        "nr",
        &repo,
        serde_json::json!({ "cwd": null, "workspaceRoot": null }),
    );
    let output = run_hook("grok-stop", &input, &state, &repo, &env);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(!log.exists(), "git ran for a refused cwd");
    for dir in [repo, control, state] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn a_shim_timeout_of_one_second_leaves_no_budget_and_zero_is_ignored() {
    let repo = changed_repo("shim-timeout");
    let state = temp("shim-timeout-state");
    let input = |session: &str| {
        format!(
            r#"{{"session_id": "{session}", "cwd": "{}"}}"#,
            repo.display()
        )
    };
    let run = |session: &str, extra: &[&str]| {
        let mut args = vec!["claude-stop"];
        args.extend(extra);
        let output = run_hook_args(&args, &input(session), &state, &state, &[]);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    // One second minus what the hook keeps for itself: nothing is parsed, so nothing blocks.
    let short = run("one", &["--timeout", "1"]);
    assert!(!short.contains(r#""decision":"block""#), "{short}");
    assert!(short.contains("could not be analysed"), "{short}");
    for (session, extra) in [("plain", &[][..]), ("zero", &["--timeout", "0"])] {
        let stdout = run(session, extra);
        assert!(
            stdout.contains(r#""decision":"block""#),
            "{extra:?}: {stdout}"
        );
    }
    fs::remove_dir_all(&repo).unwrap();
    fs::remove_dir_all(&state).unwrap();
}

#[test]
fn a_note_of_the_hook_has_no_raw_control_character() {
    let root = common::temp("note-clean");
    let repo = root.join("repo");
    common::changed_repo(&repo);
    // git cannot read this file, and names it.
    common::git(&repo, &["config", "diff.orderFile", "od\u{9b}d\u{202e}"]);
    let input = common::claude_input("clean", &repo);
    let output = common::rotter(&root, &["hook", "claude-stop"], &repo, &input, &[]);
    let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let note = answer["systemMessage"].as_str().unwrap();
    assert!(note.contains("extract failed"), "{note}");
    assert!(note.contains(r"od\u{9b}d\u{202e}"), "{note}");
    assert!(!note.contains(['\u{9b}', '\u{202e}']), "{note:?}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_review_request_limits_the_edit_and_has_no_repository_text() {
    let root = common::temp("request-limits");
    let repo = root.join("repo");
    common::changed_repo(&repo);
    let text = "package p\n\n// zztoken says one.\nfunc Zzunit() int { return 1 }\n";
    fs::write(repo.join("zzname.go"), text).unwrap();
    let input = common::claude_input("limits", &repo);
    let output = common::rotter(&root, &["hook", "claude-stop"], &repo, &input, &[]);
    let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let reason = answer["reason"].as_str().unwrap();
    for limit in [
        "remove the unnecessary comments you added or changed in this task",
        "do not edit anything else unless the user asked for it",
    ] {
        assert!(reason.contains(limit), "{limit}: {reason}");
    }
    for text in ["zztoken", "Zzunit", "zzname"] {
        assert!(!reason.contains(text), "{text}: {reason}");
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_git_that_blocks_ends_the_hook_with_a_note() {
    let root = common::temp("git-blocks");
    let blocked = |name: &str, fifo: &str| {
        let repo = root.join(name);
        common::changed_repo(&repo);
        let made = Command::new("mkfifo").arg(repo.join(fifo)).status();
        assert!(made.unwrap().success());
        repo
    };
    let ignore = blocked("ignore", ".gitignore");
    // This one blocks each git call, so also the first one.
    let config = blocked("config", "fifo");
    // The FIFO blocks `git config` too, so the file gets the line without git.
    let file = config.join(".git/config");
    let text = fs::read_to_string(&file).unwrap() + "[include]\n\tpath = ../fifo\n";
    fs::write(&file, text).unwrap();
    // The installed timeout is less than the default one of the host.
    let command = format!(
        "'{}' hook claude-stop || true",
        env!("CARGO_BIN_EXE_rotter")
    );
    let entry = serde_json::json!({ "type": "command", "command": command, "timeout": 10 });
    let settings = serde_json::json!({ "hooks": { "Stop": [{ "hooks": [entry] }] } });
    fs::create_dir_all(root.join("claude")).unwrap();
    fs::write(root.join("claude/settings.json"), settings.to_string()).unwrap();
    std::thread::scope(|scope| {
        for (session, repo) in [("ignore", &ignore), ("config", &config)] {
            let root = &root;
            scope.spawn(move || {
                let input = common::claude_input(session, repo);
                let start = std::time::Instant::now();
                let output = common::rotter(root, &["hook", "claude-stop"], repo, &input, &[]);
                assert!(start.elapsed() < std::time::Duration::from_secs(20));
                assert!(!common::is_block(&output), "{output:?}");
                let note = common::stdout(&output);
                assert!(note.contains("extract failed"), "{note}");
                assert!(note.contains("timed out"), "{note}");
            });
        }
    });
    fs::remove_dir_all(root).unwrap();
}
