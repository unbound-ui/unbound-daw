use crate::notation_layout::input_contract::{
    LayoutConfig, NotationDocument, NotationEvent, NotationEventKind, PartId,
};
use crate::notation_layout::metrics::{
    ACCIDENTAL_COLUMN_STEP, ACCIDENTAL_NOTE_GAP, LYRIC_MIN_GAP, MEASURE_PAD_LEFT,
    MEASURE_PAD_RIGHT, NOTEHEAD_WIDTH, SECOND_INTERVAL_OFFSET, VOICE_COLLISION_OFFSET,
    duration_quarters, estimate_text_width_sp,
};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub struct RhythmicColumn {
    pub onset_ticks: u64,
    pub duration_quarters: f64,
    pub min_width: f32,
    pub ideal_width: f32,
    pub stretchability: f32,
    pub left_clearance: f32,
    pub right_clearance: f32,
    pub x_offset: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasureSpacingMetrics {
    pub bar_index: u32,
    pub columns: Vec<RhythmicColumn>,
    pub column_index_by_tick: BTreeMap<u64, usize>,
    pub min_width: f32,
    pub ideal_width: f32,
    pub stretchability: f32,
}

pub fn gourlay_spacing(
    duration_q: f64,
    min_duration_q: f64,
    gourlay_scale: f32,
    gourlay_base_offset: f32,
) -> f32 {
    let safe_min = min_duration_q.max(0.0625);
    let ratio = (duration_q.max(safe_min) / safe_min).max(1.0);
    let log_val = ratio.log2() as f32;
    (gourlay_scale * (log_val + gourlay_base_offset)).max(NOTEHEAD_WIDTH * 1.4)
}

fn event_accidental_count(event: &NotationEvent) -> usize {
    match &event.kind {
        NotationEventKind::Note { pitch, .. } => usize::from(pitch.accidental.is_some()),
        NotationEventKind::Chord { pitches, .. } => {
            pitches.iter().filter(|p| p.accidental.is_some()).count()
        }
        NotationEventKind::Rest => 0,
    }
}

fn event_max_right_extent(event: &NotationEvent) -> f32 {
    match &event.kind {
        NotationEventKind::Note { .. } => NOTEHEAD_WIDTH + SECOND_INTERVAL_OFFSET * 0.5,
        NotationEventKind::Chord { pitches, .. } if pitches.len() > 1 => {
            NOTEHEAD_WIDTH + SECOND_INTERVAL_OFFSET + VOICE_COLLISION_OFFSET * 0.5
        }
        NotationEventKind::Chord { .. } => NOTEHEAD_WIDTH + 0.4,
        NotationEventKind::Rest => NOTEHEAD_WIDTH,
    }
}

pub fn compute_measure_spacing(
    doc: &NotationDocument,
    bar_index: u32,
    config: &LayoutConfig,
) -> MeasureSpacingMetrics {
    let mut onset_durations: BTreeMap<u64, f64> = BTreeMap::new();
    let mut onset_left_clearance: BTreeMap<u64, f32> = BTreeMap::new();
    let mut onset_right_clearance: BTreeMap<u64, f32> = BTreeMap::new();

    for part in doc.parts.values() {
        let Some(measure) = part.measures.iter().find(|m| m.bar_index == bar_index) else {
            continue;
        };
        for events in measure.voices.values() {
            for event in events {
                let dur = duration_quarters(event.duration_kind, event.dots, event.tuplet);
                onset_durations
                    .entry(event.onset_ticks)
                    .and_modify(|existing| {
                        if dur < *existing {
                            *existing = dur;
                        }
                    })
                    .or_insert(dur);

                let acc_count = event_accidental_count(event);
                let acc_clearance = if acc_count > 0 {
                    acc_count.min(4) as f32 * ACCIDENTAL_COLUMN_STEP + ACCIDENTAL_NOTE_GAP
                } else {
                    0.0
                };
                let left_c = NOTEHEAD_WIDTH * 0.5 + acc_clearance + 0.35;
                onset_left_clearance
                    .entry(event.onset_ticks)
                    .and_modify(|c| {
                        if left_c > *c {
                            *c = left_c;
                        }
                    })
                    .or_insert(left_c);

                let right_c =
                    event_max_right_extent(event) + if event.dots > 0 { 1.0 } else { 0.2 };
                onset_right_clearance
                    .entry(event.onset_ticks)
                    .and_modify(|c| {
                        if right_c > *c {
                            *c = right_c;
                        }
                    })
                    .or_insert(right_c);
            }
        }
    }

    let mut lyric_widths_by_part_tick: BTreeMap<(PartId, u64), f32> = BTreeMap::new();
    for lyric in doc.lyrics.values() {
        if lyric.bar_index != bar_index {
            continue;
        }
        let width = estimate_text_width_sp(&lyric.text, 0.62, 1.15)
            + if lyric.hyphen_to_next { 0.55 } else { 0.0 }
            + if lyric.extend_to_next { 0.85 } else { 0.0 };
        lyric_widths_by_part_tick
            .entry((lyric.part_id, lyric.onset_ticks))
            .and_modify(|w| {
                if width > *w {
                    *w = width;
                }
            })
            .or_insert(width);
        let half = width * 0.5 + LYRIC_MIN_GAP * 0.5;
        onset_left_clearance
            .entry(lyric.onset_ticks)
            .and_modify(|c| {
                if half > *c {
                    *c = half;
                }
            })
            .or_insert(half);
        onset_right_clearance
            .entry(lyric.onset_ticks)
            .and_modify(|c| {
                if half > *c {
                    *c = half;
                }
            })
            .or_insert(half);
    }

    if onset_durations.is_empty() {
        let min_width = MEASURE_PAD_LEFT + 6.0 + MEASURE_PAD_RIGHT;
        return MeasureSpacingMetrics {
            bar_index,
            columns: Vec::new(),
            column_index_by_tick: BTreeMap::new(),
            min_width,
            ideal_width: min_width + 2.0,
            stretchability: 1.0,
        };
    }

    let mut columns = Vec::with_capacity(onset_durations.len());
    let mut column_index_by_tick = BTreeMap::new();
    let ticks: Vec<u64> = onset_durations.keys().copied().collect();

    let mut cursor_x = MEASURE_PAD_LEFT;
    let mut total_min = MEASURE_PAD_LEFT;
    let mut total_stretch = 0.0_f32;

    for (idx, &tick) in ticks.iter().enumerate() {
        let dur_q = onset_durations.get(&tick).copied().unwrap_or(1.0);
        let left_c = onset_left_clearance.get(&tick).copied().unwrap_or(0.9);
        let right_c = onset_right_clearance.get(&tick).copied().unwrap_or(1.2);
        let step_ideal = gourlay_spacing(
            dur_q,
            config.min_duration_quarters,
            config.gourlay_scale,
            config.gourlay_base_offset,
        );
        let next_left = ticks
            .get(idx + 1)
            .and_then(|nt| onset_left_clearance.get(nt).copied())
            .unwrap_or(MEASURE_PAD_RIGHT);
        let mut min_col = (right_c + next_left).max(NOTEHEAD_WIDTH * 1.15);

        if let Some(&next_tick) = ticks.get(idx + 1) {
            for ((_pid, ltick), &lw) in &lyric_widths_by_part_tick {
                if *ltick == tick
                    && let Some(&next_lw) = lyric_widths_by_part_tick
                        .iter()
                        .find(|((_, t), _)| *t == next_tick)
                        .map(|(_, w)| w)
                {
                    let req = lw * 0.5 + next_lw * 0.5 + LYRIC_MIN_GAP + 0.25;
                    if req > min_col {
                        min_col = req;
                    }
                }
            }
        }

        let ideal_col = step_ideal.max(min_col);
        let stretch = (ideal_col * 0.65).max(0.4);
        if idx == 0 {
            cursor_x += left_c.max(0.6);
            total_min += left_c.max(0.6);
        }

        column_index_by_tick.insert(tick, idx);
        columns.push(RhythmicColumn {
            onset_ticks: tick,
            duration_quarters: dur_q,
            min_width: min_col,
            ideal_width: ideal_col,
            stretchability: stretch,
            left_clearance: left_c,
            right_clearance: right_c,
            x_offset: cursor_x,
        });

        cursor_x += ideal_col;
        total_min += min_col;
        total_stretch += stretch;
    }

    let ideal_width = cursor_x + MEASURE_PAD_RIGHT;
    let min_width = (total_min + MEASURE_PAD_RIGHT).min(ideal_width);

    MeasureSpacingMetrics {
        bar_index,
        columns,
        column_index_by_tick,
        min_width,
        ideal_width,
        stretchability: total_stretch.max(0.5),
    }
}

pub fn scale_measure_columns(metrics: &MeasureSpacingMetrics, target_width: f32) -> Vec<f32> {
    if metrics.columns.is_empty() {
        return Vec::new();
    }
    let first_x = metrics.columns[0].x_offset;
    let usable_ideal = (metrics.ideal_width - first_x - MEASURE_PAD_RIGHT).max(0.01);
    let usable_target = (target_width - first_x - MEASURE_PAD_RIGHT).max(0.01);
    let scale = usable_target / usable_ideal;

    let mut positions = Vec::with_capacity(metrics.columns.len());
    let mut cursor = first_x;
    for (idx, col) in metrics.columns.iter().enumerate() {
        positions.push(cursor);
        let advance = if scale >= 1.0 {
            col.ideal_width * scale
        } else {
            let scaled = col.ideal_width * scale;
            scaled.max(col.min_width * 0.98)
        };
        if idx + 1 < metrics.columns.len() {
            cursor += advance;
        }
    }
    positions
}
