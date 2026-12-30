use std::collections::{BTreeMap, BTreeSet};

use super::model::{
    ConflictSeverity, DivisiAssignedNote, DivisiVoiceTarget, VoicingConflict, VoicingConflictKind,
};

pub const DEFAULT_CROSSING_MIN_DURATION_TICKS: u64 = 240;
pub const LOW_INTERVAL_LIMIT_CEILING_PITCH: u8 = 48;
pub const DENSE_CLUSTER_MIN_VOICES: usize = 4;

#[derive(Debug, Clone)]
struct ActiveCrossing {
    start_tick: u64,
    duration_ticks: u64,
    high_pitch: u8,
    low_pitch: u8,
}

#[derive(Debug, Clone)]
struct ActiveLowMud {
    start_tick: u64,
    section_a: String,
    section_b: String,
    name_a: String,
    name_b: String,
    pitch_a: u8,
    pitch_b: u8,
}

#[derive(Debug, Clone)]
struct ActiveCluster {
    start_tick: u64,
    max_voices: usize,
    primary_section_id: String,
    secondary_section_id: Option<String>,
    min_pitch: u8,
    max_pitch: u8,
}

pub fn audit_orchestral_voicing(
    assigned_notes: &[DivisiAssignedNote],
    targets: &[DivisiVoiceTarget],
    crossing_min_duration_ticks: u64,
) -> Vec<VoicingConflict> {
    if assigned_notes.is_empty() {
        return Vec::new();
    }

    let target_map: BTreeMap<&str, &DivisiVoiceTarget> = targets
        .iter()
        .map(|target| (target.section_id.as_str(), target))
        .collect();

    let mut conflicts = Vec::new();
    audit_ranges(assigned_notes, &target_map, &mut conflicts);
    audit_time_slices(
        assigned_notes,
        &target_map,
        crossing_min_duration_ticks,
        &mut conflicts,
    );

    conflicts.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| severity_order(b.severity).cmp(&severity_order(a.severity)))
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.primary_section_id.cmp(&b.primary_section_id))
            .then_with(|| a.secondary_section_id.cmp(&b.secondary_section_id))
            .then_with(|| a.pitch_a.cmp(&b.pitch_a))
            .then_with(|| a.pitch_b.cmp(&b.pitch_b))
    });

    conflicts
}

const fn severity_order(severity: ConflictSeverity) -> u8 {
    match severity {
        ConflictSeverity::Info => 0,
        ConflictSeverity::Warning => 1,
        ConflictSeverity::Error => 2,
    }
}

fn audit_ranges(
    assigned_notes: &[DivisiAssignedNote],
    target_map: &BTreeMap<&str, &DivisiVoiceTarget>,
    conflicts: &mut Vec<VoicingConflict>,
) {
    for note in assigned_notes {
        let Some(target) = target_map.get(note.section_id.as_str()) else {
            continue;
        };

        if note.pitch < target.playable_min || note.pitch > target.playable_max {
            let suggestion = if note.pitch < target.playable_min {
                "建议将该音符上移八度，或改派至更低音域声部演奏".to_string()
            } else {
                "建议将该音符下移八度，或改派至更高音域声部演奏".to_string()
            };
            conflicts.push(VoicingConflict {
                kind: VoicingConflictKind::RangeOutOfBounds,
                severity: ConflictSeverity::Error,
                tick: note.start_tick,
                primary_section_id: target.section_id.clone(),
                secondary_section_id: None,
                pitch_a: note.pitch,
                pitch_b: None,
                summary_zh: format!(
                    "{} 音高 {} 超出物理可演奏音域（{}–{}）",
                    target.display_name_zh, note.pitch, target.playable_min, target.playable_max
                ),
                suggestion_zh: suggestion,
            });
        } else if note.pitch < target.safe_min || note.pitch > target.safe_max {
            let zone_desc = if note.pitch < target.safe_min {
                "极低警示音区"
            } else {
                "极高警示音区"
            };
            conflicts.push(VoicingConflict {
                kind: VoicingConflictKind::RangeExtremeWarning,
                severity: ConflictSeverity::Warning,
                tick: note.start_tick,
                primary_section_id: target.section_id.clone(),
                secondary_section_id: None,
                pitch_a: note.pitch,
                pitch_b: None,
                summary_zh: format!(
                    "{} 音高 {} 落入{}（安全音域 {}–{}）",
                    target.display_name_zh, note.pitch, zone_desc, target.safe_min, target.safe_max
                ),
                suggestion_zh: "建议适当调整声部把位、控制演奏力度或由相邻声部接替".to_string(),
            });
        }
    }
}

