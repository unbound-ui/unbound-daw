use crate::granular_wavetable_model::{
    GRANMORPH_EXTENSION_KEY, GranMorphModelError, GranularMorphPatch, HarmonicWarpOp,
    SpectralInterpMode as ModelSpectralInterpMode, load_project_granular_morph,
    store_project_granular_morph,
};
use crate::model::Project;
use crate::spectral_wavetable_planner::{
    BuiltinWaveformKind, CompiledWavetableBank, FormantEnvelopeSpec, GrainTrajectoryPlan,
    PlannerError, SpectralInterpMode as PlannerSpectralInterpMode, SpectralMorphSpec,
    SpectralWarpMode, WavetableKeyframeSpec, ZeroPhaseMode, compile_wavetable_bank,
    plan_grain_cloud_trajectory,
};

pub const DEFAULT_GRANMORPH_SAMPLE_RATE_HZ: u32 = 48_000;

#[must_use]
pub fn interp_mode_to_planner(mode: ModelSpectralInterpMode) -> PlannerSpectralInterpMode {
    match mode {
        ModelSpectralInterpMode::Linear => PlannerSpectralInterpMode::Linear,
        ModelSpectralInterpMode::LogPerceptual => PlannerSpectralInterpMode::LogPerceptual,
    }
}

#[must_use]
pub fn warp_op_to_planner(op: HarmonicWarpOp) -> SpectralWarpMode {
    match op {
        HarmonicWarpOp::Tilt => SpectralWarpMode::None,
        HarmonicWarpOp::OddEvenBalance => SpectralWarpMode::Bend,
        HarmonicWarpOp::SpectralFold => SpectralWarpMode::Fold,
        HarmonicWarpOp::CombFilter => SpectralWarpMode::Comb,
    }
}

#[must_use]
pub fn build_spectral_morph_spec_from_patch(patch: &GranularMorphPatch) -> SpectralMorphSpec {
    let clean = patch.sanitized();
    let emphasis = if clean.formant.enabled {
        (0.5 + clean.formant.preserve_strength * 2.5).clamp(0.0, 4.0)
    } else {
        0.0
    };
    let smoothing_passes = if clean.formant.scale >= 1.5 {
        3
    } else if clean.formant.scale <= 0.65 {
        1
    } else {
        2
    };
    SpectralMorphSpec {
        interp_mode: interp_mode_to_planner(clean.wavetable.interp_mode),
        harmonic_tilt: clean.wavetable.harmonic_tilt,
        odd_even_balance: clean.wavetable.odd_even_balance,
        warp_mode: warp_op_to_planner(clean.wavetable.warp_op),
        warp_amount: clean.wavetable.warp_amount,
        phase_mode: if clean.wavetable.zero_phase_align {
            ZeroPhaseMode::ZeroPhase
        } else {
            ZeroPhaseMode::MinimumPhaseAligned
        },
        formant_spec: FormantEnvelopeSpec {
            min_bin: 1,
            max_bin: 1023,
            smoothing_passes,
            emphasis,
        },
    }
}

#[must_use]
pub fn default_keyframes_for_patch(patch: &GranularMorphPatch) -> Vec<WavetableKeyframeSpec> {
    let clean = patch.sanitized();
    let second = match clean.wavetable.warp_op {
        HarmonicWarpOp::Tilt => BuiltinWaveformKind::Triangle,
        HarmonicWarpOp::OddEvenBalance => BuiltinWaveformKind::Square,
        HarmonicWarpOp::SpectralFold => BuiltinWaveformKind::Pulse,
        HarmonicWarpOp::CombFilter => BuiltinWaveformKind::FormantVowel,
    };
    vec![
        WavetableKeyframeSpec::from_builtin(0, BuiltinWaveformKind::Sine),
        WavetableKeyframeSpec::from_builtin(85, second),
        WavetableKeyframeSpec::from_builtin(170, BuiltinWaveformKind::Saw),
        WavetableKeyframeSpec::from_builtin(255, BuiltinWaveformKind::FormantVowel),
    ]
}

pub fn compile_wavetable_bank_from_patch(
    patch: &GranularMorphPatch,
    keyframes: Option<&[WavetableKeyframeSpec]>,
) -> Result<CompiledWavetableBank, PlannerError> {
    let spec = build_spectral_morph_spec_from_patch(patch);
    match keyframes {
        Some(custom) if !custom.is_empty() => compile_wavetable_bank(custom, &spec),
        _ => {
            let defaults = default_keyframes_for_patch(patch);
            compile_wavetable_bank(&defaults, &spec)
        }
    }
}

#[must_use]
pub fn plan_grain_trajectory_from_patch(
    patch: &GranularMorphPatch,
    seed: u64,
    duration_sec: f64,
    sample_rate_hz: u32,
) -> GrainTrajectoryPlan {
    let clean = patch.sanitized();
    let safe_duration = if duration_sec.is_finite() {
        duration_sec.clamp(0.05, 60.0)
    } else {
        1.0
    };
    let safe_sr = sample_rate_hz.max(8_000);
    plan_grain_cloud_trajectory(
        seed,
        safe_duration,
        safe_sr,
        clean.grain_cloud.density_hz,
        clean.grain_cloud.position_norm,
        clean.grain_cloud.position_spray,
        clean.grain_cloud.pitch_spray_cents,
    )
}

pub fn save_and_verify_granular_morph_project(
    project: &mut Project,
    patch: &GranularMorphPatch,
) -> Result<u64, GranMorphModelError> {
    let clean = patch.sanitized();
    store_project_granular_morph(project, &clean)?;
    let reloaded = load_project_granular_morph(project)?.ok_or_else(|| {
        GranMorphModelError::Deserialization(format!(
            "missing persisted extension key: {GRANMORPH_EXTENSION_KEY}"
        ))
    })?;
    let expected = clean.content_hash_fnv1a64();
    let actual = reloaded.content_hash_fnv1a64();
    if expected != actual {
        return Err(GranMorphModelError::Serialization(format!(
            "digest mismatch after roundtrip: {expected:#x} != {actual:#x}"
        )));
    }
    Ok(actual)
}

pub fn load_or_default_granular_morph_project(
    project: &Project,
) -> Result<GranularMorphPatch, GranMorphModelError> {
    Ok(load_project_granular_morph(project)?.unwrap_or_default())
}
