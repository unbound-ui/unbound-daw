pub mod a11y_keyboard;
pub mod amp_pedalboard_studio;
pub mod arrangement_ergonomics;
pub mod arranger_track;
pub mod audio_to_midi_preview_ui;
pub mod audio_to_patch;
pub mod audio_widgets;
pub mod audition_deck_ui;
pub mod automation_pro;
pub mod automix;
pub mod bounce_queue_console_ui;
pub mod collab_proposal_review;
pub mod command_palette;
pub mod comping;
pub mod console_strip_ui;
pub mod content_browser;
pub mod control_room_ui;
pub mod crash_recovery_ui;
pub mod design_system;
pub mod dsp_curves;
pub mod eq_dynamics_panel;
pub mod file_dialog;
pub mod folder_vca;
pub mod foley_variation_panel_ui;
pub mod freeze_panel;
pub mod freeze_rollback;
pub mod groove_pool;
pub mod hardware_prefs;
pub mod harmony_studio_ui;
pub mod headphone_cue_ui;
pub mod i18n;
pub mod keymap_studio;
pub mod layout;
pub mod macro_mod_ui;
pub mod mastering_rack;
pub mod meters;
pub mod midi_compose_pro;
pub mod midi_fx_rack;
pub mod mix_ergonomics;
pub mod mixer;
pub mod mpe_expression;
pub mod onboarding_tour;
pub mod perf_export_hud;
pub mod piano_roll;
pub mod piano_roll_compose;
pub mod piano_roll_expr;
pub mod piano_roll_lanes;
pub mod project_archive;
pub mod project_health_heatmap_ui;
pub mod project_ux;
pub mod release_hub;
pub mod render_culling_lod;
pub mod render_frame_guard;
pub mod render_hidpi_snap;
pub mod render_layer_cache;
pub mod render_perf_inspector;
pub mod sampler_matrix;
pub mod session_view;
pub mod shortcuts;
pub mod sidechain_routing;
pub mod sound_library_browser_ui;
pub mod stage_mode;
pub mod step_sequencer;
pub mod streaming_delivery;
pub mod studio_theme;
pub mod studio_transport;
pub mod synth_visualizers;
pub mod tape_machine_ui;
pub mod template_studio;
pub mod tempo_track;
pub mod timeline;
pub mod timeline_clip_ops;
pub mod timeline_elastic;
pub mod timeline_nav;
pub mod track_batch;
pub mod track_header_pro;
pub mod tracks;
pub mod transport;
pub mod viewmodel;
pub mod visualizers;
pub mod welcome_hub;
pub mod whitebox;
pub mod workspace_ergonomics;
pub mod workspace_shell;

use std::collections::BTreeMap;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, ScrollViewConfig,
    TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::acoustic::ExportAcousticSummary;
use unbound_daw_core::audio_clip::WaveformPeaks;
use unbound_daw_core::audio_record::{AudioInputDeviceInfo, AudioRecordState};
use unbound_daw_core::audio_to_patch::AudioToPatchSessionSnapshot;
use unbound_daw_core::automix::AutoMixSessionSnapshot;
use unbound_daw_core::autosave::RecoveryCandidate;
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::midi_record::MidiRecordingSnapshot;
use unbound_daw_core::model::Project;
use unbound_daw_core::preset_library::{PresetCatalog, PresetKind, PresetQuery, PresetSummary};
use unbound_ui::math::Vec2;
use unbound_ui::theme::{ThemeKind, Token};

use crate::app::DawAppState;
use crate::bridge::SynthParamKey;
use crate::views::audio_widgets::{
    AudioWidgetShowcaseState, AudioWidgetViewportMetrics, build_audio_widgets_showcase,
};
use crate::views::command_palette::{
    CommandPaletteMode, CommandPaletteState, CommandPaletteViewportMetrics,
    build_command_palette_layer, resolve_palette_text_input_field_kind,
};
use crate::views::content_browser::{
    ContentBrowserViewState, ContentBrowserViewportMetrics, build_content_browser_view,
};
use crate::views::dsp_curves::{
    DspCurvesViewportMetrics, DspCurvesWorkspaceState, build_dsp_curves_workspace,
};
use crate::views::freeze_panel::FreezeWorkspaceState;
use crate::views::layout::{
    BottomDrawerTab, WorkspaceLayoutState, build_collab_strip_for_budget,
    build_recovery_banner_for_viewport, build_toast_capsule_for_width,
    compute_collab_and_toast_budgets,
};
use crate::views::mastering_rack::{
    MasteringRackViewState, MasteringRackViewportMetrics, build_mastering_rack_view,
};
use crate::views::meters::{StereoMeterHoldState, WorkspaceTelemetry};
use crate::views::mixer::{MixerPanoramaProps, MixerViewState, build_mixer_panorama_panel};
use crate::views::piano_roll_compose::{
    ComposeCanvasProps, PianoRollComposeState, build_piano_roll_compose_panel,
};
use crate::views::piano_roll_expr::{
    PianoRollExprState, PianoRollExprViewProps, build_piano_roll_expr_panel,
    collect_expression_nodes,
};
use crate::views::piano_roll_lanes::{
    MultiChannelExprState, PianoRollLanesViewProps, build_piano_roll_lanes_panel,
};
use crate::views::project_ux::{MidiHotplugNotice, ProjectBundleUiSummary};
use crate::views::render_frame_guard::FrameBudgetGuard;
use crate::views::render_layer_cache::LayeredDrawCache;
use crate::views::render_perf_inspector::{
    RenderPerfInspectorAction, RenderPerfInspectorState, RenderPerfInspectorViewportMetrics,
    build_render_perf_inspector_view,
};
use crate::views::sampler_matrix::{
    SamplerMatrixViewProps, SamplerMatrixViewState, build_sampler_matrix_panel,
};
use crate::views::shortcuts::{TextInputFieldKind, TextInputFocusTracker};
use crate::views::studio_theme::StudioThemeManager;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::switcher_view::build_compact_theme_switcher;
use crate::views::studio_transport::{
    DEFAULT_STUDIO_BUFFER_FRAMES, StudioStatusBarProps, StudioTransportProps, StudioTransportState,
    build_studio_status_bar, build_studio_transport_bar,
};
use crate::views::tempo_track::TempoTrackViewState;
use crate::views::timeline_clip_ops::{TimelineClipOpsState, build_timeline_clip_ops_overlay_view};
use crate::views::timeline_elastic::{
    ElasticClipOverlayModel, TimelineElasticState, TimelineElasticViewProps,
    build_timeline_elastic_panel,
};
use crate::views::timeline_nav::{
    TimelineNavState, TimelineNavViewportMetrics, build_timeline_nav_bar,
};
use crate::views::track_header_pro::{
    TrackHeaderProState, TrackHeaderViewportMetrics, build_track_header_pro_panel,
};
use crate::views::tracks::is_dark_theme;
use crate::views::viewmodel::{FrameInvalidationTracker, PianoRollViewState, TimelineViewState};
use crate::views::visualizers::{
    VisualizerSuiteState, VisualizerViewportMetrics, build_visualizer_suite_view,
};
use crate::views::welcome_hub::{
    WelcomeHubState, WelcomeHubViewportMetrics, build_welcome_hub_view,
};
use crate::views::workspace_shell::{
    BottomDrawerGroup, KEY_BROWSER_FILTER_INPUT, ViewportSpec, WorkspaceShellState,
    build_workspace_shell_with_chrome,
};

