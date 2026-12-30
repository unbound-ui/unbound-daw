use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::TrackId;

pub const CONTROL_ROOM_EXTENSION_KEY: &str = "control_room_v1";
pub const CONTROL_ROOM_SCHEMA_VERSION: u32 = 1;
pub const MONITOR_SLOT_COUNT: usize = 4;
pub const CUE_BUS_COUNT: usize = 4;
pub const CUE_TARGET_MASK_ALL: u8 = 0b0000_1111;

pub const MIN_SLOT_TRIM_DB: f32 = -18.0;
pub const MAX_SLOT_TRIM_DB: f32 = 6.0;
pub const MIN_SLOT_DELAY_MS: f32 = 0.0;
pub const MAX_SLOT_DELAY_MS: f32 = 50.0;
pub const MAX_OUTPUT_PAIR_INDEX: u8 = 31;
pub const MAX_OUTPUT_CHANNEL_INDEX: u8 = 63;

pub const MIN_MASTER_LEVEL_DB: f32 = -80.0;
pub const MAX_MASTER_LEVEL_DB: f32 = 12.0;
pub const DEFAULT_MASTER_LEVEL_DB: f32 = 0.0;

pub const MIN_DIM_AMOUNT_DB: f32 = -30.0;
pub const MAX_DIM_AMOUNT_DB: f32 = -6.0;
pub const DEFAULT_DIM_AMOUNT_DB: f32 = -20.0;

pub const MIN_TALKBACK_DIM_DB: f32 = -40.0;
pub const MAX_TALKBACK_DIM_DB: f32 = -6.0;
pub const DEFAULT_TALKBACK_DIM_DB: f32 = -20.0;
pub const DEFAULT_TALKBACK_DEBOUNCE_MS: u32 = 50;
pub const MAX_TALKBACK_DEBOUNCE_MS: u32 = 500;

pub const MIN_CUE_LEVEL_DB: f32 = -60.0;
pub const MAX_CUE_LEVEL_DB: f32 = 6.0;
pub const DEFAULT_CUE_LEVEL_DB: f32 = 0.0;

pub const MIN_CUE_SEND_DB: f32 = -60.0;
pub const MAX_CUE_SEND_DB: f32 = 6.0;
pub const DEFAULT_CUE_SEND_DB: f32 = 0.0;
pub const MIN_CUE_PAN: f32 = -1.0;
pub const MAX_CUE_PAN: f32 = 1.0;

pub const MIN_CLICK_LEVEL_DB: f32 = -60.0;
pub const MAX_CLICK_LEVEL_DB: f32 = 6.0;
pub const DEFAULT_CLICK_LEVEL_DB: f32 = -12.0;

pub const MIN_CROSSFEED_AMOUNT: f32 = 0.0;
pub const MAX_CROSSFEED_AMOUNT: f32 = 1.0;
pub const DEFAULT_CROSSFEED_AMOUNT: f32 = 0.5;
pub const MIN_CROSSFEED_ITD_US: f32 = 150.0;
pub const MAX_CROSSFEED_ITD_US: f32 = 450.0;
pub const DEFAULT_CROSSFEED_ITD_US: f32 = 280.0;
pub const MIN_CROSSFEED_SHADOW_HZ: f32 = 650.0;
pub const MAX_CROSSFEED_SHADOW_HZ: f32 = 900.0;
pub const DEFAULT_CROSSFEED_SHADOW_HZ: f32 = 700.0;

