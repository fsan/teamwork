use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::skills::SkillInfo;

/// Owns a per-agent runtime copy of the selected skills. Unless `disarm()` is
/// called, dropping the value removes the runtime directory. This lets creation
/// roll back cleanly if Herdr fails to create a tab/workspace or start the agent.
pub struct PreparedAgentSkills {
    dir: PathBuf,
    skills: Vec<SkillInfo>,
    keep: bool,
}

impl PreparedAgentSkills {
    pub fn prepare(
        agent_skills_dir: &Path,
        agent_name: &str,
        skills: &[SkillInfo],
        allow_skill_tools: bool,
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
                keep: false,
            });
        }
        fs::create_dir_all(&dir)
            .map_err(|e| format!("cannot create runtime skill dir '{}': {e}", dir.display()))?;
        let mut out = Vec::new();
        let mut used_folders: HashSet<String> = HashSet::new();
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
            copy_skill_tree(&src, &dst, allow_skill_tools)?;
            out.push(SkillInfo {
                id: skill.id.clone(),
                name: skill.name.clone(),
                description: skill.description.clone(),
                path: dst.to_string_lossy().to_string(),
            });
        }
        Ok(Self {
            dir,
            skills: out,
            keep: false,
        })
    }

    pub fn skills(&self) -> &[SkillInfo] {
        &self.skills
    }

    /// Directory paths that must not be executed by the agent when skill tools
    /// are disabled.
    pub fn blocked_dirs(&self) -> Vec<String> {
        self.skills.iter().map(|s| s.path.clone()).collect()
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
/// The runtime copy is mounted read-only into the Herdr container. When skill
/// tools are disabled all execute bits (and setuid/setgid/sticky bits) are
/// stripped from regular files, while directories stay traversable so Pi can
/// still read `SKILL.md`. When tools are enabled, archive execute bits are
/// preserved and files that are clearly executable (ELF binaries or `#!`
/// scripts) are made executable even if the archive lost Unix mode bits.
fn copy_skill_tree(src: &Path, dst: &Path, allow_tools: bool) -> Result<(), String> {
    fs::create_dir_all(dst)
        .map_err(|e| format!("cannot create runtime dir '{}': {e}", dst.display()))?;
    set_mode(dst, 0o755)?;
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
            fs::copy(&source, &target).map_err(|e| {
                format!(
                    "cannot copy skill file '{}' to '{}': {e}",
                    source.display(),
                    target.display()
                )
            })?;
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
            let executable = allow_tools && (source_exec || looks_executable(&source));
            set_mode(&target, if executable { 0o755 } else { 0o644 })?;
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
        let prepared = PreparedAgentSkills::prepare(&runtime_base, "agent-one", &[skill.clone()], false).unwrap();
        let out = prepared.skills()[0].path.clone();
        let out = Path::new(&out);
        assert_eq!(fs::metadata(out.join("SKILL.md")).unwrap().permissions().mode() & 0o777, 0o644);
        assert_eq!(fs::metadata(out.join("scripts/run.sh")).unwrap().permissions().mode() & 0o777, 0o644);
        assert_eq!(fs::metadata(out.join("bin/tool")).unwrap().permissions().mode() & 0o777, 0o644);
        assert_eq!(fs::metadata(out.join("data.txt")).unwrap().permissions().mode() & 0o777, 0o644);
        assert_eq!(fs::metadata(out.join("scripts")).unwrap().permissions().mode() & 0o777, 0o755);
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
        let mut prepared = PreparedAgentSkills::prepare(&runtime_base, "agent-two", &[skill], true).unwrap();
        let out = prepared.skills()[0].path.clone();
        let out = Path::new(&out);
        assert_eq!(fs::metadata(out.join("scripts/run.sh")).unwrap().permissions().mode() & 0o777, 0o755);
        assert_eq!(fs::metadata(out.join("bin/tool")).unwrap().permissions().mode() & 0o777, 0o755);
        assert_eq!(fs::metadata(out.join("data.txt")).unwrap().permissions().mode() & 0o777, 0o644);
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
}
