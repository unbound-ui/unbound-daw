use crate::views::command_palette::types::{HighlightSpan, SearchPrefix};

pub fn parse_prefix(raw: &str) -> (SearchPrefix, &str) {
    let trimmed = raw.trim_start();
    if let Some(rest) = trimmed.strip_prefix('>') {
        (SearchPrefix::CommandOnly, rest.trim())
    } else if let Some(rest) = trimmed.strip_prefix('@') {
        (SearchPrefix::TrackOnly, rest.trim())
    } else if let Some(rest) = trimmed.strip_prefix('#') {
        (SearchPrefix::PresetOnly, rest.trim())
    } else {
        (SearchPrefix::All, trimmed.trim())
    }
}

pub fn score_entry_fast(
    title_lower: &str,
    subtitle_lower: &str,
    keywords_lower: &str,
    tokens: &[&str],
    recommended: bool,
    mru_rank: Option<usize>,
) -> Option<i64> {
    if tokens.is_empty() {
        let mut score = 0i64;
        if let Some(rank) = mru_rank {
            score += 2000 - (rank as i64).min(16) * 80;
        }
        if recommended {
            score += 400;
        }
        return Some(score);
    }

    let mut total_score = 0i64;
    for &token in tokens {
        total_score += score_single_token_fast(title_lower, subtitle_lower, keywords_lower, token)?;
    }

    if let Some(rank) = mru_rank {
        total_score += 220 - (rank as i64).min(16) * 12;
    }
    if recommended {
        total_score += 25;
    }

    Some(total_score)
}

pub fn score_entry(
    title: &str,
    title_lower: &str,
    subtitle_lower: &str,
    keywords_lower: &str,
    query_lower: &str,
    recommended: bool,
    mru_rank: Option<usize>,
) -> Option<(i64, Vec<HighlightSpan>)> {
    if query_lower.is_empty() {
        let score = score_entry_fast(
            title_lower,
            subtitle_lower,
            keywords_lower,
            &[],
            recommended,
            mru_rank,
        )?;
        return Some((score, Vec::new()));
    }

    let tokens: Vec<&str> = query_lower
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .collect();
    let score = score_entry_fast(
        title_lower,
        subtitle_lower,
        keywords_lower,
        &tokens,
        recommended,
        mru_rank,
    )?;
    let spans = compute_title_highlights(title, title_lower, &tokens);
    Some((score, spans))
}

pub fn compute_title_highlights(
    title: &str,
    title_lower: &str,
    tokens: &[&str],
) -> Vec<HighlightSpan> {
    if tokens.is_empty() || title_lower.len() != title.len() {
        return Vec::new();
    }
    let mut raw_spans = Vec::new();
    for &token in tokens {
        if title_lower == token {
            raw_spans.push(HighlightSpan {
                start_byte: 0,
                end_byte: title.len(),
            });
            continue;
        }
        if let Some(pos) = title_lower.find(token) {
            push_title_span(title, title_lower, pos, pos + token.len(), &mut raw_spans);
            continue;
        }
        if let Some((_, spans)) = match_ascii_initials(title_lower, token) {
            raw_spans.extend(spans);
            continue;
        }
        if let Some((_, spans)) = match_ordered_subsequence(title_lower, token) {
            raw_spans.extend(spans);
        }
    }
    merge_spans(raw_spans, title.len())
}

fn score_single_token_fast(
    title_lower: &str,
    subtitle_lower: &str,
    keywords_lower: &str,
    token: &str,
) -> Option<i64> {
    if title_lower == token {
        return Some(1000);
    }
    if let Some(pos) = title_lower.find(token) {
        let mut s = 500i64 + (token.len() as i64) * 12;
        if pos == 0 {
            s += 220;
        } else if is_boundary_before(title_lower, pos) {
            s += 120;
        }
        s -= (pos.min(40) as i64) * 2;
        return Some(s);
    }
    if let Some(pos) = keywords_lower.find(token) {
        let mut s = 180i64 + (token.len() as i64) * 6;
        if pos == 0 {
            s += 40;
        }
        return Some(s);
    }
    if let Some(pos) = subtitle_lower.find(token) {
        let mut s = 140i64 + (token.len() as i64) * 5;
        if pos == 0 {
            s += 30;
        }
        return Some(s);
    }
    if let Some(score) = match_ascii_initials_score(title_lower, token) {
        return Some(score);
    }
    match_ordered_subsequence_score(title_lower, token)
}

fn push_title_span(
    title: &str,
    title_lower: &str,
    start_byte: usize,
    end_byte: usize,
    spans_out: &mut Vec<HighlightSpan>,
) {
    if title_lower.len() == title.len()
        && start_byte < end_byte
        && end_byte <= title.len()
        && title.is_char_boundary(start_byte)
        && title.is_char_boundary(end_byte)
    {
        spans_out.push(HighlightSpan {
            start_byte,
            end_byte,
        });
    }
}

fn is_boundary_before(text: &str, byte_pos: usize) -> bool {
    let Some(prev) = text[..byte_pos].chars().next_back() else {
        return true;
    };
    matches!(prev, ' ' | '-' | '_' | '/' | ':' | '·' | '(' | '（' | '+')
}

