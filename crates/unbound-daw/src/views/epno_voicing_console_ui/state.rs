use unbound_ui::math::{Rect, Vec2};

use crate::views::epno_voicing_console_ui::copy::{COPY_CATEGORY_NAMES, COPY_PRESET_NAMES};
use crate::views::studio_theme::ssot::DawThemeId;

pub const EPNO_W4_PRIMITIVE_BUDGET: usize = 1300;
pub const EPNO_W5_PRIMITIVE_BUDGET: usize = 1050;
pub const EPNO_W4_W5_COMBINED_BUDGET: usize = 2350;

pub const EPNO_MODEL_COUNT: usize = 4;
pub const EPNO_CATEGORY_COUNT: usize = 6;
pub const EPNO_PRESET_COUNT: usize = 24;
pub const EPNO_PICKUP_SWITCH_COUNT: usize = 4;
pub const EPNO_TREMOLO_MODE_COUNT: usize = 4;
pub const EPNO_KNOB_COUNT: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EpnoModelKind {
    #[default]
    Stage1973Tine,
    MarkI1978Bark,
    Reed200AClassic,
    ClavinetD6Funk,
}

impl EpnoModelKind {
    pub const ALL: [Self; EPNO_MODEL_COUNT] = [
        Self::Stage1973Tine,
        Self::MarkI1978Bark,
        Self::Reed200AClassic,
        Self::ClavinetD6Funk,
    ];

    #[must_use]
    pub const fn as_index(self) -> usize {
        match self {
            Self::Stage1973Tine => 0,
            Self::MarkI1978Bark => 1,
            Self::Reed200AClassic => 2,
            Self::ClavinetD6Funk => 3,
        }
    }

