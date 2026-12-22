use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::skills::SkillInfo;

/// Owns a per-agent runtime copy of the selected skills. Unless `disarm()` is
/// called, dropping the value removes the runtime directory. This lets creation
/// roll back cleanly if Roost fails to create a tab/workspace or start the agent.
pub struct PreparedAgentSkills {
    dir: PathBuf,
    skills: Vec<SkillInfo>,
    blocked_dirs: Vec<String>,
    keep: bool,
}

impl PreparedAgentSkills {
    /// Prepare a per-agent runtime copy. Only skill ids present in
    /// `skill_tools` keep executable bits; all other selected skills are copied
    /// read-only and recorded in `blocked_dirs`.
    pub fn prepare(
        agent_skills_dir: &Path,
        agent_name: &str,
        skills: &[SkillInfo],
        skill_tools: &[String],
    ) -> Result<Self, String> {
        let key = safe_component(agent_name);
        let key = if key.is_empty() { "agent".to_string() } else { key };
        let dir = agent_skills_dir.join(&key);
        if dir.exists() {
            fs::remove_dir_all(&dir)
                .map_err(|e| format!("cannot replace old runtime skills for '{key}': {e}"))?;
        }
        if skills.is_empty() {
            return Ok(Self {
                dir,
                skills: Vec::new(),
                blocked_dirs: Vec::new(),
                keep: false,
            });
        }
        fs::create_dir_all(&dir)
            .map_err(|e| format!("cannot create runtime skill dir '{}': {e}", dir.display()))?;
        let _ = set_mode(&dir, 0o700);
        let allowed_tools: HashSet<&str> = skill_tools.iter().map(String::as_str).collect();
        let mut out = Vec::new();
        let mut blocked_dirs = Vec::new();
        let mut used_folders: HashSet<String> = HashSet::new();
        // Shared supporting directories/files can live next to skill folders
        // (for example `../gsq` referenced by several uploaded skills). Copy
        // non-skill siblings into the runtime root too so those relative paths
        // resolve inside the sandbox.
        let support_allow_tools = skills
            .iter()
            .any(|skill| allowed_tools.contains(skill.id.as_str()));
        let mut support_sources: Vec<(PathBuf, String)> = Vec::new();
        let mut seen_support: HashSet<String> = HashSet::new();
        for skill in skills {
            let Some(parent) = Path::new(&skill.path).parent() else {
                continue;
            };
            let Ok(entries) = fs::read_dir(parent) else {
                continue;
            };
            let mut entries: Vec<_> = entries.flatten().collect();
            entries.sort_by_key(|e| e.file_name());
            for entry in entries {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') || name == "node_modules" {
                    continue;
                }
                let path = entry.path();
                if path == Path::new(&skill.path) || path.join("SKILL.md").is_file() {
                    continue;
                }
                if seen_support.insert(name.clone()) {
                    support_sources.push((path, name));
                }
            }
        }
        for skill in skills {
            let base = skill
                .id
                .rsplit('/')
                .next()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&skill.name);
            let mut folder = safe_component(base);
            if folder.is_empty() {
                folder = sanitize_skill_folder(&skill.name);
            }
            if folder.is_empty() {
                folder = "skill".to_string();
            }
            let original = folder.clone();
            let mut suffix = 2;
            while !used_folders.insert(folder.clone()) {
                folder = format!("{original}-{suffix}");
                suffix += 1;
            }
            let src = PathBuf::from(&skill.path);
            if !src.join("SKILL.md").is_file() {
                return Err(format!(
                    "skill '{}' is missing SKILL.md at {}",
                    skill.id,
                    src.display()
                ));
            }
            let dst = dir.join(&folder);
            let allow_tools = allowed_tools.contains(skill.id.as_str());
            copy_skill_tree(&src, &dst, allow_tools)?;
            if !allow_tools {
                blocked_dirs.push(dst.to_string_lossy().to_string());
            }
            out.push(SkillInfo {
                id: skill.id.clone(),
                name: skill.name.clone(),
                description: skill.description.clone(),
                path: dst.to_string_lossy().to_string(),
            });
        }
        for (support_src, support_name) in support_sources {
            let support_dst = dir.join(&support_name);
            if support_dst.exists() {
                let _ = if support_dst.is_dir() {
                    fs::remove_dir_all(&support_dst)
                } else {
                    fs::remove_file(&support_dst)
                };
            }
            let copy_result = if support_src.is_dir() {
                copy_skill_tree(&support_src, &support_dst, support_allow_tools)
            } else if support_src.is_file() {
                copy_support_file(&support_src, &support_dst, support_allow_tools)
            } else {
                continue;
            };
            copy_result?;
            if !support_allow_tools {
                let marker = support_dst.to_string_lossy().to_string();
                if !blocked_dirs.contains(&marker) {
                    blocked_dirs.push(marker);
                }
            }
        }
        Ok(Self {
            dir,
            skills: out,
            blocked_dirs,
            keep: false,
        })
    }

    pub fn skills(&self) -> &[SkillInfo] {
        &self.skills
    }

    /// Runtime directories of selected skills whose bundled tools are disabled.
    pub fn blocked_dirs(&self) -> Vec<String> {
        self.blocked_dirs.clone()
    }

    /// Keep the prepared runtime directory (called after the agent started).
    pub fn disarm(&mut self) {
        self.keep = true;
    }
}

