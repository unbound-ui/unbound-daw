use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const LEGACY_MISSING_CATALOG_ALLOWLIST: &[&str] = &["comping"];

fn views_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
}

fn collect_copy_files() -> Result<Vec<(String, PathBuf)>, String> {
    let dir = views_dir();
    let entries = fs::read_dir(&dir)
        .map_err(|err| format!("failed to read views dir {}: {err}", dir.display()))?;

    let mut files = Vec::new();
    for entry_res in entries {
        let entry = entry_res.map_err(|err| format!("failed to read dir entry: {err}"))?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let copy_path = path.join("copy.rs");
        if copy_path.is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            files.push((name, copy_path));
        }
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(files)
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn has_ascii_placeholder_token(text: &str, token: &str) -> bool {
    let bytes = text.as_bytes();
    let needle = token.as_bytes();
    if needle.is_empty() || bytes.len() < needle.len() {
        return false;
    }

    let mut start = 0usize;
    while let Some(offset) = text[start..].find(token) {
        let pos = start + offset;
        let before_ok = pos == 0 || !bytes[pos - 1].is_ascii_alphanumeric();
        let after_pos = pos + needle.len();
        let after_ok = after_pos >= bytes.len() || !bytes[after_pos].is_ascii_alphanumeric();
        if before_ok && after_ok {
            return true;
        }
        start = pos + needle.len();
    }
    false
}

fn is_allowlisted_missing_catalog(view_name: &str) -> bool {
    LEGACY_MISSING_CATALOG_ALLOWLIST.contains(&view_name)
}

#[test]
fn views_copy_files_are_present_and_non_empty() -> Result<(), String> {
    let files = collect_copy_files()?;
    if files.len() < 100 {
        return Err(format!(
            "expected at least 100 copy.rs files under views/, found {}",
            files.len()
        ));
    }

    let mut empty_views = Vec::new();
    for (view_name, path) in files {
        let content = fs::read_to_string(&path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        if content.trim().is_empty() {
            empty_views.push(view_name);
        }
    }

    if !empty_views.is_empty() {
        return Err(format!("empty copy.rs files detected: {empty_views:?}"));
    }
    Ok(())
}

#[test]
fn views_copy_catalog_exists_for_all_non_legacy_views() -> Result<(), String> {
    let files = collect_copy_files()?;
    let mut missing = Vec::new();
    let mut catalog_count = 0usize;
    let mut allowlisted_present = BTreeSet::new();

    for (view_name, path) in files {
        let content = fs::read_to_string(&path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        if content.contains("UI_COPY_CATALOG") {
            catalog_count += 1;
        } else if is_allowlisted_missing_catalog(&view_name) {
            allowlisted_present.insert(view_name);
            if !content.contains("pub const COPY_") {
                return Err(format!(
                    "legacy copy.rs without UI_COPY_CATALOG lacks COPY_ constants: {}",
                    path.display()
                ));
            }
        } else {
            missing.push(view_name);
        }
    }

    if catalog_count < 100 {
        return Err(format!(
            "expected at least 100 views with UI_COPY_CATALOG, found {catalog_count}"
        ));
    }
    if !missing.is_empty() {
        return Err(format!(
            "views missing UI_COPY_CATALOG (not in legacy allowlist): {missing:?}"
        ));
    }
    let _ = allowlisted_present;
    Ok(())
}

#[test]
fn views_copy_zh_purity_and_no_todo_tbd_placeholders() -> Result<(), String> {
    let files = collect_copy_files()?;
    let mut missing_cjk = Vec::new();
    let mut placeholder_hits = Vec::new();

    for (view_name, path) in files {
        let content = fs::read_to_string(&path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        if !contains_cjk(&content) {
            missing_cjk.push(view_name.clone());
        }
        if has_ascii_placeholder_token(&content, "TODO")
            || has_ascii_placeholder_token(&content, "TBD")
        {
            placeholder_hits.push(view_name);
        }
    }

    if !missing_cjk.is_empty() {
        return Err(format!(
            "copy.rs files lacking Chinese text: {missing_cjk:?}"
        ));
    }
    if !placeholder_hits.is_empty() {
        return Err(format!(
            "copy.rs files containing TODO/TBD placeholders: {placeholder_hits:?}"
        ));
    }
    Ok(())
}