    #[must_use]
    pub const fn from_index(idx: usize) -> Self {
        Self::ALL[idx % EPNO_MODEL_COUNT]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EpnoPickupSwitchMode {
    #[default]
    FullPass,
    LowCut,
    MidScoop,
    BrightBoost,
}

impl EpnoPickupSwitchMode {
    pub const ALL: [Self; EPNO_PICKUP_SWITCH_COUNT] = [
        Self::FullPass,
        Self::LowCut,
        Self::MidScoop,
        Self::BrightBoost,
    ];

    #[must_use]
    pub const fn as_index(self) -> usize {
        match self {
            Self::FullPass => 0,
            Self::LowCut => 1,
            Self::MidScoop => 2,
            Self::BrightBoost => 3,
        }
    }

    #[must_use]
    pub const fn from_index(idx: usize) -> Self {
        Self::ALL[idx % EPNO_PICKUP_SWITCH_COUNT]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EpnoTremoloMode {
    Off,
    MonoBiasTremolo,
    #[default]
    StereoAutoPan,
    HarmonicTremolo,
}

impl EpnoTremoloMode {
    pub const ALL: [Self; EPNO_TREMOLO_MODE_COUNT] = [
        Self::Off,
        Self::MonoBiasTremolo,
        Self::StereoAutoPan,
        Self::HarmonicTremolo,
    ];

    #[must_use]
    pub const fn as_index(self) -> usize {
        match self {
            Self::Off => 0,
            Self::MonoBiasTremolo => 1,
            Self::StereoAutoPan => 2,
            Self::HarmonicTremolo => 3,
        }
    }

    #[must_use]
    pub const fn from_index(idx: usize) -> Self {
        Self::ALL[idx % EPNO_TREMOLO_MODE_COUNT]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EpnoAbSlot {
    #[default]
    SlotA,
    SlotB,
}

impl EpnoAbSlot {
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::SlotA => Self::SlotB,
            Self::SlotB => Self::SlotA,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpnoKnobId {
    HammerHardness,
    BellMix,
    DamperNoise,
    PreampDriveDb,
    TremoloRateHz,
    TremoloDepth,
}

impl EpnoKnobId {
    pub const ALL: [Self; EPNO_KNOB_COUNT] = [
        Self::HammerHardness,
        Self::BellMix,
        Self::DamperNoise,
        Self::PreampDriveDb,
        Self::TremoloRateHz,
        Self::TremoloDepth,
    ];

    #[must_use]
    pub const fn as_index(self) -> usize {
        match self {
            Self::HammerHardness => 0,
            Self::BellMix => 1,
            Self::DamperNoise => 2,
            Self::PreampDriveDb => 3,
            Self::TremoloRateHz => 4,
            Self::TremoloDepth => 5,
        }
    }

    #[must_use]
    pub const fn bounds(self) -> (f32, f32) {
        match self {
            Self::HammerHardness => (0.0, 1.0),
            Self::BellMix => (0.0, 1.0),
            Self::DamperNoise => (0.0, 1.0),
            Self::PreampDriveDb => (0.0, 24.0),
            Self::TremoloRateHz => (0.5, 14.0),
            Self::TremoloDepth => (0.0, 1.0),
        }
    }

    #[must_use]
    pub const fn default_value(self) -> f32 {
        match self {
            Self::HammerHardness => 0.55,
            Self::BellMix => 0.42,
            Self::DamperNoise => 0.28,
            Self::PreampDriveDb => 6.0,
            Self::TremoloRateHz => 4.8,
            Self::TremoloDepth => 0.65,
        }
    }

    #[must_use]
    pub fn clamp(self, value: f32) -> f32 {
        if !value.is_finite() {
            return self.default_value();
        }
        let (min_v, max_v) = self.bounds();
        value.clamp(min_v, max_v)
    }

    #[must_use]
    pub fn normalize(self, value: f32) -> f32 {
        let (min_v, max_v) = self.bounds();
        let span = (max_v - min_v).max(1e-6);
        ((self.clamp(value) - min_v) / span).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn from_normalized(self, norm: f32) -> f32 {
        let (min_v, max_v) = self.bounds();
        let n = if norm.is_finite() {
            norm.clamp(0.0, 1.0)
        } else {
            0.5
        };
        min_v + (max_v - min_v) * n
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EpnoConsolePresetItem {
    pub index: usize,
    pub category_index: usize,
    pub category_name: &'static str,
    pub name: &'static str,
    pub model: EpnoModelKind,
    pub pickup_switch: EpnoPickupSwitchMode,
    pub tremolo_mode: EpnoTremoloMode,
    pub hammer_hardness: f32,
    pub bell_mix: f32,
    pub damper_noise: f32,
    pub preamp_drive_db: f32,
    pub tremolo_rate_hz: f32,
    pub tremolo_depth: f32,
}

type EpnoPresetSpec = (
    EpnoModelKind,
    EpnoPickupSwitchMode,
    EpnoTremoloMode,
    f32,
    f32,
    f32,
    f32,
    f32,
    f32,
);

#[must_use]
pub fn commercial_epno_presets() -> [EpnoConsolePresetItem; EPNO_PRESET_COUNT] {
    let specs: [EpnoPresetSpec; EPNO_PRESET_COUNT] = [
        (
            EpnoModelKind::Stage1973Tine,
            EpnoPickupSwitchMode::FullPass,
            EpnoTremoloMode::StereoAutoPan,
            0.52,
            0.44,
            0.25,
            4.5,
            4.2,
            0.58,
        ),
        (
            EpnoModelKind::MarkI1978Bark,
            EpnoPickupSwitchMode::BrightBoost,
            EpnoTremoloMode::MonoBiasTremolo,
            0.72,
            0.56,
            0.32,
            9.2,
            5.1,
            0.45,
        ),
        (
            EpnoModelKind::Stage1973Tine,
            EpnoPickupSwitchMode::LowCut,
            EpnoTremoloMode::Off,
            0.38,
            0.30,
            0.20,
            3.0,
            3.5,
            0.20,
        ),
        (
            EpnoModelKind::MarkI1978Bark,
            EpnoPickupSwitchMode::BrightBoost,
            EpnoTremoloMode::HarmonicTremolo,
            0.68,
            0.82,
            0.22,
            5.0,
            4.0,
            0.48,
        ),
        (
            EpnoModelKind::Reed200AClassic,
            EpnoPickupSwitchMode::MidScoop,
            EpnoTremoloMode::MonoBiasTremolo,
            0.76,
            0.48,
            0.35,
            10.5,
            5.8,
            0.62,
        ),
        (
            EpnoModelKind::MarkI1978Bark,
            EpnoPickupSwitchMode::FullPass,
            EpnoTremoloMode::StereoAutoPan,
            0.80,
            0.62,
            0.38,
            12.0,
            6.2,
            0.55,
        ),
        (
            EpnoModelKind::Stage1973Tine,
            EpnoPickupSwitchMode::BrightBoost,
            EpnoTremoloMode::HarmonicTremolo,
            0.60,
            0.68,
            0.30,
            7.5,
            4.6,
            0.60,
        ),
        (
            EpnoModelKind::Reed200AClassic,
            EpnoPickupSwitchMode::FullPass,
            EpnoTremoloMode::MonoBiasTremolo,
            0.66,
            0.42,
            0.34,
            11.4,
            5.0,
            0.52,
        ),
        (
            EpnoModelKind::Stage1973Tine,
            EpnoPickupSwitchMode::FullPass,
            EpnoTremoloMode::StereoAutoPan,
            0.45,
            0.58,
            0.18,
            4.0,
            3.2,
            0.78,
        ),
        (
            EpnoModelKind::Stage1973Tine,
            EpnoPickupSwitchMode::LowCut,
            EpnoTremoloMode::StereoAutoPan,
            0.36,
            0.64,
            0.15,
            2.8,
            1.8,
            0.84,
        ),
        (
            EpnoModelKind::MarkI1978Bark,
            EpnoPickupSwitchMode::FullPass,
            EpnoTremoloMode::HarmonicTremolo,
            0.40,
            0.34,
            0.28,
            6.2,
            2.2,
            0.72,
        ),
        (
            EpnoModelKind::MarkI1978Bark,
            EpnoPickupSwitchMode::BrightBoost,
            EpnoTremoloMode::HarmonicTremolo,
            0.58,
            0.88,
            0.16,
            3.6,
            3.4,
            0.66,
        ),
        (
            EpnoModelKind::ClavinetD6Funk,
            EpnoPickupSwitchMode::FullPass,
            EpnoTremoloMode::Off,
            0.84,
            0.66,
            0.46,
            8.8,
            5.5,
            0.18,
        ),
        (
            EpnoModelKind::ClavinetD6Funk,
            EpnoPickupSwitchMode::MidScoop,
            EpnoTremoloMode::Off,
            0.88,
            0.72,
            0.50,
            9.6,
            6.0,
            0.15,
        ),
        (
            EpnoModelKind::ClavinetD6Funk,
            EpnoPickupSwitchMode::BrightBoost,
            EpnoTremoloMode::MonoBiasTremolo,
            0.94,
            0.78,
            0.52,
            16.5,
            7.2,
            0.42,
        ),
        (
            EpnoModelKind::ClavinetD6Funk,
            EpnoPickupSwitchMode::LowCut,
            EpnoTremoloMode::Off,
            0.82,
            0.54,
            0.44,
            11.0,
            4.8,
            0.10,
        ),
        (
            EpnoModelKind::Reed200AClassic,
            EpnoPickupSwitchMode::FullPass,
            EpnoTremoloMode::MonoBiasTremolo,
            0.74,
            0.50,
            0.36,
            13.8,
            5.6,
            0.48,
        ),
        (
            EpnoModelKind::MarkI1978Bark,
            EpnoPickupSwitchMode::BrightBoost,
            EpnoTremoloMode::StereoAutoPan,
            0.86,
            0.70,
            0.40,
            17.2,
            6.4,
            0.54,
        ),
        (
            EpnoModelKind::Reed200AClassic,
            EpnoPickupSwitchMode::MidScoop,
            EpnoTremoloMode::MonoBiasTremolo,
            0.90,
            0.58,
            0.45,
            19.5,
            6.8,
            0.60,
        ),
        (
            EpnoModelKind::ClavinetD6Funk,
            EpnoPickupSwitchMode::BrightBoost,
            EpnoTremoloMode::HarmonicTremolo,
            0.96,
            0.74,
            0.48,
            22.0,
            8.2,
            0.50,
        ),
        (
            EpnoModelKind::Stage1973Tine,
            EpnoPickupSwitchMode::FullPass,
            EpnoTremoloMode::Off,
            0.50,
            0.46,
            0.14,
            1.5,
            4.0,
            0.12,
        ),
        (
            EpnoModelKind::MarkI1978Bark,
            EpnoPickupSwitchMode::BrightBoost,
            EpnoTremoloMode::StereoAutoPan,
            0.64,
            0.76,
            0.18,
            4.2,
            4.4,
            0.46,
        ),
        (
            EpnoModelKind::Stage1973Tine,
            EpnoPickupSwitchMode::LowCut,
            EpnoTremoloMode::HarmonicTremolo,
            0.48,
            0.66,
            0.20,
            5.4,
            2.8,
            0.80,
        ),
        (
            EpnoModelKind::ClavinetD6Funk,
            EpnoPickupSwitchMode::MidScoop,
            EpnoTremoloMode::StereoAutoPan,
            0.92,
            0.84,
            0.30,
            8.0,
            9.0,
            0.38,
        ),
    ];

    let mut out = [EpnoConsolePresetItem {
        index: 0,
        category_index: 0,
        category_name: COPY_CATEGORY_NAMES[0],
        name: COPY_PRESET_NAMES[0],
        model: EpnoModelKind::Stage1973Tine,
        pickup_switch: EpnoPickupSwitchMode::FullPass,
        tremolo_mode: EpnoTremoloMode::StereoAutoPan,
        hammer_hardness: 0.55,
        bell_mix: 0.42,
        damper_noise: 0.28,
        preamp_drive_db: 6.0,
        tremolo_rate_hz: 4.8,
        tremolo_depth: 0.65,
    }; EPNO_PRESET_COUNT];

    let mut i = 0;
    while i < EPNO_PRESET_COUNT {
        let cat = i / 4;
        let s = specs[i];
        out[i] = EpnoConsolePresetItem {
            index: i,
            category_index: cat,
            category_name: COPY_CATEGORY_NAMES[cat],
            name: COPY_PRESET_NAMES[i],
            model: s.0,
            pickup_switch: s.1,
            tremolo_mode: s.2,
            hammer_hardness: s.3,
            bell_mix: s.4,
            damper_noise: s.5,
            preamp_drive_db: s.6,
            tremolo_rate_hz: s.7,
            tremolo_depth: s.8,
        };
        i += 1;
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct EpnoVoicingSlotState {
    pub model: EpnoModelKind,
    pub active_category: usize,
    pub active_preset_index: usize,
    pub pickup_switch: EpnoPickupSwitchMode,
    pub tremolo_mode: EpnoTremoloMode,
    pub sustain_pedal_down: bool,
    pub hammer_hardness: f32,
    pub bell_mix: f32,
    pub damper_noise: f32,
    pub preamp_drive_db: f32,
    pub tremolo_rate_hz: f32,
    pub tremolo_depth: f32,
}

impl Default for EpnoVoicingSlotState {
    fn default() -> Self {
        Self {
            model: EpnoModelKind::Stage1973Tine,
            active_category: 0,
            active_preset_index: 0,
            pickup_switch: EpnoPickupSwitchMode::FullPass,
            tremolo_mode: EpnoTremoloMode::StereoAutoPan,
            sustain_pedal_down: false,
            hammer_hardness: EpnoKnobId::HammerHardness.default_value(),
            bell_mix: EpnoKnobId::BellMix.default_value(),
            damper_noise: EpnoKnobId::DamperNoise.default_value(),
            preamp_drive_db: EpnoKnobId::PreampDriveDb.default_value(),
            tremolo_rate_hz: EpnoKnobId::TremoloRateHz.default_value(),
            tremolo_depth: EpnoKnobId::TremoloDepth.default_value(),
        }
    }
}

impl EpnoVoicingSlotState {
    #[must_use]
    pub fn from_preset(item: &EpnoConsolePresetItem) -> Self {
        Self {
            model: item.model,
            active_category: item.category_index % EPNO_CATEGORY_COUNT,
            active_preset_index: item.index % EPNO_PRESET_COUNT,
            pickup_switch: item.pickup_switch,
            tremolo_mode: item.tremolo_mode,
            sustain_pedal_down: false,
            hammer_hardness: EpnoKnobId::HammerHardness.clamp(item.hammer_hardness),
            bell_mix: EpnoKnobId::BellMix.clamp(item.bell_mix),
            damper_noise: EpnoKnobId::DamperNoise.clamp(item.damper_noise),
            preamp_drive_db: EpnoKnobId::PreampDriveDb.clamp(item.preamp_drive_db),
            tremolo_rate_hz: EpnoKnobId::TremoloRateHz.clamp(item.tremolo_rate_hz),
            tremolo_depth: EpnoKnobId::TremoloDepth.clamp(item.tremolo_depth),
        }
    }

    #[must_use]
    pub fn knob_value(&self, knob: EpnoKnobId) -> f32 {
        match knob {
            EpnoKnobId::HammerHardness => self.hammer_hardness,
            EpnoKnobId::BellMix => self.bell_mix,
            EpnoKnobId::DamperNoise => self.damper_noise,
            EpnoKnobId::PreampDriveDb => self.preamp_drive_db,
            EpnoKnobId::TremoloRateHz => self.tremolo_rate_hz,
            EpnoKnobId::TremoloDepth => self.tremolo_depth,
        }
    }

    pub fn set_knob_value(&mut self, knob: EpnoKnobId, value: f32) {
        let clamped = knob.clamp(value);
        match knob {
            EpnoKnobId::HammerHardness => self.hammer_hardness = clamped,
            EpnoKnobId::BellMix => self.bell_mix = clamped,
            EpnoKnobId::DamperNoise => self.damper_noise = clamped,
            EpnoKnobId::PreampDriveDb => self.preamp_drive_db = clamped,
            EpnoKnobId::TremoloRateHz => self.tremolo_rate_hz = clamped,
            EpnoKnobId::TremoloDepth => self.tremolo_depth = clamped,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EpnoConsoleState {
    pub theme_id: DawThemeId,
    pub active_slot: EpnoAbSlot,
    pub slot_a: EpnoVoicingSlotState,
    pub slot_b: EpnoVoicingSlotState,
    pub audition_active: bool,
    pub audition_note: u8,
}

impl Default for EpnoConsoleState {
    fn default() -> Self {
        let presets = commercial_epno_presets();
        let slot_a = EpnoVoicingSlotState::from_preset(&presets[0]);
        let slot_b = EpnoVoicingSlotState::from_preset(&presets[5]);
        Self {
            theme_id: DawThemeId::Dark,
            active_slot: EpnoAbSlot::SlotA,
            slot_a,
            slot_b,
            audition_active: false,
            audition_note: 60,
        }
    }
}

impl EpnoConsoleState {
    #[must_use]
    pub fn full_load_showcase(theme_id: DawThemeId) -> Self {
        let presets = commercial_epno_presets();
        let mut slot_a = EpnoVoicingSlotState::from_preset(&presets[1]);
        slot_a.sustain_pedal_down = true;
        slot_a.preamp_drive_db = 6.0;
        slot_a.tremolo_rate_hz = 4.8;
        slot_a.tremolo_depth = 0.65;
        let slot_b = EpnoVoicingSlotState::from_preset(&presets[12]);
        Self {
            theme_id,
            active_slot: EpnoAbSlot::SlotA,
            slot_a,
            slot_b,
            audition_active: true,
            audition_note: 60,
        }
    }

    #[must_use]
    pub fn active(&self) -> &EpnoVoicingSlotState {
        match self.active_slot {
            EpnoAbSlot::SlotA => &self.slot_a,
            EpnoAbSlot::SlotB => &self.slot_b,
        }
    }

    pub fn active_mut(&mut self) -> &mut EpnoVoicingSlotState {
        match self.active_slot {
            EpnoAbSlot::SlotA => &mut self.slot_a,
            EpnoAbSlot::SlotB => &mut self.slot_b,
        }
    }

    #[must_use]
    pub fn filtered_presets(&self) -> Vec<EpnoConsolePresetItem> {
        let cat = self.active().active_category % EPNO_CATEGORY_COUNT;
        commercial_epno_presets()
            .into_iter()
            .filter(|item| item.category_index == cat)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EpnoConsoleIntent {
    SelectModel(EpnoModelKind),
    SelectCategory(usize),
    SelectPreset(usize),
    StepPreset(i32),
    SwitchAbSlot(EpnoAbSlot),
    CopyActiveSlotToOther,
    SelectPickupSwitch(EpnoPickupSwitchMode),
    SelectTremoloMode(EpnoTremoloMode),
    ToggleSustainPedal,
    TriggerAuditionNote(u8),
    SetKnobValue { knob: EpnoKnobId, value: f32 },
    ResetKnob(EpnoKnobId),
}

pub fn apply_epno_console_intent(state: &mut EpnoConsoleState, intent: EpnoConsoleIntent) {
    match intent {
        EpnoConsoleIntent::SelectModel(model) => {
            state.active_mut().model = model;
        }
        EpnoConsoleIntent::SelectCategory(category_idx) => {
            let cat = category_idx % EPNO_CATEGORY_COUNT;
            let first_preset = cat * 4;
            let presets = commercial_epno_presets();
            let keep_sustain = state.active().sustain_pedal_down;
            let mut next = EpnoVoicingSlotState::from_preset(&presets[first_preset]);
            next.sustain_pedal_down = keep_sustain;
            *state.active_mut() = next;
        }
        EpnoConsoleIntent::SelectPreset(preset_idx) => {
            let idx = preset_idx % EPNO_PRESET_COUNT;
            let presets = commercial_epno_presets();
            let keep_sustain = state.active().sustain_pedal_down;
            let mut next = EpnoVoicingSlotState::from_preset(&presets[idx]);
            next.sustain_pedal_down = keep_sustain;
            *state.active_mut() = next;
        }
        EpnoConsoleIntent::StepPreset(delta) => {
            let current = state.active().active_preset_index as i32;
            let count = EPNO_PRESET_COUNT as i32;
            let next_idx = (current + delta).rem_euclid(count) as usize;
            let presets = commercial_epno_presets();
            let keep_sustain = state.active().sustain_pedal_down;
            let mut next = EpnoVoicingSlotState::from_preset(&presets[next_idx]);
            next.sustain_pedal_down = keep_sustain;
            *state.active_mut() = next;
        }
        EpnoConsoleIntent::SwitchAbSlot(slot) => {
            state.active_slot = slot;
        }
        EpnoConsoleIntent::CopyActiveSlotToOther => match state.active_slot {
            EpnoAbSlot::SlotA => {
                state.slot_b = state.slot_a.clone();
            }
            EpnoAbSlot::SlotB => {
                state.slot_a = state.slot_b.clone();
            }
        },
        EpnoConsoleIntent::SelectPickupSwitch(mode) => {
            state.active_mut().pickup_switch = mode;
        }
        EpnoConsoleIntent::SelectTremoloMode(mode) => {
            state.active_mut().tremolo_mode = mode;
        }
        EpnoConsoleIntent::ToggleSustainPedal => {
            let current = state.active().sustain_pedal_down;
            state.active_mut().sustain_pedal_down = !current;
        }
        EpnoConsoleIntent::TriggerAuditionNote(note) => {
            state.audition_note = note.clamp(21, 108);
            state.audition_active = !state.audition_active;
        }
        EpnoConsoleIntent::SetKnobValue { knob, value } => {
            state.active_mut().set_knob_value(knob, value);
        }
        EpnoConsoleIntent::ResetKnob(knob) => {
            state
                .active_mut()
                .set_knob_value(knob, knob.default_value());
        }
    }
}

#[must_use]
pub fn knob_drag_intent(
    state: &EpnoConsoleState,
    knob: EpnoKnobId,
    delta_y_px: f32,
) -> EpnoConsoleIntent {
    let sensitivity = 180.0_f32;
    let current_norm = knob.normalize(state.active().knob_value(knob));
    let delta_norm = if delta_y_px.is_finite() {
        -delta_y_px / sensitivity
    } else {
        0.0
    };
    let next_norm = (current_norm + delta_norm).clamp(0.0, 1.0);
    EpnoConsoleIntent::SetKnobValue {
        knob,
        value: knob.from_normalized(next_norm),
    }
}

#[must_use]
pub const fn knob_double_click_reset_intent(knob: EpnoKnobId) -> EpnoConsoleIntent {
    EpnoConsoleIntent::ResetKnob(knob)
}

#[must_use]
pub fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EpnoConsoleLayout {
    pub root_rect: Rect,
    pub top_panel_rect: Rect,
    pub title_rect: Rect,
    pub model_btns: [Rect; EPNO_MODEL_COUNT],
    pub theme_badge_rect: Rect,
    pub category_pills: [Rect; EPNO_CATEGORY_COUNT],
    pub prev_preset_btn: Rect,
    pub preset_lcd_rect: Rect,
    pub next_preset_btn: Rect,
    pub slot_a_btn: Rect,
    pub slot_b_btn: Rect,
    pub copy_slot_btn: Rect,
    pub mid_panel_rect: Rect,
    pub pickup_label_rect: Rect,
    pub pickup_btns: [Rect; EPNO_PICKUP_SWITCH_COUNT],
    pub tremolo_label_rect: Rect,
    pub tremolo_btns: [Rect; EPNO_TREMOLO_MODE_COUNT],
    pub sustain_btn: Rect,
    pub audition_btn: Rect,
    pub knob_panel_rect: Rect,
    pub knob_cards: [Rect; EPNO_KNOB_COUNT],
    pub knob_dial_rects: [Rect; EPNO_KNOB_COUNT],
}

impl EpnoConsoleLayout {
    #[must_use]
    pub fn compute(size: Vec2) -> Self {
        let w = if size.x.is_finite() {
            size.x.max(960.0)
        } else {
            1280.0
        };
        let h = if size.y.is_finite() {
            size.y.max(360.0)
        } else {
            440.0
        };
        let root_rect = Rect::new(0.0, 0.0, w, h);

        let pad = 10.0_f32;
        let gap = 8.0_f32;
        let inner_w = w - pad * 2.0;

        let top_h = (h * 0.26).clamp(92.0, 114.0);
        let mid_h = (h * 0.16).clamp(56.0, 72.0);
        let knob_y = pad + top_h + gap + mid_h + gap;
        let knob_h = (h - knob_y - pad).max(168.0);

        let top_panel_rect = Rect::new(pad, pad, inner_w, top_h);
        let mid_panel_rect = Rect::new(pad, pad + top_h + gap, inner_w, mid_h);
        let knob_panel_rect = Rect::new(pad, knob_y, inner_w, knob_h);

        let tp_pad = 8.0_f32;
        let row_gap = 6.0_f32;
        let row_h = ((top_h - tp_pad * 2.0 - row_gap) * 0.5).max(30.0);
        let r1_y = top_panel_rect.origin.y + tp_pad;
        let r2_y = r1_y + row_h + row_gap;
        let tx0 = top_panel_rect.origin.x + tp_pad;
        let tw = top_panel_rect.size.x - tp_pad * 2.0;

        let title_w = (tw * 0.15).clamp(132.0, 176.0);
        let theme_w = 68.0_f32;
        let title_rect = Rect::new(tx0, r1_y, title_w, row_h);
        let theme_badge_rect = Rect::new(tx0 + tw - theme_w, r1_y, theme_w, row_h);

        let models_x0 = tx0 + title_w + 8.0;
        let models_avail = (theme_badge_rect.origin.x - models_x0 - 8.0).max(200.0);
        let model_gap = 6.0_f32;
        let model_w = (models_avail - model_gap * (EPNO_MODEL_COUNT as f32 - 1.0))
            / (EPNO_MODEL_COUNT as f32);
        let mut model_btns = [Rect::ZERO; EPNO_MODEL_COUNT];
        for (i, slot) in model_btns.iter_mut().enumerate() {
            *slot = Rect::new(
                models_x0 + (i as f32) * (model_w + model_gap),
                r1_y,
                model_w,
                row_h,
            );
        }

        let cat_gap = 4.0_f32;
        let cat_group_w = (tw * 0.42).clamp(360.0, 500.0);
        let cat_w = (cat_group_w - cat_gap * (EPNO_CATEGORY_COUNT as f32 - 1.0))
            / (EPNO_CATEGORY_COUNT as f32);
        let mut category_pills = [Rect::ZERO; EPNO_CATEGORY_COUNT];
        for (i, slot) in category_pills.iter_mut().enumerate() {
            *slot = Rect::new(tx0 + (i as f32) * (cat_w + cat_gap), r2_y, cat_w, row_h);
        }

        let ab_copy_w = 78.0_f32;
        let ab_slot_w = 54.0_f32;
        let ab_gap = 4.0_f32;
        let copy_slot_btn = Rect::new(tx0 + tw - ab_copy_w, r2_y, ab_copy_w, row_h);
        let slot_b_btn = Rect::new(
            copy_slot_btn.origin.x - ab_gap - ab_slot_w,
            r2_y,
            ab_slot_w,
            row_h,
        );
        let slot_a_btn = Rect::new(
            slot_b_btn.origin.x - ab_gap - ab_slot_w,
            r2_y,
            ab_slot_w,
            row_h,
        );

        let nav_x0 = tx0 + cat_group_w + 8.0;
        let nav_right = slot_a_btn.origin.x - 8.0;
        let step_w = 52.0_f32;
        let prev_preset_btn = Rect::new(nav_x0, r2_y, step_w, row_h);
        let next_preset_btn = Rect::new(nav_right - step_w, r2_y, step_w, row_h);
        let lcd_x0 = prev_preset_btn.origin.x + step_w + 4.0;
        let lcd_w = (next_preset_btn.origin.x - 4.0 - lcd_x0).max(80.0);
        let preset_lcd_rect = Rect::new(lcd_x0, r2_y, lcd_w, row_h);

        let mp_pad = 8.0_f32;
        let m_h = (mid_h - mp_pad * 2.0).max(32.0);
        let m_y = mid_panel_rect.origin.y + mp_pad;
        let mx0 = mid_panel_rect.origin.x + mp_pad;
        let mw = mid_panel_rect.size.x - mp_pad * 2.0;

        let lbl_w = 60.0_f32;
        let m_gap = 5.0_f32;
        let pickup_label_rect = Rect::new(mx0, m_y, lbl_w, m_h);

        let sustain_w = (mw * 0.12).clamp(112.0, 146.0);
        let audition_w = (mw * 0.09).clamp(84.0, 112.0);
        let audition_btn = Rect::new(mx0 + mw - audition_w, m_y, audition_w, m_h);
        let sustain_btn = Rect::new(
            audition_btn.origin.x - m_gap - sustain_w,
            m_y,
            sustain_w,
            m_h,
        );

        let switches_start = mx0 + lbl_w + m_gap;
        let switches_end = sustain_btn.origin.x - 10.0;
        let switches_total = (switches_end - switches_start).max(360.0);
        let pickup_group_w = (switches_total - lbl_w - 16.0) * 0.42;
        let tremolo_group_w = (switches_total - lbl_w - 16.0) * 0.58;

        let pickup_btn_w = (pickup_group_w - m_gap * (EPNO_PICKUP_SWITCH_COUNT as f32 - 1.0))
            / (EPNO_PICKUP_SWITCH_COUNT as f32);
        let mut pickup_btns = [Rect::ZERO; EPNO_PICKUP_SWITCH_COUNT];
        for (i, slot) in pickup_btns.iter_mut().enumerate() {
            *slot = Rect::new(
                switches_start + (i as f32) * (pickup_btn_w + m_gap),
                m_y,
                pickup_btn_w,
                m_h,
            );
        }

        let tremolo_lbl_x = switches_start + pickup_group_w + 10.0;
        let tremolo_label_rect = Rect::new(tremolo_lbl_x, m_y, lbl_w, m_h);
        let tremolo_x0 = tremolo_lbl_x + lbl_w + m_gap;
        let tremolo_btn_w = (tremolo_group_w - m_gap * (EPNO_TREMOLO_MODE_COUNT as f32 - 1.0))
            / (EPNO_TREMOLO_MODE_COUNT as f32);
        let mut tremolo_btns = [Rect::ZERO; EPNO_TREMOLO_MODE_COUNT];
        for (i, slot) in tremolo_btns.iter_mut().enumerate() {
            *slot = Rect::new(
                tremolo_x0 + (i as f32) * (tremolo_btn_w + m_gap),
                m_y,
                tremolo_btn_w,
                m_h,
            );
        }

        let kp_pad = 10.0_f32;
        let card_gap = 10.0_f32;
        let kw = knob_panel_rect.size.x - kp_pad * 2.0;
        let kh = (knob_panel_rect.size.y - kp_pad * 2.0).max(120.0);
        let card_w = (kw - card_gap * (EPNO_KNOB_COUNT as f32 - 1.0)) / (EPNO_KNOB_COUNT as f32);
        let mut knob_cards = [Rect::ZERO; EPNO_KNOB_COUNT];
        let mut knob_dial_rects = [Rect::ZERO; EPNO_KNOB_COUNT];
        for i in 0..EPNO_KNOB_COUNT {
            let cx = knob_panel_rect.origin.x + kp_pad + (i as f32) * (card_w + card_gap);
            let cy = knob_panel_rect.origin.y + kp_pad;
            let card = Rect::new(cx, cy, card_w, kh);
            knob_cards[i] = card;

            let title_reserve = 26.0_f32;
            let lcd_reserve = 32.0_f32;
            let dial_h = (kh - title_reserve - lcd_reserve).max(48.0);
            let dial_w = (card_w - 16.0).max(48.0);
            knob_dial_rects[i] = Rect::new(cx + 8.0, cy + title_reserve, dial_w, dial_h);
        }

        Self {
            root_rect,
            top_panel_rect,
            title_rect,
            model_btns,
            theme_badge_rect,
            category_pills,
            prev_preset_btn,
            preset_lcd_rect,
            next_preset_btn,
            slot_a_btn,
            slot_b_btn,
            copy_slot_btn,
            mid_panel_rect,
            pickup_label_rect,
            pickup_btns,
            tremolo_label_rect,
            tremolo_btns,
            sustain_btn,
            audition_btn,
            knob_panel_rect,
            knob_cards,
            knob_dial_rects,
        }
    }
}
