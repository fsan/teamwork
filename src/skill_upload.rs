use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use serde::Serialize;

use crate::skills::{parse_skill_file, SkillInfo};

const MAX_ARCHIVE_BYTES: usize = 20 * 1024 * 1024;
const MAX_EXTRACTED_BYTES: u64 = 80 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 4000;

pub const SKILL_TEMPLATE: &str = r#"---
name: my-skill
description: Replace this with what the skill does and when the model should use it. Be specific about trigger tasks so Pi knows when to load it.
---

# My skill

Explain the workflow the agent should follow when this skill is relevant.

## Instructions

1. Describe the first concrete step.
2. Add any constraints, checks, or conventions.
3. Explain what the result should look like.

## Bundled files

Keep supporting scripts, references, or assets in this folder and refer to them with paths
relative to this skill directory, for example `scripts/example.sh`.
"#;

pub const TEMPLATE_SCRIPT: &str = "#!/bin/sh\necho \"Replace this with your skill helper script\"\n";

#[derive(Debug, Clone, Serialize)]
pub struct UploadedSkill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub path: String,
    pub saved: bool,
}

pub fn build_template_zip() -> Result<Vec<u8>, String> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer
            .start_file("my-skill/SKILL.md", options)
            .map_err(|e| format!("failed to build template: {e}"))?;
        writer
            .write_all(SKILL_TEMPLATE.as_bytes())
            .map_err(|e| format!("failed to build template: {e}"))?;
        let script_options = options.unix_permissions(0o755);
        writer
            .start_file("my-skill/scripts/example.sh", script_options)
            .map_err(|e| format!("failed to build template: {e}"))?;
        writer
            .write_all(TEMPLATE_SCRIPT.as_bytes())
            .map_err(|e| format!("failed to build template: {e}"))?;
        writer
            .finish()
            .map_err(|e| format!("failed to build template: {e}"))?;
    }
    Ok(cursor.into_inner())
}

/// Create or update a single library skill from JSON API input. Returns the
/// installed skill descriptor; `overwrite` is required to replace an existing
/// skill folder's SKILL.md (supporting files in the folder are preserved).
pub fn create_library_skill(
    library_dir: &Path,
    raw_name: &str,
    description: &str,
    content: Option<&str>,
    overwrite: bool,
) -> Result<SkillInfo, String> {
    let name: String = raw_name
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(64)
        .collect();
    if name.is_empty() {
        return Err("skill name is required".into());
    }
    let description: String = description
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(1024)
        .collect();
    if description.is_empty() {
        return Err("skill description is required".into());
    }
    let folder = sanitize_folder(&name);
    if folder.is_empty() {
        return Err("skill name is empty after sanitization".into());
    }
    let dest = library_dir.join(&folder);
    if dest.exists() && !overwrite {
        return Err(format!(
            "skill '{folder}' already exists; pass \"overwrite\": true to update it"
        ));
    }
    let body = content.unwrap_or("");
    if body.len() > 1024 * 1024 {
        return Err("skill content is larger than 1 MB".into());
    }
    let markdown = if body.trim_start().starts_with("---") {
        // Caller supplied complete frontmatter; require it to remain valid.
        body.to_string()
    } else {
        let default_body = format!("# {name}\n\n{description}\n");
        let body = if body.trim().is_empty() { default_body.as_str() } else { body };
        format!(
            "---\nname: {}\ndescription: {}\n---\n\n{}\n",
            serde_json::to_string(&name).unwrap_or_else(|_| format!("\"{}\"", name)),
            serde_json::to_string(&description)
                .unwrap_or_else(|_| format!("\"{}\"", description)),
            body.trim_start_matches('\n').trim_end()
        )
    };
    fs::create_dir_all(&dest).map_err(|e| format!("cannot create skill folder: {e}"))?;
    let skill_file = dest.join("SKILL.md");
    if overwrite {
        // Keep existing supporting files, replace only SKILL.md atomically.
        let tmp = dest.join("SKILL.md.tmp");
        fs::write(&tmp, markdown.as_bytes())
            .map_err(|e| format!("cannot write skill file: {e}"))?;
        fs::rename(&tmp, &skill_file).map_err(|e| format!("cannot install skill file: {e}"))?;
    } else {
        fs::write(&skill_file, markdown.as_bytes())
            .map_err(|e| format!("cannot write skill file: {e}"))?;
    }
    let (installed_name, installed_desc) = parse_skill_file(&skill_file)
        .ok_or_else(|| "installed skill is missing valid SKILL.md frontmatter".to_string())?;
    Ok(SkillInfo {
        id: folder,
        name: installed_name.chars().take(64).collect(),
        description: installed_desc.chars().take(1024).collect(),
        path: dest.to_string_lossy().to_string(),
    })
}

