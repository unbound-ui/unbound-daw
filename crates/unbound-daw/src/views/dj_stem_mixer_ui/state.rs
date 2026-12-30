use std::f32::consts::FRAC_PI_2;

use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::DawThemeId;

pub const DJ_DECK_COUNT: usize = 4;
pub const DJ_STEM_COUNT: usize = 4;
pub const DJ_PAD_COUNT: usize = 8;
pub const DJ_FX_KIND_COUNT: usize = 5;
pub const DJ_FX_DIV_COUNT: usize = 6;

pub const DJ_STEM_MIXER_MAX_PRIMITIVES: usize = 1050;
pub const DJ_TURNTABLE_DECK_BUDGET_PRIMITIVES: usize = 1300;
pub const DJ_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeckSlot {
    A,
    B,
    C,
    D,
}

impl DeckSlot {
    pub const ALL: [Self; DJ_DECK_COUNT] = [Self::A, Self::B, Self::C, Self::D];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::A => 0,
            Self::B => 1,
            Self::C => 2,
            Self::D => 3,
        }
    }

    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::A,
            1 => Self::B,
            2 => Self::C,
            _ => Self::D,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemKind {
    Drums,
    Bass,
    Vocals,
    Other,
}

impl StemKind {
    pub const ALL: [Self; DJ_STEM_COUNT] = [Self::Drums, Self::Bass, Self::Vocals, Self::Other];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Drums => 0,
            Self::Bass => 1,
            Self::Vocals => 2,
            Self::Other => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfaderAssign {
    SideA,
    Thru,
    SideB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfaderCurve {
    Linear,
    ConstantPower,
    FastCutScratch,
    CenterDip,
}

impl CrossfaderCurve {
    pub const ALL: [Self; 4] = [
        Self::Linear,
        Self::ConstantPower,
        Self::FastCutScratch,
        Self::CenterDip,
    ];

    #[must_use]
    pub fn evaluate_gains(self, position: f32) -> (f32, f32) {
        let x = if position.is_finite() {
            position.clamp(0.0, 1.0)
        } else {
            0.5
        };
        match self {
            Self::Linear => (1.0 - x, x),
            Self::ConstantPower => ((x * FRAC_PI_2).cos(), (x * FRAC_PI_2).sin()),
            Self::FastCutScratch => {
                let gain_a = if x >= 0.95 {
                    ((1.0 - x) / 0.05).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let gain_b = if x <= 0.05 {
                    (x / 0.05).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                (gain_a, gain_b)
            }
            Self::CenterDip => {
                let base_a = (1.0 - x).powf(1.45);
                let base_b = x.powf(1.45);
                (base_a.clamp(0.0, 1.0), base_b.clamp(0.0, 1.0))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadBankMode {
    HotCue,
    LoopRoll,
    BeatJump,
    StemFx,
}

impl PadBankMode {
    pub const ALL: [Self; 4] = [Self::HotCue, Self::LoopRoll, Self::BeatJump, Self::StemFx];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::HotCue => 0,
            Self::LoopRoll => 1,
            Self::BeatJump => 2,
            Self::StemFx => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatFxKind {
    BeatEcho,
    BeatRoll,
    StutterGate,
    SyncFlanger,
    WashReverb,
}

impl BeatFxKind {
    pub const ALL: [Self; DJ_FX_KIND_COUNT] = [
        Self::BeatEcho,
        Self::BeatRoll,
        Self::StutterGate,
        Self::SyncFlanger,
        Self::WashReverb,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::BeatEcho => 0,
            Self::BeatRoll => 1,
            Self::StutterGate => 2,
            Self::SyncFlanger => 3,
            Self::WashReverb => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionStyle {
    BassSwap,
    EchoOut,
    StemAcapellaDrop,
    FilterSweep,
}

impl TransitionStyle {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::BassSwap => Self::EchoOut,
            Self::EchoOut => Self::StemAcapellaDrop,
            Self::StemAcapellaDrop => Self::FilterSweep,
            Self::FilterSweep => Self::BassSwap,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqBand {
    High,
    Mid,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StemChannelVm {
    pub kind: StemKind,
    pub gain: f32,
    pub killed: bool,
    pub fx_send: bool,
    pub level: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeckMixerChannelVm {
    pub slot: DeckSlot,
    pub key_badge: String,
    pub bpm_milli: u32,
    pub trim_db: f32,
    pub eq_high: f32,
    pub eq_mid: f32,
    pub eq_low: f32,
    pub kill_high: bool,
    pub kill_mid: bool,
    pub kill_low: bool,
    pub color_filter: f32,
    pub fader: f32,
    pub vu_left: f32,
    pub vu_right: f32,
    pub crossfader_assign: CrossfaderAssign,
    pub pfl_cue: bool,
    pub stems: [StemChannelVm; DJ_STEM_COUNT],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerformancePadVm {
    pub index: usize,
    pub assigned: bool,
    pub active: bool,
    pub color_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatFxBarVm {
    pub kind: BeatFxKind,
    pub division_index: usize,
    pub wet_depth: f32,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DjStemMixerState {
    pub theme_id: DawThemeId,
    pub master_bpm_milli: u32,
    pub master_key_badge: String,
    pub focused_deck: DeckSlot,
    pub channels: [DeckMixerChannelVm; DJ_DECK_COUNT],
    pub crossfader_position: f32,
    pub crossfader_curve: CrossfaderCurve,
    pub cue_master_mix: f32,
    pub master_peak_l: f32,
    pub master_peak_r: f32,
    pub pad_mode: PadBankMode,
    pub pads: [PerformancePadVm; DJ_PAD_COUNT],
    pub beat_fx: BeatFxBarVm,
    pub transition_style: TransitionStyle,
    pub transition_active: bool,
}

impl DjStemMixerState {
    #[must_use]
    pub fn default_idle(theme_id: DawThemeId) -> Self {
        let make_stems = || {
            [
                StemChannelVm {
                    kind: StemKind::Drums,
                    gain: 1.0,
                    killed: false,
                    fx_send: false,
                    level: 0.08,
                },
                StemChannelVm {
                    kind: StemKind::Bass,
                    gain: 1.0,
                    killed: false,
                    fx_send: false,
                    level: 0.06,
                },
                StemChannelVm {
                    kind: StemKind::Vocals,
                    gain: 1.0,
                    killed: false,
                    fx_send: false,
                    level: 0.04,
                },
                StemChannelVm {
                    kind: StemKind::Other,
                    gain: 1.0,
                    killed: false,
                    fx_send: false,
                    level: 0.05,
                },
            ]
        };

        let channels = [
            DeckMixerChannelVm {
                slot: DeckSlot::A,
                key_badge: String::from("8A"),
                bpm_milli: 124_000,
                trim_db: 0.0,
                eq_high: 0.5,
                eq_mid: 0.5,
                eq_low: 0.5,
                kill_high: false,
                kill_mid: false,
                kill_low: false,
                color_filter: 0.0,
                fader: 0.8,
                vu_left: 0.12,
                vu_right: 0.11,
                crossfader_assign: CrossfaderAssign::SideA,
                pfl_cue: false,
                stems: make_stems(),
            },
            DeckMixerChannelVm {
                slot: DeckSlot::B,
                key_badge: String::from("8A"),
                bpm_milli: 124_000,
                trim_db: 0.0,
                eq_high: 0.5,
                eq_mid: 0.5,
                eq_low: 0.5,
                kill_high: false,
                kill_mid: false,
                kill_low: false,
                color_filter: 0.0,
                fader: 0.8,
                vu_left: 0.10,
                vu_right: 0.10,
                crossfader_assign: CrossfaderAssign::SideB,
                pfl_cue: false,
                stems: make_stems(),
            },
            DeckMixerChannelVm {
                slot: DeckSlot::C,
                key_badge: String::from("9A"),
                bpm_milli: 124_000,
                trim_db: 0.0,
                eq_high: 0.5,
                eq_mid: 0.5,
                eq_low: 0.5,
                kill_high: false,
                kill_mid: false,
                kill_low: false,
                color_filter: 0.0,
                fader: 0.5,
                vu_left: 0.04,
                vu_right: 0.04,
                crossfader_assign: CrossfaderAssign::Thru,
                pfl_cue: false,
                stems: make_stems(),
            },
            DeckMixerChannelVm {
                slot: DeckSlot::D,
                key_badge: String::from("7A"),
                bpm_milli: 124_000,
                trim_db: 0.0,
                eq_high: 0.5,
                eq_mid: 0.5,
                eq_low: 0.5,
                kill_high: false,
                kill_mid: false,
                kill_low: false,
                color_filter: 0.0,
                fader: 0.5,
                vu_left: 0.04,
                vu_right: 0.04,
                crossfader_assign: CrossfaderAssign::Thru,
                pfl_cue: false,
                stems: make_stems(),
            },
        ];

        let pads = core::array::from_fn(|idx| PerformancePadVm {
            index: idx,
            assigned: idx < 4,
            active: false,
            color_index: idx,
        });

        Self {
            theme_id,
            master_bpm_milli: 124_000,
            master_key_badge: String::from("8A"),
            focused_deck: DeckSlot::A,
            channels,
            crossfader_position: 0.5,
            crossfader_curve: CrossfaderCurve::ConstantPower,
            cue_master_mix: 0.5,
            master_peak_l: 0.14,
            master_peak_r: 0.13,
            pad_mode: PadBankMode::HotCue,
            pads,
            beat_fx: BeatFxBarVm {
                kind: BeatFxKind::BeatEcho,
                division_index: 2,
                wet_depth: 0.35,
                active: false,
            },
            transition_style: TransitionStyle::BassSwap,
            transition_active: false,
        }
    }

    #[must_use]
    pub fn live_performance_showcase(theme_id: DawThemeId) -> Self {
        let channels = [
            DeckMixerChannelVm {
                slot: DeckSlot::A,
                key_badge: String::from("8A"),
                bpm_milli: 126_000,
                trim_db: 1.2,
                eq_high: 0.62,
                eq_mid: 0.54,
                eq_low: 0.72,
                kill_high: false,
                kill_mid: false,
                kill_low: false,
                color_filter: 0.12,
                fader: 0.88,
                vu_left: 0.82,
                vu_right: 0.78,
                crossfader_assign: CrossfaderAssign::SideA,
                pfl_cue: false,
                stems: [
                    StemChannelVm {
                        kind: StemKind::Drums,
                        gain: 0.95,
                        killed: false,
                        fx_send: false,
                        level: 0.86,
                    },
                    StemChannelVm {
                        kind: StemKind::Bass,
                        gain: 0.84,
                        killed: false,
                        fx_send: false,
                        level: 0.74,
                    },
                    StemChannelVm {
                        kind: StemKind::Vocals,
                        gain: 0.90,
                        killed: false,
                        fx_send: true,
                        level: 0.68,
                    },
                    StemChannelVm {
                        kind: StemKind::Other,
                        gain: 0.62,
                        killed: false,
                        fx_send: true,
                        level: 0.52,
                    },
                ],
            },
            DeckMixerChannelVm {
                slot: DeckSlot::B,
                key_badge: String::from("8B"),
                bpm_milli: 126_000,
                trim_db: 0.5,
                eq_high: 0.58,
                eq_mid: 0.66,
                eq_low: 0.18,
                kill_high: false,
                kill_mid: false,
                kill_low: true,
                color_filter: 0.34,
                fader: 0.76,
                vu_left: 0.68,
                vu_right: 0.71,
                crossfader_assign: CrossfaderAssign::SideB,
                pfl_cue: true,
                stems: [
                    StemChannelVm {
                        kind: StemKind::Drums,
                        gain: 0.40,
                        killed: true,
                        fx_send: false,
                        level: 0.12,
                    },
                    StemChannelVm {
                        kind: StemKind::Bass,
                        gain: 0.0,
                        killed: true,
                        fx_send: false,
                        level: 0.04,
                    },
                    StemChannelVm {
                        kind: StemKind::Vocals,
                        gain: 1.0,
                        killed: false,
                        fx_send: true,
                        level: 0.81,
                    },
                    StemChannelVm {
                        kind: StemKind::Other,
                        gain: 0.78,
                        killed: false,
                        fx_send: false,
                        level: 0.64,
                    },
                ],
            },
            DeckMixerChannelVm {
                slot: DeckSlot::C,
                key_badge: String::from("9A"),
                bpm_milli: 126_000,
                trim_db: -1.5,
                eq_high: 0.45,
                eq_mid: 0.52,
                eq_low: 0.32,
                kill_high: false,
                kill_mid: true,
                kill_low: false,
                color_filter: -0.28,
                fader: 0.54,
                vu_left: 0.46,
                vu_right: 0.43,
                crossfader_assign: CrossfaderAssign::Thru,
                pfl_cue: false,
                stems: [
                    StemChannelVm {
                        kind: StemKind::Drums,
                        gain: 0.85,
                        killed: false,
                        fx_send: true,
                        level: 0.58,
                    },
                    StemChannelVm {
                        kind: StemKind::Bass,
                        gain: 0.35,
                        killed: false,
                        fx_send: false,
                        level: 0.28,
                    },
                    StemChannelVm {
                        kind: StemKind::Vocals,
                        gain: 0.0,
                        killed: true,
                        fx_send: false,
                        level: 0.0,
                    },
                    StemChannelVm {
                        kind: StemKind::Other,
                        gain: 0.70,
                        killed: false,
                        fx_send: false,
                        level: 0.44,
                    },
                ],
            },
            DeckMixerChannelVm {
                slot: DeckSlot::D,
                key_badge: String::from("7A"),
                bpm_milli: 126_000,
                trim_db: -0.8,
                eq_high: 0.70,
                eq_mid: 0.48,
                eq_low: 0.42,
                kill_high: false,
                kill_mid: false,
                kill_low: false,
                color_filter: -0.45,
                fader: 0.62,
                vu_left: 0.54,
                vu_right: 0.58,
                crossfader_assign: CrossfaderAssign::SideB,
                pfl_cue: true,
                stems: [
                    StemChannelVm {
                        kind: StemKind::Drums,
                        gain: 0.72,
                        killed: false,
                        fx_send: false,
                        level: 0.51,
                    },
                    StemChannelVm {
                        kind: StemKind::Bass,
                        gain: 0.65,
                        killed: false,
                        fx_send: false,
                        level: 0.47,
                    },
                    StemChannelVm {
                        kind: StemKind::Vocals,
                        gain: 0.50,
                        killed: false,
                        fx_send: false,
                        level: 0.33,
                    },
                    StemChannelVm {
                        kind: StemKind::Other,
                        gain: 0.88,
                        killed: false,
                        fx_send: true,
                        level: 0.69,
                    },
                ],
            },
        ];

        let pads = core::array::from_fn(|idx| PerformancePadVm {
            index: idx,
            assigned: true,
            active: idx == 1 || idx == 3,
            color_index: idx,
        });

        Self {
            theme_id,
            master_bpm_milli: 126_000,
            master_key_badge: String::from("8A"),
            focused_deck: DeckSlot::A,
            channels,
            crossfader_position: 0.42,
            crossfader_curve: CrossfaderCurve::ConstantPower,
            cue_master_mix: 0.45,
            master_peak_l: 0.86,
            master_peak_r: 0.83,
            pad_mode: PadBankMode::HotCue,
            pads,
            beat_fx: BeatFxBarVm {
                kind: BeatFxKind::BeatEcho,
                division_index: 2,
                wet_depth: 0.62,
                active: true,
            },
            transition_style: TransitionStyle::BassSwap,
            transition_active: false,
        }
    }

    #[must_use]
    pub fn full_load_stress_showcase(theme_id: DawThemeId) -> Self {
        let mut state = Self::live_performance_showcase(theme_id);
        state.transition_active = true;
        state.crossfader_curve = CrossfaderCurve::FastCutScratch;
        state.crossfader_position = 0.5;
        state.master_peak_l = 0.96;
        state.master_peak_r = 0.94;
        for ch in &mut state.channels {
            ch.vu_left = 0.95;
            ch.vu_right = 0.92;
            ch.pfl_cue = true;
            ch.kill_high = true;
            ch.kill_mid = true;
            ch.kill_low = true;
            for stem in &mut ch.stems {
                stem.fx_send = true;
                stem.level = 0.93;
            }
        }
        for pad in &mut state.pads {
            pad.assigned = true;
            pad.active = true;
        }
        state
    }

    #[must_use]
    pub const fn focused_channel(&self) -> &DeckMixerChannelVm {
        &self.channels[self.focused_deck.index()]
    }

    pub const fn focused_channel_mut(&mut self) -> &mut DeckMixerChannelVm {
        &mut self.channels[self.focused_deck.index()]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DjStemMixerUiAction {
    FocusDeck(DeckSlot),
    ToggleEqKill {
        deck: DeckSlot,
        band: EqBand,
    },
    SetChannelFader {
        deck: DeckSlot,
        value: f32,
    },
    SetCrossfaderAssign {
        deck: DeckSlot,
        assign: CrossfaderAssign,
    },
    TogglePflCue(DeckSlot),
    SetCrossfaderPosition(f32),
    SetCrossfaderCurve(CrossfaderCurve),
    SetStemGain {
        stem_index: usize,
        value: f32,
    },
    ToggleStemKill(usize),
    ToggleStemFxSend(usize),
    SelectPadMode(PadBankMode),
    TriggerPad(usize),
    SelectBeatFxKind(BeatFxKind),
    SelectBeatFxDivision(usize),
    SetBeatFxWet(f32),
    ToggleBeatFxActive,
    SetCueMasterMix(f32),
    TriggerAutoTransition,
    CycleTransitionStyle,
}

pub fn apply_dj_stem_mixer_action(state: &mut DjStemMixerState, action: &DjStemMixerUiAction) {
    match *action {
        DjStemMixerUiAction::FocusDeck(slot) => {
            state.focused_deck = slot;
        }
        DjStemMixerUiAction::ToggleEqKill { deck, band } => {
            let ch = &mut state.channels[deck.index()];
            match band {
                EqBand::High => ch.kill_high = !ch.kill_high,
                EqBand::Mid => ch.kill_mid = !ch.kill_mid,
                EqBand::Low => ch.kill_low = !ch.kill_low,
            }
        }
        DjStemMixerUiAction::SetChannelFader { deck, value } => {
            if value.is_finite() {
                state.channels[deck.index()].fader = value.clamp(0.0, 1.0);
            }
        }
        DjStemMixerUiAction::SetCrossfaderAssign { deck, assign } => {
            state.channels[deck.index()].crossfader_assign = assign;
        }
        DjStemMixerUiAction::TogglePflCue(deck) => {
            let ch = &mut state.channels[deck.index()];
            ch.pfl_cue = !ch.pfl_cue;
        }
        DjStemMixerUiAction::SetCrossfaderPosition(pos) => {
            if pos.is_finite() {
                state.crossfader_position = pos.clamp(0.0, 1.0);
            }
        }
        DjStemMixerUiAction::SetCrossfaderCurve(curve) => {
            state.crossfader_curve = curve;
        }
        DjStemMixerUiAction::SetStemGain { stem_index, value } => {
            if stem_index < DJ_STEM_COUNT && value.is_finite() {
                state.focused_channel_mut().stems[stem_index].gain = value.clamp(0.0, 1.0);
            }
        }
        DjStemMixerUiAction::ToggleStemKill(stem_index) => {
            if stem_index < DJ_STEM_COUNT {
                let stem = &mut state.focused_channel_mut().stems[stem_index];
                stem.killed = !stem.killed;
            }
        }
        DjStemMixerUiAction::ToggleStemFxSend(stem_index) => {
            if stem_index < DJ_STEM_COUNT {
                let stem = &mut state.focused_channel_mut().stems[stem_index];
                stem.fx_send = !stem.fx_send;
            }
        }
        DjStemMixerUiAction::SelectPadMode(mode) => {
            state.pad_mode = mode;
        }
        DjStemMixerUiAction::TriggerPad(pad_index) => {
            if pad_index < DJ_PAD_COUNT {
                let pad = &mut state.pads[pad_index];
                pad.assigned = true;
                pad.active = !pad.active;
            }
        }
        DjStemMixerUiAction::SelectBeatFxKind(kind) => {
            state.beat_fx.kind = kind;
        }
        DjStemMixerUiAction::SelectBeatFxDivision(div_index) => {
            if div_index < DJ_FX_DIV_COUNT {
                state.beat_fx.division_index = div_index;
            }
        }
        DjStemMixerUiAction::SetBeatFxWet(wet) => {
            if wet.is_finite() {
                state.beat_fx.wet_depth = wet.clamp(0.0, 1.0);
            }
        }
        DjStemMixerUiAction::ToggleBeatFxActive => {
            state.beat_fx.active = !state.beat_fx.active;
        }
        DjStemMixerUiAction::SetCueMasterMix(mix) => {
            if mix.is_finite() {
                state.cue_master_mix = mix.clamp(0.0, 1.0);
            }
        }
        DjStemMixerUiAction::TriggerAutoTransition => {
            state.transition_active = !state.transition_active;
        }
        DjStemMixerUiAction::CycleTransitionStyle => {
            state.transition_style = state.transition_style.next();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DjStemMixerRenderStats {
    pub header_primitives: usize,
    pub mixer_channels_primitives: usize,
    pub crossfader_primitives: usize,
    pub stem_isolator_primitives: usize,
    pub beat_fx_primitives: usize,
    pub pads_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelStripLayout {
    pub outer: Rect,
    pub header_rect: Rect,
    pub trim_knob_center: Vec2,
    pub eq_knob_centers: [Vec2; 3],
    pub eq_kill_rects: [Rect; 3],
    pub filter_knob_center: Vec2,
    pub fader_rail: Rect,
    pub vu_l_rail: Rect,
    pub vu_r_rail: Rect,
    pub assign_rects: [Rect; 3],
    pub pfl_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StemStripLayout {
    pub outer: Rect,
    pub fader_rail: Rect,
    pub meter_rail: Rect,
    pub kill_rect: Rect,
    pub fx_send_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DjStemMixerLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub cue_mix_bar_rect: Rect,
    pub transition_btn_rect: Rect,
    pub mixer_panel_rect: Rect,
    pub channel_strips: [ChannelStripLayout; DJ_DECK_COUNT],
    pub crossfader_panel_rect: Rect,
    pub crossfader_rail_rect: Rect,
    pub curve_btn_rects: [Rect; 4],
    pub stem_panel_rect: Rect,
    pub stem_deck_tab_rects: [Rect; DJ_DECK_COUNT],
    pub stem_strips: [StemStripLayout; DJ_STEM_COUNT],
    pub beat_fx_panel_rect: Rect,
    pub fx_toggle_rect: Rect,
    pub fx_kind_rects: [Rect; DJ_FX_KIND_COUNT],
    pub fx_div_rects: [Rect; DJ_FX_DIV_COUNT],
    pub fx_wet_rail_rect: Rect,
    pub pads_panel_rect: Rect,
    pub pad_mode_rects: [Rect; 4],
    pub pad_rects: [Rect; DJ_PAD_COUNT],
}

impl DjStemMixerLayout {
    #[must_use]
    pub fn compute(viewport: Vec2) -> Self {
        let width = viewport.x.max(960.0);
        let height = viewport.y.max(660.0);
        let pad = 12.0;
        let gap = 10.0;
        let header_h = 54.0;

        let root_rect = Rect::new(0.0, 0.0, width, height);
        let header_rect = Rect::new(pad, pad, width - pad * 2.0, header_h);

        let trans_w = 156.0;
        let trans_h = 30.0;
        let transition_btn_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - trans_w - 10.0,
            header_rect.origin.y + (header_h - trans_h) * 0.5,
            trans_w,
            trans_h,
        );
        let cue_w = 150.0;
        let cue_h = 12.0;
        let cue_mix_bar_rect = Rect::new(
            transition_btn_rect.origin.x - cue_w - 18.0,
            header_rect.origin.y + 30.0,
            cue_w,
            cue_h,
        );

        let body_y = header_rect.origin.y + header_rect.size.y + gap;
        let body_h = height - body_y - pad;
        let inner_w = width - pad * 2.0;
        let left_w = ((inner_w - gap) * 0.54).floor();
        let right_x = pad + left_w + gap;
        let right_w = inner_w - left_w - gap;

        let xfader_h = 136.0;
        let mixer_h = (body_h - xfader_h - gap).max(380.0);
        let mixer_panel_rect = Rect::new(pad, body_y, left_w, mixer_h);
        let crossfader_panel_rect = Rect::new(pad, body_y + mixer_h + gap, left_w, xfader_h);

        let strip_pad = 10.0;
        let strip_gap = 8.0;
        let strip_top = mixer_panel_rect.origin.y + 30.0;
        let strip_h = (mixer_panel_rect.size.y - 38.0).max(320.0);
        let strip_w = ((left_w - strip_pad * 2.0 - strip_gap * 3.0) / 4.0).floor();

        let channel_strips = core::array::from_fn(|i| {
            let sx = mixer_panel_rect.origin.x + strip_pad + (i as f32) * (strip_w + strip_gap);
            let outer = Rect::new(sx, strip_top, strip_w, strip_h);
            let header_r = Rect::new(sx + 4.0, strip_top + 6.0, strip_w - 8.0, 32.0);
            let cx = sx + strip_w * 0.5;
            let trim_y = strip_top + 58.0;

            let eq_start_y = strip_top + 96.0;
            let eq_step_y = 38.0;
            let eq_knob_x = sx + strip_w * 0.34;
            let kill_w = 28.0;
            let kill_h = 20.0;
            let kill_x = sx + strip_w - kill_w - 8.0;

            let eq_knob_centers = [
                Vec2::new(eq_knob_x, eq_start_y),
                Vec2::new(eq_knob_x, eq_start_y + eq_step_y),
                Vec2::new(eq_knob_x, eq_start_y + eq_step_y * 2.0),
            ];
            let eq_kill_rects = [
                Rect::new(kill_x, eq_start_y - kill_h * 0.5, kill_w, kill_h),
                Rect::new(
                    kill_x,
                    eq_start_y + eq_step_y - kill_h * 0.5,
                    kill_w,
                    kill_h,
                ),
                Rect::new(
                    kill_x,
                    eq_start_y + eq_step_y * 2.0 - kill_h * 0.5,
                    kill_w,
                    kill_h,
                ),
            ];

            let filter_y = eq_start_y + eq_step_y * 3.0 + 6.0;
            let fader_top = filter_y + 28.0;
            let footer_h = 56.0;
            let fader_h = (strip_top + strip_h - footer_h - fader_top - 8.0).max(86.0);

            let fader_rail = Rect::new(sx + strip_w * 0.28, fader_top, 12.0, fader_h);
            let vu_l_rail = Rect::new(sx + strip_w * 0.62, fader_top, 10.0, fader_h);
            let vu_r_rail = Rect::new(sx + strip_w * 0.62 + 14.0, fader_top, 10.0, fader_h);

            let assign_y = strip_top + strip_h - footer_h + 4.0;
            let assign_gap = 4.0;
            let assign_w = ((strip_w - 16.0 - assign_gap * 2.0) / 3.0).floor();
            let assign_rects = [
                Rect::new(sx + 8.0, assign_y, assign_w, 20.0),
                Rect::new(sx + 8.0 + assign_w + assign_gap, assign_y, assign_w, 20.0),
                Rect::new(
                    sx + 8.0 + (assign_w + assign_gap) * 2.0,
                    assign_y,
                    assign_w,
                    20.0,
                ),
            ];
            let pfl_rect = Rect::new(sx + 8.0, assign_y + 24.0, strip_w - 16.0, 22.0);

            ChannelStripLayout {
                outer,
                header_rect: header_r,
                trim_knob_center: Vec2::new(cx, trim_y),
                eq_knob_centers,
                eq_kill_rects,
                filter_knob_center: Vec2::new(cx, filter_y),
                fader_rail,
                vu_l_rail,
                vu_r_rail,
                assign_rects,
                pfl_rect,
            }
        });

        let xf_pad = 14.0;
        let crossfader_rail_rect = Rect::new(
            crossfader_panel_rect.origin.x + 42.0,
            crossfader_panel_rect.origin.y + 38.0,
            crossfader_panel_rect.size.x - 84.0,
            14.0,
        );
        let curve_y = crossfader_panel_rect.origin.y + 68.0;
        let curve_h = 56.0;
        let curve_gap = 8.0;
        let curve_w =
            ((crossfader_panel_rect.size.x - xf_pad * 2.0 - curve_gap * 3.0) / 4.0).floor();
        let curve_btn_rects = core::array::from_fn(|i| {
            Rect::new(
                crossfader_panel_rect.origin.x + xf_pad + (i as f32) * (curve_w + curve_gap),
                curve_y,
                curve_w,
                curve_h,
            )
        });

        let stem_h = ((body_h - gap * 2.0) * 0.36).floor();
        let fx_h = ((body_h - gap * 2.0) * 0.24).floor();
        let pads_h = body_h - stem_h - fx_h - gap * 2.0;

        let stem_panel_rect = Rect::new(right_x, body_y, right_w, stem_h);
        let beat_fx_panel_rect = Rect::new(right_x, body_y + stem_h + gap, right_w, fx_h);
        let pads_panel_rect =
            Rect::new(right_x, body_y + stem_h + fx_h + gap * 2.0, right_w, pads_h);

        let tab_w = 28.0;
        let tab_gap = 4.0;
        let tab_start_x = stem_panel_rect.origin.x + 124.0;
        let stem_deck_tab_rects = core::array::from_fn(|i| {
            Rect::new(
                tab_start_x + (i as f32) * (tab_w + tab_gap),
                stem_panel_rect.origin.y + 7.0,
                tab_w,
                20.0,
            )
        });

        let stem_pad = 10.0;
        let stem_gap = 8.0;
        let stem_top = stem_panel_rect.origin.y + 34.0;
        let stem_strip_h = (stem_panel_rect.size.y - 42.0).max(140.0);
        let stem_w = ((right_w - stem_pad * 2.0 - stem_gap * 3.0) / 4.0).floor();
        let stem_strips = core::array::from_fn(|i| {
            let sx = stem_panel_rect.origin.x + stem_pad + (i as f32) * (stem_w + stem_gap);
            let outer = Rect::new(sx, stem_top, stem_w, stem_strip_h);
            let fader_top = stem_top + 28.0;
            let fader_h = (stem_strip_h - 68.0).max(60.0);
            let fader_rail = Rect::new(sx + stem_w * 0.30, fader_top, 12.0, fader_h);
            let meter_rail = Rect::new(sx + stem_w * 0.64, fader_top, 10.0, fader_h);
            let btn_y = stem_top + stem_strip_h - 28.0;
            let btn_w = ((stem_w - 16.0 - 6.0) * 0.5).floor();
            let kill_rect = Rect::new(sx + 8.0, btn_y, btn_w, 22.0);
            let fx_send_rect = Rect::new(sx + 8.0 + btn_w + 6.0, btn_y, btn_w, 22.0);
            StemStripLayout {
                outer,
                fader_rail,
                meter_rail,
                kill_rect,
                fx_send_rect,
            }
        });

        let fx_toggle_rect = Rect::new(
            beat_fx_panel_rect.origin.x + beat_fx_panel_rect.size.x - 76.0,
            beat_fx_panel_rect.origin.y + 7.0,
            66.0,
            22.0,
        );
        let fx_kind_gap = 6.0;
        let fx_kind_w = ((right_w - 20.0 - fx_kind_gap * 4.0) / 5.0).floor();
        let fx_kind_rects = core::array::from_fn(|i| {
            Rect::new(
                beat_fx_panel_rect.origin.x + 10.0 + (i as f32) * (fx_kind_w + fx_kind_gap),
                beat_fx_panel_rect.origin.y + 36.0,
                fx_kind_w,
                26.0,
            )
        });

        let fx_div_y = beat_fx_panel_rect.origin.y + 72.0;
        let fx_div_w = 42.0;
        let fx_div_gap = 4.0;
        let fx_div_rects = core::array::from_fn(|i| {
            Rect::new(
                beat_fx_panel_rect.origin.x + 48.0 + (i as f32) * (fx_div_w + fx_div_gap),
                fx_div_y,
                fx_div_w,
                24.0,
            )
        });

        let fx_wet_y = beat_fx_panel_rect.origin.y + beat_fx_panel_rect.size.y - 26.0;
        let fx_wet_rail_rect = Rect::new(
            beat_fx_panel_rect.origin.x + 92.0,
            fx_wet_y,
            (beat_fx_panel_rect.size.x - 154.0).max(120.0),
            12.0,
        );

        let mode_gap = 6.0;
        let mode_w = ((right_w - 20.0 - mode_gap * 3.0) / 4.0).floor();
        let pad_mode_rects = core::array::from_fn(|i| {
            Rect::new(
                pads_panel_rect.origin.x + 10.0 + (i as f32) * (mode_w + mode_gap),
                pads_panel_rect.origin.y + 32.0,
                mode_w,
                26.0,
            )
        });

        let pads_top = pads_panel_rect.origin.y + 66.0;
        let pads_grid_h = (pads_panel_rect.size.y - 76.0).max(120.0);
        let pad_gap = 8.0;
        let pad_w = ((right_w - 20.0 - pad_gap * 3.0) / 4.0).floor();
        let pad_h = ((pads_grid_h - pad_gap) * 0.5).floor();
        let pad_rects = core::array::from_fn(|i| {
            let row = i / 4;
            let col = i % 4;
            Rect::new(
                pads_panel_rect.origin.x + 10.0 + (col as f32) * (pad_w + pad_gap),
                pads_top + (row as f32) * (pad_h + pad_gap),
                pad_w,
                pad_h,
            )
        });

        Self {
            root_rect,
            header_rect,
            cue_mix_bar_rect,
            transition_btn_rect,
            mixer_panel_rect,
            channel_strips,
            crossfader_panel_rect,
            crossfader_rail_rect,
            curve_btn_rects,
            stem_panel_rect,
            stem_deck_tab_rects,
            stem_strips,
            beat_fx_panel_rect,
            fx_toggle_rect,
            fx_kind_rects,
            fx_div_rects,
            fx_wet_rail_rect,
            pads_panel_rect,
            pad_mode_rects,
            pad_rects,
        }
    }
}