fn audit_time_slices(
    assigned_notes: &[DivisiAssignedNote],
    target_map: &BTreeMap<&str, &DivisiVoiceTarget>,
    crossing_min_duration_ticks: u64,
    conflicts: &mut Vec<VoicingConflict>,
) {
    let mut boundaries = BTreeSet::new();
    for note in assigned_notes {
        if note.duration_ticks == 0 {
            continue;
        }
        boundaries.insert(note.start_tick);
        boundaries.insert(note.start_tick.saturating_add(note.duration_ticks));
    }

    let boundary_vec: Vec<u64> = boundaries.into_iter().collect();
    let mut active_crossings: BTreeMap<(String, String), ActiveCrossing> = BTreeMap::new();
    let mut active_low_muds: BTreeMap<(String, String, u8, u8), ActiveLowMud> = BTreeMap::new();
    let mut active_clusters: BTreeMap<u8, ActiveCluster> = BTreeMap::new();

    for window in boundary_vec.windows(2) {
        let t0 = window[0];
        let t1 = window[1];
        if t1 <= t0 {
            continue;
        }
        let slice_len = t1 - t0;

        let active: Vec<&DivisiAssignedNote> = assigned_notes
            .iter()
            .filter(|note| {
                note.duration_ticks > 0
                    && note.start_tick <= t0
                    && t1 <= note.start_tick.saturating_add(note.duration_ticks)
            })
            .collect();

        update_crossings(
            t0,
            slice_len,
            &active,
            target_map,
            crossing_min_duration_ticks,
            &mut active_crossings,
            conflicts,
        );
        update_low_interval_mud(t0, &active, target_map, &mut active_low_muds, conflicts);
        update_dense_clusters(t0, &active, target_map, &mut active_clusters, conflicts);
    }

    for ((high_id, low_id), entry) in active_crossings {
        emit_crossing_if_qualifies(
            &high_id,
            &low_id,
            &entry,
            target_map,
            crossing_min_duration_ticks,
            conflicts,
        );
    }
    for entry in active_low_muds.into_values() {
        emit_low_mud(entry, conflicts);
    }
    for (octave, entry) in active_clusters {
        emit_dense_cluster(octave, entry, conflicts);
    }
}

fn update_crossings(
    t0: u64,
    slice_len: u64,
    active: &[&DivisiAssignedNote],
    target_map: &BTreeMap<&str, &DivisiVoiceTarget>,
    crossing_min_duration_ticks: u64,
    active_crossings: &mut BTreeMap<(String, String), ActiveCrossing>,
    conflicts: &mut Vec<VoicingConflict>,
) {
    let mut section_bounds: BTreeMap<&str, (u16, u8, u8)> = BTreeMap::new();
    for note in active {
        let Some(target) = target_map.get(note.section_id.as_str()) else {
            continue;
        };
        section_bounds
            .entry(target.section_id.as_str())
            .and_modify(|(_, min_p, max_p)| {
                if note.pitch < *min_p {
                    *min_p = note.pitch;
                }
                if note.pitch > *max_p {
                    *max_p = note.pitch;
                }
            })
            .or_insert((target.rank_order, note.pitch, note.pitch));
    }

    let mut ordered_sections: Vec<(&str, u16, u8, u8)> = section_bounds
        .into_iter()
        .map(|(id, (rank, min_p, max_p))| (id, rank, min_p, max_p))
        .collect();
    ordered_sections.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(b.0)));

    let mut current_pairs = BTreeSet::new();
    for i in 0..ordered_sections.len() {
        for j in (i + 1)..ordered_sections.len() {
            let (high_id, high_rank, high_min, _) = ordered_sections[i];
            let (low_id, low_rank, _, low_max) = ordered_sections[j];
            if high_rank < low_rank && low_max > high_min {
                let key = (high_id.to_string(), low_id.to_string());
                current_pairs.insert(key.clone());
                active_crossings
                    .entry(key)
                    .and_modify(|entry| {
                        entry.duration_ticks = entry.duration_ticks.saturating_add(slice_len);
                    })
                    .or_insert(ActiveCrossing {
                        start_tick: t0,
                        duration_ticks: slice_len,
                        high_pitch: high_min,
                        low_pitch: low_max,
                    });
            }
        }
    }

    let ended_keys: Vec<(String, String)> = active_crossings
        .keys()
        .filter(|key| !current_pairs.contains(*key))
        .cloned()
        .collect();

    for key in ended_keys {
        if let Some(entry) = active_crossings.remove(&key) {
            emit_crossing_if_qualifies(
                &key.0,
                &key.1,
                &entry,
                target_map,
                crossing_min_duration_ticks,
                conflicts,
            );
        }
    }
}

