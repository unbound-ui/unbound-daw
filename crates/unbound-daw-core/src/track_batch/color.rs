use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::folder_vca::{TrackFolderId, collect_folder_descendant_tracks, load_project_folder_vca};
use crate::id::TrackId;
use crate::model::Project;

use super::types::{
    MAX_TRACK_BATCH_COLOR_INDEX, TRACK_BATCH_PALETTE_COUNT, TrackBatchError, TrackBatchSnapshot,
    TrackBatchUndoRecord, TrackInstrumentCategory, effective_track_color_index,
    write_track_color_index,
};

pub const DARK_THEME_SURFACE_RGBA: [u8; 4] = [24, 27, 34, 255];
pub const LIGHT_THEME_SURFACE_RGBA: [u8; 4] = [245, 247, 250, 255];
pub const MIN_THEME_CONTRAST_RATIO: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackBatchColorSpec {
    pub index: u8,
    pub name: &'static str,
    pub dark_rgba: [u8; 4],
    pub light_rgba: [u8; 4],
}

pub const TRACK_BATCH_PALETTE: [TrackBatchColorSpec; TRACK_BATCH_PALETTE_COUNT] = [
    TrackBatchColorSpec {
        index: 0,
        name: "钴蓝",
        dark_rgba: [64, 148, 255, 255],
        light_rgba: [18, 92, 196, 255],
    },
    TrackBatchColorSpec {
        index: 1,
        name: "天青",
        dark_rgba: [56, 189, 248, 255],
        light_rgba: [2, 108, 161, 255],
    },
    TrackBatchColorSpec {
        index: 2,
        name: "碧绿",
        dark_rgba: [45, 212, 191, 255],
        light_rgba: [13, 122, 110, 255],
    },
    TrackBatchColorSpec {
        index: 3,
        name: "薄荷",
        dark_rgba: [52, 211, 153, 255],
        light_rgba: [15, 124, 84, 255],
    },
    TrackBatchColorSpec {
        index: 4,
        name: "翠绿",
        dark_rgba: [74, 222, 128, 255],
        light_rgba: [21, 128, 61, 255],
    },
    TrackBatchColorSpec {
        index: 5,
        name: "青柠",
        dark_rgba: [163, 230, 53, 255],
        light_rgba: [77, 124, 15, 255],
    },
    TrackBatchColorSpec {
        index: 6,
        name: "琥珀",
        dark_rgba: [250, 204, 21, 255],
        light_rgba: [146, 98, 6, 255],
    },
    TrackBatchColorSpec {
        index: 7,
        name: "暖橙",
        dark_rgba: [251, 146, 60, 255],
        light_rgba: [178, 74, 12, 255],
    },
    TrackBatchColorSpec {
        index: 8,
        name: "绯红",
        dark_rgba: [248, 113, 113, 255],
        light_rgba: [185, 28, 28, 255],
    },
    TrackBatchColorSpec {
        index: 9,
        name: "玫红",
        dark_rgba: [251, 113, 133, 255],
        light_rgba: [190, 18, 60, 255],
    },
    TrackBatchColorSpec {
        index: 10,
        name: "粉紫",
        dark_rgba: [244, 114, 182, 255],
        light_rgba: [172, 24, 102, 255],
    },
    TrackBatchColorSpec {
        index: 11,
        name: "兰紫",
        dark_rgba: [216, 132, 252, 255],
        light_rgba: [126, 34, 206, 255],
    },
    TrackBatchColorSpec {
        index: 12,
        name: "薰衣草",
        dark_rgba: [167, 139, 250, 255],
        light_rgba: [91, 33, 182, 255],
    },
    TrackBatchColorSpec {
        index: 13,
        name: "靛青",
        dark_rgba: [129, 140, 248, 255],
        light_rgba: [55, 48, 163, 255],
    },
    TrackBatchColorSpec {
        index: 14,
        name: "暖棕",
        dark_rgba: [196, 168, 142, 255],
        light_rgba: [112, 82, 56, 255],
    },
    TrackBatchColorSpec {
        index: 15,
        name: "石板灰",
        dark_rgba: [168, 178, 194, 255],
        light_rgba: [78, 88, 104, 255],
    },
];

pub fn palette_spec(index: u8) -> Result<TrackBatchColorSpec, TrackBatchError> {
    if index > MAX_TRACK_BATCH_COLOR_INDEX {
        return Err(TrackBatchError::InvalidColorIndex(index));
    }
    Ok(TRACK_BATCH_PALETTE[index as usize])
}

