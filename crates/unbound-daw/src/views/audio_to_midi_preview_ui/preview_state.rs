use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::audio_to_midi_preview_ui::copy::{
    COPY_DRUM_CLOSED_HIHAT, COPY_DRUM_KICK, COPY_DRUM_MID_TOM, COPY_DRUM_OPEN_HIHAT,
    COPY_DRUM_SNARE, COPY_GRID_EIGHTH, COPY_GRID_EIGHTH_TRIPLET, COPY_GRID_OFF, COPY_GRID_QUARTER,
    COPY_GRID_SIXTEENTH, COPY_GRID_SIXTEENTH_TRIPLET, COPY_LABEL_PLAY_MODE_ARP,
    COPY_LABEL_PLAY_MODE_BLOCK, COPY_LABEL_PLAY_MODE_RHYTHM, COPY_LABEL_PLAY_MODE_STRUM,
    COPY_MODE_DRUMS, COPY_MODE_HARMONY, COPY_MODE_MELODY, COPY_ROLE_BORROWED, COPY_ROLE_DOMINANT,
    COPY_ROLE_SUBDOMINANT, COPY_ROLE_TONIC, COPY_STATUS_COMMITTED_PREFIX, COPY_STATUS_READY,
    COPY_STATUS_REANALYZED,
};
use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;

pub const PREVIEW_OVERLAY_MAX_PRIMITIVES: usize = 1660;
pub const WORKBENCH_TOTAL_MAX_PRIMITIVES: usize = 2400;
pub const MAX_WAVEFORM_COLUMNS: usize = 160;
pub const MAX_PREVIEW_NOTES: usize = 64;
pub const MAX_CHORD_SEGMENTS: usize = 16;
pub const WORKBENCH_CHORD_PAD_COUNT: usize = 16;
pub const MIN_NOTE_DURATION_TICKS_FLOOR: u64 = 30;
pub const MIN_NOTE_DURATION_TICKS_CEIL: u64 = 480;
pub const MAX_POLYPHONY_FLOOR: u8 = 1;
pub const MAX_POLYPHONY_CEIL: u8 = 6;
pub const PITCH_DISPLAY_MIN: u8 = 36;
pub const PITCH_DISPLAY_MAX: u8 = 95;

pub const fn preview_ui_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut idx = 0;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        idx += 1;
    }
    hash
}

pub const fn indexed_preview_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_WORKBENCH_ROOT: u64 = preview_ui_key("a2m_workbench_root");
pub const KEY_WORKBENCH_TOP_BAR: u64 = preview_ui_key("a2m_workbench_top_bar");
pub const KEY_WORKBENCH_BODY: u64 = preview_ui_key("a2m_workbench_body");
pub const KEY_PREVIEW_PANEL: u64 = preview_ui_key("a2m_preview_panel");
pub const KEY_PREVIEW_TOOLBAR: u64 = preview_ui_key("a2m_preview_toolbar");
pub const KEY_PREVIEW_PARAM_BAR: u64 = preview_ui_key("a2m_preview_param_bar");
pub const KEY_PREVIEW_CANVAS: u64 = preview_ui_key("a2m_preview_canvas");
pub const KEY_PREVIEW_FOOTER: u64 = preview_ui_key("a2m_preview_footer");
pub const KEY_HARMONY_DOCK_PANEL: u64 = preview_ui_key("a2m_harmony_dock_panel");
pub const KEY_HARMONY_DOCK_CANVAS: u64 = preview_ui_key("a2m_harmony_dock_canvas");
pub const KEY_MODE_BTN_BASE: u64 = preview_ui_key("a2m_mode_btn_base");
pub const KEY_SENS_DEC_BTN: u64 = preview_ui_key("a2m_sens_dec_btn");
pub const KEY_SENS_INC_BTN: u64 = preview_ui_key("a2m_sens_inc_btn");
pub const KEY_GRID_CYCLE_BTN: u64 = preview_ui_key("a2m_grid_cycle_btn");
pub const KEY_QSTR_DEC_BTN: u64 = preview_ui_key("a2m_qstr_dec_btn");
pub const KEY_QSTR_INC_BTN: u64 = preview_ui_key("a2m_qstr_inc_btn");
pub const KEY_MINDUR_DEC_BTN: u64 = preview_ui_key("a2m_mindur_dec_btn");
pub const KEY_MINDUR_INC_BTN: u64 = preview_ui_key("a2m_mindur_inc_btn");
pub const KEY_POLY_DEC_BTN: u64 = preview_ui_key("a2m_poly_dec_btn");
pub const KEY_POLY_INC_BTN: u64 = preview_ui_key("a2m_poly_inc_btn");
pub const KEY_LAYER_WAVE_BTN: u64 = preview_ui_key("a2m_layer_wave_btn");
pub const KEY_LAYER_TRANS_BTN: u64 = preview_ui_key("a2m_layer_trans_btn");
pub const KEY_LAYER_NOTES_BTN: u64 = preview_ui_key("a2m_layer_notes_btn");
pub const KEY_LAYER_CHORDS_BTN: u64 = preview_ui_key("a2m_layer_chords_btn");
pub const KEY_REANALYZE_BTN: u64 = preview_ui_key("a2m_reanalyze_btn");
pub const KEY_COMMIT_MIDI_BTN: u64 = preview_ui_key("a2m_commit_midi_btn");
pub const KEY_TOGGLE_DOCK_BTN: u64 = preview_ui_key("a2m_toggle_dock_btn");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversionMode {
    Drums,
    Melody,
    Harmony,
}

