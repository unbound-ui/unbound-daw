use std::collections::BTreeSet;

use crate::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;
use crate::model::Project;

use super::types::{
    DynamicEqBandSpec, MACRO_SLOT_COUNT, MAX_ADSR_SUSTAIN, MAX_ADSR_TIME_MS, MAX_CHOKE_FADE_MS,
    MAX_DYNAMIC_EQ_ATTACK_MS, MAX_DYNAMIC_EQ_FREQ_HZ, MAX_DYNAMIC_EQ_GAIN_DB, MAX_DYNAMIC_EQ_Q,
    MAX_DYNAMIC_EQ_RELEASE_MS, MAX_DYNAMIC_EQ_THRESHOLD_DB, MAX_FILTER_CUTOFF_HZ,
    MAX_FILTER_ENV_AMOUNT, MAX_FILTER_RESONANCE, MAX_LIMITER_LOOKAHEAD_MS, MAX_LIMITER_RELEASE_MS,
    MAX_MACRO_VALUE, MAX_MASTERING_TARGET_LUFS, MAX_MIDI_KEY, MAX_MIDI_VELOCITY, MAX_PITCH_CENTS,
    MAX_PITCH_SEMITONES, MAX_SAMPLER_POLYPHONY, MAX_SATURATION_DRIVE_DB, MAX_SIDECHAIN_ATTACK_MS,
    MAX_SIDECHAIN_KNEE_DB, MAX_SIDECHAIN_RATIO, MAX_SIDECHAIN_RELEASE_MS,
    MAX_SIDECHAIN_THRESHOLD_DB, MAX_SIDECHAIN_WET_MIX, MAX_STEREO_WIDTH, MAX_ZONE_GAIN_DB,
    MAX_ZONE_PAN, MIN_ADSR_SUSTAIN, MIN_ADSR_TIME_MS, MIN_CHOKE_FADE_MS, MIN_DYNAMIC_EQ_ATTACK_MS,
    MIN_DYNAMIC_EQ_FREQ_HZ, MIN_DYNAMIC_EQ_GAIN_DB, MIN_DYNAMIC_EQ_Q, MIN_DYNAMIC_EQ_RELEASE_MS,
    MIN_DYNAMIC_EQ_THRESHOLD_DB, MIN_FILTER_CUTOFF_HZ, MIN_FILTER_ENV_AMOUNT, MIN_FILTER_RESONANCE,
    MIN_LIMITER_LOOKAHEAD_MS, MIN_LIMITER_RELEASE_MS, MIN_MACRO_VALUE, MIN_MASTERING_TARGET_LUFS,
    MIN_MASTERING_TRUE_PEAK_CEILING_DBTP, MIN_MIDI_VELOCITY, MIN_PITCH_CENTS, MIN_PITCH_SEMITONES,
    MIN_SAMPLER_POLYPHONY, MIN_SATURATION_DRIVE_DB, MIN_SIDECHAIN_ATTACK_MS, MIN_SIDECHAIN_KNEE_DB,
    MIN_SIDECHAIN_RATIO, MIN_SIDECHAIN_RELEASE_MS, MIN_SIDECHAIN_THRESHOLD_DB,
    MIN_SIDECHAIN_WET_MIX, MIN_STEREO_WIDTH, MIN_ZONE_GAIN_DB, MIN_ZONE_PAN, MacroBankSpec,
    MacroBinding, MacroSlot, MasteringChainSpec, MasteringLimiterSpec,
    ProjectSamplerMasteringState, SamplerFilterAdsr, SamplerMasteringError, SamplerMatrixSpec,
    SamplerZoneSpec, SidechainBinding, SidechainEndpoint,
};