impl Drop for PreparedAgentSkills {
    fn drop(&mut self) {
        if !self.keep && !self.dir.as_os_str().is_empty() && self.dir.exists() {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }
}


/// Per-agent runtime directory shared with the Roost container (mounted
/// read-only there). Besides skill copies it holds the Stormo resume script,
/// restore state, and the live skill-tool policy read by the Pi extension.
pub fn agent_runtime_dir(agent_skills_dir: &Path, agent_name: &str) -> PathBuf {
    let key = safe_component(agent_name);
    let key = if key.is_empty() { "agent".to_string() } else { key };
    agent_skills_dir.join(key)
}

pub fn agent_resume_script_path(agent_skills_dir: &Path, agent_name: &str) -> PathBuf {
    agent_runtime_dir(agent_skills_dir, agent_name).join("resume.sh")
}

/// Write the live skill-tool policy for an agent. The Pi extension reads this
/// file on each turn/tool call, so editing `allow_skill_tools` or the selected
/// skills applies to an already-running agent without restarting it.
pub fn write_agent_skill_policy(
    agent_skills_dir: &Path,
    agent_name: &str,
    allow_skill_tools: bool,
    blocked_dirs: &[String],
) -> Result<(), String> {
    let dir = agent_runtime_dir(agent_skills_dir, agent_name);
    fs::create_dir_all(&dir)
        .map_err(|e| format!("cannot create runtime dir '{}': {e}", dir.display()))?;
    let path = dir.join(".stormo-skill-policy.json");
    let payload = serde_json::json!({
        "allow_skill_tools": allow_skill_tools,
        "blocked_dirs": blocked_dirs,
    });
    let bytes = serde_json::to_vec_pretty(&payload)
        .map_err(|e| format!("cannot serialize skill policy: {e}"))?;
    fs::write(&path, bytes)
        .map_err(|e| format!("cannot write skill policy '{}': {e}", path.display()))?;
    set_mode(&path, 0o600)
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn is_env_key(key: &str) -> bool {
    let mut chars = key.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Write the shell command Roost runs when restoring this agent after a server
/// restart. It restores the per-chat environment (proxy token, team context,
/// skill policy), working directory and Pi arguments, and resumes the exact
/// Pi session id. If the chat was explicitly cancelled, the script exits
/// without starting Pi so the chat is not restored.
pub fn write_resume_script(
    agent_skills_dir: &Path,
    agent_name: &str,
    cwd: &str,
    env: &Value,
    args: &[String],
) -> Result<PathBuf, String> {
    let dir = agent_runtime_dir(agent_skills_dir, agent_name);
    fs::create_dir_all(&dir)
        .map_err(|e| format!("cannot create runtime dir '{}': {e}", dir.display()))?;
    let mut script = String::from("#!/bin/sh\n");
    script.push_str("# Generated by Stormo; used by Roost to restore this agent.\n");
    script.push_str("STATE_FILE=\"$(dirname \"$0\")/.stormo-restore\"\n");
    script.push_str("if [ -f \"$STATE_FILE\" ] && [ \"$(cat \"$STATE_FILE\" 2>/dev/null)\" = \"canceled\" ]; then\n");
    script.push_str("  exit 0\n");
    script.push_str("fi\n");
    if !cwd.trim().is_empty() {
        script.push_str(&format!("cd {} || exit 1\n", shell_quote(cwd)));
    }
    if let Some(map) = env.as_object() {
        for (key, value) in map {
            if !is_env_key(key) {
                continue;
            }
            let Some(value) = value.as_str() else {
                continue;
            };
            script.push_str(&format!("export {}={}\n", key, shell_quote(value)));
        }
    }
    script.push_str("exec pi");
    for arg in args {
        script.push(' ');
        script.push_str(&shell_quote(arg));
    }
    script.push_str("\n");
    let path = dir.join("resume.sh");
    fs::write(&path, script)
        .map_err(|e| format!("cannot write resume script '{}': {e}", path.display()))?;
    set_mode(&path, 0o600)?;
    let state_path = dir.join(".stormo-restore");
    if !state_path.exists() {
        fs::write(&state_path, "active")
            .map_err(|e| format!("cannot write restore state '{}': {e}", state_path.display()))?;
        set_mode(&state_path, 0o600)?;
    }
    Ok(path)
}

/// Update a single exported environment variable in an existing resume script.
/// Used to repair scripts whose workspace root predates a workspace id reuse or
/// another root reconciliation. Missing scripts are ignored.
pub fn patch_resume_script_env(
    agent_skills_dir: &Path,
    agent_name: &str,
    key: &str,
    value: &str,
) -> Result<(), String> {
    if !is_env_key(key) {
        return Ok(());
    }
    let path = agent_runtime_dir(agent_skills_dir, agent_name).join("resume.sh");
    let Ok(text) = fs::read_to_string(&path) else {
        return Ok(());
    };
    let assignment = format!("export {}={}", key, shell_quote(value));
    let prefix = format!("export {}=", key);
    let mut lines: Vec<String> = Vec::new();
    let mut found = false;
    for line in text.lines() {
        if line.starts_with(&prefix) {
            lines.push(assignment.clone());
            found = true;
        } else {
            lines.push(line.to_string());
        }
    }
    if !found {
        if let Some(idx) = lines.iter().position(|l| l.starts_with("exec pi")) {
            lines.insert(idx, assignment);
        } else {
            lines.push(assignment);
        }
    }
    let mut updated = lines.join("\n");
    updated.push('\n');
    if updated != text {
        fs::write(&path, updated)
            .map_err(|e| format!("cannot write resume script '{}': {e}", path.display()))?;
        set_mode(&path, 0o600)?;
    }
    Ok(())
}

/// Update the working directory baked into an existing resume script. Used
/// when a chat/team cwd is edited so a later Roost restore launches Pi in the
/// new folder instead of the old one.
pub fn patch_resume_script_cwd(
    agent_skills_dir: &Path,
    agent_name: &str,
    cwd: &str,
) -> Result<(), String> {
    let path = agent_runtime_dir(agent_skills_dir, agent_name).join("resume.sh");
    let Ok(text) = fs::read_to_string(&path) else {
        return Ok(());
    };
    let trimmed = cwd.trim();
    let cd_line = if trimmed.is_empty() {
        None
    } else {
        Some(format!("cd {} || exit 1", shell_quote(trimmed)))
    };
    let mut lines: Vec<String> = Vec::new();
    let mut found = false;
    for line in text.lines() {
        if line.starts_with("cd ") {
            found = true;
            if let Some(replacement) = &cd_line {
                lines.push(replacement.clone());
            }
        } else {
            lines.push(line.to_string());
        }
    }
    if !found {
        if let Some(replacement) = cd_line {
            let idx = lines
                .iter()
                .position(|l| l.starts_with("export ") || l.starts_with("exec pi"))
                .unwrap_or(lines.len());
            lines.insert(idx, replacement);
        }
    }
    let mut updated = lines.join("\n");
    updated.push('\n');
    if updated != text {
        fs::write(&path, updated)
            .map_err(|e| format!("cannot write resume script '{}': {e}", path.display()))?;
        set_mode(&path, 0o600)?;
    }
    Ok(())
}

/// Persist whether this agent should be restored by Roost: `active`,
/// `interrupted` (restore) or `canceled` (do not restore).
pub fn set_restore_state(
    agent_skills_dir: &Path,
    agent_name: &str,
    state: &str,
) -> Result<(), String> {
    let dir = agent_runtime_dir(agent_skills_dir, agent_name);
    fs::create_dir_all(&dir)
        .map_err(|e| format!("cannot create runtime dir '{}': {e}", dir.display()))?;
    let path = dir.join(".stormo-restore");
    fs::write(&path, state.trim())
        .map_err(|e| format!("cannot write restore state '{}': {e}", path.display()))?;
    set_mode(&path, 0o600)
}

pub fn remove_agent_skills(agent_skills_dir: &Path, agent_name: &str) {
    let key = safe_component(agent_name);
    if key.is_empty() {
        return;
    }
    let dir = agent_skills_dir.join(key);
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }
}


/// Copy a skill folder into a per-agent runtime directory.
///
/// The runtime copy is mounted read-only into the Roost container. When skill
/// tools are disabled all execute bits (and setuid/setgid/sticky bits) are
/// stripped from regular files, while directories stay traversable so Pi can
/// still read `SKILL.md`. When tools are enabled, archive execute bits are
/// preserved and files that are clearly executable (ELF binaries or `#!`
/// scripts) are made executable even if the archive lost Unix mode bits.
fn copy_skill_tree(src: &Path, dst: &Path, allow_tools: bool) -> Result<(), String> {
    fs::create_dir_all(dst)
        .map_err(|e| format!("cannot create runtime dir '{}': {e}", dst.display()))?;
    set_mode(dst, 0o700)?;
    let mut entries: Vec<_> = fs::read_dir(src)
        .map_err(|e| format!("cannot read skill dir '{}': {e}", src.display()))?
        .flatten()
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let file_type = entry
            .file_type()
            .map_err(|e| format!("cannot stat '{}': {e}", entry.path().display()))?;
        if file_type.is_symlink() {
            continue;
        }
        let target = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_skill_tree(&entry.path(), &target, allow_tools)?;
        } else if file_type.is_file() {
            let source = entry.path();
            let source_mode = fs::metadata(&source)
                .map(|m| {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        m.permissions().mode()
                    }
                    #[cfg(not(unix))]
                    {
                        let _ = m;
                        0o644u32
                    }
                })
                .unwrap_or(0o644);
            let source_exec = (source_mode & 0o111) != 0;
            let executable = source_exec || looks_executable(&source);
            // Blocked skills do not carry executables at all. This enforces the
            // policy even when a tool-call guard can be bypassed by an unusual
            // shell invocation or script interpreter.
            if !allow_tools && executable {
                continue;
            }
            fs::copy(&source, &target).map_err(|e| {
                format!(
                    "cannot copy skill file '{}' to '{}': {e}",
                    source.display(),
                    target.display()
                )
            })?;
            let mode = if allow_tools && executable { 0o700 } else { 0o600 };
            set_mode(&target, mode)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
        .map_err(|e| format!("cannot set permissions on '{}': {e}", path.display()))
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _mode: u32) -> Result<(), String> {
    Ok(())
}

fn copy_support_file(src: &Path, dst: &Path, allow_tools: bool) -> Result<(), String> {
    let source_mode = fs::metadata(src)
        .map(|m| {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                m.permissions().mode()
            }
            #[cfg(not(unix))]
            {
                let _ = m;
                0o644u32
            }
        })
        .unwrap_or(0o644);
    let source_exec = (source_mode & 0o111) != 0;
    let executable = source_exec || looks_executable(src);
    if !allow_tools && executable {
        return Ok(());
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create '{}': {e}", parent.display()))?;
    }
    fs::copy(src, dst)
        .map_err(|e| format!("cannot copy '{}' to '{}': {e}", src.display(), dst.display()))?;
    set_mode(dst, if allow_tools && executable { 0o700 } else { 0o600 })
}