const fn daw_key(name: &str) -> u64 {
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

pub const KEY_SHELL_ROOT: u64 = daw_key("daw_shell_root");
pub const KEY_TRANSPORT_BAR: u64 = daw_key("daw_transport_bar");
pub const KEY_TRANSPORT_PROJECT_GROUP: u64 = daw_key("daw_transport_project_group");
pub const KEY_TRANSPORT_MIDI_GROUP: u64 = daw_key("daw_transport_midi_group");
pub const KEY_TRANSPORT_TEMPO_GROUP: u64 = daw_key("daw_transport_tempo_group");
pub const KEY_TRANSPORT_EDIT_GROUP: u64 = daw_key("daw_transport_edit_group");
pub const KEY_OPEN_PROJECT_BTN: u64 = daw_key("daw_open_project_btn");
pub const KEY_SAVE_PROJECT_BTN: u64 = daw_key("daw_save_project_btn");
pub const KEY_PROJECT_ARCHIVE_BTN: u64 = daw_key("daw_project_archive_btn");
pub const KEY_HARDWARE_PREFS_BTN: u64 = daw_key("daw_hardware_prefs_btn");
pub const KEY_COLLAB_REVIEW_BTN: u64 = daw_key("daw_collab_review_btn");
pub const KEY_M8_MODAL_OVERLAY: u64 = daw_key("daw_m8_modal_overlay");
pub const KEY_M8_MODAL_CLOSE_BTN: u64 = daw_key("daw_m8_modal_close_btn");
pub const KEY_PLAY_BTN: u64 = daw_key("daw_play_btn");
pub const KEY_STOP_BTN: u64 = daw_key("daw_stop_btn");
pub const KEY_LOOP_BTN: u64 = daw_key("daw_loop_btn");
pub const KEY_RECORD_BTN: u64 = daw_key("daw_record_btn");
pub const KEY_RECORD_MODE_BTN: u64 = daw_key("daw_record_mode_btn");
pub const KEY_MIDI_PORT_BTN: u64 = daw_key("daw_midi_port_btn");
pub const KEY_AUDIO_INPUT_BTN: u64 = daw_key("daw_audio_input_btn");
pub const KEY_BPM_DOWN_BTN: u64 = daw_key("daw_bpm_down_btn");
pub const KEY_BPM_UP_BTN: u64 = daw_key("daw_bpm_up_btn");
pub const KEY_UNDO_BTN: u64 = daw_key("daw_undo_btn");
pub const KEY_REDO_BTN: u64 = daw_key("daw_redo_btn");
pub const KEY_EXPORT_BTN: u64 = daw_key("daw_export_btn");
pub const KEY_STATUS_RENDER_PERF_BTN: u64 = daw_key("daw_status_render_perf_btn");
pub const KEY_STREAMING_DELIVERY_BTN: u64 = daw_key("daw_streaming_delivery_btn");
pub const KEY_THEME_SEGMENTED: u64 = daw_key("daw_theme_segmented");

pub const KEY_WORKSPACE_ROW: u64 = daw_key("daw_workspace_row");
pub const KEY_TRACKS_CARD: u64 = daw_key("daw_tracks_card");
pub const KEY_PATTERN_CANVAS: u64 = daw_key("daw_pattern_canvas");
pub const KEY_WHITEBOX_CARD: u64 = daw_key("daw_whitebox_card");
pub const KEY_METERS_CARD: u64 = daw_key("daw_meters_card");
pub const KEY_METERS_CANVAS: u64 = daw_key("daw_meters_canvas");
pub const KEY_STATUS_BAR: u64 = daw_key("daw_status_bar");

pub const KEY_SYNTH_CUTOFF: u64 = daw_key("daw_synth_cutoff");
pub const KEY_SYNTH_RESONANCE: u64 = daw_key("daw_synth_resonance");
pub const KEY_SYNTH_ATTACK: u64 = daw_key("daw_synth_attack");
pub const KEY_SYNTH_DECAY: u64 = daw_key("daw_synth_decay");
pub const KEY_SYNTH_SUSTAIN: u64 = daw_key("daw_synth_sustain");
pub const KEY_SYNTH_RELEASE: u64 = daw_key("daw_synth_release");

pub const KEY_PROJECT_TITLE_INPUT: u64 = daw_key("daw_project_title_input");
pub const KEY_PARAM_NUMERIC_INPUT: u64 = daw_key("daw_param_numeric_input");
pub const KEY_TEMPO_BPM_INPUT: u64 = daw_key("daw_tempo_bpm_input");
pub const KEY_CLIP_RENAME_INPUT: u64 = daw_key("daw_clip_rename_input");
pub const KEY_WELCOME_SEARCH_INPUT: u64 = daw_key("daw_welcome_search_input");

const TRACK_RENAME_INPUT_KEY_MASK: u64 = 0x5452_4E4D_0000_0000;
const INLINE_NUMERIC_INPUT_KEY_MASK: u64 = 0x494E_4C4E_0000_0000;

pub const fn track_rename_input_key(track_id: u64) -> u64 {
    TRACK_RENAME_INPUT_KEY_MASK | (track_id & 0x0000_0000_FFFF_FFFF)
}

pub const fn is_track_rename_input_key(widget_key: u64) -> bool {
    (widget_key & 0xFFFF_FFFF_0000_0000) == TRACK_RENAME_INPUT_KEY_MASK
}

pub const fn inline_numeric_input_key(widget_id: u64) -> u64 {
    INLINE_NUMERIC_INPUT_KEY_MASK | (widget_id & 0x0000_0000_FFFF_FFFF)
}

pub const fn is_inline_numeric_input_key(widget_key: u64) -> bool {
    (widget_key & 0xFFFF_FFFF_0000_0000) == INLINE_NUMERIC_INPUT_KEY_MASK
}

pub const fn resolve_text_input_field_kind(widget_key: u64) -> Option<TextInputFieldKind> {
    if let Some(kind) = resolve_palette_text_input_field_kind(widget_key) {
        return Some(kind);
    }
    if widget_key == KEY_PROJECT_TITLE_INPUT {
        Some(TextInputFieldKind::ProjectTitle)
    } else if widget_key == KEY_PARAM_NUMERIC_INPUT
        || widget_key == KEY_TEMPO_BPM_INPUT
        || is_inline_numeric_input_key(widget_key)
    {
        Some(TextInputFieldKind::ParamNumericInput)
    } else if widget_key == KEY_BROWSER_FILTER_INPUT || widget_key == KEY_WELCOME_SEARCH_INPUT {
        Some(TextInputFieldKind::SearchFilter)
    } else if widget_key == KEY_CLIP_RENAME_INPUT || is_track_rename_input_key(widget_key) {
        Some(TextInputFieldKind::TrackRename)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveWorkspacePane {
    #[default]
    Timeline,
    PianoRoll,
    Mixer,
    DspCurves,
    WelcomeHub,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DawAction {
    TogglePlay,
    Stop,
    ToggleLoop,
    AdjustBpmMilli(i32),
    Undo,
    Redo,
    ExportWav,
    SetThemeIndex(usize),
    SelectTrack(usize),
    ToggleTrackMute(usize),
    ToggleTrackSolo(usize),
    SetSynthParam { key: SynthParamKey, value: f32 },
}

#[derive(Debug, Clone)]
pub struct PresetBrowserUiState {
    pub catalog: PresetCatalog,
    pub selected_preset_id: Option<String>,
    pub active_kind_filter: Option<PresetKind>,
    pub search_text: String,
    pub status_message: String,
}

impl Default for PresetBrowserUiState {
    fn default() -> Self {
        let catalog = PresetCatalog::with_factory_m7()
            .or_else(|_| PresetCatalog::with_builtins())
            .unwrap_or_else(|_| PresetCatalog::new());
        let selected_preset_id = catalog
            .list_all()
            .first()
            .map(|p| p.id.as_str().to_string());
        Self {
            catalog,
            selected_preset_id,
            active_kind_filter: None,
            search_text: String::new(),
            status_message: "预设库已就绪".to_string(),
        }
    }
}

impl PresetBrowserUiState {
    pub fn filtered_presets(&self) -> Vec<PresetSummary> {
        let mut query = PresetQuery::default();
        if let Some(kind) = self.active_kind_filter {
            query.kind = Some(kind);
        }
        if !self.search_text.trim().is_empty() {
            query.keyword = Some(self.search_text.trim().to_string());
        }
        self.catalog.search(&query)
    }

    pub fn preset_count(&self) -> usize {
        self.catalog.len()
    }
}

#[derive(Debug, Clone)]
pub struct WorkspaceViewState {
    pub active_pane: ActiveWorkspacePane,
    pub layout: WorkspaceLayoutState,
    pub shell: WorkspaceShellState,
    pub studio_theme: StudioThemeManager,
    pub studio_transport: StudioTransportState,
    pub command_palette: CommandPaletteState,
    pub welcome_hub: WelcomeHubState,
    pub welcome_hub_visible: bool,
    pub timeline_nav: TimelineNavState,
    pub timeline_clip_ops: TimelineClipOpsState,
    pub track_header_pro: TrackHeaderProState,
    pub piano_roll_compose: PianoRollComposeState,
    pub piano_roll_lanes: MultiChannelExprState,
    pub mixer_panorama: MixerViewState,
    pub visualizer_suite: VisualizerSuiteState,
    pub dsp_curves: DspCurvesWorkspaceState,
    pub audio_widgets: AudioWidgetShowcaseState,
    pub timeline: TimelineViewState,
    pub piano_roll: PianoRollViewState,
    pub meter_hold: StereoMeterHoldState,
    pub telemetry: WorkspaceTelemetry,
    pub invalidation: FrameInvalidationTracker,
    pub render_cache: LayeredDrawCache,
    pub frame_guard: FrameBudgetGuard,
    pub render_inspector: RenderPerfInspectorState,
    pub pending_collab_changes: usize,
    pub collab_ab_preview_active: bool,
    pub diff_overlay: Option<DiffOverlaySnapshot>,
    pub audio_to_patch: Option<AudioToPatchSessionSnapshot>,
    pub recovery_candidate: Option<RecoveryCandidate>,
    pub waveform_peaks: BTreeMap<AudioAssetId, WaveformPeaks>,
    pub midi_recording: Option<MidiRecordingSnapshot>,
    pub automix: Option<AutoMixSessionSnapshot>,
    pub text_input_focus: TextInputFocusTracker,
    pub project_bundle: ProjectBundleUiSummary,
    pub audio_record_state: AudioRecordState,
    pub audio_input_devices: Vec<AudioInputDeviceInfo>,
    pub selected_audio_input_id: Option<String>,
    pub last_midi_hotplug: Option<MidiHotplugNotice>,
    pub tempo_track: TempoTrackViewState,
    pub last_export_summary: Option<ExportAcousticSummary>,
    pub freeze_ui: FreezeWorkspaceState,
    pub piano_roll_expr: PianoRollExprState,
    pub timeline_elastic: TimelineElasticState,
    pub sampler_matrix: SamplerMatrixViewState,
    pub mastering_rack: MasteringRackViewState,
    pub tape_console_studio: tape_console_studio_ui::TapeConsoleStudioWorkspaceState,
    pub polyrhythm_studio: polyrhythm_studio_ui::PolyrhythmStudioWorkspaceState,
    pub granular_morph_studio: granular_morph_studio_ui::GranularMorphStudioWorkspaceState,
    pub spectral_dynamics_studio: spectral_dynamics_studio_ui::SpectralDynamicsStudioWorkspaceState,
    pub physical_model_studio: physical_model_studio_ui::PhysicalModelStudioWorkspaceState,
    pub modfx_studio: modfx_studio_ui::ModFxStudioWorkspaceState,
    pub fm_additive_studio: fm_additive_studio_ui::FmAdditiveStudioWorkspaceState,
    pub vocal_pitch_harmony_studio:
        vocal_pitch_harmony_studio_ui::VocalPitchHarmonyStudioWorkspaceState,
    pub drum_trigger_studio: drum_trigger_studio_ui::DrumTriggerStudioWorkspaceState,
    pub film_scoring_studio: film_scoring_studio_ui::FilmScoringStudioWorkspaceState,
    pub dj_stem_studio: dj_stem_studio_ui::DjStemStudioWorkspaceState,
    pub multiband_saturator_studio:
        multiband_saturator_studio_ui::MultibandSaturatorStudioWorkspaceState,
    pub vocoder_studio: vocoder_studio_ui::VocoderStudioWorkspaceState,
    pub electric_piano_studio: electric_piano_studio_ui::ElectricPianoStudioWorkspaceState,
    pub tonewheel_organ_studio: tonewheel_organ_studio_ui::TonewheelOrganStudioWorkspaceState,
    pub analog_filterbank_studio: analog_filterbank_studio_ui::AnalogFilterbankStudioWorkspaceState,
    pub acoustic_drum_studio: acoustic_drum_studio_ui::AcousticDrumStudioWorkspaceState,
    pub control_surface_studio: control_surface_studio_ui::ControlSurfaceStudioWorkspaceState,
    pub broadcast_loudness_studio:
        broadcast_loudness_studio_ui::BroadcastLoudnessStudioWorkspaceState,
    pub session_studio: session_studio_ui::SessionStudioWorkspaceState,
    pub guitar_tab_studio: guitar_tab_studio_ui::GuitarTabStudioWorkspaceState,
    pub control_room_studio: control_room_studio_ui::ControlRoomStudioWorkspaceState,
    pub sound_library_studio: sound_library_studio_ui::SoundLibraryStudioWorkspaceState,
    pub expression_map_studio: expression_map_studio_ui::ExpressionMapStudioWorkspaceState,
    pub tuning_studio: tuning_studio_ui::TuningStudioWorkspaceState,
    pub spatial_studio: spatial_studio_ui::SpatialStudioWorkspaceState,
    pub instrument_builder_studio:
        instrument_builder_studio_ui::InstrumentBuilderStudioWorkspaceState,
    pub adaptive_music_studio: adaptive_music_studio_ui::AdaptiveMusicStudioWorkspaceState,
    pub preset_browser: PresetBrowserUiState,
    pub content_browser: ContentBrowserViewState,
    pub perf_export_hud: perf_export_hud::PerfExportHudState,
    pub modular_studio: modular_studio_view::ModularStudioState,
    pub spatial_reverb_studio: spatial_reverb_studio_view::SpatialReverbStudioState,
    pub streaming_delivery: streaming_delivery::StreamingDeliveryWizardState,
    pub m6: crate::views::groove_pool::M6WorkspaceViewState,
    pub hardware_prefs: hardware_prefs::HardwarePrefsViewState,
    pub project_archive: project_archive::ProjectArchiveViewState,
    pub collab_proposal_review: collab_proposal_review::ProposalReviewState,
}

impl Default for WorkspaceViewState {
    fn default() -> Self {
        let audio_widgets = AudioWidgetShowcaseState::new(ThemeKind::Dark)
            .expect("default audio widgets showcase must initialize");
        Self {
            active_pane: ActiveWorkspacePane::Timeline,
            layout: WorkspaceLayoutState::default(),
            shell: WorkspaceShellState::default(),
            studio_theme: StudioThemeManager::new(StudioThemeId::default()),
            studio_transport: StudioTransportState::default(),
            command_palette: CommandPaletteState::default(),
            welcome_hub: WelcomeHubState::default(),
            welcome_hub_visible: false,
            timeline_nav: TimelineNavState::default(),
            timeline_clip_ops: TimelineClipOpsState::default(),
            track_header_pro: TrackHeaderProState::default(),
            piano_roll_compose: PianoRollComposeState::default(),
            piano_roll_lanes: MultiChannelExprState::default(),
            mixer_panorama: MixerViewState::panorama(),
            visualizer_suite: VisualizerSuiteState::default(),
            dsp_curves: DspCurvesWorkspaceState::default(),
            audio_widgets,
            timeline: TimelineViewState::default(),
            piano_roll: PianoRollViewState::default(),
            meter_hold: StereoMeterHoldState::default(),
            telemetry: WorkspaceTelemetry::default(),
            invalidation: FrameInvalidationTracker::default(),
            render_cache: LayeredDrawCache::with_default_config(),
            frame_guard: FrameBudgetGuard::for_60fps(),
            render_inspector: {
                let mut inspector = RenderPerfInspectorState::new(
                    crate::views::studio_theme::ssot::DawThemeId::Dark,
                );
                let _ = inspector.apply_action(RenderPerfInspectorAction::SetExpanded(false));
                inspector
            },
            pending_collab_changes: 0,
            collab_ab_preview_active: false,
            diff_overlay: None,
            audio_to_patch: None,
            recovery_candidate: None,
            waveform_peaks: BTreeMap::new(),
            midi_recording: None,
            automix: None,
            text_input_focus: TextInputFocusTracker::default(),
            project_bundle: ProjectBundleUiSummary::default(),
            audio_record_state: AudioRecordState::default(),
            audio_input_devices: Vec::new(),
            selected_audio_input_id: None,
            last_midi_hotplug: None,
            tempo_track: TempoTrackViewState::default(),
            last_export_summary: None,
            freeze_ui: FreezeWorkspaceState::default(),
            streaming_delivery: Default::default(),
            hardware_prefs: hardware_prefs::HardwarePrefsViewState::default(),
            project_archive: project_archive::ProjectArchiveViewState::default(),
            collab_proposal_review: collab_proposal_review::ProposalReviewState::default(),
            piano_roll_expr: PianoRollExprState::default(),
            timeline_elastic: TimelineElasticState::default(),
            sampler_matrix: SamplerMatrixViewState::default(),
            mastering_rack: MasteringRackViewState::default(),
            tape_console_studio: tape_console_studio_ui::TapeConsoleStudioWorkspaceState::default(),
            polyrhythm_studio: polyrhythm_studio_ui::PolyrhythmStudioWorkspaceState::default(),
            granular_morph_studio:
                granular_morph_studio_ui::GranularMorphStudioWorkspaceState::default(),
            spectral_dynamics_studio:
                spectral_dynamics_studio_ui::SpectralDynamicsStudioWorkspaceState::default(),
            physical_model_studio:
                physical_model_studio_ui::PhysicalModelStudioWorkspaceState::default(),
            modfx_studio: modfx_studio_ui::ModFxStudioWorkspaceState::default(),
            fm_additive_studio: fm_additive_studio_ui::FmAdditiveStudioWorkspaceState::default(),
            vocal_pitch_harmony_studio:
                vocal_pitch_harmony_studio_ui::VocalPitchHarmonyStudioWorkspaceState::default(),
            drum_trigger_studio: drum_trigger_studio_ui::DrumTriggerStudioWorkspaceState::default(),
            film_scoring_studio: film_scoring_studio_ui::FilmScoringStudioWorkspaceState::default(),
            dj_stem_studio: dj_stem_studio_ui::DjStemStudioWorkspaceState::default(),
            multiband_saturator_studio:
                multiband_saturator_studio_ui::MultibandSaturatorStudioWorkspaceState::default(),
            vocoder_studio: vocoder_studio_ui::VocoderStudioWorkspaceState::default(),
            electric_piano_studio:
                electric_piano_studio_ui::ElectricPianoStudioWorkspaceState::default(),
            tonewheel_organ_studio:
                tonewheel_organ_studio_ui::TonewheelOrganStudioWorkspaceState::default(),
            analog_filterbank_studio:
                analog_filterbank_studio_ui::AnalogFilterbankStudioWorkspaceState::default(),
            acoustic_drum_studio:
                acoustic_drum_studio_ui::AcousticDrumStudioWorkspaceState::default(),
            control_surface_studio:
                control_surface_studio_ui::ControlSurfaceStudioWorkspaceState::default(),
            broadcast_loudness_studio:
                broadcast_loudness_studio_ui::BroadcastLoudnessStudioWorkspaceState::default(),
            session_studio: session_studio_ui::SessionStudioWorkspaceState::default(),
            guitar_tab_studio: guitar_tab_studio_ui::GuitarTabStudioWorkspaceState::default(),
            control_room_studio: control_room_studio_ui::ControlRoomStudioWorkspaceState::default(),
            sound_library_studio:
                sound_library_studio_ui::SoundLibraryStudioWorkspaceState::default(),
            expression_map_studio:
                expression_map_studio_ui::ExpressionMapStudioWorkspaceState::default(),
            tuning_studio: tuning_studio_ui::TuningStudioWorkspaceState::default(),
            spatial_studio: spatial_studio_ui::SpatialStudioWorkspaceState::default(),
            instrument_builder_studio:
                instrument_builder_studio_ui::InstrumentBuilderStudioWorkspaceState::default(),
            adaptive_music_studio:
                adaptive_music_studio_ui::AdaptiveMusicStudioWorkspaceState::default(),
            preset_browser: PresetBrowserUiState::default(),
            content_browser: ContentBrowserViewState::default(),
            perf_export_hud: perf_export_hud::PerfExportHudState::default(),
            modular_studio: modular_studio_view::ModularStudioState::default(),
            spatial_reverb_studio: spatial_reverb_studio_view::SpatialReverbStudioState::default(),
            m6: crate::views::groove_pool::M6WorkspaceViewState::default(),
        }
    }
}

#[allow(dead_code)]
fn preset_kind_label(kind: PresetKind) -> &'static str {
    match kind {
        PresetKind::SynthPatch => "合成音色",
        PresetKind::DrumSamplerKit => "鼓组采样",
        PresetKind::MasteringChain => "母带链路",
    }
}

#[allow(dead_code)]
fn build_preset_browser_panel(
    state: &PresetBrowserUiState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) {
    let presets = state.filtered_presets();
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width_px.max(320.0)))
        .height(Dim::px(height_px.max(120.0)))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
        .gap(6.0);
    view.container(ui_key!("daw_preset_browser_root"), root_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(ui_key!("daw_preset_browser_header"), header_desc, |row| {
            row.text(
                ui_key!("daw_preset_browser_title"),
                "白盒预设库",
                TextStyle::sized(14.0),
            );
            row.badge(
                ui_key!("daw_preset_browser_count"),
                BadgeDesc::label(format!("共 {} 项", presets.len())),
            );
            row.badge(
                ui_key!("daw_preset_browser_status"),
                BadgeDesc::label(state.status_message.clone()),
            );
        });
        let list_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(ui_key!("daw_preset_browser_list"), list_desc, |list| {
            for (idx, item) in presets.iter().take(6).enumerate() {
                let selected = state.selected_preset_id.as_deref() == Some(item.id.as_str());
                let row_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .fill(if selected {
                        Token::ACCENT_SOFT.raw()
                    } else {
                        Token::SURFACE_RAISED.raw()
                    })
                    .padding(Edges::ltrb(8.0, 3.0, 8.0, 3.0))
                    .gap(8.0);
                list.container(
                    ui_key!("daw_preset_row") ^ (idx as u64 + 1),
                    row_desc,
                    |row| {
                        row.badge(
                            ui_key!("daw_preset_kind_badge") ^ (idx as u64 + 1),
                            BadgeDesc::label(preset_kind_label(item.kind)),
                        );
                        row.text(
                            ui_key!("daw_preset_name") ^ (idx as u64 + 1),
                            item.name.as_str().to_string(),
                            TextStyle::sized(12.0),
                        );
                        let load_btn = ButtonDesc::new(
                            unbound_ui::math::Rect::ZERO,
                            if selected { "已载入" } else { "载入" },
                        )
                        .with_variant(if selected {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(format!("载入预设 {}", item.name.as_str()));
                        row.button_action(
                            ui_key!("daw_preset_load_btn") ^ (idx as u64 + 1),
                            load_btn,
                            crate::views::viewmodel::WorkspaceAction::LoadM3Preset(
                                item.id.as_str().to_string(),
                            ),
                        );
                    },
                );
            }
        });
        panel.declare_semantic(
            ui_key!("daw_preset_browser_root"),
            Role::Group,
            "白盒预设库面板",
        );
    });
}

pub struct WorkspaceShellContext<'a> {
    pub app_state: &'a DawAppState,
    pub project: &'a Project,
    pub workspace: &'a WorkspaceViewState,
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub effective_scale: f32,
}

pub fn build_daw_shell(state: &DawAppState, view: &mut ViewBuilder<'_>) {
    let root_desc = RawNodeDesc::container()
        .fill(Token::SURFACE.raw())
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .gap(6.0)
        .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0));
    view.container(KEY_SHELL_ROOT, root_desc, |root| {
        transport::build_title_and_transport(state, root);
        root.divider(ui_key!("daw_div_top"), DividerDesc::rule());

        let workspace_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(8.0);
        root.container(KEY_WORKSPACE_ROW, workspace_desc, |row| {
            tracks::build_tracks_panel(state, row);
            whitebox::build_whitebox_panel(state, row);
            meters::build_meters_panel(state, row);
        });

        root.divider(ui_key!("daw_div_bottom"), DividerDesc::rule());
        meters::build_status_bar(state, root);
    });
}

