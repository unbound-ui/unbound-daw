use crate::notation_layout::input_contract::{
    DurationKind, LayoutConfig, PartId, TimeSignatureSpec, VoiceLane,
};
use crate::notation_layout::ir::{PlacedBeam, PlacedNotehead, PlacedStem, StemDirection};
use crate::notation_layout::metrics::{
    BEAM_GAP, BEAM_THICKNESS, NOTEHEAD_WIDTH, STAFF_MIDDLE_LINE_Y, STEM_BASE_LENGTH, STEM_THICKNESS,
};
use std::collections::BTreeMap;

pub fn determine_stem_direction(
    staff_ys: &[f32],
    voice: VoiceLane,
    has_multiple_voices: bool,
) -> StemDirection {
    if has_multiple_voices {
        return match voice {
            VoiceLane::Voice1 => StemDirection::Up,
            VoiceLane::Voice2 => StemDirection::Down,
        };
    }

    let mut max_dist_above = -1.0_f32;
    let mut max_dist_below = -1.0_f32;
    for &y in staff_ys {
        let delta = y - STAFF_MIDDLE_LINE_Y;
        if delta <= 0.0 {
            let d = -delta;
            if d > max_dist_above {
                max_dist_above = d;
            }
        } else if delta > max_dist_below {
            max_dist_below = delta;
        }
    }

    if max_dist_above >= max_dist_below {
        StemDirection::Down
    } else {
        StemDirection::Up
    }
}

pub struct EventStemAnchor {
    pub event_id: u64,
    pub onset_ticks: u64,
    pub duration_kind: DurationKind,
    pub direction: StemDirection,
    pub stem_x: f32,
    pub top_y: f32,
    pub bottom_y: f32,
    pub base_anchor_y: f32,
    pub default_tip_y: f32,
}

pub fn build_event_stem_anchor(
    event_id: u64,
    onset_ticks: u64,
    duration_kind: DurationKind,
    noteheads: &[&PlacedNotehead],
    direction: StemDirection,
    min_stem_length: f32,
) -> Option<EventStemAnchor> {
    if !duration_kind.has_stem() || noteheads.is_empty() {
        return None;
    }

    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut base_x = noteheads[0].x;
    for nh in noteheads {
        if nh.y < min_y {
            min_y = nh.y;
        }
        if nh.y > max_y {
            max_y = nh.y;
        }
        if nh.x < base_x {
            base_x = nh.x;
        }
    }

    let stem_len = STEM_BASE_LENGTH.max(min_stem_length);
    let (stem_x, base_anchor_y, default_tip_y) = match direction {
        StemDirection::Up => (base_x + NOTEHEAD_WIDTH * 0.5, max_y, min_y - stem_len),
        StemDirection::Down => (base_x - NOTEHEAD_WIDTH * 0.5, min_y, max_y + stem_len),
    };

    Some(EventStemAnchor {
        event_id,
        onset_ticks,
        duration_kind,
        direction,
        stem_x,
        top_y: min_y,
        bottom_y: max_y,
        base_anchor_y,
        default_tip_y,
    })
}

fn fit_beam_line(xs: &[f32], ys: &[f32], max_slope: f32) -> (f32, f32) {
    let n = xs.len();
    if n < 2 {
        let y0 = ys.first().copied().unwrap_or(0.0);
        return (y0, 0.0);
    }

    let first_y = ys[0];
    let all_flat = ys.iter().all(|&y| (y - first_y).abs() < 1e-4);
    if all_flat {
        return (first_y, 0.0);
    }

    let mean_x = xs.iter().sum::<f32>() / n as f32;
    let mean_y = ys.iter().sum::<f32>() / n as f32;
    let mut cov = 0.0_f32;
    let mut var = 0.0_f32;
    for (&x, &y) in xs.iter().zip(ys.iter()) {
        let dx = x - mean_x;
        cov += dx * (y - mean_y);
        var += dx * dx;
    }

    let raw_slope = if var.abs() < 1e-6 { 0.0 } else { cov / var };
    let slope = raw_slope.clamp(-max_slope, max_slope);
    let x0 = xs[0];
    let y0 = mean_y + slope * (x0 - mean_x);
    (y0, slope)
}

#[derive(Debug, Clone, Copy)]
pub struct BeamContext {
    pub part_id: PartId,
    pub staff_index: u8,
    pub voice: VoiceLane,
    pub bar_index: u32,
}

