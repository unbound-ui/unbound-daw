use std::cmp::Ordering;
use std::collections::BTreeSet;

use super::index::SoundLibraryState;
use super::types::{
    LibraryQuery, LibraryQueryResult, MAX_VALID_BPM, MIN_VALID_BPM, SampleId, SampleRecord,
    SampleSortOrder, normalize_tag,
};

enum KeyConstraint<'a> {
    None,
    Pair(&'a BTreeSet<SampleId>, &'a BTreeSet<SampleId>),
}

impl KeyConstraint<'_> {
    fn contains(&self, id: &SampleId) -> bool {
        match self {
            Self::None => true,
            Self::Pair(a, b) => a.contains(id) || b.contains(id),
        }
    }

    fn estimated_len(&self) -> usize {
        match self {
            Self::None => usize::MAX,
            Self::Pair(a, b) => a.len().saturating_add(b.len()),
        }
    }
}

impl SoundLibraryState {
    pub fn query(&self, filter: &LibraryQuery) -> LibraryQueryResult {
        if let (Some(min_bpm), Some(max_bpm)) = (filter.bpm_min, filter.bpm_max)
            && (!min_bpm.is_finite() || !max_bpm.is_finite() || min_bpm > max_bpm)
        {
            return empty_result();
        }
        if let (Some(min_ms), Some(max_ms)) = (filter.duration_min_ms, filter.duration_max_ms)
            && min_ms > max_ms
        {
            return empty_result();
        }

        let mut required_sets: Vec<&BTreeSet<SampleId>> = Vec::new();

        for raw in &filter.instruments {
            let tag = normalize_tag(raw);
            if tag.is_empty() {
                continue;
            }
            let Some(set) = self.by_instrument.get(&tag) else {
                return empty_result();
            };
            required_sets.push(set);
        }

        for raw in &filter.genres {
            let tag = normalize_tag(raw);
            if tag.is_empty() {
                continue;
            }
            let Some(set) = self.by_genre.get(&tag) else {
                return empty_result();
            };
            required_sets.push(set);
        }

        for raw in &filter.moods {
            let tag = normalize_tag(raw);
            if tag.is_empty() {
                continue;
            }
            let Some(set) = self.by_mood.get(&tag) else {
                return empty_result();
            };
            required_sets.push(set);
        }

        for raw in &filter.custom_tags {
            let tag = normalize_tag(raw);
            if tag.is_empty() {
                continue;
            }
            let Some(set) = self.by_tag.get(&tag) else {
                return empty_result();
            };
            required_sets.push(set);
        }

        if let Some(loop_kind) = filter.loop_kind {
            let Some(set) = self.by_loop_kind.get(&loop_kind) else {
                return empty_result();
            };
            required_sets.push(set);
        }

        if filter.favorites_only {
            if self.favorites.is_empty() {
                return empty_result();
            }
            required_sets.push(&self.favorites);
        }

        let mut key_constraint = KeyConstraint::None;
        if let Some(key) = filter.key_filter {
            if filter.include_relative_keys {
                let relative = key.relative();
                let primary = self.by_key.get(&key);
                let secondary = self.by_key.get(&relative);
                match (primary, secondary) {
                    (None, None) => return empty_result(),
                    (Some(set), None) | (None, Some(set)) => {
                        required_sets.push(set);
                    }
                    (Some(a), Some(b)) => {
                        key_constraint = KeyConstraint::Pair(a, b);
                    }
                }
            } else {
                let Some(set) = self.by_key.get(&key) else {
                    return empty_result();
                };
                required_sets.push(set);
            }
        }

        let normalized_tokens: Vec<String> = filter
            .text_tokens
            .iter()
            .map(|token| normalize_tag(token))
            .filter(|token| !token.is_empty())
            .collect();

        required_sets.sort_by_key(|set| set.len());

        let mut matched: Vec<&SampleRecord> = Vec::new();
        let smallest_required_len = required_sets.first().map_or(usize::MAX, |set| set.len());
        let key_len = key_constraint.estimated_len();

        if key_len < smallest_required_len {
            if let KeyConstraint::Pair(a, b) = key_constraint {
                for &id in a.iter().chain(b.iter()) {
                    if !required_sets.iter().all(|other| other.contains(&id)) {
                        continue;
                    }
                    if let Some(record) = self.records.get(&id)
                        && record_matches_post_filters(record, filter, &normalized_tokens)
                    {
                        matched.push(record);
                    }
                }
            }
        } else if let Some((smallest, rest)) = required_sets.split_first() {
            for &id in *smallest {
                if !key_constraint.contains(&id) {
                    continue;
                }
                if !rest.iter().all(|other| other.contains(&id)) {
                    continue;
                }
                if let Some(record) = self.records.get(&id)
                    && record_matches_post_filters(record, filter, &normalized_tokens)
                {
                    matched.push(record);
                }
            }
        } else if filter.bpm_min.is_some() || filter.bpm_max.is_some() {
            let low_f = filter
                .bpm_min
                .filter(|v| v.is_finite())
                .unwrap_or(MIN_VALID_BPM)
                .clamp(MIN_VALID_BPM, MAX_VALID_BPM);
            let high_f = filter
                .bpm_max
                .filter(|v| v.is_finite())
                .unwrap_or(MAX_VALID_BPM)
                .clamp(MIN_VALID_BPM, MAX_VALID_BPM);
            let low_bucket = (low_f.floor() as u16).saturating_sub(1);
            let high_bucket = (high_f.ceil() as u16).saturating_add(1);
            for (_, bucket_ids) in self.by_bpm_bucket.range(low_bucket..=high_bucket) {
                for &id in bucket_ids {
                    if let Some(record) = self.records.get(&id)
                        && record_matches_post_filters(record, filter, &normalized_tokens)
                    {
                        matched.push(record);
                    }
                }
            }
        } else {
            for record in self.records.values() {
                if record_matches_post_filters(record, filter, &normalized_tokens) {
                    matched.push(record);
                }
            }
        }

        matched
            .sort_by(|left, right| compare_records(left, right, filter.sort_by, filter.sort_desc));

        let total_matches = matched.len();
        let slice = if filter.offset >= total_matches {
            &[][..]
        } else if filter.limit == 0 {
            &matched[filter.offset..]
        } else {
            let end = filter
                .offset
                .saturating_add(filter.limit)
                .min(total_matches);
            &matched[filter.offset..end]
        };

        let sample_ids = slice.iter().map(|record| record.id).collect();
        LibraryQueryResult {
            sample_ids,
            total_matches,
        }
    }
}

