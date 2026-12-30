use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_trigger_mixer_ui::copy::{
    COPY_STATUS_EXPORTED_MIDI, COPY_STATUS_EXTRACTED_GROOVE, COPY_STATUS_PHASE_WARN,
    COPY_STATUS_READY, format_audition_badge,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const MAX_MIXER_SLOTS: usize = 8;
pub const MAX_VELOCITY_LAYERS_VISIBLE: usize = 6;
pub const MAX_RR_COLUMNS_VISIBLE: usize = 8;

pub const MASTER_BAR_MAX_PRIMITIVES: usize = 120;
pub const SLOT_STRIPS_MAX_PRIMITIVES: usize = 560;
pub const VELOCITY_RR_MATRIX_MAX_PRIMITIVES: usize = 350;
pub const DRUM_TRIGGER_MIXER_MAX_PRIMITIVES: usize = 1050;
pub const DRUM_TRIGGER_COMBINED_MAX_PRIMITIVES: usize = 2400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrumPieceKind {
    #[default]
    Kick,
    SnareTop,
    SnareBottom,
    RackTom,
    FloorTom,
    HiHat,
    Crash,
    Ride,
    OverheadLeft,
    OverheadRight,
    Room,
    Percussion,
}

impl DrumPieceKind {
    pub const ALL: [Self; 12] = [
        Self::Kick,
        Self::SnareTop,
        Self::SnareBottom,
        Self::RackTom,
        Self::FloorTom,
        Self::HiHat,
        Self::Crash,
        Self::Ride,
        Self::OverheadLeft,
        Self::OverheadRight,
        Self::Room,
        Self::Percussion,
    ];

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Kick => Self::SnareTop,
            Self::SnareTop => Self::SnareBottom,
            Self::SnareBottom => Self::RackTom,
            Self::RackTom => Self::FloorTom,
            Self::FloorTom => Self::HiHat,
            Self::HiHat => Self::Crash,
            Self::Crash => Self::Ride,
            Self::Ride => Self::OverheadLeft,
            Self::OverheadLeft => Self::OverheadRight,
            Self::OverheadRight => Self::Room,
            Self::Room => Self::Percussion,
            Self::Percussion => Self::Kick,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhaseAlignMode {
    #[default]
    AutoCrossCorr,
    ManualSamples,
    Disabled,
}

impl PhaseAlignMode {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::AutoCrossCorr => Self::ManualSamples,
            Self::ManualSamples => Self::Disabled,
            Self::Disabled => Self::AutoCrossCorr,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RoundRobinMode {
    Sequential,
    #[default]
    NoRepeatDeterministic,
    AlternatingLeftRight,
    WeightedCycle,
}

impl RoundRobinMode {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Sequential => Self::NoRepeatDeterministic,
            Self::NoRepeatDeterministic => Self::AlternatingLeftRight,
            Self::AlternatingLeftRight => Self::WeightedCycle,
            Self::WeightedCycle => Self::Sequential,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityLayerVm {
    pub layer_index: usize,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub rr_count: u8,
    pub active_rr_index: u8,
    pub gain_db: f32,
    pub tune_cents: i16,
    pub label_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumTriggerSlotVm {
    pub slot_index: usize,
    pub name_zh: String,
    pub enabled: bool,
    pub gain_db: f32,
    pub pan: f32,
    pub tune_semitones: f32,
    pub attack_ms: f32,
    pub decay_ms: f32,
    pub mute: bool,
    pub solo: bool,
    pub polarity_inverted: bool,
    pub fine_delay_samples: f32,
    pub hit_peak_norm: f32,
    pub rr_mode: RoundRobinMode,
    pub velocity_layers: Vec<VelocityLayerVm>,
    pub last_triggered_layer: Option<usize>,
    pub last_triggered_rr: Option<usize>,
}

impl DrumTriggerSlotVm {
    #[must_use]
    pub fn gain_norm(&self) -> f32 {
        let v = if self.gain_db.is_finite() {
            self.gain_db.clamp(-60.0, 12.0)
        } else {
            0.0
        };
        ((v + 60.0) / 72.0).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumTriggerMixerState {
    pub theme_id: DawThemeId,
    pub drum_piece: DrumPieceKind,
    pub phase_align_mode: PhaseAlignMode,
    pub master_polarity_inverted: bool,
    pub dry_wet_mix: f32,
    pub dynamics_preserve: f32,
    pub phase_correlation: f32,
    pub detected_offset_samples: f32,
    pub selected_slot: usize,
    pub slots: Vec<DrumTriggerSlotVm>,
    pub audition_cell: Option<(usize, usize)>,
    pub last_export_midi_count: u32,
    pub last_groove_extract_count: u32,
    pub status_summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DrumTriggerMixerAction {
    SelectSlot(usize),
    ToggleSlotEnabled(usize),
    SetSlotGainDb {
        slot_index: usize,
        gain_db: f32,
    },
    SetSlotPan {
        slot_index: usize,
        pan: f32,
    },
    SetSlotTuneSemitones {
        slot_index: usize,
        semitones: f32,
    },
    SetSlotAttackMs {
        slot_index: usize,
        attack_ms: f32,
    },
    SetSlotDecayMs {
        slot_index: usize,
        decay_ms: f32,
    },
    ToggleSlotMute(usize),
    ToggleSlotSolo(usize),
    ToggleSlotPolarity(usize),
    SetSlotFineDelaySamples {
        slot_index: usize,
        samples: f32,
    },
    CycleSlotRoundRobinMode(usize),
    AuditionMatrixCell {
        slot_index: usize,
        layer_index: usize,
        rr_index: usize,
    },
    SelectDrumPiece(DrumPieceKind),
    CycleDrumPiece,
    SetPhaseAlignMode(PhaseAlignMode),
    CyclePhaseAlignMode,
    ToggleMasterPolarity,
    SetDryWetMix(f32),
    SetDynamicsPreserve(f32),
    ExportMidiDrumTrack,
    ExtractGrooveTemplate,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumTriggerMixerLayoutMetrics {
    pub root_rect: Rect,
    pub master_bar_rect: Rect,
    pub strips_panel_rect: Rect,
    pub matrix_panel_rect: Rect,
}

impl DrumTriggerMixerLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 10.0;
        let gap = 8.0;
        let inner_x = rect.origin.x + pad;
        let inner_y = rect.origin.y + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(460.0);
        let inner_h = (rect.size.y - pad * 2.0).max(380.0);

        let master_h = if rect.size.y >= 760.0 { 88.0 } else { 80.0 };
        let master_bar_rect = Rect::new(inner_x, inner_y, inner_w, master_h);

        let remaining_h = (inner_h - master_h - gap * 2.0).max(280.0);
        let strips_h = (remaining_h * 0.56).round().max(180.0);
        let strips_y = master_bar_rect.origin.y + master_bar_rect.size.y + gap;
        let strips_panel_rect = Rect::new(inner_x, strips_y, inner_w, strips_h);

        let matrix_y = strips_panel_rect.origin.y + strips_panel_rect.size.y + gap;
        let matrix_h = (inner_y + inner_h - matrix_y).max(120.0);
        let matrix_panel_rect = Rect::new(inner_x, matrix_y, inner_w, matrix_h);

        Self {
            root_rect: rect,
            master_bar_rect,
            strips_panel_rect,
            matrix_panel_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DrumTriggerMixerRenderStats {
    pub master_bar_primitives: usize,
    pub slot_strips_primitives: usize,
    pub velocity_rr_matrix_primitives: usize,
    pub total_primitives: usize,
}

fn demo_velocity_layers(active_layer: usize, active_rr: usize) -> Vec<VelocityLayerVm> {
    let specs: [(&str, u8, u8, u8, f32, i16); 6] = [
        ("重击峰值", 108, 127, 8, 1.5, 0),
        ("强击主层", 86, 107, 8, 0.0, 0),
        ("中强打击", 64, 85, 8, -1.2, -5),
        ("中度律动", 42, 63, 6, -3.0, -8),
        ("轻敲过渡", 20, 41, 6, -6.5, -12),
        ("极轻鬼音", 1, 19, 4, -11.0, -15),
    ];
    specs
        .iter()
        .enumerate()
        .map(
            |(idx, (label, min_v, max_v, rr_count, gain_db, tune_cents))| VelocityLayerVm {
                layer_index: idx,
                min_velocity: *min_v,
                max_velocity: *max_v,
                rr_count: *rr_count,
                active_rr_index: if idx == active_layer {
                    (active_rr as u8).min(rr_count.saturating_sub(1))
                } else {
                    0
                },
                gain_db: *gain_db,
                tune_cents: *tune_cents,
                label_zh: (*label).to_string(),
            },
        )
        .collect()
}

struct DemoSlotSpec {
    name: &'static str,
    enabled: bool,
    gain_db: f32,
    pan: f32,
    tune_semitones: f32,
    attack_ms: f32,
    decay_ms: f32,
    mute: bool,
    solo: bool,
    polarity_inverted: bool,
    fine_delay_samples: f32,
    hit_peak_norm: f32,
    rr_mode: RoundRobinMode,
    active_layer: usize,
    active_rr: usize,
}

fn build_demo_slots() -> Vec<DrumTriggerSlotVm> {
    let presets: [DemoSlotSpec; 8] = [
        DemoSlotSpec {
            name: "底鼓核心",
            enabled: true,
            gain_db: 0.0,
            pan: 0.0,
            tune_semitones: 0.0,
            attack_ms: 1.2,
            decay_ms: 260.0,
            mute: false,
            solo: false,
            polarity_inverted: false,
            fine_delay_samples: 0.3,
            hit_peak_norm: 0.84,
            rr_mode: RoundRobinMode::NoRepeatDeterministic,
            active_layer: 1,
            active_rr: 3,
        },
        DemoSlotSpec {
            name: "低频下潜",
            enabled: true,
            gain_db: -2.4,
            pan: -0.06,
            tune_semitones: -1.0,
            attack_ms: 2.5,
            decay_ms: 420.0,
            mute: false,
            solo: false,
            polarity_inverted: false,
            fine_delay_samples: 1.1,
            hit_peak_norm: 0.72,
            rr_mode: RoundRobinMode::Sequential,
            active_layer: 2,
            active_rr: 1,
        },
        DemoSlotSpec {
            name: "槌头瞬态",
            enabled: true,
            gain_db: -1.2,
            pan: 0.08,
            tune_semitones: 1.5,
            attack_ms: 0.4,
            decay_ms: 140.0,
            mute: false,
            solo: false,
            polarity_inverted: true,
            fine_delay_samples: -0.8,
            hit_peak_norm: 0.91,
            rr_mode: RoundRobinMode::AlternatingLeftRight,
            active_layer: 0,
            active_rr: 5,
        },
        DemoSlotSpec {
            name: "木腔共鸣",
            enabled: true,
            gain_db: -4.8,
            pan: -0.18,
            tune_semitones: 0.5,
            attack_ms: 3.0,
            decay_ms: 310.0,
            mute: false,
            solo: false,
            polarity_inverted: false,
            fine_delay_samples: 2.4,
            hit_peak_norm: 0.61,
            rr_mode: RoundRobinMode::WeightedCycle,
            active_layer: 3,
            active_rr: 2,
        },
        DemoSlotSpec {
            name: "近麦房间",
            enabled: true,
            gain_db: -7.5,
            pan: -0.32,
            tune_semitones: 0.0,
            attack_ms: 6.5,
            decay_ms: 680.0,
            mute: false,
            solo: false,
            polarity_inverted: false,
            fine_delay_samples: 8.2,
            hit_peak_norm: 0.48,
            rr_mode: RoundRobinMode::NoRepeatDeterministic,
            active_layer: 2,
            active_rr: 4,
        },
        DemoSlotSpec {
            name: "远场氛围",
            enabled: true,
            gain_db: -9.2,
            pan: 0.36,
            tune_semitones: -0.5,
            attack_ms: 12.0,
            decay_ms: 920.0,
            mute: false,
            solo: false,
            polarity_inverted: false,
            fine_delay_samples: 16.5,
            hit_peak_norm: 0.39,
            rr_mode: RoundRobinMode::Sequential,
            active_layer: 4,
            active_rr: 1,
        },
        DemoSlotSpec {
            name: "压缩冲击",
            enabled: true,
            gain_db: -5.6,
            pan: 0.0,
            tune_semitones: 0.0,
            attack_ms: 0.8,
            decay_ms: 210.0,
            mute: true,
            solo: false,
            polarity_inverted: false,
            fine_delay_samples: 0.0,
            hit_peak_norm: 0.22,
            rr_mode: RoundRobinMode::WeightedCycle,
            active_layer: 1,
            active_rr: 0,
        },
        DemoSlotSpec {
            name: "次低频补丁",
            enabled: false,
            gain_db: -12.0,
            pan: 0.0,
            tune_semitones: -2.0,
            attack_ms: 4.0,
            decay_ms: 540.0,
            mute: false,
            solo: false,
            polarity_inverted: false,
            fine_delay_samples: 0.0,
            hit_peak_norm: 0.12,
            rr_mode: RoundRobinMode::Sequential,
            active_layer: 5,
            active_rr: 2,
        },
    ];

    presets
        .iter()
        .enumerate()
        .map(|(idx, spec)| DrumTriggerSlotVm {
            slot_index: idx,
            name_zh: spec.name.to_string(),
            enabled: spec.enabled,
            gain_db: spec.gain_db,
            pan: spec.pan,
            tune_semitones: spec.tune_semitones,
            attack_ms: spec.attack_ms,
            decay_ms: spec.decay_ms,
            mute: spec.mute,
            solo: spec.solo,
            polarity_inverted: spec.polarity_inverted,
            fine_delay_samples: spec.fine_delay_samples,
            hit_peak_norm: spec.hit_peak_norm,
            rr_mode: spec.rr_mode,
            velocity_layers: demo_velocity_layers(spec.active_layer, spec.active_rr),
            last_triggered_layer: Some(spec.active_layer),
            last_triggered_rr: Some(spec.active_rr),
        })
        .collect()
}

impl DrumTriggerMixerState {
    #[must_use]
    pub fn demo_full_load(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            drum_piece: DrumPieceKind::Kick,
            phase_align_mode: PhaseAlignMode::AutoCrossCorr,
            master_polarity_inverted: false,
            dry_wet_mix: 0.72,
            dynamics_preserve: 0.85,
            phase_correlation: 0.94,
            detected_offset_samples: 0.35,
            selected_slot: 0,
            slots: build_demo_slots(),
            audition_cell: Some((1, 3)),
            last_export_midi_count: 0,
            last_groove_extract_count: 0,
            status_summary_zh: COPY_STATUS_READY.to_string(),
        }
    }

    #[must_use]
    pub fn demo_phase_warning(theme_id: DawThemeId) -> Self {
        let mut state = Self::demo_full_load(theme_id);
        state.drum_piece = DrumPieceKind::SnareTop;
        state.phase_align_mode = PhaseAlignMode::ManualSamples;
        state.master_polarity_inverted = true;
        state.dry_wet_mix = 0.58;
        state.dynamics_preserve = 0.64;
        state.phase_correlation = -0.42;
        state.detected_offset_samples = 17.35;
        state.selected_slot = 2;
        if let Some(slot) = state.slots.get_mut(2) {
            slot.solo = true;
            slot.hit_peak_norm = 0.97;
        }
        state.audition_cell = Some((0, 5));
        state.status_summary_zh = COPY_STATUS_PHASE_WARN.to_string();
        state
    }

    #[must_use]
    pub fn selected_slot_vm(&self) -> Option<&DrumTriggerSlotVm> {
        self.slots
            .get(self.selected_slot)
            .or_else(|| self.slots.first())
    }
}

fn sanitize_f32(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

pub fn apply_drum_trigger_mixer_action(
    state: &mut DrumTriggerMixerState,
    action: &DrumTriggerMixerAction,
) {
    match action {
        DrumTriggerMixerAction::SelectSlot(idx) => {
            if *idx < state.slots.len() {
                state.selected_slot = *idx;
                state.audition_cell = None;
            }
        }
        DrumTriggerMixerAction::ToggleSlotEnabled(idx) => {
            if let Some(slot) = state.slots.get_mut(*idx) {
                slot.enabled = !slot.enabled;
            }
        }
        DrumTriggerMixerAction::SetSlotGainDb {
            slot_index,
            gain_db,
        } => {
            if let Some(slot) = state.slots.get_mut(*slot_index) {
                slot.gain_db = sanitize_f32(*gain_db, -60.0, 12.0, 0.0);
            }
        }
        DrumTriggerMixerAction::SetSlotPan { slot_index, pan } => {
            if let Some(slot) = state.slots.get_mut(*slot_index) {
                slot.pan = sanitize_f32(*pan, -1.0, 1.0, 0.0);
            }
        }
        DrumTriggerMixerAction::SetSlotTuneSemitones {
            slot_index,
            semitones,
        } => {
            if let Some(slot) = state.slots.get_mut(*slot_index) {
                slot.tune_semitones = sanitize_f32(*semitones, -24.0, 24.0, 0.0);
            }
        }
        DrumTriggerMixerAction::SetSlotAttackMs {
            slot_index,
            attack_ms,
        } => {
            if let Some(slot) = state.slots.get_mut(*slot_index) {
                slot.attack_ms = sanitize_f32(*attack_ms, 0.0, 100.0, 1.0);
            }
        }
        DrumTriggerMixerAction::SetSlotDecayMs {
            slot_index,
            decay_ms,
        } => {
            if let Some(slot) = state.slots.get_mut(*slot_index) {
                slot.decay_ms = sanitize_f32(*decay_ms, 10.0, 2000.0, 250.0);
            }
        }
        DrumTriggerMixerAction::ToggleSlotMute(idx) => {
            if let Some(slot) = state.slots.get_mut(*idx) {
                slot.mute = !slot.mute;
            }
        }
        DrumTriggerMixerAction::ToggleSlotSolo(idx) => {
            if let Some(slot) = state.slots.get_mut(*idx) {
                slot.solo = !slot.solo;
            }
        }
        DrumTriggerMixerAction::ToggleSlotPolarity(idx) => {
            if let Some(slot) = state.slots.get_mut(*idx) {
                slot.polarity_inverted = !slot.polarity_inverted;
            }
        }
        DrumTriggerMixerAction::SetSlotFineDelaySamples {
            slot_index,
            samples,
        } => {
            if let Some(slot) = state.slots.get_mut(*slot_index) {
                slot.fine_delay_samples = sanitize_f32(*samples, -256.0, 256.0, 0.0);
            }
        }
        DrumTriggerMixerAction::CycleSlotRoundRobinMode(idx) => {
            if let Some(slot) = state.slots.get_mut(*idx) {
                slot.rr_mode = slot.rr_mode.next();
            }
        }
        DrumTriggerMixerAction::AuditionMatrixCell {
            slot_index,
            layer_index,
            rr_index,
        } => {
            if let Some(slot) = state.slots.get_mut(*slot_index)
                && let Some(layer) = slot.velocity_layers.get_mut(*layer_index)
                && *rr_index < usize::from(layer.rr_count)
            {
                state.selected_slot = *slot_index;
                layer.active_rr_index = *rr_index as u8;
                slot.last_triggered_layer = Some(*layer_index);
                slot.last_triggered_rr = Some(*rr_index);
                slot.hit_peak_norm = 0.88;
                state.audition_cell = Some((*layer_index, *rr_index));
                state.status_summary_zh = format_audition_badge(*layer_index, *rr_index);
            }
        }
        DrumTriggerMixerAction::SelectDrumPiece(kind) => {
            state.drum_piece = *kind;
        }
        DrumTriggerMixerAction::CycleDrumPiece => {
            state.drum_piece = state.drum_piece.next();
        }
        DrumTriggerMixerAction::SetPhaseAlignMode(mode) => {
            state.phase_align_mode = *mode;
        }
        DrumTriggerMixerAction::CyclePhaseAlignMode => {
            state.phase_align_mode = state.phase_align_mode.next();
        }
        DrumTriggerMixerAction::ToggleMasterPolarity => {
            state.master_polarity_inverted = !state.master_polarity_inverted;
            state.phase_correlation = -state.phase_correlation;
            state.status_summary_zh = if state.phase_correlation < 0.0 {
                COPY_STATUS_PHASE_WARN.to_string()
            } else {
                COPY_STATUS_READY.to_string()
            };
        }
        DrumTriggerMixerAction::SetDryWetMix(norm) => {
            state.dry_wet_mix = sanitize_f32(*norm, 0.0, 1.0, 0.5);
        }
        DrumTriggerMixerAction::SetDynamicsPreserve(norm) => {
            state.dynamics_preserve = sanitize_f32(*norm, 0.0, 1.0, 0.8);
        }
        DrumTriggerMixerAction::ExportMidiDrumTrack => {
            state.last_export_midi_count = state.last_export_midi_count.saturating_add(1);
            state.status_summary_zh = COPY_STATUS_EXPORTED_MIDI.to_string();
        }
        DrumTriggerMixerAction::ExtractGrooveTemplate => {
            state.last_groove_extract_count = state.last_groove_extract_count.saturating_add(1);
            state.status_summary_zh = COPY_STATUS_EXTRACTED_GROOVE.to_string();
        }
    }
}