pub fn relative_luminance(rgba: [u8; 4]) -> f32 {
    let channel = |v: u8| -> f32 {
        let s = f32::from(v) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(rgba[0]) + 0.7152 * channel(rgba[1]) + 0.0722 * channel(rgba[2])
}

pub fn contrast_ratio(fg: [u8; 4], bg: [u8; 4]) -> f32 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BatchColorMode {
    ByInstrumentCategory,
    Gradient {
        start_color_index: u8,
        end_color_index: u8,
    },
    FolderInherit {
        folder_id: TrackFolderId,
        step_stride: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColorPreviewEntry {
    pub track_id: TrackId,
    pub old_color_index: u8,
    pub new_color_index: u8,
}

pub fn interpolate_palette_gradient(
    start_index: u8,
    end_index: u8,
    count: usize,
) -> Result<Vec<u8>, TrackBatchError> {
    if start_index > MAX_TRACK_BATCH_COLOR_INDEX {
        return Err(TrackBatchError::InvalidColorIndex(start_index));
    }
    if end_index > MAX_TRACK_BATCH_COLOR_INDEX {
        return Err(TrackBatchError::InvalidColorIndex(end_index));
    }
    if count == 0 {
        return Ok(Vec::new());
    }
    if count == 1 {
        return Ok(vec![start_index]);
    }
    let start_f = f64::from(start_index);
    let end_f = f64::from(end_index);
    let denom = (count - 1) as f64;
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let t = (idx as f64) / denom;
        let value = (start_f + (end_f - start_f) * t).round();
        let clamped = value.clamp(0.0, f64::from(MAX_TRACK_BATCH_COLOR_INDEX)) as u8;
        out.push(clamped);
    }
    Ok(out)
}

pub fn preview_batch_color(
    project: &Project,
    track_ids: &[TrackId],
    mode: BatchColorMode,
) -> Result<Vec<ColorPreviewEntry>, TrackBatchError> {
    match mode {
        BatchColorMode::ByInstrumentCategory => {
            if track_ids.is_empty() {
                return Err(TrackBatchError::EmptyTrackSelection);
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
                let category = TrackInstrumentCategory::infer_from_track(track);
                let old_color_index = effective_track_color_index(track);
                let new_color_index = category.default_color_index();
                out.push(ColorPreviewEntry {
                    track_id: id,
                    old_color_index,
                    new_color_index,
                });
            }
            Ok(out)
        }
        BatchColorMode::Gradient {
            start_color_index,
            end_color_index,
        } => {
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
            let colors =
                interpolate_palette_gradient(start_color_index, end_color_index, ordered.len())?;
            let mut out = Vec::with_capacity(ordered.len());
            for (id, new_color_index) in ordered.into_iter().zip(colors) {
                let track = project
                    .tracks
                    .get(&id)
                    .ok_or(TrackBatchError::TrackNotFound(id.get()))?;
                out.push(ColorPreviewEntry {
                    track_id: id,
                    old_color_index: effective_track_color_index(track),
                    new_color_index,
                });
            }
            Ok(out)
        }
        BatchColorMode::FolderInherit {
            folder_id,
            step_stride,
        } => {
            let folder_state = load_project_folder_vca(project)
                .map_err(|err| TrackBatchError::FolderStateLoadFailed(err.to_string()))?;
            let folder = folder_state
                .folders
                .get(&folder_id)
                .ok_or(TrackBatchError::FolderNotFound(folder_id.get()))?;
            let base = folder.color_index % (TRACK_BATCH_PALETTE_COUNT as u8);
            let descendants = collect_folder_descendant_tracks(&folder_state, folder_id)
                .map_err(|err| TrackBatchError::FolderStateLoadFailed(err.to_string()))?;
            if descendants.is_empty() {
                return Err(TrackBatchError::EmptyTrackSelection);
            }
            let stride = step_stride.min(3);
            let mut out = Vec::with_capacity(descendants.len());
            for (idx, id) in descendants.into_iter().enumerate() {
                let track = project
                    .tracks
                    .get(&id)
                    .ok_or(TrackBatchError::TrackNotFound(id.get()))?;
                let offset = if stride == 0 {
                    0u8
                } else {
                    ((idx as u8) % 3).saturating_mul(stride)
                };
                let new_color_index =
                    (base.saturating_add(offset)) % (TRACK_BATCH_PALETTE_COUNT as u8);
                out.push(ColorPreviewEntry {
                    track_id: id,
                    old_color_index: effective_track_color_index(track),
                    new_color_index,
                });
            }
            Ok(out)
        }
    }
}

pub fn apply_batch_color(
    project: &mut Project,
    track_ids: &[TrackId],
    mode: BatchColorMode,
) -> Result<TrackBatchUndoRecord, TrackBatchError> {
    let entries = preview_batch_color(project, track_ids, mode)?;
    let mut before = Vec::with_capacity(entries.len());
    let mut after = Vec::with_capacity(entries.len());
    for entry in &entries {
        let track = project
            .tracks
            .get_mut(&entry.track_id)
            .ok_or(TrackBatchError::TrackNotFound(entry.track_id.get()))?;
        before.push(TrackBatchSnapshot::capture(track));
        write_track_color_index(track, entry.new_color_index)?;
        after.push(TrackBatchSnapshot::capture(track));
    }
    Ok(TrackBatchUndoRecord {
        label: format!("批量配色 {} 条轨道", entries.len()),
        before,
        after,
    })
}
