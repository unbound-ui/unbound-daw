use crate::model::Project;
use crate::spectral_dynamics_model::{
    ChannelProcessingMode, DynamicEqNodeSpec, EqFilterShape, MAX_DYNAMIC_EQ_NODES,
    SPECTRAL_DYNAMICS_EXTENSION_KEY, SpectralDynamicsCommand, SpectralDynamicsModelError,
    SpectralDynamicsStudioState, SpectralDynamicsUndoRecord, apply_studio_command,
    load_spectral_dynamics_state, save_spectral_dynamics_state, state_fnv1a_checksum,
    validate_studio_state,
};
use crate::spectral_masking_planner::{
    MASKING_BAND_COUNT, MaskingDiagnosisReport, MaskingPlannerConfig, MaskingPlannerError,
    PlannerSuggestionKind, SmartDynamicsSuggestion, SpectrumBandProfile, analyze_masking_and_plan,
};

pub const DEFAULT_SPECDYN_SAMPLE_RATE_HZ: u32 = 48_000;
pub const TELEMETRY_SPECTRUM_BINS: usize = 64;

pub fn save_and_verify_spectral_dynamics_project(
    project: &mut Project,
    state: &SpectralDynamicsStudioState,
) -> Result<u64, SpectralDynamicsModelError> {
    validate_studio_state(state)?;
    save_spectral_dynamics_state(project, state)?;
    let reloaded = load_spectral_dynamics_state(project)?
        .ok_or(SpectralDynamicsModelError::MissingSchemaVersion)?;
    let expected = state_fnv1a_checksum(state)?;
    let actual = state_fnv1a_checksum(&reloaded)?;
    if expected != actual {
        return Err(SpectralDynamicsModelError::Serialization {
            message: format!("checksum mismatch after roundtrip: {expected:#x} != {actual:#x}"),
        });
    }
    Ok(actual)
}

pub fn load_or_default_spectral_dynamics_project(
    project: &Project,
) -> Result<SpectralDynamicsStudioState, SpectralDynamicsModelError> {
    Ok(load_spectral_dynamics_state(project)?.unwrap_or_default())
}

#[must_use]
pub fn project_has_spectral_dynamics_extension(project: &Project) -> bool {
    project
        .extra_fields
        .contains_key(SPECTRAL_DYNAMICS_EXTENSION_KEY)
}

#[must_use]
pub fn project_bins_64_to_masking_profile_32(
    bins_db: &[f32; TELEMETRY_SPECTRUM_BINS],
    valid_frames: u64,
) -> SpectrumBandProfile {
    let mut band_energy_db = [-96.0_f64; MASKING_BAND_COUNT];
    let mut band_peak_db = [-96.0_f64; MASKING_BAND_COUNT];
    let mut band_crest_db = [6.0_f64; MASKING_BAND_COUNT];

    for band in 0..MASKING_BAND_COUNT {
        let lo = bins_db[band * 2];
        let hi = bins_db[band * 2 + 1];
        let a = if lo.is_finite() {
            f64::from(lo.clamp(-120.0, 12.0))
        } else {
            -96.0
        };
        let b = if hi.is_finite() {
            f64::from(hi.clamp(-120.0, 12.0))
        } else {
            -96.0
        };
        let avg = 0.5 * (a + b);
        let peak = a.max(b);
        band_energy_db[band] = avg;
        band_peak_db[band] = peak;
        band_crest_db[band] = (peak - avg + 6.0).clamp(0.0, 36.0);
    }

    SpectrumBandProfile {
        band_energy_db,
        band_peak_db,
        band_crest_db,
        valid_frames: valid_frames.max(1),
    }
}

pub fn diagnose_spectral_masking_from_bins(
    main_bins_db: &[f32; TELEMETRY_SPECTRUM_BINS],
    sidechain_bins_db: Option<&[f32; TELEMETRY_SPECTRUM_BINS]>,
    valid_frames: u64,
    config: &MaskingPlannerConfig,
) -> Result<MaskingDiagnosisReport, MaskingPlannerError> {
    let main_profile = project_bins_64_to_masking_profile_32(main_bins_db, valid_frames);
    let sidechain_profile =
        sidechain_bins_db.map(|bins| project_bins_64_to_masking_profile_32(bins, valid_frames));
    analyze_masking_and_plan(&main_profile, sidechain_profile.as_ref(), config)
}

