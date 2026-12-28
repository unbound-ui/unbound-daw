pub mod audio_to_patch;
pub mod automix;
pub mod file_dialog;
pub mod freeze_panel;
pub mod layout;
pub mod mastering_rack;
pub mod meters;
pub mod mixer;
pub mod piano_roll;
pub mod piano_roll_expr;
pub mod project_ux;
pub mod sampler_matrix;
pub mod shortcuts;
pub mod tempo_track;
pub mod timeline;
pub mod timeline_elastic;
pub mod tracks;
pub mod transport;
pub mod viewmodel;
pub mod whitebox;

use std::collections::BTreeMap;

use unbound_app::prelude::{Dim, DividerDesc, RawNodeDesc, ui_key};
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
use unbound_ui::theme::Token;

use crate::app::DawAppState;
use crate::bridge::SynthParamKey;
use crate::views::freeze_panel::FreezeWorkspaceState;
use crate::views::layout::{
    BottomDrawerTab, KEY_BOTTOM_DRAWER_ROOT, WorkspaceLayoutState, build_bottom_drawer_header,
    build_bottom_drawer_resize_handle, build_collab_strip_for_budget,
    build_recovery_banner_for_viewport, build_toast_capsule_for_width,
    compute_collab_and_toast_budgets,
};
use crate::views::meters::{StereoMeterHoldState, WorkspaceTelemetry};
use crate::views::piano_roll_expr::{
    PianoRollExprState, PianoRollExprViewProps, build_piano_roll_expr_panel,
    collect_expression_nodes,
};
use crate::views::project_ux::{MidiHotplugNotice, ProjectBundleUiSummary};
use crate::views::shortcuts::{TextInputFieldKind, TextInputFocusTracker};
use crate::views::tempo_track::TempoTrackViewState;
use crate::views::timeline_elastic::{
    ElasticClipOverlayModel, TimelineElasticState, TimelineElasticViewProps,
    build_timeline_elastic_panel,
};
use crate::views::tracks::is_dark_theme;
use crate::views::transport::TransportViewportOptions;
use crate::views::viewmodel::{FrameInvalidationTracker, PianoRollViewState, TimelineViewState};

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

const TRACK_RENAME_INPUT_KEY_MASK: u64 = 0x5452_4E4D_0000_0000;

pub const fn track_rename_input_key(track_id: u64) -> u64 {
    TRACK_RENAME_INPUT_KEY_MASK | (track_id & 0x0000_0000_FFFF_FFFF)
}

pub const fn is_track_rename_input_key(widget_key: u64) -> bool {
    (widget_key & 0xFFFF_FFFF_0000_0000) == TRACK_RENAME_INPUT_KEY_MASK
}