fn looks_executable(path: &Path) -> bool {
    let mut file = match fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };
    let mut buf = [0u8; 4];
    let n = match file.read(&mut buf) {
        Ok(n) => n,
        Err(_) => return false,
    };
    let bytes = &buf[..n];
    bytes.starts_with(b"#!") || bytes == b"\x7fELF"
}

fn safe_component(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for c in raw.trim().chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '.' {
            out.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_matches(|c| c == '-' || c == '.').chars().take(64).collect()
}

fn sanitize_skill_folder(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for c in raw.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_matches('-').chars().take(64).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn write_file(path: &Path, contents: &[u8], mode: u32) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, contents).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }


    #[test]
    fn resume_script_quotes_values_and_stops_when_canceled() {
        let root = std::env::temp_dir().join(format!(
            "resume-script-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let env = serde_json::json!({
            "HTTP_PROXY": "http://tok:tok@egress-proxy:8888",
            "STORMO_TEAM_CONTEXT": "line one\nit's quoted",
        });
        let args = vec![
            "--name".to_string(),
            "My agent".to_string(),
            "--session-id".to_string(),
            "11111111-2222-4333-8444-555555555555".to_string(),
        ];
        let script = write_resume_script(&root, "my-agent", "/workspace", &env, &args).unwrap();
        let content = fs::read_to_string(&script).unwrap();
        assert!(content.contains("/workspace"));
        assert!(content.contains("exec pi '--name' 'My agent'"));
        assert!(content.contains("'--session-id' '11111111-2222-4333-8444-555555555555'"));
        assert!(content.contains("export HTTP_PROXY='http://tok:tok@egress-proxy:8888'"));
        assert!(content.contains("line one\nit'\\''s quoted"));
        assert_eq!(
            fs::read_to_string(agent_runtime_dir(&root, "my-agent").join(".stormo-restore")).unwrap(),
            "active"
        );

        set_restore_state(&root, "my-agent", "interrupted").unwrap();
        assert_eq!(
            fs::read_to_string(agent_runtime_dir(&root, "my-agent").join(".stormo-restore")).unwrap(),
            "interrupted"
        );
        set_restore_state(&root, "my-agent", "canceled").unwrap();
        assert_eq!(
            fs::read_to_string(agent_runtime_dir(&root, "my-agent").join(".stormo-restore")).unwrap(),
            "canceled"
        );

        patch_resume_script_env(&root, "my-agent", "STORMO_SANDBOX_ROOT", "/workspace/new-root")
            .unwrap();
        let content = fs::read_to_string(&script).unwrap();
        assert!(content.contains("export STORMO_SANDBOX_ROOT='/workspace/new-root'\n"));
        patch_resume_script_env(&root, "my-agent", "STORMO_SANDBOX_ROOT", "/workspace/new-root")
            .unwrap();
        let content_again = fs::read_to_string(&script).unwrap();
        assert_eq!(
            content_again
                .lines()
                .filter(|l| *l == "export STORMO_SANDBOX_ROOT='/workspace/new-root'")
                .count(),
            1
        );
        patch_resume_script_cwd(&root, "my-agent", "/workspace/new-folder").unwrap();
        let content = fs::read_to_string(&script).unwrap();
        assert!(content.contains("cd '/workspace/new-folder' || exit 1\n"));
        assert!(!content.contains("cd '/workspace' || exit 1"));
        patch_resume_script_cwd(&root, "my-agent", "/workspace/new-folder").unwrap();
        let content_again = fs::read_to_string(&script).unwrap();
        assert_eq!(
            content_again
                .lines()
                .filter(|l| l.starts_with("cd "))
                .count(),
            1
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn strips_exec_bits_when_tools_blocked() {
        let root = std::env::temp_dir().join(format!(
            "skill-tools-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let library = root.join("library/my-skill");
        let runtime_base = root.join("runtime");
        write_file(&library.join("SKILL.md"), b"---\nname: my-skill\ndescription: test\n---\n", 0o644);
        write_file(&library.join("scripts/run.sh"), b"#!/bin/sh\necho hi\n", 0o755);
        write_file(&library.join("bin/tool"), b"\x7fELFnot-really", 0o755);
        write_file(&library.join("data.txt"), b"text", 0o600);
        let skill = SkillInfo {
            id: "my-skill".into(),
            name: "my-skill".into(),
            description: "test".into(),
            path: library.to_string_lossy().to_string(),
        };
        let prepared = PreparedAgentSkills::prepare(&runtime_base, "agent-one", &[skill.clone()], &[]).unwrap();
        let out = prepared.skills()[0].path.clone();
        let out = Path::new(&out);
        assert_eq!(fs::metadata(out.join("SKILL.md")).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(!out.join("scripts/run.sh").exists());
        assert!(!out.join("bin/tool").exists());
        assert_eq!(fs::metadata(out.join("data.txt")).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::metadata(out.join("scripts")).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(prepared.blocked_dirs(), vec![out.to_string_lossy().to_string()]);
        drop(prepared);
        assert!(!runtime_base.join("agent-one").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn keeps_or_adds_exec_bits_when_tools_allowed() {
        let root = std::env::temp_dir().join(format!(
            "skill-tools-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let library = root.join("library/my-skill");
        let runtime_base = root.join("runtime");
        write_file(&library.join("SKILL.md"), b"---\nname: my-skill\ndescription: test\n---\n", 0o644);
        write_file(&library.join("scripts/run.sh"), b"#!/bin/sh\necho hi\n", 0o644);
        write_file(&library.join("bin/tool"), b"\x7fELFnot-really", 0o600);
        write_file(&library.join("data.txt"), b"text", 0o600);
        let skill = SkillInfo {
            id: "my-skill".into(),
            name: "my-skill".into(),
            description: "test".into(),
            path: library.to_string_lossy().to_string(),
        };
        let mut prepared = PreparedAgentSkills::prepare(
            &runtime_base,
            "agent-two",
            &[skill],
            &["my-skill".to_string()],
        )
        .unwrap();
        let out = prepared.skills()[0].path.clone();
        let out = Path::new(&out);
        assert_eq!(fs::metadata(out.join("scripts/run.sh")).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(fs::metadata(out.join("bin/tool")).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(fs::metadata(out.join("data.txt")).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(prepared.blocked_dirs().is_empty());
        // Keep runtime dir when creation succeeds.
        let runtime_dir = runtime_base.join("agent-two");
        prepared.disarm();
        assert!(runtime_dir.exists());
        drop(prepared);
        assert!(runtime_dir.exists());
        remove_agent_skills(&runtime_base, "agent-two");
        assert!(!runtime_dir.exists());
        let _ = fs::remove_dir_all(&root);
    }
    #[test]
    fn enables_tools_per_skill_and_blocks_only_disabled_dirs() {
        let root = std::env::temp_dir().join(format!(
            "skill-tools-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let library = root.join("library");
        let runtime_base = root.join("runtime");
        let allowed = library.join("allowed-skill");
        let blocked = library.join("blocked-skill");
        write_file(&allowed.join("SKILL.md"), b"---\nname: allowed-skill\ndescription: test\n---\n", 0o644);
        write_file(&allowed.join("scripts/run.sh"), b"#!/bin/sh\necho ok\n", 0o644);
        write_file(&blocked.join("SKILL.md"), b"---\nname: blocked-skill\ndescription: test\n---\n", 0o644);
        write_file(&blocked.join("scripts/run.sh"), b"#!/bin/sh\necho no\n", 0o755);
        let skills = vec![
            SkillInfo {
                id: "allowed-skill".into(),
                name: "allowed-skill".into(),
                description: "test".into(),
                path: allowed.to_string_lossy().to_string(),
            },
            SkillInfo {
                id: "blocked-skill".into(),
                name: "blocked-skill".into(),
                description: "test".into(),
                path: blocked.to_string_lossy().to_string(),
            },
        ];
        let prepared = PreparedAgentSkills::prepare(
            &runtime_base,
            "agent-mixed",
            &skills,
            &["allowed-skill".to_string()],
        )
        .unwrap();
        let allowed_out = Path::new(&prepared.skills()[0].path);
        let blocked_out = Path::new(&prepared.skills()[1].path);
        assert_eq!(fs::metadata(allowed_out.join("scripts/run.sh")).unwrap().permissions().mode() & 0o777, 0o700);
        assert!(!blocked_out.join("scripts/run.sh").exists());
        assert_eq!(prepared.blocked_dirs(), vec![blocked_out.to_string_lossy().to_string()]);
        let _ = fs::remove_dir_all(&root);
    }

}
