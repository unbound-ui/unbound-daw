use crate::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;
use crate::patch::NonEmptyString;

use super::types::{
    DynamicEqBandSpec, EvaluatedMacroTarget, MACRO_SLOT_COUNT, MAX_MACRO_VALUE, MIN_MACRO_VALUE,
    MacroBankSpec, MacroBinding, MacroCurve, MacroSlot, MasteringChainSpec, MasteringLimiterSpec,
    MasteringPresetKind, SamplerMasteringError, SidechainBinding,
};
use super::validate::{
    validate_finite_in_range, validate_macro_bank, validate_macro_binding, validate_macro_slot,
    validate_mastering_chain,
};

const STREAMING_BALANCED_CEILING_DBTP: f64 = MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;
const WARM_TAPE_CEILING_DBTP: f64 = -1.2;
const HIGH_DYNAMIC_ACOUSTIC_CEILING_DBTP: f64 = -1.5;

fn required_non_empty(raw: &str) -> Result<NonEmptyString, SamplerMasteringError> {
    NonEmptyString::new(raw).map_err(|err| SamplerMasteringError::InvalidExtensionPayload {
        reason: err.to_string(),
    })
}

pub fn build_mastering_preset(
    preset: MasteringPresetKind,
    sidechain: Option<SidechainBinding>,
) -> Result<MasteringChainSpec, SamplerMasteringError> {
    let chain = match preset {
        MasteringPresetKind::StreamingBalanced => MasteringChainSpec {
            preset,
            sidechain,
            dynamic_eq_bands: vec![
                DynamicEqBandSpec {
                    band_id: required_non_empty("sub_tighten")?,
                    frequency_hz: 45.0,
                    q: 1.2,
                    static_gain_db: 0.0,
                    dynamic_threshold_db: -20.0,
                    max_dynamic_gain_db: -2.0,
                    attack_ms: 12.0,
                    release_ms: 90.0,
                    enabled: true,
                },
                DynamicEqBandSpec {
                    band_id: required_non_empty("mud_control")?,
                    frequency_hz: 280.0,
                    q: 1.8,
                    static_gain_db: -0.5,
                    dynamic_threshold_db: -22.0,
                    max_dynamic_gain_db: -2.5,
                    attack_ms: 15.0,
                    release_ms: 110.0,
                    enabled: true,
                },
                DynamicEqBandSpec {
                    band_id: required_non_empty("presence_polish")?,
                    frequency_hz: 3_200.0,
                    q: 1.4,
                    static_gain_db: 0.8,
                    dynamic_threshold_db: -18.0,
                    max_dynamic_gain_db: -1.5,
                    attack_ms: 8.0,
                    release_ms: 75.0,
                    enabled: true,
                },
                DynamicEqBandSpec {
                    band_id: required_non_empty("air_shelf")?,
                    frequency_hz: 11_000.0,
                    q: 0.8,
                    static_gain_db: 1.0,
                    dynamic_threshold_db: -24.0,
                    max_dynamic_gain_db: -1.0,
                    attack_ms: 6.0,
                    release_ms: 60.0,
                    enabled: true,
                },
            ],
            limiter: MasteringLimiterSpec {
                true_peak_ceiling_dbtp: STREAMING_BALANCED_CEILING_DBTP,
                release_ms: 65.0,
                lookahead_ms: 3.0,
                target_lufs: -14.0,
            },
            saturation_drive_db: 0.8,
            stereo_width: 1.05,
            bypass: false,
        },
        MasteringPresetKind::WarmTape => MasteringChainSpec {
            preset,
            sidechain,
            dynamic_eq_bands: vec![
                DynamicEqBandSpec {
                    band_id: required_non_empty("tape_low_bump")?,
                    frequency_hz: 85.0,
                    q: 0.9,
                    static_gain_db: 1.2,
                    dynamic_threshold_db: -18.0,
                    max_dynamic_gain_db: -1.5,
                    attack_ms: 18.0,
                    release_ms: 130.0,
                    enabled: true,
                },
                DynamicEqBandSpec {
                    band_id: required_non_empty("upper_mid_tame")?,
                    frequency_hz: 2_800.0,
                    q: 2.0,
                    static_gain_db: -0.6,
                    dynamic_threshold_db: -20.0,
                    max_dynamic_gain_db: -2.2,
                    attack_ms: 10.0,
                    release_ms: 85.0,
                    enabled: true,
                },
                DynamicEqBandSpec {
                    band_id: required_non_empty("tape_high_rolloff")?,
                    frequency_hz: 13_500.0,
                    q: 0.7,
                    static_gain_db: -0.8,
                    dynamic_threshold_db: -22.0,
                    max_dynamic_gain_db: -1.2,
                    attack_ms: 8.0,
                    release_ms: 70.0,
                    enabled: true,
                },
            ],
            limiter: MasteringLimiterSpec {
                true_peak_ceiling_dbtp: WARM_TAPE_CEILING_DBTP,
                release_ms: 95.0,
                lookahead_ms: 4.0,
                target_lufs: -12.5,
            },
            saturation_drive_db: 3.2,
            stereo_width: 0.96,
            bypass: false,
        },
        MasteringPresetKind::HighDynamicAcoustic => MasteringChainSpec {
            preset,
            sidechain,
            dynamic_eq_bands: vec![
                DynamicEqBandSpec {
                    band_id: required_non_empty("rumble_guard")?,
                    frequency_hz: 36.0,
                    q: 1.0,
                    static_gain_db: -1.0,
                    dynamic_threshold_db: -26.0,
                    max_dynamic_gain_db: -2.0,
                    attack_ms: 20.0,
                    release_ms: 150.0,
                    enabled: true,
                },
                DynamicEqBandSpec {
                    band_id: required_non_empty("body_clarity")?,
                    frequency_hz: 220.0,
                    q: 1.5,
                    static_gain_db: 0.0,
                    dynamic_threshold_db: -24.0,
                    max_dynamic_gain_db: -1.5,
                    attack_ms: 16.0,
                    release_ms: 120.0,
                    enabled: true,
                },
                DynamicEqBandSpec {
                    band_id: required_non_empty("natural_air")?,
                    frequency_hz: 10_000.0,
                    q: 0.75,
                    static_gain_db: 0.5,
                    dynamic_threshold_db: -28.0,
                    max_dynamic_gain_db: -0.8,
                    attack_ms: 10.0,
                    release_ms: 90.0,
                    enabled: true,
                },
            ],
            limiter: MasteringLimiterSpec {
                true_peak_ceiling_dbtp: HIGH_DYNAMIC_ACOUSTIC_CEILING_DBTP,
                release_ms: 120.0,
                lookahead_ms: 5.0,
                target_lufs: -16.5,
            },
            saturation_drive_db: 0.2,
            stereo_width: 1.0,
            bypass: false,
        },
    };
    validate_mastering_chain(&chain, None)?;
    Ok(chain)
}