fn emit_crossing_if_qualifies(
    high_id: &str,
    low_id: &str,
    entry: &ActiveCrossing,
    target_map: &BTreeMap<&str, &DivisiVoiceTarget>,
    crossing_min_duration_ticks: u64,
    conflicts: &mut Vec<VoicingConflict>,
) {
    if entry.duration_ticks < crossing_min_duration_ticks {
        return;
    }
    let high_name = target_map
        .get(high_id)
        .map(|t| t.display_name_zh.as_str())
        .unwrap_or(high_id);
    let low_name = target_map
        .get(low_id)
        .map(|t| t.display_name_zh.as_str())
        .unwrap_or(low_id);
    conflicts.push(VoicingConflict {
        kind: VoicingConflictKind::VoiceCrossing,
        severity: ConflictSeverity::Warning,
        tick: entry.start_tick,
        primary_section_id: high_id.to_string(),
        secondary_section_id: Some(low_id.to_string()),
        pitch_a: entry.high_pitch,
        pitch_b: Some(entry.low_pitch),
        summary_zh: format!(
            "{}（音高 {}）与 {}（音高 {}）发生声部交叉，持续 {} 刻",
            high_name, entry.high_pitch, low_name, entry.low_pitch, entry.duration_ticks
        ),
        suggestion_zh: "建议交换两声部对应音高，或启用自动配器拆分以消除声部交叉".to_string(),
    });
}

fn update_low_interval_mud(
    t0: u64,
    active: &[&DivisiAssignedNote],
    target_map: &BTreeMap<&str, &DivisiVoiceTarget>,
    active_low_muds: &mut BTreeMap<(String, String, u8, u8), ActiveLowMud>,
    conflicts: &mut Vec<VoicingConflict>,
) {
    let mut low_notes: Vec<&DivisiAssignedNote> = active
        .iter()
        .copied()
        .filter(|note| note.pitch < LOW_INTERVAL_LIMIT_CEILING_PITCH)
        .collect();
    low_notes.sort_by(|a, b| {
        a.pitch
            .cmp(&b.pitch)
            .then_with(|| a.section_id.cmp(&b.section_id))
            .then_with(|| a.sub_part_index.cmp(&b.sub_part_index))
    });

    let mut current_keys = BTreeSet::new();
    for pair in low_notes.windows(2) {
        let lower = pair[0];
        let upper = pair[1];
        let interval = upper.pitch.saturating_sub(lower.pitch);
        if interval == 0 {
            continue;
        }
        let max_mud_semitones = if lower.pitch < 36 { 7 } else { 4 };
        if interval <= max_mud_semitones {
            let key = (
                lower.section_id.clone(),
                upper.section_id.clone(),
                lower.pitch,
                upper.pitch,
            );
            current_keys.insert(key.clone());
            active_low_muds.entry(key).or_insert_with(|| {
                let name_a = target_map
                    .get(lower.section_id.as_str())
                    .map(|t| t.display_name_zh.clone())
                    .unwrap_or_else(|| lower.section_id.clone());
                let name_b = target_map
                    .get(upper.section_id.as_str())
                    .map(|t| t.display_name_zh.clone())
                    .unwrap_or_else(|| upper.section_id.clone());
                ActiveLowMud {
                    start_tick: t0,
                    section_a: lower.section_id.clone(),
                    section_b: upper.section_id.clone(),
                    name_a,
                    name_b,
                    pitch_a: lower.pitch,
                    pitch_b: upper.pitch,
                }
            });
        }
    }

    let ended: Vec<(String, String, u8, u8)> = active_low_muds
        .keys()
        .filter(|key| !current_keys.contains(*key))
        .cloned()
        .collect();
    for key in ended {
        if let Some(entry) = active_low_muds.remove(&key) {
            emit_low_mud(entry, conflicts);
        }
    }
}

