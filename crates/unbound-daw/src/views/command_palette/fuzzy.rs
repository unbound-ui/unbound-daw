use crate::views::command_palette::types::{
    CommandEntry, CommandScopeFilter, FuzzyMatchResult, MatchSpan,
};

const SCORE_EXACT_TITLE: i32 = 1_200;
const SCORE_PREFIX_TITLE: i32 = 950;
const SCORE_SUBSTRING_TITLE: i32 = 720;
const SCORE_SUBSEQ_BASE: i32 = 420;
const SCORE_CONSECUTIVE_BONUS: i32 = 32;
const SCORE_BOUNDARY_BONUS: i32 = 44;
const SCORE_START_BONUS: i32 = 55;
const SCORE_GAP_PENALTY: i32 = 4;
const SCORE_SUBTITLE_WEIGHT_DIV: i32 = 2;
const SCORE_KEYWORD_WEIGHT_DIV: i32 = 2;
const MRU_MAX_BONUS: i32 = 240;
const MRU_STEP_DECAY: i32 = 16;

pub fn parse_scoped_query(raw: &str) -> (Option<CommandScopeFilter>, &str) {
    let trimmed = raw.trim_start();
    if let Some(rest) = trimmed.strip_prefix('>') {
        return (Some(CommandScopeFilter::CommandsOnly), rest.trim());
    }
    if let Some(rest) = trimmed.strip_prefix('@') {
        return (Some(CommandScopeFilter::TracksOnly), rest.trim());
    }
    if let Some(rest) = trimmed.strip_prefix('#') {
        return (Some(CommandScopeFilter::PresetsOnly), rest.trim());
    }
    (None, trimmed.trim())
}

pub fn mru_bonus(mru_rank: Option<usize>) -> i32 {
    match mru_rank {
        Some(rank) => {
            let decay = i32::try_from(rank)
                .unwrap_or(i32::MAX / MRU_STEP_DECAY)
                .saturating_mul(MRU_STEP_DECAY);
            (MRU_MAX_BONUS - decay).max(20)
        }
        None => 0,
    }
}

pub fn score_command(
    entry: &CommandEntry,
    query_term: &str,
    mru_rank: Option<usize>,
) -> Option<FuzzyMatchResult> {
    let trimmed = query_term.trim();
    if trimmed.is_empty() {
        return Some(FuzzyMatchResult {
            score: mru_bonus(mru_rank) + if entry.recommended { 80 } else { 0 },
            matched_spans: Vec::new(),
            matched_in_title: false,
        });
    }

    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.is_empty() {
        return Some(FuzzyMatchResult {
            score: mru_bonus(mru_rank),
            matched_spans: Vec::new(),
            matched_in_title: false,
        });
    }

    for &token in &tokens {
        let token_matches_anywhere = fast_subsequence_exists(&entry.title, token)
            || fast_subsequence_exists(&entry.subtitle, token)
            || entry
                .keywords
                .iter()
                .any(|kw| fast_subsequence_exists(kw, token));
        if !token_matches_anywhere {
            return None;
        }
    }

    let mut total_score: i32 = 0;
    let mut title_spans: Vec<MatchSpan> = Vec::new();
    let mut matched_in_title = false;

    for token in tokens {
        let title_hit = fuzzy_match_text(&entry.title, token);
        let subtitle_hit = fuzzy_match_text(&entry.subtitle, token);
        let keyword_hit = entry
            .keywords
            .iter()
            .filter_map(|kw| fuzzy_match_text(kw, token))
            .max_by_key(|m| m.score);

        let title_score = title_hit.as_ref().map(|m| m.score);
        let subtitle_score = subtitle_hit
            .as_ref()
            .map(|m| m.score / SCORE_SUBTITLE_WEIGHT_DIV);
        let keyword_score = keyword_hit
            .as_ref()
            .map(|m| (m.score * 3) / (SCORE_KEYWORD_WEIGHT_DIV * 2));

        let best = [title_score, subtitle_score, keyword_score]
            .into_iter()
            .flatten()
            .max()?;

        if let Some(hit) = title_hit {
            matched_in_title = true;
            title_spans.extend(hit.matched_spans);
        }

        total_score = total_score.saturating_add(best);
    }

    total_score = total_score.saturating_add(mru_bonus(mru_rank));
    if entry.recommended {
        total_score = total_score.saturating_add(24);
    }

    Some(FuzzyMatchResult {
        score: total_score,
        matched_spans: merge_spans(title_spans),
        matched_in_title,
    })
}

#[inline]
fn fold_char(ch: char) -> char {
    if ch.is_ascii() {
        ch.to_ascii_lowercase()
    } else {
        ch.to_lowercase().next().unwrap_or(ch)
    }
}

fn fast_subsequence_exists(haystack: &str, needle: &str) -> bool {
    let mut needle_iter = needle.chars().map(fold_char);
    let Some(mut target) = needle_iter.next() else {
        return false;
    };
    for ch in haystack.chars() {
        if fold_char(ch) == target {
            match needle_iter.next() {
                Some(next) => target = next,
                None => return true,
            }
        }
    }
    false
}

