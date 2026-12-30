use serde::{Deserialize, Serialize};
use unbound_ui::math::Vec2;

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::tape_machine_ui::copy::{
    COPY_CALIB_MINUS_12, COPY_CALIB_MINUS_14, COPY_CALIB_MINUS_18, COPY_CALIB_MINUS_20,
    COPY_EQ_STD_AES, COPY_EQ_STD_CCIR, COPY_EQ_STD_NAB, COPY_FORMULA_250, COPY_FORMULA_250_SHORT,
    COPY_FORMULA_456, COPY_FORMULA_456_SHORT, COPY_FORMULA_GP9, COPY_FORMULA_GP9_SHORT,
    COPY_KNOB_BIAS_TRIM, COPY_KNOB_DRY_WET, COPY_KNOB_HEAD_BUMP, COPY_KNOB_HISS_LEVEL,
    COPY_KNOB_INPUT_DRIVE, COPY_KNOB_OUTPUT_TRIM, COPY_KNOB_SATURATION, COPY_KNOB_WOW_FLUTTER,
    COPY_PRESET_ACOUSTIC_AIR, COPY_PRESET_CLASSIC_ROCK_BUS, COPY_PRESET_DEEP_BASS,
    COPY_PRESET_DRUM_PUNCH, COPY_PRESET_MASTER_WARMTH, COPY_PRESET_MODERN_CLEAR,
    COPY_PRESET_VINTAGE_LOFI, COPY_PRESET_VOCAL_VELVET, COPY_SPEED_7_5, COPY_SPEED_7_5_DESC,
    COPY_SPEED_15, COPY_SPEED_15_DESC, COPY_SPEED_30, COPY_SPEED_30_DESC,
    COPY_STATUS_INLINE_INVALID, COPY_STATUS_PRESET_APPLIED, COPY_STATUS_READY,
    COPY_STATUS_SLOT_COPIED, COPY_TRANSPORT_STATUS_PLAYING, COPY_TRANSPORT_STATUS_REWINDING,
    COPY_TRANSPORT_STATUS_STOPPED, COPY_VU_SOURCE_BIAS, COPY_VU_SOURCE_INPUT,
    COPY_VU_SOURCE_OUTPUT,
};
use crate::views::tape_machine_ui::reel_transport::ReelTransportPhysics;
use crate::views::tape_machine_ui::vu_meter::VuNeedleBallistics;

pub const TAPE_MACHINE_MAX_FRAME_PRIMITIVES: usize = 1100;
pub const TAPE_FINE_TUNE_MULTIPLIER: f32 = 0.1;
pub const TAPE_DRAG_PIXELS_FULL_RANGE: f32 = 160.0;
pub const TAPE_WHEEL_STEP_NORMAL: f32 = 0.025;
pub const TAPE_PRESET_COUNT: usize = 8;