pub fn generate_stems_and_beams(
    ctx: BeamContext,
    anchors: &[EventStemAnchor],
    ppq: u32,
    time_sig: TimeSignatureSpec,
    config: &LayoutConfig,
) -> (Vec<PlacedStem>, Vec<PlacedBeam>) {
    let BeamContext {
        part_id,
        staff_index,
        voice,
        bar_index,
    } = ctx;
    let mut stems = Vec::with_capacity(anchors.len());
    let mut beams = Vec::new();
    let max_slope = config.max_beam_slope.abs().min(0.25);
    let min_stem_len = config.min_stem_length_sp.max(2.5);
    let group_ticks = ((time_sig.beat_group_quarters() * f64::from(ppq)).round() as u64).max(1);

    let mut groups: BTreeMap<u64, Vec<&EventStemAnchor>> = BTreeMap::new();
    for anchor in anchors {
        if anchor.duration_kind.beam_count() > 0 {
            let group_id = anchor.onset_ticks / group_ticks;
            groups.entry(group_id).or_default().push(anchor);
        } else {
            let raw_len = (anchor.default_tip_y - anchor.base_anchor_y).abs();
            let final_len = raw_len.max(min_stem_len);
            let y_end = match anchor.direction {
                StemDirection::Up => anchor.base_anchor_y - final_len,
                StemDirection::Down => anchor.base_anchor_y + final_len,
            };
            stems.push(PlacedStem {
                event_id: anchor.event_id,
                part_id,
                staff_index,
                voice,
                bar_index,
                direction: anchor.direction,
                x: anchor.stem_x,
                y_start: anchor.base_anchor_y,
                y_end,
                length: final_len,
                thickness: STEM_THICKNESS,
            });
        }
    }

    for group in groups.values() {
        if group.len() < 2 {
            for anchor in group {
                let raw_len = (anchor.default_tip_y - anchor.base_anchor_y).abs();
                let final_len = raw_len.max(min_stem_len);
                let y_end = match anchor.direction {
                    StemDirection::Up => anchor.base_anchor_y - final_len,
                    StemDirection::Down => anchor.base_anchor_y + final_len,
                };
                stems.push(PlacedStem {
                    event_id: anchor.event_id,
                    part_id,
                    staff_index,
                    voice,
                    bar_index,
                    direction: anchor.direction,
                    x: anchor.stem_x,
                    y_start: anchor.base_anchor_y,
                    y_end,
                    length: final_len,
                    thickness: STEM_THICKNESS,
                });
            }
            continue;
        }

        let dir = group[0].direction;
        let xs: Vec<f32> = group.iter().map(|a| a.stem_x).collect();
        let ys: Vec<f32> = group.iter().map(|a| a.default_tip_y).collect();
        let (mut y0, slope) = fit_beam_line(&xs, &ys, max_slope);
        let x0 = xs[0];

        let mut shift = 0.0_f32;
        for anchor in group {
            let beam_y = y0 + slope * (anchor.stem_x - x0);
            match dir {
                StemDirection::Up => {
                    let required_max_y = anchor.top_y - min_stem_len;
                    if beam_y > required_max_y {
                        let needed = required_max_y - beam_y;
                        if needed < shift {
                            shift = needed;
                        }
                    }
                }
                StemDirection::Down => {
                    let required_min_y = anchor.bottom_y + min_stem_len;
                    if beam_y < required_min_y {
                        let needed = required_min_y - beam_y;
                        if needed > shift {
                            shift = needed;
                        }
                    }
                }
            }
        }
        y0 += shift;

        for anchor in group {
            let beam_y = y0 + slope * (anchor.stem_x - x0);
            let length = (beam_y - anchor.base_anchor_y).abs();
            stems.push(PlacedStem {
                event_id: anchor.event_id,
                part_id,
                staff_index,
                voice,
                bar_index,
                direction: dir,
                x: anchor.stem_x,
                y_start: anchor.base_anchor_y,
                y_end: beam_y,
                length,
                thickness: STEM_THICKNESS,
            });
        }

        let x_start = xs[0];
        let x_end = xs[xs.len() - 1];
        let y_start = y0;
        let y_end = y0 + slope * (x_end - x_start);
        let level_step = match dir {
            StemDirection::Up => BEAM_THICKNESS + BEAM_GAP,
            StemDirection::Down => -(BEAM_THICKNESS + BEAM_GAP),
        };

        let event_ids: Vec<u64> = group.iter().map(|a| a.event_id).collect();
        beams.push(PlacedBeam {
            part_id,
            staff_index,
            voice,
            bar_index,
            beam_level: 1,
            x_start,
            y_start,
            x_end,
            y_end,
            slope,
            thickness: BEAM_THICKNESS,
            event_ids,
        });

        for level in 2..=3_u8 {
            let mut run: Vec<&EventStemAnchor> = Vec::new();
            for anchor in group {
                if anchor.duration_kind.beam_count() >= level {
                    run.push(anchor);
                } else if run.len() >= 2 {
                    let rx0 = run[0].stem_x;
                    let rx1 = run[run.len() - 1].stem_x;
                    let offset = level_step * f32::from(level - 1);
                    let ry0 = y0 + slope * (rx0 - x0) + offset;
                    let ry1 = y0 + slope * (rx1 - x0) + offset;
                    beams.push(PlacedBeam {
                        part_id,
                        staff_index,
                        voice,
                        bar_index,
                        beam_level: level,
                        x_start: rx0,
                        y_start: ry0,
                        x_end: rx1,
                        y_end: ry1,
                        slope,
                        thickness: BEAM_THICKNESS,
                        event_ids: run.iter().map(|a| a.event_id).collect(),
                    });
                    run.clear();
                } else {
                    run.clear();
                }
            }
            if run.len() >= 2 {
                let rx0 = run[0].stem_x;
                let rx1 = run[run.len() - 1].stem_x;
                let offset = level_step * f32::from(level - 1);
                let ry0 = y0 + slope * (rx0 - x0) + offset;
                let ry1 = y0 + slope * (rx1 - x0) + offset;
                beams.push(PlacedBeam {
                    part_id,
                    staff_index,
                    voice,
                    bar_index,
                    beam_level: level,
                    x_start: rx0,
                    y_start: ry0,
                    x_end: rx1,
                    y_end: ry1,
                    slope,
                    thickness: BEAM_THICKNESS,
                    event_ids: run.iter().map(|a| a.event_id).collect(),
                });
            }
        }
    }

    stems.sort_by(|a, b| {
        a.x.total_cmp(&b.x)
            .then_with(|| a.event_id.cmp(&b.event_id))
    });
    (stems, beams)
}
