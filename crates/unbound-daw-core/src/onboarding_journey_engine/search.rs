use crate::onboarding_journey_engine::cheatsheet::{ShortcutCategory, ShortcutCheatEntry};

fn normalize_key_text(input: &str) -> String {
    let lowered = input.trim().to_ascii_lowercase();
    let mut normalized = lowered
        .replace('⌘', "cmd")
        .replace('⌥', "alt")
        .replace('⌃', "ctrl")
        .replace('⇧', "shift")
        .replace("command", "cmd")
        .replace("control", "ctrl")
        .replace("option", "alt")
        .replace("opt", "alt")
        .replace("return", "enter");
    normalized = normalized
        .replace(" + ", "+")
        .replace("+ ", "+")
        .replace(" +", "+");
    normalized.replace(' ', "+")
}

fn contains_subsequence(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let mut needle_chars = needle.chars();
    let Some(mut target) = needle_chars.next() else {
        return true;
    };
    for ch in haystack.chars() {
        if ch == target {
            match needle_chars.next() {
                Some(next) => target = next,
                None => return true,
            }
        }
    }
    false
}

fn match_score(entry: &ShortcutCheatEntry, raw_query: &str, norm_query: &str) -> Option<u8> {
    let title_lower = entry.action_title_zh.to_lowercase();
    let desc_lower = entry.description_zh.to_lowercase();
    let scope_lower = entry.context_scope_zh.to_lowercase();
    let win_lower = entry.key_combo_win_linux.to_lowercase();
    let mac_lower = entry.key_combo_macos.to_lowercase();
    let win_norm = normalize_key_text(&entry.key_combo_win_linux);
    let mac_norm = normalize_key_text(&entry.key_combo_macos);
    let query_lower = raw_query.to_lowercase();

    if win_norm == norm_query || mac_norm == norm_query {
        return Some(0);
    }
    if title_lower == query_lower {
        return Some(1);
    }
    if title_lower.starts_with(&query_lower)
        || win_norm.starts_with(norm_query)
        || mac_norm.starts_with(norm_query)
    {
        return Some(2);
    }
    if title_lower.contains(&query_lower) {
        return Some(3);
    }
    if win_lower.contains(&query_lower)
        || mac_lower.contains(&query_lower)
        || win_norm.contains(norm_query)
        || mac_norm.contains(norm_query)
    {
        return Some(4);
    }
    if desc_lower.contains(&query_lower) || scope_lower.contains(&query_lower) {
        return Some(5);
    }

    let tokens: Vec<&str> = query_lower
        .split_whitespace()
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.len() > 1 {
        let combined = format!(
            "{title_lower} {desc_lower} {scope_lower} {win_lower} {mac_lower} {win_norm} {mac_norm}"
        );
        if tokens.iter().all(|token| {
            let token_norm = normalize_key_text(token);
            combined.contains(token) || combined.contains(&token_norm)
        }) {
            return Some(6);
        }
    }

    if query_lower.chars().count() >= 2
        && (contains_subsequence(&title_lower, &query_lower)
            || contains_subsequence(&win_norm, norm_query)
            || contains_subsequence(&mac_norm, norm_query))
    {
        return Some(7);
    }

    None
}

#[must_use]
pub fn search_shortcut_cheatsheet<'a>(
    entries: &'a [ShortcutCheatEntry],
    category: Option<ShortcutCategory>,
    query_zh_or_key: &str,
) -> Vec<&'a ShortcutCheatEntry> {
    let trimmed = query_zh_or_key.trim();
    if trimmed.is_empty() {
        let mut results: Vec<&ShortcutCheatEntry> = entries
            .iter()
            .filter(|entry| category.is_none_or(|cat| entry.category == cat))
            .collect();
        results.sort_by(|left, right| {
            left.category
                .cmp(&right.category)
                .then_with(|| left.entry_id.cmp(&right.entry_id))
        });
        return results;
    }

    let norm_query = normalize_key_text(trimmed);
    let mut ranked: Vec<(u8, &ShortcutCheatEntry)> = entries
        .iter()
        .filter(|entry| category.is_none_or(|cat| entry.category == cat))
        .filter_map(|entry| match_score(entry, trimmed, &norm_query).map(|score| (score, entry)))
        .collect();

    ranked.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| left.1.category.cmp(&right.1.category))
            .then_with(|| left.1.entry_id.cmp(&right.1.entry_id))
    });

    ranked.into_iter().map(|(_, entry)| entry).collect()
}
