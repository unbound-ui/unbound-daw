use serde::{Deserialize, Serialize};

use super::blob_segmenter::PlannedPitchBlob;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScalePlanConfig {
    pub root_pc: u8,
    pub scale_mask_12: u16,
    pub correction_strength: f32,
    pub retune_speed_ms: f32,
    pub vibrato_preserve: f32,
}

impl Default for ScalePlanConfig {
    fn default() -> Self {
        Self {
            root_pc: 0,
            scale_mask_12: 0x0AB5,
            correction_strength: 1.0,
            retune_speed_ms: 20.0,
            vibrato_preserve: 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonyVoicePlanRule {
    pub enabled: bool,
    pub scale_degree_offset: i8,
    pub fallback_semitones: i8,
    pub min_midi_note: u8,
    pub max_midi_note: u8,
}

impl Default for HarmonyVoicePlanRule {
    fn default() -> Self {
        Self {
            enabled: false,
            scale_degree_offset: 0,
            fallback_semitones: 0,
            min_midi_note: 36,
            max_midi_note: 96,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedHarmonyBlob {
    pub source_blob_index: u32,
    pub voice_index: u8,
    pub target_midi_cents: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonyArrangementPlan {
    pub lead_corrected_cents: Vec<i32>,
    pub voice_tracks: [Vec<PlannedHarmonyBlob>; 4],
}

fn build_scale_notes(root_pc: u8, scale_mask_12: u16) -> Vec<i32> {
    let root = (root_pc % 12) as i32;
    let mask = if (scale_mask_12 & 0x0FFF) == 0 {
        0x0FFF
    } else {
        scale_mask_12 & 0x0FFF
    };
    let mut notes = Vec::with_capacity(128);
    for midi in 0..=127_i32 {
        let rel = (midi - root).rem_euclid(12) as u16;
        if (mask & (1u16 << rel)) != 0 {
            notes.push(midi);
        }
    }
    notes
}

fn nearest_scale_index(scale_notes: &[i32], target_cents: i32) -> usize {
    let mut best_idx = 0usize;
    let mut best_dist = i32::MAX;
    for (idx, &note) in scale_notes.iter().enumerate() {
        let dist = (note * 100 - target_cents).abs();
        if dist < best_dist {
            best_dist = dist;
            best_idx = idx;
        }
    }
    best_idx
}

fn clamp_index_to_midi_range(
    scale_notes: &[i32],
    idx: usize,
    min_note: i32,
    max_note: i32,
) -> usize {
    let lo = min_note.min(max_note);
    let hi = min_note.max(max_note);
    let mut cur = idx.min(scale_notes.len().saturating_sub(1));
    if scale_notes[cur] >= lo && scale_notes[cur] <= hi {
        return cur;
    }
    if scale_notes[cur] < lo {
        while cur + 1 < scale_notes.len() && scale_notes[cur] < lo {
            cur += 1;
        }
        if scale_notes[cur] <= hi {
            return cur;
        }
    } else {
        while cur > 0 && scale_notes[cur] > hi {
            cur -= 1;
        }
        if scale_notes[cur] >= lo {
            return cur;
        }
    }
    let mid_cents = ((lo + hi) / 2) * 100;
    nearest_scale_index(scale_notes, mid_cents)
}

pub fn plan_scale_and_harmony(
    blobs: &[PlannedPitchBlob],
    scale: &ScalePlanConfig,
    voices: &[HarmonyVoicePlanRule; 4],
) -> HarmonyArrangementPlan {
    let scale_notes = build_scale_notes(scale.root_pc, scale.scale_mask_12);
    let strength = scale.correction_strength.clamp(0.0, 1.0) as f64;
    let retune_ms = scale.retune_speed_ms.max(0.0) as f64;

    let mut lead_corrected_cents = Vec::with_capacity(blobs.len());
    let mut voice_tracks: [Vec<PlannedHarmonyBlob>; 4] =
        [Vec::new(), Vec::new(), Vec::new(), Vec::new()];

    if scale_notes.is_empty() {
        return HarmonyArrangementPlan {
            lead_corrected_cents,
            voice_tracks,
        };
    }

    let mut enabled_order: Vec<usize> = (0..4).filter(|&v| voices[v].enabled).collect();
    enabled_order.sort_by_key(|&v| {
        (
            voices[v].scale_degree_offset,
            voices[v].fallback_semitones,
            v,
        )
    });

    let mut prev_delta = 0.0_f64;
    for (b_i, blob) in blobs.iter().enumerate() {
        let lead_scale_idx = nearest_scale_index(&scale_notes, blob.center_midi_cents);
        let target_scale_cents = scale_notes[lead_scale_idx] * 100;
        let raw_delta = strength * (target_scale_cents - blob.center_midi_cents) as f64;
        let smoothed_delta = if b_i == 0 || retune_ms <= 0.1 {
            raw_delta
        } else {
            let span_frames = blob.end_frame.saturating_sub(blob.start_frame).max(1);
            let dt_ms = (span_frames as f64 / 44.1).max(1.0);
            let alpha = 1.0 - (-dt_ms / retune_ms).exp();
            alpha * raw_delta + (1.0 - alpha) * prev_delta
        };
        prev_delta = smoothed_delta;

        let lead_cents = (blob.center_midi_cents as f64 + smoothed_delta).round() as i32;
        lead_corrected_cents.push(lead_cents);

        let lead_note = scale_notes[lead_scale_idx];
        let mut planned_indices = [0usize; 4];

        for &v in &enabled_order {
            let rule = &voices[v];
            let initial_idx = if rule.scale_degree_offset != 0 {
                let shifted = lead_scale_idx as isize + rule.scale_degree_offset as isize;
                shifted.clamp(0, (scale_notes.len() - 1) as isize) as usize
            } else {
                let raw_target_cents = (lead_note + rule.fallback_semitones as i32) * 100;
                nearest_scale_index(&scale_notes, raw_target_cents)
            };

            let mut idx = clamp_index_to_midi_range(
                &scale_notes,
                initial_idx,
                rule.min_midi_note as i32,
                rule.max_midi_note as i32,
            );

            if (scale_notes[idx] - lead_note).abs() == 1 {
                if scale_notes[idx] > lead_note && idx + 1 < scale_notes.len() {
                    let candidate = idx + 1;
                    if scale_notes[candidate] <= rule.max_midi_note as i32 {
                        idx = candidate;
                    }
                } else if scale_notes[idx] < lead_note && idx > 0 {
                    let candidate = idx - 1;
                    if scale_notes[candidate] >= rule.min_midi_note as i32 {
                        idx = candidate;
                    }
                }
            }

            planned_indices[v] = idx;
        }

        for pair in enabled_order.windows(2) {
            let lo_v = pair[0];
            let hi_v = pair[1];
            if planned_indices[hi_v] < planned_indices[lo_v] {
                let target_idx = planned_indices[lo_v];
                if scale_notes[target_idx] <= voices[hi_v].max_midi_note as i32 {
                    planned_indices[hi_v] = target_idx;
                } else {
                    planned_indices[lo_v] = planned_indices[hi_v];
                }
            }
            if (scale_notes[planned_indices[hi_v]] - scale_notes[planned_indices[lo_v]]).abs() == 1
            {
                if planned_indices[hi_v] + 1 < scale_notes.len()
                    && scale_notes[planned_indices[hi_v] + 1] <= voices[hi_v].max_midi_note as i32
                {
                    planned_indices[hi_v] += 1;
                } else if planned_indices[lo_v] > 0
                    && scale_notes[planned_indices[lo_v] - 1] >= voices[lo_v].min_midi_note as i32
                {
                    planned_indices[lo_v] -= 1;
                }
            }
        }

        for pair in enabled_order.windows(2) {
            let lo_v = pair[0];
            let hi_v = pair[1];
            if planned_indices[hi_v] < planned_indices[lo_v] {
                planned_indices[hi_v] = planned_indices[lo_v];
            }
        }

        for &v in &enabled_order {
            let note = scale_notes[planned_indices[v]];
            voice_tracks[v].push(PlannedHarmonyBlob {
                source_blob_index: blob.blob_index,
                voice_index: v as u8,
                target_midi_cents: note * 100,
            });
        }
    }

    HarmonyArrangementPlan {
        lead_corrected_cents,
        voice_tracks,
    }
}
