use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SkillInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Absolute path inside the shared skill directory (same path in app and herdr containers).
    pub path: String,
}

/// Recursively scan a skills directory for portable `<skill>/SKILL.md` directories.
/// Follows the Agent Skills layout Pi discovers by default.
pub fn scan_skills(dir: &Path) -> Vec<SkillInfo> {
    let mut skills = Vec::new();
    scan_dir(dir, dir, 0, &mut skills);
    skills.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
    skills
}

fn scan_dir(root: &Path, dir: &Path, depth: usize, out: &mut Vec<SkillInfo>) {
    if depth > 6 || out.len() >= 200 {
        return;
    }
    let skill_file = dir.join("SKILL.md");
    if skill_file.is_file() {
        if let Some(info) = read_skill(root, dir, &skill_file) {
            if !out.iter().any(|s: &SkillInfo| s.id == info.id) {
                out.push(info);
            }
        }
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut children: Vec<PathBuf> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || name == "node_modules" {
                return None;
            }
            if path.is_dir() {
                Some(path)
            } else {
                None
            }
        })
        .collect();
    children.sort();
    for child in children {
        scan_dir(root, &child, depth + 1, out);
    }
}

/// Parse a SKILL.md file and return (name, description). Description is required
/// for Pi to load a skill; name falls back to the containing directory name.
pub fn parse_skill_file(file: &Path) -> Option<(String, String)> {
    let text = std::fs::read_to_string(file).ok()?;
    let meta = parse_frontmatter(&text)?;
    let parent = file.parent();
    let name = meta
        .get("name")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            parent
                .and_then(|d| d.file_name())
                .map(|s| s.to_string_lossy().to_string())
        })?;
    let description = meta
        .get("description")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())?;
    Some((name, description))
}

fn read_skill(root: &Path, dir: &Path, file: &Path) -> Option<SkillInfo> {
    let (name, description) = parse_skill_file(file)?;
    let rel = dir
        .strip_prefix(root)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|| name.clone());
    let id = if rel.is_empty() { name.clone() } else { rel };
    Some(SkillInfo {
        id,
        name: name.chars().take(64).collect(),
        description: description.chars().take(1024).collect(),
        path: dir.to_string_lossy().to_string(),
    })
}

/// Small frontmatter parser supporting scalar values, quoted values, and
/// simple folded/literal block scalars used by SKILL.md files.
fn parse_frontmatter(text: &str) -> Option<HashMap<String, String>> {
    let mut lines = text.lines();
    let first = lines.next()?.trim_start_matches('\u{feff}').trim();
    if first != "---" {
        return None;
    }
    let mut front = Vec::new();
    let mut closed = false;
    for line in lines.by_ref() {
        if line.trim() == "---" {
            closed = true;
            break;
        }
        front.push(line);
    }
    if !closed {
        return None;
    }
    let mut map = HashMap::new();
    let mut current: Option<(String, String)> = None; // (key, block style or "")
    let flush = |current: &mut Option<(String, String)>, map: &mut HashMap<String, String>, lines: &mut Vec<String>| {
        if let Some((key, style)) = current.take() {
            let value = if style == ">" {
                lines.join(" ").trim().to_string()
            } else if style == "|" {
                lines.join("\n").trim_end().to_string()
            } else if lines.is_empty() {
                style.trim().to_string()
            } else {
                lines.join(" ").trim().to_string()
            };
            map.insert(key, value);
        }
        lines.clear();
    };
    let mut block_lines: Vec<String> = Vec::new();
    for line in front {
        let is_indented = line.starts_with(' ') || line.starts_with('\t');
        if is_indented {
            if let Some((_, style)) = &current {
                if style == ">" || style == "|" {
                    block_lines.push(line.trim().to_string());
                    continue;
                }
            }
            // Continuation line for a plain scalar.
            if let Some((key, existing)) = current.take() {
                let extra = line.trim();
                let joined = if existing.is_empty() {
                    extra.to_string()
                } else {
                    format!("{existing} {extra}")
                };
                current = Some((key, joined));
            }
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        flush(&mut current, &mut map, &mut block_lines);
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim().to_string();
            let raw_value = value.trim();
            if raw_value == ">" || raw_value == "|" {
                current = Some((key, raw_value.to_string()));
            } else {
                current = Some((key, unquote_yaml(raw_value)));
            }
        }
    }
    flush(&mut current, &mut map, &mut block_lines);
    Some(map)
}

fn unquote_yaml(value: &str) -> String {
    let v = value.trim();
    if v.len() >= 2 {
        let bytes = v.as_bytes();
        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            let inner = &v[1..v.len() - 1];
            return inner
                .replace("\\\"", "\"")
                .replace("\\'", "'")
                .replace("\\\\", "\\");
        }
    }
    v.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_frontmatter_fields() {
        let text = "---\nname: demo-skill\ndescription: \"Use this: when testing\"\n---\n\n# Body\n";
        let meta = parse_frontmatter(text).unwrap();
        assert_eq!(meta.get("name").unwrap(), "demo-skill");
        assert_eq!(meta.get("description").unwrap(), "Use this: when testing");
    }

    #[test]
    fn parses_block_description() {
        let text = "---\nname: block\ndescription: >\n  First line\n  second line\n---\n";
        let meta = parse_frontmatter(text).unwrap();
        assert_eq!(meta.get("description").unwrap(), "First line second line");
    }
}
