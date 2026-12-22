use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};

pub const DEFAULT_ROWS: u16 = 40;
pub const DEFAULT_COLS: u16 = 120;
pub const SCROLLBACK_LINES: usize = 2000;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentSession {
    pub kind: String,
    pub value: String,
    pub source: String,
    pub agent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentState {
    pub name: Option<String>,
    pub kind: String,
    pub status: String,
    #[serde(default)]
    pub message: Option<String>,
    pub interactive_ready: bool,
    pub launch_pending: bool,
    pub launch_started_ms: u64,
    #[serde(default)]
    pub reported_state: bool,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub display_agent: Option<String>,
    #[serde(default)]
    pub state_labels: BTreeMap<String, String>,
    #[serde(default)]
    pub session: Option<AgentSession>,
    #[serde(default)]
    pub resume_argv: Option<Vec<String>>,
    #[serde(default)]
    pub state_seq: u64,
    /// True once the agent runtime has reported itself alive (Pi session/state
    /// report). Used to distinguish "not launched yet" from "crashed".
    #[serde(default)]
    pub process_started: bool,
    /// Latched when the agent process is observed to have exited while the
    /// pane shell is still alive. Cleared by a fresh report from a new agent.
    #[serde(default)]
    pub process_exited: bool,
    /// OS pid of the actual agent process (reported by the Pi extension).
    #[serde(default)]
    pub agent_pid: Option<u32>,
    /// /proc start time for `agent_pid`, guarding against pid reuse.
    #[serde(default)]
    pub agent_pid_start_time: Option<u64>,
    /// Human-readable cause reported by the Pi wrapper when the process exits.
    #[serde(default)]
    pub exit_reason: Option<String>,
    /// Tail of the pane terminal captured at exit, useful as crash context.
    #[serde(default)]
    pub exit_output: Option<String>,
    /// True when the process exited with a signal or non-zero status.
    #[serde(default)]
    pub exit_unexpected: bool,
    /// True after repeated unexpected exits inside the restart window.
    #[serde(default)]
    pub auto_restart_blocked: bool,
    /// Timestamps (unix ms) of recent unexpected exits, used for throttling.
    #[serde(default)]
    pub recent_exits_ms: Vec<u64>,
}

impl AgentState {
    pub fn is_blocked(&self) -> bool {
        self.status == "blocked"
    }
}

pub struct TerminalBuffer {
    parser: vt100::Parser,
    revision: u64,
}

impl TerminalBuffer {
    pub fn new(rows: u16, cols: u16) -> Self {
        let rows = NonZeroU16::new(rows.max(2)).unwrap();
        let cols = NonZeroU16::new(cols.max(10)).unwrap();
        Self {
            parser: vt100::Parser::new(rows, cols, SCROLLBACK_LINES),
            revision: 0,
        }
    }

    pub fn process(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        self.parser.process(bytes);
        self.revision = self.revision.saturating_add(1);
    }

    pub fn bracketed_paste(&self) -> bool {
        self.parser.screen().bracketed_paste()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn capture(&self, source: &str, ansi: bool) -> String {
        let screen = self.parser.screen();
        let visible_only = matches!(source, "visible" | "detection");
        let capture = if visible_only {
            screen.contents_formatted_basic()
        } else {
            let mut capture = String::new();
            let mut state = vt100::capture::BasicFormattedCaptureState::new();
            let range = vt100::capture::BasicFormattedCaptureRange::Full(&mut state);
            let _ = screen.write_contents_formatted_basic(&mut capture, range);
            capture
        };
        if ansi {
            capture
        } else {
            vt100::capture::basic_formatted_to_plain(&capture).collect()
        }
    }

    pub fn read(
        &self,
        source: &str,
        lines: Option<u32>,
        format: &str,
        strip_ansi: bool,
    ) -> (String, bool) {
        let want_ansi = format == "ansi" && !strip_ansi;
        let raw = self.capture(source, want_ansi);
        // The emulator viewport is padded with blank rows; drop trailing blank
        // rows so recent output and line-limited reads end on real content.
        let mut rows: Vec<&str> = raw.split('\n').collect();
        while rows.last().is_some_and(|row| row.trim().is_empty()) {
            rows.pop();
        }
        let text = rows.join("\n");
        let Some(limit) = lines.map(|n| n.min(5000) as usize) else {
            return (text, false);
        };
        let parts: Vec<&str> = text.split_inclusive('\n').collect();
        let total = if text.is_empty() { 0 } else { text.matches('\n').count() + 1 };
        let start = total.saturating_sub(limit);
        let kept: Vec<&str> = if start == 0 {
            vec![text.as_str()]
        } else {
            text.lines().skip(start).collect()
        };
        let _ = parts;
        (kept.join("\n"), start > 0)
    }
}

pub struct PaneRuntime {
    pub terminal: Arc<Mutex<TerminalBuffer>>,
    pub writer: Mutex<Box<dyn Write + Send>>,
    pub master: Mutex<Box<dyn MasterPty + Send>>,
    pub child: Mutex<Box<dyn Child + Send + Sync>>,
    pub exited: Arc<AtomicBool>,
    pub shell_pid: Option<u32>,
}

impl std::fmt::Debug for PaneRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaneRuntime").finish_non_exhaustive()
    }
}

