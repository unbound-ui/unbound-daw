use crate::autosave::fnv1a_64;

use super::error::ModFxPlannerError;
use super::lfo_phase::{PlannedModLfoPhase, plan_synced_lfo_phases};
use super::patch_dto::{
    MODFX_PLANNER_MAX_TAPS, MODFX_PLANNER_MOD_STAGES, PlannerDelayTapSpec, PlannerModEffectKind,
    PlannerModFxPatch, PlannerTapTimeMode,
};
use super::rhythm_grid::{MAX_TAP_DELAY_MS, MIN_TAP_DELAY_MS};

pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
pub const MIN_BBD_CUTOFF_HZ: f32 = 1_800.0;
pub const MAX_BBD_CUTOFF_HZ: f32 = 9_500.0;
const BBD_CLOCK_BANDWIDTH_FACTOR: f64 = 0.35;
const FALLBACK_PRIMARY_DELAY_MS: f64 = 250.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlannedTapRuntime {
    pub enabled: bool,
    pub delay_samples: f64,
    pub gain_linear: f32,
    pub pan_l: f32,
    pub pan_r: f32,
    pub polarity_sign: f32,
    pub feedback_send: f32,
    pub high_cut_hz: f32,
    pub low_cut_hz: f32,
}

impl PlannedTapRuntime {
    const fn disabled() -> Self {
        Self {
            enabled: false,
            delay_samples: 0.0,
            gain_linear: 0.0,
            pan_l: 0.707_106_77,
            pan_r: 0.707_106_77,
            polarity_sign: 1.0,
            feedback_send: 0.0,
            high_cut_hz: 16_000.0,
            low_cut_hz: 80.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompiledModFxPlan {
    pub sample_rate: u32,
    pub bpm: f64,
    pub taps: [PlannedTapRuntime; MODFX_PLANNER_MAX_TAPS],
    pub lfo_plans: [PlannedModLfoPhase; MODFX_PLANNER_MOD_STAGES],
    pub bbd_cutoff_hz: f32,
    pub plan_hash_fnv1a64: u64,
}

pub fn compile_mod_fx_plan(
    patch: &PlannerModFxPatch,
    bpm: f64,
    sample_rate: u32,
    transport_beat_pos: f64,
) -> Result<CompiledModFxPlan, ModFxPlannerError> {
    if !bpm.is_finite() || bpm <= 0.0 || bpm > 999.0 {
        return Err(ModFxPlannerError::InvalidBpm(bpm));
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate) {
        return Err(ModFxPlannerError::InvalidSampleRate(sample_rate));
    }
    if !transport_beat_pos.is_finite() {
        return Err(ModFxPlannerError::NonFiniteParameter("transport_beat_pos"));
    }

    validate_patch_scalars(patch)?;

    let mut taps = [PlannedTapRuntime::disabled(); MODFX_PLANNER_MAX_TAPS];
    let mut primary_delay_ms: Option<f64> = None;

    for (index, (spec, out_tap)) in patch.taps.iter().zip(taps.iter_mut()).enumerate() {
        let (planned, effective_delay_ms) = compile_single_tap(index, spec, bpm, sample_rate)?;
        if planned.enabled && primary_delay_ms.is_none() {
            primary_delay_ms = Some(effective_delay_ms);
        }
        *out_tap = planned;
    }

    let lfo_plans = plan_synced_lfo_phases(patch, bpm, sample_rate, transport_beat_pos);
    let bbd_cutoff_hz = compute_bbd_cutoff_hz(
        patch.color.bbd_stages,
        primary_delay_ms.unwrap_or(FALLBACK_PRIMARY_DELAY_MS),
    );

    let plan_hash_fnv1a64 = compute_plan_hash(sample_rate, bpm, bbd_cutoff_hz, &taps, &lfo_plans);

    Ok(CompiledModFxPlan {
        sample_rate,
        bpm,
        taps,
        lfo_plans,
        bbd_cutoff_hz,
        plan_hash_fnv1a64,
    })
}

fn validate_patch_scalars(patch: &PlannerModFxPatch) -> Result<(), ModFxPlannerError> {
    if !matches!(patch.color.bbd_stages, 512 | 1024 | 2048 | 4096) {
        return Err(ModFxPlannerError::InvalidBbdStages(patch.color.bbd_stages));
    }
    if !patch.stereo_width.is_finite() {
        return Err(ModFxPlannerError::NonFiniteParameter("stereo_width"));
    }
    if !patch.dry_wet_mix.is_finite() {
        return Err(ModFxPlannerError::NonFiniteParameter("dry_wet_mix"));
    }
    if !patch.output_trim_db.is_finite() {
        return Err(ModFxPlannerError::NonFiniteParameter("output_trim_db"));
    }
    if !patch.color.drive_db.is_finite()
        || !patch.color.tape_wow_depth.is_finite()
        || !patch.color.tape_flutter_depth.is_finite()
        || !patch.color.tape_age_damping.is_finite()
        || !patch.color.noise_floor_db.is_finite()
    {
        return Err(ModFxPlannerError::NonFiniteParameter("color"));
    }
    for (stage_idx, stage) in patch.mod_stages.iter().enumerate() {
        if !stage.rate_hz.is_finite()
            || !stage.depth.is_finite()
            || !stage.feedback.is_finite()
            || !stage.stereo_phase_deg.is_finite()
            || !stage.dimension_cross_mix.is_finite()
            || !stage.mix.is_finite()
        {
            return Err(ModFxPlannerError::NonFiniteParameter("mod_stage"));
        }
        if stage.kind == PlannerModEffectKind::PhaserAllpass
            && !matches!(stage.phaser_stages, 4 | 6 | 8 | 10 | 12)
        {
            return Err(ModFxPlannerError::InvalidPhaserStages {
                stage: stage_idx,
                phaser_stages: stage.phaser_stages,
            });
        }
    }
    Ok(())
}

fn compile_single_tap(
    index: usize,
    spec: &PlannerDelayTapSpec,
    bpm: f64,
    sample_rate: u32,
) -> Result<(PlannedTapRuntime, f64), ModFxPlannerError> {
    if !spec.delay_ms.is_finite()
        || !spec.groove_offset_pct.is_finite()
        || !spec.gain_db.is_finite()
        || !spec.pan.is_finite()
        || !spec.feedback_send.is_finite()
        || !spec.high_cut_hz.is_finite()
        || !spec.low_cut_hz.is_finite()
    {
        return Err(ModFxPlannerError::NonFiniteParameter("tap"));
    }

    if spec.enabled && (spec.low_cut_hz <= 0.0 || spec.low_cut_hz >= spec.high_cut_hz) {
        return Err(ModFxPlannerError::InvalidTapFilterOrder {
            index,
            low_cut_hz: spec.low_cut_hz,
            high_cut_hz: spec.high_cut_hz,
        });
    }

    let effective_delay_ms = match spec.time_mode {
        PlannerTapTimeMode::Milliseconds => {
            let ms = f64::from(spec.delay_ms);
            if spec.enabled && !(MIN_TAP_DELAY_MS..=MAX_TAP_DELAY_MS).contains(&ms) {
                return Err(ModFxPlannerError::InvalidTapDelay {
                    index,
                    delay_ms: spec.delay_ms,
                });
            }
            ms.clamp(MIN_TAP_DELAY_MS, MAX_TAP_DELAY_MS)
        }
        PlannerTapTimeMode::TempoSync => {
            let base_ms = (60_000.0 / bpm) * spec.sync_division.beats();
            let offset_factor = 1.0 + f64::from(spec.groove_offset_pct.clamp(-50.0, 50.0)) / 100.0;
            (base_ms * offset_factor).clamp(MIN_TAP_DELAY_MS, MAX_TAP_DELAY_MS)
        }
    };

    let delay_samples = (effective_delay_ms / 1_000.0) * f64::from(sample_rate);
    let gain_linear = if spec.enabled {
        10.0_f32.powf(spec.gain_db.clamp(-60.0, 6.0) / 20.0)
    } else {
        0.0
    };
    let pan_angle = (spec.pan.clamp(-1.0, 1.0) + 1.0) * core::f32::consts::FRAC_PI_4;
    let pan_l = pan_angle.cos();
    let pan_r = pan_angle.sin();
    let polarity_sign = if spec.invert_polarity { -1.0 } else { 1.0 };

    let runtime = PlannedTapRuntime {
        enabled: spec.enabled,
        delay_samples,
        gain_linear,
        pan_l,
        pan_r,
        polarity_sign,
        feedback_send: spec.feedback_send.clamp(0.0, 1.1),
        high_cut_hz: spec.high_cut_hz.clamp(200.0, 20_000.0),
        low_cut_hz: spec.low_cut_hz.clamp(20.0, 5_000.0),
    };
    Ok((runtime, effective_delay_ms))
}

fn compute_bbd_cutoff_hz(bbd_stages: u16, primary_delay_ms: f64) -> f32 {
    let delay_secs = (primary_delay_ms.clamp(MIN_TAP_DELAY_MS, MAX_TAP_DELAY_MS)) / 1_000.0;
    let clock_hz = f64::from(bbd_stages) / (2.0 * delay_secs);
    let cutoff_hz = clock_hz * BBD_CLOCK_BANDWIDTH_FACTOR;
    (cutoff_hz as f32).clamp(MIN_BBD_CUTOFF_HZ, MAX_BBD_CUTOFF_HZ)
}

fn compute_plan_hash(
    sample_rate: u32,
    bpm: f64,
    bbd_cutoff_hz: f32,
    taps: &[PlannedTapRuntime; MODFX_PLANNER_MAX_TAPS],
    lfo_plans: &[PlannedModLfoPhase; MODFX_PLANNER_MOD_STAGES],
) -> u64 {
    let mut bytes = Vec::with_capacity(768);
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&canonical_f64_bits(bpm).to_le_bytes());
    bytes.extend_from_slice(&canonical_f32_bits(bbd_cutoff_hz).to_le_bytes());

    for tap in taps {
        bytes.push(u8::from(tap.enabled));
        bytes.extend_from_slice(&canonical_f64_bits(tap.delay_samples).to_le_bytes());
        bytes.extend_from_slice(&canonical_f32_bits(tap.gain_linear).to_le_bytes());
        bytes.extend_from_slice(&canonical_f32_bits(tap.pan_l).to_le_bytes());
        bytes.extend_from_slice(&canonical_f32_bits(tap.pan_r).to_le_bytes());
        bytes.extend_from_slice(&canonical_f32_bits(tap.polarity_sign).to_le_bytes());
        bytes.extend_from_slice(&canonical_f32_bits(tap.feedback_send).to_le_bytes());
        bytes.extend_from_slice(&canonical_f32_bits(tap.high_cut_hz).to_le_bytes());
        bytes.extend_from_slice(&canonical_f32_bits(tap.low_cut_hz).to_le_bytes());
    }

    for lfo in lfo_plans {
        bytes.extend_from_slice(&canonical_f64_bits(lfo.rate_hz).to_le_bytes());
        bytes.extend_from_slice(&canonical_f64_bits(lfo.phase_inc_per_sample).to_le_bytes());
        bytes.extend_from_slice(&canonical_f64_bits(lfo.initial_phase_l_norm).to_le_bytes());
        bytes.extend_from_slice(&canonical_f64_bits(lfo.initial_phase_r_norm).to_le_bytes());
    }

    fnv1a_64(&bytes)
}

fn canonical_f32_bits(value: f32) -> u32 {
    if value == 0.0 {
        0.0_f32.to_bits()
    } else {
        value.to_bits()
    }
}

fn canonical_f64_bits(value: f64) -> u64 {
    if value == 0.0 {
        0.0_f64.to_bits()
    } else {
        value.to_bits()
    }
}