pub fn store_uploaded_skills(
    library_dir: &Path,
    session_dir: &Path,
    bytes: &[u8],
    filename: &str,
    save: bool,
) -> Result<Vec<UploadedSkill>, String> {
    if bytes.is_empty() {
        return Err("uploaded archive is empty".into());
    }
    if bytes.len() > MAX_ARCHIVE_BYTES {
        return Err("skill archive is larger than 20 MB".into());
    }
    fs::create_dir_all(library_dir).map_err(|e| format!("cannot create skills library dir: {e}"))?;
    fs::create_dir_all(session_dir).map_err(|e| format!("cannot create session skills dir: {e}"))?;
    let staging = std::env::temp_dir().join(format!(
        "stormo-skill-upload-{}",
        uuid::Uuid::new_v4().simple()
    ));
    fs::create_dir_all(&staging).map_err(|e| format!("cannot create staging dir: {e}"))?;
    let result = (|| -> Result<Vec<UploadedSkill>, String> {
        extract_archive(bytes, filename, &staging)?;
        let mut skill_dirs = Vec::new();
        collect_skill_dirs(&staging, 0, &mut skill_dirs);
        if skill_dirs.is_empty() {
            return Err("no SKILL.md found in archive. Include a folder (for example my-skill/SKILL.md) or SKILL.md at the root.".into());
        }
        skill_dirs.sort();
        let skill_root_set: HashSet<PathBuf> = skill_dirs.iter().cloned().collect();
        let mut plans: Vec<(PathBuf, String, String, String)> = Vec::new();
        let mut used_folders: HashSet<String> = HashSet::new();
        for dir in skill_dirs {
            let file = dir.join("SKILL.md");
            let (name, description) = parse_skill_file(&file).ok_or_else(|| {
                format!(
                    "{} is missing valid frontmatter (required: name and description)",
                    file.display()
                )
            })?;
            let raw_folder = if dir == staging {
                name.clone()
            } else {
                dir.file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| name.clone())
            };
            let folder = sanitize_folder(&raw_folder);
            if folder.is_empty() {
                return Err("skill folder name is empty after sanitization".into());
            }
            if !used_folders.insert(folder.clone()) {
                return Err(format!(
                    "archive contains multiple skills with the same folder name '{folder}'"
                ));
            }
            plans.push((dir, folder, name, description));
        }

        // Preserve non-skill sibling folders/files from each skill bundle
        // (for example `gsq/` used via `../gsq` by several skills). Without
        // this, uploads keep only directories that contain SKILL.md.
        let mut support_roots: Vec<PathBuf> = Vec::new();
        for (src, ..) in &plans {
            if src == &staging {
                continue;
            }
            if let Some(parent) = src.parent() {
                if parent.starts_with(&staging) {
                    support_roots.push(parent.to_path_buf());
                }
            }
        }
        support_roots.sort();
        support_roots.dedup();
        let mut support_paths: Vec<PathBuf> = Vec::new();
        let mut seen_support: HashSet<String> = HashSet::new();
        for root in support_roots {
            let entries = match fs::read_dir(&root) {
                Ok(e) => e,
                Err(_) => continue,
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') || name == "__MACOSX" || name == "node_modules" {
                    continue;
                }
                let path = entry.path();
                if skill_root_set.contains(&path)
                    || skill_root_set.iter().any(|skill| skill.starts_with(&path))
                {
                    continue;
                }
                if seen_support.insert(name) {
                    support_paths.push(path);
                }
            }
        }
        support_paths.sort();

        let planned_folders: HashSet<String> =
            plans.iter().map(|(_, folder, ..)| folder.clone()).collect();
        let upload_id = if save {
            String::new()
        } else {
            uuid::Uuid::new_v4().simple().to_string()[..12].to_string()
        };
        let mut uploaded = Vec::new();
        for (src, folder, name, description) in plans {
            let (dest, id) = if save {
                (library_dir.join(&folder), folder.clone())
            } else {
                (
                    session_dir.join(&upload_id).join(&folder),
                    format!("{upload_id}/{folder}"),
                )
            };
            if dest.exists() {
                if save {
                    fs::remove_dir_all(&dest)
                        .map_err(|e| format!("cannot replace existing skill '{folder}': {e}"))?;
                } else {
                    return Err(format!("session skill path already exists: {}", dest.display()));
                }
            }
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("cannot create skill destination: {e}"))?;
            }
            copy_dir_all(&src, &dest)?;
            uploaded.push(UploadedSkill {
                id,
                name,
                description,
                path: dest.to_string_lossy().to_string(),
                saved: save,
            });
        }
        let support_dest_root = if save {
            library_dir.to_path_buf()
        } else {
            session_dir.join(&upload_id)
        };
        for support in support_paths {
            let Some(name) = support.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            // In the shared library, never overwrite or delete an existing
            // top-level entry (or race with a symlink) just because an archive
            // labels it as a support file. Session uploads live in a fresh
            // per-upload directory and cannot collide with library entries.
            let dest = support_dest_root.join(name);
            if save {
                let top_level = library_dir.join(name);
                if planned_folders.contains(name)
                    || fs::symlink_metadata(&top_level).is_ok()
                    || fs::symlink_metadata(&dest).is_ok()
                {
                    continue;
                }
            } else if fs::symlink_metadata(&dest).is_ok() {
                return Err(format!("support path already exists: {}", dest.display()));
            }
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("cannot create support destination: {e}"))?;
            }
            if support.is_dir() {
                copy_dir_all(&support, &dest)?;
            } else if support.is_file() {
                fs::copy(&support, &dest)
                    .map_err(|e| format!("cannot copy support file '{}': {e}", support.display()))?;
                #[cfg(unix)]
                if let Ok(meta) = fs::metadata(&support) {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&dest, fs::Permissions::from_mode(meta.permissions().mode() & 0o777));
                }
            }
        }
        Ok(uploaded)
    })();
    let _ = fs::remove_dir_all(&staging);
    result
}