fn emit_low_mud(entry: ActiveLowMud, conflicts: &mut Vec<VoicingConflict>) {
    let interval = entry.pitch_b.saturating_sub(entry.pitch_a);
    let secondary = if entry.section_a == entry.section_b {
        None
    } else {
        Some(entry.section_b)
    };
    conflicts.push(VoicingConflict {
        kind: VoicingConflictKind::LowIntervalMud,
        severity: ConflictSeverity::Warning,
        tick: entry.start_tick,
        primary_section_id: entry.section_a,
        secondary_section_id: secondary,
        pitch_a: entry.pitch_a,
        pitch_b: Some(entry.pitch_b),
        summary_zh: format!(
            "低音区 {}（音高 {}）与 {}（音高 {}）间距仅 {} 半音，低频声场易浑浊",
            entry.name_a, entry.pitch_a, entry.name_b, entry.pitch_b, interval
        ),
        suggestion_zh: "建议将上方低音移高八度，或采用开放和声排列拉开低音声部间距".to_string(),
    });
}

fn update_dense_clusters(
    t0: u64,
    active: &[&DivisiAssignedNote],
    target_map: &BTreeMap<&str, &DivisiVoiceTarget>,
    active_clusters: &mut BTreeMap<u8, ActiveCluster>,
    conflicts: &mut Vec<VoicingConflict>,
) {
    let mut by_octave: BTreeMap<u8, Vec<&DivisiAssignedNote>> = BTreeMap::new();
    for note in active {
        by_octave.entry(note.pitch / 12).or_default().push(*note);
    }

    let mut current_octaves = BTreeSet::new();
    for (octave, mut notes) in by_octave {
        let mut unique_voices = BTreeSet::new();
        for note in &notes {
            unique_voices.insert((note.section_id.as_str(), note.sub_part_index, note.pitch));
        }
        let voice_count = unique_voices.len();
        if voice_count >= DENSE_CLUSTER_MIN_VOICES {
            current_octaves.insert(octave);
            notes.sort_by(|a, b| {
                let ra = target_map
                    .get(a.section_id.as_str())
                    .map(|t| t.rank_order)
                    .unwrap_or(u16::MAX);
                let rb = target_map
                    .get(b.section_id.as_str())
                    .map(|t| t.rank_order)
                    .unwrap_or(u16::MAX);
                ra.cmp(&rb)
                    .then_with(|| a.section_id.cmp(&b.section_id))
                    .then_with(|| a.pitch.cmp(&b.pitch))
            });
            let min_pitch = notes.iter().map(|n| n.pitch).min().unwrap_or(0);
            let max_pitch = notes.iter().map(|n| n.pitch).max().unwrap_or(0);
            let primary_id = notes
                .first()
                .map(|n| n.section_id.clone())
                .unwrap_or_default();
            let secondary_id = notes
                .last()
                .map(|n| n.section_id.clone())
                .filter(|id| id != &primary_id);

            active_clusters
                .entry(octave)
                .and_modify(|entry| {
                    if voice_count > entry.max_voices {
                        entry.max_voices = voice_count;
                    }
                    if min_pitch < entry.min_pitch {
                        entry.min_pitch = min_pitch;
                    }
                    if max_pitch > entry.max_pitch {
                        entry.max_pitch = max_pitch;
                    }
                })
                .or_insert(ActiveCluster {
                    start_tick: t0,
                    max_voices: voice_count,
                    primary_section_id: primary_id,
                    secondary_section_id: secondary_id,
                    min_pitch,
                    max_pitch,
                });
        }
    }

    let ended: Vec<u8> = active_clusters
        .keys()
        .filter(|oct| !current_octaves.contains(*oct))
        .copied()
        .collect();
    for oct in ended {
        if let Some(entry) = active_clusters.remove(&oct) {
            emit_dense_cluster(oct, entry, conflicts);
        }
    }
}

fn emit_dense_cluster(octave: u8, entry: ActiveCluster, conflicts: &mut Vec<VoicingConflict>) {
    let severity = if entry.max_voices >= 6 {
        ConflictSeverity::Warning
    } else {
        ConflictSeverity::Info
    };
    let display_octave = (octave as i16) - 1;
    conflicts.push(VoicingConflict {
        kind: VoicingConflictKind::DenseRegisterCluster,
        severity,
        tick: entry.start_tick,
        primary_section_id: entry.primary_section_id,
        secondary_section_id: entry.secondary_section_id,
        pitch_a: entry.min_pitch,
        pitch_b: Some(entry.max_pitch),
        summary_zh: format!(
            "第 {} 八度频段同时并发 {} 个声部音符（音高 {}–{}），织体密度过高",
            display_octave, entry.max_voices, entry.min_pitch, entry.max_pitch
        ),
        suggestion_zh: "建议将部分内声部移至相邻八度或精简重叠音符以提升声场清晰度".to_string(),
    });
}
