use unbound_daw_audio::M6EngineTelemetry;
use unbound_daw_core::audio_slicing::{
    BeatGridDivision, DEFAULT_DRUM_PAD_BASE_MIDI_KEY, MAX_EQUAL_DIVISIONS,
    MAX_TRANSIENT_SENSITIVITY, MIN_EQUAL_DIVISIONS, MIN_TRANSIENT_SENSITIVITY, SliceMode,
};
use unbound_daw_core::groove_pool::{GrooveId, factory_groove_presets};
use unbound_ui::theme::ThemeKind;

use crate::views::arranger_track::ArrangerTrackViewState;
use crate::views::comping::CompingViewState;
use crate::views::folder_vca::FolderVcaViewState;
use crate::views::groove_pool::copy::{COPY_GROOVE_STATUS_READY, COPY_SLICING_STATUS_READY};
use crate::views::midi_fx_rack::MidiFxRackViewState;
use crate::views::session_view::{SessionViewState, WorkspaceViewMode};
use crate::views::step_sequencer::StepSequencerViewState;

#[derive(Debug, Clone, PartialEq)]
pub struct GroovePoolViewState {
    pub selected_groove_id: Option<GrooveId>,
    pub timing_amount: f64,
    pub velocity_amount: f64,
    pub duration_amount: f64,
    pub humanize_enabled: bool,
    pub theme: ThemeKind,
    pub status_message: String,
}

impl Default for GroovePoolViewState {
    fn default() -> Self {
        let first_id = factory_groove_presets().into_iter().next().map(|g| g.id);
        Self {
            selected_groove_id: first_id,
            timing_amount: 0.75,
            velocity_amount: 0.50,
            duration_amount: 0.25,
            humanize_enabled: false,
            theme: ThemeKind::Dark,
            status_message: COPY_GROOVE_STATUS_READY.to_string(),
        }
    }
}

impl GroovePoolViewState {
    pub fn step_timing(&mut self, delta: f64) {
        self.timing_amount = (self.timing_amount + delta).clamp(0.0, 1.0);
    }

    pub fn step_velocity(&mut self, delta: f64) {
        self.velocity_amount = (self.velocity_amount + delta).clamp(0.0, 1.0);
    }

    pub fn step_duration(&mut self, delta: f64) {
        self.duration_amount = (self.duration_amount + delta).clamp(0.0, 1.0);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioSlicingViewState {
    pub mode: SliceMode,
    pub sensitivity: f64,
    pub equal_divisions: u16,
    pub zero_crossing_snap: bool,
    pub base_midi_key: u8,
    pub theme: ThemeKind,
    pub status_message: String,
}

impl Default for AudioSlicingViewState {
    fn default() -> Self {
        Self {
            mode: SliceMode::Transient {
                sensitivity: 0.55,
                min_gap_ms: 45.0,
                max_slices: 32,
            },
            sensitivity: 0.55,
            equal_divisions: 8,
            zero_crossing_snap: true,
            base_midi_key: DEFAULT_DRUM_PAD_BASE_MIDI_KEY,
            theme: ThemeKind::Dark,
            status_message: COPY_SLICING_STATUS_READY.to_string(),
        }
    }
}

impl AudioSlicingViewState {
    pub fn cycle_mode(&mut self) {
        self.mode = match self.mode {
            SliceMode::Transient { .. } => SliceMode::BeatGrid {
                division: BeatGridDivision::Eighth,
            },
            SliceMode::BeatGrid {
                division: BeatGridDivision::Eighth,
            } => SliceMode::BeatGrid {
                division: BeatGridDivision::Sixteenth,
            },
            SliceMode::BeatGrid { .. } => SliceMode::EqualDivisions {
                divisions: self.equal_divisions,
            },
            SliceMode::EqualDivisions { .. } => SliceMode::Transient {
                sensitivity: self.sensitivity,
                min_gap_ms: 45.0,
                max_slices: 32,
            },
        };
    }

    pub fn step_sensitivity(&mut self, delta: f64) {
        self.sensitivity =
            (self.sensitivity + delta).clamp(MIN_TRANSIENT_SENSITIVITY, MAX_TRANSIENT_SENSITIVITY);
        if let SliceMode::Transient { sensitivity, .. } = &mut self.mode {
            *sensitivity = self.sensitivity;
        }
    }

    pub fn step_equal_divisions(&mut self, delta: i32) {
        let next = (i32::from(self.equal_divisions) + delta).clamp(
            i32::from(MIN_EQUAL_DIVISIONS),
            i32::from(MAX_EQUAL_DIVISIONS),
        ) as u16;
        self.equal_divisions = next;
        if let SliceMode::EqualDivisions { divisions } = &mut self.mode {
            *divisions = next;
        }
    }
}

#[derive(Debug, Clone)]
pub struct M6WorkspaceViewState {
    pub view_mode: WorkspaceViewMode,
    pub session_view: SessionViewState,
    pub arranger_track: ArrangerTrackViewState,
    pub folder_vca: FolderVcaViewState,
    pub comping: CompingViewState,
    pub step_sequencer: StepSequencerViewState,
    pub midi_fx_rack: MidiFxRackViewState,
    pub groove_pool: GroovePoolViewState,
    pub audio_slicing: AudioSlicingViewState,
    pub show_arranger_lane: bool,
    pub show_folder_vca_panel: bool,
    pub show_comping_panel: bool,
    pub last_telemetry: M6EngineTelemetry,
}

impl Default for M6WorkspaceViewState {
    fn default() -> Self {
        Self {
            view_mode: WorkspaceViewMode::Arrangement,
            session_view: SessionViewState::default(),
            arranger_track: ArrangerTrackViewState::default(),
            folder_vca: FolderVcaViewState::default(),
            comping: CompingViewState::default(),
            step_sequencer: StepSequencerViewState::default(),
            midi_fx_rack: MidiFxRackViewState::default(),
            groove_pool: GroovePoolViewState::default(),
            audio_slicing: AudioSlicingViewState::default(),
            show_arranger_lane: true,
            show_folder_vca_panel: false,
            show_comping_panel: false,
            last_telemetry: M6EngineTelemetry::default(),
        }
    }
}
