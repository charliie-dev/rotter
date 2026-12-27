//! `rotter hook pi|letta|opencode` takes HOME from the password database. A case that runs one must
//! keep to a report without a comment and to a session of its own: no state in the real
//! home changes.

mod common;

use common::{claude_input, document, git, result, rotter, set_mode, status_host, stdout, temp};
use rotter::integration::render_shim;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const EXE: &str = env!("CARGO_BIN_EXE_rotter");
const HOSTS: [(&str, &str); 3] = [
    ("pi", "rotter-review.ts"),
    ("letta", "rotter-review.js"),
    ("opencode", "rotter-review.js"),
];

/// The engines each host runs its shims under (docs/hosts.md): Pi's npm package on Node and its
/// release binary on Bun, Letta's npm package on Node, OpenCode's binary on Bun.
fn engines(host: &str) -> &'static [&'static str] {
    match host {
        "pi" => &["node", "bun"],
        "letta" => &["node"],
        _ => &["bun"],
    }
}

fn integration(root: &Path, args: &[&str]) -> (i32, String) {
    let mut all = vec!["integration"];
    all.extend(args);
    let output = rotter(root, &all, root, "", &[]);
    let text = stdout(&output) + &String::from_utf8_lossy(&output.stderr);
    (output.status.code().unwrap(), text)
}

fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::symlink_metadata(path).unwrap().permissions().mode() & 0o777
}

fn paths(root: &Path, host: &str) -> (PathBuf, PathBuf) {
    match host {
        "pi" => (root.join("pi"), root.join("pi/extensions/rotter-review.ts")),
        "opencode" => (
            root.join("opencode"),
            root.join("opencode/plugins/rotter-review.js"),
        ),
        _ => (
            root.join("home/.letta"),
            root.join("home/.letta/mods/rotter-review.js"),
        ),
    }
}

fn status_of(root: &Path, host: &str) -> (String, String) {
    let (_, text) = integration(root, &["status"]);
    let found = status_host(&text, host);
    assert_eq!(found["support"], "experimental", "{text}");
    (
        found["state"].as_str().unwrap().to_owned(),
        found["detail"].as_str().unwrap().to_owned(),
    )
}