pub const LR4_SUB_LOW_MID_HZ: f32 = 120.0;
pub const LR4_LOW_MID_HIGH_MID_HZ: f32 = 800.0;
pub const LR4_HIGH_MID_AIR_HZ: f32 = 4000.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ControlRoomError {
    #[error("无效的监听槽位索引: {index}")]
    InvalidMonitorSlot { index: usize },
    #[error("无效的 Cue 耳机混音母线编号: {raw}（允许 0..4）")]
    InvalidCueBusId { raw: u8 },
    #[error("监听槽位 {slot:?} 当前已禁用，无法切换")]
    SlotDisabled { slot: MonitorSlotId },
    #[error("无法禁用最后一个启用的监听槽位 {slot:?}")]
    CannotDisableLastSlot { slot: MonitorSlotId },
    #[error("字段 {field} 数值 {value} 超出有效范围 [{min}, {max}]")]
    InvalidValue {
        field: &'static str,
        value: f32,
        min: f32,
        max: f32,
    },
    #[error("输出通道对索引 {pair} 超出上限 {max}")]
    InvalidOutputPair { pair: u8, max: u8 },
    #[error("声道映射 ({left}, {right}) 非法")]
    InvalidChannelMapping { left: u8, right: u8 },
    #[error("Cue 目标掩码 0x{mask:02X} 包含无效位（仅允许低 4 位）")]
    InvalidCueTargetMask { mask: u8 },
    #[error("对讲防抖时间 {debounce_ms} ms 超出上限 {max_ms} ms")]
    InvalidDebounceMs { debounce_ms: u32, max_ms: u32 },
    #[error("对讲操作触发防抖保护（间隔 {elapsed_ms} ms < 阈值 {debounce_ms} ms）")]
    TalkbackDebounceRejected { elapsed_ms: u64, debounce_ms: u32 },
    #[error("不支持的控制室持久化版本 v{found}（最高支持 v{supported}）")]
    UnsupportedSchemaVersion { found: u32, supported: u32 },
    #[error("控制室状态序列化失败: {reason}")]
    SerializationError { reason: String },
    #[error("控制室状态反序列化失败: {reason}")]
    DeserializationError { reason: String },
}

pub(crate) fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_nan() {
        return fallback.clamp(min, max);
    }
    if value.is_infinite() {
        return if value.is_sign_positive() { max } else { min };
    }
    value.clamp(min, max)
}

