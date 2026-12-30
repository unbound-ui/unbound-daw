use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::NoteId;
use crate::model::Project;
use crate::mpe_expression::{
    DEFAULT_MPE_PITCH_BEND_RANGE_SEMITONES, MpeChannelAllocator, MpeExpressionError, MpeZoneConfig,
    MpeZoneKind,
};
use crate::scala_exchange::{
    MpeMicrotonalBend, ScalaExchangeError, ScalaKbmDoc, ScalaPitchValue, ScalaScaleDoc,
    compute_mpe_bend_for_freq, encode_mts_bulk_dump_sysex, encode_mts_single_note_sysex,
    format_kbm, format_scl, parse_kbm, parse_scl, recommended_mpe_bend_range_for_cent_precision,
};
use crate::tuning_system::{
    BuiltinTuningPresetId, PitchInterval, ReferencePitchPreset, TUNING_SYSTEM_EXTENSION_KEY,
    TUNING_SYSTEM_SCHEMA_VERSION, TuningCategory, TuningError, TuningKeyboardMap,
    TuningScaleDefinition, TuningSystemState, TuningTable128, builtin_tuning_preset,
    builtin_tuning_presets,
};

const FNV1A64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A64_PRIME: u64 = 0x0000_0100_0000_01b3;
const DEFAULT_MPE_TARGET_ERROR_CENTS: f64 = 0.01;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TuningSystemLoadStatus {
    Loaded,
    MissingUsingDefault,
    CorruptedFallback(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct VerifiedTuningEnvelope {
    schema_version: u32,
    checksum_fnv1a64: String,
    state: TuningSystemState,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MpeMicrotonalNoteAllocation {
    pub midi_channel: u8,
    pub base_midi_key: u8,
    pub pitch_bend_14bit: u16,
    pub pitch_bend_range_semitones: u8,
    pub residual_error_cents: f64,
}

#[must_use]
pub fn fnv1a64_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A64_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A64_PRIME);
    }
    hash
}

pub fn compute_tuning_state_fnv1a64(state: &TuningSystemState) -> Result<u64, TuningError> {
    state.validate()?;
    let bytes = serde_json::to_vec(state)?;
    Ok(fnv1a64_bytes(&bytes))
}

#[must_use]
pub fn showcase_tuning_system_state() -> TuningSystemState {
    let scale = builtin_tuning_preset(BuiltinTuningPresetId::ChineseSanfenSunyi);
    let mut custom_scales = BTreeMap::new();
    let just = builtin_tuning_preset(BuiltinTuningPresetId::JustIntonation5Limit);
    custom_scales.insert(just.id.clone(), just);
    TuningSystemState {
        schema_version: TUNING_SYSTEM_SCHEMA_VERSION,
        active_scale: scale,
        keyboard_map: TuningKeyboardMap::linear_default(),
        reference_pitch: ReferencePitchPreset::Standard440,
        adaptive_just_enabled: true,
        adaptive_just_depth: 0.75,
        custom_scales,
    }
}

pub fn save_project_tuning_system_verified(
    project: &mut Project,
    state: &TuningSystemState,
) -> Result<u64, TuningError> {
    let checksum = compute_tuning_state_fnv1a64(state)?;
    let envelope = VerifiedTuningEnvelope {
        schema_version: TUNING_SYSTEM_SCHEMA_VERSION,
        checksum_fnv1a64: format!("{checksum:016x}"),
        state: state.clone(),
    };
    let value = serde_json::to_value(envelope)?;
    project
        .extra_fields
        .insert(TUNING_SYSTEM_EXTENSION_KEY.to_owned(), value);
    Ok(checksum)
}