pub fn validate_finite_in_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), SamplerMasteringError> {
    if !value.is_finite() {
        return Err(SamplerMasteringError::NonFiniteFloat { field, value });
    }
    if value < min || value > max {
        return Err(SamplerMasteringError::FloatOutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn validate_sampler_filter_adsr(
    filter: &SamplerFilterAdsr,
) -> Result<(), SamplerMasteringError> {
    validate_finite_in_range(
        "filter_adsr.cutoff_hz",
        filter.cutoff_hz,
        MIN_FILTER_CUTOFF_HZ,
        MAX_FILTER_CUTOFF_HZ,
    )?;
    validate_finite_in_range(
        "filter_adsr.resonance",
        filter.resonance,
        MIN_FILTER_RESONANCE,
        MAX_FILTER_RESONANCE,
    )?;
    validate_finite_in_range(
        "filter_adsr.attack_ms",
        filter.attack_ms,
        MIN_ADSR_TIME_MS,
        MAX_ADSR_TIME_MS,
    )?;
    validate_finite_in_range(
        "filter_adsr.decay_ms",
        filter.decay_ms,
        MIN_ADSR_TIME_MS,
        MAX_ADSR_TIME_MS,
    )?;
    validate_finite_in_range(
        "filter_adsr.sustain",
        filter.sustain,
        MIN_ADSR_SUSTAIN,
        MAX_ADSR_SUSTAIN,
    )?;
    validate_finite_in_range(
        "filter_adsr.release_ms",
        filter.release_ms,
        MIN_ADSR_TIME_MS,
        MAX_ADSR_TIME_MS,
    )?;
    validate_finite_in_range(
        "filter_adsr.envelope_amount",
        filter.envelope_amount,
        MIN_FILTER_ENV_AMOUNT,
        MAX_FILTER_ENV_AMOUNT,
    )?;
    Ok(())
}

pub fn validate_sampler_zone(
    zone: &SamplerZoneSpec,
    asset_frame_count: Option<u64>,
) -> Result<(), SamplerMasteringError> {
    if zone.key_range.low > zone.key_range.high || zone.key_range.high > MAX_MIDI_KEY {
        return Err(SamplerMasteringError::InvalidKeyRange {
            low: zone.key_range.low,
            high: zone.key_range.high,
        });
    }
    if zone.root_key > MAX_MIDI_KEY {
        return Err(SamplerMasteringError::InvalidRootKey {
            root_key: zone.root_key,
        });
    }
    if zone.velocity_range.low < MIN_MIDI_VELOCITY
        || zone.velocity_range.low > zone.velocity_range.high
        || zone.velocity_range.high > MAX_MIDI_VELOCITY
    {
        return Err(SamplerMasteringError::InvalidVelocityRange {
            low: zone.velocity_range.low,
            high: zone.velocity_range.high,
        });
    }
    if zone.start_frame >= zone.end_frame {
        return Err(SamplerMasteringError::InvalidFrameRange {
            start_frame: zone.start_frame,
            end_frame: zone.end_frame,
        });
    }
    if let Some(frame_count) = asset_frame_count
        && zone.end_frame > frame_count
    {
        return Err(SamplerMasteringError::FrameRangeExceedsAsset {
            end_frame: zone.end_frame,
            asset_frame_count: frame_count,
        });
    }
    if let Some(loop_range) = zone.loop_range {
        if loop_range.start_frame >= loop_range.end_frame {
            return Err(SamplerMasteringError::InvalidLoopRange {
                start_frame: loop_range.start_frame,
                end_frame: loop_range.end_frame,
            });
        }
        if loop_range.start_frame < zone.start_frame || loop_range.end_frame > zone.end_frame {
            return Err(SamplerMasteringError::LoopRangeOutOfZoneBounds {
                loop_start: loop_range.start_frame,
                loop_end: loop_range.end_frame,
                zone_start: zone.start_frame,
                zone_end: zone.end_frame,
            });
        }
    }
    if !(MIN_PITCH_SEMITONES..=MAX_PITCH_SEMITONES).contains(&zone.pitch_semitones) {
        return Err(SamplerMasteringError::InvalidPitchSemitones {
            value: zone.pitch_semitones,
        });
    }
    validate_finite_in_range(
        "zone.pitch_cents",
        zone.pitch_cents,
        MIN_PITCH_CENTS,
        MAX_PITCH_CENTS,
    )?;
    validate_finite_in_range(
        "zone.gain_db",
        zone.gain_db,
        MIN_ZONE_GAIN_DB,
        MAX_ZONE_GAIN_DB,
    )?;
    validate_finite_in_range("zone.pan", zone.pan, MIN_ZONE_PAN, MAX_ZONE_PAN)?;
    validate_sampler_filter_adsr(&zone.filter_adsr)?;
    Ok(())
}

pub fn validate_sampler_matrix(
    matrix: &SamplerMatrixSpec,
    project: Option<&Project>,
) -> Result<(), SamplerMasteringError> {
    if let Some(project) = project
        && !project.tracks.contains_key(&matrix.track_id)
    {
        return Err(SamplerMasteringError::TrackNotFound(matrix.track_id));
    }
    if !(MIN_SAMPLER_POLYPHONY..=MAX_SAMPLER_POLYPHONY).contains(&matrix.max_polyphony) {
        return Err(SamplerMasteringError::InvalidPolyphony {
            value: matrix.max_polyphony,
        });
    }
    validate_finite_in_range(
        "matrix.choke_fade_ms",
        matrix.choke_fade_ms,
        MIN_CHOKE_FADE_MS,
        MAX_CHOKE_FADE_MS,
    )?;

    let mut seen_ids = BTreeSet::new();
    for zone in &matrix.zones {
        if !seen_ids.insert(zone.zone_id) {
            return Err(SamplerMasteringError::DuplicateSamplerZoneId {
                track_id: matrix.track_id,
                zone_id: zone.zone_id,
            });
        }
        let asset_frame_count = if let Some(project) = project {
            let asset = project
                .audio_assets
                .get(&zone.asset_id)
                .ok_or(SamplerMasteringError::AudioAssetNotFound(zone.asset_id))?;
            Some(asset.frame_count)
        } else {
            None
        };
        validate_sampler_zone(zone, asset_frame_count)?;
    }
    Ok(())
}

pub fn validate_sidechain_endpoint(
    endpoint: SidechainEndpoint,
    project: Option<&Project>,
) -> Result<(), SamplerMasteringError> {
    let Some(project) = project else {
        return Ok(());
    };
    match endpoint {
        SidechainEndpoint::Track { track_id } => {
            if !project.tracks.contains_key(&track_id) {
                return Err(SamplerMasteringError::TrackNotFound(track_id));
            }
        }
        SidechainEndpoint::Bus { bus_id } => {
            if !project.buses.contains_key(&bus_id) {
                return Err(SamplerMasteringError::BusNotFound(bus_id));
            }
        }
        SidechainEndpoint::Master => {}
    }
    Ok(())
}

pub fn validate_sidechain_binding(
    binding: &SidechainBinding,
    project: Option<&Project>,
) -> Result<(), SamplerMasteringError> {
    if binding.target == binding.source {
        return Err(SamplerMasteringError::SelfLoopSidechainBinding {
            endpoint: binding.target,
        });
    }
    validate_sidechain_endpoint(binding.target, project)?;
    validate_sidechain_endpoint(binding.source, project)?;
    validate_finite_in_range(
        "sidechain.threshold_db",
        binding.threshold_db,
        MIN_SIDECHAIN_THRESHOLD_DB,
        MAX_SIDECHAIN_THRESHOLD_DB,
    )?;
    validate_finite_in_range(
        "sidechain.ratio",
        binding.ratio,
        MIN_SIDECHAIN_RATIO,
        MAX_SIDECHAIN_RATIO,
    )?;
    validate_finite_in_range(
        "sidechain.attack_ms",
        binding.attack_ms,
        MIN_SIDECHAIN_ATTACK_MS,
        MAX_SIDECHAIN_ATTACK_MS,
    )?;
    validate_finite_in_range(
        "sidechain.release_ms",
        binding.release_ms,
        MIN_SIDECHAIN_RELEASE_MS,
        MAX_SIDECHAIN_RELEASE_MS,
    )?;
    validate_finite_in_range(
        "sidechain.knee_db",
        binding.knee_db,
        MIN_SIDECHAIN_KNEE_DB,
        MAX_SIDECHAIN_KNEE_DB,
    )?;
    validate_finite_in_range(
        "sidechain.wet_mix",
        binding.wet_mix,
        MIN_SIDECHAIN_WET_MIX,
        MAX_SIDECHAIN_WET_MIX,
    )?;
    Ok(())
}

pub fn validate_dynamic_eq_band(band: &DynamicEqBandSpec) -> Result<(), SamplerMasteringError> {
    validate_finite_in_range(
        "dynamic_eq.frequency_hz",
        band.frequency_hz,
        MIN_DYNAMIC_EQ_FREQ_HZ,
        MAX_DYNAMIC_EQ_FREQ_HZ,
    )?;
    validate_finite_in_range("dynamic_eq.q", band.q, MIN_DYNAMIC_EQ_Q, MAX_DYNAMIC_EQ_Q)?;
    validate_finite_in_range(
        "dynamic_eq.static_gain_db",
        band.static_gain_db,
        MIN_DYNAMIC_EQ_GAIN_DB,
        MAX_DYNAMIC_EQ_GAIN_DB,
    )?;
    validate_finite_in_range(
        "dynamic_eq.dynamic_threshold_db",
        band.dynamic_threshold_db,
        MIN_DYNAMIC_EQ_THRESHOLD_DB,
        MAX_DYNAMIC_EQ_THRESHOLD_DB,
    )?;
    validate_finite_in_range(
        "dynamic_eq.max_dynamic_gain_db",
        band.max_dynamic_gain_db,
        MIN_DYNAMIC_EQ_GAIN_DB,
        MAX_DYNAMIC_EQ_GAIN_DB,
    )?;
    validate_finite_in_range(
        "dynamic_eq.attack_ms",
        band.attack_ms,
        MIN_DYNAMIC_EQ_ATTACK_MS,
        MAX_DYNAMIC_EQ_ATTACK_MS,
    )?;
    validate_finite_in_range(
        "dynamic_eq.release_ms",
        band.release_ms,
        MIN_DYNAMIC_EQ_RELEASE_MS,
        MAX_DYNAMIC_EQ_RELEASE_MS,
    )?;
    Ok(())
}

pub fn validate_mastering_limiter(
    limiter: &MasteringLimiterSpec,
) -> Result<(), SamplerMasteringError> {
    if !limiter.true_peak_ceiling_dbtp.is_finite()
        || limiter.true_peak_ceiling_dbtp < MIN_MASTERING_TRUE_PEAK_CEILING_DBTP
        || limiter.true_peak_ceiling_dbtp > MAX_MASTERING_TRUE_PEAK_CEILING_DBTP
    {
        return Err(SamplerMasteringError::InvalidTruePeakCeilingDbtp {
            value: limiter.true_peak_ceiling_dbtp,
        });
    }
    validate_finite_in_range(
        "limiter.release_ms",
        limiter.release_ms,
        MIN_LIMITER_RELEASE_MS,
        MAX_LIMITER_RELEASE_MS,
    )?;
    validate_finite_in_range(
        "limiter.lookahead_ms",
        limiter.lookahead_ms,
        MIN_LIMITER_LOOKAHEAD_MS,
        MAX_LIMITER_LOOKAHEAD_MS,
    )?;
    validate_finite_in_range(
        "limiter.target_lufs",
        limiter.target_lufs,
        MIN_MASTERING_TARGET_LUFS,
        MAX_MASTERING_TARGET_LUFS,
    )?;
    Ok(())
}

pub fn validate_mastering_chain(
    chain: &MasteringChainSpec,
    project: Option<&Project>,
) -> Result<(), SamplerMasteringError> {
    if let Some(sidechain) = &chain.sidechain {
        validate_sidechain_binding(sidechain, project)?;
    }
    let mut seen_band_ids = BTreeSet::new();
    for band in &chain.dynamic_eq_bands {
        if !seen_band_ids.insert(band.band_id.as_str()) {
            return Err(SamplerMasteringError::DuplicateDynamicEqBandId {
                band_id: band.band_id.as_str().to_string(),
            });
        }
        validate_dynamic_eq_band(band)?;
    }
    validate_mastering_limiter(&chain.limiter)?;
    validate_finite_in_range(
        "mastering_chain.saturation_drive_db",
        chain.saturation_drive_db,
        MIN_SATURATION_DRIVE_DB,
        MAX_SATURATION_DRIVE_DB,
    )?;
    validate_finite_in_range(
        "mastering_chain.stereo_width",
        chain.stereo_width,
        MIN_STEREO_WIDTH,
        MAX_STEREO_WIDTH,
    )?;
    Ok(())
}

pub fn validate_macro_binding(
    slot_index: u8,
    binding: &MacroBinding,
) -> Result<(), SamplerMasteringError> {
    if !binding.min_value.is_finite() {
        return Err(SamplerMasteringError::NonFiniteFloat {
            field: "macro_binding.min_value",
            value: binding.min_value,
        });
    }
    if !binding.max_value.is_finite() {
        return Err(SamplerMasteringError::NonFiniteFloat {
            field: "macro_binding.max_value",
            value: binding.max_value,
        });
    }
    if binding.min_value > binding.max_value {
        return Err(SamplerMasteringError::InvertedMacroRange {
            slot_index,
            target_param: binding.target_param.as_str().to_string(),
            min_value: binding.min_value,
            max_value: binding.max_value,
        });
    }
    Ok(())
}

pub fn validate_macro_slot(
    expected_index: u8,
    slot: &MacroSlot,
) -> Result<(), SamplerMasteringError> {
    if usize::from(slot.index) >= MACRO_SLOT_COUNT {
        return Err(SamplerMasteringError::InvalidMacroSlotIndex { index: slot.index });
    }
    if slot.index != expected_index {
        return Err(SamplerMasteringError::MacroSlotIndexMismatch {
            expected: expected_index,
            actual: slot.index,
        });
    }
    validate_finite_in_range(
        "macro_slot.value",
        slot.value,
        MIN_MACRO_VALUE,
        MAX_MACRO_VALUE,
    )?;
    let mut seen_targets = BTreeSet::new();
    for binding in &slot.bindings {
        if !seen_targets.insert(binding.target_param.as_str()) {
            return Err(SamplerMasteringError::DuplicateMacroBindingTarget {
                slot_index: slot.index,
                target_param: binding.target_param.as_str().to_string(),
            });
        }
        validate_macro_binding(slot.index, binding)?;
    }
    Ok(())
}

pub fn validate_macro_bank(bank: &MacroBankSpec) -> Result<(), SamplerMasteringError> {
    for (idx, slot) in bank.slots.iter().enumerate() {
        let expected = u8::try_from(idx)
            .map_err(|_| SamplerMasteringError::InvalidMacroSlotIndex { index: u8::MAX })?;
        validate_macro_slot(expected, slot)?;
    }
    Ok(())
}

pub fn validate_project_sampler_mastering(
    project: &Project,
    state: &ProjectSamplerMasteringState,
) -> Result<(), SamplerMasteringError> {
    for (&track_id, matrix) in &state.sampler_matrices {
        if track_id != matrix.track_id {
            return Err(SamplerMasteringError::SamplerMatrixTrackMismatch {
                key: track_id,
                spec: matrix.track_id,
            });
        }
        validate_sampler_matrix(matrix, Some(project))?;
    }
    if let Some(chain) = &state.mastering_chain {
        validate_mastering_chain(chain, Some(project))?;
    }
    if let Some(bank) = &state.macro_bank {
        validate_macro_bank(bank)?;
    }
    Ok(())
}