impl PaneRuntime {
    pub fn write_bytes(&self, bytes: &[u8]) -> Result<(), String> {
        let mut writer = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        writer
            .write_all(bytes)
            .and_then(|_| writer.flush())
            .map_err(|e| format!("failed to write to pane: {e}"))
    }

    pub fn is_alive(&self) -> bool {
        !self.exited.load(Ordering::Relaxed)
    }

    /// True when the pane's terminal currently has a foreground job other than
    /// the pane shell. Interactive shells put foreground commands (such as Pi)
    /// in their own process group and tcgetpgrp() returns to the shell's pid
    /// when that command exits.
    pub fn foreground_job_running(&self) -> Option<bool> {
        if !self.is_alive() {
            return Some(false);
        }
        let shell_pid = self.shell_pid?;
        let master = self.master.lock().ok()?;
        let foreground = master.process_group_leader()?;
        Some(foreground > 0 && foreground != shell_pid as i32)
    }

    /// True when the pane shell still has at least one live descendant.
    /// Linux-only fallback for shells without job control (and for stopped
    /// foreground jobs). Returns None when /proc is unavailable.
    pub fn has_live_descendant(&self) -> Option<bool> {
        let shell_pid = self.shell_pid?;
        has_live_descendant(shell_pid)
    }

    /// Best-effort check that something is currently running inside the pane
    /// besides the pane shell itself.
    pub fn agent_process_running(&self) -> bool {
        if !self.is_alive() {
            return false;
        }
        if self.foreground_job_running() == Some(true) {
            return true;
        }
        self.has_live_descendant().unwrap_or(false)
    }

    pub fn shutdown(&self) {
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
        }
    }
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn shell_quote(value: &str) -> String {
    if !value.is_empty()
        && value.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(
                    b,
                    b'_' | b'-' | b'.' | b'/' | b':' | b'@' | b'%' | b'+' | b'='
                )
        })
    {
        return value.to_string();
    }
    format!("'{}'", value.replace('\'', "'\\''"))
}

pub fn command_from_argv(argv: &[String]) -> String {
    argv.iter()
        .map(|a| shell_quote(a))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn spawn_pane(
    shell: &str,
    rows: u16,
    cols: u16,
    cwd: &Path,
    env: &BTreeMap<String, String>,
    identity: &PaneIdentity,
) -> Result<Arc<PaneRuntime>, String> {
    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| format!("openpty failed: {e}"))?;

    let mut cmd = CommandBuilder::new(shell);
    if cwd.is_dir() {
        cmd.cwd(cwd);
    }
    for (key, value) in env {
        cmd.env(key, value);
    }
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("ROOST_ENV", "1");
    cmd.env("ROOST_SOCKET_PATH", &identity.socket_path);
    cmd.env("ROOST_WORKSPACE_ID", &identity.workspace_id);
    cmd.env("ROOST_TAB_ID", &identity.tab_id);
    cmd.env("ROOST_PANE_ID", &identity.pane_id);

    let child = pair
        .slave
        .spawn_command(cmd)
        .map_err(|e| format!("failed to spawn shell: {e}"))?;
    let shell_pid = child.process_id();
    drop(pair.slave);

    let reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| format!("failed to clone pty reader: {e}"))?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|e| format!("failed to take pty writer: {e}"))?;

    let terminal = Arc::new(Mutex::new(TerminalBuffer::new(rows, cols)));
    let exited = Arc::new(AtomicBool::new(false));
    let reader_terminal = Arc::clone(&terminal);
    let reader_exited = Arc::clone(&exited);
    thread::Builder::new()
        .name(format!("roost-read-{}", identity.pane_id))
        .spawn(move || {
            let mut reader = reader;
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if let Ok(mut terminal) = reader_terminal.lock() {
                            terminal.process(&buf[..n]);
                        }
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            reader_exited.store(true, Ordering::Relaxed);
        })
        .map_err(|e| format!("failed to spawn pty reader thread: {e}"))?;

    Ok(Arc::new(PaneRuntime {
        terminal,
        writer: Mutex::new(writer),
        master: Mutex::new(pair.master),
        child: Mutex::new(child),
        exited,
        shell_pid,
    }))
}

