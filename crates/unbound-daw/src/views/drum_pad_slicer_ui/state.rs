use crate::views::drum_pad_slicer_ui::copy::{
    COPY_AUTO_SLICED_STATUS, COPY_DEFAULT_PAD_NAMES, COPY_MAPPED_TO_PADS_STATUS,
    COPY_MIDI_EXPORTED_STATUS, COPY_READY_STATUS, COPY_RR_ALTERNATE, COPY_RR_CYCLE, COPY_RR_OFF,
    COPY_RR_RANDOM,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const BANK_COUNT: usize = 4;
pub const PADS_PER_BANK: usize = 16;
pub const TOTAL_PAD_COUNT: usize = BANK_COUNT * PADS_PER_BANK;
pub const MAX_SLICE_MARKERS: usize = 16;
pub const MAX_WAVEFORM_BUCKETS: usize = 64;

pub const CHROME_MAX_PRIMITIVES: usize = 120;
pub const PADS_MAX_PRIMITIVES: usize = 360;
pub const SLICER_MAX_PRIMITIVES: usize = 460;
pub const PARAMS_MAX_PRIMITIVES: usize = 210;
pub const DRUM_PAD_SLICER_MAX_PRIMITIVES: usize = 1150;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumPadBankId {
    A,
    B,
    C,
    D,
}

impl DrumPadBankId {
    pub const ALL: [Self; BANK_COUNT] = [Self::A, Self::B, Self::C, Self::D];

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundRobinModeVm {
    Off,
    Cycle,
    RandomNoRepeat,
    Alternate,
}

impl RoundRobinModeVm {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::Cycle,
            Self::Cycle => Self::RandomNoRepeat,
            Self::RandomNoRepeat => Self::Alternate,
            Self::Alternate => Self::Off,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Off => COPY_RR_OFF,
            Self::Cycle => COPY_RR_CYCLE,
            Self::RandomNoRepeat => COPY_RR_RANDOM,
            Self::Alternate => COPY_RR_ALTERNATE,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumPadTileVm {
    pub global_index: usize,
    pub label: String,
    pub velocity: u8,
    pub peak_level: f32,
    pub choke_group: u8,
    pub velocity_layers: u8,
    pub muted: bool,
    pub soloed: bool,
    pub pitch_semitones: f32,
    pub decay_ms: f32,
    pub transient_punch: f32,
    pub round_robin: RoundRobinModeVm,
    pub mapped_slice_index: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumSliceMarkerVm {
    pub slice_index: usize,
    pub position_norm: f32,
    pub transient_strength: f32,
    pub assigned_pad_local: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumWaveformBucketVm {
    pub min_amp: f32,
    pub max_amp: f32,
    pub rms_amp: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumPadSlicerDragTarget {
    None,
    SliceMarker(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumPadSlicerPointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DrumPadSlicerAction {
    SelectBank(DrumPadBankId),
    SelectPad(usize),
    TriggerPad {
        local_index: usize,
        velocity: u8,
    },
    ToggleMuteSelected,
    ToggleSoloSelected,
    CycleChokeGroupSelected,
    CycleRoundRobinSelected,
    AdjustPitchSelected(f32),
    AdjustDecaySelected(f32),
    AdjustTransientSelected(f32),
    AutoSlice,
    MapSlicesToCurrentBank,
    ExportMidiGroove,
    BeginSliceDrag(usize),
    MoveSliceMarker {
        slice_index: usize,
        position_norm: f32,
    },
    EndDrag,
    SetTheme(DawThemeId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DrumPadSlicerRenderStats {
    pub chrome_primitives: usize,
    pub pads_primitives: usize,
    pub slicer_primitives: usize,
    pub params_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumPadSlicerState {
    pub theme_id: DawThemeId,
    pub active_bank: DrumPadBankId,
    pub selected_pad_local: usize,
    pub pads: Vec<DrumPadTileVm>,
    pub waveform_buckets: Vec<DrumWaveformBucketVm>,
    pub slice_markers: Vec<DrumSliceMarkerVm>,
    pub active_drag: DrumPadSlicerDragTarget,
    pub transient_sensitivity: f32,
    pub midi_export_count: u32,
    pub status_message: String,
}

impl DrumPadSlicerState {
    #[must_use]
    pub fn sample_fixture(theme_id: DawThemeId) -> Self {
        let mut pads = Vec::with_capacity(TOTAL_PAD_COUNT);
        for bank_idx in 0..BANK_COUNT {
            for local_idx in 0..PADS_PER_BANK {
                let global_index = bank_idx * PADS_PER_BANK + local_idx;
                let base_name = COPY_DEFAULT_PAD_NAMES
                    .get(local_idx)
                    .copied()
                    .unwrap_or("打击垫");
                let choke_group = if (5..=7).contains(&local_idx) {
                    1
                } else if local_idx == 13 || local_idx == 14 {
                    2
                } else {
                    0
                };
                let velocity = (84u16 + ((global_index as u16 * 11) % 40)).min(127) as u8;
                let peak_level = (f32::from(velocity) / 127.0) * 0.88;
                let velocity_layers = 2 + (local_idx % 3) as u8;
                pads.push(DrumPadTileVm {
                    global_index,
                    label: base_name.to_string(),
                    velocity,
                    peak_level,
                    choke_group,
                    velocity_layers,
                    muted: false,
                    soloed: local_idx == 0 && bank_idx == 0,
                    pitch_semitones: 0.0,
                    decay_ms: 180.0 + (local_idx as f32) * 28.0,
                    transient_punch: 0.45 + ((local_idx % 5) as f32) * 0.1,
                    round_robin: match local_idx % 4 {
                        0 => RoundRobinModeVm::Off,
                        1 => RoundRobinModeVm::Cycle,
                        2 => RoundRobinModeVm::RandomNoRepeat,
                        _ => RoundRobinModeVm::Alternate,
                    },
                    mapped_slice_index: if local_idx < 8 { Some(local_idx) } else { None },
                });
            }
        }

        let mut waveform_buckets = Vec::with_capacity(MAX_WAVEFORM_BUCKETS);
        for i in 0..MAX_WAVEFORM_BUCKETS {
            let phase = (i as f32) / (MAX_WAVEFORM_BUCKETS as f32);
            let burst = ((phase * 8.0).fract() * 8.0).exp().recip().min(1.0);
            let wave = (i as f32 * 0.91).sin().abs();
            let peak = (0.14 + 0.78 * burst * (0.55 + 0.45 * wave)).clamp(0.05, 0.96);
            waveform_buckets.push(DrumWaveformBucketVm {
                min_amp: -peak * 0.92,
                max_amp: peak,
                rms_amp: peak * 0.56,
            });
        }

        let mut slice_markers = Vec::with_capacity(8);
        for i in 0..8 {
            slice_markers.push(DrumSliceMarkerVm {
                slice_index: i,
                position_norm: (i as f32) / 8.0,
                transient_strength: 0.65 + ((i % 3) as f32) * 0.12,
                assigned_pad_local: Some(i),
            });
        }

        Self {
            theme_id,
            active_bank: DrumPadBankId::A,
            selected_pad_local: 0,
            pads,
            waveform_buckets,
            slice_markers,
            active_drag: DrumPadSlicerDragTarget::None,
            transient_sensitivity: 0.68,
            midi_export_count: 0,
            status_message: COPY_READY_STATUS.to_string(),
        }
    }

    #[must_use]
    pub fn global_index(&self, local_index: usize) -> usize {
        self.active_bank.index() * PADS_PER_BANK + local_index.min(PADS_PER_BANK - 1)
    }

    #[must_use]
    pub fn pad_in_active_bank(&self, local_index: usize) -> Option<&DrumPadTileVm> {
        self.pads.get(self.global_index(local_index))
    }

    #[must_use]
    pub fn selected_pad(&self) -> Option<&DrumPadTileVm> {
        self.pad_in_active_bank(self.selected_pad_local)
    }

    #[must_use]
    pub fn selected_pad_mut(&mut self) -> Option<&mut DrumPadTileVm> {
        let idx = self.global_index(self.selected_pad_local);
        self.pads.get_mut(idx)
    }

    #[must_use]
    pub fn has_any_solo_in_active_bank(&self) -> bool {
        let start = self.active_bank.index() * PADS_PER_BANK;
        let end = (start + PADS_PER_BANK).min(self.pads.len());
        self.pads[start..end].iter().any(|p| p.soloed)
    }
}

pub fn apply_pad_slicer_action(state: &mut DrumPadSlicerState, action: DrumPadSlicerAction) {
    match action {
        DrumPadSlicerAction::SelectBank(bank) => {
            state.active_bank = bank;
            state.active_drag = DrumPadSlicerDragTarget::None;
        }
        DrumPadSlicerAction::SelectPad(local_index) => {
            state.selected_pad_local = local_index.min(PADS_PER_BANK - 1);
        }
        DrumPadSlicerAction::TriggerPad {
            local_index,
            velocity,
        } => {
            let clamped_local = local_index.min(PADS_PER_BANK - 1);
            state.selected_pad_local = clamped_local;
            let bank_start = state.active_bank.index() * PADS_PER_BANK;
            let target_global = bank_start + clamped_local;
            let choke_group = state.pads.get(target_global).map_or(0, |p| p.choke_group);
            if choke_group > 0 {
                let bank_end = (bank_start + PADS_PER_BANK).min(state.pads.len());
                for pad in &mut state.pads[bank_start..bank_end] {
                    if pad.global_index != target_global && pad.choke_group == choke_group {
                        pad.peak_level = 0.0;
                    }
                }
            }
            if let Some(pad) = state.pads.get_mut(target_global) {
                pad.velocity = velocity.clamp(1, 127);
                pad.peak_level = (f32::from(pad.velocity) / 127.0).clamp(0.08, 1.0);
            }
        }
        DrumPadSlicerAction::ToggleMuteSelected => {
            if let Some(pad) = state.selected_pad_mut() {
                pad.muted = !pad.muted;
                if pad.muted {
                    pad.peak_level = 0.0;
                }
            }
        }
        DrumPadSlicerAction::ToggleSoloSelected => {
            if let Some(pad) = state.selected_pad_mut() {
                pad.soloed = !pad.soloed;
            }
        }
        DrumPadSlicerAction::CycleChokeGroupSelected => {
            if let Some(pad) = state.selected_pad_mut() {
                pad.choke_group = (pad.choke_group + 1) % 5;
            }
        }
        DrumPadSlicerAction::CycleRoundRobinSelected => {
            if let Some(pad) = state.selected_pad_mut() {
                pad.round_robin = pad.round_robin.next();
            }
        }
        DrumPadSlicerAction::AdjustPitchSelected(delta) => {
            if let Some(pad) = state.selected_pad_mut() {
                pad.pitch_semitones = (pad.pitch_semitones + delta).clamp(-24.0, 24.0);
            }
        }
        DrumPadSlicerAction::AdjustDecaySelected(delta) => {
            if let Some(pad) = state.selected_pad_mut() {
                pad.decay_ms = (pad.decay_ms + delta).clamp(20.0, 4000.0);
            }
        }
        DrumPadSlicerAction::AdjustTransientSelected(delta) => {
            if let Some(pad) = state.selected_pad_mut() {
                pad.transient_punch = (pad.transient_punch + delta).clamp(0.0, 1.0);
            }
        }
        DrumPadSlicerAction::AutoSlice => {
            let count = if state.transient_sensitivity >= 0.75 {
                16
            } else if state.transient_sensitivity >= 0.45 {
                12
            } else {
                8
            }
            .min(MAX_SLICE_MARKERS);
            state.slice_markers.clear();
            for i in 0..count {
                let pos = (i as f32) / (count as f32);
                state.slice_markers.push(DrumSliceMarkerVm {
                    slice_index: i,
                    position_norm: pos.clamp(0.0, 0.98),
                    transient_strength: 0.55 + ((i % 4) as f32) * 0.1,
                    assigned_pad_local: Some(i),
                });
            }
            state.status_message = COPY_AUTO_SLICED_STATUS.to_string();
        }
        DrumPadSlicerAction::MapSlicesToCurrentBank => {
            let bank_start = state.active_bank.index() * PADS_PER_BANK;
            let bank_end = (bank_start + PADS_PER_BANK).min(state.pads.len());
            for pad in &mut state.pads[bank_start..bank_end] {
                pad.mapped_slice_index = None;
            }
            for marker in &mut state.slice_markers {
                let local = marker.slice_index.min(PADS_PER_BANK - 1);
                marker.assigned_pad_local = Some(local);
                if let Some(pad) = state.pads.get_mut(bank_start + local) {
                    pad.mapped_slice_index = Some(marker.slice_index);
                }
            }
            state.status_message = COPY_MAPPED_TO_PADS_STATUS.to_string();
        }
        DrumPadSlicerAction::ExportMidiGroove => {
            state.midi_export_count = state.midi_export_count.saturating_add(1);
            state.status_message = COPY_MIDI_EXPORTED_STATUS.to_string();
        }
        DrumPadSlicerAction::BeginSliceDrag(slice_index) => {
            if slice_index < state.slice_markers.len() {
                state.active_drag = DrumPadSlicerDragTarget::SliceMarker(slice_index);
            }
        }
        DrumPadSlicerAction::MoveSliceMarker {
            slice_index,
            position_norm,
        } => {
            if let Some(marker) = state.slice_markers.get_mut(slice_index) {
                marker.position_norm = position_norm.clamp(0.02, 0.98);
            }
        }
        DrumPadSlicerAction::EndDrag => {
            state.active_drag = DrumPadSlicerDragTarget::None;
        }
        DrumPadSlicerAction::SetTheme(theme_id) => {
            state.theme_id = theme_id;
        }
    }
}
