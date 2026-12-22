use std::fs;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::skill_tools::agent_runtime_dir;
use crate::state::Store;

/// Per-agent sandbox/paths handed to the launcher in the roost container.
#[derive(Debug, Clone)]
pub struct AgentSandbox {
    pub root: String,
    pub pi_dir: String,
    pub home_dir: String,
    pub tmp_dir: String,
    pub skill_dir: String,
    pub upload_dir: String,
    pub enabled: bool,
}

pub fn safe_upload_key(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for c in raw.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "workspace".to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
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
    let s = out
        .trim_matches(|c| c == '-' || c == '.')
        .chars()
        .take(64)
        .collect::<String>();
    if s.is_empty() {
        "agent".to_string()
    } else {
        s
    }
}

pub fn agent_pi_dir(cfg: &Config, agent_name: &str) -> PathBuf {
    cfg.agent_state_dir.join(safe_component(agent_name))
}

pub fn upload_dir(cfg: &Config, key: &str) -> PathBuf {
    PathBuf::from(&cfg.default_cwd)
        .join(".stormo-uploads")
        .join(safe_upload_key(key))
}

/// Canonicalize a working directory into the root Landlock will allow. The
/// working directory itself is the workspace boundary.
pub fn canonical_root(cfg: &Config, cwd: &str) -> String {
    let raw = cwd.trim();
    let candidate = if raw.is_empty() {
        PathBuf::from(&cfg.default_cwd)
    } else if raw.starts_with('/') {
        PathBuf::from(raw)
    } else {
        PathBuf::from(&cfg.default_cwd).join(raw)
    };
    let resolved = fs::canonicalize(&candidate).unwrap_or(candidate);
    let resolved = if resolved == Path::new("/") {
        fs::canonicalize(&cfg.default_cwd).unwrap_or_else(|_| PathBuf::from(&cfg.default_cwd))
    } else {
        resolved
    };
    resolved.to_string_lossy().to_string()
}

pub fn path_within(root: &str, child: &str) -> bool {
    let root_path = fs::canonicalize(root).unwrap_or_else(|_| PathBuf::from(root));
    let child_path = fs::canonicalize(child).unwrap_or_else(|_| PathBuf::from(child));
    child_path == root_path || child_path.starts_with(&root_path)
}

fn copy_file_if_exists(src: &Path, dst: &Path, overwrite: bool) -> Result<(), String> {
    if !src.is_file() {
        return Ok(());
    }
    if !overwrite && dst.exists() {
        return Ok(());
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create '{}': {e}", parent.display()))?;
    }
    let bytes = fs::read(src).map_err(|e| format!("cannot read '{}': {e}", src.display()))?;
    fs::write(dst, bytes)
        .map_err(|e| format!("cannot write '{}': {e}", dst.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dst, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn copy_dir_flat(src: &Path, dst: &Path) -> Result<(), String> {
    if !src.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(dst).map_err(|e| format!("cannot create '{}': {e}", dst.display()))?;
    let entries = fs::read_dir(src).map_err(|e| format!("cannot read '{}': {e}", src.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        let target = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_flat(&path, &target)?;
        } else if file_type.is_file() {
            copy_file_if_exists(&path, &target, true)?;
        }
    }
    Ok(())
}

/// Create/refresh the per-agent private Pi state directory and return the paths
/// the sandbox launcher needs. Models/settings/extensions are copied from the
/// shared Pi config dir so the agent never needs access to the shared root.
pub fn prepare_agent(cfg: &Config, agent_name: &str, root: &str) -> Result<AgentSandbox, String> {
    let pi_dir = agent_pi_dir(cfg, agent_name);
    let home_dir = pi_dir.join("home");
    let tmp_dir = pi_dir.join("tmp");
    for dir in [
        &pi_dir,
        &home_dir,
        &tmp_dir,
        &pi_dir.join("sessions"),
        &pi_dir.join("extensions"),
        &pi_dir.join(".config"),
        &pi_dir.join(".cache"),
        &pi_dir.join(".local/state"),
        &pi_dir.join(".local/share"),
    ] {
        fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create agent state '{}': {e}", dir.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
        }
    }
    let shared = &cfg.pi_agent_dir;
    copy_file_if_exists(&shared.join("models.json"), &pi_dir.join("models.json"), true)?;
    copy_file_if_exists(&shared.join("settings.json"), &pi_dir.join("settings.json"), false)?;
    copy_dir_flat(&shared.join("extensions"), &pi_dir.join("extensions"))?;

    let upload = upload_dir(cfg, agent_name);
    fs::create_dir_all(&upload).map_err(|e| {
        format!(
            "cannot create upload directory '{}': {e}",
            upload.display()
        )
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&upload, fs::Permissions::from_mode(0o700));
    }

    Ok(AgentSandbox {
        root: root.to_string(),
        pi_dir: pi_dir.to_string_lossy().to_string(),
        home_dir: home_dir.to_string_lossy().to_string(),
        tmp_dir: tmp_dir.to_string_lossy().to_string(),
        skill_dir: agent_runtime_dir(&cfg.agent_skills_dir, agent_name)
            .to_string_lossy()
            .to_string(),
        upload_dir: upload.to_string_lossy().to_string(),
        enabled: cfg.sandbox_enabled,
    })
}

impl AgentSandbox {
    /// Environment variables consumed by the `pi` wrapper in the roost container.
    pub fn env_pairs(&self, agent_name: &str) -> Vec<(&'static str, String)> {
        vec![
            ("PI_CODING_AGENT_DIR", self.pi_dir.clone()),
            (
                "STORMO_AGENT_EXIT_FILE",
                format!("{}/pi-exit.json", self.pi_dir.trim_end_matches('/')),
            ),
            ("HOME", self.home_dir.clone()),
            ("TMPDIR", self.tmp_dir.clone()),
            ("XDG_CONFIG_HOME", format!("{}/.config", self.pi_dir)),
            ("XDG_CACHE_HOME", format!("{}/.cache", self.pi_dir)),
            ("XDG_STATE_HOME", format!("{}/.local/state", self.pi_dir)),
            ("XDG_DATA_HOME", format!("{}/.local/share", self.pi_dir)),
            ("STORMO_AGENT_NAME", agent_name.to_string()),
            (
                "STORMO_SANDBOX",
                if self.enabled { "1" } else { "0" }.to_string(),
            ),
            ("STORMO_SANDBOX_ROOT", self.root.clone()),
            ("STORMO_SANDBOX_AGENT_DIR", self.pi_dir.clone()),
            ("STORMO_SANDBOX_SKILL_DIR", self.skill_dir.clone()),
            ("STORMO_SANDBOX_UPLOAD_DIR", self.upload_dir.clone()),
        ]
    }
}

/// Keep every existing agent's private `models.json` in sync with the shared
/// provider configuration written by the app.
pub fn sync_models_to_agents(cfg: &Config, store: &Store) {
    let Ok(text) = fs::read_to_string(cfg.pi_agent_dir.join("models.json")) else {
        return;
    };
    for meta in store.chats.values() {
        let Some(name) = meta.agent_name.as_deref().filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        let dir = agent_pi_dir(cfg, name);
        if !dir.is_dir() {
            continue;
        }
        let tmp = dir.join("models.json.tmp");
        if fs::write(&tmp, &text).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
            }
            let _ = fs::rename(&tmp, dir.join("models.json"));
        }
    }
}

pub fn remove_agent_state(cfg: &Config, agent_name: &str) {
    let dir = agent_pi_dir(cfg, agent_name);
    if dir.exists() {
        let _ = fs::remove_dir_all(dir);
    }
}
