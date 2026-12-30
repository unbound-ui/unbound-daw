use std::collections::BTreeSet;

use crate::model::Project;

use super::bleed_config::{
    BandFilterConfig, MAX_BLEED_REJECTION_DB, MAX_DRY_WET_MIX, MAX_DYNAMICS_PRESERVE,
    MAX_FILTER_HZ, MAX_HYSTERESIS_DB, MAX_LOOKAHEAD_SAMPLES, MAX_MANUAL_OFFSET_SAMPLES,
    MAX_SEARCH_SAMPLES, MAX_SIDECHAIN_WEIGHT, MAX_THRESHOLD_DB, MIN_BLEED_REJECTION_DB,
    MIN_DRY_WET_MIX, MIN_DYNAMICS_PRESERVE, MIN_FILTER_HZ, MIN_HYSTERESIS_DB,
    MIN_MANUAL_OFFSET_SAMPLES, MIN_SEARCH_SAMPLES, MIN_SIDECHAIN_WEIGHT, MIN_THRESHOLD_DB,
    PhaseAlignConfig, SuppressedBleedConfig,
};
use super::commands::DrumTriggerError;
use super::types::{
    DrumTriggerChannel, DrumTriggerStudioState, MAX_ATTACK_MS, MAX_DECAY_MS,
    MAX_FINE_DELAY_SAMPLES, MAX_GAIN_DB_MILLI, MAX_PAN_MILLI, MAX_RETRIGGER_HOLDOFF_MS,
    MAX_RETRIGGER_SLOPE_DB_PER_MS, MAX_SUSTAIN_LEVEL, MAX_TUNE_CENTS, MAX_TUNE_SEMITONES_MILLI,
    MAX_VELOCITY, MIN_ATTACK_MS, MIN_DECAY_MS, MIN_FINE_DELAY_SAMPLES, MIN_GAIN_DB_MILLI,
    MIN_PAN_MILLI, MIN_RETRIGGER_HOLDOFF_MS, MIN_RETRIGGER_SLOPE_DB_PER_MS, MIN_SUSTAIN_LEVEL,
    MIN_TUNE_CENTS, MIN_TUNE_SEMITONES_MILLI, MIN_VELOCITY, TriggerSampleSlot,
};
use super::{
    EXTRA_FIELD_KEY, MAX_DRUM_CHANNELS, MAX_RR_VARIATIONS, MAX_TRIGGER_SLOTS, MAX_VELOCITY_LAYERS,
    SCHEMA_VERSION,
};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

struct Fnv1a64Hasher {
    state: u64,
}

impl Fnv1a64Hasher {
    const fn new() -> Self {
        Self {
            state: FNV1A_64_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV1A_64_PRIME);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.write_bytes(&[value]);
    }

    fn write_bool(&mut self, value: bool) {
        self.write_u8(u8::from(value));
    }