fn extract_archive(bytes: &[u8], filename: &str, dest: &Path) -> Result<(), String> {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".zip") || bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
        return extract_zip(bytes, dest);
    }
    if lower.ends_with(".tar.gz")
        || lower.ends_with(".tgz")
        || (bytes.len() > 2 && bytes[0] == 0x1f && bytes[1] == 0x8b)
    {
        let decoder = GzDecoder::new(Cursor::new(bytes));
        return extract_tar(decoder, dest);
    }
    if lower.ends_with(".tar") {
        return extract_tar(Cursor::new(bytes), dest);
    }
    // Fall back to tar for extensionless tar archives.
    extract_tar(Cursor::new(bytes), dest)
}

fn extract_zip(bytes: &[u8], dest: &Path) -> Result<(), String> {
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("invalid zip archive: {e}"))?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err("archive contains too many entries".into());
    }
    let mut total = 0u64;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("cannot read zip entry: {e}"))?;
        let Some(rel) = entry.enclosed_name() else {
            return Err("archive contains an unsafe path (path traversal)".into());
        };
        validate_relative_path(&rel)?;
        let out = dest.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(|e| format!("cannot create directory: {e}"))?;
            continue;
        }
        total = total.saturating_add(entry.size());
        if total > MAX_EXTRACTED_BYTES {
            return Err("archive expands to more than 80 MB".into());
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("cannot create directory: {e}"))?;
        }
        let mut file = File::create(&out).map_err(|e| format!("cannot write extracted file: {e}"))?;
        io::copy(&mut entry, &mut file).map_err(|e| format!("cannot extract file: {e}"))?;
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&out, fs::Permissions::from_mode(mode & 0o777));
        }
    }
    Ok(())
}