pub const fn resolve_text_input_field_kind(widget_key: u64) -> Option<TextInputFieldKind> {
    if widget_key == KEY_PROJECT_TITLE_INPUT {
        Some(TextInputFieldKind::ProjectTitle)
    } else if widget_key == KEY_PARAM_NUMERIC_INPUT || widget_key == KEY_TEMPO_BPM_INPUT {
        Some(TextInputFieldKind::ParamNumericInput)
    } else if is_track_rename_input_key(widget_key) {
        Some(TextInputFieldKind::TrackRename)
    } else {
        None
    }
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

#[derive(Debug, Clone, Default)]
pub struct WorkspaceViewState {
    pub layout: WorkspaceLayoutState,
    pub timeline: TimelineViewState,
    pub piano_roll: PianoRollViewState,
    pub meter_hold: StereoMeterHoldState,
    pub telemetry: WorkspaceTelemetry,
    pub invalidation: FrameInvalidationTracker,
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
}

pub struct WorkspaceShellContext<'a> {
    pub app_state: &'a DawAppState,
    pub project: &'a Project,
    pub workspace: &'a WorkspaceViewState,
    pub viewport_width: f32,
    pub viewport_height: f32,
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
    let geom = ctx
        .workspace
        .layout
        .compute_panel_rects(ctx.viewport_width, ctx.viewport_height);
    let sig = ctx.project.timebase.time_signature();
    let diff_overlay = ctx.workspace.diff_overlay.as_ref();
    let dark = is_dark_theme(ctx.app_state.theme);

    let root_desc = RawNodeDesc::container()
        .fill(Token::SURFACE.raw())
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .gap(6.0)
        .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0));
    view.container(KEY_SHELL_ROOT, root_desc, |root| {
        let transport_opts = TransportViewportOptions {
            viewport_width: ctx.viewport_width,
            project_bundle: Some(&ctx.workspace.project_bundle),
            audio_record_state: Some(&ctx.workspace.audio_record_state),
            audio_input_devices: &ctx.workspace.audio_input_devices,
            selected_audio_input_id: ctx.workspace.selected_audio_input_id.as_deref(),
            midi_hotplug: ctx.workspace.last_midi_hotplug.as_ref(),
        };
        transport::build_title_and_transport_for_viewport(
            ctx.app_state,
            sig.numerator(),
            sig.beat_unit().denominator(),
            Some(&ctx.workspace.telemetry),
            diff_overlay,
            ctx.workspace.midi_recording.as_ref(),
            &transport_opts,
            root,
        );

        let has_toast = ctx.workspace.layout.toast_notice.is_some();
        let has_automix_badge = ctx
            .workspace
            .automix
            .as_ref()
            .is_some_and(|m| m.stage != unbound_daw_core::automix::AutoMixStage::Idle);
        let collab_toast_budget = compute_collab_and_toast_budgets(
            ctx.viewport_width,
            has_toast,
            diff_overlay.is_some(),
            has_automix_badge,
        );
        let collab_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        root.container(ui_key!("daw_ws_collab_row"), collab_row_desc, |row| {
            build_collab_strip_for_budget(
                ctx.workspace.pending_collab_changes,
                ctx.workspace.collab_ab_preview_active,
                diff_overlay,
                ctx.workspace.automix.as_ref(),
                Some(collab_toast_budget),
                row,
            );
            if let Some(toast) = &ctx.workspace.layout.toast_notice {
                build_toast_capsule_for_width(toast, collab_toast_budget.toast_max_px, row);
            }
        });

        if let Some(candidate) = &ctx.workspace.recovery_candidate {
            build_recovery_banner_for_viewport(candidate, ctx.viewport_width, dark, root);
        }

        root.divider(ui_key!("daw_div_top"), DividerDesc::rule());

        let workspace_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(8.0);
        root.container(KEY_WORKSPACE_ROW, workspace_desc, |row| {
            let main_col_desc = RawNodeDesc::container()
                .flex_grow(1.0)
                .height(Dim::percent(100.0))
                .gap(4.0);
            row.container(ui_key!("daw_ws_main_col"), main_col_desc, |main_col| {
                if ctx.workspace.tempo_track.expanded {
                    let tempo_map = ctx.project.effective_tempo_map();
                    tempo_track::build_tempo_track_panel(
                        &tempo_map,
                        &ctx.workspace.tempo_track,
                        ctx.workspace.timeline.scroll_x_ticks,
                        ctx.workspace.timeline.pixels_per_tick,
                        ctx.app_state.snapshot.playhead_tick,
                        geom.timeline_width,
                        dark,
                        main_col,
                    );
                }

                ctx.workspace.freeze_ui.build_active_freeze_overlays(
                    ctx.project,
                    ctx.workspace.timeline.selected_track_id,
                    ctx.app_state.snapshot.sample_rate_hz,
                    ctx.app_state.theme,
                    main_col,
                );

                let tl_wrap = RawNodeDesc::container()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0);
                main_col.container(ui_key!("daw_ws_tl_wrap"), tl_wrap, |tl| {
                    let canvas_w =
                        (geom.timeline_width - ctx.workspace.layout.track_header_width_px - 16.0)
                            .max(240.0);
                    let canvas_h = (geom.timeline_height - 34.0).max(120.0);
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
                        tl,
                    );
                });

                if ctx.workspace.layout.bottom_drawer_open {
                    build_bottom_drawer_resize_handle(geom.timeline_width, main_col);
                }

                let drawer_desc = RawNodeDesc::container()
                    .width(Dim::percent(100.0))
                    .height(Dim::px(geom.bottom_drawer_height))
                    .fill(Token::SURFACE_RAISED.raw())
                    .gap(6.0);
                main_col.container(KEY_BOTTOM_DRAWER_ROOT, drawer_desc, |drawer| {
                    build_bottom_drawer_header(&ctx.workspace.layout, drawer);
                    if ctx.workspace.layout.bottom_drawer_open {
                        let selected_track = ctx
                            .workspace
                            .timeline
                            .selected_track_id
                            .or_else(|| ctx.project.tracks.keys().next().copied());
                        let track_name = selected_track
                            .and_then(|tid| ctx.project.tracks.get(&tid))
                            .map(|t| t.name.as_str())
                            .unwrap_or("主合成器");

                        if ctx.workspace.layout.sound_match_drawer_active {
                            audio_to_patch::build_audio_to_patch_panel_with_theme(
                                selected_track,
                                track_name,
                                ctx.workspace.audio_to_patch.as_ref(),
                                geom.timeline_width,
                                dark,
                                drawer,
                            );
                        } else if ctx.workspace.layout.automix_drawer_active {
                            automix::build_automix_panel_with_theme(
                                ctx.project,
                                ctx.workspace.automix.as_ref(),
                                geom.timeline_width,
                                dark,
                                drawer,
                            );
                        } else if ctx.workspace.layout.stem_telemetry_drawer_active {
                            ctx.workspace.freeze_ui.build_stem_drawer(
                                ctx.project,
                                selected_track,
                                ctx.app_state.snapshot.sample_rate_hz,
                                ctx.viewport_width,
                                ctx.app_state.theme,
                                drawer,
                            );
                        } else if ctx.workspace.layout.expr_drawer_active {
                            let active_clip = selected_track.and_then(|tid| {
                                let track = ctx.project.tracks.get(&tid)?;
                                ctx.workspace
                                    .timeline
                                    .selected_clip_id
                                    .and_then(|cid| track.clips.get(&cid))
                                    .or_else(|| track.clips.values().next())
                            });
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
                            expr_state.viewport_width = ctx.viewport_width;
                            let pr_w = (geom.timeline_width - 16.0).max(240.0);
                            let pr_h = (geom.bottom_drawer_height - 96.0).max(96.0);
                            let props = PianoRollExprViewProps {
                                clip: active_clip,
                                nodes: &nodes,
                                selected_count,
                                can_undo: ctx.app_state.snapshot.can_undo,
                                can_redo: ctx.app_state.snapshot.can_redo,
                                view_state: &ctx.workspace.piano_roll,
                                playhead_tick: ctx.app_state.snapshot.playhead_tick,
                                time_sig_numerator: sig.numerator(),
                                canvas_size: unbound_ui::math::Vec2::new(pr_w, pr_h),
                            };
                            build_piano_roll_expr_panel(&expr_state, &props, drawer);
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
                            elastic_state.viewport_width = ctx.viewport_width;
                            let el_w = (geom.timeline_width - 16.0).max(240.0);
                            let el_h = (geom.bottom_drawer_height - 104.0).max(96.0);
                            let props = TimelineElasticViewProps {
                                model: model.as_ref(),
                                waveform,
                                view_state: &ctx.workspace.timeline,
                                bpm_milli: ctx.app_state.snapshot.bpm_milli,
                                can_undo: ctx.app_state.snapshot.can_undo,
                                can_redo: ctx.app_state.snapshot.can_redo,
                                canvas_size: unbound_ui::math::Vec2::new(el_w, el_h),
                            };
                            build_timeline_elastic_panel(&elastic_state, &props, drawer);
                        } else {
                            match ctx.workspace.layout.bottom_drawer_tab {
                                BottomDrawerTab::PianoRoll => {
                                    let active_clip = selected_track.and_then(|tid| {
                                        let track = ctx.project.tracks.get(&tid)?;
                                        ctx.workspace
                                            .timeline
                                            .selected_clip_id
                                            .and_then(|cid| track.clips.get(&cid))
                                            .or_else(|| track.clips.values().next())
                                    });
                                    let pr_w = (geom.timeline_width - 12.0).max(240.0);
                                    let pr_h = (geom.bottom_drawer_height - 70.0).max(120.0);
                                    piano_roll::build_piano_roll_view_with_diff(
                                        selected_track,
                                        active_clip,
                                        &ctx.workspace.piano_roll,
                                        ctx.app_state.snapshot.playhead_tick,
                                        sig.numerator(),
                                        unbound_ui::math::Vec2::new(pr_w, pr_h),
                                        diff_overlay,
                                        drawer,
                                    );
                                }
                                BottomDrawerTab::Mixer => {
                                    mixer::build_mixer_panel_with_theme(
                                        ctx.project,
                                        &ctx.workspace.telemetry,
                                        ctx.app_state.snapshot.meters.left_peak,
                                        ctx.app_state.snapshot.meters.right_peak,
                                        diff_overlay,
                                        dark,
                                        drawer,
                                    );
                                }
                                BottomDrawerTab::Whitebox => {
                                    whitebox::build_whitebox_drawer_panel_with_diff(
                                        track_name,
                                        selected_track,
                                        ctx.app_state.snapshot.synth_params,
                                        diff_overlay,
                                        drawer,
                                    );
                                }
                            }
                        }
                    }
                });
            });

            if ctx.workspace.layout.right_inspector_open {
                meters::build_meters_panel_with_hold(
                    ctx.app_state,
                    Some(&ctx.workspace.meter_hold),
                    row,
                );
            }
        });

        root.divider(ui_key!("daw_div_bottom"), DividerDesc::rule());
        meters::build_status_bar_with_export_summary(
            ctx.app_state,
            Some(&ctx.workspace.telemetry),
            ctx.workspace.last_export_summary.as_ref(),
            root,
        );
    });
}
