use super::error::StemSepPlanError;
use super::model::{MaskCurveKind, SeparationMode, StemLaneKind, StemSepPlan};
use super::validate::validate_stem_sep_plan;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const EPSILON: f32 = 1.0e-12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HpssScheduleConfig {
    pub sample_rate_hz: u32,
    pub total_frames: u64,
    pub overlap_add_padding: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HpssFrameSlice {
    pub frame_index: u64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub valid_samples: usize,
    pub zero_pad_samples: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HpssBandDispatch {
    pub rule_id: u32,
    pub start_bin: usize,
    pub end_bin: usize,
    pub harmonic_bias: f32,
    pub mid_side_balance: f32,
    pub mask_exponent: f32,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HpssDispatchPlan {
    pub plan_id: u64,
    pub mode: SeparationMode,
    pub active_lanes: Vec<StemLaneKind>,
    pub fft_size: usize,
    pub hop_size: usize,
    pub num_bins: usize,
    pub harmonic_radius: usize,
    pub percussive_radius: usize,
    pub latency_samples: usize,
    pub residual_floor_linear: f32,
    pub slices: Vec<HpssFrameSlice>,
    pub band_dispatches: Vec<HpssBandDispatch>,
}

fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    10.0_f32.powf(db / 20.0)
}

fn sanitize_non_negative(value: f32) -> f32 {
    if !value.is_finite() || value <= 0.0 {
        0.0
    } else {
        value
    }
}

pub fn compute_soft_mask_pair(
    harmonic_energy: f32,
    percussive_energy: f32,
    exponent: f32,
    curve: MaskCurveKind,
    residual_floor_db: f32,
) -> (f32, f32) {
    let h_raw = sanitize_non_negative(harmonic_energy);
    let p_raw = sanitize_non_negative(percussive_energy);
    let floor = db_to_linear(residual_floor_db).max(0.0);
    let h = h_raw.max(floor);
    let p = p_raw.max(floor);
    if h <= EPSILON && p <= EPSILON {
        return (0.0, 0.0);
    }

    let safe_exp = if exponent.is_finite() {
        exponent.clamp(0.5, 6.0)
    } else {
        2.0
    };

    match curve {
        MaskCurveKind::WienerPower => {
            let hp = h.powf(safe_exp);
            let pp = p.powf(safe_exp);
            let denom = hp + pp;
            if denom <= EPSILON || !denom.is_finite() {
                (0.0, 0.0)
            } else {
                ((hp / denom).clamp(0.0, 1.0), (pp / denom).clamp(0.0, 1.0))
            }
        }
        MaskCurveKind::SoftRatio => {
            let denom = h + p;
            if denom <= EPSILON || !denom.is_finite() {
                (0.0, 0.0)
            } else {
                ((h / denom).clamp(0.0, 1.0), (p / denom).clamp(0.0, 1.0))
            }
        }
        MaskCurveKind::BinaryClamp => {
            if h >= p {
                (1.0, 0.0)
            } else {
                (0.0, 1.0)
            }
        }
    }
}

fn active_lanes_for_mode(mode: SeparationMode) -> Vec<StemLaneKind> {
    match mode {
        SeparationMode::HpssOnly => {
            vec![StemLaneKind::HarmonicMid, StemLaneKind::PercussiveMid]
        }
        SeparationMode::MidSideOnly => {
            vec![StemLaneKind::HarmonicMid, StemLaneKind::HarmonicSide]
        }
        SeparationMode::HpssAndMidSide => vec![
            StemLaneKind::HarmonicMid,
            StemLaneKind::HarmonicSide,
            StemLaneKind::PercussiveMid,
            StemLaneKind::PercussiveSide,
        ],
    }
}

pub fn build_hpss_dispatch_plan(
    plan: &StemSepPlan,
    schedule: HpssScheduleConfig,
) -> Result<HpssDispatchPlan, StemSepPlanError> {
    validate_stem_sep_plan(plan)?;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&schedule.sample_rate_hz) {
        return Err(StemSepPlanError::InvalidSampleRate(schedule.sample_rate_hz));
    }
    if schedule.total_frames == 0 {
        return Err(StemSepPlanError::EmptyAudioSignal);
    }

    let fft_size = usize::from(plan.fft_size);
    let hop_size = usize::from(plan.hop_size);
    let num_bins = fft_size / 2 + 1;
    let harmonic_radius = usize::from(plan.harmonic_median_frames) / 2;
    let percussive_radius = usize::from(plan.percussive_median_bins) / 2;
    let latency_samples = fft_size.saturating_add(harmonic_radius.saturating_mul(hop_size));
    let residual_floor_linear = db_to_linear(plan.residual_floor_db);

    let mut slices = Vec::new();
    let mut start = 0_u64;
    let mut index = 0_u64;
    while start < schedule.total_frames {
        let end = start.saturating_add(fft_size as u64);
        let clamped_end = end.min(schedule.total_frames);
        let valid = clamped_end.saturating_sub(start) as usize;
        let pad = fft_size.saturating_sub(valid);
        slices.push(HpssFrameSlice {
            frame_index: index,
            start_sample: start,
            end_sample: clamped_end,
            valid_samples: valid,
            zero_pad_samples: pad,
        });
        if !schedule.overlap_add_padding && clamped_end >= schedule.total_frames {
            break;
        }
        start = start.saturating_add(hop_size as u64);
        index = index.saturating_add(1);
    }

    let bin_hz = schedule.sample_rate_hz as f32 / fft_size as f32;
    let max_bin = num_bins.saturating_sub(1);
    let mut band_dispatches = Vec::with_capacity(plan.band_rules.len());
    for rule in &plan.band_rules {
        let raw_start = (rule.low_hz / bin_hz).floor();
        let raw_end = (rule.high_hz / bin_hz).ceil();
        let start_bin = (raw_start.max(0.0) as usize).min(max_bin);
        let end_bin = (raw_end.max(0.0) as usize).min(max_bin).max(start_bin);
        band_dispatches.push(HpssBandDispatch {
            rule_id: rule.rule_id,
            start_bin,
            end_bin,
            harmonic_bias: rule.harmonic_bias,
            mid_side_balance: rule.mid_side_balance,
            mask_exponent: rule.mask_exponent,
            enabled: rule.enabled,
        });
    }

    Ok(HpssDispatchPlan {
        plan_id: plan.plan_id,
        mode: plan.mode,
        active_lanes: active_lanes_for_mode(plan.mode),
        fft_size,
        hop_size,
        num_bins,
        harmonic_radius,
        percussive_radius,
        latency_samples,
        residual_floor_linear,
        slices,
        band_dispatches,
    })
}