fn extract_tar<R: Read>(reader: R, dest: &Path) -> Result<(), String> {
    let mut archive = tar::Archive::new(reader);
    let entries = archive
        .entries()
        .map_err(|e| format!("invalid tar archive: {e}"))?;
    let mut count = 0usize;
    let mut total = 0u64;
    for entry in entries {
        count += 1;
        if count > MAX_ARCHIVE_ENTRIES {
            return Err("archive contains too many entries".into());
        }
        let mut entry = entry.map_err(|e| format!("cannot read tar entry: {e}"))?;
        let path = entry
            .path()
            .map_err(|e| format!("invalid tar entry path: {e}"))?
            .to_path_buf();
        validate_relative_path(&path)?;
        let entry_type = entry.header().entry_type();
        if entry_type.is_symlink() || entry_type.is_hard_link() {
            continue;
        }
        let out = dest.join(&path);
        if entry_type.is_dir() {
            fs::create_dir_all(&out).map_err(|e| format!("cannot create directory: {e}"))?;
            continue;
        }
        if !entry_type.is_file() {
            continue;
        }
        total = total.saturating_add(entry.size());
        if total > MAX_EXTRACTED_BYTES {
            return Err("archive expands to more than 80 MB".into());
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("cannot create directory: {e}"))?;
        }
        let mut file = File::create(&out).map_err(|e| format!("cannot write extracted file: {e}"))?;
        io::copy(&mut entry, &mut file).map_err(|e| format!("cannot extract file: {e}"))?;
        #[cfg(unix)]
        if let Ok(mode) = entry.header().mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&out, fs::Permissions::from_mode(mode & 0o777));
        }
    }
    Ok(())
}

fn validate_relative_path(path: &Path) -> Result<(), String> {
    if path.is_absolute() {
        return Err("archive contains an absolute path".into());
    }
    if path.components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err("archive contains an unsafe path (path traversal)".into());
    }
    Ok(())
}

fn collect_skill_dirs(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 5 || out.len() >= 50 {
        return;
    }
    if dir.join("SKILL.md").is_file() {
        out.push(dir.to_path_buf());
        return;
    }
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut children: Vec<PathBuf> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name == "__MACOSX" || name == "node_modules" {
                return None;
            }
            let path = entry.path();
            if path.is_dir() {
                Some(path)
            } else {
                None
            }
        })
        .collect();
    children.sort();
    for child in children {
        collect_skill_dirs(&child, depth + 1, out);
    }
}

fn sanitize_folder(raw: &str) -> String {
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
    let trimmed = out.trim_matches('-').to_string();
    trimmed.chars().take(64).collect()
}