pub fn build_workspace_shell(ctx: &WorkspaceShellContext<'_>, view: &mut ViewBuilder<'_>) {
    let viewport = ViewportSpec::new(
        ctx.viewport_width.max(640.0),
        ctx.viewport_height.max(480.0),
        ctx.effective_scale,
    );
    let sig = ctx.project.timebase.time_signature();
    let diff_overlay = ctx.workspace.diff_overlay.as_ref();
    let dark = is_dark_theme(ctx.app_state.theme);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(viewport.width_px))
        .height(Dim::px(viewport.height_px))
        .fill(Token::SURFACE.raw());

    view.container(KEY_SHELL_ROOT, root_desc, |root| {
        if ctx.workspace.welcome_hub_visible {
            let hub_metrics = WelcomeHubViewportMetrics::from_viewport(
                viewport.width_px,
                viewport.height_px,
                viewport.scale_factor,
            );
            build_welcome_hub_view(&ctx.workspace.welcome_hub, hub_metrics, root);
        } else if ctx.workspace.layout.has_open_m8_modal() {
            let modal_w = (viewport.width_px - 24.0).max(360.0);
            let modal_h = (viewport.height_px - 68.0).max(300.0);
            let modal_title = if ctx.workspace.layout.hardware_prefs_open {
                "硬件与音频偏好设置"
            } else if ctx.workspace.layout.project_archive_open {
                "工程归档与缺失素材重定位"
            } else if ctx.workspace.layout.streaming_delivery_open {
                "流媒体成品导出与合规交付"
            } else {
                "协作方案审阅工作台"
            };
            let overlay_desc = RawNodeDesc::container()
                .column()
                .width(Dim::px(viewport.width_px))
                .height(Dim::px(viewport.height_px))
                .fill(Token::SURFACE.raw())
                .padding(Edges::ltrb(12.0, 8.0, 12.0, 12.0))
                .gap(8.0);
            root.container(KEY_M8_MODAL_OVERLAY, overlay_desc, |modal| {
                let header_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .fill(Token::SURFACE_RAISED.raw())
                    .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
                    .gap(8.0);
                modal.container(ui_key!("daw_m8_modal_header"), header_desc, |hdr| {
                    hdr.text(
                        ui_key!("daw_m8_modal_title"),
                        modal_title,
                        TextStyle::sized(15.0),
                    );
                    let close_btn = ButtonDesc::new(unbound_ui::math::Rect::ZERO, "返回工作台")
                        .with_variant(ButtonVariant::Secondary)
                        .compact()
                        .with_accessible_name("关闭当前设置或向导浮层并返回工作台");
                    hdr.button_action(
                        KEY_M8_MODAL_CLOSE_BTN,
                        close_btn,
                        crate::views::viewmodel::WorkspaceAction::CloseM8Overlays,
                    );
                });

                if ctx.workspace.layout.hardware_prefs_open {
                    let mut hw_state = ctx.workspace.hardware_prefs.clone();
                    hw_state.theme = ctx.app_state.theme;
                    let metrics = hardware_prefs::HardwarePrefsViewportMetrics::from_viewport(
                        modal_w,
                        modal_h,
                        viewport.scale_factor,
                    );
                    hardware_prefs::build_hardware_prefs_view(&hw_state, metrics, modal);
                } else if ctx.workspace.layout.project_archive_open {
                    let mut archive_state = ctx.workspace.project_archive.clone();
                    archive_state.theme = ctx.app_state.theme;
                    let metrics = project_archive::ProjectArchiveViewportMetrics::from_viewport(
                        modal_w,
                        modal_h,
                        viewport.scale_factor,
                    );
                    project_archive::build_project_archive_panel(&archive_state, metrics, modal);
                } else if ctx.workspace.layout.streaming_delivery_open {
                    let mut delivery_state = ctx.workspace.streaming_delivery.clone();
                    delivery_state.theme = ctx.app_state.theme;
                    let metrics =
                        streaming_delivery::StreamingDeliveryViewportMetrics::from_viewport(
                            modal_w,
                            modal_h,
                            viewport.scale_factor,
                        );
                    streaming_delivery::build_streaming_delivery_wizard(
                        &delivery_state,
                        metrics,
                        modal,
                    );
                } else if ctx.workspace.layout.collab_proposal_review_open {
                    let mut review_state = ctx.workspace.collab_proposal_review.clone();
                    review_state.theme = ctx.app_state.theme;
                    let metrics =
                        collab_proposal_review::ProposalReviewViewportMetrics::from_viewport(
                            modal_w,
                            modal_h,
                            viewport.scale_factor,
                        );
                    collab_proposal_review::build_collab_proposal_review_panel(
                        &review_state,
                        metrics,
                        modal,
                    );
                }
            });
        } else {
            let mut shell_state = ctx.workspace.shell.clone();
            shell_state.theme = ctx.app_state.theme;
            shell_state.auto_collapse_for_compact_viewport(viewport);

            let _geom = build_workspace_shell_with_chrome(
                &shell_state,
                viewport,
                root,
                |top_chrome, top_rect| {
                    let top_row_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(6.0);
                    top_chrome.container(ui_key!("daw_m5_top_chrome_row"), top_row_desc, |row| {
                        let transport_props = StudioTransportProps {
                            transport: ctx.app_state.snapshot.transport,
                            loop_enabled: ctx.app_state.snapshot.loop_enabled,
                            is_recording: ctx
                                .workspace
                                .midi_recording
                                .as_ref()
                                .is_some_and(|s| s.is_recording()),
                            playhead_tick: ctx.app_state.snapshot.playhead_tick,
                            loop_start_tick: ctx.project.loop_region.map_or(0, |r| r.start().get()),
                            loop_end_tick: ctx.project.loop_region.map_or(0, |r| r.end().get()),
                            bpm_milli: ctx.app_state.snapshot.bpm_milli,
                            sample_rate_hz: ctx.app_state.snapshot.sample_rate_hz,
                            time_sig_numerator: sig.numerator(),
                            time_sig_denominator: sig.beat_unit().denominator(),
                            theme: ctx.app_state.theme,
                            viewport_width: (top_rect.size.x - 160.0).max(480.0),
                            project_title: ctx.project.name.as_str(),
                        };
                        build_studio_transport_bar(
                            &ctx.workspace.studio_transport,
                            &transport_props,
                            row,
                        );
                        let undo_btn = ButtonDesc::new(unbound_ui::math::Rect::ZERO, "撤销")
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name("撤销上一步操作");
                        row.button_action(KEY_UNDO_BTN, undo_btn, DawAction::Undo);
                        let archive_btn = ButtonDesc::new(unbound_ui::math::Rect::ZERO, "归档")
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name("打开工程归档与素材打包");
                        row.button_action(
                            KEY_PROJECT_ARCHIVE_BTN,
                            archive_btn,
                            crate::views::viewmodel::WorkspaceAction::OpenProjectArchive,
                        );
                        if ctx.workspace.project_bundle.missing_asset_count > 0 {
                            let missing_label = format!(
                                "缺失 {} 项",
                                ctx.workspace.project_bundle.missing_asset_count
                            );
                            let missing_btn =
                                ButtonDesc::new(unbound_ui::math::Rect::ZERO, missing_label)
                                    .with_variant(ButtonVariant::Secondary)
                                    .compact()
                                    .with_accessible_name("打开缺失素材智能重定位");
                            row.button_action(
                                ui_key!("daw_top_missing_assets_btn"),
                                missing_btn,
                                crate::views::viewmodel::WorkspaceAction::OpenAssetRelocator,
                            );
                        }
                        let hw_btn = ButtonDesc::new(unbound_ui::math::Rect::ZERO, "硬件")
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name("打开硬件与音频偏好设置");
                        row.button_action(
                            KEY_HARDWARE_PREFS_BTN,
                            hw_btn,
                            crate::views::viewmodel::WorkspaceAction::OpenHardwarePrefs,
                        );
                        let delivery_btn = ButtonDesc::new(unbound_ui::math::Rect::ZERO, "交付")
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name("打开流媒体成品导出向导");
                        row.button_action(
                            KEY_STREAMING_DELIVERY_BTN,
                            delivery_btn,
                            crate::views::viewmodel::WorkspaceAction::OpenStreamingDelivery,
                        );
                        let export_btn = ButtonDesc::new(unbound_ui::math::Rect::ZERO, "导出")
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name("快速导出 WAV 音频");
                        row.button_action(KEY_EXPORT_BTN, export_btn, DawAction::ExportWav);
                        build_compact_theme_switcher(&ctx.workspace.studio_theme, row);
                    });

                    let has_toast = ctx.workspace.layout.toast_notice.is_some();
                    let has_automix_badge =
                        ctx.workspace.automix.as_ref().is_some_and(|m| {
                            m.stage != unbound_daw_core::automix::AutoMixStage::Idle
                        });
                    if has_toast
                        || diff_overlay.is_some()
                        || ctx.workspace.pending_collab_changes > 0
                        || has_automix_badge
                    {
                        let budget = compute_collab_and_toast_budgets(
                            viewport.width_px,
                            has_toast,
                            diff_overlay.is_some(),
                            has_automix_badge,
                        );
                        let collab_desc = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(4.0);
                        top_chrome.container(ui_key!("daw_ws_collab_row"), collab_desc, |row| {
                            build_collab_strip_for_budget(
                                ctx.workspace.pending_collab_changes,
                                ctx.workspace.collab_ab_preview_active,
                                diff_overlay,
                                ctx.workspace.automix.as_ref(),
                                Some(budget),
                                row,
                            );
                            if let Some(toast) = &ctx.workspace.layout.toast_notice {
                                build_toast_capsule_for_width(toast, budget.toast_max_px, row);
                            }
                        });
                    }
                    if let Some(candidate) = &ctx.workspace.recovery_candidate {
                        build_recovery_banner_for_viewport(
                            candidate,
                            viewport.width_px,
                            dark,
                            top_chrome,
                        );
                    }
                },
                |center_slot, center_rect| {
                    let nav_metrics = TimelineNavViewportMetrics::from_viewport(
                        center_rect.size.x.max(320.0),
                        center_rect.size.y.max(160.0),
                        viewport.scale_factor,
                    );
                    build_timeline_nav_bar(
                        ctx.project,
                        &ctx.workspace.timeline_nav,
                        ctx.app_state.snapshot.playhead_tick,
                        nav_metrics,
                        center_slot,
                    );

                    if ctx.workspace.tempo_track.expanded {
                        let tempo_map = ctx.project.effective_tempo_map();
                        tempo_track::build_tempo_track_panel(
                            &tempo_map,
                            &ctx.workspace.tempo_track,
                            ctx.workspace.timeline.scroll_x_ticks,
                            ctx.workspace.timeline.pixels_per_tick,
                            ctx.app_state.snapshot.playhead_tick,
                            center_rect.size.x.max(320.0),
                            dark,
                            center_slot,
                        );
                    }

                    ctx.workspace.freeze_ui.build_active_freeze_overlays(
                        ctx.project,
                        ctx.workspace.timeline.selected_track_id,
                        ctx.app_state.snapshot.sample_rate_hz,
                        ctx.app_state.theme,
                        center_slot,
                    );

                    if ctx.workspace.m6.view_mode == session_view::WorkspaceViewMode::Session {
                        let session_doc =
                            unbound_daw_core::session_launcher::load_session_document(ctx.project)
                                .unwrap_or_default();
                        let mut session_state = ctx.workspace.m6.session_view.clone();
                        session_state.theme = ctx.app_state.theme;
                        session_state.view_mode = session_view::WorkspaceViewMode::Session;
                        let props = session_view::SessionViewPanelProps {
                            project: ctx.project,
                            session_doc: &session_doc,
                            view_state: &session_state,
                            is_recording_arrangement: false,
                            recorded_segment_count: 0,
                            can_undo: ctx.app_state.snapshot.can_undo,
                            can_redo: ctx.app_state.snapshot.can_redo,
                            viewport: Vec2::new(
                                center_rect.size.x.max(480.0),
                                center_rect.size.y.max(320.0),
                            ),
                        };
                        session_view::build_session_view_panel(&props, center_slot);
                    } else {
                        if ctx.workspace.m6.show_arranger_lane {
                            let mut arr_state = ctx.workspace.m6.arranger_track.clone();
                            arr_state.theme = ctx.app_state.theme;
                            arranger_track::build_arranger_track_panel(
                                ctx.project,
                                &arr_state,
                                ctx.workspace.timeline.scroll_x_ticks,
                                ctx.workspace.timeline.pixels_per_tick,
                                ctx.app_state.snapshot.playhead_tick,
                                center_rect.size.x.max(320.0),
                                center_slot,
                            );
                        }
                        if ctx.workspace.m6.show_folder_vca_panel {
                            let fv_state =
                                unbound_daw_core::folder_vca::load_project_folder_vca(ctx.project)
                                    .unwrap_or_default();
                            let mut view_state = ctx.workspace.m6.folder_vca.clone();
                            view_state.theme = ctx.app_state.theme;
                            let props = folder_vca::FolderVcaPanelProps {
                                project: ctx.project,
                                folder_vca_state: &fv_state,
                                view_state: &view_state,
                                can_undo: ctx.app_state.snapshot.can_undo,
                                can_redo: ctx.app_state.snapshot.can_redo,
                                viewport: Vec2::new(center_rect.size.x.max(360.0), 180.0),
                            };
                            folder_vca::build_folder_vca_workspace_panel(&props, center_slot);
                        }
                        if ctx.workspace.m6.show_comping_panel {
                            let comping_doc =
                                unbound_daw_core::comping::load_project_comping(ctx.project)
                                    .unwrap_or_default();
                            let mut comp_state = ctx.workspace.m6.comping.clone();
                            comp_state.theme = ctx.app_state.theme;
                            let props = comping::CompingViewProps {
                                group: comping_doc.groups.values().next(),
                                waveforms: &ctx.workspace.waveform_peaks,
                                bpm_milli: ctx.app_state.snapshot.bpm_milli,
                                canvas_size: Vec2::new(
                                    (center_rect.size.x - 24.0).max(240.0),
                                    120.0,
                                ),
                            };
                            comping::build_comping_panel(&comp_state, &props, center_slot);
                        }
                        let arrangement_row_desc = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .flex_grow(1.0)
                            .gap(4.0);
                        center_slot.container(
                            ui_key!("daw_m5_arrangement_row"),
                            arrangement_row_desc,
                            |arr_row| {
                                let show_pro_header =
                                    !viewport.is_compact() && center_rect.size.x >= 560.0;
                                let pro_header_w = if show_pro_header { 200.0 } else { 0.0 };
                                if show_pro_header {
                                    let header_metrics = TrackHeaderViewportMetrics::from_viewport(
                                        pro_header_w,
                                        (center_rect.size.y - 68.0).max(120.0),
                                        viewport.scale_factor,
                                    );
                                    build_track_header_pro_panel(
                                        &ctx.workspace.track_header_pro,
                                        header_metrics,
                                        arr_row,
                                    );
                                }
                                let canvas_w = (center_rect.size.x
                                    - pro_header_w
                                    - ctx.workspace.layout.track_header_width_px
                                    - 18.0)
                                    .max(220.0);
                                let canvas_h = (center_rect.size.y - 72.0).max(110.0);
                                let peaks_opt = if ctx.workspace.waveform_peaks.is_empty() {
                                    None
                                } else {
                                    Some(&ctx.workspace.waveform_peaks)
                                };
                                timeline::build_arrangement_timeline_view_with_audio_record(
                                    ctx.project,
                                    &ctx.workspace.timeline,
                                    ctx.app_state.snapshot.playhead_tick,
                                    ctx.workspace.layout.track_header_width_px,
                                    canvas_w,
                                    canvas_h,
                                    diff_overlay,
                                    peaks_opt,
                                    ctx.workspace.midi_recording.as_ref(),
                                    Some(&ctx.workspace.audio_record_state),
                                    ctx.workspace.automix.as_ref(),
                                    dark,
                                    arr_row,
                                );
                            },
                        );

                        build_timeline_clip_ops_overlay_view(
                            &ctx.workspace.timeline_clip_ops,
                            center_slot,
                        );
                    }
                },
                |bottom_slot, active_group, bottom_rect| {
                    layout::build_bottom_drawer_header(&ctx.workspace.layout, bottom_slot);
                    if !ctx.workspace.layout.bottom_drawer_open {
                        return;
                    }
                    let selected_track = ctx
                        .workspace
                        .timeline
                        .selected_track_id
                        .or_else(|| ctx.project.tracks.keys().next().copied());
                    let track_name = selected_track
                        .and_then(|tid| ctx.project.tracks.get(&tid))
                        .map(|t| t.name.as_str())
                        .unwrap_or("主合成器");
                    let active_clip = selected_track.and_then(|tid| {
                        let track = ctx.project.tracks.get(&tid)?;
                        ctx.workspace
                            .timeline
                            .selected_clip_id
                            .and_then(|cid| track.clips.get(&cid))
                            .or_else(|| track.clips.values().next())
                    });

                    if ctx.workspace.layout.spatial_reverb_studio_drawer_active {
                        let mut studio_state = ctx.workspace.spatial_reverb_studio.clone();
                        let mapped_theme =
                            crate::views::studio_theme::ssot::DawThemeId::from_theme_kind(
                                ctx.app_state.theme,
                            );
                        if studio_state.theme_id.theme_kind() != ctx.app_state.theme {
                            studio_state.set_theme(mapped_theme);
                        }
                        let panel_w = (bottom_rect.size.x - 16.0).max(1288.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(480.0);
                        spatial_reverb_studio_view::build_spatial_reverb_studio_view(
                            &studio_state,
                            Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.modular_studio_drawer_active {
                        let mut studio_state = ctx.workspace.modular_studio.clone();
                        let mapped_theme = match ctx.app_state.theme {
                            ThemeKind::Dark => crate::views::studio_theme::ssot::DawThemeId::Dark,
                            ThemeKind::Light => crate::views::studio_theme::ssot::DawThemeId::Light,
                            ThemeKind::HighContrast => {
                                crate::views::studio_theme::ssot::DawThemeId::HighContrast
                            }
                        };
                        if studio_state.theme_id.theme_kind() != ctx.app_state.theme {
                            studio_state.set_theme(mapped_theme);
                        }
                        let panel_w = (bottom_rect.size.x - 16.0).max(1288.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(480.0);
                        modular_studio_view::build_modular_studio_view(
                            &studio_state,
                            Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.preset_browser_active {
                        let browser_metrics = ContentBrowserViewportMetrics::from_viewport(
                            (bottom_rect.size.x - 16.0).max(320.0),
                            (bottom_rect.size.y - 36.0).max(160.0),
                            viewport.scale_factor,
                        );
                        let mut browser_state = ctx.workspace.content_browser.clone();
                        browser_state.theme = ctx.app_state.theme;
                        build_content_browser_view(&browser_state, browser_metrics, bottom_slot);
                        return;
                    }

                    if let Some(m6_tab) = ctx.workspace.layout.m6_drawer_tab {
                        let panel_w = (bottom_rect.size.x - 24.0).max(360.0);
                        let panel_h = (bottom_rect.size.y - 40.0).max(140.0);
                        match m6_tab {
                            groove_pool::M6DrawerTab::StepSequencer => {
                                let mut seq_state = ctx.workspace.m6.step_sequencer.clone();
                                seq_state.theme = ctx.app_state.theme;
                                seq_state.viewport_width = viewport.width_px;
                                let props = step_sequencer::StepSequencerViewProps {
                                    grid_canvas_size: Vec2::new(
                                        panel_w,
                                        (panel_h * 0.62).max(110.0),
                                    ),
                                    sublane_canvas_size: Vec2::new(
                                        panel_w,
                                        (panel_h * 0.34).max(72.0),
                                    ),
                                };
                                step_sequencer::build_step_sequencer_panel(
                                    &seq_state,
                                    &props,
                                    bottom_slot,
                                );
                            }
                            groove_pool::M6DrawerTab::MidiFxRack => {
                                let mut fx_state = ctx.workspace.m6.midi_fx_rack.clone();
                                fx_state.theme = ctx.app_state.theme;
                                let metrics =
                                    midi_fx_rack::MidiFxRackViewportMetrics::from_viewport(
                                        panel_w,
                                        panel_h.max(360.0),
                                        viewport.scale_factor,
                                    );
                                midi_fx_rack::build_midi_fx_rack_view(
                                    &fx_state,
                                    metrics,
                                    bottom_slot,
                                );
                            }
                            groove_pool::M6DrawerTab::GroovePool => {
                                let mut gp_state = ctx.workspace.m6.groove_pool.clone();
                                gp_state.theme = ctx.app_state.theme;
                                let selected_clip =
                                    ctx.workspace.timeline.selected_clip_id.or_else(|| {
                                        selected_track.and_then(|tid| {
                                            ctx.project
                                                .tracks
                                                .get(&tid)
                                                .and_then(|t| t.clips.keys().next().copied())
                                        })
                                    });
                                groove_pool::build_groove_pool_panel(
                                    ctx.project,
                                    selected_clip,
                                    &gp_state,
                                    panel_w,
                                    panel_h,
                                    bottom_slot,
                                );
                            }
                            groove_pool::M6DrawerTab::AudioSlicing => {
                                let mut sl_state = ctx.workspace.m6.audio_slicing.clone();
                                sl_state.theme = ctx.app_state.theme;
                                groove_pool::build_audio_slicing_panel(
                                    ctx.project,
                                    selected_track,
                                    &ctx.workspace.waveform_peaks,
                                    &sl_state,
                                    panel_w,
                                    panel_h,
                                    bottom_slot,
                                );
                            }
                        }
                        return;
                    }

                    if ctx.workspace.layout.tape_console_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1600.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(860.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut tc_state = ctx.workspace.tape_console_studio.clone();
                        tc_state.theme_id = theme_id;
                        tc_state.deck_state.theme_id = theme_id;
                        tc_state.rack_state.theme_id = theme_id;
                        tape_console_studio_ui::build_tape_console_studio_view(
                            &tc_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.polyrhythm_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1600.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(860.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut pr_state = ctx.workspace.polyrhythm_studio.clone();
                        pr_state.set_theme(theme_id);
                        polyrhythm_studio_ui::build_polyrhythm_studio_view(
                            &pr_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.granular_morph_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1600.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(860.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut gm_state = ctx.workspace.granular_morph_studio.clone();
                        gm_state.set_theme(theme_id);
                        granular_morph_studio_ui::build_granular_morph_studio_view(
                            &gm_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.spectral_dynamics_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1600.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(960.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut sd_state = ctx.workspace.spectral_dynamics_studio.clone();
                        sd_state.set_theme(theme_id);
                        spectral_dynamics_studio_ui::build_spectral_dynamics_studio_view(
                            &sd_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.physical_model_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1600.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(860.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut pm_state = ctx.workspace.physical_model_studio.clone();
                        pm_state.set_theme(theme_id);
                        physical_model_studio_ui::build_physical_model_studio_view(
                            &pm_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.modfx_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1280.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(800.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut mf_state = ctx.workspace.modfx_studio.clone();
                        mf_state.set_theme(theme_id);
                        let _ = modfx_studio_ui::build_modfx_studio_view(
                            &mf_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.fm_additive_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1640.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(860.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut fm_state = ctx.workspace.fm_additive_studio.clone();
                        fm_state.set_theme(theme_id);
                        fm_additive_studio_ui::build_fm_additive_studio_view(
                            &fm_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.vocal_pitch_harmony_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1600.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(1080.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut vocal_state = ctx.workspace.vocal_pitch_harmony_studio.clone();
                        vocal_state.set_theme(theme_id);
                        vocal_pitch_harmony_studio_ui::build_vocal_pitch_harmony_studio_view(
                            &vocal_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.film_scoring_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1600.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(1040.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut fs_state = ctx.workspace.film_scoring_studio.clone();
                        fs_state.set_theme(theme_id);
                        let _ = film_scoring_studio_ui::build_film_scoring_studio_view(
                            &fs_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.drum_trigger_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1280.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(800.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut dt_state = ctx.workspace.drum_trigger_studio.clone();
                        dt_state.set_theme(theme_id);
                        let _ = drum_trigger_studio_ui::build_drum_trigger_studio_view(
                            &dt_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.dj_stem_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1640.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(1360.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut dj_state = ctx.workspace.dj_stem_studio.clone();
                        dj_state.set_theme(theme_id);
                        dj_stem_studio_ui::build_dj_stem_studio_view(
                            &dj_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.multiband_saturator_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1600.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(960.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut sat_state = ctx.workspace.multiband_saturator_studio.clone();
                        sat_state.set_theme(theme_id);
                        multiband_saturator_studio_ui::build_multiband_saturator_studio_view(
                            &sat_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.vocoder_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1600.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(1080.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut vocoder_state = ctx.workspace.vocoder_studio.clone();
                        vocoder_state.set_theme(theme_id);
                        vocoder_studio_ui::build_vocoder_studio_view(
                            &vocoder_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.electric_piano_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1280.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(920.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut epno_state = ctx.workspace.electric_piano_studio.clone();
                        epno_state.set_theme(theme_id);
                        electric_piano_studio_ui::build_electric_piano_studio_view(
                            &epno_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.tonewheel_organ_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1280.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(1020.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut organ_state = ctx.workspace.tonewheel_organ_studio.clone();
                        organ_state.set_theme(theme_id);
                        let _ = tonewheel_organ_studio_ui::build_tonewheel_organ_studio_view(
                            &organ_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.analog_filterbank_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1280.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(1040.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut anafilt_state = ctx.workspace.analog_filterbank_studio.clone();
                        anafilt_state.set_theme(theme_id);
                        analog_filterbank_studio_ui::build_analog_filterbank_studio_view(
                            &anafilt_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.acoustic_drum_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1600.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(960.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut drum_state = ctx.workspace.acoustic_drum_studio.clone();
                        drum_state.set_theme(theme_id);
                        acoustic_drum_studio_ui::build_acoustic_drum_studio_view(
                            &drum_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.control_surface_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1280.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(1060.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut surface_state = ctx.workspace.control_surface_studio.clone();
                        surface_state.set_theme(theme_id);
                        control_surface_studio_ui::build_control_surface_studio_view(
                            &surface_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.broadcast_loudness_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1680.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(760.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut loudness_state = ctx.workspace.broadcast_loudness_studio.clone();
                        loudness_state.set_theme(theme_id);
                        broadcast_loudness_studio_ui::build_broadcast_loudness_studio_view(
                            &loudness_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }
                    if ctx.workspace.layout.guitar_tab_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1600.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(960.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut guitar_state = ctx.workspace.guitar_tab_studio.clone();
                        guitar_state.set_theme(theme_id);
                        guitar_tab_studio_ui::build_guitar_tab_studio_view(
                            &guitar_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.session_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1280.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(1040.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut session_state = ctx.workspace.session_studio.clone();
                        session_state.set_theme(theme_id);
                        session_studio_ui::build_session_studio_view(
                            &session_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.control_room_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1680.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(760.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut cr_state = ctx.workspace.control_room_studio.clone();
                        cr_state.set_theme(theme_id);
                        control_room_studio_ui::build_control_room_studio_view(
                            &cr_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.sound_library_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1680.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(880.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut library_state = ctx.workspace.sound_library_studio.clone();
                        library_state.set_theme(theme_id);
                        sound_library_studio_ui::build_sound_library_studio_view(
                            &library_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.expression_map_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1600.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(960.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut expmap_state = ctx.workspace.expression_map_studio.clone();
                        expmap_state.set_theme(theme_id);
                        expression_map_studio_ui::build_expression_map_studio_view(
                            &expmap_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.tuning_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1440.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(820.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut tuning_state = ctx.workspace.tuning_studio.clone();
                        tuning_state.set_theme(theme_id);
                        tuning_studio_ui::build_tuning_studio_view(
                            &tuning_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }
                    if ctx.workspace.layout.adaptive_music_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1600.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(960.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut adaptive_state = ctx.workspace.adaptive_music_studio.clone();
                        adaptive_state.set_theme(theme_id);
                        adaptive_music_studio_ui::build_adaptive_music_studio_view(
                            &adaptive_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.spatial_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1680.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(760.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut sp_state = ctx.workspace.spatial_studio.clone();
                        sp_state.set_theme(theme_id);
                        spatial_studio_ui::build_spatial_studio_view(
                            &sp_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    if ctx.workspace.layout.instrument_builder_studio_drawer_active {
                        let panel_w = (bottom_rect.size.x - 16.0).max(1680.0);
                        let panel_h = (bottom_rect.size.y - 36.0).max(760.0);
                        let theme_id = crate::views::studio_theme::DawThemeId::from_theme_kind(
                            ctx.app_state.theme,
                        );
                        let mut studio_state = ctx.workspace.instrument_builder_studio.clone();
                        studio_state.set_theme(theme_id);
                        instrument_builder_studio_ui::build_instrument_builder_studio_view(
                            &studio_state,
                            unbound_app::prelude::Vec2::new(panel_w, panel_h),
                            bottom_slot,
                        );
                        return;
                    }

                    match active_group {
                        BottomDrawerGroup::Arrangement => {
                            if ctx.workspace.layout.expr_drawer_active {
                                let nodes = selected_track
                                    .map(|tid| {
                                        collect_expression_nodes(
                                            ctx.project,
                                            tid,
                                            active_clip,
                                            ctx.workspace.piano_roll_expr.active_lane,
                                            &ctx.workspace.piano_roll.selected_notes,
                                            &ctx.workspace.piano_roll_expr.selected_points,
                                        )
                                    })
                                    .unwrap_or_default();
                                let selected_count = nodes.iter().filter(|n| n.selected).count();
                                let mut expr_state = ctx.workspace.piano_roll_expr.clone();
                                expr_state.theme = ctx.app_state.theme;
                                expr_state.viewport_width = viewport.width_px;
                                let props = PianoRollExprViewProps {
                                    clip: active_clip,
                                    nodes: &nodes,
                                    selected_count,
                                    can_undo: ctx.app_state.snapshot.can_undo,
                                    can_redo: ctx.app_state.snapshot.can_redo,
                                    view_state: &ctx.workspace.piano_roll,
                                    playhead_tick: ctx.app_state.snapshot.playhead_tick,
                                    time_sig_numerator: sig.numerator(),
                                    canvas_size: Vec2::new(
                                        (bottom_rect.size.x - 16.0).max(240.0),
                                        (bottom_rect.size.y - 84.0).max(96.0),
                                    ),
                                };
                                build_piano_roll_expr_panel(&expr_state, &props, bottom_slot);
                            } else if ctx.workspace.layout.elastic_drawer_active {
                                let active_audio = selected_track
                                    .and_then(|tid| {
                                        ctx.project.tracks.get(&tid).and_then(|t| {
                                            t.audio_clips.values().next().map(|c| (tid, c))
                                        })
                                    })
                                    .or_else(|| {
                                        ctx.project.tracks.iter().find_map(|(&tid, t)| {
                                            t.audio_clips.values().next().map(|c| (tid, c))
                                        })
                                    });
                                let model = active_audio.and_then(|(tid, clip)| {
                                    ElasticClipOverlayModel::from_audio_clip_persisted(
                                        tid,
                                        clip,
                                        Vec::new(),
                                    )
                                    .ok()
                                });
                                let waveform = active_audio.and_then(|(_, clip)| {
                                    ctx.workspace.waveform_peaks.get(&clip.asset_id)
                                });
                                let mut elastic_state = ctx.workspace.timeline_elastic.clone();
                                elastic_state.theme = ctx.app_state.theme;
                                elastic_state.viewport_width = viewport.width_px;
                                let props = TimelineElasticViewProps {
                                    model: model.as_ref(),
                                    waveform,
                                    view_state: &ctx.workspace.timeline,
                                    bpm_milli: ctx.app_state.snapshot.bpm_milli,
                                    can_undo: ctx.app_state.snapshot.can_undo,
                                    can_redo: ctx.app_state.snapshot.can_redo,
                                    canvas_size: Vec2::new(
                                        (bottom_rect.size.x - 16.0).max(240.0),
                                        (bottom_rect.size.y - 84.0).max(96.0),
                                    ),
                                };
                                build_timeline_elastic_panel(&elastic_state, &props, bottom_slot);
                            } else {
                                let compose_w = (bottom_rect.size.x - 16.0).max(240.0);
                                let compose_h = ((bottom_rect.size.y - 60.0) * 0.62).max(96.0);
                                let compose_props = ComposeCanvasProps {
                                    project: ctx.project,
                                    active_track_id: selected_track,
                                    active_clip,
                                    view_state: &ctx.workspace.piano_roll,
                                    playhead_tick: ctx.app_state.snapshot.playhead_tick,
                                    time_sig_numerator: sig.numerator(),
                                    canvas_size: Vec2::new(compose_w, compose_h),
                                    theme: ctx.app_state.theme,
                                };
                                build_piano_roll_compose_panel(
                                    &ctx.workspace.piano_roll_compose,
                                    &compose_props,
                                    ctx.app_state.snapshot.can_undo,
                                    ctx.app_state.snapshot.can_redo,
                                    compose_w,
                                    bottom_slot,
                                );
                                if let Some(tid) = selected_track {
                                    let mut lanes_state = ctx.workspace.piano_roll_lanes.clone();
                                    lanes_state.theme = ctx.app_state.theme;
                                    lanes_state.viewport_width = compose_w;
                                    let lanes_props = PianoRollLanesViewProps {
                                        project: ctx.project,
                                        track_id: tid,
                                        clip: active_clip,
                                        selected_notes: &ctx.workspace.piano_roll.selected_notes,
                                        can_undo: ctx.app_state.snapshot.can_undo,
                                        can_redo: ctx.app_state.snapshot.can_redo,
                                        view_state: &ctx.workspace.piano_roll,
                                        playhead_tick: ctx.app_state.snapshot.playhead_tick,
                                        time_sig_numerator: sig.numerator(),
                                        canvas_size: Vec2::new(
                                            compose_w,
                                            ((bottom_rect.size.y - 60.0) * 0.34).max(72.0),
                                        ),
                                    };
                                    build_piano_roll_lanes_panel(
                                        &lanes_state,
                                        &lanes_props,
                                        bottom_slot,
                                    );
                                }
                            }
                        }
                        BottomDrawerGroup::Mixing => {
                            if ctx.workspace.layout.automix_drawer_active {
                                automix::build_automix_panel_with_theme(
                                    ctx.project,
                                    ctx.workspace.automix.as_ref(),
                                    bottom_rect.size.x.max(320.0),
                                    dark,
                                    bottom_slot,
                                );
                            } else {
                                let props = MixerPanoramaProps {
                                    project: ctx.project,
                                    telemetry: &ctx.workspace.telemetry,
                                    master_peak_l: ctx.app_state.snapshot.meters.left_peak,
                                    master_peak_r: ctx.app_state.snapshot.meters.right_peak,
                                    diff_overlay,
                                    state: &ctx.workspace.mixer_panorama,
                                    viewport_height_px: bottom_rect.size.y.max(160.0),
                                    is_dark: dark,
                                };
                                build_mixer_panorama_panel(&props, bottom_slot);
                            }
                        }
                        BottomDrawerGroup::SoundDesign => {
                            if ctx.workspace.layout.sound_match_drawer_active {
                                audio_to_patch::build_audio_to_patch_panel_with_theme(
                                    selected_track,
                                    track_name,
                                    ctx.workspace.audio_to_patch.as_ref(),
                                    bottom_rect.size.x.max(320.0),
                                    dark,
                                    bottom_slot,
                                );
                            } else if ctx.workspace.layout.sampler_drawer_active {
                                let mut sampler_state = ctx.workspace.sampler_matrix.clone();
                                sampler_state.theme = ctx.app_state.theme;
                                sampler_state.viewport_width = viewport.width_px;
                                let props = SamplerMatrixViewProps {
                                    canvas_size: Vec2::new(
                                        (bottom_rect.size.x - 24.0).max(240.0),
                                        (bottom_rect.size.y - 72.0).max(110.0),
                                    ),
                                };
                                build_sampler_matrix_panel(&sampler_state, &props, bottom_slot);
                            } else if ctx.workspace.layout.bottom_drawer_tab
                                == BottomDrawerTab::Whitebox
                            {
                                whitebox::build_whitebox_drawer_panel_with_diff(
                                    track_name,
                                    selected_track,
                                    ctx.app_state.snapshot.synth_params,
                                    diff_overlay,
                                    bottom_slot,
                                );
                            } else {
                                let mut dsp_state = ctx.workspace.dsp_curves.clone();
                                dsp_state.theme = ctx.app_state.theme;
                                let dsp_metrics = DspCurvesViewportMetrics::from_viewport(
                                    (bottom_rect.size.x - 16.0).max(480.0),
                                    (bottom_rect.size.y - 36.0).max(180.0),
                                    viewport.scale_factor,
                                );
                                let spectrum_bins = ctx
                                    .workspace
                                    .visualizer_suite
                                    .spectrum
                                    .smoothed_db
                                    .as_slice();
                                let bins_opt = if spectrum_bins.is_empty() {
                                    None
                                } else {
                                    Some(spectrum_bins)
                                };
                                build_dsp_curves_workspace(
                                    &dsp_state,
                                    bins_opt,
                                    dsp_metrics,
                                    bottom_slot,
                                );

                                let mut widgets_state = ctx.workspace.audio_widgets.clone();
                                widgets_state.theme = ctx.app_state.theme;
                                let widget_metrics = AudioWidgetViewportMetrics::from_viewport(
                                    (bottom_rect.size.x - 16.0).max(480.0),
                                    (bottom_rect.size.y - 36.0).max(160.0),
                                    viewport.scale_factor,
                                );
                                build_audio_widgets_showcase(
                                    &widgets_state,
                                    widget_metrics,
                                    bottom_slot,
                                );
                            }
                        }
                        BottomDrawerGroup::Mastering => {
                            let mut viz_state = ctx.workspace.visualizer_suite.clone();
                            viz_state.theme = ctx.app_state.theme;
                            let viz_metrics = VisualizerViewportMetrics::from_viewport(
                                (bottom_rect.size.x - 16.0).max(480.0),
                                (bottom_rect.size.y - 36.0).max(180.0),
                                viewport.scale_factor,
                            );
                            build_visualizer_suite_view(&viz_state, viz_metrics, bottom_slot);

                            if ctx.workspace.layout.mastering_drawer_active {
                                let mut master_state = ctx.workspace.mastering_rack.clone();
                                master_state.theme = ctx.app_state.theme;
                                let metrics = MasteringRackViewportMetrics::from_viewport(
                                    (bottom_rect.size.x - 24.0).max(640.0),
                                    (bottom_rect.size.y - 40.0).max(180.0),
                                    viewport.scale_factor,
                                );
                                let scroll_cfg = ScrollViewConfig {
                                    desc: Some(
                                        RawNodeDesc::container()
                                            .width(Dim::percent(100.0))
                                            .flex_grow(1.0)
                                            .padding(Edges::ltrb(0.0, 0.0, 0.0, 4.0)),
                                    ),
                                    ..ScrollViewConfig::vertical()
                                };
                                bottom_slot.scroll_view(
                                    ui_key!("daw_mastering_drawer_scroll"),
                                    scroll_cfg,
                                    |sv| {
                                        build_mastering_rack_view(&master_state, metrics, sv);
                                    },
                                );
                            }
                        }
                        BottomDrawerGroup::Performance => {
                            if ctx.workspace.layout.stem_telemetry_drawer_active {
                                ctx.workspace.freeze_ui.build_stem_drawer(
                                    ctx.project,
                                    selected_track,
                                    ctx.app_state.snapshot.sample_rate_hz,
                                    viewport.width_px,
                                    ctx.app_state.theme,
                                    bottom_slot,
                                );
                            } else {
                                let metrics =
                                    perf_export_hud::PerfExportViewportMetrics::from_viewport(
                                        (bottom_rect.size.x - 24.0).max(640.0),
                                        (bottom_rect.size.y - 40.0).max(240.0),
                                        viewport.scale_factor,
                                    );
                                let perf_scroll_cfg = ScrollViewConfig {
                                    desc: Some(
                                        RawNodeDesc::container()
                                            .column()
                                            .width(Dim::percent(100.0))
                                            .flex_grow(1.0)
                                            .gap(8.0)
                                            .padding(Edges::ltrb(0.0, 0.0, 0.0, 4.0)),
                                    ),
                                    ..ScrollViewConfig::vertical()
                                };
                                let mut inspector_state = ctx.workspace.render_inspector.clone();
                                let resolved_theme =
                                    crate::views::studio_theme::ssot::DawThemeId::from_theme_kind(
                                        ctx.app_state.theme,
                                    );
                                if inspector_state.theme_id.theme_kind() != ctx.app_state.theme {
                                    inspector_state.theme_id = resolved_theme;
                                }
                                let inspector_metrics =
                                    RenderPerfInspectorViewportMetrics::from_viewport(
                                        (bottom_rect.size.x - 24.0).max(640.0),
                                        (bottom_rect.size.y - 40.0).max(240.0),
                                        viewport.scale_factor,
                                    );
                                bottom_slot.scroll_view(
                                    ui_key!("daw_perf_drawer_scroll"),
                                    perf_scroll_cfg,
                                    |sv| {
                                        build_render_perf_inspector_view(
                                            &inspector_state,
                                            inspector_metrics,
                                            sv,
                                        );
                                        perf_export_hud::build_perf_export_hud_workspace(
                                            &ctx.workspace.perf_export_hud,
                                            metrics,
                                            sv,
                                        );
                                    },
                                );
                            }
                        }
                    }
                },
                |status_chrome, status_rect| {
                    let status_row_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(6.0);
                    status_chrome.container(
                        ui_key!("daw_status_chrome_row"),
                        status_row_desc,
                        |row| {
                            let status_props = StudioStatusBarProps {
                                engine_status: ctx.app_state.snapshot.status,
                                audio_device_name: "默认音频输出",
                                sample_rate_hz: ctx.app_state.snapshot.sample_rate_hz,
                                buffer_frames: DEFAULT_STUDIO_BUFFER_FRAMES,
                                cpu_load_percent: ctx.workspace.telemetry.dsp_load_percent,
                                xrun_count: ctx.workspace.telemetry.xrun_count,
                                active_voices: ctx.project.tracks.len() as u32,
                                undo_depth: ctx.app_state.snapshot.undo_depth,
                                redo_depth: ctx.app_state.snapshot.redo_depth,
                                status_notice: ctx.app_state.notice_message.as_deref(),
                                theme: ctx.app_state.theme,
                                viewport_width: (status_rect.size.x - 168.0).max(420.0),
                            };
                            build_studio_status_bar(&status_props, row);
                            let perf_label = format!(
                                "画面 {} · {}",
                                ctx.workspace.render_inspector.summary.fluency_value,
                                ctx.workspace.render_inspector.summary.health_badge,
                            );
                            let perf_btn =
                                ButtonDesc::new(unbound_ui::math::Rect::ZERO, perf_label)
                                    .with_variant(if ctx.workspace.render_inspector.expanded {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Subtle
                                    })
                                    .compact()
                                    .with_accessible_name("展开或收起画面流畅度诊断卡片");
                            row.button_action(
                                KEY_STATUS_RENDER_PERF_BTN,
                                perf_btn,
                                RenderPerfInspectorAction::ToggleExpanded,
                            );
                        },
                    );
                },
            );
        }

        if ctx.workspace.command_palette.mode != CommandPaletteMode::Closed {
            let mut palette_state = ctx.workspace.command_palette.clone();
            palette_state.theme = ctx.app_state.theme;
            let palette_metrics = CommandPaletteViewportMetrics::from_viewport(
                viewport.width_px,
                viewport.height_px,
                viewport.scale_factor,
            );
            build_command_palette_layer(&palette_state, palette_metrics, root);
        }
    });
}

pub mod a11y_focus_orchestrator;
pub mod a11y_keymap_panel;
pub mod a11y_visual_guard;
pub mod foley_timeline_canvas_ui;
pub mod keyzone_mapper_ui;
pub mod loop_editor_autosampler_ui;
pub mod notation_canvas_ui;
pub mod notation_toolbox_ui;
pub mod tuning_wheel_ui;

pub mod a11y_dpi_layout;
pub mod film_conformer_cuesheet_ui;
pub mod film_scoring_studio_ui;
pub mod tuning_keyboard_panel_ui;

pub mod adaptive_music_graph_ui;
pub mod adaptive_music_studio_ui;
pub mod articulation_lane_canvas_ui;
pub mod console_bus_rack_ui;
pub mod delivery_qc_checklist_ui;
pub mod dj_stem_mixer_ui;
pub mod dj_stem_studio_ui;
pub mod dj_turntable_deck_ui;
pub mod drum_trigger_mixer_ui;
pub mod drum_trigger_studio_ui;
pub mod drum_trigger_waveform_ui;
pub mod expression_map_matrix_ui;
pub mod expression_map_studio_ui;
pub mod film_timeline_ruler_ui;
pub mod guitar_fretboard_canvas_ui;
pub mod guitar_tab_studio_ui;
pub mod guitar_tablature_editor_ui;
pub mod ir_envelope_waterfall_ui;
pub mod modfx_studio_ui;
pub mod modular_macro_browser_ui;
pub mod modular_patchbay_canvas_ui;
pub mod modular_studio_view;
pub mod multiband_saturator_studio_ui;
pub mod physical_model_studio_ui;
pub mod physical_resonator_ui;
pub mod polyrhythm_studio_ui;
pub mod reverb_room_designer_ui;
pub mod rtpc_transition_panel_ui;
pub mod session_clip_matrix_ui;
pub mod session_launch_inspector_ui;
pub mod spatial_dome_ui;
pub mod spatial_reverb_studio_view;
pub mod spectral_dynamics_studio_ui;
pub mod surround_matrix_ui;
pub mod tape_console_studio_ui;
pub mod tape_transport_deck_ui;
pub mod vocal_choir_stage_ui;
pub mod vocal_harmony_mixer_ui;

pub mod control_surface_deck_ui;
pub mod control_surface_studio_ui;
pub mod euclidean_polyrhythm_wheel_ui;
pub mod granular_mod_matrix_ui;
pub mod granular_morph_studio_ui;
pub mod loudness_radar_canvas_ui;
pub mod markov_lsystem_studio_ui;
pub mod physical_exciter_panel_ui;
pub mod spectral_eq_resonance_ui;
pub mod transient_shaper_rack_ui;
pub mod tuning_studio_ui;

pub mod acoustic_room_floorplan_ui;
pub mod midi_learn_matrix_ui;
pub mod reverb_decay_console_ui;
pub mod wavetable_grain_canvas_ui;

pub mod fm_additive_studio_ui;
pub mod fm_matrix_harmonic_canvas_ui;
pub mod vocal_harmony_console_ui;

pub mod vocal_pitch_blob_canvas_ui;
pub mod vocal_pitch_harmony_studio_ui;
pub mod vocoder_studio_ui;

pub mod acoustic_drum_bleed_console_ui;
pub mod acoustic_drum_kit_stage_ui;
pub mod acoustic_drum_studio_ui;
pub mod analog_filter_mod_console_ui;
pub mod analog_filter_response_canvas_ui;
pub mod analog_filterbank_studio_ui;
pub mod broadcast_loudness_studio_ui;
pub mod control_room_studio_ui;
pub mod electric_piano_studio_ui;
pub mod epno_pickup_action_canvas_ui;
pub mod epno_voicing_console_ui;
pub mod fm_mseg_operator_console_ui;
pub mod instrument_builder_studio_ui;
pub mod mod_fx_routing_console_ui;
pub mod multiband_exciter_canvas_ui;
pub mod multitap_delay_canvas_ui;
pub mod organ_drawbar_rotary_canvas_ui;
pub mod organ_register_console_ui;
pub mod pack_manager;
pub mod project_diff_merge_ui;
pub mod recording_studio;
pub mod recovery_healer_ui;
pub mod saturator_topology_console_ui;
pub mod scale_viewport_hud_ui;
pub mod session_review_panel_ui;
pub mod session_studio_ui;
pub mod sound_library_studio_ui;
pub mod spatial_studio_ui;
pub mod tonewheel_organ_studio_ui;
pub mod vocoder_carrier_console_ui;
pub mod vocoder_filterbank_canvas_ui;

pub mod spectral_repair_canvas_ui;
pub mod studio_dock_host_ui;
pub mod studio_launcher_hub_ui;

pub mod forensic_custody_audit_view;
pub mod forensic_enf_timeline_view;
pub mod glacier_rift_bubble_monitor_ui;
pub mod hydro_bearing_target_ui;
pub mod hydro_lofar_waterfall_ui;
pub mod ice_shelf_calving_ledger_ui;
pub mod interactive_guide_cheatsheet_ui;
pub mod perspective_nav_bar_ui;
pub mod podcast_chapter_publish_ui;
pub mod quick_command_palette_ui;
pub mod startup_launchpad_ui;
