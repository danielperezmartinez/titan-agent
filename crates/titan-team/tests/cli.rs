//! Own end-to-end tests of titan-team (the acceptance tests are in
//! `phase3_acceptance.rs`): what must not run, the task lock, a turn that is
//! recorded even when its commit fails, a thread open elsewhere, the
//! director's session, `init`/`doc`, the gate inside the turn, the
//! team's shared build folder and how `bin/team` picks a bare
//! `TITAN_TEAM_BIN` and checks `team.toml` with the tool it pins. Fake
//! Codex, temporary repo.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};

mod support;
use support::{FakeCodex, requests};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Repo(PathBuf);

const TEAM: &str = r#"
version = 1
name = "kite"
[project]
test_cmd = "touch ran-tests"
autocommit = true
[flow]
review_role = "checker"
max_review_rounds = 0
[roles.lead]
cli = "claude"
model = "lead-model"
launch = false
[roles.checker]
cli = "codex"
model = "check-model"
prompt_file = "prompt.md"
[roles.writer]
cli = "codex"
model = "write-model"
sandbox = "workspace-write"
prompt_file = "prompt.md"
"#;

impl Repo {
    fn new() -> Repo {
        let root = std::env::temp_dir().join(format!(
            "titan-team-cli-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(".agents")).unwrap();
        let repo = Repo(root);
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "start",
        ]);
        fs::write(repo.0.join(".agents/team.toml"), TEAM).unwrap();
        fs::write(repo.0.join("prompt.md"), "Check the kite.").unwrap();
        fs::write(repo.0.join("brief.md"), "Fly a kite.").unwrap();
        FakeCodex {
            thread_id: "t-1".into(),
            answer: "done".into(),
            body: "echo made > made.txt".into(),
            ..FakeCodex::default()
        }
        .install(&repo.0);
        assert_eq!(
            repo.run(&["new", "kite", "--brief", "brief.md"])
                .status
                .code(),
            Some(0)
        );
        repo
    }

    fn git(&self, args: &[&str]) {
        assert!(
            Command::new("git")
                .current_dir(&self.0)
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_as(None, args)
    }

    /// Runs titan-team as the Claude Code session `session` (or outside one).
    fn run_as(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_titan-team"));
        command
            .current_dir(&self.0)
            .env("TITAN_TEAM_CODEX", self.0.join("codex"))
            .env_remove("CLAUDE_CODE_SESSION_ID")
            // The build folder the tests run with is not the fixture's.
            .env_remove("CARGO_TARGET_DIR")
            .args(args);
        if let Some(session) = session {
            command.env("CLAUDE_CODE_SESSION_ID", session);
        }
        command.output().unwrap()
    }

    fn state(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(self.0.join(".agents/state/kite.json")).unwrap())
            .unwrap()
    }

    fn worktree(&self) -> PathBuf {
        self.0.join(".agents/worktrees/kite")
    }

