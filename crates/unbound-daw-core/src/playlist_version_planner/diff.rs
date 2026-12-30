use super::error::PlaylistVersionError;
use super::types::{
    PlaylistTrackId, PlaylistVersionId, PlaylistVersionStore, VersionClipPlacement,
    VersionDiffEntry, VersionDiffKind, VersionDiffReport,
};

pub(super) fn item_intersects_window(
    item: &VersionClipPlacement,
    window_start: u64,
    window_len: u64,
) -> bool {
    let window_end = window_start.saturating_add(window_len);
    if item.len_samples == 0 {
        return item.start_samples >= window_start && item.start_samples < window_end;
    }
    let item_end = item.start_samples.saturating_add(item.len_samples);
    item.start_samples < window_end && item_end > window_start
}

pub(super) fn compute_version_diff(
    store: &PlaylistVersionStore,
    track_id: PlaylistTrackId,
    base: PlaylistVersionId,
    target: PlaylistVersionId,
) -> Result<VersionDiffReport, PlaylistVersionError> {
    let bank = store
        .banks
        .get(&track_id)
        .ok_or(PlaylistVersionError::TrackNotFound(track_id))?;
    let base_snap = bank
        .versions
        .get(&base)
        .ok_or(PlaylistVersionError::VersionNotFound(base))?;
    let target_snap = bank
        .versions
        .get(&target)
        .ok_or(PlaylistVersionError::VersionNotFound(target))?;

    let mut entries = Vec::new();

    for (item_id, base_item) in &base_snap.items {
        match target_snap.items.get(item_id) {
            Some(target_item) => {
                if base_item != target_item {
                    entries.push(VersionDiffEntry {
                        item_id: *item_id,
                        kind: VersionDiffKind::Modified,
                        base_span: Some((base_item.start_samples, base_item.len_samples)),
                        target_span: Some((target_item.start_samples, target_item.len_samples)),
                    });
                }
            }
            None => {
                entries.push(VersionDiffEntry {
                    item_id: *item_id,
                    kind: VersionDiffKind::Removed,
                    base_span: Some((base_item.start_samples, base_item.len_samples)),
                    target_span: None,
                });
            }
        }
    }

    for (item_id, target_item) in &target_snap.items {
        if !base_snap.items.contains_key(item_id) {
            entries.push(VersionDiffEntry {
                item_id: *item_id,
                kind: VersionDiffKind::Added,
                base_span: None,
                target_span: Some((target_item.start_samples, target_item.len_samples)),
            });
        }
    }

    entries.sort_by_key(|entry| entry.item_id);
    let changed_count = entries.len();

    Ok(VersionDiffReport {
        track_id,
        base_version: base,
        target_version: target,
        entries,
        changed_count,
    })
}
