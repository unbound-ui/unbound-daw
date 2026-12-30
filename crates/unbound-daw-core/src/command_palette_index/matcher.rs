#[must_use]
pub fn score_palette_query(
    query: &str,
    title_zh: &str,
    category_zh: &str,
    pinyin_aliases: &[&str],
    shortcut_hint: &str,
    recent_rank: Option<usize>,
) -> Option<u32> {
    let trimmed = query.trim();
    let recent_bonus = recent_rank
        .map(|rank| 40_u32.saturating_sub((rank as u32).saturating_mul(2)))
        .unwrap_or(0);

    if trimmed.is_empty() {
        return Some(100 + recent_bonus);
    }

    let q_lower = trimmed.to_ascii_lowercase();
    let mut best: Option<u32> = None;

    if title_zh == trimmed {
        best = Some(1000);
    } else if title_zh.starts_with(trimmed) {
        best = Some(860);
    } else if title_zh.contains(trimmed) {
        best = Some(740);
    }

    for alias in pinyin_aliases {
        let alias_lower = alias.to_ascii_lowercase();
        let candidate = if alias_lower == q_lower {
            Some(920)
        } else if alias_lower.starts_with(&q_lower) {
            Some(820)
        } else if is_subsequence(&q_lower, &alias_lower) {
            Some(660)
        } else {
            None
        };
        if let Some(score) = candidate {
            best = Some(best.map_or(score, |prev| prev.max(score)));
        }
    }

    if category_zh.contains(trimmed) {
        let score = 520;
        best = Some(best.map_or(score, |prev| prev.max(score)));
    }

    if !shortcut_hint.is_empty() && shortcut_hint.to_ascii_lowercase().contains(&q_lower) {
        let score = 480;
        best = Some(best.map_or(score, |prev| prev.max(score)));
    }

    if best.is_none() && is_subsequence(trimmed, title_zh) {
        best = Some(580);
    }

    best.map(|score| score.saturating_add(recent_bonus))
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let mut needle_chars = needle.chars();
    let Some(mut current) = needle_chars.next() else {
        return true;
    };
    for ch in haystack.chars() {
        if ch == current {
            match needle_chars.next() {
                Some(next) => current = next,
                None => return true,
            }
        }
    }
    false
}
