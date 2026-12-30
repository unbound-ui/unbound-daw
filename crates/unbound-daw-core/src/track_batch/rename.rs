use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::id::TrackId;
use crate::model::Project;
use crate::patch::NonEmptyString;

use super::types::{
    MAX_TRACK_NAME_CHARS, TrackBatchError, TrackBatchSnapshot, TrackBatchUndoRecord,
    TrackInstrumentCategory,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SequenceStyle {
    #[default]
    ZeroPaddedTwoDigits,
    PlainNumber,
    UpperAlpha,
}

impl SequenceStyle {
    pub fn format_value(self, value: u32) -> String {
        match self {
            Self::ZeroPaddedTwoDigits => format!("{value:02}"),
            Self::PlainNumber => value.to_string(),
            Self::UpperAlpha => format_upper_alpha(value),
        }
    }
}

fn format_upper_alpha(value: u32) -> String {
    let mut n = value.max(1);
    let mut chars = Vec::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        chars.push((b'A' + rem as u8) as char);
        n = (n - 1) / 26;
    }
    chars.reverse();
    chars.into_iter().collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SequenceRule {
    pub style: SequenceStyle,
    pub start: u32,
    pub step: u32,
    pub separator: String,
}

impl Default for SequenceRule {
    fn default() -> Self {
        Self {
            style: SequenceStyle::ZeroPaddedTwoDigits,
            start: 1,
            step: 1,
            separator: " ".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WildcardSimplifyRule {
    pub pattern: String,
    pub replacement: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchRenameRule {
    pub prefix: String,
    pub suffix: String,
    pub find: String,
    pub replace: String,
    pub wildcard_simplify: Option<WildcardSimplifyRule>,
    pub sequence: Option<SequenceRule>,
    pub by_instrument_category: bool,
    pub max_name_chars: usize,
    pub allow_duplicate_names: bool,
}

impl Default for BatchRenameRule {
    fn default() -> Self {
        Self {
            prefix: String::new(),
            suffix: String::new(),
            find: String::new(),
            replace: String::new(),
            wildcard_simplify: None,
            sequence: None,
            by_instrument_category: false,
            max_name_chars: MAX_TRACK_NAME_CHARS,
            allow_duplicate_names: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenameValidationIssue {
    EmptyResult,
    ExceedsMaxLength { len: usize, max: usize },
    DuplicateName { name: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenamePreviewEntry {
    pub track_id: TrackId,
    pub original_name: String,
    pub candidate_name: String,
    pub changed: bool,
    pub issue: Option<RenameValidationIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchRenamePreview {
    pub entries: Vec<RenamePreviewEntry>,
    pub issues: Vec<(TrackId, RenameValidationIssue)>,
}

impl BatchRenamePreview {
    pub fn is_valid(&self) -> bool {
        self.issues.is_empty()
    }
}

fn wildcard_match_slice(pat: &[char], text: &[char]) -> bool {
    let mut dp = vec![vec![false; text.len() + 1]; pat.len() + 1];
    dp[0][0] = true;
    for i in 1..=pat.len() {
        if pat[i - 1] == '*' {
            dp[i][0] = dp[i - 1][0];
        }
    }
    for i in 1..=pat.len() {
        for j in 1..=text.len() {
            if pat[i - 1] == '*' {
                dp[i][j] = dp[i - 1][j] || dp[i][j - 1];
            } else if pat[i - 1] == '?' || pat[i - 1] == text[j - 1] {
                dp[i][j] = dp[i - 1][j - 1];
            }
        }
    }
    dp[pat.len()][text.len()]
}

pub fn apply_wildcard_simplify(input: &str, rule: &WildcardSimplifyRule) -> String {
    let pat: Vec<char> = rule.pattern.chars().collect();
    let chars: Vec<char> = input.chars().collect();
    if pat.is_empty() {
        return input.to_string();
    }
    if wildcard_match_slice(&pat, &chars) {
        return rule.replacement.clone();
    }
    let mut result = String::new();
    let mut idx = 0usize;
    while idx < chars.len() {
        let mut matched_end = None;
        for end in (idx + 1..=chars.len()).rev() {
            if wildcard_match_slice(&pat, &chars[idx..end]) {
                matched_end = Some(end);
                break;
            }
        }
        if let Some(end) = matched_end {
            result.push_str(&rule.replacement);
            idx = end;
        } else {
            result.push(chars[idx]);
            idx += 1;
        }
    }
    result
}

fn collapse_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn preview_batch_rename(
    project: &Project,
    track_ids: &[TrackId],
    rule: &BatchRenameRule,
) -> Result<BatchRenamePreview, TrackBatchError> {
    if track_ids.is_empty() {
        return Err(TrackBatchError::EmptyTrackSelection);
    }
    if rule.max_name_chars == 0 {
        return Err(TrackBatchError::InvalidMaxNameChars);
    }
    if let Some(seq) = &rule.sequence
        && seq.step == 0
    {
        return Err(TrackBatchError::InvalidSequenceStep);
    }
    if let Some(wc) = &rule.wildcard_simplify
        && wc.pattern.is_empty()
    {
        return Err(TrackBatchError::EmptyWildcardPattern);
    }

    let mut ordered_ids = Vec::with_capacity(track_ids.len());
    let mut seen_ids = BTreeSet::new();
    for &id in track_ids {
        if !project.tracks.contains_key(&id) {
            return Err(TrackBatchError::TrackNotFound(id.get()));
        }
        if seen_ids.insert(id) {
            ordered_ids.push(id);
        }
    }

    let mut category_counters: BTreeMap<TrackInstrumentCategory, u32> = BTreeMap::new();
    let mut candidates: Vec<(TrackId, String, String)> = Vec::with_capacity(ordered_ids.len());

    for (order_idx, &track_id) in ordered_ids.iter().enumerate() {
        let track = project
            .tracks
            .get(&track_id)
            .ok_or(TrackBatchError::TrackNotFound(track_id.get()))?;
        let original = track.name.as_str().to_string();
        let mut working = if rule.by_instrument_category {
            let category = TrackInstrumentCategory::infer_from_track(track);
            let counter = category_counters.entry(category).or_insert(0);
            *counter = counter.saturating_add(1);
            if rule.sequence.is_some() {
                category.chinese_label().to_string()
            } else {
                format!("{} {:02}", category.chinese_label(), *counter)
            }
        } else {
            original.clone()
        };

        if let Some(wc) = &rule.wildcard_simplify {
            working = apply_wildcard_simplify(&working, wc);
        }
        if !rule.find.is_empty() {
            working = working.replace(&rule.find, &rule.replace);
        }
        if !rule.prefix.is_empty() {
            working = format!("{}{working}", rule.prefix);
        }
        if !rule.suffix.is_empty() {
            working = format!("{working}{}", rule.suffix);
        }
        if let Some(seq) = &rule.sequence {
            let seq_val = seq
                .start
                .saturating_add(seq.step.saturating_mul(order_idx as u32));
            let formatted = seq.style.format_value(seq_val);
            if working.trim().is_empty() {
                working = formatted;
            } else {
                working = format!("{working}{}{formatted}", seq.separator);
            }
        }
        let cleaned = collapse_whitespace(working.trim());
        candidates.push((track_id, original, cleaned));
    }

    let mut unselected_names: BTreeSet<String> = BTreeSet::new();
    for (track_id, track) in &project.tracks {
        if !seen_ids.contains(track_id) {
            unselected_names.insert(track.name.as_str().trim().to_string());
        }
    }

    let mut candidate_counts: BTreeMap<String, usize> = BTreeMap::new();
    for (_, _, candidate) in &candidates {
        if !candidate.is_empty() {
            *candidate_counts.entry(candidate.clone()).or_insert(0) += 1;
        }
    }

    let mut entries = Vec::with_capacity(candidates.len());
    let mut issues = Vec::new();
    for (track_id, original_name, candidate_name) in candidates {
        let issue = if candidate_name.trim().is_empty() {
            Some(RenameValidationIssue::EmptyResult)
        } else if candidate_name.chars().count() > rule.max_name_chars {
            Some(RenameValidationIssue::ExceedsMaxLength {
                len: candidate_name.chars().count(),
                max: rule.max_name_chars,
            })
        } else if !rule.allow_duplicate_names
            && (candidate_counts.get(&candidate_name).copied().unwrap_or(0) > 1
                || unselected_names.contains(&candidate_name))
        {
            Some(RenameValidationIssue::DuplicateName {
                name: candidate_name.clone(),
            })
        } else {
            None
        };

        if let Some(err) = &issue {
            issues.push((track_id, err.clone()));
        }
        let changed = original_name != candidate_name;
        entries.push(RenamePreviewEntry {
            track_id,
            original_name,
            candidate_name,
            changed,
            issue,
        });
    }

    Ok(BatchRenamePreview { entries, issues })
}

pub fn apply_batch_rename(
    project: &mut Project,
    track_ids: &[TrackId],
    rule: &BatchRenameRule,
) -> Result<TrackBatchUndoRecord, TrackBatchError> {
    let preview = preview_batch_rename(project, track_ids, rule)?;
    if !preview.is_valid() {
        return Err(TrackBatchError::RenameValidationFailed(
            preview.issues.len(),
        ));
    }

    let mut before = Vec::with_capacity(preview.entries.len());
    let mut after = Vec::with_capacity(preview.entries.len());
    for entry in &preview.entries {
        let track = project
            .tracks
            .get_mut(&entry.track_id)
            .ok_or(TrackBatchError::TrackNotFound(entry.track_id.get()))?;
        before.push(TrackBatchSnapshot::capture(track));
        let validated = NonEmptyString::new(entry.candidate_name.clone())
            .map_err(|_| TrackBatchError::RenameValidationFailed(1))?;
        track.name = validated;
        after.push(TrackBatchSnapshot::capture(track));
    }

    Ok(TrackBatchUndoRecord {
        label: format!("批量重命名 {} 条轨道", preview.entries.len()),
        before,
        after,
    })
}
