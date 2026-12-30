use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::id::TrackId;
use crate::model::{
    GainDb, MAX_TRACK_GAIN_DB, MAX_TRACK_PAN, MIN_TRACK_GAIN_DB, MIN_TRACK_PAN, Pan, Project, Track,
};

use super::types::{
    TRACK_HIDDEN_EXTRA_KEY, TrackBatchError, TrackBatchSnapshot, TrackBatchUndoRecord,
    TrackInstrumentCategory,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BatchGainAdjust {
    pub delta_db: f64,
    pub clamp_to_bounds: bool,
}

impl Default for BatchGainAdjust {
    fn default() -> Self {
        Self {
            delta_db: 0.0,
            clamp_to_bounds: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GainPreviewEntry {
    pub track_id: TrackId,
    pub old_gain_db: f64,
    pub new_gain_db: f64,
}

pub fn preview_batch_gain(
    project: &Project,
    track_ids: &[TrackId],
    adjust: BatchGainAdjust,
) -> Result<Vec<GainPreviewEntry>, TrackBatchError> {
    if track_ids.is_empty() {
        return Err(TrackBatchError::EmptyTrackSelection);
    }
    if !adjust.delta_db.is_finite() {
        return Err(TrackBatchError::NonFiniteGainDelta);
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(track_ids.len());
    for &id in track_ids {
        if !seen.insert(id) {
            continue;
        }
        let track = project
            .tracks
            .get(&id)
            .ok_or(TrackBatchError::TrackNotFound(id.get()))?;
        let old_db = track.gain_db.get();
        let raw_new = old_db + adjust.delta_db;
        let new_db = if adjust.clamp_to_bounds {
            raw_new.clamp(MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB)
        } else if (MIN_TRACK_GAIN_DB..=MAX_TRACK_GAIN_DB).contains(&raw_new) {
            raw_new
        } else {
            return Err(TrackBatchError::GainOutOfRange {
                track_id: id.get(),
                resulting_db: format!("{raw_new:.2}"),
            });
        };
        out.push(GainPreviewEntry {
            track_id: id,
            old_gain_db: old_db,
            new_gain_db: new_db,
        });
    }
    Ok(out)
}

pub fn apply_batch_gain(
    project: &mut Project,
    track_ids: &[TrackId],
    adjust: BatchGainAdjust,
) -> Result<TrackBatchUndoRecord, TrackBatchError> {
    let entries = preview_batch_gain(project, track_ids, adjust)?;
    let mut before = Vec::with_capacity(entries.len());
    let mut after = Vec::with_capacity(entries.len());
    for entry in &entries {
        let track = project
            .tracks
            .get_mut(&entry.track_id)
            .ok_or(TrackBatchError::TrackNotFound(entry.track_id.get()))?;
        before.push(TrackBatchSnapshot::capture(track));
        track.gain_db =
            GainDb::new(entry.new_gain_db).map_err(|_| TrackBatchError::GainOutOfRange {
                track_id: entry.track_id.get(),
                resulting_db: format!("{:.2}", entry.new_gain_db),
            })?;
        after.push(TrackBatchSnapshot::capture(track));
    }
    Ok(TrackBatchUndoRecord {
        label: format!(
            "批量增益微调 {:+.1} dB（{} 条轨道）",
            adjust.delta_db,
            entries.len()
        ),
        before,
        after,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PanSpreadSpec {
    pub width: f64,
    pub center_pan: f64,
    pub alternate_sides: bool,
}

impl Default for PanSpreadSpec {
    fn default() -> Self {
        Self {
            width: 0.8,
            center_pan: 0.0,
            alternate_sides: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PanPreviewEntry {
    pub track_id: TrackId,
    pub old_pan: f64,
    pub new_pan: f64,
}

pub fn compute_symmetric_pan_spread(
    count: usize,
    spec: PanSpreadSpec,
) -> Result<Vec<f64>, TrackBatchError> {
    if !spec.width.is_finite()
        || !spec.center_pan.is_finite()
        || !(0.0..=1.0).contains(&spec.width)
        || !(MIN_TRACK_PAN..=MAX_TRACK_PAN).contains(&spec.center_pan)
    {
        return Err(TrackBatchError::InvalidPanSpread);
    }
    if count == 0 {
        return Ok(Vec::new());
    }
    if count == 1 {
        let val = if spec.center_pan == 0.0 {
            0.0
        } else {
            spec.center_pan
        };
        return Ok(vec![val]);
    }

    let mut offsets = vec![0.0_f64; count];
    let denom = (count - 1) as f64;
    let half = count / 2;
    for i in 0..half {
        let normalized = -1.0 + (2.0 * (i as f64)) / denom;
        let magnitude = normalized * spec.width;
        offsets[i] = magnitude;
        offsets[count - 1 - i] = -magnitude;
    }
    if count % 2 == 1 {
        offsets[half] = 0.0;
    }

    let ordered = if spec.alternate_sides {
        let mut alt = Vec::with_capacity(count);
        let mut left = 0usize;
        let mut right = count - 1;
        while left < right {
            alt.push(offsets[left]);
            alt.push(offsets[right]);
            left += 1;
            right -= 1;
        }
        if left == right {
            alt.push(offsets[left]);
        }
        alt
    } else {
        offsets
    };

    let mut result = Vec::with_capacity(count);
    for off in ordered {
        let pan = (spec.center_pan + off).clamp(MIN_TRACK_PAN, MAX_TRACK_PAN);
        result.push(if pan == 0.0 { 0.0 } else { pan });
    }
    Ok(result)
}

pub fn preview_pan_spread(
    project: &Project,
    track_ids: &[TrackId],
    spec: PanSpreadSpec,
) -> Result<Vec<PanPreviewEntry>, TrackBatchError> {
    if track_ids.is_empty() {
        return Err(TrackBatchError::EmptyTrackSelection);
    }
    let mut ordered = Vec::with_capacity(track_ids.len());
    let mut seen = BTreeSet::new();
    for &id in track_ids {
        if !project.tracks.contains_key(&id) {
            return Err(TrackBatchError::TrackNotFound(id.get()));
        }
        if seen.insert(id) {
            ordered.push(id);
        }
    }
    let pans = compute_symmetric_pan_spread(ordered.len(), spec)?;
    let mut out = Vec::with_capacity(ordered.len());
    for (id, new_pan) in ordered.into_iter().zip(pans) {
        let track = project
            .tracks
            .get(&id)
            .ok_or(TrackBatchError::TrackNotFound(id.get()))?;
        out.push(PanPreviewEntry {
            track_id: id,
            old_pan: track.pan.get(),
            new_pan,
        });
    }
    Ok(out)
}

pub fn apply_pan_spread(
    project: &mut Project,
    track_ids: &[TrackId],
    spec: PanSpreadSpec,
) -> Result<TrackBatchUndoRecord, TrackBatchError> {
    let entries = preview_pan_spread(project, track_ids, spec)?;
    let mut before = Vec::with_capacity(entries.len());
    let mut after = Vec::with_capacity(entries.len());
    for entry in &entries {
        let track = project
            .tracks
            .get_mut(&entry.track_id)
            .ok_or(TrackBatchError::TrackNotFound(entry.track_id.get()))?;
        before.push(TrackBatchSnapshot::capture(track));
        track.pan = Pan::new(entry.new_pan).map_err(|_| TrackBatchError::InvalidPanSpread)?;
        after.push(TrackBatchSnapshot::capture(track));
    }
    Ok(TrackBatchUndoRecord {
        label: format!(
            "声像扇形展开 {:.0}%（{} 条轨道）",
            spec.width * 100.0,
            entries.len()
        ),
        before,
        after,
    })
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackVisibilityFilter {
    pub hide_empty: bool,
    pub hide_muted: bool,
    pub hide_frozen: bool,
    pub categories: BTreeSet<TrackInstrumentCategory>,
    pub search_query: String,
}

impl TrackVisibilityFilter {
    pub fn is_empty_track(track: &Track) -> bool {
        track.clips.is_empty() && track.audio_clips.is_empty()
    }

    pub fn matches_track(&self, track: &Track) -> bool {
        if self.hide_empty && Self::is_empty_track(track) {
            return false;
        }
        if self.hide_muted && track.mute {
            return false;
        }
        if self.hide_frozen && track.freeze_state.is_frozen() {
            return false;
        }
        if !self.categories.is_empty() {
            let category = TrackInstrumentCategory::infer_from_track(track);
            if !self.categories.contains(&category) {
                return false;
            }
        }
        let needle = self.search_query.trim().to_ascii_lowercase();
        needle.is_empty() || track.name.as_str().to_ascii_lowercase().contains(&needle)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackVisibilitySummary {
    pub total_tracks: usize,
    pub visible_track_ids: Vec<TrackId>,
    pub hidden_track_ids: Vec<TrackId>,
}

pub fn evaluate_track_visibility(
    project: &Project,
    filter: &TrackVisibilityFilter,
) -> TrackVisibilitySummary {
    let mut visible_track_ids = Vec::new();
    let mut hidden_track_ids = Vec::new();
    for (&track_id, track) in &project.tracks {
        if filter.matches_track(track) {
            visible_track_ids.push(track_id);
        } else {
            hidden_track_ids.push(track_id);
        }
    }
    TrackVisibilitySummary {
        total_tracks: project.tracks.len(),
        visible_track_ids,
        hidden_track_ids,
    }
}

pub fn apply_track_visibility_flags(
    project: &mut Project,
    filter: &TrackVisibilityFilter,
) -> TrackBatchUndoRecord {
    let summary = evaluate_track_visibility(project, filter);
    let hidden_set: BTreeSet<TrackId> = summary.hidden_track_ids.iter().copied().collect();
    let mut before = Vec::with_capacity(project.tracks.len());
    let mut after = Vec::with_capacity(project.tracks.len());
    for (&track_id, track) in &mut project.tracks {
        before.push(TrackBatchSnapshot::capture(track));
        let hidden = hidden_set.contains(&track_id);
        if hidden {
            track.extra_fields.insert(
                TRACK_HIDDEN_EXTRA_KEY.to_string(),
                serde_json::Value::Bool(true),
            );
        } else {
            track.extra_fields.remove(TRACK_HIDDEN_EXTRA_KEY);
        }
        after.push(TrackBatchSnapshot::capture(track));
    }
    TrackBatchUndoRecord {
        label: format!(
            "应用可见性筛选（显示 {} / 隐藏 {}）",
            summary.visible_track_ids.len(),
            summary.hidden_track_ids.len()
        ),
        before,
        after,
    }
}
