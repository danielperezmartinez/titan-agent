//! Claude Code sessions, from `claude agents --json` and, for the model shown
//! in the agent pill and the facts of the detail panel, the tail of each
//! session's local transcript. Who launched each one comes from the roster
//! of Claude Code's daemon, of which only that is read (ADR-0024). Nothing
//! else under `~/.claude` is read (no credentials, ADR-0001).

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use titan_agent_core::discovery::{
    claude_parents, claude_project_dir, last_model_in_transcript, parse_claude_agents,
};
use titan_agent_core::facts::{TranscriptFacts, transcript_facts};
use titan_agent_core::session::Session;

/// Bytes read from the end of a transcript to find the last model.
const TRANSCRIPT_TAIL: u64 = 256 * 1024;

pub struct ClaudeSource {
    command: String,
    projects_dir: Option<PathBuf>,
    roster: Option<PathBuf>,
    /// Session id → the one that launched it. Kept once seen: the roster
    /// lists only the sessions that run.
    parents: HashMap<String, String>,
    /// Facts per transcript, refreshed when the file changes.
    facts: HashMap<PathBuf, (SystemTime, TranscriptFacts)>,
}

impl ClaudeSource {
    pub fn new(command: String, home: Option<PathBuf>) -> ClaudeSource {
        ClaudeSource {
            command,
            projects_dir: home
                .as_ref()
                .map(|home| home.join(".claude").join("projects")),
            roster: home.map(|home| home.join(".claude").join("daemon").join("roster.json")),
            parents: HashMap::new(),
            facts: HashMap::new(),
        }
    }

    pub fn sessions(&mut self) -> Result<Vec<Session>, String> {
        let output = run_with_timeout(
            Command::new(&self.command).args(["agents", "--json"]),
            Duration::from_secs(15),
        )?;
        let mut sessions = parse_claude_agents(&output)?;
        if let Some(text) = self
            .roster
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
        {
            self.parents.extend(claude_parents(&text));
        }
        for session in &mut sessions {
            let Some(full_id) = session.key.strip_prefix("cl:") else {
                continue;
            };
            if let Some(parent) = self.parents.get(full_id) {
                session.parent = Some(format!("cl:{parent}"));
            }
            if let Some(dir) = &self.projects_dir {
                let path = transcript(dir, &session.cwd, full_id);
                let facts = self.facts(&path);
                session.model = facts.model;
                session.effort = facts.effort;
                session.facts.permission = facts.permission;
                session.facts.context = facts.context;
            }
        }
        Ok(sessions)
    }

    fn facts(&mut self, path: &Path) -> TranscriptFacts {
        let Ok(modified) = std::fs::metadata(path).and_then(|m| m.modified()) else {
            return TranscriptFacts::default();
        };
        if let Some((seen, facts)) = self.facts.get(path)
            && *seen == modified
        {
            return facts.clone();
        }
        let mut facts = TranscriptFacts::default();
        if let Ok(tail) = read_tail(path, TRANSCRIPT_TAIL) {
            facts = transcript_facts(&tail);
            if facts.model.is_none() {
                facts.model = last_model_in_transcript(&tail);
            }
        }
        // One huge line can fill the tail: what was known still holds.
        if let Some((_, before)) = self.facts.remove(path) {
            facts.model = facts.model.or(before.model);
            facts.effort = facts.effort.or(before.effort);
            facts.permission = facts.permission.or(before.permission);
            facts.context = facts.context.or(before.context);
        }
        self.facts
            .insert(path.to_path_buf(), (modified, facts.clone()));
        facts
    }
}

/// The transcript of a session: in the folder of its project or, when the
/// session moved (its worktree is gone), in the one that has it.
pub fn transcript(projects: &Path, cwd: &str, id: &str) -> PathBuf {
    let name = format!("{id}.jsonl");
    let expected = projects.join(claude_project_dir(cwd)).join(&name);
    if expected.exists() {
        return expected;
    }
    std::fs::read_dir(projects)
        .into_iter()
        .flatten()
        .flatten()
        .map(|dir| dir.path().join(&name))
        .find(|path| path.exists())
        .unwrap_or(expected)
}

fn read_tail(path: &Path, bytes: u64) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(bytes)))?;
    let mut buffer = Vec::new();
    file.read_to_end(&mut buffer)?;
    Ok(String::from_utf8_lossy(&buffer).into_owned())
}

/// Runs a command and returns its standard output, killing it after
/// `timeout`.
pub fn run_with_timeout(command: &mut Command, timeout: Duration) -> Result<String, String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("no se pudo ejecutar: {error}"))?;
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let mut stderr = child.stderr.take().expect("stderr is piped");
    let out = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let err = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("tardó demasiado".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(error) => return Err(error.to_string()),
        }
    };
    let stdout = out.join().unwrap_or_default();
    let stderr = err.join().unwrap_or_default();
    if status.success() {
        Ok(stdout)
    } else {
        let detail = stderr.lines().next().unwrap_or("").trim().to_string();
        Err(if detail.is_empty() {
            format!("terminó con {status}")
        } else {
            detail
        })
    }
}