#[must_use]
pub const fn tape_ui_key(name: &str) -> u64 {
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

#[must_use]
pub const fn indexed_tape_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_TAPE_ROOT: u64 = tape_ui_key("daw_tape_machine_root");
pub const KEY_TAPE_TOP_BAR: u64 = tape_ui_key("daw_tape_top_bar");
pub const KEY_TAPE_UPPER_ROW: u64 = tape_ui_key("daw_tape_upper_row");
pub const KEY_TAPE_REEL_PANEL: u64 = tape_ui_key("daw_tape_reel_panel");
pub const KEY_TAPE_REEL_CANVAS: u64 = tape_ui_key("daw_tape_reel_canvas");
pub const KEY_TAPE_VU_PANEL: u64 = tape_ui_key("daw_tape_vu_panel");
pub const KEY_TAPE_VU_CANVAS: u64 = tape_ui_key("daw_tape_vu_canvas");
pub const KEY_TAPE_CONTROLS_PANEL: u64 = tape_ui_key("daw_tape_controls_panel");
pub const KEY_TAPE_KNOBS_CANVAS: u64 = tape_ui_key("daw_tape_knobs_canvas");
pub const KEY_TAPE_PRESET_PREV_BTN: u64 = tape_ui_key("daw_tape_preset_prev");
pub const KEY_TAPE_PRESET_NEXT_BTN: u64 = tape_ui_key("daw_tape_preset_next");
pub const KEY_TAPE_SLOT_A_BTN: u64 = tape_ui_key("daw_tape_slot_a");
pub const KEY_TAPE_SLOT_B_BTN: u64 = tape_ui_key("daw_tape_slot_b");
pub const KEY_TAPE_COPY_SLOT_BTN: u64 = tape_ui_key("daw_tape_copy_slot");
pub const KEY_TAPE_BYPASS_BTN: u64 = tape_ui_key("daw_tape_bypass");
pub const KEY_TAPE_AUTO_GAIN_BTN: u64 = tape_ui_key("daw_tape_auto_gain");
pub const KEY_TAPE_SPEED_BTN_BASE: u64 = tape_ui_key("daw_tape_speed_btn");
pub const KEY_TAPE_FORMULA_BTN_BASE: u64 = tape_ui_key("daw_tape_formula_btn");
pub const KEY_TAPE_EQ_STD_BTN_BASE: u64 = tape_ui_key("daw_tape_eq_std_btn");
pub const KEY_TAPE_CALIB_BTN_BASE: u64 = tape_ui_key("daw_tape_calib_btn");
pub const KEY_TAPE_TRANSPORT_BTN_BASE: u64 = tape_ui_key("daw_tape_transport_btn");
pub const KEY_TAPE_VU_SOURCE_BTN_BASE: u64 = tape_ui_key("daw_tape_vu_source_btn");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapeSpeedIps {
    Ips7_5,
    #[default]
    Ips15,
    Ips30,
}

impl TapeSpeedIps {
    pub const ALL: [Self; 3] = [Self::Ips7_5, Self::Ips15, Self::Ips30];

    #[must_use]
    pub const fn ips_value(self) -> f32 {
        match self {
            Self::Ips7_5 => 7.5,
            Self::Ips15 => 15.0,
            Self::Ips30 => 30.0,
        }
    }

    #[must_use]
    pub const fn relative_speed_factor(self) -> f32 {
        match self {
            Self::Ips7_5 => 0.5,
            Self::Ips15 => 1.0,
            Self::Ips30 => 2.0,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ips7_5 => COPY_SPEED_7_5,
            Self::Ips15 => COPY_SPEED_15,
            Self::Ips30 => COPY_SPEED_30,
        }
    }

    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Ips7_5 => COPY_SPEED_7_5_DESC,
            Self::Ips15 => COPY_SPEED_15_DESC,
            Self::Ips30 => COPY_SPEED_30_DESC,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapeFormulaKind {
    #[default]
    Type456,
    TypeGp9,
    Type250,
}

impl TapeFormulaKind {
    pub const ALL: [Self; 3] = [Self::Type456, Self::TypeGp9, Self::Type250];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Type456 => COPY_FORMULA_456,
            Self::TypeGp9 => COPY_FORMULA_GP9,
            Self::Type250 => COPY_FORMULA_250,
        }
    }

    #[must_use]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Type456 => COPY_FORMULA_456_SHORT,
            Self::TypeGp9 => COPY_FORMULA_GP9_SHORT,
            Self::Type250 => COPY_FORMULA_250_SHORT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapeEqStandard {
    #[default]
    Nab,
    Ccir,
    Aes,
}

impl TapeEqStandard {
    pub const ALL: [Self; 3] = [Self::Nab, Self::Ccir, Self::Aes];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Nab => COPY_EQ_STD_NAB,
            Self::Ccir => COPY_EQ_STD_CCIR,
            Self::Aes => COPY_EQ_STD_AES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapeCalibrationLevel {
    RefMinus20Dbfs,
    #[default]
    RefMinus18Dbfs,
    RefMinus14Dbfs,
    RefMinus12Dbfs,
}

impl TapeCalibrationLevel {
    pub const ALL: [Self; 4] = [
        Self::RefMinus20Dbfs,
        Self::RefMinus18Dbfs,
        Self::RefMinus14Dbfs,
        Self::RefMinus12Dbfs,
    ];

    #[must_use]
    pub const fn dbfs_value(self) -> f32 {
        match self {
            Self::RefMinus20Dbfs => -20.0,
            Self::RefMinus18Dbfs => -18.0,
            Self::RefMinus14Dbfs => -14.0,
            Self::RefMinus12Dbfs => -12.0,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::RefMinus20Dbfs => COPY_CALIB_MINUS_20,
            Self::RefMinus18Dbfs => COPY_CALIB_MINUS_18,
            Self::RefMinus14Dbfs => COPY_CALIB_MINUS_14,
            Self::RefMinus12Dbfs => COPY_CALIB_MINUS_12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VuMonitorSource {
    Input,
    #[default]
    Output,
    Bias,
}

impl VuMonitorSource {
    pub const ALL: [Self; 3] = [Self::Input, Self::Output, Self::Bias];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Input => COPY_VU_SOURCE_INPUT,
            Self::Output => COPY_VU_SOURCE_OUTPUT,
            Self::Bias => COPY_VU_SOURCE_BIAS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapeAbSlot {
    #[default]
    SlotA,
    SlotB,
}

impl TapeAbSlot {
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::SlotA => Self::SlotB,
            Self::SlotB => Self::SlotA,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapeTransportMode {
    Stopped,
    #[default]
    Playing,
    Rewinding,
}

impl TapeTransportMode {
    pub const ALL: [Self; 3] = [Self::Playing, Self::Stopped, Self::Rewinding];

    #[must_use]
    pub const fn status_label(self) -> &'static str {
        match self {
            Self::Playing => COPY_TRANSPORT_STATUS_PLAYING,
            Self::Stopped => COPY_TRANSPORT_STATUS_STOPPED,
            Self::Rewinding => COPY_TRANSPORT_STATUS_REWINDING,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapeKnobKind {
    InputDrive,
    Saturation,
    BiasTrim,
    HeadBump,
    HissLevel,
    WowFlutter,
    DryWet,
    OutputTrim,
}

impl TapeKnobKind {
    pub const ALL: [Self; 8] = [
        Self::InputDrive,
        Self::Saturation,
        Self::BiasTrim,
        Self::HeadBump,
        Self::HissLevel,
        Self::WowFlutter,
        Self::DryWet,
        Self::OutputTrim,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::InputDrive => 0,
            Self::Saturation => 1,
            Self::BiasTrim => 2,
            Self::HeadBump => 3,
            Self::HissLevel => 4,
            Self::WowFlutter => 5,
            Self::DryWet => 6,
            Self::OutputTrim => 7,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::InputDrive => COPY_KNOB_INPUT_DRIVE,
            Self::Saturation => COPY_KNOB_SATURATION,
            Self::BiasTrim => COPY_KNOB_BIAS_TRIM,
            Self::HeadBump => COPY_KNOB_HEAD_BUMP,
            Self::HissLevel => COPY_KNOB_HISS_LEVEL,
            Self::WowFlutter => COPY_KNOB_WOW_FLUTTER,
            Self::DryWet => COPY_KNOB_DRY_WET,
            Self::OutputTrim => COPY_KNOB_OUTPUT_TRIM,
        }
    }

    #[must_use]
    pub const fn range(self) -> (f32, f32) {
        match self {
            Self::InputDrive => (-18.0, 24.0),
            Self::Saturation => (0.0, 100.0),
            Self::BiasTrim => (-1.0, 1.0),
            Self::HeadBump => (-3.0, 6.0),
            Self::HissLevel => (-96.0, -36.0),
            Self::WowFlutter => (0.0, 100.0),
            Self::DryWet => (0.0, 100.0),
            Self::OutputTrim => (-24.0, 24.0),
        }
    }

    #[must_use]
    pub const fn default_value(self) -> f32 {
        match self {
            Self::InputDrive => 2.5,
            Self::Saturation => 42.0,
            Self::BiasTrim => 0.0,
            Self::HeadBump => 1.5,
            Self::HissLevel => -74.0,
            Self::WowFlutter => 14.0,
            Self::DryWet => 100.0,
            Self::OutputTrim => 0.0,
        }
    }

    #[must_use]
    pub const fn is_bipolar(self) -> bool {
        matches!(
            self,
            Self::InputDrive | Self::BiasTrim | Self::HeadBump | Self::OutputTrim
        )
    }

    #[must_use]
    pub fn clamp_value(self, value: f32) -> f32 {
        let (min_v, max_v) = self.range();
        value.clamp(min_v, max_v)
    }

    #[must_use]
    pub fn normalize(self, value: f32) -> f32 {
        let (min_v, max_v) = self.range();
        let span = (max_v - min_v).max(1e-6);
        ((value - min_v) / span).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn denormalize(self, norm: f32) -> f32 {
        let (min_v, max_v) = self.range();
        min_v + (max_v - min_v) * norm.clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn format_value(self, value: f32) -> String {
        let v = self.clamp_value(value);
        match self {
            Self::InputDrive | Self::HeadBump | Self::OutputTrim => format!("{v:+.1} dB"),
            Self::HissLevel => format!("{v:.0} dB"),
            Self::BiasTrim => format!("{v:+.2}"),
            Self::Saturation | Self::WowFlutter | Self::DryWet => format!("{:.0}%", v.round()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TapeParamSnapshot {
    pub speed: TapeSpeedIps,
    pub formula: TapeFormulaKind,
    pub eq_standard: TapeEqStandard,
    pub calibration: TapeCalibrationLevel,
    pub input_drive_db: f32,
    pub saturation_pct: f32,
    pub bias_trim: f32,
    pub head_bump_db: f32,
    pub hiss_level_db: f32,
    pub wow_flutter_pct: f32,
    pub dry_wet_pct: f32,
    pub output_trim_db: f32,
}

impl Default for TapeParamSnapshot {
    fn default() -> Self {
        Self {
            speed: TapeSpeedIps::Ips15,
            formula: TapeFormulaKind::Type456,
            eq_standard: TapeEqStandard::Nab,
            calibration: TapeCalibrationLevel::RefMinus18Dbfs,
            input_drive_db: TapeKnobKind::InputDrive.default_value(),
            saturation_pct: TapeKnobKind::Saturation.default_value(),
            bias_trim: TapeKnobKind::BiasTrim.default_value(),
            head_bump_db: TapeKnobKind::HeadBump.default_value(),
            hiss_level_db: TapeKnobKind::HissLevel.default_value(),
            wow_flutter_pct: TapeKnobKind::WowFlutter.default_value(),
            dry_wet_pct: TapeKnobKind::DryWet.default_value(),
            output_trim_db: TapeKnobKind::OutputTrim.default_value(),
        }
    }
}

impl TapeParamSnapshot {
    #[must_use]
    pub const fn knob_value(&self, kind: TapeKnobKind) -> f32 {
        match kind {
            TapeKnobKind::InputDrive => self.input_drive_db,
            TapeKnobKind::Saturation => self.saturation_pct,
            TapeKnobKind::BiasTrim => self.bias_trim,
            TapeKnobKind::HeadBump => self.head_bump_db,
            TapeKnobKind::HissLevel => self.hiss_level_db,
            TapeKnobKind::WowFlutter => self.wow_flutter_pct,
            TapeKnobKind::DryWet => self.dry_wet_pct,
            TapeKnobKind::OutputTrim => self.output_trim_db,
        }
    }

    pub fn set_knob_value(&mut self, kind: TapeKnobKind, value: f32) -> bool {
        if !value.is_finite() {
            return false;
        }
        let clamped = kind.clamp_value(value);
        match kind {
            TapeKnobKind::InputDrive => self.input_drive_db = clamped,
            TapeKnobKind::Saturation => self.saturation_pct = clamped,
            TapeKnobKind::BiasTrim => self.bias_trim = clamped,
            TapeKnobKind::HeadBump => self.head_bump_db = clamped,
            TapeKnobKind::HissLevel => self.hiss_level_db = clamped,
            TapeKnobKind::WowFlutter => self.wow_flutter_pct = clamped,
            TapeKnobKind::DryWet => self.dry_wet_pct = clamped,
            TapeKnobKind::OutputTrim => self.output_trim_db = clamped,
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeFactoryPreset {
    pub name: &'static str,
    pub params: TapeParamSnapshot,
}

pub const TAPE_FACTORY_PRESETS: [TapeFactoryPreset; TAPE_PRESET_COUNT] = [
    TapeFactoryPreset {
        name: COPY_PRESET_MASTER_WARMTH,
        params: TapeParamSnapshot {
            speed: TapeSpeedIps::Ips15,
            formula: TapeFormulaKind::Type456,
            eq_standard: TapeEqStandard::Nab,
            calibration: TapeCalibrationLevel::RefMinus18Dbfs,
            input_drive_db: 2.5,
            saturation_pct: 42.0,
            bias_trim: 0.05,
            head_bump_db: 1.5,
            hiss_level_db: -74.0,
            wow_flutter_pct: 12.0,
            dry_wet_pct: 100.0,
            output_trim_db: -0.5,
        },
    },
    TapeFactoryPreset {
        name: COPY_PRESET_CLASSIC_ROCK_BUS,
        params: TapeParamSnapshot {
            speed: TapeSpeedIps::Ips15,
            formula: TapeFormulaKind::Type456,
            eq_standard: TapeEqStandard::Nab,
            calibration: TapeCalibrationLevel::RefMinus14Dbfs,
            input_drive_db: 5.5,
            saturation_pct: 64.0,
            bias_trim: -0.10,
            head_bump_db: 2.4,
            hiss_level_db: -70.0,
            wow_flutter_pct: 18.0,
            dry_wet_pct: 100.0,
            output_trim_db: -2.0,
        },
    },
    TapeFactoryPreset {
        name: COPY_PRESET_VOCAL_VELVET,
        params: TapeParamSnapshot {
            speed: TapeSpeedIps::Ips15,
            formula: TapeFormulaKind::Type250,
            eq_standard: TapeEqStandard::Ccir,
            calibration: TapeCalibrationLevel::RefMinus18Dbfs,
            input_drive_db: 3.0,
            saturation_pct: 48.0,
            bias_trim: 0.18,
            head_bump_db: 0.8,
            hiss_level_db: -76.0,
            wow_flutter_pct: 10.0,
            dry_wet_pct: 88.0,
            output_trim_db: 0.0,
        },
    },
    TapeFactoryPreset {
        name: COPY_PRESET_DRUM_PUNCH,
        params: TapeParamSnapshot {
            speed: TapeSpeedIps::Ips30,
            formula: TapeFormulaKind::TypeGp9,
            eq_standard: TapeEqStandard::Aes,
            calibration: TapeCalibrationLevel::RefMinus14Dbfs,
            input_drive_db: 6.0,
            saturation_pct: 58.0,
            bias_trim: -0.15,
            head_bump_db: 2.0,
            hiss_level_db: -80.0,
            wow_flutter_pct: 6.0,
            dry_wet_pct: 92.0,
            output_trim_db: -2.5,
        },
    },
    TapeFactoryPreset {
        name: COPY_PRESET_VINTAGE_LOFI,
        params: TapeParamSnapshot {
            speed: TapeSpeedIps::Ips7_5,
            formula: TapeFormulaKind::Type250,
            eq_standard: TapeEqStandard::Nab,
            calibration: TapeCalibrationLevel::RefMinus12Dbfs,
            input_drive_db: 8.5,
            saturation_pct: 78.0,
            bias_trim: -0.35,
            head_bump_db: 3.5,
            hiss_level_db: -58.0,
            wow_flutter_pct: 54.0,
            dry_wet_pct: 100.0,
            output_trim_db: -3.5,
        },
    },
    TapeFactoryPreset {
        name: COPY_PRESET_MODERN_CLEAR,
        params: TapeParamSnapshot {
            speed: TapeSpeedIps::Ips30,
            formula: TapeFormulaKind::TypeGp9,
            eq_standard: TapeEqStandard::Aes,
            calibration: TapeCalibrationLevel::RefMinus20Dbfs,
            input_drive_db: 1.0,
            saturation_pct: 22.0,
            bias_trim: 0.0,
            head_bump_db: 0.4,
            hiss_level_db: -86.0,
            wow_flutter_pct: 4.0,
            dry_wet_pct: 100.0,
            output_trim_db: 0.0,
        },
    },
    TapeFactoryPreset {
        name: COPY_PRESET_DEEP_BASS,
        params: TapeParamSnapshot {
            speed: TapeSpeedIps::Ips7_5,
            formula: TapeFormulaKind::Type456,
            eq_standard: TapeEqStandard::Nab,
            calibration: TapeCalibrationLevel::RefMinus14Dbfs,
            input_drive_db: 4.2,
            saturation_pct: 55.0,
            bias_trim: 0.12,
            head_bump_db: 4.0,
            hiss_level_db: -74.0,
            wow_flutter_pct: 8.0,
            dry_wet_pct: 100.0,
            output_trim_db: -1.5,
        },
    },
    TapeFactoryPreset {
        name: COPY_PRESET_ACOUSTIC_AIR,
        params: TapeParamSnapshot {
            speed: TapeSpeedIps::Ips30,
            formula: TapeFormulaKind::Type456,
            eq_standard: TapeEqStandard::Ccir,
            calibration: TapeCalibrationLevel::RefMinus18Dbfs,
            input_drive_db: 1.5,
            saturation_pct: 30.0,
            bias_trim: 0.10,
            head_bump_db: 0.6,
            hiss_level_db: -82.0,
            wow_flutter_pct: 8.0,
            dry_wet_pct: 85.0,
            output_trim_db: 0.0,
        },
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TapeMeterTelemetry {
    pub input_vu_left: f32,
    pub input_vu_right: f32,
    pub output_vu_left: f32,
    pub output_vu_right: f32,
    pub bias_vu_left: f32,
    pub bias_vu_right: f32,
    pub clip_left: bool,
    pub clip_right: bool,
}

impl Default for TapeMeterTelemetry {
    fn default() -> Self {
        Self {
            input_vu_left: -20.0,
            input_vu_right: -20.0,
            output_vu_left: -20.0,
            output_vu_right: -20.0,
            bias_vu_left: -20.0,
            bias_vu_right: -20.0,
            clip_left: false,
            clip_right: false,
        }
    }
}

impl TapeMeterTelemetry {
    #[must_use]
    pub const fn active_pair(self, source: VuMonitorSource) -> (f32, f32) {
        match source {
            VuMonitorSource::Input => (self.input_vu_left, self.input_vu_right),
            VuMonitorSource::Output => (self.output_vu_left, self.output_vu_right),
            VuMonitorSource::Bias => (self.bias_vu_left, self.bias_vu_right),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeMachineViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub reel_canvas_size: Vec2,
    pub vu_canvas_size: Vec2,
    pub controls_canvas_size: Vec2,
}

impl TapeMachineViewportMetrics {
    #[must_use]
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let safe_w = width.max(640.0);
        let safe_h = height.max(480.0);
        let compact = safe_w < 1120.0 || safe_h < 760.0;
        let inner_w = (safe_w - 28.0).max(600.0);
        let upper_gap = 10.0;
        let reel_w = ((inner_w - upper_gap) * 0.54).max(320.0);
        let vu_w = (inner_w - upper_gap - reel_w).max(260.0);
        let upper_canvas_h = if compact { 250.0 } else { 300.0 };
        let controls_canvas_h = if compact { 148.0 } else { 176.0 };

        Self {
            viewport_width: safe_w,
            viewport_height: safe_h,
            scale_factor: scale_factor.max(1.0),
            compact,
            reel_canvas_size: Vec2::new(reel_w - 20.0, upper_canvas_h),
            vu_canvas_size: Vec2::new(vu_w - 20.0, upper_canvas_h),
            controls_canvas_size: Vec2::new(inner_w - 20.0, controls_canvas_h),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TapeMachineAction {
    SetTheme(DawThemeId),
    SelectSpeed(TapeSpeedIps),
    SelectFormula(TapeFormulaKind),
    SelectEqStandard(TapeEqStandard),
    SelectCalibration(TapeCalibrationLevel),
    SelectVuSource(VuMonitorSource),
    SetTransportMode(TapeTransportMode),
    SelectPreset(usize),
    CyclePresetPrev,
    CyclePresetNext,
    SelectAbSlot(TapeAbSlot),
    CopyActiveSlotToOther,
    ToggleBypass,
    ToggleAutoGainComp,
    SetKnobValue {
        kind: TapeKnobKind,
        value: f32,
    },
    DragKnobVertical {
        kind: TapeKnobKind,
        delta_pixels: f32,
        fine_tune: bool,
    },
    WheelKnobStep {
        kind: TapeKnobKind,
        steps: f32,
        fine_tune: bool,
    },
    ResetKnobDefault(TapeKnobKind),
    BeginInlineEdit(TapeKnobKind),
    CommitInlineEdit {
        kind: TapeKnobKind,
        raw_text: String,
    },
    CancelInlineEdit,
    UpdateTelemetry(TapeMeterTelemetry),
    TickFrame {
        dt_sec: f32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapeMachineUiState {
    pub theme_id: DawThemeId,
    pub params: TapeParamSnapshot,
    pub slot_a: TapeParamSnapshot,
    pub slot_b: TapeParamSnapshot,
    pub active_slot: TapeAbSlot,
    pub active_preset_index: usize,
    pub bypassed: bool,
    pub auto_gain_comp: bool,
    pub vu_source: VuMonitorSource,
    pub transport_mode: TapeTransportMode,
    pub reel_physics: ReelTransportPhysics,
    pub vu_left: VuNeedleBallistics,
    pub vu_right: VuNeedleBallistics,
    pub telemetry: TapeMeterTelemetry,
    pub selected_knob: TapeKnobKind,
    pub editing_knob: Option<TapeKnobKind>,
    pub inline_input_buffer: String,
    pub status_notice: String,
    pub revision: u64,
}

impl Default for TapeMachineUiState {
    fn default() -> Self {
        Self::new(DawThemeId::Dark)
    }
}

impl TapeMachineUiState {
    #[must_use]
    pub fn new(theme_id: DawThemeId) -> Self {
        let slot_a = TAPE_FACTORY_PRESETS[0].params;
        let slot_b = TAPE_FACTORY_PRESETS[1].params;
        Self {
            theme_id,
            params: slot_a,
            slot_a,
            slot_b,
            active_slot: TapeAbSlot::SlotA,
            active_preset_index: 0,
            bypassed: false,
            auto_gain_comp: true,
            vu_source: VuMonitorSource::Output,
            transport_mode: TapeTransportMode::Playing,
            reel_physics: ReelTransportPhysics::default(),
            vu_left: VuNeedleBallistics::default(),
            vu_right: VuNeedleBallistics::default(),
            telemetry: TapeMeterTelemetry::default(),
            selected_knob: TapeKnobKind::InputDrive,
            editing_knob: None,
            inline_input_buffer: String::new(),
            status_notice: COPY_STATUS_READY.to_string(),
            revision: 0,
        }
    }

    #[must_use]
    pub fn new_full_load_sample(theme_id: DawThemeId) -> Self {
        let mut state = Self::new(theme_id);
        state.telemetry = TapeMeterTelemetry {
            input_vu_left: -1.4,
            input_vu_right: -2.2,
            output_vu_left: -0.6,
            output_vu_right: 0.9,
            bias_vu_left: 0.2,
            bias_vu_right: 0.4,
            clip_left: false,
            clip_right: true,
        };
        state.reel_physics.spool_progress = 0.42;
        for _ in 0..36 {
            let _ = state.apply_action(TapeMachineAction::TickFrame { dt_sec: 1.0 / 60.0 });
        }
        state
    }

    #[must_use]
    pub fn active_preset_name(&self) -> &'static str {
        TAPE_FACTORY_PRESETS[self.active_preset_index % TAPE_PRESET_COUNT].name
    }

    fn sync_active_slot(&mut self) {
        match self.active_slot {
            TapeAbSlot::SlotA => self.slot_a = self.params,
            TapeAbSlot::SlotB => self.slot_b = self.params,
        }
    }

    pub fn apply_action(&mut self, action: TapeMachineAction) -> bool {
        let changed = match action {
            TapeMachineAction::SetTheme(theme_id) => {
                if self.theme_id == theme_id {
                    false
                } else {
                    self.theme_id = theme_id;
                    true
                }
            }
            TapeMachineAction::SelectSpeed(speed) => {
                if self.params.speed == speed {
                    false
                } else {
                    self.params.speed = speed;
                    self.sync_active_slot();
                    true
                }
            }
            TapeMachineAction::SelectFormula(formula) => {
                if self.params.formula == formula {
                    false
                } else {
                    self.params.formula = formula;
                    self.sync_active_slot();
                    true
                }
            }
            TapeMachineAction::SelectEqStandard(std) => {
                if self.params.eq_standard == std {
                    false
                } else {
                    self.params.eq_standard = std;
                    self.sync_active_slot();
                    true
                }
            }
            TapeMachineAction::SelectCalibration(cal) => {
                if self.params.calibration == cal {
                    false
                } else {
                    self.params.calibration = cal;
                    self.sync_active_slot();
                    true
                }
            }
            TapeMachineAction::SelectVuSource(source) => {
                if self.vu_source == source {
                    false
                } else {
                    self.vu_source = source;
                    true
                }
            }
            TapeMachineAction::SetTransportMode(mode) => {
                if self.transport_mode == mode {
                    false
                } else {
                    self.transport_mode = mode;
                    true
                }
            }
            TapeMachineAction::SelectPreset(index) => {
                let target = index % TAPE_PRESET_COUNT;
                self.active_preset_index = target;
                self.params = TAPE_FACTORY_PRESETS[target].params;
                self.sync_active_slot();
                self.status_notice = COPY_STATUS_PRESET_APPLIED.to_string();
                true
            }
            TapeMachineAction::CyclePresetPrev => {
                let target = (self.active_preset_index + TAPE_PRESET_COUNT - 1) % TAPE_PRESET_COUNT;
                self.active_preset_index = target;
                self.params = TAPE_FACTORY_PRESETS[target].params;
                self.sync_active_slot();
                self.status_notice = COPY_STATUS_PRESET_APPLIED.to_string();
                true
            }
            TapeMachineAction::CyclePresetNext => {
                let target = (self.active_preset_index + 1) % TAPE_PRESET_COUNT;
                self.active_preset_index = target;
                self.params = TAPE_FACTORY_PRESETS[target].params;
                self.sync_active_slot();
                self.status_notice = COPY_STATUS_PRESET_APPLIED.to_string();
                true
            }
            TapeMachineAction::SelectAbSlot(slot) => {
                if self.active_slot == slot {
                    false
                } else {
                    self.sync_active_slot();
                    self.active_slot = slot;
                    self.params = match slot {
                        TapeAbSlot::SlotA => self.slot_a,
                        TapeAbSlot::SlotB => self.slot_b,
                    };
                    true
                }
            }
            TapeMachineAction::CopyActiveSlotToOther => {
                self.sync_active_slot();
                match self.active_slot.other() {
                    TapeAbSlot::SlotA => self.slot_a = self.params,
                    TapeAbSlot::SlotB => self.slot_b = self.params,
                }
                self.status_notice = COPY_STATUS_SLOT_COPIED.to_string();
                true
            }
            TapeMachineAction::ToggleBypass => {
                self.bypassed = !self.bypassed;
                true
            }
            TapeMachineAction::ToggleAutoGainComp => {
                self.auto_gain_comp = !self.auto_gain_comp;
                true
            }
            TapeMachineAction::SetKnobValue { kind, value } => {
                self.selected_knob = kind;
                let ok = self.params.set_knob_value(kind, value);
                if ok {
                    self.sync_active_slot();
                }
                ok
            }
            TapeMachineAction::DragKnobVertical {
                kind,
                delta_pixels,
                fine_tune,
            } => {
                if !delta_pixels.is_finite() {
                    return false;
                }
                self.selected_knob = kind;
                let scale = if fine_tune {
                    TAPE_FINE_TUNE_MULTIPLIER
                } else {
                    1.0
                };
                let delta_norm = (-delta_pixels / TAPE_DRAG_PIXELS_FULL_RANGE) * scale;
                let current_norm = kind.normalize(self.params.knob_value(kind));
                let next_val = kind.denormalize(current_norm + delta_norm);
                let ok = self.params.set_knob_value(kind, next_val);
                if ok {
                    self.sync_active_slot();
                }
                ok
            }
            TapeMachineAction::WheelKnobStep {
                kind,
                steps,
                fine_tune,
            } => {
                if !steps.is_finite() {
                    return false;
                }
                self.selected_knob = kind;
                let scale = if fine_tune {
                    TAPE_FINE_TUNE_MULTIPLIER
                } else {
                    1.0
                };
                let current_norm = kind.normalize(self.params.knob_value(kind));
                let next_val =
                    kind.denormalize(current_norm + steps * TAPE_WHEEL_STEP_NORMAL * scale);
                let ok = self.params.set_knob_value(kind, next_val);
                if ok {
                    self.sync_active_slot();
                }
                ok
            }
            TapeMachineAction::ResetKnobDefault(kind) => {
                self.selected_knob = kind;
                let ok = self.params.set_knob_value(kind, kind.default_value());
                if ok {
                    self.sync_active_slot();
                }
                ok
            }
            TapeMachineAction::BeginInlineEdit(kind) => {
                self.selected_knob = kind;
                self.editing_knob = Some(kind);
                self.inline_input_buffer = format!("{:.2}", self.params.knob_value(kind));
                true
            }
            TapeMachineAction::CommitInlineEdit { kind, raw_text } => {
                self.editing_knob = None;
                self.inline_input_buffer.clear();
                let cleaned = raw_text
                    .trim()
                    .trim_end_matches("dB")
                    .trim_end_matches('%')
                    .trim();
                let Ok(parsed) = cleaned.parse::<f32>() else {
                    self.status_notice = COPY_STATUS_INLINE_INVALID.to_string();
                    return false;
                };
                let (min_v, max_v) = kind.range();
                if !parsed.is_finite() || parsed < min_v || parsed > max_v {
                    self.status_notice = COPY_STATUS_INLINE_INVALID.to_string();
                    return false;
                }
                self.selected_knob = kind;
                let ok = self.params.set_knob_value(kind, parsed);
                if ok {
                    self.sync_active_slot();
                }
                ok
            }
            TapeMachineAction::CancelInlineEdit => {
                if self.editing_knob.is_some() {
                    self.editing_knob = None;
                    self.inline_input_buffer.clear();
                    true
                } else {
                    false
                }
            }
            TapeMachineAction::UpdateTelemetry(telemetry) => {
                self.telemetry = telemetry;
                true
            }
            TapeMachineAction::TickFrame { dt_sec } => {
                if !dt_sec.is_finite() || dt_sec <= 0.0 {
                    return false;
                }
                let dt = dt_sec.min(0.1);
                let effective_mode = if self.bypassed {
                    TapeTransportMode::Stopped
                } else {
                    self.transport_mode
                };
                self.reel_physics
                    .step(effective_mode, self.params.speed, dt);

                let (target_l, target_r) = if self.bypassed {
                    (-20.0, -20.0)
                } else {
                    self.telemetry.active_pair(self.vu_source)
                };
                let clip_l = !self.bypassed && (self.telemetry.clip_left || target_l >= 3.0);
                let clip_r = !self.bypassed && (self.telemetry.clip_right || target_r >= 3.0);
                self.vu_left.step_vu_db(target_l, clip_l, dt);
                self.vu_right.step_vu_db(target_r, clip_r, dt);
                true
            }
        };

        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        changed
    }
}