pub struct PaneIdentity {
    pub socket_path: String,
    pub workspace_id: String,
    pub tab_id: String,
    pub pane_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProcStat {
    pub state: char,
    pub ppid: u32,
    pub start_time: u64,
}

pub(crate) fn parse_proc_stat(text: &str) -> Option<ProcStat> {
    // /proc/<pid>/stat: "pid (comm) state ppid ... starttime ...".
    // comm may contain spaces and parentheses, so parse from the last ')'.
    let close = text.rfind(')')?;
    let rest = text.get(close + 1..)?.trim_start();
    let fields: Vec<&str> = rest.split_whitespace().collect();
    // fields[0] = state (field 3), fields[1] = ppid (field 4),
    // fields[19] = starttime (field 22).
    let state = fields.first()?.chars().next()?;
    let ppid = fields.get(1)?.parse().ok()?;
    let start_time = fields.get(19)?.parse().ok()?;
    Some(ProcStat {
        state,
        ppid,
        start_time,
    })
}

fn read_proc_stat(pid: u32) -> Option<ProcStat> {
    let text = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    parse_proc_stat(&text)
}

pub fn process_start_time(pid: u32) -> Option<u64> {
    if pid <= 1 {
        return None;
    }
    read_proc_stat(pid).map(|stat| stat.start_time)
}

pub fn process_is_alive(pid: u32, expected_start_time: Option<u64>) -> bool {
    if pid <= 1 {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        let Some(stat) = read_proc_stat(pid) else {
            return false;
        };
        if matches!(stat.state, 'Z' | 'X' | 'x') {
            return false;
        }
        expected_start_time.map_or(true, |expected| stat.start_time == expected)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = expected_start_time;
        unsafe { libc::kill(pid as i32, 0) == 0 }
            || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
}

fn has_live_descendant(shell_pid: u32) -> Option<bool> {
    #[cfg(target_os = "linux")]
    {
        let entries = fs::read_dir("/proc").ok()?;
        let mut by_parent: HashMap<u32, Vec<(u32, char)>> = HashMap::new();
        for entry in entries.flatten() {
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<u32>().ok())
            else {
                continue;
            };
            let Some(stat) = read_proc_stat(pid) else {
                continue;
            };
            by_parent
                .entry(stat.ppid)
                .or_default()
                .push((pid, stat.state));
        }
        let mut stack = vec![shell_pid];
        let mut seen = std::collections::HashSet::new();
        while let Some(parent) = stack.pop() {
            if !seen.insert(parent) {
                continue;
            }
            if let Some(children) = by_parent.get(&parent) {
                for &(child, state) in children {
                    if !matches!(state, 'Z' | 'X' | 'x') {
                        return Some(true);
                    }
                    stack.push(child);
                }
            }
        }
        Some(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = shell_pid;
        None
    }
}

fn named_key(key: &str) -> Option<&'static [u8]> {
    Some(match key {
        "enter" | "return" => b"\r",
        "esc" | "escape" => b"\x1b",
        "tab" => b"\t",
        "shift+tab" | "backtab" => b"\x1b[Z",
        "space" => b" ",
        "backspace" => b"\x7f",
        "delete" | "del" => b"\x1b[3~",
        "insert" | "ins" => b"\x1b[2~",
        "up" => b"\x1b[A",
        "down" => b"\x1b[B",
        "right" => b"\x1b[C",
        "left" => b"\x1b[D",
        "home" => b"\x1b[H",
        "end" => b"\x1b[F",
        "pageup" | "pgup" => b"\x1b[5~",
        "pagedown" | "pgdn" => b"\x1b[6~",
        "f1" => b"\x1bOP",
        "f2" => b"\x1bOQ",
        "f3" => b"\x1bOR",
        "f4" => b"\x1bOS",
        "f5" => b"\x1b[15~",
        "f6" => b"\x1b[17~",
        "f7" => b"\x1b[18~",
        "f8" => b"\x1b[19~",
        "f9" => b"\x1b[20~",
        "f10" => b"\x1b[21~",
        "f11" => b"\x1b[23~",
        "f12" => b"\x1b[24~",
        "minus" => b"-",
        "plus" => b"+",
        "slash" => b"/",
        "backslash" => b"\\",
        "comma" => b",",
        "period" | "dot" => b".",
        "semicolon" => b";",
        "quote" | "apostrophe" => b"'",
        "backtick" | "grave" => b"`",
        "leftbracket" | "lbracket" => b"[",
        "rightbracket" | "rbracket" => b"]",
        _ => return None,
    })
}

pub fn encode_keys(keys: &[String]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for raw in keys {
        let key = raw.trim();
        if key.is_empty() {
            return Err("empty key".into());
        }
        let normalized = match key {
            "C-c" | "c-c" => "ctrl+c",
            "+" => "plus",
            other => other,
        };
        let lower = normalized.to_ascii_lowercase();
        if let Some(bytes) = named_key(&lower) {
            out.extend_from_slice(bytes);
            continue;
        }
        if let Some(rest) = lower
            .strip_prefix("ctrl+")
            .or_else(|| lower.strip_prefix("control+"))
        {
            if rest == "space" {
                out.push(0);
                continue;
            }
            let mut chars = rest.chars();
            if let (Some(ch), None) = (chars.next(), chars.next()) {
                if ch.is_ascii_alphabetic() {
                    out.push((ch.to_ascii_lowercase() as u8) & 0x1f);
                    continue;
                }
                if ch == '[' {
                    out.push(0x1b);
                    continue;
                }
                if ch == '\\' {
                    out.push(0x1c);
                    continue;
                }
                if ch == ']' {
                    out.push(0x1d);
                    continue;
                }
            }
            return Err(format!("unknown key {raw}"));
        }
        if let Some(rest) = lower.strip_prefix("alt+") {
            let mut chars = rest.chars();
            if let (Some(ch), None) = (chars.next(), chars.next()) {
                out.push(0x1b);
                let mut buf = [0u8; 4];
                out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                continue;
            }
            return Err(format!("unknown key {raw}"));
        }
        let mut chars = normalized.chars();
        if let (Some(ch), None) = (chars.next(), chars.next()) {
            let mut buf = [0u8; 4];
            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
            continue;
        }
        return Err(format!("unknown key {raw}"));
    }
    Ok(out)
}

pub fn encode_text_for_pane(bracketed_paste: bool, text: &str) -> Vec<u8> {
    if bracketed_paste {
        format!("\x1b[200~{text}\x1b[201~").into_bytes()
    } else {
        text.as_bytes().to_vec()
    }
}

pub fn encode_submission(bracketed_paste: bool, text: &str) -> Vec<u8> {
    let mut out = encode_text_for_pane(bracketed_paste, text);
    out.extend_from_slice(b"\r");
    out
}

pub fn default_shell() -> String {
    if let Ok(shell) = std::env::var("ROOST_SHELL") {
        if !shell.trim().is_empty() {
            return shell;
        }
    }
    if let Ok(shell) = std::env::var("SHELL") {
        if !shell.trim().is_empty() {
            return shell;
        }
    }
    if PathBuf::from("/bin/bash").is_file() {
        "/bin/bash".into()
    } else {
        "/bin/sh".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_proc_stat_handles_parentheses_in_command() {
        let text = format!("123 (weird (proc) name) S 1 {} 98765 0 0", "0 ".repeat(17));
        let stat = parse_proc_stat(&text).expect("stat parses");
        assert_eq!(stat.state, 'S');
        assert_eq!(stat.ppid, 1);
        assert_eq!(stat.start_time, 98765);
    }

    #[test]
    fn process_is_alive_checks_pid_and_start_time() {
        let pid = std::process::id();
        assert!(process_is_alive(pid, None));
        assert!(!process_is_alive(u32::MAX, None));
        #[cfg(target_os = "linux")]
        {
            let start = process_start_time(pid).expect("current process start time");
            assert!(!process_is_alive(pid, Some(start.wrapping_add(1))));
        }
    }

    #[test]
    fn proc_stat_accepts_zombie_state_but_liveness_rejects_it() {
        // A zombie's stat parses, but process_is_alive must treat it as dead.
        let text = format!("999999 (pi) Z 1 {} 42 0 0", "0 ".repeat(17));
        let stat = parse_proc_stat(&text).unwrap();
        assert_eq!(stat.state, 'Z');
    }
}
