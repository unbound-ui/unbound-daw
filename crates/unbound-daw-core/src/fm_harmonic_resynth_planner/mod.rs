pub mod bandlimited_tables;
pub mod error;
pub mod factory_presets;
pub mod harmonic_extractor;
pub mod morph_planner;
pub mod patch_dto;

#[cfg(test)]
mod tests;

use crate::autosave::fnv1a_64;

pub use bandlimited_tables::{
    BANDLIMITED_MIP_LEVELS, BANDLIMITED_TABLE_SIZE, BandlimitedWavetableSet,
    build_bandlimited_tables, mip_max_harmonic, select_mip_level,
};
pub use error::FmHarmonicResynthError;
pub use factory_presets::{FACTORY_PRESET_COUNT, factory_preset_bank};
pub use harmonic_extractor::{HarmonicAnalysisReport, analyze_and_extract_harmonics};
pub use morph_planner::{MorphTrajectory, apply_tension_curve, interpolate_patches};
pub use patch_dto::{
    ADDITIVE_HARMONIC_COUNT, FM_ADDITIVE_SCHEMA_VERSION, FM_OPERATOR_COUNT, MSEG_CHANNEL_COUNT,
    MSEG_MAX_POINTS, PlannerAdditiveHarmonicTemplate, PlannerFmOperatorSpec, PlannerFmPatch,
    PlannerFmRoutingMatrix, PlannerModulationMode, PlannerMsegChannelSpec, PlannerMsegLoopMode,
    PlannerMsegPoint, PlannerMsegTarget, PlannerOperatorFreqMode, PlannerOperatorWaveform,
    PlannerOversampleFactor,
};

#[derive(Clone, Debug)]
pub struct CompiledFmAdditivePlan {
    pub patch: PlannerFmPatch,
    pub tables: BandlimitedWavetableSet,
    pub formant_gain_lut: [f32; ADDITIVE_HARMONIC_COUNT],
    pub nyquist_rolloff_hz: f32,
    pub plan_hash_fnv1a64: u64,
}

pub fn compile_fm_additive_plan(
    patch: &PlannerFmPatch,
    sample_rate: u32,
) -> CompiledFmAdditivePlan {
    let clean_patch = patch.sanitized();
    let effective_sr = if sample_rate == 0 {
        48_000
    } else {
        sample_rate.clamp(8_000, 384_000)
    };
    let nyquist_rolloff_hz = (effective_sr as f32) * 0.45;
    let tables = build_bandlimited_tables();
    let formant_gain_lut = compute_formant_gain_lut(&clean_patch, effective_sr, nyquist_rolloff_hz);
    let plan_hash_fnv1a64 = compute_plan_hash(
        &clean_patch,
        effective_sr,
        nyquist_rolloff_hz,
        &formant_gain_lut,
    );

    CompiledFmAdditivePlan {
        patch: clean_patch,
        tables,
        formant_gain_lut,
        nyquist_rolloff_hz,
        plan_hash_fnv1a64,
    }
}

fn compute_formant_gain_lut(
    patch: &PlannerFmPatch,
    sample_rate: u32,
    nyquist_rolloff_hz: f32,
) -> [f32; ADDITIVE_HARMONIC_COUNT] {
    let mut lut = [0.0_f32; ADDITIVE_HARMONIC_COUNT];
    let shift_scale = 2.0_f64.powf((patch.additive.formant_shift_semitones as f64) / 12.0);
    let q = (patch.additive.formant_q as f64).clamp(0.25, 16.0);
    let tilt = patch.additive.tilt_db_per_oct as f64;
    let odd_even = (patch.additive.odd_even_balance as f64).clamp(-1.0, 1.0);

    let ref_f0 = 220.0_f64;
    let f1 = 520.0 * shift_scale;
    let f2 = 1_350.0 * shift_scale;
    let f3 = 2_650.0 * shift_scale;
    let sigma = (1.2 / q.sqrt()).clamp(0.12, 1.5);
    let inv_2sig2 = 1.0 / (2.0 * sigma * sigma);
    let stop_hz = (sample_rate as f64) * 0.49;
    let rolloff_hz = nyquist_rolloff_hz as f64;

    for (idx, slot) in lut.iter_mut().enumerate() {
        let k = (idx + 1) as f64;
        let fk = ref_f0 * k;

        let d1 = (fk / f1).max(1e-6).ln();
        let d2 = (fk / f2).max(1e-6).ln();
        let d3 = (fk / f3).max(1e-6).ln();
        let formant_env = 0.35
            + 0.85 * (-d1 * d1 * inv_2sig2).exp()
            + 0.65 * (-d2 * d2 * inv_2sig2).exp()
            + 0.42 * (-d3 * d3 * inv_2sig2).exp();

        let tilt_gain = 10.0_f64.powf((tilt * k.log2()) / 20.0);
        let parity_gain = if (idx + 1) % 2 == 1 {
            1.0 + 0.35 * odd_even
        } else {
            1.0 - 0.35 * odd_even
        };

        let nyquist_win = if fk <= rolloff_hz {
            1.0
        } else if fk >= stop_hz {
            0.0
        } else {
            let u = (fk - rolloff_hz) / (stop_hz - rolloff_hz).max(1.0);
            0.5 * (1.0 + (std::f64::consts::PI * u).cos())
        };

        let gain = formant_env * tilt_gain * parity_gain * nyquist_win;
        *slot = if gain.is_finite() {
            gain.clamp(0.0, 4.0) as f32
        } else {
            0.0
        };
    }

    lut
}