impl ConversionMode {
    pub const ALL: [Self; 3] = [Self::Drums, Self::Melody, Self::Harmony];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Drums => COPY_MODE_DRUMS,
            Self::Melody => COPY_MODE_MELODY,
            Self::Harmony => COPY_MODE_HARMONY,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuantizeGridOption {
    Off,
    Quarter,
    Eighth,
    Sixteenth,
    EighthTriplet,
    SixteenthTriplet,
}

impl QuantizeGridOption {
    pub const ALL: [Self; 6] = [
        Self::Off,
        Self::Quarter,
        Self::Eighth,
        Self::Sixteenth,
        Self::EighthTriplet,
        Self::SixteenthTriplet,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => COPY_GRID_OFF,
            Self::Quarter => COPY_GRID_QUARTER,
            Self::Eighth => COPY_GRID_EIGHTH,
            Self::Sixteenth => COPY_GRID_SIXTEENTH,
            Self::EighthTriplet => COPY_GRID_EIGHTH_TRIPLET,
            Self::SixteenthTriplet => COPY_GRID_SIXTEENTH_TRIPLET,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::Quarter,
            Self::Quarter => Self::Eighth,
            Self::Eighth => Self::Sixteenth,
            Self::Sixteenth => Self::EighthTriplet,
            Self::EighthTriplet => Self::SixteenthTriplet,
            Self::SixteenthTriplet => Self::Off,
        }
    }