    fn events(&self) -> Vec<Value> {
        fs::read_to_string(self.0.join(".agents/state/kite/events.jsonl"))
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn dry_runs_and_refused_reviews_run_nothing() {
    let repo = Repo::new();
    let dry = repo.run(&["ask", "writer", "kite", "--test", "--dry-run"]);
    assert_eq!(dry.status.code(), Some(0), "{dry:?}");
    assert!(String::from_utf8_lossy(&dry.stdout).contains("no se ejecutan en --dry-run"));
    let refused = repo.run(&["ask", "checker", "kite", "--test"]);
    assert_eq!(refused.status.code(), Some(3));
    assert!(!repo.worktree().join("ran-tests").exists());
    assert!(!repo.worktree().join("made.txt").exists());
    let ignored = repo.run(&["close", "kite", "--dry-run"]);
    assert_eq!(ignored.status.code(), Some(2));
    assert!(
        repo.worktree().is_dir(),
        "an option close does not take must stop it"
    );
    assert_eq!(repo.events().len(), 1);
}

#[test]
fn a_busy_task_is_refused_at_once() {
    let repo = Repo::new();
    let lock = fs::OpenOptions::new()
        .write(true)
        .open(repo.0.join(".agents/state/kite.lock"))
        .unwrap();
    lock.try_lock().unwrap();
    let busy = repo.run(&["ask", "writer", "kite"]);
    assert_eq!(busy.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&busy.stderr).contains("ocupado"));
    drop(lock);
    assert_eq!(repo.run(&["ask", "writer", "kite"]).status.code(), Some(0));
}

#[test]
fn a_turn_whose_commit_fails_is_still_recorded() {
    let repo = Repo::new();
    let hooks = repo.0.join("hooks");
    fs::create_dir_all(&hooks).unwrap();
    fs::write(hooks.join("pre-commit"), "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(hooks.join("pre-commit"), fs::Permissions::from_mode(0o755)).unwrap();
    repo.git(&["config", "core.hooksPath", hooks.to_str().unwrap()]);
    let out = repo.run(&["ask", "writer", "kite"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let events = repo.events();
    let finished = events
        .iter()
        .find(|e| e["type"] == "turn_finished")
        .unwrap();
    assert_eq!(finished["thread_id"], "t-1");
    assert!(finished["warnings"][0].as_str().unwrap().contains("commit"));
    let state: Value =
        serde_json::from_str(&fs::read_to_string(repo.0.join(".agents/state/kite.json")).unwrap())
            .unwrap();
    assert_eq!(state["roles"]["writer"]["thread_id"], "t-1");
    assert_eq!(state["history"].as_array().unwrap().len(), 1);
}

#[test]
fn a_thread_open_elsewhere_is_kept_and_exits_4() {
    let repo = Repo::new();
    let first = repo.run_as(Some("s-director"), &["ask", "writer", "kite"]);
    assert_eq!(first.status.code(), Some(0), "{first:?}");
    FakeCodex {
        thread_id: "t-1".into(),
        resume_error: Some("thread t-1 already has an active writer".into()),
        ..FakeCodex::default()
    }
    .install(&repo.0);
    let busy = repo.run(&["ask", "writer", "kite", "-m", "otra vuelta"]);
    assert_eq!(busy.status.code(), Some(4), "{busy:?}");
    let stderr = String::from_utf8_lossy(&busy.stderr);
    assert!(
        stderr.contains("El hilo de writer está ocupado"),
        "{stderr}"
    );
    let state = repo.state();
    assert_eq!(state["roles"]["writer"]["thread_id"], "t-1");
    assert_eq!(state["roles"]["writer"]["turns"], 1);
    let events = repo.events();
    let last = events.last().unwrap();
    assert_eq!(
        (&last["type"], &last["status"], &last["thread_id"]),
        (&"turn_finished".into(), &"busy".into(), &"t-1".into())
    );
    assert_eq!(last["text"], "hilo de writer ocupado");
    // The director's session is on the events it ran, and only on those.
    let brief = events.iter().find(|e| e["type"] == "brief_sent").unwrap();
    assert_eq!(brief["director_session"], "s-director");
    assert!(last.get("director_session").is_none());
    // A busy reviewer does not spend its only round.
    fs::write(
        repo.0.join(".agents/team.toml"),
        TEAM.replace("max_review_rounds = 0", "max_review_rounds = 1"),
    )
    .unwrap();
    let mut state = repo.state();
    state["roles"]["checker"] =
        serde_json::json!({"cli":"codex","model":"check-model","thread_id":"t-1","turns":1});
    fs::write(repo.0.join(".agents/state/kite.json"), state.to_string()).unwrap();
    let review = repo.run(&["ask", "checker", "kite", "-m", "revisa"]);
    assert_eq!(review.status.code(), Some(4), "{review:?}");
    let printed = String::from_utf8_lossy(&review.stdout);
    assert!(!printed.contains("ronda de revisión"), "{printed}");
    assert_eq!(repo.state()["review_rounds"], 0);
}

#[test]
fn init_gives_a_valid_team_and_doc_needs_none() {
    let root = std::env::temp_dir().join(format!(
        "titan-team-init-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let repo = Repo(root);
    let doc = repo.run(&["doc"]);
    assert_eq!(doc.status.code(), Some(0));
    let doc = String::from_utf8_lossy(&doc.stdout);
    assert!(doc.contains("busy") && doc.contains("director_session") && doc.contains("| 4 |"));
    assert_eq!(repo.run(&["init"]).status.code(), Some(0));
    let check = repo.run(&["check"]);
    assert_eq!(check.status.code(), Some(0), "{check:?}");
    fs::write(repo.0.join(".agents/prompts/tests.md"), "mine").unwrap();
    assert_eq!(
        repo.run(&["init"]).status.code(),
        Some(2),
        "team.toml exists"
    );
    assert_eq!(repo.run(&["init", "--force"]).status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(repo.0.join(".agents/prompts/tests.md")).unwrap(),
        "mine",
        "init never overwrites a prompt"
    );
}

#[test]
fn the_gate_runs_inside_the_turn_so_the_monitor_shows_it() {
    let repo = Repo::new();
    let team = TEAM.replace(
        "autocommit = true",
        "autocommit = true\ngate_cmd = \"echo gate-ran\"",
    );
    fs::write(repo.0.join(".agents/team.toml"), team).unwrap();
    let out = repo.run(&["ask", "writer", "kite", "--gate"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let kinds: Vec<(String, String)> = repo
        .events()
        .iter()
        .map(|e| {
            let text = e["text"].as_str().unwrap_or_default().to_string();
            (e["type"].as_str().unwrap().to_string(), text)
        })
        .collect();
    let at = |kind: &str, text: &str| {
        kinds
            .iter()
            .position(|(k, t)| k == kind && (text.is_empty() || t == text))
            .unwrap_or_else(|| panic!("{kind} {text} in {kinds:?}"))
    };
    let started = at("turn_started", "");
    let gate = at("activity", "$ echo gate-ran");
    let finished = at("turn_finished", "");
    assert!(started < gate && gate < finished, "{kinds:?}");
    let saved = fs::read_to_string(repo.0.join(".agents/state/kite/01-writer.gate.txt")).unwrap();
    assert_eq!(saved, "# Compuerta (exit 0)\n\ngate-ran");
}

#[test]
fn the_team_shares_one_build_folder_in_its_commands_and_writing_roles() {
    let repo = Repo::new();
    let record = |name: &str| {
        format!("'printf %s \"$CARGO_TARGET_DIR\" > \"$(dirname \"$TITAN_TEAM_CODEX\")/{name}\"'")
    };
    let team = TEAM
        .replace(
            "test_cmd = \"touch ran-tests\"",
            &format!(
                "test_cmd = {}\ngate_cmd = {}\ntarget_dir = \".agents/target\"",
                record("test-target"),
                record("gate-target")
            ),
        )
        .replace(
            "sandbox = \"workspace-write\"",
            "sandbox = \"workspace-write\"\nchecks = [\"test\"]",
        );
    fs::write(repo.0.join(".agents/team.toml"), team).unwrap();
    FakeCodex::default().install(&repo.0);
    let shared = repo.0.join(".agents/target");
    let shared_text = shared.to_string_lossy().into_owned();
    let read = |name: &str| fs::read_to_string(repo.0.join(name)).unwrap();

    let out = repo.run(&["ask", "writer", "kite", "--gate"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(read("gate-target"), shared_text, "the gate");
    assert_eq!(
        read("test-target"),
        shared_text,
        "the checks after the turn"
    );
    assert_eq!(read("codex-target"), shared_text, "a writing role");
    assert!(shared.is_dir(), "created before the writing role runs");
    let start = requests(&repo.0)
        .into_iter()
        .rfind(|r| r["method"] == "thread/start")
        .unwrap();
    assert_eq!(
        start["params"]["config"]["sandbox_workspace_write.writable_roots"],
        json!([shared_text])
    );

    // A read-only role could not write there: it gets neither.
    let out = repo.run(&["ask", "checker", "kite", "--force"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(read("codex-target"), "unset");
    let start = requests(&repo.0)
        .into_iter()
        .rfind(|r| r["method"] == "thread/start")
        .unwrap();
    assert!(
        start["params"]["config"]
            .get("sandbox_workspace_write.writable_roots")
            .is_none()
    );

    // An empty folder is an error of the file.
    let team =
        read(".agents/team.toml").replace("target_dir = \".agents/target\"", "target_dir = \" \"");
    fs::write(repo.0.join(".agents/team.toml"), team).unwrap();
    let check = repo.run(&["check", "--json"]);
    assert_ne!(check.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&check.stdout).contains("project.target_dir"));
}

#[test]
fn bin_team_runs_a_bare_titan_team_bin_from_here_not_from_path() {
    let dir = std::env::temp_dir().join(format!(
        "titan-team-bare-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let here = dir.join("here");
    let path = dir.join("path");
    fs::create_dir_all(&here).unwrap();
    fs::create_dir_all(&path).unwrap();
    for (folder, word) in [(&here, "here"), (&path, "path")] {
        let fake = folder.join("kite-team");
        fs::write(&fake, format!("#!/bin/sh\necho {word} \"$@\"\n")).unwrap();
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../bin/team");
    let out = Command::new("sh")
        .arg(&script)
        .args(["roles", "--json"])
        .current_dir(&here)
        .env("TITAN_TEAM_BIN", "kite-team")
        .env("PATH", format!("{}:/usr/bin:/bin", path.display()))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "here roles --json\n");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn bin_team_pin_checks_team_toml_with_the_pinned_tool() {
    let dir = std::env::temp_dir().join(format!(
        "titan-team-pin-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let root = dir.join("repo");
    let tools = dir.join("tools");
    let elsewhere = dir.join("elsewhere");
    for folder in [&root, &tools, &elsewhere] {
        fs::create_dir_all(folder.join("bin")).unwrap();
    }
    let script = root.join("bin/team");
    fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../bin/team"),
        &script,
    )
    .unwrap();
    fs::create_dir_all(root.join(".agents")).unwrap();
    fs::write(root.join(".agents/team.toml"), TEAM).unwrap();
    let git = |args: &[&str]| {
        let ok = Command::new("git")
            .current_dir(&root)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "start"]);
    // The fake build leaves a titan-team that logs where and how it runs.
    let tool = tools.join("fake-titan-team");
    let executable = |path: &PathBuf, body: &str| {
        fs::write(path, body).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    };
    executable(
        &tool,
        "#!/bin/sh\ncase \"$1\" in --version) echo titan-team 0.0.1; exit 0;; esac\n\
         echo \"$PWD|$*\" >> \"$TOOL_LOG\"\nexit \"$CHECK_EXIT\"\n",
    );
    executable(
        &tools.join("bin/cargo"),
        "#!/bin/sh\nmkdir -p \"$CARGO_TARGET_DIR/release\"\n\
         cp \"$FAKE_TOOL\" \"$CARGO_TARGET_DIR/release/titan-team\"\n",
    );
    let log = dir.join("tool.log");
    let pin = |check_exit: &str| {
        let _ = fs::remove_file(&log);
        Command::new("sh")
            .arg(&script)
            .arg("pin")
            .current_dir(&elsewhere)
            .env_remove("TITAN_TEAM_BIN")
            .env("FAKE_TOOL", &tool)
            .env("TOOL_LOG", &log)
            .env("CHECK_EXIT", check_exit)
            .env("TMPDIR", &dir)
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    tools.join("bin").display(),
                    std::env::var("PATH").unwrap()
                ),
            )
            .output()
            .unwrap()
    };
    let checked_in_root = |log: &PathBuf| {
        let text = fs::read_to_string(log).unwrap();
        let (cwd, args) = text.trim_end().split_once('|').unwrap();
        assert_eq!(args, "check");
        assert_eq!(
            fs::canonicalize(cwd).unwrap(),
            fs::canonicalize(&root).unwrap()
        );
    };

    let out = pin("0");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("titan-team fijado en main"));
    checked_in_root(&log);

    // A pinned tool that refuses team.toml says so and exits 1; the pin stays.
    let out = pin("2");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("no acepta .agents/team.toml"),
        "{out:?}"
    );
    checked_in_root(&log);
    assert!(root.join(".agents/team-bin/titan-team").is_file());
    fs::remove_dir_all(&dir).unwrap();
}