#[must_use]
pub fn load_project_tuning_system_with_status(
    project: &Project,
) -> (TuningSystemState, TuningSystemLoadStatus) {
    let Some(raw) = project.extra_fields.get(TUNING_SYSTEM_EXTENSION_KEY) else {
        return (
            TuningSystemState::standard_12tet(),
            TuningSystemLoadStatus::MissingUsingDefault,
        );
    };

    if raw.get("checksum_fnv1a64").is_some() {
        let envelope: VerifiedTuningEnvelope = match serde_json::from_value(raw.clone()) {
            Ok(parsed) => parsed,
            Err(err) => {
                return (
                    TuningSystemState::standard_12tet(),
                    TuningSystemLoadStatus::CorruptedFallback(err.to_string()),
                );
            }
        };
        if envelope.schema_version != TUNING_SYSTEM_SCHEMA_VERSION {
            return (
                TuningSystemState::standard_12tet(),
                TuningSystemLoadStatus::CorruptedFallback(format!(
                    "unsupported schema version {}",
                    envelope.schema_version
                )),
            );
        }
        let actual_checksum = match compute_tuning_state_fnv1a64(&envelope.state) {
            Ok(sum) => sum,
            Err(err) => {
                return (
                    TuningSystemState::standard_12tet(),
                    TuningSystemLoadStatus::CorruptedFallback(err.to_string()),
                );
            }
        };
        let expected_hex = format!("{actual_checksum:016x}");
        if !envelope
            .checksum_fnv1a64
            .eq_ignore_ascii_case(&expected_hex)
        {
            return (
                TuningSystemState::standard_12tet(),
                TuningSystemLoadStatus::CorruptedFallback(format!(
                    "checksum mismatch: expected {expected_hex}, got {}",
                    envelope.checksum_fnv1a64
                )),
            );
        }
        return (envelope.state, TuningSystemLoadStatus::Loaded);
    }

    match serde_json::from_value::<TuningSystemState>(raw.clone()) {
        Ok(state) => match state.validate() {
            Ok(()) => (state, TuningSystemLoadStatus::Loaded),
            Err(err) => (
                TuningSystemState::standard_12tet(),
                TuningSystemLoadStatus::CorruptedFallback(err.to_string()),
            ),
        },
        Err(err) => (
            TuningSystemState::standard_12tet(),
            TuningSystemLoadStatus::CorruptedFallback(err.to_string()),
        ),
    }
}

pub fn store_project_tuning_system_optional(
    project: &mut Project,
    state: Option<&TuningSystemState>,
) -> Result<(), TuningError> {
    match state {
        Some(tuning) => {
            let _ = save_project_tuning_system_verified(project, tuning)?;
            Ok(())
        }
        None => {
            project.extra_fields.remove(TUNING_SYSTEM_EXTENSION_KEY);
            Ok(())
        }
    }
}

pub fn compute_project_tuning_table(
    state: &TuningSystemState,
) -> Result<TuningTable128, TuningError> {
    TuningTable128::compute(
        &state.active_scale,
        &state.keyboard_map,
        state.reference_pitch,
    )
}

#[must_use]
pub fn table_to_freq_array(table: &TuningTable128) -> [f64; 128] {
    let mut freqs = [440.0_f64; 128];
    for (idx, entry) in table.entries.iter().enumerate() {
        freqs[idx] = if entry.active && entry.freq_hz.is_finite() && entry.freq_hz > 0.0 {
            entry.freq_hz
        } else {
            table.reference_freq_hz * 2.0_f64.powf((idx as f64 - 69.0) / 12.0)
        };
    }
    freqs
}

pub fn scale_definition_to_scala_doc(
    scale: &TuningScaleDefinition,
) -> Result<ScalaScaleDoc, TuningError> {
    scale.validate()?;
    let degrees = scale
        .degrees
        .iter()
        .map(|interval| match *interval {
            PitchInterval::Cents(cents) => ScalaPitchValue::Cents(cents),
            PitchInterval::Ratio {
                numerator,
                denominator,
            } => ScalaPitchValue::Ratio {
                numerator,
                denominator,
            },
        })
        .collect();
    let description = if scale.description_zh.trim().is_empty() {
        scale.name_zh.clone()
    } else {
        scale.description_zh.clone()
    };
    Ok(ScalaScaleDoc {
        description,
        degrees,
    })
}

