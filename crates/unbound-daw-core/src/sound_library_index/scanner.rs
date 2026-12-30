use std::collections::{BTreeMap, BTreeSet};

use super::index::SoundLibraryState;
use super::types::{
    SampleId, SampleRecord, ScanReport, ScannedFileEntry, normalize_relative_path,
    normalize_tag_set,
};

impl SoundLibraryState {
    pub fn incremental_scan(&mut self, entries: &[ScannedFileEntry]) -> ScanReport {
        let mut report = ScanReport::default();

        let mut path_to_id: BTreeMap<String, SampleId> = self
            .records
            .values()
            .map(|record| (record.relative_path.clone(), record.id))
            .collect();

        let mut incoming_paths: BTreeSet<String> = BTreeSet::new();
        for entry in entries {
            let norm = normalize_relative_path(&entry.relative_path);
            if !norm.is_empty() {
                incoming_paths.insert(norm);
            }
        }

        let mut processed_paths: BTreeSet<String> = BTreeSet::new();
        let mut active_paths: BTreeSet<String> = BTreeSet::new();

        for entry in entries {
            let normalized_path = normalize_relative_path(&entry.relative_path);
            if normalized_path.is_empty() {
                report.rejected_paths.push(entry.relative_path.clone());
                continue;
            }
            if !processed_paths.insert(normalized_path.clone()) {
                report.deduplicated_paths.push(normalized_path);
                continue;
            }

            if let Some(&existing_id) = path_to_id.get(&normalized_path) {
                let is_unchanged = self.records.get(&existing_id).is_some_and(|existing| {
                    !existing.missing
                        && existing.file_size_bytes == entry.file_size_bytes
                        && existing.modified_epoch_ms == entry.modified_epoch_ms
                        && existing.content_hash == entry.content_hash
                });
                if is_unchanged {
                    report.skipped_unchanged += 1;
                    active_paths.insert(normalized_path);
                    continue;
                }

                if let Some(previous) = self.records.get(&existing_id).cloned() {
                    let updated = build_updated_record(&previous, &normalized_path, entry);
                    if self.upsert_record(updated).is_ok() {
                        report.updated.push(existing_id);
                        active_paths.insert(normalized_path);
                    } else {
                        report.rejected_paths.push(normalized_path);
                    }
                    continue;
                }
            }

            if let Some(existing_same_hash_id) =
                self.find_hash_match_for_scan(entry.content_hash, &incoming_paths, &active_paths)
            {
                match existing_same_hash_id {
                    HashScanMatch::ActiveDuplicate => {
                        report.deduplicated_paths.push(normalized_path);
                        continue;
                    }
                    HashScanMatch::MovedRecord(moved_id) => {
                        if let Some(previous) = self.records.get(&moved_id).cloned() {
                            let old_path = previous.relative_path.clone();
                            let updated = build_updated_record(&previous, &normalized_path, entry);
                            if self.upsert_record(updated).is_ok() {
                                path_to_id.remove(&old_path);
                                path_to_id.insert(normalized_path.clone(), moved_id);
                                report.updated.push(moved_id);
                                active_paths.insert(normalized_path);
                            } else {
                                report.rejected_paths.push(normalized_path);
                            }
                            continue;
                        }
                    }
                }
            }

            let new_id = self.allocate_sample_id();
            let display_name = derive_display_name(&entry.display_name, &normalized_path);
            let candidate = SampleRecord {
                id: new_id,
                content_hash: entry.content_hash,
                relative_path: normalized_path.clone(),
                display_name,
                file_size_bytes: entry.file_size_bytes,
                modified_epoch_ms: entry.modified_epoch_ms,
                sample_rate_hz: entry.sample_rate_hz,
                channels: entry.channels,
                duration_ms: entry.duration_ms,
                loop_kind: entry.loop_kind,
                bpm: entry.bpm,
                key: entry.key,
                integrated_lufs: entry.integrated_lufs,
                peak_dbfs: entry.peak_dbfs,
                rating: 0,
                favorite: false,
                missing: false,
                instruments: normalize_tag_set(&entry.instruments),
                genres: normalize_tag_set(&entry.genres),
                moods: normalize_tag_set(&entry.moods),
                custom_tags: normalize_tag_set(&entry.custom_tags),
            };
            if self.upsert_record(candidate).is_ok() {
                path_to_id.insert(normalized_path.clone(), new_id);
                report.added.push(new_id);
                active_paths.insert(normalized_path);
            } else {
                report.rejected_paths.push(normalized_path);
            }
        }

        let missing_ids: Vec<SampleId> = self
            .records
            .values()
            .filter(|record| !record.missing && !active_paths.contains(&record.relative_path))
            .map(|record| record.id)
            .collect();

        for id in missing_ids {
            if let Some(record) = self.records.get_mut(&id) {
                record.missing = true;
                report.marked_missing.push(id);
            }
        }

        report
    }

    fn find_hash_match_for_scan(
        &self,
        hash: super::types::ContentHash,
        incoming_paths: &BTreeSet<String>,
        active_paths: &BTreeSet<String>,
    ) -> Option<HashScanMatch> {
        let ids = self.by_hash.get(&hash)?;
        let mut movable: Option<SampleId> = None;
        for &id in ids {
            let Some(record) = self.records.get(&id) else {
                continue;
            };
            let still_present = active_paths.contains(&record.relative_path)
                || incoming_paths.contains(&record.relative_path);
            if still_present {
                return Some(HashScanMatch::ActiveDuplicate);
            }
            if movable.is_none() {
                movable = Some(id);
            }
        }
        movable.map(HashScanMatch::MovedRecord)
    }
}

enum HashScanMatch {
    ActiveDuplicate,
    MovedRecord(SampleId),
}

fn build_updated_record(
    previous: &SampleRecord,
    normalized_path: &str,
    entry: &ScannedFileEntry,
) -> SampleRecord {
    let mut custom_tags = previous.custom_tags.clone();
    custom_tags.extend(normalize_tag_set(&entry.custom_tags));
    let display_name = derive_display_name(&entry.display_name, normalized_path);

    SampleRecord {
        id: previous.id,
        content_hash: entry.content_hash,
        relative_path: normalized_path.to_owned(),
        display_name,
        file_size_bytes: entry.file_size_bytes,
        modified_epoch_ms: entry.modified_epoch_ms,
        sample_rate_hz: entry.sample_rate_hz,
        channels: entry.channels,
        duration_ms: entry.duration_ms,
        loop_kind: entry.loop_kind,
        bpm: entry.bpm.or(previous.bpm),
        key: entry.key.or(previous.key),
        integrated_lufs: entry.integrated_lufs.or(previous.integrated_lufs),
        peak_dbfs: entry.peak_dbfs.or(previous.peak_dbfs),
        rating: previous.rating,
        favorite: previous.favorite,
        missing: false,
        instruments: if entry.instruments.is_empty() {
            previous.instruments.clone()
        } else {
            normalize_tag_set(&entry.instruments)
        },
        genres: if entry.genres.is_empty() {
            previous.genres.clone()
        } else {
            normalize_tag_set(&entry.genres)
        },
        moods: if entry.moods.is_empty() {
            previous.moods.clone()
        } else {
            normalize_tag_set(&entry.moods)
        },
        custom_tags,
    }
}

fn derive_display_name(explicit_name: &str, normalized_path: &str) -> String {
    let trimmed = explicit_name.trim();
    if !trimmed.is_empty() {
        return trimmed.to_owned();
    }
    normalized_path
        .rsplit('/')
        .next()
        .unwrap_or(normalized_path)
        .to_owned()
}