    pub const fn grid_step_ratio(self) -> Option<f32> {
        match self {
            Self::Off => None,
            Self::Quarter => Some(1.0 / 16.0),
            Self::Eighth => Some(1.0 / 32.0),
            Self::Sixteenth => Some(1.0 / 64.0),
            Self::EighthTriplet => Some(1.0 / 48.0),
            Self::SixteenthTriplet => Some(1.0 / 96.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrumHitKind {
    Kick,
    Snare,
    ClosedHiHat,
    OpenHiHat,
    MidTom,
}

impl DrumHitKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Kick => COPY_DRUM_KICK,
            Self::Snare => COPY_DRUM_SNARE,
            Self::ClosedHiHat => COPY_DRUM_CLOSED_HIHAT,
            Self::OpenHiHat => COPY_DRUM_OPEN_HIHAT,
            Self::MidTom => COPY_DRUM_MID_TOM,
        }
    }

    pub const fn gm_pitch(self) -> u8 {
        match self {
            Self::Kick => 36,
            Self::Snare => 38,
            Self::ClosedHiHat => 42,
            Self::OpenHiHat => 46,
            Self::MidTom => 47,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChordHarmonicRole {
    Tonic,
    Subdominant,
    Dominant,
    Borrowed,
}

impl ChordHarmonicRole {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tonic => COPY_ROLE_TONIC,
            Self::Subdominant => COPY_ROLE_SUBDOMINANT,
            Self::Dominant => COPY_ROLE_DOMINANT,
            Self::Borrowed => COPY_ROLE_BORROWED,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkbenchPadPlayBadge {
    Block,
    Arp,
    Strum,
    Rhythm,
}

impl WorkbenchPadPlayBadge {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Block => COPY_LABEL_PLAY_MODE_BLOCK,
            Self::Arp => COPY_LABEL_PLAY_MODE_ARP,
            Self::Strum => COPY_LABEL_PLAY_MODE_STRUM,
            Self::Rhythm => COPY_LABEL_PLAY_MODE_RHYTHM,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WaveformEnvelopeColumn {
    pub min_amp: f32,
    pub max_amp: f32,
    pub rms: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DetectedTransientDto {
    pub id: u32,
    pub position_ratio: f32,
    pub strength: f32,
    pub drum_kind: DrumHitKind,
    pub velocity: u8,
    pub tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PreviewMidiNoteDto {
    pub id: u32,
    pub pitch: u8,
    pub start_ratio: f32,
    pub duration_ratio: f32,
    pub velocity: u8,
    pub voice_index: u8,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecognizedChordSegmentDto {
    pub id: u32,
    pub start_ratio: f32,
    pub end_ratio: f32,
    pub symbol: String,
    pub zh_label: String,
    pub roman_numeral: String,
    pub confidence: f32,
    pub harmonic_role: ChordHarmonicRole,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkbenchChordPadSummary {
    pub slot_index: usize,
    pub symbol: String,
    pub roman_numeral: String,
    pub role: ChordHarmonicRole,
    pub play_badge: WorkbenchPadPlayBadge,
    pub semitone_shift: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisStatus {
    Ready,
    Committed {
        track_name: String,
        note_count: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PreviewParamState {
    pub mode: ConversionMode,
    pub sensitivity: f32,
    pub quantize_grid: QuantizeGridOption,
    pub quantize_strength: f32,
    pub min_note_duration_ticks: u64,
    pub max_polyphony: u8,
    pub show_waveform: bool,
    pub show_transients: bool,
    pub show_notes: bool,
    pub show_chord_strip: bool,
}

impl Default for PreviewParamState {
    fn default() -> Self {
        Self {
            mode: ConversionMode::Harmony,
            sensitivity: 0.62,
            quantize_grid: QuantizeGridOption::Sixteenth,
            quantize_strength: 0.80,
            min_note_duration_ticks: 60,
            max_polyphony: 4,
            show_waveform: true,
            show_transients: true,
            show_notes: true,
            show_chord_strip: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AudioToMidiPreviewAction {
    SelectMode(ConversionMode),
    AdjustSensitivity(f32),
    SetSensitivity(f32),
    SelectQuantizeGrid(QuantizeGridOption),
    CycleQuantizeGrid,
    AdjustQuantizeStrength(f32),
    SetQuantizeStrength(f32),
    AdjustMinNoteDurationTicks(i64),
    SetMaxPolyphony(u8),
    ToggleLayerWaveform,
    ToggleLayerTransients,
    ToggleLayerNotes,
    ToggleLayerChords,
    SelectChordSegment(usize),
    SelectPreviewNote(u32),
    ReanalyzeAudio,
    CommitToNewMidiTrack,
    SelectTheme(StudioThemeId),
    SelectWorkbenchChordPad(usize),
    ToggleWorkbenchHarmonyDock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewColorRoles {
    pub palette: StudioThemePalette,
    pub kick_color: Rgba8,
    pub snare_color: Rgba8,
    pub hihat_color: Rgba8,
    pub tom_color: Rgba8,
    pub confidence_high: Rgba8,
    pub confidence_mid: Rgba8,
    pub confidence_low: Rgba8,
}

impl PreviewColorRoles {
    pub const fn for_theme(theme_id: StudioThemeId) -> Self {
        let palette = StudioThemePalette::for_theme(theme_id);
        Self {
            palette,
            kick_color: palette.status.error,
            snare_color: palette.status.warning,
            hihat_color: palette.accent.primary,
            tom_color: palette.status.collab_diff,
            confidence_high: palette.status.success,
            confidence_mid: palette.status.warning,
            confidence_low: palette.status.error,
        }
    }

    pub const fn drum_color(&self, kind: DrumHitKind) -> Rgba8 {
        match kind {
            DrumHitKind::Kick => self.kick_color,
            DrumHitKind::Snare => self.snare_color,
            DrumHitKind::ClosedHiHat | DrumHitKind::OpenHiHat => self.hihat_color,
            DrumHitKind::MidTom => self.tom_color,
        }
    }

    pub const fn chord_role_colors(&self, role: ChordHarmonicRole) -> (Rgba8, Rgba8) {
        match role {
            ChordHarmonicRole::Tonic => (self.palette.accent.primary, self.palette.accent.soft),
            ChordHarmonicRole::Subdominant => (
                self.palette.status.success,
                self.palette.status.success_soft,
            ),
            ChordHarmonicRole::Dominant => (
                self.palette.status.warning,
                self.palette.status.warning_soft,
            ),
            ChordHarmonicRole::Borrowed => (
                self.palette.status.collab_diff,
                self.palette.status.collab_diff_soft,
            ),
        }
    }

    pub fn confidence_color(&self, confidence: f32) -> Rgba8 {
        if confidence >= 0.85 {
            self.confidence_high
        } else if confidence >= 0.65 {
            self.confidence_mid
        } else {
            self.confidence_low
        }
    }
}

pub const fn theme_id_from_kind(kind: ThemeKind) -> StudioThemeId {
    match kind {
        ThemeKind::Dark => StudioThemeId::MidnightStudio,
        ThemeKind::Light | ThemeKind::HighContrast => StudioThemeId::DaylightHighContrast,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioToMidiViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub preview_canvas_size: Vec2,
    pub harmony_dock_canvas_size: Vec2,
}

impl AudioToMidiViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let safe_w = if width.is_finite() {
            width.max(640.0)
        } else {
            1280.0
        };
        let safe_h = if height.is_finite() {
            height.max(480.0)
        } else {
            800.0
        };
        let safe_scale = if scale_factor.is_finite() {
            scale_factor.clamp(1.0, 3.0)
        } else {
            1.0
        };
        let compact = safe_w <= 1080.0 || safe_h <= 740.0;
        let inner_w = (safe_w - 32.0).max(560.0);
        let dock_w = if compact { 320.0 } else { 376.0 };
        let preview_w = (inner_w - dock_w - 36.0).max(420.0);
        let preview_h = if compact {
            (safe_h - 230.0).clamp(320.0, 460.0)
        } else {
            (safe_h - 240.0).clamp(380.0, 520.0)
        };
        let dock_h = preview_h + 62.0;

        Self {
            viewport_width: safe_w,
            viewport_height: safe_h,
            scale_factor: safe_scale,
            compact,
            preview_canvas_size: Vec2::new(preview_w, preview_h),
            harmony_dock_canvas_size: Vec2::new(dock_w, dock_h),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioToMidiPreviewState {
    pub theme_id: StudioThemeId,
    pub source_clip_name: String,
    pub bpm_milli: u32,
    pub duration_bars: u8,
    pub key_signature_label: String,
    pub active_key_fifths_index: usize,
    pub params: PreviewParamState,
    pub waveform: Vec<WaveformEnvelopeColumn>,
    pub transients: Vec<DetectedTransientDto>,
    pub preview_notes: Vec<PreviewMidiNoteDto>,
    pub chord_segments: Vec<RecognizedChordSegmentDto>,
    pub selected_chord_index: Option<usize>,
    pub selected_note_id: Option<u32>,
    pub status: AnalysisStatus,
    pub status_notice: String,
    pub committed_track_count: usize,
    pub analysis_revision: u64,
    pub workbench_harmony_dock_open: bool,
    pub workbench_selected_pad: usize,
    pub workbench_pads: Vec<WorkbenchChordPadSummary>,
}

impl AudioToMidiPreviewState {
    pub fn new_full_load_sample(theme_id: StudioThemeId) -> Self {
        let mut state = Self {
            theme_id,
            source_clip_name: "主歌钢琴与节奏片段".to_string(),
            bpm_milli: 120_000,
            duration_bars: 4,
            key_signature_label: "C 自然大调".to_string(),
            active_key_fifths_index: 0,
            params: PreviewParamState::default(),
            waveform: build_deterministic_waveform(MAX_WAVEFORM_COLUMNS),
            transients: Vec::new(),
            preview_notes: Vec::new(),
            chord_segments: build_deterministic_chord_segments(),
            selected_chord_index: Some(0),
            selected_note_id: Some(1),
            status: AnalysisStatus::Ready,
            status_notice: COPY_STATUS_READY.to_string(),
            committed_track_count: 0,
            analysis_revision: 1,
            workbench_harmony_dock_open: true,
            workbench_selected_pad: 0,
            workbench_pads: build_deterministic_workbench_pads(),
        };
        state.rebuild_analysis_outputs();
        state
    }

    pub fn from_theme_kind(theme: ThemeKind) -> Self {
        Self::new_full_load_sample(theme_id_from_kind(theme))
    }

    pub fn theme_kind(&self) -> ThemeKind {
        self.theme_id.theme_kind()
    }

    pub fn color_roles(&self) -> PreviewColorRoles {
        PreviewColorRoles::for_theme(self.theme_id)
    }

    pub fn drum_hit_counts(&self) -> BTreeMap<DrumHitKind, usize> {
        let mut counts = BTreeMap::new();
        for hit in &self.transients {
            let entry = counts.entry(hit.drum_kind).or_insert(0);
            *entry += 1;
        }
        counts
    }

    pub fn average_chord_confidence(&self) -> f32 {
        if self.chord_segments.is_empty() {
            return 0.0;
        }
        let sum: f32 = self
            .chord_segments
            .iter()
            .map(|seg| seg.confidence.clamp(0.0, 1.0))
            .sum();
        sum / self.chord_segments.len() as f32
    }

    pub fn apply_action(&mut self, action: AudioToMidiPreviewAction) -> bool {
        match action {
            AudioToMidiPreviewAction::SelectMode(mode) => {
                if self.params.mode == mode {
                    return false;
                }
                self.params.mode = mode;
                self.rebuild_analysis_outputs();
                self.status_notice = format!("已切换为{}转换模式", mode.label());
                true
            }
            AudioToMidiPreviewAction::AdjustSensitivity(delta) => {
                if !delta.is_finite() {
                    return false;
                }
                let next = (self.params.sensitivity + delta).clamp(0.0, 1.0);
                if (next - self.params.sensitivity).abs() < 1e-6 {
                    return false;
                }
                self.params.sensitivity = next;
                self.rebuild_analysis_outputs();
                true
            }
            AudioToMidiPreviewAction::SetSensitivity(value) => {
                if !value.is_finite() {
                    return false;
                }
                let next = value.clamp(0.0, 1.0);
                if (next - self.params.sensitivity).abs() < 1e-6 {
                    return false;
                }
                self.params.sensitivity = next;
                self.rebuild_analysis_outputs();
                true
            }
            AudioToMidiPreviewAction::SelectQuantizeGrid(grid) => {
                if self.params.quantize_grid == grid {
                    return false;
                }
                self.params.quantize_grid = grid;
                self.rebuild_analysis_outputs();
                true
            }
            AudioToMidiPreviewAction::CycleQuantizeGrid => {
                self.params.quantize_grid = self.params.quantize_grid.next();
                self.rebuild_analysis_outputs();
                true
            }
            AudioToMidiPreviewAction::AdjustQuantizeStrength(delta) => {
                if !delta.is_finite() {
                    return false;
                }
                let next = (self.params.quantize_strength + delta).clamp(0.0, 1.0);
                if (next - self.params.quantize_strength).abs() < 1e-6 {
                    return false;
                }
                self.params.quantize_strength = next;
                self.rebuild_analysis_outputs();
                true
            }
            AudioToMidiPreviewAction::SetQuantizeStrength(value) => {
                if !value.is_finite() {
                    return false;
                }
                let next = value.clamp(0.0, 1.0);
                if (next - self.params.quantize_strength).abs() < 1e-6 {
                    return false;
                }
                self.params.quantize_strength = next;
                self.rebuild_analysis_outputs();
                true
            }
            AudioToMidiPreviewAction::AdjustMinNoteDurationTicks(delta) => {
                let current = self.params.min_note_duration_ticks as i64;
                let next = (current + delta).clamp(
                    MIN_NOTE_DURATION_TICKS_FLOOR as i64,
                    MIN_NOTE_DURATION_TICKS_CEIL as i64,
                ) as u64;
                if next == self.params.min_note_duration_ticks {
                    return false;
                }
                self.params.min_note_duration_ticks = next;
                self.rebuild_analysis_outputs();
                true
            }
            AudioToMidiPreviewAction::SetMaxPolyphony(poly) => {
                let next = poly.clamp(MAX_POLYPHONY_FLOOR, MAX_POLYPHONY_CEIL);
                if next == self.params.max_polyphony {
                    return false;
                }
                self.params.max_polyphony = next;
                self.rebuild_analysis_outputs();
                true
            }
            AudioToMidiPreviewAction::ToggleLayerWaveform => {
                self.params.show_waveform = !self.params.show_waveform;
                true
            }
            AudioToMidiPreviewAction::ToggleLayerTransients => {
                self.params.show_transients = !self.params.show_transients;
                true
            }
            AudioToMidiPreviewAction::ToggleLayerNotes => {
                self.params.show_notes = !self.params.show_notes;
                true
            }
            AudioToMidiPreviewAction::ToggleLayerChords => {
                self.params.show_chord_strip = !self.params.show_chord_strip;
                true
            }
            AudioToMidiPreviewAction::SelectChordSegment(index) => {
                if index >= self.chord_segments.len() {
                    return false;
                }
                self.selected_chord_index = Some(index);
                self.workbench_selected_pad = index % WORKBENCH_CHORD_PAD_COUNT;
                true
            }
            AudioToMidiPreviewAction::SelectPreviewNote(note_id) => {
                let mut found = false;
                for note in &mut self.preview_notes {
                    let is_match = note.id == note_id;
                    note.selected = is_match;
                    if is_match {
                        found = true;
                    }
                }
                if found {
                    self.selected_note_id = Some(note_id);
                }
                found
            }
            AudioToMidiPreviewAction::ReanalyzeAudio => {
                self.analysis_revision = self.analysis_revision.saturating_add(1);
                self.rebuild_analysis_outputs();
                self.status = AnalysisStatus::Ready;
                self.status_notice = COPY_STATUS_REANALYZED.to_string();
                true
            }
            AudioToMidiPreviewAction::CommitToNewMidiTrack => {
                self.committed_track_count = self.committed_track_count.saturating_add(1);
                let note_count = self.preview_notes.len();
                let track_name = format!(
                    "{}（{} #{}）",
                    self.source_clip_name,
                    self.params.mode.label(),
                    self.committed_track_count
                );
                self.status_notice = format!(
                    "{}：{}（共 {} 个音符）",
                    COPY_STATUS_COMMITTED_PREFIX, track_name, note_count
                );
                self.status = AnalysisStatus::Committed {
                    track_name,
                    note_count,
                };
                true
            }
            AudioToMidiPreviewAction::SelectTheme(theme_id) => {
                if self.theme_id == theme_id {
                    return false;
                }
                self.theme_id = theme_id;
                true
            }
            AudioToMidiPreviewAction::SelectWorkbenchChordPad(pad_idx) => {
                if pad_idx >= WORKBENCH_CHORD_PAD_COUNT {
                    return false;
                }
                self.workbench_selected_pad = pad_idx;
                if pad_idx < self.chord_segments.len() {
                    self.selected_chord_index = Some(pad_idx);
                }
                true
            }
            AudioToMidiPreviewAction::ToggleWorkbenchHarmonyDock => {
                self.workbench_harmony_dock_open = !self.workbench_harmony_dock_open;
                true
            }
        }
    }

    pub fn rebuild_analysis_outputs(&mut self) {
        self.transients = build_deterministic_transients(self.params.sensitivity);
        self.preview_notes =
            build_deterministic_preview_notes(self.params, &self.transients, self.selected_note_id);
    }
}

fn quantize_ratio(raw: f32, grid: QuantizeGridOption, strength: f32) -> f32 {
    let clamped = raw.clamp(0.0, 0.99);
    let Some(step) = grid.grid_step_ratio() else {
        return clamped;
    };
    let nearest = (clamped / step).round() * step;
    let s = strength.clamp(0.0, 1.0);
    (clamped + s * (nearest - clamped)).clamp(0.0, 0.99)
}

fn build_deterministic_waveform(columns: usize) -> Vec<WaveformEnvelopeColumn> {
    let count = columns.clamp(16, MAX_WAVEFORM_COLUMNS);
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let t = idx as f32 / count as f32;
        let beat_phase = (t * 16.0).fract();
        let transient_env = (-beat_phase * 5.2).exp();
        let phrase_env = 0.55 + 0.35 * (t * std::f32::consts::TAU * 2.0).sin().abs();
        let harmonic_ripple = 0.16 * (t * std::f32::consts::TAU * 11.0).cos();
        let peak = (0.20 + 0.62 * transient_env * phrase_env + harmonic_ripple).clamp(0.08, 0.96);
        let rms = (peak * 0.58).clamp(0.05, peak);
        out.push(WaveformEnvelopeColumn {
            min_amp: -peak * 0.92,
            max_amp: peak,
            rms,
        });
    }
    out
}

fn build_deterministic_transients(sensitivity: f32) -> Vec<DetectedTransientDto> {
    let threshold = (1.0 - sensitivity.clamp(0.0, 1.0)) * 0.58;
    let total_ticks: u64 = 15_360;
    let pattern: [(f32, DrumHitKind, f32); 24] = [
        (0.000, DrumHitKind::Kick, 0.96),
        (0.032, DrumHitKind::ClosedHiHat, 0.52),
        (0.063, DrumHitKind::Snare, 0.89),
        (0.094, DrumHitKind::ClosedHiHat, 0.48),
        (0.125, DrumHitKind::Kick, 0.93),
        (0.156, DrumHitKind::OpenHiHat, 0.66),
        (0.188, DrumHitKind::Snare, 0.91),
        (0.219, DrumHitKind::MidTom, 0.72),
        (0.250, DrumHitKind::Kick, 0.95),
        (0.281, DrumHitKind::ClosedHiHat, 0.55),
        (0.313, DrumHitKind::Snare, 0.88),
        (0.344, DrumHitKind::ClosedHiHat, 0.44),
        (0.375, DrumHitKind::Kick, 0.92),
        (0.406, DrumHitKind::MidTom, 0.69),
        (0.438, DrumHitKind::Snare, 0.90),
        (0.469, DrumHitKind::OpenHiHat, 0.64),
        (0.500, DrumHitKind::Kick, 0.97),
        (0.563, DrumHitKind::Snare, 0.87),
        (0.625, DrumHitKind::Kick, 0.91),
        (0.688, DrumHitKind::Snare, 0.90),
        (0.750, DrumHitKind::Kick, 0.94),
        (0.813, DrumHitKind::Snare, 0.86),
        (0.875, DrumHitKind::MidTom, 0.75),
        (0.938, DrumHitKind::OpenHiHat, 0.70),
    ];

    let mut out = Vec::with_capacity(pattern.len());
    for (idx, (pos, kind, strength)) in pattern.iter().copied().enumerate() {
        if strength >= threshold {
            let velocity = (38.0 + strength * 89.0).round().clamp(1.0, 127.0) as u8;
            out.push(DetectedTransientDto {
                id: (idx as u32) + 1,
                position_ratio: pos,
                strength,
                drum_kind: kind,
                velocity,
                tick: (pos * total_ticks as f32).round() as u64,
            });
        }
    }
    out
}

fn build_deterministic_preview_notes(
    params: PreviewParamState,
    transients: &[DetectedTransientDto],
    selected_note_id: Option<u32>,
) -> Vec<PreviewMidiNoteDto> {
    let min_dur_ratio = (params.min_note_duration_ticks as f32 / 15_360.0).clamp(0.008, 0.08);
    let mut notes = Vec::with_capacity(MAX_PREVIEW_NOTES);

    match params.mode {
        ConversionMode::Drums => {
            for hit in transients.iter().take(MAX_PREVIEW_NOTES) {
                let q_start = quantize_ratio(
                    hit.position_ratio,
                    params.quantize_grid,
                    params.quantize_strength,
                );
                let dur = min_dur_ratio.max(0.018);
                notes.push(PreviewMidiNoteDto {
                    id: hit.id,
                    pitch: hit.drum_kind.gm_pitch(),
                    start_ratio: q_start,
                    duration_ratio: dur.min(1.0 - q_start),
                    velocity: hit.velocity,
                    voice_index: 0,
                    selected: selected_note_id == Some(hit.id),
                });
            }
        }
        ConversionMode::Melody => {
            let melody_pitches: [u8; 16] = [
                64, 67, 69, 72, 71, 69, 67, 64, 65, 69, 72, 74, 72, 71, 67, 64,
            ];
            let step = 1.0 / melody_pitches.len() as f32;
            let count = ((params.sensitivity * 10.0).round() as usize + 6).clamp(6, 16);
            for (idx, pitch) in melody_pitches.iter().copied().take(count).enumerate() {
                let raw_start = idx as f32 * step + if idx % 2 == 1 { 0.004 } else { -0.002 };
                let q_start =
                    quantize_ratio(raw_start, params.quantize_grid, params.quantize_strength);
                let dur = (step * 0.82).max(min_dur_ratio).min(1.0 - q_start);
                let id = (idx as u32) + 1;
                notes.push(PreviewMidiNoteDto {
                    id,
                    pitch,
                    start_ratio: q_start,
                    duration_ratio: dur,
                    velocity: (88 + (idx % 4) * 9).min(124) as u8,
                    voice_index: 0,
                    selected: selected_note_id == Some(id),
                });
            }
        }
        ConversionMode::Harmony => {
            let voicings: [[u8; 4]; 16] = [
                [48, 60, 64, 67],
                [48, 60, 64, 71],
                [45, 60, 64, 69],
                [45, 57, 64, 67],
                [41, 57, 60, 65],
                [41, 57, 60, 64],
                [43, 59, 62, 67],
                [43, 59, 62, 65],
                [48, 60, 64, 67],
                [50, 62, 65, 69],
                [43, 59, 62, 65],
                [45, 60, 64, 69],
                [41, 57, 60, 64],
                [43, 59, 62, 67],
                [43, 59, 65, 67],
                [48, 60, 64, 71],
            ];
            let voices = usize::from(params.max_polyphony.clamp(1, 4));
            let seg_w = 1.0 / voicings.len() as f32;
            let mut next_id: u32 = 1;
            for (seg_idx, chord_pitches) in voicings.iter().enumerate() {
                let raw_start = seg_idx as f32 * seg_w + 0.002;
                let q_start =
                    quantize_ratio(raw_start, params.quantize_grid, params.quantize_strength);
                let dur = (seg_w * 0.88).max(min_dur_ratio).min(1.0 - q_start);
                for (voice_idx, pitch) in chord_pitches.iter().copied().take(voices).enumerate() {
                    if notes.len() >= MAX_PREVIEW_NOTES {
                        break;
                    }
                    let id = next_id;
                    next_id += 1;
                    notes.push(PreviewMidiNoteDto {
                        id,
                        pitch,
                        start_ratio: q_start,
                        duration_ratio: dur,
                        velocity: (84 + voice_idx * 8).min(122) as u8,
                        voice_index: voice_idx as u8,
                        selected: selected_note_id == Some(id),
                    });
                }
            }
        }
    }

    notes
}

fn build_deterministic_chord_segments() -> Vec<RecognizedChordSegmentDto> {
    let entries: [(&str, &str, &str, f32, ChordHarmonicRole); 16] = [
        ("C", "C 大三和弦", "I", 0.96, ChordHarmonicRole::Tonic),
        (
            "Cmaj7",
            "C 大七和弦",
            "Imaj7",
            0.94,
            ChordHarmonicRole::Tonic,
        ),
        ("Am", "A 小三和弦", "vi", 0.92, ChordHarmonicRole::Tonic),
        ("Am7", "A 小七和弦", "vi7", 0.89, ChordHarmonicRole::Tonic),
        (
            "F",
            "F 大三和弦",
            "IV",
            0.95,
            ChordHarmonicRole::Subdominant,
        ),
        (
            "Fmaj7",
            "F 大七和弦",
            "IVmaj7",
            0.91,
            ChordHarmonicRole::Subdominant,
        ),
        ("G", "G 大三和弦", "V", 0.97, ChordHarmonicRole::Dominant),
        ("G7", "G 属七和弦", "V7", 0.93, ChordHarmonicRole::Dominant),
        ("C", "C 大三和弦", "I", 0.95, ChordHarmonicRole::Tonic),
        (
            "Dm7",
            "D 小七和弦",
            "ii7",
            0.88,
            ChordHarmonicRole::Subdominant,
        ),
        ("G7", "G 属七和弦", "V7", 0.92, ChordHarmonicRole::Dominant),
        (
            "E7",
            "E 属七和弦",
            "V7/vi",
            0.84,
            ChordHarmonicRole::Borrowed,
        ),
        (
            "Fm7",
            "F 小七和弦",
            "iv7",
            0.81,
            ChordHarmonicRole::Borrowed,
        ),
        (
            "Gsus4",
            "G 挂四和弦",
            "Vsus4",
            0.86,
            ChordHarmonicRole::Dominant,
        ),
        ("G7", "G 属七和弦", "V7", 0.94, ChordHarmonicRole::Dominant),
        (
            "Cmaj7",
            "C 大七和弦",
            "Imaj7",
            0.98,
            ChordHarmonicRole::Tonic,
        ),
    ];

    let step = 1.0 / entries.len() as f32;
    entries
        .iter()
        .enumerate()
        .map(
            |(idx, (sym, zh, roman, conf, role))| RecognizedChordSegmentDto {
                id: (idx as u32) + 1,
                start_ratio: idx as f32 * step,
                end_ratio: (idx as f32 + 1.0) * step,
                symbol: (*sym).to_string(),
                zh_label: (*zh).to_string(),
                roman_numeral: (*roman).to_string(),
                confidence: *conf,
                harmonic_role: *role,
            },
        )
        .collect()
}

fn build_deterministic_workbench_pads() -> Vec<WorkbenchChordPadSummary> {
    let entries: [(&str, &str, ChordHarmonicRole, WorkbenchPadPlayBadge, u8); 16] = [
        (
            "C",
            "I",
            ChordHarmonicRole::Tonic,
            WorkbenchPadPlayBadge::Block,
            0,
        ),
        (
            "Dm7",
            "ii7",
            ChordHarmonicRole::Subdominant,
            WorkbenchPadPlayBadge::Arp,
            2,
        ),
        (
            "Em7",
            "iii7",
            ChordHarmonicRole::Tonic,
            WorkbenchPadPlayBadge::Strum,
            3,
        ),
        (
            "Fmaj7",
            "IVmaj7",
            ChordHarmonicRole::Subdominant,
            WorkbenchPadPlayBadge::Block,
            2,
        ),
        (
            "G7",
            "V7",
            ChordHarmonicRole::Dominant,
            WorkbenchPadPlayBadge::Rhythm,
            3,
        ),
        (
            "Am7",
            "vi7",
            ChordHarmonicRole::Tonic,
            WorkbenchPadPlayBadge::Arp,
            2,
        ),
        (
            "Bm7b5",
            "viiø7",
            ChordHarmonicRole::Dominant,
            WorkbenchPadPlayBadge::Block,
            4,
        ),
        (
            "Cmaj7",
            "Imaj7",
            ChordHarmonicRole::Tonic,
            WorkbenchPadPlayBadge::Strum,
            1,
        ),
        (
            "A7",
            "V7/ii",
            ChordHarmonicRole::Borrowed,
            WorkbenchPadPlayBadge::Block,
            3,
        ),
        (
            "D7",
            "V7/V",
            ChordHarmonicRole::Borrowed,
            WorkbenchPadPlayBadge::Rhythm,
            2,
        ),
        (
            "E7",
            "V7/vi",
            ChordHarmonicRole::Borrowed,
            WorkbenchPadPlayBadge::Strum,
            3,
        ),
        (
            "Fm7",
            "iv7",
            ChordHarmonicRole::Borrowed,
            WorkbenchPadPlayBadge::Arp,
            2,
        ),
        (
            "Abmaj7",
            "bVImaj7",
            ChordHarmonicRole::Borrowed,
            WorkbenchPadPlayBadge::Block,
            4,
        ),
        (
            "Bb7",
            "bVII7",
            ChordHarmonicRole::Borrowed,
            WorkbenchPadPlayBadge::Rhythm,
            3,
        ),
        (
            "Gsus4",
            "Vsus4",
            ChordHarmonicRole::Dominant,
            WorkbenchPadPlayBadge::Strum,
            2,
        ),
        (
            "Cadd9",
            "Iadd9",
            ChordHarmonicRole::Tonic,
            WorkbenchPadPlayBadge::Arp,
            1,
        ),
    ];

    entries
        .iter()
        .enumerate()
        .map(
            |(idx, (sym, roman, role, badge, shift))| WorkbenchChordPadSummary {
                slot_index: idx,
                symbol: (*sym).to_string(),
                roman_numeral: (*roman).to_string(),
                role: *role,
                play_badge: *badge,
                semitone_shift: *shift,
            },
        )
        .collect()
}