pub fn scala_doc_to_scale_definition(
    id: &str,
    name_zh: &str,
    doc: &ScalaScaleDoc,
) -> Result<TuningScaleDefinition, TuningError> {
    if doc.degrees.is_empty() {
        return Err(TuningError::EmptyDegrees);
    }
    let degrees: Vec<PitchInterval> = doc
        .degrees
        .iter()
        .map(|value| match *value {
            ScalaPitchValue::Cents(cents) => PitchInterval::Cents(cents),
            ScalaPitchValue::Ratio {
                numerator,
                denominator,
            } => PitchInterval::Ratio {
                numerator,
                denominator,
            },
        })
        .collect();
    let last_index = degrees.len() - 1;
    let period_cents = degrees[last_index].to_cents(last_index)?;
    let degree_labels_zh = (0..degrees.len())
        .map(|idx| format!("音级 {}", idx + 1))
        .collect();
    let scale = TuningScaleDefinition {
        id: id.to_owned(),
        name_zh: name_zh.to_owned(),
        category: TuningCategory::CustomImported,
        description_zh: if doc.description.trim().is_empty() {
            name_zh.to_owned()
        } else {
            doc.description.clone()
        },
        period_cents,
        degrees,
        degree_labels_zh,
    };
    scale.validate()?;
    Ok(scale)
}

pub fn scala_kbm_to_keyboard_map(kbm: &ScalaKbmDoc) -> Result<TuningKeyboardMap, TuningError> {
    let map = TuningKeyboardMap {
        map_size: kbm.map_size,
        first_midi_key: kbm.first_midi_key,
        last_midi_key: kbm.last_midi_key,
        middle_midi_key: kbm.middle_midi_key,
        reference_midi_key: kbm.reference_midi_key,
        reference_freq_hz: kbm.reference_freq_hz,
        formal_octave_degree: kbm.formal_octave_degree,
        key_to_degree: kbm.key_mapping.clone(),
    };
    Ok(map)
}

#[must_use]
pub fn keyboard_map_to_scala_kbm(map: &TuningKeyboardMap) -> ScalaKbmDoc {
    ScalaKbmDoc {
        map_size: map.map_size,
        first_midi_key: map.first_midi_key,
        last_midi_key: map.last_midi_key,
        middle_midi_key: map.middle_midi_key,
        reference_midi_key: map.reference_midi_key,
        reference_freq_hz: map.reference_freq_hz,
        formal_octave_degree: map.formal_octave_degree,
        key_mapping: map.key_to_degree.clone(),
    }
}

pub fn export_tuning_state_to_scl(state: &TuningSystemState) -> Result<String, ScalaExchangeError> {
    let doc = scale_definition_to_scala_doc(&state.active_scale).map_err(|err| {
        ScalaExchangeError::InvalidScale {
            message: err.to_string(),
        }
    })?;
    format_scl(&doc)
}

pub fn import_scl_into_state(
    state: &mut TuningSystemState,
    id: &str,
    name_zh: &str,
    scl_text: &str,
) -> Result<TuningTable128, ScalaExchangeError> {
    let doc = parse_scl(scl_text)?;
    let scale = scala_doc_to_scale_definition(id, name_zh, &doc).map_err(|err| {
        ScalaExchangeError::InvalidScale {
            message: err.to_string(),
        }
    })?;
    let mut next_map = state.keyboard_map.clone();
    if next_map.validate(scale.degrees.len()).is_err() {
        next_map = TuningKeyboardMap::linear_default();
        if let Ok(hz) = state.reference_pitch.freq_hz() {
            next_map.reference_freq_hz = hz;
        }
    }
    let table =
        TuningTable128::compute(&scale, &next_map, state.reference_pitch).map_err(|err| {
            ScalaExchangeError::InvalidScale {
                message: err.to_string(),
            }
        })?;
    state.active_scale = scale.clone();
    state.keyboard_map = next_map;
    state.custom_scales.insert(scale.id.clone(), scale);
    Ok(table)
}

pub fn export_tuning_state_to_kbm(state: &TuningSystemState) -> Result<String, ScalaExchangeError> {
    let kbm = keyboard_map_to_scala_kbm(&state.keyboard_map);
    format_kbm(&kbm)
}