fn allocate_or_select_eq_node_id(nodes: &[DynamicEqNodeSpec], target_freq_hz: f64) -> u8 {
    for candidate in 1..=(MAX_DYNAMIC_EQ_NODES as u8) {
        if !nodes.iter().any(|n| n.node_id == candidate) {
            return candidate;
        }
    }
    let mut best_id = 1_u8;
    let mut best_dist = f64::INFINITY;
    for node in nodes {
        let dist = (node.freq_hz - target_freq_hz).abs();
        if dist < best_dist {
            best_dist = dist;
            best_id = node.node_id;
        }
    }
    best_id
}

fn find_transient_band_index(crossover_hz: &[f64; 3], target_freq_hz: f64) -> usize {
    if target_freq_hz < crossover_hz[0] {
        0
    } else if target_freq_hz < crossover_hz[1] {
        1
    } else if target_freq_hz < crossover_hz[2] {
        2
    } else {
        3
    }
}

pub fn apply_smart_suggestion_to_studio(
    state: &mut SpectralDynamicsStudioState,
    suggestion: &SmartDynamicsSuggestion,
) -> Result<SpectralDynamicsUndoRecord, SpectralDynamicsModelError> {
    let safe_freq = if suggestion.target_freq_hz.is_finite() {
        suggestion.target_freq_hz.clamp(20.0, 20_000.0)
    } else {
        1000.0
    };
    let safe_q = if suggestion.target_q.is_finite() {
        suggestion.target_q.clamp(0.4, 12.0)
    } else {
        2.0
    };

    let cmd = match suggestion.kind {
        PlannerSuggestionKind::DynamicEqDuck => {
            let slot = state.active_slot_state();
            let node_id = allocate_or_select_eq_node_id(&slot.eq_nodes, safe_freq);
            let dyn_db = if suggestion.recommended_dynamic_db.is_finite() {
                suggestion.recommended_dynamic_db.clamp(-24.0, 24.0)
            } else {
                -3.0
            };
            SpectralDynamicsCommand::UpsertEqNode(DynamicEqNodeSpec {
                node_id,
                enabled: true,
                solo: false,
                shape: EqFilterShape::Bell,
                channel_mode: ChannelProcessingMode::Stereo,
                freq_hz: safe_freq,
                static_gain_db: 0.0,
                q: safe_q,
                dynamic_enabled: true,
                dynamic_range_db: dyn_db,
                threshold_db: -20.0,
                auto_threshold: true,
                knee_db: 4.0,
                attack_ms: 8.0,
                release_ms: 90.0,
                use_external_sidechain: true,
            })
        }
        PlannerSuggestionKind::ResonanceWeightBoost => {
            let mut resonance = state.active_slot_state().resonance.clone();
            resonance.enabled = true;
            let mut target_idx = 0usize;
            let mut best_dist = f64::INFINITY;
            for (idx, weight) in resonance.weight_nodes.iter().enumerate() {
                let dist = (weight.freq_hz - safe_freq).abs();
                if dist < best_dist {
                    best_dist = dist;
                    target_idx = idx;
                }
            }
            let boost_db = if suggestion.recommended_dynamic_db.is_finite() {
                suggestion.recommended_dynamic_db.abs().clamp(1.5, 12.0)
            } else {
                4.0
            };
            resonance.weight_nodes[target_idx].enabled = true;
            resonance.weight_nodes[target_idx].freq_hz = safe_freq;
            resonance.weight_nodes[target_idx].q = safe_q;
            resonance.weight_nodes[target_idx].weight_gain_db = boost_db;
            if resonance.depth < 3.0 {
                resonance.depth = 3.5;
            }
            SpectralDynamicsCommand::SetResonanceConfig(resonance)
        }
        PlannerSuggestionKind::TransientYield => {
            let mut transient = state.active_slot_state().transient.clone();
            transient.enabled = true;
            let band_idx = find_transient_band_index(&transient.crossover_hz, safe_freq);
            let delta = if suggestion.recommended_transient_db.is_finite() {
                suggestion.recommended_transient_db.clamp(-18.0, 18.0)
            } else {
                -3.0
            };
            transient.bands[band_idx].enabled = true;
            transient.bands[band_idx].transient_gain_db =
                (transient.bands[band_idx].transient_gain_db + delta).clamp(-18.0, 18.0);
            SpectralDynamicsCommand::SetTransientConfig(transient)
        }
    };

    apply_studio_command(state, cmd)
}
