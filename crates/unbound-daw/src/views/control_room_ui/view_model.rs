use std::collections::BTreeSet;

use crate::views::control_room_ui::copy::{
    COPY_BAND_AIR, COPY_BAND_FULL, COPY_BAND_HIGH_MID, COPY_BAND_LOW_MID, COPY_BAND_SUB,
    COPY_BTN_MONO, COPY_BTN_POLARITY_L, COPY_BTN_SIDE, COPY_BTN_STEREO, COPY_BTN_SWAP_LR,
    COPY_K_SCALE_12, COPY_K_SCALE_14, COPY_K_SCALE_20, COPY_SLOT_HEADPHONES, COPY_SLOT_SPEAKER_A,
    COPY_SLOT_SPEAKER_B, COPY_SLOT_SPEAKER_C, COPY_TB_MODE_AUTO_STOP, COPY_TB_MODE_LATCH,
    COPY_TB_MODE_MOMENTARY,
};
use crate::views::studio_theme::preset::StudioThemeId;

pub const MONITOR_SLOT_COUNT: usize = 4;
pub const CUE_TARGET_COUNT: usize = 4;
pub const BAND_SOLO_COUNT: usize = 5;

pub const MASTER_LEVEL_MIN_DB: f32 = -80.0;
pub const MASTER_LEVEL_MAX_DB: f32 = 12.0;
pub const MASTER_LEVEL_REF_DEFAULT_DB: f32 = 0.0;
pub const MASTER_LEVEL_REF_ALT_DB: f32 = -12.0;

pub const SLOT_TRIM_MIN_DB: f32 = -18.0;
pub const SLOT_TRIM_MAX_DB: f32 = 6.0;

pub const DIM_MIN_DB: f32 = -30.0;
pub const DIM_MAX_DB: f32 = -6.0;
pub const DEFAULT_DIM_DB: f32 = -20.0;

pub const TALKBACK_DIM_MIN_DB: f32 = -40.0;
pub const TALKBACK_DIM_MAX_DB: f32 = -6.0;
pub const DEFAULT_TALKBACK_DIM_DB: f32 = -20.0;

