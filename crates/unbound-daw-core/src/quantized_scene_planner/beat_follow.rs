use serde::{Deserialize, Serialize};

use super::error::ScenePlannerError;
use super::scheduler::QuantizeDivision;

pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MIN_TEMPO_BPM: f64 = 20.0;
pub const MAX_TEMPO_BPM: f64 = 300.0;
const LOCK_TOLERANCE_BPM: f64 = 1.0e-3;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BeatFollowSnapshot {
    pub current_sample: u64,
    pub sample_rate_hz: u32,
    pub current_bpm: f64,
    pub target_bpm: f64,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub bar_index: u64,
    pub beat_in_bar: u8,
    pub beat_phase_0_to_1: f64,
    pub bar_phase_0_to_1: f64,
    pub locked: bool,
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), ScenePlannerError> {
    if (MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        Ok(())
    } else {
        Err(ScenePlannerError::InvalidSampleRate { sample_rate_hz })
    }
}

pub fn validate_tempo(bpm: f64) -> Result<(), ScenePlannerError> {
    if bpm.is_finite() && (MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&bpm) {
        Ok(())
    } else {
        Err(ScenePlannerError::InvalidTempo {
            bpm: bpm.to_string(),
        })
    }
}

fn clamp_unit_phase(raw: f64) -> f64 {
    if !raw.is_finite() {
        return 0.0;
    }
    let wrapped = raw.rem_euclid(1.0);
    if wrapped >= 1.0 { 0.0 } else { wrapped }
}

pub fn samples_per_quarter(sample_rate_hz: u32, bpm: f64) -> f64 {
    let safe_bpm = if bpm.is_finite() && bpm > 0.0 {
        bpm
    } else {
        120.0
    };
    (f64::from(sample_rate_hz) * 60.0 / safe_bpm).max(1.0)
}

pub fn samples_per_bar(sample_rate_hz: u32, bpm: f64, time_sig_num: u8, time_sig_den: u8) -> f64 {
    let quarter = samples_per_quarter(sample_rate_hz, bpm);
    let num = f64::from(time_sig_num.max(1));
    let den = f64::from(time_sig_den.max(1));
    (quarter * num * (4.0 / den)).max(1.0)
}

pub fn compute_quantized_sample_at(
    sample_rate_hz: u32,
    bpm: f64,
    time_sig_num: u8,
    time_sig_den: u8,
    now_sample: u64,
    quantize: QuantizeDivision,
) -> u64 {
    let quarter = samples_per_quarter(sample_rate_hz, bpm);
    let bar = samples_per_bar(sample_rate_hz, bpm, time_sig_num, time_sig_den);
    let period = match quantize {
        QuantizeDivision::Immediate => return now_sample,
        QuantizeDivision::Sixteenth => quarter / 4.0,
        QuantizeDivision::Eighth => quarter / 2.0,
        QuantizeDivision::Quarter => quarter,
        QuantizeDivision::Half => quarter * 2.0,
        QuantizeDivision::Bar1 => bar,
        QuantizeDivision::Bar2 => bar * 2.0,
        QuantizeDivision::Bar4 => bar * 4.0,
        QuantizeDivision::Bar8 => bar * 8.0,
    };
    let step = period.round().max(1.0) as u64;
    let remainder = now_sample % step;
    if remainder == 0 {
        now_sample
    } else {
        now_sample.saturating_add(step - remainder)
    }
}

pub fn advance_beat_follow_state(
    sample_rate_hz: u32,
    bpm: &mut f64,
    target_bpm: f64,
    time_sig_num: u8,
    time_sig_den: u8,
    current_sample: u64,
    slew_alpha: f64,
) -> BeatFollowSnapshot {
    let alpha = if slew_alpha.is_finite() {
        slew_alpha.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let next_bpm = *bpm + (target_bpm - *bpm) * alpha;
    let locked = (target_bpm - next_bpm).abs() <= LOCK_TOLERANCE_BPM;
    *bpm = if locked { target_bpm } else { next_bpm };

    let beat_len =
        samples_per_quarter(sample_rate_hz, *bpm) * (4.0 / f64::from(time_sig_den.max(1)));
    let safe_beat_len = beat_len.max(1.0);
    let bar_beats = u64::from(time_sig_num.max(1));
    let total_beats = (current_sample as f64) / safe_beat_len;
    let total_bars = total_beats / (bar_beats as f64);
    let whole_beats = total_beats.floor().max(0.0) as u64;

    BeatFollowSnapshot {
        current_sample,
        sample_rate_hz,
        current_bpm: *bpm,
        target_bpm,
        time_sig_num: time_sig_num.max(1),
        time_sig_den: time_sig_den.max(1),
        bar_index: whole_beats / bar_beats,
        beat_in_bar: (whole_beats % bar_beats) as u8,
        beat_phase_0_to_1: clamp_unit_phase(total_beats),
        bar_phase_0_to_1: clamp_unit_phase(total_bars),
        locked,
    }
}
