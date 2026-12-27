pub mod automation;
pub mod canvas;
pub mod ghost;
pub mod hit_test;
pub mod waveform;

use std::collections::BTreeMap;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, TextStyle, ui_key,
};
use unbound_daw_core::audio_clip::WaveformPeaks;
use unbound_daw_core::audio_record::AudioRecordState;
use unbound_daw_core::automation::AutomationTarget;
use unbound_daw_core::automix::AutoMixSessionSnapshot;
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::midi_record::MidiRecordingSnapshot;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};

use crate::views::tracks::build_track_header_list_with_audio_record;
use crate::views::viewmodel::{
    QuantizeGrid, TimelineViewState, WorkspaceAction, automation_target_label,
};

pub use automation::{
    AUTOMATION_INACTIVE_NODE_RADIUS_PX, AUTOMATION_NODE_RADIUS_PX,
    AUTOMATION_NODE_SELECTED_RADIUS_PX, AUTOMATION_TENSION_HANDLE_HOVER_RADIUS_PX,
    AUTOMATION_TENSION_HANDLE_RADIUS_PX, AUTOMATION_TENSION_MIN_SEG_WIDTH_PX,
    automation_curve_draw_color, build_lane_curve_points, clamp_capsule_rect,
    compute_capsule_width_px, push_automation_overlays, push_automation_overlays_with_theme,
    push_dashed_polyline,
};
pub use canvas::{
    build_timeline_draw_commands, build_timeline_draw_commands_full,
    build_timeline_draw_commands_with_diff, build_timeline_draw_commands_with_theme,
};
pub use ghost::{
    push_automix_track_ghost_overlays, push_clip_ghost_overlays, push_midi_record_overdub_ghost,
};
pub use hit_test::{
    AUTOMATION_HIT_RADIUS_PX, AUTOMATION_TENSION_HIT_RADIUS_PX, AutomationHit,
    hit_test_automation_point, hit_test_automation_segment, hit_test_automation_tension_handle,
    hit_test_loop_brace, hit_test_timeline_audio_clip, hit_test_timeline_clip,
};
pub use waveform::{
    WAVEFORM_MIN_BAR_STEP_PX, compute_fade_curve_points, evaluate_fade_envelope,
    push_track_audio_clips, select_waveform_peak_level,
};

pub const TIMELINE_RULER_HEIGHT_PX: f32 = 32.0;
pub const TIMELINE_LOOP_LANE_HEIGHT_PX: f32 = 14.0;
pub const LOOP_BRACE_HANDLE_PX: f32 = 8.0;
pub const CLIP_RESIZE_HANDLE_PX: f32 = 8.0;

pub const KEY_TIMELINE_ROOT: u64 = 0xD2C0_0001;
pub const KEY_TIMELINE_CANVAS: u64 = 0xD2C0_0002;
pub const KEY_TIMELINE_QUANTIZE: u64 = 0xD2C0_0003;
pub const KEY_TIMELINE_SPLIT_BTN: u64 = 0xD2C0_0004;
pub const KEY_TIMELINE_DUP_BTN: u64 = 0xD2C0_0005;
pub const KEY_TIMELINE_DEL_BTN: u64 = 0xD2C0_0006;
pub const KEY_TIMELINE_AUTO_TOGGLE: u64 = 0xD2C0_0007;
pub const KEY_TIMELINE_AUTO_LANE_BTN: u64 = 0xD2C0_0008;
pub const KEY_TIMELINE_AUTO_DEL_BTN: u64 = 0xD2C0_0009;

