use std::collections::{BTreeMap, BTreeSet};

use super::index::SoundLibraryState;
use super::types::{
    ContentHash, MissingSampleEntry, RelinkCandidate, RelinkMatchReason, RelinkReport,
    RelinkedItem, SampleId, normalize_relative_path,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct AudioSignature {
    sample_rate_hz: u32,
    channels: u16,
    duration_ms: u32,
    file_size_bytes: u64,
}

impl SoundLibraryState {
    pub fn relink_missing(&mut self, candidates: &[RelinkCandidate]) -> RelinkReport {
        let mut report = RelinkReport::default();

        let mut normalized_candidates: Vec<(String, &RelinkCandidate)> = candidates
            .iter()
            .filter_map(|candidate| {
                let norm = normalize_relative_path(&candidate.relative_path);
                if norm.is_empty() || candidate.sample_rate_hz == 0 || candidate.channels == 0 {
                    return None;
                }
                Some((norm, candidate))
            })
            .collect();
        normalized_candidates.sort_by(|left, right| left.0.cmp(&right.0));

        let mut by_candidate_hash: BTreeMap<ContentHash, Vec<usize>> = BTreeMap::new();
        let mut by_signature: BTreeMap<AudioSignature, Vec<usize>> = BTreeMap::new();

        for (idx, (_, candidate)) in normalized_candidates.iter().enumerate() {
            by_candidate_hash
                .entry(candidate.content_hash)
                .or_default()
                .push(idx);
            let signature = AudioSignature {
                sample_rate_hz: candidate.sample_rate_hz,
                channels: candidate.channels,
                duration_ms: candidate.duration_ms,
                file_size_bytes: candidate.file_size_bytes,
            };
            by_signature.entry(signature).or_default().push(idx);
        }

        let mut occupied_paths: BTreeSet<String> = self
            .records
            .values()
            .filter(|record| !record.missing)
            .map(|record| record.relative_path.clone())
            .collect();

        let missing_ids: Vec<SampleId> = self
            .records
            .values()
            .filter(|record| record.missing)
            .map(|record| record.id)
            .collect();

        for sample_id in missing_ids {
            let Some(record_snapshot) = self.records.get(&sample_id).cloned() else {
                continue;
            };
            let old_file_name = file_name_of(&record_snapshot.relative_path);

            let hash_match = by_candidate_hash
                .get(&record_snapshot.content_hash)
                .and_then(|indices| {
                    select_best_candidate(
                        indices,
                        &normalized_candidates,
                        &occupied_paths,
                        old_file_name,
                        true,
                    )
                });

            let matched = match hash_match {
                Some(Selection::Unique(idx)) => Some((idx, RelinkMatchReason::ExactContentHash)),
                _ => {
                    let signature = AudioSignature {
                        sample_rate_hz: record_snapshot.sample_rate_hz,
                        channels: record_snapshot.channels,
                        duration_ms: record_snapshot.duration_ms,
                        file_size_bytes: record_snapshot.file_size_bytes,
                    };
                    match by_signature.get(&signature).and_then(|indices| {
                        select_best_candidate(
                            indices,
                            &normalized_candidates,
                            &occupied_paths,
                            old_file_name,
                            false,
                        )
                    }) {
                        Some(Selection::Unique(idx)) => {
                            Some((idx, RelinkMatchReason::SignatureMatch))
                        }
                        Some(Selection::Ambiguous) => {
                            report.ambiguous_skipped.push(sample_id);
                            None
                        }
                        None => None,
                    }
                }
            };

            let Some((candidate_idx, reason)) = matched else {
                continue;
            };

            let (new_path, candidate) = &normalized_candidates[candidate_idx];
            let old_path = record_snapshot.relative_path.clone();
            let mut updated = record_snapshot;
            updated.relative_path = new_path.clone();
            updated.content_hash = candidate.content_hash;
            updated.file_size_bytes = candidate.file_size_bytes;
            updated.modified_epoch_ms = candidate.modified_epoch_ms;
            updated.sample_rate_hz = candidate.sample_rate_hz;
            updated.channels = candidate.channels;
            updated.duration_ms = candidate.duration_ms;
            updated.missing = false;

            if self.upsert_record(updated).is_ok() {
                occupied_paths.insert(new_path.clone());
                report.relinked.push(RelinkedItem {
                    sample_id,
                    old_path,
                    new_path: new_path.clone(),
                    reason,
                });
            }
        }

        report.still_missing = self.missing_report();
        report
    }

    pub fn missing_report(&self) -> Vec<MissingSampleEntry> {
        self.records
            .values()
            .filter(|record| record.missing)
            .map(|record| MissingSampleEntry {
                sample_id: record.id,
                relative_path: record.relative_path.clone(),
                content_hash: record.content_hash,
                duration_ms: record.duration_ms,
                sample_rate_hz: record.sample_rate_hz,
            })
            .collect()
    }
}

enum Selection {
    Unique(usize),
    Ambiguous,
}

fn select_best_candidate(
    indices: &[usize],
    candidates: &[(String, &RelinkCandidate)],
    occupied_paths: &BTreeSet<String>,
    old_file_name: &str,
    allow_deterministic_tiebreak: bool,
) -> Option<Selection> {
    let available: Vec<usize> = indices
        .iter()
        .copied()
        .filter(|&idx| !occupied_paths.contains(&candidates[idx].0))
        .collect();

    if available.is_empty() {
        return None;
    }
    if available.len() == 1 {
        return Some(Selection::Unique(available[0]));
    }

    let same_name: Vec<usize> = available
        .iter()
        .copied()
        .filter(|&idx| file_name_of(&candidates[idx].0) == old_file_name)
        .collect();

    if same_name.len() == 1 {
        return Some(Selection::Unique(same_name[0]));
    }

    if allow_deterministic_tiebreak {
        Some(Selection::Unique(
            same_name.first().copied().unwrap_or(available[0]),
        ))
    } else {
        Some(Selection::Ambiguous)
    }
}

fn file_name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}
