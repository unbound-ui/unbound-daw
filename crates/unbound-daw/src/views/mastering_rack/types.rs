use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;
use unbound_ui::theme::ThemeKind;

use crate::views::mastering_rack::copy::{
    COPY_EQ_KIND_BELL, COPY_EQ_KIND_HIGH_PASS, COPY_EQ_KIND_HIGH_SHELF, COPY_EQ_KIND_LOW_PASS,
    COPY_EQ_KIND_LOW_SHELF, COPY_MACRO_CURVE_BIPOLAR, COPY_MACRO_CURVE_LINEAR,
    COPY_MACRO_CURVE_LOG, COPY_PRESET_ACOUSTIC_DESC, COPY_PRESET_ACOUSTIC_TITLE,
    COPY_PRESET_STREAMING_DESC, COPY_PRESET_STREAMING_TITLE, COPY_PRESET_WARM_TAPE_DESC,
    COPY_PRESET_WARM_TAPE_TITLE, COPY_SOURCE_KIND_BUS, COPY_SOURCE_KIND_TRACK,
};

pub const MACRO_SLOT_COUNT: usize = 8;
pub const MIN_TRUE_PEAK_CEILING_DBTP: f64 = -12.0;
pub const MIN_TARGET_LUFS: f64 = -36.0;
pub const MAX_TARGET_LUFS: f64 = -5.0;

pub const MIN_SC_THRESHOLD_DB: f64 = -60.0;
pub const MAX_SC_THRESHOLD_DB: f64 = 0.0;
pub const MIN_SC_RATIO: f64 = 1.0;
pub const MAX_SC_RATIO: f64 = 20.0;
pub const MIN_SC_ATTACK_MS: f64 = 0.1;
pub const MAX_SC_ATTACK_MS: f64 = 250.0;
pub const MIN_SC_RELEASE_MS: f64 = 10.0;
pub const MAX_SC_RELEASE_MS: f64 = 2000.0;
pub const MIN_SC_KNEE_DB: f64 = 0.0;
pub const MAX_SC_KNEE_DB: f64 = 24.0;

pub const MIN_EQ_FREQ_HZ: f64 = 20.0;
pub const MAX_EQ_FREQ_HZ: f64 = 20_000.0;
pub const MIN_EQ_Q: f64 = 0.1;
pub const MAX_EQ_Q: f64 = 18.0;
pub const MIN_EQ_STATIC_GAIN_DB: f64 = -18.0;
pub const MAX_EQ_STATIC_GAIN_DB: f64 = 18.0;
pub const MIN_EQ_DYN_THRESHOLD_DB: f64 = -60.0;
pub const MAX_EQ_DYN_THRESHOLD_DB: f64 = 0.0;
pub const MIN_EQ_MAX_RANGE_DB: f64 = -18.0;
pub const MAX_EQ_MAX_RANGE_DB: f64 = 18.0;