fn push_f32_canonical(buf: &mut Vec<u8>, value: f32) {
    let normalized = if value == 0.0 { 0.0_f32 } else { value };
    buf.extend_from_slice(&normalized.to_bits().to_le_bytes());
}

fn push_str_canonical(buf: &mut Vec<u8>, text: &str) {
    let bytes = text.as_bytes();
    buf.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    buf.extend_from_slice(bytes);
}

fn compute_plan_hash(
    patch: &PlannerFmPatch,
    sample_rate: u32,
    nyquist_rolloff_hz: f32,
    formant_gain_lut: &[f32; ADDITIVE_HARMONIC_COUNT],
) -> u64 {
    let mut buf = Vec::with_capacity(4096);
    buf.extend_from_slice(&patch.schema_version.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    push_f32_canonical(&mut buf, nyquist_rolloff_hz);

    push_str_canonical(&mut buf, &patch.patch_id);
    push_str_canonical(&mut buf, &patch.patch_name);
    push_str_canonical(&mut buf, &patch.category);
    buf.push(patch.oversample.discriminant_u8());
    buf.push(patch.polyphony_limit);
    push_f32_canonical(&mut buf, patch.master_gain_db);
    push_f32_canonical(&mut buf, patch.morph_position);

    for op in &patch.operators {
        buf.push(u8::from(op.enabled));
        buf.push(op.waveform.discriminant_u8());
        buf.push(op.mod_mode.discriminant_u8());
        buf.push(op.freq_mode.discriminant_u8());
        push_f32_canonical(&mut buf, op.ratio);
        push_f32_canonical(&mut buf, op.fixed_hz);
        push_f32_canonical(&mut buf, op.detune_cents);
        push_f32_canonical(&mut buf, op.phase_offset_norm);
        push_f32_canonical(&mut buf, op.output_level);
        push_f32_canonical(&mut buf, op.pan);
        push_f32_canonical(&mut buf, op.self_feedback);
        push_f32_canonical(&mut buf, op.feedback_damping);
        push_f32_canonical(&mut buf, op.velocity_sensitivity);
        push_f32_canonical(&mut buf, op.key_tracking);
    }

    for row in &patch.matrix.mod_depths {
        for &cell in row {
            push_f32_canonical(&mut buf, cell);
        }
    }
    for &gain in &patch.matrix.carrier_mix {
        push_f32_canonical(&mut buf, gain);
    }

    buf.push(u8::from(patch.additive.enabled));
    push_f32_canonical(&mut buf, patch.additive.mix_level);
    for &amp in &patch.additive.amplitudes {
        push_f32_canonical(&mut buf, amp);
    }
    for &ph in &patch.additive.phases_norm {
        push_f32_canonical(&mut buf, ph);
    }
    push_f32_canonical(&mut buf, patch.additive.prism_amount);
    push_f32_canonical(&mut buf, patch.additive.inharmonicity);
    push_f32_canonical(&mut buf, patch.additive.formant_shift_semitones);
    push_f32_canonical(&mut buf, patch.additive.formant_q);
    push_f32_canonical(&mut buf, patch.additive.tilt_db_per_oct);
    push_f32_canonical(&mut buf, patch.additive.odd_even_balance);

    for ch in &patch.mseg_channels {
        buf.push(u8::from(ch.enabled));
        buf.push(ch.loop_mode.discriminant_u8());
        buf.push(u8::from(ch.tempo_sync));
        buf.push(ch.point_count);
        buf.push(ch.loop_start_idx);
        buf.push(ch.loop_end_idx);
        buf.push(ch.release_idx);
        buf.extend_from_slice(&ch.target.encode_bytes());
        push_f32_canonical(&mut buf, ch.depth);
        for pt in &ch.points {
            push_f32_canonical(&mut buf, pt.time_sec);
            push_f32_canonical(&mut buf, pt.level);
            push_f32_canonical(&mut buf, pt.tension);
        }
    }

    for &g in formant_gain_lut {
        push_f32_canonical(&mut buf, g);
    }

    fnv1a_64(&buf)
}