fn copy_dir_all(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("cannot create '{}': {e}", dst.display()))?;
    let entries = fs::read_dir(src).map_err(|e| format!("cannot read '{}': {e}", src.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("cannot read archive entry: {e}"))?;
        let file_type = entry
            .file_type()
            .map_err(|e| format!("cannot stat extracted file: {e}"))?;
        if file_type.is_symlink() {
            continue;
        }
        let target = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_all(&entry.path(), &target)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), &target).map_err(|e| {
                format!(
                    "cannot copy '{}' to '{}': {e}",
                    entry.path().display(),
                    target.display()
                )
            })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_folder_names() {
        assert_eq!(sanitize_folder("My_Skill!"), "my-skill");
        assert_eq!(sanitize_folder("  --Hello  World-- "), "hello-world");
    }

    #[test]
    fn builds_template_zip() {
        let bytes = build_template_zip().unwrap();
        assert!(bytes.starts_with(b"PK"));
    }

    #[test]
    fn upload_preserves_shared_support_directories_for_skills() {
        let root = std::env::temp_dir().join(format!(
            "stormo-skill-bundle-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let library = root.join("library");
        let session = root.join("session");
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            let files = [
                ("alpha/SKILL.md", "---\nname: alpha\ndescription: Alpha skill\n---\n\n# Alpha\n"),
                ("beta/SKILL.md", "---\nname: beta\ndescription: Beta skill\n---\n\n# Beta\n"),
                ("gsq/scripts/gsq", "#!/bin/sh\necho gsq\n"),
            ];
            for (path, contents) in files {
                let opts = if path.starts_with("gsq/scripts/") {
                    options.unix_permissions(0o755)
                } else {
                    options
                };
                writer.start_file(path, opts).unwrap();
                writer.write_all(contents.as_bytes()).unwrap();
            }
            writer.finish().unwrap();
        }
        let bytes = cursor.into_inner();
        let uploaded = store_uploaded_skills(&library, &session, &bytes, "bundle.zip", true).unwrap();
        assert_eq!(uploaded.len(), 2);
        assert!(library.join("gsq/scripts/gsq").is_file());
        assert!(library.join("gsq/scripts/gsq").metadata().unwrap().permissions().readonly() == false);

        let scanned = crate::skills::scan_skills(&library);
        let ids: Vec<&str> = scanned.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["alpha", "beta"]);

        let alpha = scanned.iter().find(|s| s.id == "alpha").unwrap();
        let mut prepared = crate::skill_tools::PreparedAgentSkills::prepare(
            &root.join("runtime"),
            "agent-alpha",
            std::slice::from_ref(alpha),
            &["alpha".to_string()],
        )
        .unwrap();
        let runtime = root.join("runtime/agent-alpha");
        assert!(runtime.join("alpha/SKILL.md").is_file());
        assert!(runtime.join("gsq/scripts/gsq").is_file());
        assert!(!runtime.join("beta").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_ne!(
                fs::metadata(runtime.join("gsq/scripts/gsq"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o111,
                0
            );
        }
        prepared.disarm();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn upload_does_not_overwrite_existing_library_support_entries() {
        let root = std::env::temp_dir().join(format!(
            "stormo-skill-support-safety-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let library = root.join("library");
        let session = root.join("session");
        fs::create_dir_all(library.join("victim")).unwrap();
        fs::write(library.join("victim/keep.txt"), "keep").unwrap();
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for (path, contents) in [
                ("bundle/alpha/SKILL.md", "---\nname: alpha\ndescription: Alpha skill\n---\n\n# Alpha\n"),
                ("bundle/victim/pwn.txt", "owned"),
            ] {
                writer.start_file(path, options).unwrap();
                writer.write_all(contents.as_bytes()).unwrap();
            }
            writer.finish().unwrap();
        }
        let bytes = cursor.into_inner();
        store_uploaded_skills(&library, &session, &bytes, "bundle.zip", true).unwrap();
        assert_eq!(fs::read_to_string(library.join("victim/keep.txt")).unwrap(), "keep");
        assert!(!library.join("victim/pwn.txt").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn creates_library_skill() {
        let dir = std::env::temp_dir().join(format!(
            "stormo-skill-create-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let created = create_library_skill(
            &dir,
            "My Demo Skill",
            "Does useful demo things",
            Some("# Demo\n\nSteps here"),
            false,
        )
        .unwrap();
        assert_eq!(created.id, "my-demo-skill");
        assert!(create_library_skill(&dir, "My Demo Skill", "desc", None, false).is_err());
        let updated = create_library_skill(
            &dir,
            "My Demo Skill",
            "Updated description",
            None,
            true,
        )
        .unwrap();
        assert_eq!(updated.description, "Updated description");
        let _ = fs::remove_dir_all(&dir);
    }
}