pub const fn mastering_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub fn indexed_key(base: &str, index: u64) -> u64 {
    mastering_key(base).wrapping_add(index.wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

pub const KEY_MASTERING_ROOT: u64 = mastering_key("daw_mastering_rack_root");
pub const KEY_MASTERING_HEADER: u64 = mastering_key("daw_mastering_rack_header");
pub const KEY_MASTERING_STATUS: u64 = mastering_key("daw_mastering_rack_status");
pub const KEY_MASTERING_PRESET_ROW: u64 = mastering_key("daw_mastering_rack_preset_row");
pub const KEY_MASTERING_MIDDLE_ROW: u64 = mastering_key("daw_mastering_rack_middle_row");
pub const KEY_MASTERING_SIDECHAIN_PANEL: u64 = mastering_key("daw_mastering_rack_sidechain");
pub const KEY_MASTERING_EQ_PANEL: u64 = mastering_key("daw_mastering_rack_eq");
pub const KEY_MASTERING_EQ_CANVAS: u64 = mastering_key("daw_mastering_rack_eq_canvas");
pub const KEY_MASTERING_MACRO_SECTION: u64 = mastering_key("daw_mastering_rack_macros");
pub const KEY_MASTERING_MACRO_GRID: u64 = mastering_key("daw_mastering_rack_macro_grid");
pub const KEY_MASTERING_MACRO_RESET_ALL_BTN: u64 =
    mastering_key("daw_mastering_rack_macro_reset_all");
pub const KEY_MASTERING_SC_CLEAR_BTN: u64 = mastering_key("daw_mastering_rack_sc_clear");
pub const KEY_MASTERING_EQ_TOGGLE_BTN: u64 = mastering_key("daw_mastering_rack_eq_toggle");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MasteringPresetKind {
    StreamingBalanced,
    WarmTape,
    HighDynamicAcoustic,
}

impl MasteringPresetKind {
    pub const ALL: [MasteringPresetKind; 3] = [
        MasteringPresetKind::StreamingBalanced,
        MasteringPresetKind::WarmTape,
        MasteringPresetKind::HighDynamicAcoustic,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            MasteringPresetKind::StreamingBalanced => COPY_PRESET_STREAMING_TITLE,
            MasteringPresetKind::WarmTape => COPY_PRESET_WARM_TAPE_TITLE,
            MasteringPresetKind::HighDynamicAcoustic => COPY_PRESET_ACOUSTIC_TITLE,
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            MasteringPresetKind::StreamingBalanced => COPY_PRESET_STREAMING_DESC,
            MasteringPresetKind::WarmTape => COPY_PRESET_WARM_TAPE_DESC,
            MasteringPresetKind::HighDynamicAcoustic => COPY_PRESET_ACOUSTIC_DESC,
        }
    }

    pub const fn index(self) -> u64 {
        match self {
            MasteringPresetKind::StreamingBalanced => 0,
            MasteringPresetKind::WarmTape => 1,
            MasteringPresetKind::HighDynamicAcoustic => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SidechainSourceKind {
    Track,
    GroupBus,
}

impl SidechainSourceKind {
    pub const fn label(self) -> &'static str {
        match self {
            SidechainSourceKind::Track => COPY_SOURCE_KIND_TRACK,
            SidechainSourceKind::GroupBus => COPY_SOURCE_KIND_BUS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidechainSourceOption {
    pub id: u64,
    pub kind: SidechainSourceKind,
    pub label: String,
    pub is_self: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SidechainCompressorViewState {
    pub target_bus_id: u64,
    pub source_id: Option<u64>,
    pub threshold_db: f64,
    pub ratio: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub knee_db: f64,
    pub mix: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DynamicEqBandKind {
    LowShelf,
    Bell,
    HighShelf,
    HighPass,
    LowPass,
}

impl DynamicEqBandKind {
    pub const fn label(self) -> &'static str {
        match self {
            DynamicEqBandKind::LowShelf => COPY_EQ_KIND_LOW_SHELF,
            DynamicEqBandKind::Bell => COPY_EQ_KIND_BELL,
            DynamicEqBandKind::HighShelf => COPY_EQ_KIND_HIGH_SHELF,
            DynamicEqBandKind::HighPass => COPY_EQ_KIND_HIGH_PASS,
            DynamicEqBandKind::LowPass => COPY_EQ_KIND_LOW_PASS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DynamicEqBandViewState {
    pub id: u32,
    pub label: String,
    pub kind: DynamicEqBandKind,
    pub enabled: bool,
    pub frequency_hz: f64,
    pub q: f64,
    pub static_gain_db: f64,
    pub dynamic_threshold_db: f64,
    pub max_dynamic_range_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MacroCurveKind {
    Linear,
    Logarithmic,
    Bipolar,
}

impl MacroCurveKind {
    pub const fn label(self) -> &'static str {
        match self {
            MacroCurveKind::Linear => COPY_MACRO_CURVE_LINEAR,
            MacroCurveKind::Logarithmic => COPY_MACRO_CURVE_LOG,
            MacroCurveKind::Bipolar => COPY_MACRO_CURVE_BIPOLAR,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroBindingViewState {
    pub target_param: String,
    pub target_label: String,
    pub min_value: f64,
    pub max_value: f64,
    pub curve: MacroCurveKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroSlotViewState {
    pub index: u8,
    pub name: String,
    pub value: f64,
    pub default_value: f64,
    pub bindings: Vec<MacroBindingViewState>,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum MasteringRackError {
    #[error("参数数值必须为有限实数")]
    NonFiniteValue,
    #[error("真峰值上限超出安全红线")]
    TruePeakCeilingAboveLimit { value: f64, max_allowed: f64 },
    #[error("目标响度超出有效范围")]
    TargetLufsOutOfRange(f64),
    #[error("不可将目标母线自身设置为外部侧链触发源")]
    SidechainSelfLoop(u64),
    #[error("所选侧链触发源不存在")]
    SidechainSourceNotFound(u64),
    #[error("未找到指定的动态均衡频段")]
    EqBandNotFound(u32),
    #[error("参数宏槽位索引超出范围")]
    MacroSlotOutOfRange(u8),
    #[error("参数宏绑定区间出现反转或非法边界")]
    InvertedMacroRange { min_value: f64, max_value: f64 },
    #[error("参数宏数值超出归一化范围")]
    MacroValueOutOfRange(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub enum MasteringRackAction {
    SelectPreset(MasteringPresetKind),
    SetTruePeakCeiling(f64),
    SetTargetLufs(f64),
    SelectSidechainSource(u64),
    ClearSidechainSource,
    SetSidechainThreshold(f64),
    SetSidechainRatio(f64),
    SetSidechainAttack(f64),
    SetSidechainRelease(f64),
    SetSidechainKnee(f64),
    SetSidechainMix(f64),
    SelectEqBand(u32),
    ToggleEqBand(u32),
    SetEqBandFrequency { band_id: u32, frequency_hz: f64 },
    SetEqBandQ { band_id: u32, q: f64 },
    SetEqBandStaticGain { band_id: u32, static_gain_db: f64 },
    SetEqBandDynamicThreshold { band_id: u32, threshold_db: f64 },
    SetEqBandMaxRange { band_id: u32, max_range_db: f64 },
    SetMacroValue { slot_index: u8, value: f64 },
    ResetMacroSlot(u8),
    ResetAllMacros,
    SetTheme(ThemeKind),
}

pub const fn max_allowed_true_peak_ceiling_dbtp() -> f64 {
    MAX_MASTERING_TRUE_PEAK_CEILING_DBTP
}

pub fn evaluate_macro_curve(
    normalized: f64,
    binding: &MacroBindingViewState,
) -> Result<f64, MasteringRackError> {
    if !normalized.is_finite() || !binding.min_value.is_finite() || !binding.max_value.is_finite() {
        return Err(MasteringRackError::NonFiniteValue);
    }
    if binding.max_value < binding.min_value {
        return Err(MasteringRackError::InvertedMacroRange {
            min_value: binding.min_value,
            max_value: binding.max_value,
        });
    }
    let t = normalized.clamp(0.0, 1.0);
    let span = binding.max_value - binding.min_value;
    let shaped = match binding.curve {
        MacroCurveKind::Linear => t,
        MacroCurveKind::Logarithmic => {
            if span <= f64::EPSILON {
                0.0
            } else {
                (1.0 + 9.0 * t).log10()
            }
        }
        MacroCurveKind::Bipolar => {
            let centered = t * 2.0 - 1.0;
            0.5 + 0.5 * centered * centered.abs()
        }
    };
    Ok(binding.min_value + span * shaped)
}