pub fn fuzzy_match_text(haystack: &str, needle: &str) -> Option<FuzzyMatchResult> {
    if needle.is_empty() || haystack.is_empty() || !fast_subsequence_exists(haystack, needle) {
        return None;
    }

    let hay_chars: Vec<(usize, usize, char, char)> = haystack
        .char_indices()
        .map(|(byte_idx, ch)| (byte_idx, byte_idx + ch.len_utf8(), ch, fold_char(ch)))
        .collect();
    let needle_chars: Vec<char> = needle.chars().map(fold_char).collect();

    if needle_chars.len() > hay_chars.len() {
        return None;
    }

    if let Some(start_idx) = find_contiguous_match(&hay_chars, &needle_chars) {
        let end_idx = start_idx + needle_chars.len() - 1;
        let span = MatchSpan {
            start: hay_chars[start_idx].0,
            end: hay_chars[end_idx].1,
        };
        let mut score = if start_idx == 0 && needle_chars.len() == hay_chars.len() {
            SCORE_EXACT_TITLE
        } else if start_idx == 0 {
            SCORE_PREFIX_TITLE
        } else {
            SCORE_SUBSTRING_TITLE
        };
        if start_idx > 0 && is_word_boundary(hay_chars[start_idx - 1].2, hay_chars[start_idx].2) {
            score += SCORE_BOUNDARY_BONUS;
        }
        let len_penalty = i32::try_from(hay_chars.len().saturating_sub(needle_chars.len()))
            .unwrap_or(0)
            .min(120);
        score -= len_penalty;

        return Some(FuzzyMatchResult {
            score: score.max(1),
            matched_spans: vec![span],
            matched_in_title: true,
        });
    }

    match_subsequence(&hay_chars, &needle_chars)
}

fn find_contiguous_match(hay: &[(usize, usize, char, char)], needle: &[char]) -> Option<usize> {
    let n = needle.len();
    if n == 0 || n > hay.len() {
        return None;
    }
    let last_start = hay.len() - n;
    for start in 0..=last_start {
        let mut matched = true;
        for offset in 0..n {
            if hay[start + offset].3 != needle[offset] {
                matched = false;
                break;
            }
        }
        if matched {
            return Some(start);
        }
    }
    None
}

fn match_subsequence(
    hay: &[(usize, usize, char, char)],
    needle: &[char],
) -> Option<FuzzyMatchResult> {
    let mut positions: Vec<usize> = Vec::with_capacity(needle.len());
    let mut h_idx = 0usize;

    for &target in needle {
        let mut best_pos: Option<usize> = None;
        let mut scan = h_idx;
        while scan < hay.len() {
            if hay[scan].3 == target {
                if best_pos.is_none() {
                    best_pos = Some(scan);
                }
                let is_boundary = scan == 0 || is_word_boundary(hay[scan - 1].2, hay[scan].2);
                if is_boundary {
                    best_pos = Some(scan);
                    break;
                }
            }
            scan += 1;
        }
        let chosen = best_pos?;
        positions.push(chosen);
        h_idx = chosen + 1;
    }

    let mut score = SCORE_SUBSEQ_BASE;
    let mut prev_pos: Option<usize> = None;
    let mut spans: Vec<MatchSpan> = Vec::with_capacity(positions.len());

    for &pos in &positions {
        if pos == 0 {
            score += SCORE_START_BONUS;
        } else if is_word_boundary(hay[pos - 1].2, hay[pos].2) {
            score += SCORE_BOUNDARY_BONUS;
        }

        if let Some(prev) = prev_pos {
            if pos == prev + 1 {
                score += SCORE_CONSECUTIVE_BONUS;
            } else {
                let gap = i32::try_from(pos - prev - 1).unwrap_or(16).min(32);
                score -= gap * SCORE_GAP_PENALTY;
            }
        }
        prev_pos = Some(pos);
        spans.push(MatchSpan {
            start: hay[pos].0,
            end: hay[pos].1,
        });
    }

    let extra_len = i32::try_from(hay.len().saturating_sub(needle.len()))
        .unwrap_or(0)
        .min(100);
    score -= extra_len;

    Some(FuzzyMatchResult {
        score: score.max(1),
        matched_spans: merge_spans(spans),
        matched_in_title: true,
    })
}

fn is_word_boundary(prev: char, curr: char) -> bool {
    if matches!(
        prev,
        ' ' | '-' | '_' | '/' | ':' | '：' | '·' | '（' | '(' | '+'
    ) {
        return true;
    }
    prev.is_lowercase() && curr.is_uppercase()
}

pub fn merge_spans(mut spans: Vec<MatchSpan>) -> Vec<MatchSpan> {
    if spans.len() <= 1 {
        return spans;
    }
    spans.sort_by_key(|s| (s.start, s.end));
    let mut merged: Vec<MatchSpan> = Vec::with_capacity(spans.len());
    for span in spans {
        if span.start >= span.end {
            continue;
        }
        if let Some(last) = merged.last_mut()
            && span.start <= last.end
        {
            last.end = last.end.max(span.end);
            continue;
        }
        merged.push(span);
    }
    merged
}

pub fn split_title_by_spans<'a>(title: &'a str, spans: &[MatchSpan]) -> Vec<(&'a str, bool)> {
    if title.is_empty() {
        return Vec::new();
    }
    if spans.is_empty() {
        return vec![(title, false)];
    }

    let mut segments: Vec<(&'a str, bool)> = Vec::new();
    let mut cursor = 0usize;

    for span in spans {
        let start = span.start.min(title.len());
        let end = span.end.min(title.len());
        if start >= end
            || start < cursor
            || !title.is_char_boundary(start)
            || !title.is_char_boundary(end)
        {
            continue;
        }
        if cursor < start {
            segments.push((&title[cursor..start], false));
        }
        segments.push((&title[start..end], true));
        cursor = end;
    }

    if cursor < title.len() {
        segments.push((&title[cursor..], false));
    }

    if segments.is_empty() {
        segments.push((title, false));
    }
    segments
}