pub fn build_empty_macro_bank() -> Result<MacroBankSpec, SamplerMasteringError> {
    let slot_names = [
        "Macro 1", "Macro 2", "Macro 3", "Macro 4", "Macro 5", "Macro 6", "Macro 7", "Macro 8",
    ];
    let mut slots_vec = Vec::with_capacity(MACRO_SLOT_COUNT);
    for (idx, label) in slot_names.iter().enumerate() {
        let index = u8::try_from(idx)
            .map_err(|_| SamplerMasteringError::InvalidMacroSlotIndex { index: u8::MAX })?;
        slots_vec.push(MacroSlot {
            index,
            name: required_non_empty(label)?,
            value: 0.0,
            bindings: Vec::new(),
        });
    }
    let slots: [MacroSlot; MACRO_SLOT_COUNT] =
        slots_vec
            .try_into()
            .map_err(|_| SamplerMasteringError::InvalidExtensionPayload {
                reason: "failed to build fixed 8-slot macro bank".to_string(),
            })?;
    let bank = MacroBankSpec { slots };
    validate_macro_bank(&bank)?;
    Ok(bank)
}

pub fn evaluate_macro_binding(
    slot_index: u8,
    slot_value: f64,
    binding: &MacroBinding,
) -> Result<f64, SamplerMasteringError> {
    if usize::from(slot_index) >= MACRO_SLOT_COUNT {
        return Err(SamplerMasteringError::InvalidMacroSlotIndex { index: slot_index });
    }
    validate_finite_in_range(
        "macro_slot.value",
        slot_value,
        MIN_MACRO_VALUE,
        MAX_MACRO_VALUE,
    )?;
    validate_macro_binding(slot_index, binding)?;

    let min = binding.min_value;
    let max = binding.max_value;
    if (max - min).abs() == 0.0 {
        return Ok(min);
    }
    let evaluated = match binding.curve {
        MacroCurve::Linear => min + (max - min) * slot_value,
        MacroCurve::Logarithmic => {
            if min > 0.0 && max > 0.0 {
                min * (max / min).powf(slot_value)
            } else {
                let curved = (1.0 + 9.0 * slot_value).ln() / 10.0_f64.ln();
                min + (max - min) * curved
            }
        }
        MacroCurve::Bipolar => {
            let mid = 0.5 * (min + max);
            let half_span = 0.5 * (max - min);
            let signed = 2.0 * slot_value - 1.0;
            mid + half_span * signed.signum() * signed.abs().powf(1.5)
        }
    };
    Ok(evaluated.clamp(min, max))
}

pub fn evaluate_macro_slot(
    slot: &MacroSlot,
) -> Result<Vec<EvaluatedMacroTarget>, SamplerMasteringError> {
    validate_macro_slot(slot.index, slot)?;
    let mut results = Vec::with_capacity(slot.bindings.len());
    for binding in &slot.bindings {
        let value = evaluate_macro_binding(slot.index, slot.value, binding)?;
        results.push(EvaluatedMacroTarget {
            slot_index: slot.index,
            target_param: binding.target_param.clone(),
            value,
        });
    }
    Ok(results)
}

pub fn evaluate_macro_bank(
    bank: &MacroBankSpec,
) -> Result<Vec<EvaluatedMacroTarget>, SamplerMasteringError> {
    validate_macro_bank(bank)?;
    let mut results = Vec::new();
    for slot in &bank.slots {
        let mut slot_results = evaluate_macro_slot(slot)?;
        results.append(&mut slot_results);
    }
    Ok(results)
}