fn match_ascii_initials_score(text: &str, token: &str) -> Option<i64> {
    if !token.is_ascii() || token.len() < 2 || token.len() > 16 {
        return None;
    }
    let t_bytes = token.as_bytes();
    let mut q_idx = 0usize;
    let mut prev_is_sep = true;
    for &b in text.as_bytes() {
        let is_sep = matches!(b, b' ' | b'-' | b'_' | b'/' | b':' | b'(' | b'+');
        if prev_is_sep && b == t_bytes[q_idx] {
            q_idx += 1;
            if q_idx == t_bytes.len() {
                return Some(260 + (q_idx as i64) * 18);
            }
        }
        prev_is_sep = is_sep;
    }
    None
}

fn match_ascii_initials(text: &str, token: &str) -> Option<(i64, Vec<HighlightSpan>)> {
    if !token.is_ascii() || token.len() < 2 || token.len() > 16 {
        return None;
    }
    let mut query_iter = token.bytes();
    let mut target = query_iter.next()?;
    let mut spans = Vec::with_capacity(token.len());
    let mut prev_is_sep = true;
    let mut matched = 0usize;

    for (idx, ch) in text.char_indices() {
        let is_sep = matches!(ch, ' ' | '-' | '_' | '/' | ':' | '·' | '(' | '（' | '+');
        if prev_is_sep && ch.is_ascii() && (ch as u8) == target {
            spans.push(HighlightSpan {
                start_byte: idx,
                end_byte: idx + ch.len_utf8(),
            });
            matched += 1;
            if let Some(next_q) = query_iter.next() {
                target = next_q;
            } else {
                let score = 260 + (matched as i64) * 18;
                return Some((score, spans));
            }
        }
        prev_is_sep = is_sep;
    }

    None
}

fn match_ordered_subsequence_score(text: &str, token: &str) -> Option<i64> {
    let mut q_chars = token.chars();
    let first_q = q_chars.next()?;
    let start_pos = text.find(first_q)?;
    let mut remaining = &text[start_pos + first_q.len_utf8()..];
    let mut score = if is_boundary_before(text, start_pos) {
        20i64
    } else {
        8i64
    };
    let mut contiguous_run = 0i64;
    for qc in q_chars {
        let pos = remaining.find(qc)?;
        if pos == 0 {
            contiguous_run += 1;
            score += 24 + contiguous_run * 8;
        } else {
            contiguous_run = 0;
            score += 8;
        }
        remaining = &remaining[pos + qc.len_utf8()..];
    }
    score -= (start_pos.min(30) as i64) * 2;
    Some(score.max(10))
}

fn match_ordered_subsequence(text: &str, token: &str) -> Option<(i64, Vec<HighlightSpan>)> {
    let mut t_chars = text.char_indices().peekable();
    let mut spans: Vec<HighlightSpan> = Vec::new();
    let mut score = 0i64;
    let mut prev_match_end: Option<usize> = None;
    let mut first_match_pos: Option<usize> = None;
    let mut contiguous_run = 0i64;
    let mut matched_chars = 0usize;

    for qc in token.chars() {
        let mut found = None;
        for (idx, tc) in t_chars.by_ref() {
            if tc == qc {
                found = Some((idx, idx + tc.len_utf8()));
                break;
            }
        }
        let (start, end) = found?;
        matched_chars += 1;
        if first_match_pos.is_none() {
            first_match_pos = Some(start);
        }
        if prev_match_end == Some(start) {
            contiguous_run += 1;
            score += 24 + contiguous_run * 8;
        } else {
            contiguous_run = 0;
            score += if is_boundary_before(text, start) {
                20
            } else {
                8
            };
        }
        prev_match_end = Some(end);
        spans.push(HighlightSpan {
            start_byte: start,
            end_byte: end,
        });
    }

    if matched_chars == 0 {
        return None;
    }

    if let Some(first) = first_match_pos {
        score -= (first.min(30) as i64) * 2;
    }
    Some((score.max(10), spans))
}

pub fn merge_spans(mut spans: Vec<HighlightSpan>, max_len: usize) -> Vec<HighlightSpan> {
    if spans.is_empty() {
        return spans;
    }
    spans.retain(|s| s.start_byte < s.end_byte && s.end_byte <= max_len);
    if spans.is_empty() {
        return spans;
    }
    spans.sort_by_key(|s| (s.start_byte, s.end_byte));
    let mut out: Vec<HighlightSpan> = Vec::with_capacity(spans.len());
    for span in spans {
        if let Some(last) = out.last_mut()
            && span.start_byte <= last.end_byte
        {
            if span.end_byte > last.end_byte {
                last.end_byte = span.end_byte;
            }
            continue;
        }
        out.push(span);
    }
    out
}

pub fn split_title_segments<'a>(title: &'a str, spans: &[HighlightSpan]) -> Vec<(&'a str, bool)> {
    if spans.is_empty() {
        return vec![(title, false)];
    }
    let mut segments = Vec::with_capacity(spans.len() * 2 + 1);
    let mut cursor = 0usize;
    for span in spans {
        if span.start_byte > cursor
            && span.start_byte <= title.len()
            && title.is_char_boundary(cursor)
            && title.is_char_boundary(span.start_byte)
        {
            segments.push((&title[cursor..span.start_byte], false));
        }
        if span.start_byte >= cursor
            && span.end_byte > span.start_byte
            && span.end_byte <= title.len()
            && title.is_char_boundary(span.start_byte)
            && title.is_char_boundary(span.end_byte)
        {
            segments.push((&title[span.start_byte..span.end_byte], true));
            cursor = span.end_byte;
        }
    }
    if cursor < title.len() && title.is_char_boundary(cursor) {
        segments.push((&title[cursor..], false));
    }
    if segments.is_empty() {
        segments.push((title, false));
    }
    segments
}