    fn write_u16(&mut self, value: u16) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_i16(&mut self, value: i16) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_i32(&mut self, value: i32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_f32(&mut self, value: f32) {
        let normalized = normalize_f32_zero(value);
        self.write_bytes(&normalized.to_bits().to_le_bytes());
    }

    fn write_str(&mut self, value: &str) {
        let len = u64::try_from(value.len()).unwrap_or(u64::MAX);
        self.write_u64(len);
        self.write_bytes(value.as_bytes());
    }

    const fn finish(self) -> u64 {
        self.state
    }
}

fn normalize_f32_zero(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

fn normalize_band_filter(band: &BandFilterConfig) -> BandFilterConfig {
    BandFilterConfig {
        low_cutoff_hz: normalize_f32_zero(band.low_cutoff_hz),
        high_cutoff_hz: normalize_f32_zero(band.high_cutoff_hz),
        low_weight: normalize_f32_zero(band.low_weight),
        mid_weight: normalize_f32_zero(band.mid_weight),
        high_weight: normalize_f32_zero(band.high_weight),
    }
}

fn normalize_bleed_config(cfg: &SuppressedBleedConfig) -> SuppressedBleedConfig {
    let sidechain_channel_ids = cfg
        .sidechain_channel_ids
        .iter()
        .map(|(&k, &v)| (k, normalize_f32_zero(v)))
        .collect();
    let mut sidechain_rules = cfg
        .sidechain_rules
        .iter()
        .map(|rule| super::bleed_config::BleedSidechainRule {
            source_channel_id: rule.source_channel_id,
            weight: normalize_f32_zero(rule.weight),
            band_mask: normalize_band_filter(&rule.band_mask),
        })
        .collect::<Vec<_>>();
    sidechain_rules.sort_by_key(|rule| rule.source_channel_id);
    SuppressedBleedConfig {
        enabled: cfg.enabled,
        target_hpf_hz: normalize_f32_zero(cfg.target_hpf_hz),
        target_lpf_hz: normalize_f32_zero(cfg.target_lpf_hz),
        threshold_db: normalize_f32_zero(cfg.threshold_db),
        hysteresis_db: normalize_f32_zero(cfg.hysteresis_db),
        bleed_rejection_ratio_db: normalize_f32_zero(cfg.bleed_rejection_ratio_db),
        sidechain_channel_ids,
        band_filter: normalize_band_filter(&cfg.band_filter),
        sidechain_rules,
        lookahead_samples: cfg.lookahead_samples,
    }
}

fn normalize_phase_config(cfg: &PhaseAlignConfig) -> PhaseAlignConfig {
    PhaseAlignConfig {
        mode: cfg.mode,
        max_search_samples: cfg.max_search_samples,
        manual_offset_samples: normalize_f32_zero(cfg.manual_offset_samples),
        master_polarity_inverted: cfg.master_polarity_inverted,
        dry_wet_mix: normalize_f32_zero(cfg.dry_wet_mix),
        dynamics_preserve: normalize_f32_zero(cfg.dynamics_preserve),
    }
}

fn canonicalize_slot(slot: &TriggerSampleSlot) -> TriggerSampleSlot {
    let mut velocity_layers = slot.velocity_layers.clone();
    velocity_layers.sort_by_key(|layer| (layer.min_velocity, layer.max_velocity));
    TriggerSampleSlot {
        slot_index: slot.slot_index,
        enabled: slot.enabled,
        name: slot.name.clone(),
        gain_db_milli: slot.gain_db_milli,
        pan_milli: slot.pan_milli,
        polarity_inverted: slot.polarity_inverted,
        fine_delay_samples: normalize_f32_zero(slot.fine_delay_samples),
        tune_semitones_milli: slot.tune_semitones_milli,
        attack_ms: normalize_f32_zero(slot.attack_ms),
        decay_ms: normalize_f32_zero(slot.decay_ms),
        sustain_level: normalize_f32_zero(slot.sustain_level),
        mute: slot.mute,
        solo: slot.solo,
        rr_mode: slot.rr_mode,
        velocity_layers,
    }
}

pub fn canonicalize_state(state: &DrumTriggerStudioState) -> DrumTriggerStudioState {
    let mut channels = std::collections::BTreeMap::new();
    for (&key, channel) in &state.channels {
        let mut slots = channel
            .slots
            .iter()
            .map(canonicalize_slot)
            .collect::<Vec<_>>();
        slots.sort_by_key(|slot| slot.slot_index);
        channels.insert(
            key,
            DrumTriggerChannel {
                channel_id: channel.channel_id,
                name: channel.name.clone(),
                piece_kind: channel.piece_kind,
                enabled: channel.enabled,
                slots,
                bleed_config: normalize_bleed_config(&channel.bleed_config),
                phase_config: normalize_phase_config(&channel.phase_config),
                retrigger_holdoff_ms: normalize_f32_zero(channel.retrigger_holdoff_ms),
                retrigger_mask_slope_db_per_ms: normalize_f32_zero(
                    channel.retrigger_mask_slope_db_per_ms,
                ),
            },
        );
    }
    DrumTriggerStudioState {
        schema_version: state.schema_version,
        channels,
    }
}

fn validate_f32_range(field: &str, value: f32, min: f32, max: f32) -> Result<(), DrumTriggerError> {
    if !value.is_finite() {
        return Err(DrumTriggerError::NonFiniteParameter {
            field: field.to_owned(),
        });
    }
    if value < min || value > max {
        return Err(DrumTriggerError::OutOfRange {
            field: field.to_owned(),
            value: f64::from(value),
            min: f64::from(min),
            max: f64::from(max),
        });
    }
    Ok(())
}

fn validate_i32_range(field: &str, value: i32, min: i32, max: i32) -> Result<(), DrumTriggerError> {
    if value < min || value > max {
        return Err(DrumTriggerError::OutOfRange {
            field: field.to_owned(),
            value: f64::from(value),
            min: f64::from(min),
            max: f64::from(max),
        });
    }
    Ok(())
}

fn validate_band_filter(prefix: &str, band: &BandFilterConfig) -> Result<(), DrumTriggerError> {
    validate_f32_range(
        &format!("{prefix}.low_cutoff_hz"),
        band.low_cutoff_hz,
        MIN_FILTER_HZ,
        MAX_FILTER_HZ,
    )?;
    validate_f32_range(
        &format!("{prefix}.high_cutoff_hz"),
        band.high_cutoff_hz,
        MIN_FILTER_HZ,
        MAX_FILTER_HZ,
    )?;
    if band.low_cutoff_hz >= band.high_cutoff_hz {
        return Err(DrumTriggerError::InvalidFrequencyOrder {
            field: prefix.to_owned(),
            low_hz: band.low_cutoff_hz,
            high_hz: band.high_cutoff_hz,
        });
    }
    validate_f32_range(
        &format!("{prefix}.low_weight"),
        band.low_weight,
        MIN_SIDECHAIN_WEIGHT,
        MAX_SIDECHAIN_WEIGHT,
    )?;
    validate_f32_range(
        &format!("{prefix}.mid_weight"),
        band.mid_weight,
        MIN_SIDECHAIN_WEIGHT,
        MAX_SIDECHAIN_WEIGHT,
    )?;
    validate_f32_range(
        &format!("{prefix}.high_weight"),
        band.high_weight,
        MIN_SIDECHAIN_WEIGHT,
        MAX_SIDECHAIN_WEIGHT,
    )?;
    Ok(())
}

pub fn validate_bleed_config(
    channel_id: u32,
    cfg: &SuppressedBleedConfig,
) -> Result<(), DrumTriggerError> {
    let prefix = format!("channel[{channel_id}].bleed_config");
    validate_f32_range(
        &format!("{prefix}.target_hpf_hz"),
        cfg.target_hpf_hz,
        MIN_FILTER_HZ,
        MAX_FILTER_HZ,
    )?;
    validate_f32_range(
        &format!("{prefix}.target_lpf_hz"),
        cfg.target_lpf_hz,
        MIN_FILTER_HZ,
        MAX_FILTER_HZ,
    )?;
    if cfg.target_hpf_hz >= cfg.target_lpf_hz {
        return Err(DrumTriggerError::InvalidFrequencyOrder {
            field: prefix.clone(),
            low_hz: cfg.target_hpf_hz,
            high_hz: cfg.target_lpf_hz,
        });
    }
    validate_f32_range(
        &format!("{prefix}.threshold_db"),
        cfg.threshold_db,
        MIN_THRESHOLD_DB,
        MAX_THRESHOLD_DB,
    )?;
    validate_f32_range(
        &format!("{prefix}.hysteresis_db"),
        cfg.hysteresis_db,
        MIN_HYSTERESIS_DB,
        MAX_HYSTERESIS_DB,
    )?;
    validate_f32_range(
        &format!("{prefix}.bleed_rejection_ratio_db"),
        cfg.bleed_rejection_ratio_db,
        MIN_BLEED_REJECTION_DB,
        MAX_BLEED_REJECTION_DB,
    )?;
    if cfg.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
        return Err(DrumTriggerError::OutOfRange {
            field: format!("{prefix}.lookahead_samples"),
            value: f64::from(cfg.lookahead_samples),
            min: 0.0,
            max: f64::from(MAX_LOOKAHEAD_SAMPLES),
        });
    }
    for (&source_id, &weight) in &cfg.sidechain_channel_ids {
        if source_id == channel_id {
            return Err(DrumTriggerError::InvalidSidechainSelfReference { channel_id });
        }
        validate_f32_range(
            &format!("{prefix}.sidechain_channel_ids[{source_id}]"),
            weight,
            MIN_SIDECHAIN_WEIGHT,
            MAX_SIDECHAIN_WEIGHT,
        )?;
    }
    validate_band_filter(&format!("{prefix}.band_filter"), &cfg.band_filter)?;
    for (idx, rule) in cfg.sidechain_rules.iter().enumerate() {
        if rule.source_channel_id == channel_id {
            return Err(DrumTriggerError::InvalidSidechainSelfReference { channel_id });
        }
        validate_f32_range(
            &format!("{prefix}.sidechain_rules[{idx}].weight"),
            rule.weight,
            MIN_SIDECHAIN_WEIGHT,
            MAX_SIDECHAIN_WEIGHT,
        )?;
        validate_band_filter(
            &format!("{prefix}.sidechain_rules[{idx}].band_mask"),
            &rule.band_mask,
        )?;
    }
    Ok(())
}

pub fn validate_phase_config(
    channel_id: u32,
    cfg: &PhaseAlignConfig,
) -> Result<(), DrumTriggerError> {
    let prefix = format!("channel[{channel_id}].phase_config");
    if cfg.max_search_samples < MIN_SEARCH_SAMPLES || cfg.max_search_samples > MAX_SEARCH_SAMPLES {
        return Err(DrumTriggerError::OutOfRange {
            field: format!("{prefix}.max_search_samples"),
            value: f64::from(cfg.max_search_samples),
            min: f64::from(MIN_SEARCH_SAMPLES),
            max: f64::from(MAX_SEARCH_SAMPLES),
        });
    }
    validate_f32_range(
        &format!("{prefix}.manual_offset_samples"),
        cfg.manual_offset_samples,
        MIN_MANUAL_OFFSET_SAMPLES,
        MAX_MANUAL_OFFSET_SAMPLES,
    )?;
    validate_f32_range(
        &format!("{prefix}.dry_wet_mix"),
        cfg.dry_wet_mix,
        MIN_DRY_WET_MIX,
        MAX_DRY_WET_MIX,
    )?;
    validate_f32_range(
        &format!("{prefix}.dynamics_preserve"),
        cfg.dynamics_preserve,
        MIN_DYNAMICS_PRESERVE,
        MAX_DYNAMICS_PRESERVE,
    )?;
    Ok(())
}

pub fn validate_slot(channel_id: u32, slot: &TriggerSampleSlot) -> Result<(), DrumTriggerError> {
    if usize::from(slot.slot_index) >= MAX_TRIGGER_SLOTS {
        return Err(DrumTriggerError::InvalidSlotIndex {
            slot_index: slot.slot_index,
            max: MAX_TRIGGER_SLOTS,
        });
    }
    if slot.name.trim().is_empty() {
        return Err(DrumTriggerError::EmptyField {
            field: format!("channel[{channel_id}].slot[{}].name", slot.slot_index),
        });
    }
    let prefix = format!("channel[{channel_id}].slot[{}]", slot.slot_index);
    validate_i32_range(
        &format!("{prefix}.gain_db_milli"),
        slot.gain_db_milli,
        MIN_GAIN_DB_MILLI,
        MAX_GAIN_DB_MILLI,
    )?;
    if slot.pan_milli < MIN_PAN_MILLI || slot.pan_milli > MAX_PAN_MILLI {
        return Err(DrumTriggerError::OutOfRange {
            field: format!("{prefix}.pan_milli"),
            value: f64::from(slot.pan_milli),
            min: f64::from(MIN_PAN_MILLI),
            max: f64::from(MAX_PAN_MILLI),
        });
    }
    validate_f32_range(
        &format!("{prefix}.fine_delay_samples"),
        slot.fine_delay_samples,
        MIN_FINE_DELAY_SAMPLES,
        MAX_FINE_DELAY_SAMPLES,
    )?;
    validate_i32_range(
        &format!("{prefix}.tune_semitones_milli"),
        slot.tune_semitones_milli,
        MIN_TUNE_SEMITONES_MILLI,
        MAX_TUNE_SEMITONES_MILLI,
    )?;
    validate_f32_range(
        &format!("{prefix}.attack_ms"),
        slot.attack_ms,
        MIN_ATTACK_MS,
        MAX_ATTACK_MS,
    )?;
    validate_f32_range(
        &format!("{prefix}.decay_ms"),
        slot.decay_ms,
        MIN_DECAY_MS,
        MAX_DECAY_MS,
    )?;
    validate_f32_range(
        &format!("{prefix}.sustain_level"),
        slot.sustain_level,
        MIN_SUSTAIN_LEVEL,
        MAX_SUSTAIN_LEVEL,
    )?;

    if slot.velocity_layers.len() > MAX_VELOCITY_LAYERS {
        return Err(DrumTriggerError::VelocityLayerLimitExceeded {
            channel_id,
            slot_index: slot.slot_index,
            count: slot.velocity_layers.len(),
            max: MAX_VELOCITY_LAYERS,
        });
    }

    if !slot.velocity_layers.is_empty() {
        let mut expected_start = MIN_VELOCITY;
        for (layer_index, layer) in slot.velocity_layers.iter().enumerate() {
            if layer.min_velocity < MIN_VELOCITY
                || layer.max_velocity > MAX_VELOCITY
                || layer.min_velocity > layer.max_velocity
            {
                return Err(DrumTriggerError::InvalidVelocityBounds {
                    channel_id,
                    slot_index: slot.slot_index,
                    layer_index,
                    min_velocity: layer.min_velocity,
                    max_velocity: layer.max_velocity,
                });
            }
            if layer.rr_asset_ids.len() > MAX_RR_VARIATIONS {
                return Err(DrumTriggerError::RoundRobinLimitExceeded {
                    channel_id,
                    slot_index: slot.slot_index,
                    layer_index,
                    count: layer.rr_asset_ids.len(),
                    max: MAX_RR_VARIATIONS,
                });
            }
            validate_i32_range(
                &format!("{prefix}.velocity_layers[{layer_index}].gain_db_milli"),
                layer.gain_db_milli,
                MIN_GAIN_DB_MILLI,
                MAX_GAIN_DB_MILLI,
            )?;
            validate_i32_range(
                &format!("{prefix}.velocity_layers[{layer_index}].tune_cents"),
                layer.tune_cents,
                MIN_TUNE_CENTS,
                MAX_TUNE_CENTS,
            )?;
            if layer.min_velocity < expected_start {
                return Err(DrumTriggerError::OverlappingVelocityLayers {
                    channel_id,
                    slot_index: slot.slot_index,
                    prev_max: expected_start.saturating_sub(1),
                    next_min: layer.min_velocity,
                });
            }
            if layer.min_velocity > expected_start {
                return Err(DrumTriggerError::VelocityLayerGap {
                    channel_id,
                    slot_index: slot.slot_index,
                    expected_start,
                    actual_start: layer.min_velocity,
                });
            }
            expected_start = layer.max_velocity.saturating_add(1);
        }
        if expected_start != MAX_VELOCITY.saturating_add(1) {
            return Err(DrumTriggerError::VelocityLayerGap {
                channel_id,
                slot_index: slot.slot_index,
                expected_start,
                actual_start: MAX_VELOCITY,
            });
        }
    }

    Ok(())
}

pub fn validate_channel(channel: &DrumTriggerChannel) -> Result<(), DrumTriggerError> {
    if channel.name.trim().is_empty() {
        return Err(DrumTriggerError::EmptyField {
            field: format!("channel[{}].name", channel.channel_id),
        });
    }
    if channel.slots.len() > MAX_TRIGGER_SLOTS {
        return Err(DrumTriggerError::SlotLimitExceeded {
            channel_id: channel.channel_id,
            count: channel.slots.len(),
            max: MAX_TRIGGER_SLOTS,
        });
    }
    let mut seen_slots = BTreeSet::new();
    for slot in &channel.slots {
        if !seen_slots.insert(slot.slot_index) {
            return Err(DrumTriggerError::DuplicateSlotIndex {
                channel_id: channel.channel_id,
                slot_index: slot.slot_index,
            });
        }
        validate_slot(channel.channel_id, slot)?;
    }
    validate_bleed_config(channel.channel_id, &channel.bleed_config)?;
    validate_phase_config(channel.channel_id, &channel.phase_config)?;
    validate_f32_range(
        &format!("channel[{}].retrigger_holdoff_ms", channel.channel_id),
        channel.retrigger_holdoff_ms,
        MIN_RETRIGGER_HOLDOFF_MS,
        MAX_RETRIGGER_HOLDOFF_MS,
    )?;
    validate_f32_range(
        &format!(
            "channel[{}].retrigger_mask_slope_db_per_ms",
            channel.channel_id
        ),
        channel.retrigger_mask_slope_db_per_ms,
        MIN_RETRIGGER_SLOPE_DB_PER_MS,
        MAX_RETRIGGER_SLOPE_DB_PER_MS,
    )?;
    Ok(())
}

pub fn validate_state(state: &DrumTriggerStudioState) -> Result<(), DrumTriggerError> {
    if state.schema_version == 0 || state.schema_version > SCHEMA_VERSION {
        return Err(DrumTriggerError::UnsupportedSchemaVersion {
            version: state.schema_version,
            max_supported: SCHEMA_VERSION,
        });
    }
    if state.channels.len() > MAX_DRUM_CHANNELS {
        return Err(DrumTriggerError::ChannelLimitExceeded {
            count: state.channels.len(),
            max: MAX_DRUM_CHANNELS,
        });
    }
    for (&key, channel) in &state.channels {
        if key != channel.channel_id {
            return Err(DrumTriggerError::MismatchedChannelKey {
                key,
                inner_id: channel.channel_id,
            });
        }
        validate_channel(channel)?;
    }
    Ok(())
}

pub fn encode_canonical_json(state: &DrumTriggerStudioState) -> Result<String, DrumTriggerError> {
    let canonical = canonicalize_state(state);
    validate_state(&canonical)?;
    serde_json::to_string(&canonical).map_err(|err| DrumTriggerError::SerializationFailed {
        reason: err.to_string(),
    })
}

pub fn decode_canonical_json(raw: &str) -> Result<DrumTriggerStudioState, DrumTriggerError> {
    let parsed: DrumTriggerStudioState =
        serde_json::from_str(raw).map_err(|err| DrumTriggerError::DeserializationFailed {
            reason: err.to_string(),
        })?;
    let canonical = canonicalize_state(&parsed);
    validate_state(&canonical)?;
    Ok(canonical)
}

pub fn save_drum_trigger_state(
    project: &mut Project,
    state: &DrumTriggerStudioState,
) -> Result<(), DrumTriggerError> {
    let canonical = canonicalize_state(state);
    validate_state(&canonical)?;
    let value =
        serde_json::to_value(&canonical).map_err(|err| DrumTriggerError::SerializationFailed {
            reason: err.to_string(),
        })?;
    project
        .extra_fields
        .insert(EXTRA_FIELD_KEY.to_owned(), value);
    Ok(())
}

pub fn load_drum_trigger_state(
    project: &Project,
) -> Result<DrumTriggerStudioState, DrumTriggerError> {
    let Some(raw_value) = project.extra_fields.get(EXTRA_FIELD_KEY) else {
        return Ok(DrumTriggerStudioState::new());
    };
    let parsed: DrumTriggerStudioState =
        serde_json::from_value(raw_value.clone()).map_err(|err| {
            DrumTriggerError::DeserializationFailed {
                reason: err.to_string(),
            }
        })?;
    let canonical = canonicalize_state(&parsed);
    validate_state(&canonical)?;
    Ok(canonical)
}

fn hash_band_filter(hasher: &mut Fnv1a64Hasher, band: &BandFilterConfig) {
    hasher.write_f32(band.low_cutoff_hz);
    hasher.write_f32(band.high_cutoff_hz);
    hasher.write_f32(band.low_weight);
    hasher.write_f32(band.mid_weight);
    hasher.write_f32(band.high_weight);
}

pub fn compute_state_fingerprint_fnv1a64(state: &DrumTriggerStudioState) -> u64 {
    let canonical = canonicalize_state(state);
    let mut hasher = Fnv1a64Hasher::new();
    hasher.write_str(EXTRA_FIELD_KEY);
    hasher.write_u32(canonical.schema_version);
    let channel_count = u64::try_from(canonical.channels.len()).unwrap_or(u64::MAX);
    hasher.write_u64(channel_count);
    for (&channel_key, channel) in &canonical.channels {
        hasher.write_u32(channel_key);
        hasher.write_u32(channel.channel_id);
        hasher.write_str(&channel.name);
        hasher.write_u8(channel.piece_kind.default_midi_note());
        hasher.write_str(channel.piece_kind.display_name_zh());
        hasher.write_bool(channel.enabled);
        hasher.write_f32(channel.retrigger_holdoff_ms);
        hasher.write_f32(channel.retrigger_mask_slope_db_per_ms);

        let bleed = &channel.bleed_config;
        hasher.write_bool(bleed.enabled);
        hasher.write_f32(bleed.target_hpf_hz);
        hasher.write_f32(bleed.target_lpf_hz);
        hasher.write_f32(bleed.threshold_db);
        hasher.write_f32(bleed.hysteresis_db);
        hasher.write_f32(bleed.bleed_rejection_ratio_db);
        hasher.write_u16(bleed.lookahead_samples);
        hash_band_filter(&mut hasher, &bleed.band_filter);
        let sc_count = u64::try_from(bleed.sidechain_channel_ids.len()).unwrap_or(u64::MAX);
        hasher.write_u64(sc_count);
        for (&source_id, &weight) in &bleed.sidechain_channel_ids {
            hasher.write_u32(source_id);
            hasher.write_f32(weight);
        }
        let rule_count = u64::try_from(bleed.sidechain_rules.len()).unwrap_or(u64::MAX);
        hasher.write_u64(rule_count);
        for rule in &bleed.sidechain_rules {
            hasher.write_u32(rule.source_channel_id);
            hasher.write_f32(rule.weight);
            hash_band_filter(&mut hasher, &rule.band_mask);
        }

        let phase = &channel.phase_config;
        hasher.write_u8(match phase.mode {
            super::bleed_config::PhaseAlignMode::AutoCrossCorr => 0,
            super::bleed_config::PhaseAlignMode::ManualSamples => 1,
            super::bleed_config::PhaseAlignMode::Disabled => 2,
        });
        hasher.write_u16(phase.max_search_samples);
        hasher.write_f32(phase.manual_offset_samples);
        hasher.write_bool(phase.master_polarity_inverted);
        hasher.write_f32(phase.dry_wet_mix);
        hasher.write_f32(phase.dynamics_preserve);

        let slot_count = u64::try_from(channel.slots.len()).unwrap_or(u64::MAX);
        hasher.write_u64(slot_count);
        for slot in &channel.slots {
            hasher.write_u8(slot.slot_index);
            hasher.write_bool(slot.enabled);
            hasher.write_str(&slot.name);
            hasher.write_i32(slot.gain_db_milli);
            hasher.write_i16(slot.pan_milli);
            hasher.write_bool(slot.polarity_inverted);
            hasher.write_f32(slot.fine_delay_samples);
            hasher.write_i32(slot.tune_semitones_milli);
            hasher.write_f32(slot.attack_ms);
            hasher.write_f32(slot.decay_ms);
            hasher.write_f32(slot.sustain_level);
            hasher.write_bool(slot.mute);
            hasher.write_bool(slot.solo);
            hasher.write_u8(match slot.rr_mode {
                super::types::RoundRobinMode::Sequential => 0,
                super::types::RoundRobinMode::NoRepeatDeterministic => 1,
                super::types::RoundRobinMode::AlternatingLeftRight => 2,
                super::types::RoundRobinMode::WeightedCycle => 3,
            });
            let layer_count = u64::try_from(slot.velocity_layers.len()).unwrap_or(u64::MAX);
            hasher.write_u64(layer_count);
            for layer in &slot.velocity_layers {
                hasher.write_u8(layer.min_velocity);
                hasher.write_u8(layer.max_velocity);
                hasher.write_i32(layer.gain_db_milli);
                hasher.write_i32(layer.tune_cents);
                let rr_count = u64::try_from(layer.rr_asset_ids.len()).unwrap_or(u64::MAX);
                hasher.write_u64(rr_count);
                for &asset_id in &layer.rr_asset_ids {
                    hasher.write_u64(asset_id.get());
                }
            }
        }
    }
    hasher.finish()
}