fn empty_result() -> LibraryQueryResult {
    LibraryQueryResult {
        sample_ids: Vec::new(),
        total_matches: 0,
    }
}

fn record_matches_post_filters(
    record: &SampleRecord,
    filter: &LibraryQuery,
    normalized_tokens: &[String],
) -> bool {
    if filter.hide_missing && record.missing {
        return false;
    }
    if record.rating < filter.min_rating {
        return false;
    }
    if let Some(min_bpm) = filter.bpm_min {
        if !min_bpm.is_finite() {
            return false;
        }
        let Some(bpm) = record.bpm else {
            return false;
        };
        if bpm < min_bpm {
            return false;
        }
    }
    if let Some(max_bpm) = filter.bpm_max {
        if !max_bpm.is_finite() {
            return false;
        }
        let Some(bpm) = record.bpm else {
            return false;
        };
        if bpm > max_bpm {
            return false;
        }
    }
    if let Some(min_ms) = filter.duration_min_ms
        && record.duration_ms < min_ms
    {
        return false;
    }
    if let Some(max_ms) = filter.duration_max_ms
        && record.duration_ms > max_ms
    {
        return false;
    }
    normalized_tokens.is_empty() || matches_all_text_tokens(record, normalized_tokens)
}

fn matches_all_text_tokens(record: &SampleRecord, tokens: &[String]) -> bool {
    let display_lower = record.display_name.to_ascii_lowercase();
    let path_lower = record.relative_path.to_ascii_lowercase();
    tokens.iter().all(|token| {
        display_lower.contains(token.as_str())
            || path_lower.contains(token.as_str())
            || record
                .instruments
                .iter()
                .any(|tag| tag.contains(token.as_str()))
            || record.genres.iter().any(|tag| tag.contains(token.as_str()))
            || record.moods.iter().any(|tag| tag.contains(token.as_str()))
            || record
                .custom_tags
                .iter()
                .any(|tag| tag.contains(token.as_str()))
    })
}

fn compare_records(
    left: &SampleRecord,
    right: &SampleRecord,
    sort_by: SampleSortOrder,
    sort_desc: bool,
) -> Ordering {
    let primary = match sort_by {
        SampleSortOrder::Name => left
            .display_name
            .to_ascii_lowercase()
            .cmp(&right.display_name.to_ascii_lowercase())
            .then_with(|| left.display_name.cmp(&right.display_name)),
        SampleSortOrder::Bpm => compare_optional_f32(left.bpm, right.bpm, sort_desc),
        SampleSortOrder::Duration => left.duration_ms.cmp(&right.duration_ms),
        SampleSortOrder::Rating => left.rating.cmp(&right.rating),
        SampleSortOrder::Modified => left.modified_epoch_ms.cmp(&right.modified_epoch_ms),
        SampleSortOrder::SampleId => left.id.cmp(&right.id),
    };

    let ordered = match sort_by {
        SampleSortOrder::Bpm => primary,
        _ if sort_desc => primary.reverse(),
        _ => primary,
    };

    ordered.then_with(|| left.id.cmp(&right.id))
}

fn compare_optional_f32(left: Option<f32>, right: Option<f32>, sort_desc: bool) -> Ordering {
    match (left, right) {
        (Some(a), Some(b)) => {
            let cmp = a.total_cmp(&b);
            if sort_desc { cmp.reverse() } else { cmp }
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}