pub const LR4_CROSSOVER_HZ: [f32; 3] = [120.0, 800.0, 4000.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonitorSlotId {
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

    pub const fn index(self) -> usize {
        match self {
            Self::SpeakerA => 0,
            Self::SpeakerB => 1,
            Self::SpeakerC => 2,
            Self::Headphones => 3,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::SpeakerA => COPY_SLOT_SPEAKER_A,
            Self::SpeakerB => COPY_SLOT_SPEAKER_B,
            Self::SpeakerC => COPY_SLOT_SPEAKER_C,
            Self::Headphones => COPY_SLOT_HEADPHONES,
        }
    }

    pub const fn output_pair_label(self) -> &'static str {
        match self {
            Self::SpeakerA => "输出 1-2",
            Self::SpeakerB => "输出 3-4",
            Self::SpeakerC => "输出 5-6",
            Self::Headphones => "耳机 7-8",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorSlotItem {
    pub id: MonitorSlotId,
    pub trim_db: f32,
}

impl MonitorSlotItem {
    pub fn new(id: MonitorSlotId, trim_db: f32) -> Self {
        Self {
            id,
            trim_db: clamp_finite(trim_db, SLOT_TRIM_MIN_DB, SLOT_TRIM_MAX_DB, 0.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelCheckMode {
    Stereo,
    MonoSum,
    SideDiff,
    PolarityInvertLeft,
    SwapLR,
}

impl ChannelCheckMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo => COPY_BTN_STEREO,
            Self::MonoSum => COPY_BTN_MONO,
            Self::SideDiff => COPY_BTN_SIDE,
            Self::PolarityInvertLeft => COPY_BTN_POLARITY_L,
            Self::SwapLR => COPY_BTN_SWAP_LR,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BandSoloMode {
    FullRange,
    Sub,
    LowMid,
    HighMid,
    Air,
}

impl BandSoloMode {
    pub const ALL: [Self; BAND_SOLO_COUNT] = [
        Self::FullRange,
        Self::Sub,
        Self::LowMid,
        Self::HighMid,
        Self::Air,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::FullRange => 0,
            Self::Sub => 1,
            Self::LowMid => 2,
            Self::HighMid => 3,
            Self::Air => 4,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::FullRange => COPY_BAND_FULL,
            Self::Sub => COPY_BAND_SUB,
            Self::LowMid => COPY_BAND_LOW_MID,
            Self::HighMid => COPY_BAND_HIGH_MID,
            Self::Air => COPY_BAND_AIR,
        }
    }

    pub const fn freq_range_zh(self) -> &'static str {
        match self {
            Self::FullRange => "全频",
            Self::Sub => "<120Hz",
            Self::LowMid => "120-800",
            Self::HighMid => "0.8-4k",
            Self::Air => ">4.0kHz",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TalkbackMode {
    Momentary,
    Latch,
    AutoOnStop,
}

impl TalkbackMode {
    pub const ALL: [Self; 3] = [Self::Momentary, Self::Latch, Self::AutoOnStop];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Momentary => COPY_TB_MODE_MOMENTARY,
            Self::Latch => COPY_TB_MODE_LATCH,
            Self::AutoOnStop => COPY_TB_MODE_AUTO_STOP,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TalkbackUiState {
    pub mode: TalkbackMode,
    pub active: bool,
    pub talkback_dim_db: f32,
    pub cue_target_mask: u8,
    pub transport_playing: bool,
    pub transport_recording: bool,
}

impl Default for TalkbackUiState {
    fn default() -> Self {
        Self {
            mode: TalkbackMode::Latch,
            active: false,
            talkback_dim_db: DEFAULT_TALKBACK_DIM_DB,
            cue_target_mask: 0b0011,
            transport_playing: false,
            transport_recording: false,
        }
    }
}

impl TalkbackUiState {
    pub fn is_cue_targeted(&self, cue_index: usize) -> bool {
        cue_index < CUE_TARGET_COUNT && (self.cue_target_mask & (1u8 << cue_index)) != 0
    }

    pub fn targeted_cue_set(&self) -> BTreeSet<usize> {
        let mut set = BTreeSet::new();
        for idx in 0..CUE_TARGET_COUNT {
            if self.is_cue_targeted(idx) {
                set.insert(idx);
            }
        }
        set
    }

    pub fn targeted_cue_count(&self) -> usize {
        self.targeted_cue_set().len()
    }

    pub fn toggle_cue_target(&mut self, cue_index: usize) {
        if cue_index < CUE_TARGET_COUNT {
            self.cue_target_mask ^= 1u8 << cue_index;
        }
    }

    pub fn is_effectively_active(&self) -> bool {
        match self.mode {
            TalkbackMode::Momentary | TalkbackMode::Latch => self.active,
            TalkbackMode::AutoOnStop => !self.transport_playing && !self.transport_recording,
        }
    }

    pub fn on_transport_state_changed(&mut self, is_playing: bool, is_recording: bool) {
        self.transport_playing = is_playing;
        self.transport_recording = is_recording;
        if self.mode == TalkbackMode::AutoOnStop {
            self.active = !is_playing && !is_recording;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KScaleMode {
    K12,
    K14,
    K20,
}

impl KScaleMode {
    pub const ALL: [Self; 3] = [Self::K12, Self::K14, Self::K20];

    pub const fn offset_db(self) -> f32 {
        match self {
            Self::K12 => 12.0,
            Self::K14 => 14.0,
            Self::K20 => 20.0,
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::K12 => "K-12",
            Self::K14 => "K-14",
            Self::K20 => "K-20",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::K12 => COPY_K_SCALE_12,
            Self::K14 => COPY_K_SCALE_14,
            Self::K20 => COPY_K_SCALE_20,
        }
    }

    pub const fn min_k_db(self) -> f32 {
        -48.0
    }

    pub const fn max_k_db(self) -> f32 {
        self.offset_db()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KMeterTelemetry {
    pub rms_left_dbfs: f32,
    pub rms_right_dbfs: f32,
    pub peak_left_dbfs: f32,
    pub peak_right_dbfs: f32,
    pub peak_hold_left_dbfs: f32,
    pub peak_hold_right_dbfs: f32,
    pub correlation: f32,
    pub clip_left: bool,
    pub clip_right: bool,
}

impl Default for KMeterTelemetry {
    fn default() -> Self {
        Self {
            rms_left_dbfs: -15.4,
            rms_right_dbfs: -16.1,
            peak_left_dbfs: -8.2,
            peak_right_dbfs: -9.0,
            peak_hold_left_dbfs: -5.6,
            peak_hold_right_dbfs: -6.4,
            correlation: 0.78,
            clip_left: false,
            clip_right: false,
        }
    }
}

impl KMeterTelemetry {
    pub fn sanitized(self) -> Self {
        Self {
            rms_left_dbfs: clamp_finite(self.rms_left_dbfs, -96.0, 6.0, -96.0),
            rms_right_dbfs: clamp_finite(self.rms_right_dbfs, -96.0, 6.0, -96.0),
            peak_left_dbfs: clamp_finite(self.peak_left_dbfs, -96.0, 6.0, -96.0),
            peak_right_dbfs: clamp_finite(self.peak_right_dbfs, -96.0, 6.0, -96.0),
            peak_hold_left_dbfs: clamp_finite(self.peak_hold_left_dbfs, -96.0, 6.0, -96.0),
            peak_hold_right_dbfs: clamp_finite(self.peak_hold_right_dbfs, -96.0, 6.0, -96.0),
            correlation: clamp_finite(self.correlation, -1.0, 1.0, 0.0),
            clip_left: self.clip_left || self.peak_left_dbfs >= -0.05,
            clip_right: self.clip_right || self.peak_right_dbfs >= -0.05,
        }
    }

    pub fn rms_k_left(&self, scale: KScaleMode) -> f32 {
        self.rms_left_dbfs + scale.offset_db()
    }

    pub fn rms_k_right(&self, scale: KScaleMode) -> f32 {
        self.rms_right_dbfs + scale.offset_db()
    }

    pub fn peak_k_left(&self, scale: KScaleMode) -> f32 {
        self.peak_left_dbfs + scale.offset_db()
    }

    pub fn peak_k_right(&self, scale: KScaleMode) -> f32 {
        self.peak_right_dbfs + scale.offset_db()
    }

    pub fn hold_k_left(&self, scale: KScaleMode) -> f32 {
        self.peak_hold_left_dbfs + scale.offset_db()
    }

    pub fn hold_k_right(&self, scale: KScaleMode) -> f32 {
        self.peak_hold_right_dbfs + scale.offset_db()
    }

    pub fn any_clip(&self) -> bool {
        self.clip_left || self.clip_right
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlRoomAction {
    SelectSlot(MonitorSlotId),
    AdjustSlotTrimDb {
        slot: MonitorSlotId,
        delta_db: f32,
    },
    SetMasterLevelDb(f32),
    NudgeMasterLevelDb {
        delta_db: f32,
        fine: bool,
    },
    ResetMasterReference,
    ToggleDim,
    SetDimAmountDb(f32),
    ToggleMute,
    ToggleChannelCheck(ChannelCheckMode),
    SelectBandSolo(BandSoloMode),
    SetTalkbackMode(TalkbackMode),
    ToggleTalkback,
    SetTalkbackMomentary(bool),
    ToggleTalkbackCueTarget(usize),
    SetTalkbackDimDb(f32),
    UpdateTransportState {
        is_playing: bool,
        is_recording: bool,
    },
    SelectKScale(KScaleMode),
    UpdateMeterTelemetry(KMeterTelemetry),
    ClearClipIndicators,
    SetTheme(StudioThemeId),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlRoomViewState {
    pub theme_id: StudioThemeId,
    pub active_slot: MonitorSlotId,
    pub slots: [MonitorSlotItem; MONITOR_SLOT_COUNT],
    pub master_level_db: f32,
    pub dim_active: bool,
    pub dim_amount_db: f32,
    pub mute_active: bool,
    pub channel_check: ChannelCheckMode,
    pub band_solo: BandSoloMode,
    pub talkback: TalkbackUiState,
    pub k_scale: KScaleMode,
    pub meter: KMeterTelemetry,
}

impl Default for ControlRoomViewState {
    fn default() -> Self {
        Self::new(StudioThemeId::MidnightStudio)
    }
}

impl ControlRoomViewState {
    pub fn new(theme_id: StudioThemeId) -> Self {
        Self {
            theme_id,
            active_slot: MonitorSlotId::SpeakerA,
            slots: [
                MonitorSlotItem::new(MonitorSlotId::SpeakerA, 0.0),
                MonitorSlotItem::new(MonitorSlotId::SpeakerB, -2.5),
                MonitorSlotItem::new(MonitorSlotId::SpeakerC, -4.0),
                MonitorSlotItem::new(MonitorSlotId::Headphones, 1.5),
            ],
            master_level_db: -6.0,
            dim_active: false,
            dim_amount_db: DEFAULT_DIM_DB,
            mute_active: false,
            channel_check: ChannelCheckMode::Stereo,
            band_solo: BandSoloMode::FullRange,
            talkback: TalkbackUiState::default(),
            k_scale: KScaleMode::K14,
            meter: KMeterTelemetry::default(),
        }
    }

    pub fn active_slot_item(&self) -> MonitorSlotItem {
        self.slots[self.active_slot.index()]
    }

    pub fn effective_dim_db(&self) -> f32 {
        if self.mute_active {
            return MASTER_LEVEL_MIN_DB;
        }
        let manual_dim = if self.dim_active {
            self.dim_amount_db
        } else {
            0.0
        };
        let talkback_dim = if self.talkback.is_effectively_active()
            && self.active_slot != MonitorSlotId::Headphones
        {
            self.talkback.talkback_dim_db
        } else {
            0.0
        };
        manual_dim.min(talkback_dim)
    }

    pub fn effective_output_db(&self) -> f32 {
        if self.mute_active || self.master_level_db <= MASTER_LEVEL_MIN_DB + 0.1 {
            return MASTER_LEVEL_MIN_DB;
        }
        let total =
            self.master_level_db + self.active_slot_item().trim_db + self.effective_dim_db();
        total.clamp(MASTER_LEVEL_MIN_DB, MASTER_LEVEL_MAX_DB)
    }

    pub fn normalized_master_level(&self) -> f32 {
        ((self.master_level_db - MASTER_LEVEL_MIN_DB) / (MASTER_LEVEL_MAX_DB - MASTER_LEVEL_MIN_DB))
            .clamp(0.0, 1.0)
    }

    pub fn apply_action(&mut self, action: ControlRoomAction) {
        match action {
            ControlRoomAction::SelectSlot(slot) => {
                self.active_slot = slot;
            }
            ControlRoomAction::AdjustSlotTrimDb { slot, delta_db } => {
                if delta_db.is_finite() {
                    let item = &mut self.slots[slot.index()];
                    item.trim_db =
                        (item.trim_db + delta_db).clamp(SLOT_TRIM_MIN_DB, SLOT_TRIM_MAX_DB);
                }
            }
            ControlRoomAction::SetMasterLevelDb(db) => {
                self.master_level_db = clamp_finite(
                    db,
                    MASTER_LEVEL_MIN_DB,
                    MASTER_LEVEL_MAX_DB,
                    self.master_level_db,
                );
            }
            ControlRoomAction::NudgeMasterLevelDb { delta_db, fine } => {
                if delta_db.is_finite() {
                    let step = if fine { delta_db * 0.1 } else { delta_db };
                    self.master_level_db = (self.master_level_db + step)
                        .clamp(MASTER_LEVEL_MIN_DB, MASTER_LEVEL_MAX_DB);
                }
            }
            ControlRoomAction::ResetMasterReference => {
                if (self.master_level_db - MASTER_LEVEL_REF_DEFAULT_DB).abs() < 0.05 {
                    self.master_level_db = MASTER_LEVEL_REF_ALT_DB;
                } else {
                    self.master_level_db = MASTER_LEVEL_REF_DEFAULT_DB;
                }
            }
            ControlRoomAction::ToggleDim => {
                self.dim_active = !self.dim_active;
            }
            ControlRoomAction::SetDimAmountDb(db) => {
                self.dim_amount_db = clamp_finite(db, DIM_MIN_DB, DIM_MAX_DB, DEFAULT_DIM_DB);
            }
            ControlRoomAction::ToggleMute => {
                self.mute_active = !self.mute_active;
            }
            ControlRoomAction::ToggleChannelCheck(mode) => {
                if self.channel_check == mode {
                    self.channel_check = ChannelCheckMode::Stereo;
                } else {
                    self.channel_check = mode;
                }
            }
            ControlRoomAction::SelectBandSolo(band) => {
                if self.band_solo == band && band != BandSoloMode::FullRange {
                    self.band_solo = BandSoloMode::FullRange;
                } else {
                    self.band_solo = band;
                }
            }
            ControlRoomAction::SetTalkbackMode(mode) => {
                self.talkback.mode = mode;
                if mode == TalkbackMode::AutoOnStop {
                    self.talkback.active =
                        !self.talkback.transport_playing && !self.talkback.transport_recording;
                }
            }
            ControlRoomAction::ToggleTalkback => match self.talkback.mode {
                TalkbackMode::Latch | TalkbackMode::Momentary => {
                    self.talkback.active = !self.talkback.active;
                }
                TalkbackMode::AutoOnStop => {
                    self.talkback.mode = TalkbackMode::Latch;
                    self.talkback.active = !self.talkback.active;
                }
            },
            ControlRoomAction::SetTalkbackMomentary(pressed) => {
                self.talkback.mode = TalkbackMode::Momentary;
                self.talkback.active = pressed;
            }
            ControlRoomAction::ToggleTalkbackCueTarget(cue_index) => {
                self.talkback.toggle_cue_target(cue_index);
            }
            ControlRoomAction::SetTalkbackDimDb(db) => {
                self.talkback.talkback_dim_db = clamp_finite(
                    db,
                    TALKBACK_DIM_MIN_DB,
                    TALKBACK_DIM_MAX_DB,
                    DEFAULT_TALKBACK_DIM_DB,
                );
            }
            ControlRoomAction::UpdateTransportState {
                is_playing,
                is_recording,
            } => {
                self.talkback
                    .on_transport_state_changed(is_playing, is_recording);
            }
            ControlRoomAction::SelectKScale(scale) => {
                self.k_scale = scale;
            }
            ControlRoomAction::UpdateMeterTelemetry(telemetry) => {
                let sanitized = telemetry.sanitized();
                self.meter = KMeterTelemetry {
                    clip_left: self.meter.clip_left || sanitized.clip_left,
                    clip_right: self.meter.clip_right || sanitized.clip_right,
                    ..sanitized
                };
            }
            ControlRoomAction::ClearClipIndicators => {
                self.meter.clip_left = false;
                self.meter.clip_right = false;
            }
            ControlRoomAction::SetTheme(theme_id) => {
                self.theme_id = theme_id;
            }
        }
    }
}

pub fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}