#[test]
fn shims_install_exactly_their_render_and_leave_foreign_code_alone() {
    for (host, _) in HOSTS {
        let root = temp("shim-install");
        let (dir, shim) = paths(&root, host);
        let (code, text) = integration(&root, &["install", host]);
        assert_eq!((code, text.contains("does not exist")), (2, true), "{text}");
        assert!(!dir.exists());
        fs::create_dir_all(&dir).unwrap();
        set_mode(&dir, 0o700);
        let (code, text) = integration(&root, &["install", host]);
        assert_eq!(code, 0, "{text}");
        let done = document(&text, "rotter.integration/1");
        assert_eq!(done["result"], "installed", "{text}");
        assert!(
            done["path"]
                .as_str()
                .unwrap()
                .ends_with(&shim.display().to_string()),
            "{text}"
        );
        assert!(
            done["notes"][0]
                .as_str()
                .unwrap()
                .ends_with("loads it at its next start"),
            "{text}"
        );
        // The default parse timeout (60) gives 90 seconds.
        let rendered = render_shim(host, EXE, 90).unwrap();
        assert_eq!(fs::read_to_string(&shim).unwrap(), rendered);
        assert_eq!(mode(&shim), 0o600);
        assert_eq!(mode(shim.parent().unwrap()), 0o700);
        let (code, text) = integration(&root, &["install", host]);
        assert_eq!(
            (code, result(&text).as_str()),
            (0, "already_installed"),
            "{text}"
        );
        let (state, detail) = status_of(&root, host);
        assert_eq!(
            (state.as_str(), detail.as_str()),
            ("installed", "installed (current)")
        );
        fs::write(&shim, render_shim(host, "/else/rotter", 90).unwrap()).unwrap();
        let (state, detail) = status_of(&root, host);
        assert_eq!(state, "other_binary");
        assert_eq!(detail, "installed for another binary: /else/rotter");
        let (code, text) = integration(&root, &["install", host]);
        assert_eq!((code, result(&text).as_str()), (0, "updated"), "{text}");
        assert_eq!(fs::read_to_string(&shim).unwrap(), rendered);
        fs::write(&shim, render_shim(host, EXE, 61).unwrap()).unwrap();
        let (state, detail) = status_of(&root, host);
        assert_eq!(state, "mismatch");
        assert!(detail.contains("timeout 61, expected 90"), "{detail}");
        let foreign = rendered.replace("MAX_STDOUT = 65536", "MAX_STDOUT = 99");
        fs::write(&shim, &foreign).unwrap();
        for args in [&["install", host][..], &["uninstall", host]] {
            let (code, text) = integration(&root, args);
            assert_eq!(code, 2, "{args:?}: {text}");
            assert!(text.contains("foreign code at rotter's path"), "{text}");
            assert_eq!(fs::read_to_string(&shim).unwrap(), foreign);
        }
        let (state, detail) = status_of(&root, host);
        assert_eq!(state, "foreign");
        assert!(
            detail.starts_with("foreign code at rotter's path, auto-loaded by"),
            "{detail}"
        );
        fs::write(&shim, b"\xff\xfe").unwrap();
        let (state, detail) = status_of(&root, host);
        assert_eq!(state, "foreign", "{detail}");
        let (code, text) = integration(&root, &["uninstall", host]);
        assert_eq!(code, 2, "{text}");
        assert!(text.contains("foreign code at rotter's path"), "{text}");
        assert_eq!(fs::read(&shim).unwrap(), b"\xff\xfe");
        fs::write(&shim, &rendered).unwrap();
        set_mode(&shim, 0o622);
        let (code, text) = integration(&root, &["install", host]);
        assert_eq!(
            (code, text.contains("unsafe permissions")),
            (2, true),
            "{text}"
        );
        assert_eq!(mode(&shim), 0o622);
        fs::remove_file(&shim).unwrap();
        let target = root.join("elsewhere.js");
        fs::write(&target, &rendered).unwrap();
        std::os::unix::fs::symlink(&target, &shim).unwrap();
        let (code, _) = integration(&root, &["install", host]);
        assert_eq!(code, 2);
        assert!(
            fs::symlink_metadata(&shim)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        fs::remove_file(&shim).unwrap();
        // No temporary is left where the host loads code.
        let (code, text) = integration(&root, &["install", host]);
        assert_eq!(code, 0, "{text}");
        let names: Vec<_> = fs::read_dir(shim.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
        let (code, text) = integration(&root, &["uninstall", host]);
        assert_eq!((code, result(&text).as_str()), (0, "removed"), "{text}");
        assert!(!shim.exists());
        let (code, text) = integration(&root, &["uninstall", host]);
        assert_eq!(
            (code, result(&text).as_str()),
            (0, "not_installed"),
            "{text}"
        );
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn pi_falls_back_to_home_when_its_variable_is_unset_or_relative() {
    for value in [None, Some("relative/pi")] {
        let root = temp("shim-fallback");
        let dir = root.join("home/.pi/agent");
        fs::create_dir_all(&dir).unwrap();
        let env = [("PI_CODING_AGENT_DIR", value.map(std::ffi::OsStr::new))];
        let output = rotter(&root, &["integration", "install", "pi"], &root, "", &env);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert!(dir.join("extensions/rotter-review.ts").is_file());
        assert!(!root.join("relative").exists());
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn opencode_falls_back_to_the_xdg_config_base() {
    let cases = [
        (None, Some("xdg"), "xdg/opencode"),
        (Some("relative/oc"), Some("xdg"), "xdg/opencode"),
        (None, None, "home/.config/opencode"),
        (None, Some("relative/xdg"), "home/.config/opencode"),
    ];
    for (dir, xdg, expected) in cases {
        let root = temp("shim-opencode-fallback");
        let expected = root.join(expected);
        fs::create_dir_all(&expected).unwrap();
        let absolute = |value: &str| {
            if value.starts_with("relative") {
                value.into()
            } else {
                root.join(value).into_os_string()
            }
        };
        let (dir, xdg) = (dir.map(absolute), xdg.map(absolute));
        let env = [
            ("OPENCODE_CONFIG_DIR", dir.as_deref()),
            ("XDG_CONFIG_HOME", xdg.as_deref()),
        ];
        let output = rotter(
            &root,
            &["integration", "install", "opencode"],
            &root,
            "",
            &env,
        );
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert!(
            expected.join("plugins/rotter-review.js").is_file(),
            "{expected:?}"
        );
        assert!(!root.join("relative").exists());
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn the_shim_hooks_ignore_a_config_named_by_the_environment() {
    let root = temp("shim-hook-sources");
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "c"]);
    // A NUL is a note in every language, so an override in the real config cannot hide it. The note
    // shows that the hook ran to its end, and there is no request.
    fs::write(repo.join("a.go"), "package p\n\0\n").unwrap();
    // In the index: an ignore rule in the real home cannot hide it either.
    git(&repo, &["add", "-f", "a.go"]);
    let config = root.join("xdg-config/rotter/config.toml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, "not toml [").unwrap();
    let session = format!("rotter-test-{}", std::process::id());
    let stop = |host: &str| {
        let output = rotter(
            &root,
            &["hook", host],
            &root,
            &claude_input(&session, &repo),
            &[],
        );
        assert_eq!(output.status.code(), Some(0), "{host}: {output:?}");
        let text = stdout(&output) + &String::from_utf8_lossy(&output.stderr);
        assert!(text.contains("could not be analysed"), "{host}: {text}");
        text.contains(config.to_str().unwrap())
    };
    assert!(stop("claude-stop"), "control: the config is really read");
    for (host, _) in HOSTS {
        assert!(!stop(host), "{host} read the config of the environment");
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn golden_renders_are_stable() {
    // A change to a shipped template breaks ownership of the files it wrote: add a new version
    // instead.
    let exe = "/opt/it's \"q\"\\ dir/ünï/rotter";
    for (host, file) in HOSTS {
        let version = if host == "opencode" { 4 } else { 2 };
        let golden = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/shim")
            .join(format!(
                "{host}-v{version}.golden{}",
                &file[file.rfind('.').unwrap()..]
            ));
        assert_eq!(
            render_shim(host, exe, 90).unwrap(),
            fs::read_to_string(&golden).unwrap(),
            "{host}"
        );
    }
}

/// A missing runtime fails the test: no shim ships without running under its engine.
fn runtime(tool: &str) -> (PathBuf, String) {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let toml = fs::read_to_string(manifest.join("mise.toml")).unwrap();
    let pin = format!("{tool} = \"");
    let version = toml
        .lines()
        .find_map(|line| line.strip_prefix(&pin)?.strip_suffix('"'))
        .unwrap_or_else(|| panic!("mise.toml pins {tool}"));
    let data = std::env::var_os("MISE_DATA_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").map(|dir| PathBuf::from(dir).join("mise")))
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share/mise"))
        })
        .expect("MISE_DATA_DIR, XDG_DATA_HOME or HOME");
    let binary = data
        .join("installs")
        .join(tool)
        .join(version)
        .join("bin")
        .join(tool);
    assert!(
        binary.is_file(),
        "{tool} {version} (pinned in mise.toml) is not installed at {}; run `mise install`",
        binary.display()
    );
    (binary, version.to_owned())
}

struct Run {
    engine: String,
    idles: u64,
    /// OpenCode: the `limit` of each message listing, or null.
    limits: Vec<Value>,
    answers: Vec<(Value, u64)>,
    /// How many signals the shim sent.
    kills: u64,
    calls: Vec<Value>,
    stub: PathBuf,
}

/// Under a 10 s shim timeout, so a stub that a loaded machine starts slowly still answers.
fn run(host: &str, file: &str, engine: &str, stub_mode: &str, scenario: &str) -> Run {
    run_with(host, file, engine, stub_mode, scenario, 10)
}

/// `timeout` is the shim's, in seconds.
fn run_with(
    host: &str,
    file: &str,
    engine: &str,
    stub_mode: &str,
    scenario: &str,
    timeout: u64,
) -> Run {
    run_lang(
        host,
        file,
        engine,
        stub_mode,
        scenario,
        timeout,
        Some("C.UTF-8"),
    )
}

/// `lang` is the `LANG` of the host process, if it has one.
fn run_lang(
    host: &str,
    file: &str,
    engine: &str,
    stub_mode: &str,
    scenario: &str,
    timeout: u64,
    lang: Option<&str>,
) -> Run {
    let (node, _) = runtime("node");
    let (binary, version) = runtime(engine);
    let root = temp("shim-run");
    let stub_dir = root.join("stub dir 'q' ü");
    fs::create_dir(&stub_dir).unwrap();
    let stub = stub_dir.join("rotter");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shim");
    let source = fs::read_to_string(fixtures.join("stub.cjs")).unwrap();
    fs::write(&stub, format!("#!{}\n{source}", node.display())).unwrap();
    set_mode(&stub, 0o755);
    fs::write(stub_dir.join("mode"), stub_mode).unwrap();
    let exe = if stub_mode == "missing" {
        stub_dir.join("absent")
    } else {
        stub.clone()
    };
    let shim = root.join(file);
    fs::write(
        &shim,
        render_shim(host, exe.to_str().unwrap(), timeout).unwrap(),
    )
    .unwrap();
    let cwd = root.join("work");
    fs::create_dir(&cwd).unwrap();
    let mut command = Command::new(&binary);
    command
        .arg(fixtures.join("harness.mjs"))
        .args([
            host,
            shim.to_str().unwrap(),
            scenario,
            cwd.to_str().unwrap(),
        ])
        .env_clear()
        .env("PATH", "/usr/bin:/bin");
    if let Some(lang) = lang {
        command.env("LANG", lang);
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{host} {engine} {scenario}: {output:?}"
    );
    let report: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("{host} {engine} {scenario}: {error}: {output:?}"));
    assert_eq!(
        report["fired"],
        serde_json::json!([]),
        "{host} {engine} {scenario}"
    );
    assert_eq!(report["engine"], format!("{engine} {version}"));
    let calls = fs::read_to_string(stub_dir.join("log"))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let answers = report["answers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|answer| (answer["answer"].clone(), answer["ms"].as_u64().unwrap()))
        .collect();
    Run {
        engine: report["engine"].as_str().unwrap().to_owned(),
        idles: report["idles"].as_u64().unwrap(),
        limits: report["limits"].as_array().unwrap().clone(),
        answers,
        kills: report["kills"].as_u64().unwrap(),
        calls,
        stub: stub_dir,
    }
}

const REQUEST: &str = "review the comments";

fn cells() -> Vec<(&'static str, &'static str, &'static str)> {
    HOSTS
        .into_iter()
        .flat_map(|(host, file)| {
            engines(host)
                .iter()
                .map(move |engine| (host, file, *engine))
        })
        .collect()
}

fn alive(pid: &str) -> bool {
    Command::new("/bin/kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success()
}

#[test]
fn shims_run_rotter_without_a_shell_with_only_path_and_lang() {
    for (host, file, engine) in cells() {
        let run = run(host, file, engine, "reply", "once");
        eprintln!("{host}: shim harness under {}", run.engine);
        assert_eq!(run.answers.len(), 1);
        assert_eq!(run.answers[0].0, REQUEST, "{host} {engine}");
        // rotter exited and closed stdout: nothing to signal.
        assert_eq!(run.kills, 0, "{host} {engine}");
        let [call] = run.calls.as_slice() else {
            panic!("{host} {engine}: {:?}", run.calls);
        };
        // Spawned directly: the exe path with a space and a quote arrived as one argv[0].
        assert_eq!(
            call["argv"],
            serde_json::json!(["hook", host, "--timeout", "10"])
        );
        // macOS CoreFoundation adds its text encoding to the stub's own environment at start.
        let mut env = call["env"].clone();
        env.as_object_mut()
            .unwrap()
            .remove("__CF_USER_TEXT_ENCODING");
        assert_eq!(
            env,
            serde_json::json!({ "PATH": "/usr/bin:/bin", "LANG": "C.UTF-8" }),
            "{host} {engine}: LD_PRELOAD, DYLD_INSERT_LIBRARIES, DEVELOPER_DIR, HOME must not arrive"
        );
        let stdin: Value = serde_json::from_str(call["stdin"].as_str().unwrap()).unwrap();
        let cwd = stdin["cwd"].as_str().unwrap();
        assert_eq!(stdin, serde_json::json!({ "session_id": "s", "cwd": cwd }));
        assert!(cwd.ends_with("/work"), "{cwd}");
        let _ = fs::remove_dir_all(run.stub.parent().unwrap());
    }
}

#[test]
fn a_shim_passes_lang_only_if_the_host_process_has_it() {
    for (host, file, engine) in cells() {
        let run = run_lang(host, file, engine, "reply", "once", 10, None);
        let [call] = run.calls.as_slice() else {
            panic!("{host} {engine}: {:?}", run.calls);
        };
        let mut env = call["env"].clone();
        env.as_object_mut()
            .unwrap()
            .remove("__CF_USER_TEXT_ENCODING");
        assert_eq!(
            env,
            serde_json::json!({ "PATH": "/usr/bin:/bin" }),
            "{host} {engine}"
        );
        let _ = fs::remove_dir_all(run.stub.parent().unwrap());
    }
}

#[test]
fn shims_leave_the_cap_to_rotter_and_run_one_at_a_time() {
    for (host, file, engine) in cells() {
        // The stub answers like rotter's own cap: two requests, then one quiet stop.
        let run = run(host, file, engine, "capped", "loop");
        let answers: Vec<&Value> = run.answers.iter().map(|(answer, _)| answer).collect();
        let request = Value::from(REQUEST);
        assert_eq!(
            answers,
            [
                &request,
                &request,
                &Value::Null,
                &request,
                &request,
                &Value::Null
            ],
            "{host} {engine}"
        );
        // Every stop reached rotter, so its cap alone decided the silent one (the shim keeps no
        // second count that would silence one more); only the concurrent stop did not.
        assert_eq!(run.calls.len(), 5, "{host} {engine}");
        assert_eq!(run.kills, 0, "{host} {engine}");
        let _ = fs::remove_dir_all(run.stub.parent().unwrap());
    }
}

#[test]
fn shims_run_one_stop_at_a_time_per_session_only() {
    for (host, file, engine) in cells() {
        let run = run(host, file, engine, "reply", "twosessions");
        let answers: Vec<&Value> = run.answers.iter().map(|(answer, _)| answer).collect();
        assert_eq!(answers, [REQUEST, REQUEST], "{host} {engine}");
        let mut sessions: Vec<String> = run
            .calls
            .iter()
            .map(|call| {
                let stdin: Value = serde_json::from_str(call["stdin"].as_str().unwrap()).unwrap();
                stdin["session_id"].as_str().unwrap().to_owned()
            })
            .collect();
        sessions.sort();
        assert_eq!(sessions, ["a", "b"], "{host} {engine}");
        assert_eq!(run.kills, 0, "{host} {engine}");
        let _ = fs::remove_dir_all(run.stub.parent().unwrap());
    }
}

#[test]
fn shims_answer_although_something_rotter_left_holds_stdout() {
    // The stub answers and exits, but its grandchild keeps stdout open: unless the shim stops
    // waiting for it after rotter's exit, the answer would wait for the 10 s timeout and be lost. A
    // grandchild in the process group is killed; one in a session of its own is out of reach and
    // survives.
    for (stub_mode, killed) in [("linger", true), ("escape", false)] {
        for (host, file, engine) in cells() {
            let run = run(host, file, engine, stub_mode, "once");
            let pid = fs::read_to_string(run.stub.join("grandchild")).unwrap();
            let survived = alive(pid.trim());
            if survived {
                let _ = Command::new("/bin/kill").args(["-9", pid.trim()]).status();
            }
            let [(answer, ms)] = run.answers.as_slice() else {
                panic!("{host} {engine} {stub_mode}: {:?}", run.answers);
            };
            assert_eq!(answer, REQUEST, "{host} {engine} {stub_mode}");
            assert!(*ms < 9000, "{host} {engine} {stub_mode}: {ms} ms");
            assert_eq!(
                !survived, killed,
                "{host} {engine} {stub_mode}: grandchild {pid}"
            );
            // One signal, sent only once stdout outlived rotter's exit.
            assert_eq!(run.kills, 1, "{host} {engine} {stub_mode}");
            let _ = fs::remove_dir_all(run.stub.parent().unwrap());
        }
    }
}

#[test]
fn opencode_reads_only_the_newest_messages() {
    for engine in engines("opencode") {
        // (scenario, limits): the newest 50 hold the turn, then one to check the last message.
        // A 60-step turn's user message is older than the newest 50, so the whole history is read.
        for (scenario, limits) in [
            ("once", serde_json::json!([50, 1])),
            ("long", serde_json::json!([50, null, 1])),
        ] {
            let run = run("opencode", "rotter-review.js", engine, "reply", scenario);
            assert_eq!(run.answers.len(), 1, "{engine} {scenario}");
            assert_eq!(run.answers[0].0, REQUEST, "{engine} {scenario}");
            assert_eq!(
                Value::from(run.limits.clone()),
                limits,
                "{engine} {scenario}"
            );
            let _ = fs::remove_dir_all(run.stub.parent().unwrap());
        }
    }
}

/// OpenCode's re-prompt starts a turn whose idle comes back to the plugin: the stub
/// `promptAsync` emits the new user message and that idle before it returns. The session's
/// in-flight mark is not held for the injected turn (the second idle asks again), every idle
/// reaches rotter, and rotter's cap (emulated by the stub) ends the chain at the third one.
#[test]
fn opencode_re_prompts_are_capped_across_the_turns_they_start() {
    for engine in engines("opencode") {
        let chain = run("opencode", "rotter-review.js", engine, "capped", "chain");
        let answers: Vec<&Value> = chain.answers.iter().map(|(answer, _)| answer).collect();
        assert_eq!(answers, [REQUEST, REQUEST], "{engine}");
        assert_eq!((chain.idles, chain.calls.len()), (3, 3), "{engine}");
        for call in &chain.calls {
            let stdin = call["stdin"].as_str().unwrap();
            assert!(!stdin.contains("undelivered"), "{engine}: {stdin}");
        }
        let _ = fs::remove_dir_all(chain.stub.parent().unwrap());
        // A rejected re-prompt is swallowed.
        let rejected = run("opencode", "rotter-review.js", engine, "reply", "rejecting");
        assert_eq!(rejected.answers.len(), 1, "{engine}");
        assert_eq!(rejected.answers[0].0, REQUEST, "{engine}");
        let _ = fs::remove_dir_all(rejected.stub.parent().unwrap());
    }
}

/// rotter records a request when it answers, so the next stop says when that request did not reach
/// the session: the second read failed, or `promptAsync` threw or returned an error.
#[test]
fn opencode_tells_rotter_about_a_request_that_was_not_delivered() {
    for engine in engines("opencode") {
        for scenario in ["undelivered-read", "undelivered-throw", "undelivered-error"] {
            let run = run("opencode", "rotter-review.js", engine, "reply", scenario);
            let told: Vec<Value> = run
                .calls
                .iter()
                .map(|call| {
                    let stdin: Value =
                        serde_json::from_str(call["stdin"].as_str().unwrap()).unwrap();
                    stdin["undelivered"].clone()
                })
                .collect();
            assert_eq!(
                told,
                [Value::Null, true.into(), Value::Null],
                "{engine} {scenario}"
            );
            let _ = fs::remove_dir_all(run.stub.parent().unwrap());
        }
    }
}

/// The first stop still reads the messages when the request of the second stop fails: the first one
/// sends no prompt and does not hide that failure from the next stop.
#[test]
fn opencode_keeps_a_failure_that_an_older_stop_overlaps() {
    for engine in engines("opencode") {
        let run = run("opencode", "rotter-review.js", engine, "reply", "overlap");
        let told: Vec<bool> = run
            .calls
            .iter()
            .map(|call| call["stdin"].as_str().unwrap().contains("undelivered"))
            .collect();
        assert_eq!(told, [false, false, true], "{engine}");
        let answers: Vec<&Value> = run.answers.iter().map(|(answer, _)| answer).collect();
        assert_eq!(
            answers,
            [&Value::Null, &Value::Null, &REQUEST.into()],
            "{engine}"
        );
        let _ = fs::remove_dir_all(run.stub.parent().unwrap());
    }
}

/// The first request fails only after the second one went out and arrived: that says nothing about
/// the second one, so no stop reports a request that did not arrive.
#[test]
fn opencode_ignores_the_late_failure_of_an_older_request() {
    for engine in engines("opencode") {
        let run = run(
            "opencode",
            "rotter-review.js",
            engine,
            "reply",
            "latefailure",
        );
        assert!(run.calls.len() > 2, "{engine}: {:?}", run.calls);
        for call in &run.calls {
            let stdin = call["stdin"].as_str().unwrap();
            assert!(!stdin.contains("undelivered"), "{engine}: {stdin}");
        }
        let _ = fs::remove_dir_all(run.stub.parent().unwrap());
    }
}

/// The stops of one session overlap, and each read and each prompt can fail. For each order of the
/// events of three stops, `orders.mjs` checks that rotter runs once at a time, that no older request
/// goes out after a newer one, and that the next stop tells rotter the truth about the last request.
#[test]
fn opencode_keeps_its_rules_in_each_order_of_events() {
    for engine in engines("opencode") {
        let (binary, version) = runtime(engine);
        let root = temp("shim-orders");
        let shim = root.join("rotter-review.js");
        fs::write(&shim, render_shim("opencode", "/absent", 10).unwrap()).unwrap();
        let output = Command::new(&binary)
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shim/orders.mjs"))
            .args([shim.to_str().unwrap(), "3"])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .output()
            .unwrap();
        assert!(output.status.success(), "{engine}: {output:?}");
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["engine"], format!("{engine} {version}"));
        assert_eq!(report["failure"], Value::Null, "{engine}");
        assert_eq!(report["rejections"], serde_json::json!([]), "{engine}");
        // The number changes when the waits of the shim change: look at the walk again then.
        assert_eq!(report["orders"], 1_040_601, "{engine}");
        fs::remove_dir_all(root).unwrap();
    }
}

/// OpenCode sends `session.idle` also after a cancelled or failed turn, and a cancelled subtask or
/// step leaves no error: the shim asks rotter only when the last message is an assistant message
/// that ended the turn (completed, no error, and OpenCode's loop-exit conditions: a final finish
/// reason, no pending tool call of its own, a parent that is the last user message).
#[test]
fn opencode_asks_only_after_a_turn_that_completed() {
    for engine in engines("opencode") {
        for scenario in [
            "cancelled",
            "errored",
            "running",
            "usertail",
            "nomessages",
            "messagesthrowing",
            "subtask",
            "unknownfinish",
            "nofinish",
            "toolcall",
            "otherparent",
            "noid",
            "noagent",
            "nomodel",
            "nomodelid",
            "badvariant",
        ] {
            let run = run("opencode", "rotter-review.js", engine, "reply", scenario);
            let [(answer, _)] = run.answers.as_slice() else {
                panic!("{engine} {scenario}: {:?}", run.answers);
            };
            assert_eq!(answer, &Value::Null, "{engine} {scenario}");
            assert!(run.calls.is_empty(), "{engine} {scenario}");
            let _ = fs::remove_dir_all(run.stub.parent().unwrap());
        }
        for scenario in ["once", "providertool", "orphantool", "novariant"] {
            let completed = run("opencode", "rotter-review.js", engine, "reply", scenario);
            assert_eq!(completed.answers[0].0, REQUEST, "{engine} {scenario}");
            let _ = fs::remove_dir_all(completed.stub.parent().unwrap());
        }
        // While rotter ran, the user started and cancelled another turn (or the second read
        // failed): rotter was asked, but its request does not restart the session.
        for scenario in ["laterturn", "laterthrowing"] {
            let run = run("opencode", "rotter-review.js", engine, "reply", scenario);
            let [(answer, _)] = run.answers.as_slice() else {
                panic!("{engine} {scenario}: {:?}", run.answers);
            };
            assert_eq!(answer, &Value::Null, "{engine} {scenario}");
            assert_eq!(run.calls.len(), 1, "{engine} {scenario}");
            let _ = fs::remove_dir_all(run.stub.parent().unwrap());
        }
    }
}

#[test]
fn shims_resolve_quietly_whatever_rotter_does() {
    // (stub mode, scenario, shim timeout in seconds, fastest and slowest answer in ms, signals
    // sent: at least, at most). Under a 10 s timeout, an answer before 9000 ms came without
    // waiting for it, however slowly a loaded machine (CI, coverage, mutants) starts the stub's
    // Node. One signal ends a stub that hangs or overflows (bigexit may exit first). An overflow
    // after rotter's exit (lateoverflow) settles at once, and the one signal comes when stdout is
    // still open 500 ms after the exit. No signal follows a settled answer whose close came.
    let cases = [
        ("quiet", "once", 10, 0, 9000, 0, 0),
        ("nonstring", "once", 10, 0, 9000, 0, 0),
        ("garbage", "once", 10, 0, 9000, 0, 0),
        ("epipe", "once", 10, 0, 9000, 0, 0),
        ("missing", "once", 10, 0, 9000, 0, 0),
        ("big", "once", 10, 0, 9000, 1, 1),
        ("bigexit", "once", 10, 0, 9000, 0, 1),
        ("lateoverflow", "once", 10, 0, 9000, 1, 1),
        // 5 s gives a slowly started stub time to spawn its grandchild before the timeout. The
        // clock starts before the shim's timer, and Node may fire a timer up to a millisecond early;
        // under 9000 ms, the shim waited for its own timer and nothing more.
        ("hang", "once", 5, 4990, 9000, 1, 1),
        ("reply", "skipped", 10, 0, 9000, 0, 0),
        ("reply", "throwing", 10, 0, 9000, 0, 0),
    ];
    for (host, file, engine) in cells() {
        for (stub_mode, scenario, timeout, fastest, slowest, least, most) in cases {
            let run = run_with(host, file, engine, stub_mode, scenario, timeout);
            let [(answer, ms)] = run.answers.as_slice() else {
                panic!("{host} {engine} {stub_mode}: {:?}", run.answers);
            };
            assert_eq!(
                answer,
                &Value::Null,
                "{host} {engine} {stub_mode} {scenario}"
            );
            assert!(
                (fastest..=slowest).contains(ms),
                "{host} {engine} {stub_mode} {scenario}: {ms} ms"
            );
            assert!(
                (least..=most).contains(&run.kills),
                "{host} {engine} {stub_mode} {scenario}: {} signals",
                run.kills
            );
            if scenario != "once" || stub_mode == "missing" {
                assert!(
                    run.calls.is_empty(),
                    "{host} {engine} {stub_mode} {scenario}"
                );
            }
            if matches!(stub_mode, "hang" | "lateoverflow") {
                // The shim killed rotter's whole process group: the grandchild would sleep well
                // past the harness, which exits without waiting for it.
                let pid = fs::read_to_string(run.stub.join("grandchild")).unwrap();
                let survived = alive(pid.trim());
                if survived {
                    let _ = Command::new("/bin/kill").args(["-9", pid.trim()]).status();
                }
                assert!(!survived, "{host} {engine}: the grandchild {pid} survived");
            }
            let _ = fs::remove_dir_all(run.stub.parent().unwrap());
        }
        // Answering exactly as the timeout fires settles once, either way.
        let run = run_with(host, file, engine, "attimeout", "once", 2);
        assert_eq!(run.answers.len(), 1, "{host} {engine}");
        assert!(run.kills <= 1, "{host} {engine}: {} signals", run.kills);
        let _ = fs::remove_dir_all(run.stub.parent().unwrap());
    }
}
