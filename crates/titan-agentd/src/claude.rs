//! Claude Code sessions, from `claude agents --json --all`: the active ones
//! and, for the history (ADR-0025), the stopped and finished ones. For the
//! model shown in the agent pill and the facts of the detail panel, the tail
//! of each active session's local transcript; for the brief of a past one,
//! the beginning of its transcript, read once. Who launched each one comes from the roster
//! of Claude Code's daemon, of which only that is read (ADR-0024). Nothing
//! else under `~/.claude` is read (no credentials, ADR-0001).

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use titan_agent_core::discovery::{claude_parents, claude_project_dir, last_model_in_transcript};
use titan_agent_core::facts::{TranscriptFacts, transcript_facts};
use titan_agent_core::history::{PastSession, claude_first_prompt, split_claude_agents};
use titan_agent_core::session::Session;

/// Bytes read from the end of a transcript to find the last model.
const TRANSCRIPT_TAIL: u64 = 256 * 1024;
/// Bytes read from the beginning of a transcript to find its brief.
const TRANSCRIPT_HEAD: u64 = 16 * 1024;

/// What the history shows of a past session besides what Claude Code
/// lists, refreshed when its transcript changes.
#[derive(Clone)]
struct PastFacts {
    path: PathBuf,
    modified: Option<SystemTime>,
    prompt: Option<String>,
    branch: Option<String>,
}

pub struct ClaudeSource {
    command: String,
    projects_dir: Option<PathBuf>,
    roster: Option<PathBuf>,
    /// Session id → the one that launched it. Kept once seen: the roster
    /// lists only the sessions that run.
    parents: HashMap<String, String>,
    /// Facts per transcript, refreshed when the file changes.
    facts: HashMap<PathBuf, (SystemTime, TranscriptFacts)>,
    /// Past sessions by key.
    past: HashMap<String, PastFacts>,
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
            past: HashMap::new(),
        }
    }

    /// The active sessions and the past ones, from one call: `--all` costs
    /// the same as the short list (71 against 72 ms with 51 sessions).
    pub fn sessions(&mut self) -> Result<(Vec<Session>, Vec<PastSession>), String> {
        let output = run_with_timeout(
            Command::new(&self.command).args(["agents", "--json", "--all"]),
            Duration::from_secs(15),
        )?;
        let (mut sessions, mut past) = split_claude_agents(&output)?;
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
        self.past
            .retain(|key, _| past.iter().any(|p| p.key() == key));
        for p in &mut past {
            self.past_facts(p);
        }
        Ok((sessions, past))
    }

    /// The last activity, brief and branch of a past session. Its
    /// transcript is looked for once and read again only when it changes.
    fn past_facts(&mut self, past: &mut PastSession) {
        let Some(dir) = &self.projects_dir else {
            return;
        };
        let session = &past.session;
        let full_id = session.key.strip_prefix("cl:").unwrap_or(&session.key);
        let known = self.past.get(&session.key).filter(|f| f.path.exists());
        let path = match known {
            Some(facts) => facts.path.clone(),
            None => transcript(dir, &session.cwd, full_id),
        };
        let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let facts = match self.past.get(&session.key) {
            Some(facts) if facts.path == path && facts.modified == modified => facts.clone(),
            _ => PastFacts {
                prompt: read_head(&path, TRANSCRIPT_HEAD)
                    .ok()
                    .and_then(|head| claude_first_prompt(&head)),
                branch: crate::git::branch(&session.cwd),
                path,
                modified,
            },
        };
        if let Some(at) = facts
            .modified
            .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
        {
            past.last_ms = Some(at.as_millis() as i64);
        }
        past.prompt = facts.prompt.clone();
        past.session.facts.branch = facts.branch.clone();
        self.past.insert(past.session.key.clone(), facts);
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

fn read_head(path: &Path, bytes: u64) -> std::io::Result<String> {
    let mut buffer = Vec::new();
    File::open(path)?.take(bytes).read_to_end(&mut buffer)?;
    Ok(String::from_utf8_lossy(&buffer).into_owned())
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
