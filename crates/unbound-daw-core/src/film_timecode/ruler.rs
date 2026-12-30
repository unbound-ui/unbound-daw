use serde::{Deserialize, Serialize};

use crate::film_timecode::error::FilmTimecodeError;
use crate::film_timecode::frame_rate::{FilmFrameRate, SubframeMode};
use crate::film_timecode::timecode::{SmpteTimecode, total_frames_to_tc};

const MIN_MAJOR_SPACING_PX: f64 = 80.0;
const MIN_MINOR_SPACING_PX: f64 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimecodeRulerTickKind {
    Major,
    Minor,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimecodeRulerTick {
    pub frame: u64,
    pub timecode: SmpteTimecode,
    pub x_px: f32,
    pub kind: TimecodeRulerTickKind,
    pub label: Option<String>,
}

fn step_ladder_for_rate(rate: FilmFrameRate) -> Vec<(u64, u64)> {
    let fps = u64::from(rate.nominal_fps());
    let mut ladder = Vec::new();
    match fps {
        24 => {
            ladder.push((1, 1));
            ladder.push((2, 1));
            ladder.push((6, 1));
            ladder.push((12, 2));
        }
        25 => {
            ladder.push((1, 1));
            ladder.push((5, 1));
            ladder.push((10, 2));
        }
        30 => {
            ladder.push((1, 1));
            ladder.push((2, 1));
            ladder.push((5, 1));
            ladder.push((10, 2));
            ladder.push((15, 5));
        }
        50 => {
            ladder.push((1, 1));
            ladder.push((2, 1));
            ladder.push((5, 1));
            ladder.push((10, 2));
            ladder.push((25, 5));
        }
        _ => {
            ladder.push((1, 1));
            ladder.push((2, 1));
            ladder.push((5, 1));
            ladder.push((10, 2));
            ladder.push((15, 5));
            ladder.push((30, 5));
        }
    }
    let half_sec = (fps / 2).max(1);
    let quarter_sec = (fps / 4).max(1);
    ladder.push((fps, quarter_sec));
    ladder.push((2 * fps, half_sec));
    ladder.push((5 * fps, fps));
    ladder.push((10 * fps, 2 * fps));
    ladder.push((15 * fps, 5 * fps));
    ladder.push((30 * fps, 5 * fps));
    ladder.push((60 * fps, 10 * fps));
    ladder.push((120 * fps, 30 * fps));
    ladder.push((300 * fps, 60 * fps));
    ladder.push((600 * fps, 120 * fps));
    ladder.push((900 * fps, 300 * fps));
    ladder.push((1_800 * fps, 300 * fps));
    ladder.push((3_600 * fps, 600 * fps));
    ladder.push((7_200 * fps, 1_800 * fps));
    ladder.push((14_400 * fps, 3_600 * fps));
    ladder.push((21_600 * fps, 3_600 * fps));
    ladder.push((43_200 * fps, 7_200 * fps));
    ladder.push((86_400 * fps, 14_400 * fps));
    ladder
}

fn count_aligned_ticks(start: u64, end: u64, step: u64) -> u64 {
    if step == 0 || start > end {
        return 0;
    }
    let first = match start.checked_div(step) {
        Some(q) => {
            let base = q.saturating_mul(step);
            if base < start {
                base.saturating_add(step)
            } else {
                base
            }
        }
        None => return 0,
    };
    if first > end {
        0
    } else {
        ((end - first) / step) + 1
    }
}

fn first_aligned_frame(start: u64, step: u64) -> Option<u64> {
    if step == 0 {
        return None;
    }
    let rem = start % step;
    if rem == 0 {
        Some(start)
    } else {
        start.checked_add(step - rem)
    }
}

pub fn generate_timecode_ruler_ticks(
    view_start_frame: u64,
    view_end_frame: u64,
    width_px: f32,
    rate: FilmFrameRate,
    max_ticks: usize,
) -> Result<Vec<TimecodeRulerTick>, FilmTimecodeError> {
    if view_start_frame > view_end_frame {
        return Err(FilmTimecodeError::InvalidViewRange {
            start: view_start_frame,
            end: view_end_frame,
        });
    }
    let max_exclusive = rate.frames_per_day();
    if view_end_frame >= max_exclusive {
        return Err(FilmTimecodeError::FrameOutOfRange {
            frame: view_end_frame,
            max_exclusive,
        });
    }
    if !width_px.is_finite() || width_px <= 0.0 {
        return Err(FilmTimecodeError::InvalidRulerWidth { width_px });
    }
    if max_ticks == 0 {
        return Err(FilmTimecodeError::InvalidMaxTicks { max_ticks });
    }

    if view_start_frame == view_end_frame {
        let tc = total_frames_to_tc(view_start_frame, rate, SubframeMode::Bit80)?;
        let label = tc.format_hmsf();
        return Ok(vec![TimecodeRulerTick {
            frame: view_start_frame,
            timecode: tc,
            x_px: 0.0,
            kind: TimecodeRulerTickKind::Major,
            label: Some(label),
        }]);
    }

    let span_frames = view_end_frame - view_start_frame;
    let span_f64 = span_frames as f64;
    let width_f64 = f64::from(width_px);
    let max_ticks_u64 = max_ticks as u64;
    let ladder = step_ladder_for_rate(rate);

    let mut chosen_major = ladder.last().map_or(1, |&(major, _)| major);
    let mut chosen_step = chosen_major;

    for &(major_step, minor_step) in &ladder {
        let major_px = (major_step as f64 / span_f64) * width_f64;
        if major_px < MIN_MAJOR_SPACING_PX {
            continue;
        }
        let minor_px = (minor_step as f64 / span_f64) * width_f64;
        let minor_count = count_aligned_ticks(view_start_frame, view_end_frame, minor_step);
        if minor_step < major_step
            && minor_px >= MIN_MINOR_SPACING_PX
            && minor_count <= max_ticks_u64
        {
            chosen_major = major_step;
            chosen_step = minor_step;
            break;
        }
        let major_count = count_aligned_ticks(view_start_frame, view_end_frame, major_step);
        if major_count <= max_ticks_u64 {
            chosen_major = major_step;
            chosen_step = major_step;
            break;
        }
    }

    let mut ticks = Vec::new();
    let Some(mut frame) = first_aligned_frame(view_start_frame, chosen_step) else {
        return Ok(ticks);
    };

    while frame <= view_end_frame && ticks.len() < max_ticks {
        let is_major = frame % chosen_major == 0;
        let tc = total_frames_to_tc(frame, rate, SubframeMode::Bit80)?;
        let raw_x = (((frame - view_start_frame) as f64 / span_f64) * width_f64) as f32;
        let x_px = raw_x.clamp(0.0, width_px);
        let (kind, label) = if is_major {
            (TimecodeRulerTickKind::Major, Some(tc.format_hmsf()))
        } else {
            (TimecodeRulerTickKind::Minor, None)
        };
        ticks.push(TimecodeRulerTick {
            frame,
            timecode: tc,
            x_px,
            kind,
            label,
        });
        let Some(next) = frame.checked_add(chosen_step) else {
            break;
        };
        frame = next;
    }

    Ok(ticks)
}