pub fn import_kbm_into_state(
    state: &mut TuningSystemState,
    kbm_text: &str,
) -> Result<TuningTable128, ScalaExchangeError> {
    let doc = parse_kbm(kbm_text)?;
    let map = scala_kbm_to_keyboard_map(&doc).map_err(|err| ScalaExchangeError::InvalidKbm {
        message: err.to_string(),
    })?;
    map.validate(state.active_scale.degrees.len())
        .map_err(|err| ScalaExchangeError::InvalidKbm {
            message: err.to_string(),
        })?;
    let ref_pitch = ReferencePitchPreset::from_hz(map.reference_freq_hz).map_err(|err| {
        ScalaExchangeError::InvalidKbm {
            message: err.to_string(),
        }
    })?;
    let table = TuningTable128::compute(&state.active_scale, &map, ref_pitch).map_err(|err| {
        ScalaExchangeError::InvalidKbm {
            message: err.to_string(),
        }
    })?;
    state.keyboard_map = map;
    state.reference_pitch = ref_pitch;
    Ok(table)
}

const MTS_SAFE_MIN_FREQ_HZ: f64 = 8.176;
const MTS_SAFE_MAX_FREQ_HZ: f64 = 13_289.0;

pub fn export_tuning_table_to_mts_bulk_sysex(
    table: &TuningTable128,
    device_id: u8,
    program: u8,
    name_ascii: &str,
) -> Result<Vec<u8>, ScalaExchangeError> {
    let mut freqs = table_to_freq_array(table);
    for freq in &mut freqs {
        *freq = freq.clamp(MTS_SAFE_MIN_FREQ_HZ, MTS_SAFE_MAX_FREQ_HZ);
    }
    encode_mts_bulk_dump_sysex(device_id, program, name_ascii, &freqs)
}

pub fn export_tuning_key_to_mts_single_sysex(
    table: &TuningTable128,
    device_id: u8,
    program: u8,
    midi_key: u8,
) -> Result<[u8; 12], ScalaExchangeError> {
    let freq_hz = table
        .freq_hz(midi_key)
        .clamp(MTS_SAFE_MIN_FREQ_HZ, MTS_SAFE_MAX_FREQ_HZ);
    encode_mts_single_note_sysex(device_id, program, midi_key, freq_hz)
}

pub fn compute_mpe_bend_for_key(
    table: &TuningTable128,
    midi_key: u8,
    pitch_bend_range_semitones: u8,
) -> Result<MpeMicrotonalBend, ScalaExchangeError> {
    let freq_hz = table.freq_hz(midi_key);
    compute_mpe_bend_for_freq(freq_hz, table.reference_freq_hz, pitch_bend_range_semitones)
}

pub fn allocate_mpe_microtonal_note(
    allocator: &mut MpeChannelAllocator,
    table: &TuningTable128,
    midi_key: u8,
    pitch_bend_range_semitones: u8,
) -> Result<MpeMicrotonalNoteAllocation, ScalaExchangeError> {
    let bend = compute_mpe_bend_for_key(table, midi_key, pitch_bend_range_semitones)?;
    let note_id = NoteId::new(u64::from(midi_key) + 1);
    let assignment = allocator
        .note_on(MpeZoneKind::Lower, note_id)
        .map_err(|err| ScalaExchangeError::InvalidMpeParameter {
            message: err.to_string(),
        })?;
    Ok(MpeMicrotonalNoteAllocation {
        midi_channel: assignment.channel,
        base_midi_key: bend.base_midi_key,
        pitch_bend_14bit: bend.pitch_bend_14bit,
        pitch_bend_range_semitones: bend.pitch_bend_range_semitones,
        residual_error_cents: bend.residual_error_cents,
    })
}

pub fn default_mpe_microtonal_allocator() -> Result<MpeChannelAllocator, MpeExpressionError> {
    MpeChannelAllocator::new(MpeZoneConfig::default())
}

#[must_use]
pub fn recommended_mpe_range_for_table(table: &TuningTable128) -> u8 {
    let recommended = recommended_mpe_bend_range_for_cent_precision(
        table.max_abs_deviation_cents,
        DEFAULT_MPE_TARGET_ERROR_CENTS,
    );
    if recommended == 0 {
        DEFAULT_MPE_PITCH_BEND_RANGE_SEMITONES
    } else {
        recommended
    }
}

#[must_use]
pub fn find_builtin_tuning_by_id(id: &str) -> Option<TuningScaleDefinition> {
    builtin_tuning_presets()
        .into_iter()
        .find(|scale| scale.id == id)
}