pub fn build_arrangement_timeline_view(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    header_width_px: f32,
    canvas_width: f32,
    canvas_height: f32,
    view: &mut ViewBuilder<'_>,
) {
    build_arrangement_timeline_view_full(
        project,
        view_state,
        playhead_tick,
        header_width_px,
        canvas_width,
        canvas_height,
        None,
        None,
        None,
        None,
        true,
        view,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn build_arrangement_timeline_view_with_diff(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    header_width_px: f32,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    build_arrangement_timeline_view_full(
        project,
        view_state,
        playhead_tick,
        header_width_px,
        canvas_width,
        canvas_height,
        diff_overlay,
        None,
        None,
        None,
        true,
        view,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn build_arrangement_timeline_view_with_theme(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    header_width_px: f32,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    is_dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    build_arrangement_timeline_view_full(
        project,
        view_state,
        playhead_tick,
        header_width_px,
        canvas_width,
        canvas_height,
        diff_overlay,
        None,
        None,
        None,
        is_dark,
        view,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn build_arrangement_timeline_view_full(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    header_width_px: f32,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    waveform_cache: Option<&BTreeMap<AudioAssetId, WaveformPeaks>>,
    midi_recording: Option<&MidiRecordingSnapshot>,
    automix: Option<&AutoMixSessionSnapshot>,
    is_dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    build_arrangement_timeline_view_with_audio_record(
        project,
        view_state,
        playhead_tick,
        header_width_px,
        canvas_width,
        canvas_height,
        diff_overlay,
        waveform_cache,
        midi_recording,
        None,
        automix,
        is_dark,
        view,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn build_arrangement_timeline_view_with_audio_record(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    header_width_px: f32,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    waveform_cache: Option<&BTreeMap<AudioAssetId, WaveformPeaks>>,
    midi_recording: Option<&MidiRecordingSnapshot>,
    audio_record_state: Option<&AudioRecordState>,
    automix: Option<&AutoMixSessionSnapshot>,
    is_dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .gap(6.0);
    view.container(KEY_TIMELINE_ROOT, root_desc, |root| {
        let toolbar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .height(Dim::px(28.0))
            .gap(6.0);
        root.container(ui_key!("daw_tl_toolbar"), toolbar_desc, |bar| {
            bar.text(
                ui_key!("daw_tl_title"),
                "编曲时间轴",
                TextStyle::sized(13.0),
            );

            let q_seg =
                SegmentedDesc::new(Rect::ZERO, &["1/4", "1/8", "1/16", "1/32", "1/8T", "1/16T"])
                    .with_selected(view_state.quantize_grid.index());
            bar.segmented_action(KEY_TIMELINE_QUANTIZE, q_seg, |idx| {
                WorkspaceAction::SetTimelineQuantize(QuantizeGrid::from_index(idx))
            });
            bar.declare_semantic(KEY_TIMELINE_QUANTIZE, Role::RadioGroup, "时间轴量化精度");

            let auto_btn = ButtonDesc::toggle_button("自动化", view_state.automation.visible)
                .compact()
                .with_accessible_name("切换自动化曲线显示");
            bar.button_action(
                KEY_TIMELINE_AUTO_TOGGLE,
                auto_btn,
                WorkspaceAction::ToggleAutomationOverlay,
            );

            if view_state.automation.visible {
                if let Some(track_id) = view_state
                    .selected_track_id
                    .or_else(|| project.tracks.keys().next().copied())
                {
                    let active_label = view_state
                        .automation
                        .selected_lane_id
                        .and_then(|lid| project.automation_lanes.get(&lid))
                        .map(|lane| automation_target_label(&lane.target))
                        .unwrap_or("音量");
                    let lane_btn = ButtonDesc::new(Rect::ZERO, format!("曲线：{active_label}"))
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name("为当前音轨创建或选择音量自动化曲线");
                    bar.button_action(
                        KEY_TIMELINE_AUTO_LANE_BTN,
                        lane_btn,
                        WorkspaceAction::EnsureTrackAutomationLane {
                            track_id,
                            target: AutomationTarget::TrackGainDb { track_id },
                        },
                    );
                }

                if let (Some(lane_id), Some(point_id)) = (
                    view_state.automation.selected_lane_id,
                    view_state.automation.selected_point_id,
                ) {
                    let del_pt_btn = ButtonDesc::new(Rect::ZERO, "删节点")
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name("删除选中的自动化关键帧");
                    bar.button_action(
                        KEY_TIMELINE_AUTO_DEL_BTN,
                        del_pt_btn,
                        WorkspaceAction::RemoveAutomationPoint { lane_id, point_id },
                    );
                }
            }

            if let (Some(track_id), Some(clip_id)) =
                (view_state.selected_track_id, view_state.selected_clip_id)
            {
                let split_btn = ButtonDesc::new(Rect::ZERO, "切分")
                    .with_variant(ButtonVariant::Secondary)
                    .compact()
                    .with_accessible_name("在播放头切分选中片段");
                bar.button_action(
                    KEY_TIMELINE_SPLIT_BTN,
                    split_btn,
                    WorkspaceAction::SplitMidiClip {
                        track_id,
                        clip_id,
                        split_tick: playhead_tick,
                    },
                );

                if let Some(clip) = project
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.clips.get(&clip_id))
                {
                    let target_start = clip.start.get().saturating_add(clip.duration.get());
                    let dup_btn = ButtonDesc::new(Rect::ZERO, "复制")
                        .with_variant(ButtonVariant::Secondary)
                        .compact()
                        .with_accessible_name("复制选中片段");
                    bar.button_action(
                        KEY_TIMELINE_DUP_BTN,
                        dup_btn,
                        WorkspaceAction::DuplicateMidiClip {
                            track_id,
                            source_clip_id: clip_id,
                            target_start_tick: target_start,
                        },
                    );
                }

                let del_btn = ButtonDesc::new(Rect::ZERO, "删除片段")
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("删除选中片段");
                bar.button_action(
                    KEY_TIMELINE_DEL_BTN,
                    del_btn,
                    WorkspaceAction::RemoveMidiClip { track_id, clip_id },
                );
            }

            if project.loop_enabled
                && let Some(range) = project.loop_region
            {
                let bars = (range.end().get().saturating_sub(range.start().get()))
                    / (PPQ * u64::from(project.timebase.time_signature().numerator().max(1)));
                bar.badge(
                    ui_key!("daw_tl_loop_badge"),
                    BadgeDesc::label(format!("循环 {} 小节", bars.max(1))),
                );
            }
        });

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(6.0);
        root.container(ui_key!("daw_tl_body"), body_desc, |row| {
            let track_refs: Vec<_> = project.tracks.values().collect();
            build_track_header_list_with_audio_record(
                &track_refs,
                view_state.selected_track_id,
                header_width_px,
                audio_record_state,
                row,
            );

            let commands = build_timeline_draw_commands_full(
                project,
                view_state,
                playhead_tick,
                canvas_width,
                canvas_height,
                diff_overlay,
                waveform_cache,
                midi_recording,
                automix,
                is_dark,
            );
            row.canvas_draw_list(
                KEY_TIMELINE_CANVAS,
                Some(Vec2::new(canvas_width, canvas_height)),
                commands,
            );
            row.declare_semantic(KEY_TIMELINE_CANVAS, Role::Canvas, "多轨编曲时间轴画布");
        });
    });
}