pub(crate) fn validate_finite_range(
    field: &'static str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<f32, ControlRoomError> {
    if !value.is_finite() || value < min || value > max {
        return Err(ControlRoomError::InvalidValue {
            field,
            value,
            min,
            max,
        });
    }
    Ok(value)
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum MonitorSlotId {
    #[default]
    SpeakerA,
    SpeakerB,
    SpeakerC,
    Headphones,
}

impl MonitorSlotId {
    pub const ALL: [Self; MONITOR_SLOT_COUNT] = [
        Self::SpeakerA,
        Self::SpeakerB,
        Self::SpeakerC,
        Self::Headphones,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::SpeakerA => 0,
            Self::SpeakerB => 1,
            Self::SpeakerC => 2,
            Self::Headphones => 3,
        }
    }

    pub const fn from_index(index: usize) -> Result<Self, ControlRoomError> {
        match index {
            0 => Ok(Self::SpeakerA),
            1 => Ok(Self::SpeakerB),
            2 => Ok(Self::SpeakerC),
            3 => Ok(Self::Headphones),
            _ => Err(ControlRoomError::InvalidMonitorSlot { index }),
        }
    }

    #[must_use]
    pub const fn is_speaker(self) -> bool {
        !matches!(self, Self::Headphones)
    }

    #[must_use]
    pub const fn is_headphones(self) -> bool {
        matches!(self, Self::Headphones)
    }

    #[must_use]
    pub const fn default_label(self) -> &'static str {
        match self {
            Self::SpeakerA => "音箱 A",
            Self::SpeakerB => "音箱 B",
            Self::SpeakerC => "音箱 C",
            Self::Headphones => "耳机",
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum MonitorChannelLayout {
    #[default]
    Stereo,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ChannelMapping {
    pub left_channel: u8,
    pub right_channel: u8,
}

impl ChannelMapping {
    #[must_use]
    pub const fn from_output_pair(pair: u8) -> Self {
        let clamped = if pair > MAX_OUTPUT_PAIR_INDEX {
            MAX_OUTPUT_PAIR_INDEX
        } else {
            pair
        };
        let base = clamped.saturating_mul(2);
        Self {
            left_channel: base,
            right_channel: base.saturating_add(1),
        }
    }

    pub const fn validate(self) -> Result<(), ControlRoomError> {
        if self.left_channel > MAX_OUTPUT_CHANNEL_INDEX
            || self.right_channel > MAX_OUTPUT_CHANNEL_INDEX
        {
            return Err(ControlRoomError::InvalidChannelMapping {
                left: self.left_channel,
                right: self.right_channel,
            });
        }
        Ok(())
    }

    #[must_use]
    pub const fn sanitized(self) -> Self {
        let left = if self.left_channel > MAX_OUTPUT_CHANNEL_INDEX {
            MAX_OUTPUT_CHANNEL_INDEX
        } else {
            self.left_channel
        };
        let right = if self.right_channel > MAX_OUTPUT_CHANNEL_INDEX {
            MAX_OUTPUT_CHANNEL_INDEX
        } else {
            self.right_channel
        };
        Self {
            left_channel: left,
            right_channel: right,
        }
    }
}

impl Default for ChannelMapping {
    fn default() -> Self {
        Self::from_output_pair(0)
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum CrossfeedPreset {
    #[default]
    Off,
    LightNearfield,
    StandardStudio,
    WideNatural,
    Custom,
}

impl CrossfeedPreset {
    #[must_use]
    pub const fn default_params(self) -> Option<(f32, f32, f32)> {
        match self {
            Self::Off => Some((0.0, DEFAULT_CROSSFEED_ITD_US, DEFAULT_CROSSFEED_SHADOW_HZ)),
            Self::LightNearfield => Some((0.35, 200.0, 760.0)),
            Self::StandardStudio => Some((0.55, 280.0, 700.0)),
            Self::WideNatural => Some((0.75, 360.0, 660.0)),
            Self::Custom => None,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum SpeakerSimProfile {
    #[default]
    Bypass,
    NearfieldStudio,
    CarCabin,
    Smartphone,
    ClubPa,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HeadphoneSuiteConfig {
    pub crossfeed_preset: CrossfeedPreset,
    pub crossfeed_amount: f32,
    pub itd_us: f32,
    pub shadow_hz: f32,
    pub speaker_sim: SpeakerSimProfile,
}

impl Default for HeadphoneSuiteConfig {
    fn default() -> Self {
        Self {
            crossfeed_preset: CrossfeedPreset::Off,
            crossfeed_amount: 0.0,
            itd_us: DEFAULT_CROSSFEED_ITD_US,
            shadow_hz: DEFAULT_CROSSFEED_SHADOW_HZ,
            speaker_sim: SpeakerSimProfile::Bypass,
        }
    }
}

impl HeadphoneSuiteConfig {
    pub fn apply_preset(&mut self, preset: CrossfeedPreset) {
        self.crossfeed_preset = preset;
        if let Some((amount, itd_us, shadow_hz)) = preset.default_params() {
            self.crossfeed_amount = amount;
            self.itd_us = itd_us;
            self.shadow_hz = shadow_hz;
        }
    }

    pub fn validate(&self) -> Result<(), ControlRoomError> {
        validate_finite_range(
            "crossfeed_amount",
            self.crossfeed_amount,
            MIN_CROSSFEED_AMOUNT,
            MAX_CROSSFEED_AMOUNT,
        )?;
        validate_finite_range(
            "itd_us",
            self.itd_us,
            MIN_CROSSFEED_ITD_US,
            MAX_CROSSFEED_ITD_US,
        )?;
        validate_finite_range(
            "shadow_hz",
            self.shadow_hz,
            MIN_CROSSFEED_SHADOW_HZ,
            MAX_CROSSFEED_SHADOW_HZ,
        )?;
        Ok(())
    }

    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            crossfeed_preset: self.crossfeed_preset,
            crossfeed_amount: clamp_finite(
                self.crossfeed_amount,
                MIN_CROSSFEED_AMOUNT,
                MAX_CROSSFEED_AMOUNT,
                DEFAULT_CROSSFEED_AMOUNT,
            ),
            itd_us: clamp_finite(
                self.itd_us,
                MIN_CROSSFEED_ITD_US,
                MAX_CROSSFEED_ITD_US,
                DEFAULT_CROSSFEED_ITD_US,
            ),
            shadow_hz: clamp_finite(
                self.shadow_hz,
                MIN_CROSSFEED_SHADOW_HZ,
                MAX_CROSSFEED_SHADOW_HZ,
                DEFAULT_CROSSFEED_SHADOW_HZ,
            ),
            speaker_sim: self.speaker_sim,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MonitorSlotConfig {
    pub slot_id: MonitorSlotId,
    pub name: String,
    pub enabled: bool,
    pub trim_db: f32,
    pub delay_offset_ms: f32,
    pub output_pair: u8,
    pub channel_mapping: ChannelMapping,
    pub channel_layout: MonitorChannelLayout,
    pub mono_fold_default: bool,
    pub headphone_suite_linked: bool,
}

impl MonitorSlotConfig {
    #[must_use]
    pub fn default_for(slot_id: MonitorSlotId) -> Self {
        let pair = slot_id.index() as u8;
        Self {
            slot_id,
            name: slot_id.default_label().to_string(),
            enabled: true,
            trim_db: 0.0,
            delay_offset_ms: 0.0,
            output_pair: pair,
            channel_mapping: ChannelMapping::from_output_pair(pair),
            channel_layout: MonitorChannelLayout::Stereo,
            mono_fold_default: false,
            headphone_suite_linked: slot_id.is_headphones(),
        }
    }

    pub fn validate(&self) -> Result<(), ControlRoomError> {
        validate_finite_range("trim_db", self.trim_db, MIN_SLOT_TRIM_DB, MAX_SLOT_TRIM_DB)?;
        validate_finite_range(
            "delay_offset_ms",
            self.delay_offset_ms,
            MIN_SLOT_DELAY_MS,
            MAX_SLOT_DELAY_MS,
        )?;
        if self.output_pair > MAX_OUTPUT_PAIR_INDEX {
            return Err(ControlRoomError::InvalidOutputPair {
                pair: self.output_pair,
                max: MAX_OUTPUT_PAIR_INDEX,
            });
        }
        self.channel_mapping.validate()?;
        Ok(())
    }

    #[must_use]
    pub fn sanitized(&self, expected_slot_id: MonitorSlotId) -> Self {
        let name = if self.name.trim().is_empty() {
            expected_slot_id.default_label().to_string()
        } else {
            self.name.clone()
        };
        Self {
            slot_id: expected_slot_id,
            name,
            enabled: self.enabled,
            trim_db: clamp_finite(self.trim_db, MIN_SLOT_TRIM_DB, MAX_SLOT_TRIM_DB, 0.0),
            delay_offset_ms: clamp_finite(
                self.delay_offset_ms,
                MIN_SLOT_DELAY_MS,
                MAX_SLOT_DELAY_MS,
                0.0,
            ),
            output_pair: self.output_pair.min(MAX_OUTPUT_PAIR_INDEX),
            channel_mapping: self.channel_mapping.sanitized(),
            channel_layout: self.channel_layout,
            mono_fold_default: self.mono_fold_default,
            headphone_suite_linked: expected_slot_id.is_headphones() && self.headphone_suite_linked,
        }
    }
}

impl Default for MonitorSlotConfig {
    fn default() -> Self {
        Self::default_for(MonitorSlotId::SpeakerA)
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub struct CueBusId(pub u8);

impl CueBusId {
    pub const CUE_1: Self = Self(0);
    pub const CUE_2: Self = Self(1);
    pub const CUE_3: Self = Self(2);
    pub const CUE_4: Self = Self(3);
    pub const ALL: [Self; CUE_BUS_COUNT] = [Self::CUE_1, Self::CUE_2, Self::CUE_3, Self::CUE_4];

    pub const fn new(raw: u8) -> Result<Self, ControlRoomError> {
        if (raw as usize) < CUE_BUS_COUNT {
            Ok(Self(raw))
        } else {
            Err(ControlRoomError::InvalidCueBusId { raw })
        }
    }

    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    #[must_use]
    pub const fn bit_mask(self) -> u8 {
        if (self.0 as usize) < CUE_BUS_COUNT {
            1u8 << self.0
        } else {
            0
        }
    }

    #[must_use]
    pub const fn default_label(self) -> &'static str {
        match self.0 {
            0 => "乐手返听 1",
            1 => "乐手返听 2",
            2 => "乐手返听 3",
            3 => "乐手返听 4",
            _ => "乐手返听",
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum CueSendTap {
    PreFader,
    #[default]
    PostFader,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CueSendRoute {
    pub enabled: bool,
    pub level_db: f32,
    pub pan: f32,
    pub tap: CueSendTap,
    pub muted: bool,
    pub solo: bool,
}

impl Default for CueSendRoute {
    fn default() -> Self {
        Self {
            enabled: true,
            level_db: DEFAULT_CUE_SEND_DB,
            pan: 0.0,
            tap: CueSendTap::PostFader,
            muted: false,
            solo: false,
        }
    }
}

impl CueSendRoute {
    pub fn validate(&self) -> Result<(), ControlRoomError> {
        validate_finite_range(
            "cue_send.level_db",
            self.level_db,
            MIN_CUE_SEND_DB,
            MAX_CUE_SEND_DB,
        )?;
        validate_finite_range("cue_send.pan", self.pan, MIN_CUE_PAN, MAX_CUE_PAN)?;
        Ok(())
    }

    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            enabled: self.enabled,
            level_db: clamp_finite(
                self.level_db,
                MIN_CUE_SEND_DB,
                MAX_CUE_SEND_DB,
                DEFAULT_CUE_SEND_DB,
            ),
            pan: clamp_finite(self.pan, MIN_CUE_PAN, MAX_CUE_PAN, 0.0),
            tap: self.tap,
            muted: self.muted,
            solo: self.solo,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CueBusConfig {
    pub bus_id: CueBusId,
    pub name: String,
    pub enabled: bool,
    pub level_db: f32,
    pub wet_mix: f32,
    pub click_enabled: bool,
    pub click_level_db: f32,
    pub receive_talkback: bool,
    pub muted: bool,
    pub solo: bool,
    pub sends: BTreeMap<TrackId, CueSendRoute>,
}

impl CueBusConfig {
    #[must_use]
    pub fn default_for(bus_id: CueBusId) -> Self {
        Self {
            bus_id,
            name: bus_id.default_label().to_string(),
            enabled: true,
            level_db: DEFAULT_CUE_LEVEL_DB,
            wet_mix: 0.5,
            click_enabled: false,
            click_level_db: DEFAULT_CLICK_LEVEL_DB,
            receive_talkback: true,
            muted: false,
            solo: false,
            sends: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), ControlRoomError> {
        CueBusId::new(self.bus_id.0)?;
        validate_finite_range(
            "cue.level_db",
            self.level_db,
            MIN_CUE_LEVEL_DB,
            MAX_CUE_LEVEL_DB,
        )?;
        validate_finite_range("cue.wet_mix", self.wet_mix, 0.0, 1.0)?;
        validate_finite_range(
            "cue.click_level_db",
            self.click_level_db,
            MIN_CLICK_LEVEL_DB,
            MAX_CLICK_LEVEL_DB,
        )?;
        for route in self.sends.values() {
            route.validate()?;
        }
        Ok(())
    }

    #[must_use]
    pub fn sanitized(&self, expected_bus_id: CueBusId) -> Self {
        let name = if self.name.trim().is_empty() {
            expected_bus_id.default_label().to_string()
        } else {
            self.name.clone()
        };
        let sends = self
            .sends
            .iter()
            .map(|(track_id, route)| (*track_id, route.sanitized()))
            .collect();
        Self {
            bus_id: expected_bus_id,
            name,
            enabled: self.enabled,
            level_db: clamp_finite(
                self.level_db,
                MIN_CUE_LEVEL_DB,
                MAX_CUE_LEVEL_DB,
                DEFAULT_CUE_LEVEL_DB,
            ),
            wet_mix: clamp_finite(self.wet_mix, 0.0, 1.0, 0.5),
            click_enabled: self.click_enabled,
            click_level_db: clamp_finite(
                self.click_level_db,
                MIN_CLICK_LEVEL_DB,
                MAX_CLICK_LEVEL_DB,
                DEFAULT_CLICK_LEVEL_DB,
            ),
            receive_talkback: self.receive_talkback,
            muted: self.muted,
            solo: self.solo,
            sends,
        }
    }
}

impl Default for CueBusConfig {
    fn default() -> Self {
        Self::default_for(CueBusId::CUE_1)
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum TalkbackMode {
    #[default]
    Momentary,
    Latch,
    AutoOnStop,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TalkbackConfig {
    pub mode: TalkbackMode,
    pub talkback_dim_db: f32,
    pub cue_target_mask: u8,
    pub mute_main_speakers: bool,
    pub debounce_ms: u32,
}

impl Default for TalkbackConfig {
    fn default() -> Self {
        Self {
            mode: TalkbackMode::Momentary,
            talkback_dim_db: DEFAULT_TALKBACK_DIM_DB,
            cue_target_mask: CUE_TARGET_MASK_ALL,
            mute_main_speakers: false,
            debounce_ms: DEFAULT_TALKBACK_DEBOUNCE_MS,
        }
    }
}

impl TalkbackConfig {
    pub fn validate(&self) -> Result<(), ControlRoomError> {
        validate_finite_range(
            "talkback_dim_db",
            self.talkback_dim_db,
            MIN_TALKBACK_DIM_DB,
            MAX_TALKBACK_DIM_DB,
        )?;
        if self.cue_target_mask & !CUE_TARGET_MASK_ALL != 0 {
            return Err(ControlRoomError::InvalidCueTargetMask {
                mask: self.cue_target_mask,
            });
        }
        if self.debounce_ms > MAX_TALKBACK_DEBOUNCE_MS {
            return Err(ControlRoomError::InvalidDebounceMs {
                debounce_ms: self.debounce_ms,
                max_ms: MAX_TALKBACK_DEBOUNCE_MS,
            });
        }
        Ok(())
    }

    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            mode: self.mode,
            talkback_dim_db: clamp_finite(
                self.talkback_dim_db,
                MIN_TALKBACK_DIM_DB,
                MAX_TALKBACK_DIM_DB,
                DEFAULT_TALKBACK_DIM_DB,
            ),
            cue_target_mask: self.cue_target_mask & CUE_TARGET_MASK_ALL,
            mute_main_speakers: self.mute_main_speakers,
            debounce_ms: self.debounce_ms.min(MAX_TALKBACK_DEBOUNCE_MS),
        }
    }

    #[must_use]
    pub const fn targets_cue(&self, bus_id: CueBusId) -> bool {
        (self.cue_target_mask & bus_id.bit_mask()) != 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TalkbackState {
    pub momentary_held: bool,
    pub latched_active: bool,
    pub auto_on_stop_active: bool,
    pub transport_playing: bool,
    pub transport_recording: bool,
    pub last_toggle_timestamp_ms: Option<u64>,
    pub effective_active: bool,
}

impl TalkbackState {
    pub fn recompute(&mut self, mode: TalkbackMode) {
        self.effective_active = match mode {
            TalkbackMode::Momentary => self.momentary_held,
            TalkbackMode::Latch => self.latched_active,
            TalkbackMode::AutoOnStop => {
                !(self.transport_playing || self.transport_recording) && self.auto_on_stop_active
            }
        };
    }

    #[must_use]
    pub fn normalized_for(&self, mode: TalkbackMode) -> Self {
        let mut next = self.clone();
        match mode {
            TalkbackMode::Momentary => {
                next.latched_active = false;
                next.auto_on_stop_active = false;
            }
            TalkbackMode::Latch => {
                next.momentary_held = false;
                next.auto_on_stop_active = false;
            }
            TalkbackMode::AutoOnStop => {
                next.momentary_held = false;
                next.latched_active = false;
                if next.transport_playing || next.transport_recording {
                    next.auto_on_stop_active = false;
                }
            }
        }
        next.recompute(mode);
        next
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum ChannelCheckMode {
    #[default]
    Stereo,
    MonoSum,
    LeftOnly,
    RightOnly,
    SideDiff,
    PolarityInvertLeft,
    PolarityInvertRight,
    SwapLR,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum BandSoloMode {
    #[default]
    FullRange,
    Sub,
    LowMid,
    HighMid,
    Air,
}

impl BandSoloMode {
    #[must_use]
    pub const fn crossover_bounds_hz(self) -> (Option<f32>, Option<f32>) {
        match self {
            Self::FullRange => (None, None),
            Self::Sub => (None, Some(LR4_SUB_LOW_MID_HZ)),
            Self::LowMid => (Some(LR4_SUB_LOW_MID_HZ), Some(LR4_LOW_MID_HIGH_MID_HZ)),
            Self::HighMid => (Some(LR4_LOW_MID_HIGH_MID_HZ), Some(LR4_HIGH_MID_AIR_HZ)),
            Self::Air => (Some(LR4_HIGH_MID_AIR_HZ), None),
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum KScaleMode {
    K12,
    #[default]
    K14,
    K20,
}

impl KScaleMode {
    #[must_use]
    pub const fn headroom_db(self) -> f32 {
        match self {
            Self::K12 => 12.0,
            Self::K14 => 14.0,
            Self::K20 => 20.0,
        }
    }

    #[must_use]
    pub const fn reference_dbfs(self) -> f32 {
        -self.headroom_db()
    }
}
