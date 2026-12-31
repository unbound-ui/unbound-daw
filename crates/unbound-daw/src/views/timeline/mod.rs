pub mod automation;
pub mod canvas;
pub mod ghost;
pub mod hit_test;
pub mod waveform;

use std::collections::BTreeMap;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonTokens, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc,
    ui_key,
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
use unbound_ui::theme::Token;

use crate::views::design_system::{
    NARROW_BREAKPOINT_COMPACT_PX, NARROW_BREAKPOINT_STACK_PX, TOOLBAR_HEIGHT_PX, TypographyRole,
    text_style, truncate_with_ellipsis,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use crate::views::tracks::build_track_header_list_with_audio_record;
use crate::views::viewmodel::{
    MAX_FRAME_PRIMITIVES_BUDGET, QuantizeGrid, TimelineViewState, WorkspaceAction,
    automation_target_label,
};

pub use automation::{
    AUTOMATION_INACTIVE_NODE_RADIUS_PX, AUTOMATION_NODE_RADIUS_PX,
    AUTOMATION_NODE_SELECTED_RADIUS_PX, AUTOMATION_TENSION_HANDLE_HOVER_RADIUS_PX,
    AUTOMATION_TENSION_HANDLE_RADIUS_PX, AUTOMATION_TENSION_MIN_SEG_WIDTH_PX,
    automation_curve_draw_color, automation_curve_draw_color_for_theme,
    automation_curve_draw_color_for_tokens, build_lane_curve_points, clamp_capsule_rect,
    compute_capsule_width_px, push_automation_overlays, push_automation_overlays_for_theme,
    push_automation_overlays_for_tokens, push_automation_overlays_with_theme, push_dashed_polyline,
};
pub use canvas::{
    CrossfadeSeamOverlay, KEY_TIMELINE_LAYER_CACHE_ID, TakeLaneSummaryOverlay,
    build_timeline_draw_commands, build_timeline_draw_commands_for_theme,
    build_timeline_draw_commands_for_tokens, build_timeline_draw_commands_full,
    build_timeline_draw_commands_layered, build_timeline_draw_commands_layered_for_theme,
    build_timeline_draw_commands_scaled, build_timeline_draw_commands_with_diff,
    build_timeline_draw_commands_with_theme, push_collapsed_take_badge_overlays,
    push_crossfade_seam_overlays,
};
pub use ghost::{
    push_automix_track_ghost_overlays, push_automix_track_ghost_overlays_for_tokens,
    push_clip_ghost_overlays, push_frozen_track_waveform_overlays,
    push_frozen_track_waveform_overlays_for_tokens, push_midi_record_overdub_ghost,
    push_midi_record_overdub_ghost_for_tokens,
};
pub use hit_test::{
    AUTOMATION_HIT_RADIUS_PX, AUTOMATION_TENSION_HIT_RADIUS_PX, AutomationHit,
    hit_test_automation_point, hit_test_automation_segment, hit_test_automation_tension_handle,
    hit_test_loop_brace, hit_test_timeline_audio_clip, hit_test_timeline_clip,
};
pub use waveform::{
    PeakViewportRenderStats, WAVEFORM_MIN_BAR_STEP_PX, compute_fade_curve_points,
    evaluate_fade_envelope, push_peak_pyramid_waveform_bars, push_track_audio_clips,
    push_track_audio_clips_for_tokens, push_track_audio_clips_with_pyramids,
    push_track_audio_clips_with_pyramids_for_tokens, select_waveform_peak_level,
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
pub const KEY_TIMELINE_OVERFLOW_BTN: u64 = 0xD2C0_000A;

const TIMELINE_CLIP_MAX_CHARS_WIDE: usize = 18;
const TIMELINE_CLIP_MAX_CHARS_COMPACT: usize = 10;

pub const fn disabled_button_tokens() -> ButtonTokens {
    ButtonTokens {
        fill: Token::CONTROL_DISABLED_BG,
        fill_hover: Token::CONTROL_DISABLED_BG,
        fill_pressed: Token::CONTROL_DISABLED_BG,
        fill_disabled: Token::CONTROL_DISABLED_BG,
        border: Token::OUTLINE,
        label: Token::ON_DISABLED,
        label_disabled: Token::ON_DISABLED,
        focus_ring: Token::NONE,
    }
}

pub fn timeline_toolbar_is_compact(available_width_px: f32) -> bool {
    available_width_px < NARROW_BREAKPOINT_COMPACT_PX
}

pub fn format_timeline_clip_badge(clip_name: Option<&str>, compact: bool) -> String {
    match clip_name {
        Some(name) if !name.trim().is_empty() => {
            let max_chars = if compact {
                TIMELINE_CLIP_MAX_CHARS_COMPACT
            } else {
                TIMELINE_CLIP_MAX_CHARS_WIDE
            };
            truncate_with_ellipsis(name, max_chars)
        }
        _ => "未选择片段".to_string(),
    }
}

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
    let theme_id = if is_dark {
        DawThemeId::Dark
    } else {
        DawThemeId::Light
    };
    build_arrangement_timeline_view_for_theme(
        project,
        view_state,
        playhead_tick,
        header_width_px,
        canvas_width,
        canvas_height,
        diff_overlay,
        waveform_cache,
        midi_recording,
        audio_record_state,
        automix,
        theme_id,
        view,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn build_arrangement_timeline_view_for_theme(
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
    theme_id: DawThemeId,
    view: &mut ViewBuilder<'_>,
) {
    build_arrangement_timeline_view_for_tokens(
        project,
        view_state,
        playhead_tick,
        header_width_px,
        canvas_width,
        canvas_height,
        diff_overlay,
        waveform_cache,
        midi_recording,
        audio_record_state,
        automix,
        StudioThemeTokens::for_theme(theme_id),
        view,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn build_arrangement_timeline_view_for_tokens(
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
    tokens: &StudioThemeTokens,
    view: &mut ViewBuilder<'_>,
) {
    let available_width = header_width_px + canvas_width;
    let compact = timeline_toolbar_is_compact(available_width);
    let ultra_narrow = available_width < NARROW_BREAKPOINT_STACK_PX;
    let selected_clip = match (view_state.selected_track_id, view_state.selected_clip_id) {
        (Some(tid), Some(cid)) => project
            .tracks
            .get(&tid)
            .and_then(|t| t.clips.get(&cid))
            .map(|c| (tid, cid, c)),
        _ => None,
    };

    let root_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .gap(6.0);
    view.container(KEY_TIMELINE_ROOT, root_desc, |root| {
        let toolbar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .height(Dim::px(TOOLBAR_HEIGHT_PX))
            .gap(6.0);
        root.container(ui_key!("daw_tl_toolbar"), toolbar_desc, |bar| {
            let title_text = if ultra_narrow {
                "时间轴"
            } else {
                "编曲时间轴"
            };
            bar.text(
                ui_key!("daw_tl_title"),
                title_text,
                text_style(TypographyRole::SectionTitle),
            );

            let q_labels: &[&str] = if compact {
                &["1/4", "1/8", "1/16", "1/32"]
            } else {
                &["1/4", "1/8", "1/16", "1/32", "1/8T", "1/16T"]
            };
            let q_selected = view_state.quantize_grid.index().min(q_labels.len() - 1);
            let q_seg = SegmentedDesc::new(Rect::ZERO, q_labels).with_selected(q_selected);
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

            if !compact && view_state.automation.visible {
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
                } else {
                    let del_pt_btn = ButtonDesc::new(Rect::ZERO, "删节点")
                        .with_variant(ButtonVariant::Subtle)
                        .with_tokens(disabled_button_tokens())
                        .compact()
                        .with_accessible_name("删除选中的自动化关键帧（需先选择节点）");
                    bar.button(KEY_TIMELINE_AUTO_DEL_BTN, del_pt_btn);
                }
            }

            if let Some((track_id, clip_id, clip)) = selected_clip {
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

                if !compact {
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
            } else {
                let split_btn = ButtonDesc::new(Rect::ZERO, "切分")
                    .with_variant(ButtonVariant::Secondary)
                    .with_tokens(disabled_button_tokens())
                    .compact()
                    .with_accessible_name("在播放头切分选中片段（需先选择片段）");
                bar.button(KEY_TIMELINE_SPLIT_BTN, split_btn);

                if !compact {
                    let dup_btn = ButtonDesc::new(Rect::ZERO, "复制")
                        .with_variant(ButtonVariant::Secondary)
                        .with_tokens(disabled_button_tokens())
                        .compact()
                        .with_accessible_name("复制选中片段（需先选择片段）");
                    bar.button(KEY_TIMELINE_DUP_BTN, dup_btn);

                    let del_btn = ButtonDesc::new(Rect::ZERO, "删除片段")
                        .with_variant(ButtonVariant::Subtle)
                        .with_tokens(disabled_button_tokens())
                        .compact()
                        .with_accessible_name("删除选中片段（需先选择片段）");
                    bar.button(KEY_TIMELINE_DEL_BTN, del_btn);
                }
            }

            if !ultra_narrow {
                let clip_badge_text = format_timeline_clip_badge(
                    selected_clip.map(|(_, _, c)| c.name.as_str()),
                    compact,
                );
                bar.badge(
                    ui_key!("daw_tl_clip_badge"),
                    BadgeDesc::label(clip_badge_text),
                );
            }

            if compact {
                let more_btn = ButtonDesc::new(Rect::ZERO, "更多 ···")
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("展开更多时间轴操作");
                bar.button(KEY_TIMELINE_OVERFLOW_BTN, more_btn);
            } else if project.loop_enabled
                && let Some(range) = project.loop_region
            {
                let bars = (range.end().get().saturating_sub(range.start().get()))
                    / (PPQ * u64::from(project.timebase.time_signature().numerator().max(1)));
                bar.badge(
                    ui_key!("daw_tl_loop_badge"),
                    BadgeDesc::label(format!("循环 {} 小节", bars.max(1))),
                );
            }
            bar.declare_semantic(ui_key!("daw_tl_toolbar"), Role::Toolbar, "编曲时间轴工具栏");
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

            let commands = build_timeline_draw_commands_for_tokens(
                project,
                view_state,
                playhead_tick,
                canvas_width,
                canvas_height,
                diff_overlay,
                waveform_cache,
                midi_recording,
                automix,
                tokens,
                1.0,
                MAX_FRAME_PRIMITIVES_BUDGET,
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

#[cfg(test)]
mod vpolish_w2_tests {
    use super::*;
    use crate::views::piano_roll::{
        DEFAULT_NOTE_VELOCITY, KEY_PIANO_ROLL_APPLY_Q_BTN, KEY_PIANO_ROLL_DEL_BTN,
        KEY_PIANO_ROLL_OVERFLOW_BTN, adjust_velocity_with_shift, build_piano_roll_view,
        format_piano_roll_title, piano_roll_note_tooltip_desc, reset_velocity_on_double_click,
    };
    use crate::views::timeline_elastic::fade_handles::{
        adjust_curvature_with_shift, adjust_fade_ticks_with_shift, fade_handle_tooltip_desc,
        reset_fade_curvature_on_double_click,
    };
    use crate::views::timeline_elastic::warp_markers::{
        adjust_warp_anchor_tick_with_shift, is_warp_double_click_reset, warp_anchor_tooltip_desc,
    };
    use crate::views::viewmodel::{PianoRollViewState, TimelineViewState};
    use unbound_app::prelude::{AppContext, AppEvent, Application, DirtyFlags, EventOutcome};
    use unbound_app::testing::OffscreenTestHarness;
    use unbound_daw_core::model::Project;
    use unbound_daw_core::timebase::{Tick, TickRange};
    use unbound_daw_dsp::build_demo_project;
    use unbound_ui::theme::ThemeKind;

    struct VpolishW2DemoApp {
        project: Project,
        timeline_state: TimelineViewState,
        piano_roll_state: PianoRollViewState,
        viewport_w: f32,
        viewport_h: f32,
        is_dark: bool,
        with_selection: bool,
    }

    impl VpolishW2DemoApp {
        fn new(viewport_w: f32, viewport_h: f32, is_dark: bool, with_selection: bool) -> Self {
            let mut project = (*build_demo_project().expect("demo project")).clone();
            let mut first_track_clip = None;
            for (&tid, track) in &mut project.tracks {
                if let Some((&cid, clip)) = track.clips.iter_mut().next() {
                    clip.name = unbound_daw_core::NonEmptyString::new(
                        "交响弦乐主奏超长片段名称测试_最终母带版本_09",
                    )
                    .expect("clip name");
                    let first_note = clip.notes.keys().next().copied();
                    first_track_clip = Some((tid, cid, first_note));
                    break;
                }
            }

            project.loop_enabled = true;
            project.loop_region = TickRange::new(Tick::new(0), Tick::new(PPQ * 16)).ok();

            let mut timeline_state = TimelineViewState::default();
            let mut piano_roll_state = PianoRollViewState::default();
            if with_selection && let Some((tid, cid, first_note)) = first_track_clip {
                timeline_state.selected_track_id = Some(tid);
                timeline_state.selected_clip_id = Some(cid);
                if let Some(nid) = first_note {
                    piano_roll_state.selected_notes.insert(nid);
                }
            }

            Self {
                project,
                timeline_state,
                piano_roll_state,
                viewport_w,
                viewport_h,
                is_dark,
                with_selection,
            }
        }
    }

    impl Application for VpolishW2DemoApp {
        type State = ();

        fn init(&mut self, _ctx: &mut AppContext) -> Self::State {}

        fn reduce(
            &mut self,
            _state: &mut Self::State,
            _event: AppEvent,
            _ctx: &mut AppContext,
        ) -> EventOutcome {
            EventOutcome::new(DirtyFlags::NONE)
        }

        fn view(&mut self, _state: &Self::State, view: &mut ViewBuilder<'_>) {
            let header_w = 180.0_f32;
            let tl_canvas_w = (self.viewport_w - header_w - 24.0).max(240.0);
            let tl_canvas_h = (self.viewport_h * 0.44).max(180.0);
            let pr_canvas_w = (self.viewport_w - 16.0).max(240.0);
            let pr_canvas_h = (self.viewport_h * 0.40).max(160.0);

            let root = RawNodeDesc::container()
                .width(Dim::px(self.viewport_w))
                .height(Dim::px(self.viewport_h))
                .gap(8.0);
            view.container(ui_key!("vpolish_w2_demo_root"), root, |col| {
                let top_box = RawNodeDesc::container()
                    .width(Dim::px(self.viewport_w))
                    .height(Dim::px(tl_canvas_h + 44.0));
                col.container(ui_key!("vpolish_w2_tl_slot"), top_box, |slot| {
                    build_arrangement_timeline_view_with_theme(
                        &self.project,
                        &self.timeline_state,
                        PPQ * 2,
                        header_w,
                        tl_canvas_w,
                        tl_canvas_h,
                        None,
                        self.is_dark,
                        slot,
                    );
                });

                let bot_box = RawNodeDesc::container()
                    .width(Dim::px(self.viewport_w))
                    .height(Dim::px(pr_canvas_h + 44.0));
                col.container(ui_key!("vpolish_w2_pr_slot"), bot_box, |slot| {
                    let (tid, clip) = if self.with_selection {
                        let tid = self.timeline_state.selected_track_id;
                        let clip = tid.and_then(|t| {
                            self.timeline_state
                                .selected_clip_id
                                .and_then(|c| self.project.tracks.get(&t)?.clips.get(&c))
                        });
                        (tid, clip)
                    } else {
                        (None, None)
                    };
                    build_piano_roll_view(
                        tid,
                        clip,
                        &self.piano_roll_state,
                        PPQ * 2,
                        4,
                        Vec2::new(pr_canvas_w, pr_canvas_h),
                        slot,
                    );
                });
            });
        }
    }

    #[test]
    fn vpolish_w2_ellipsis_and_micro_interactions() {
        let long_name = "交响弦乐主奏超长片段名称测试_最终母带版本_09";
        let wide_badge = format_timeline_clip_badge(Some(long_name), false);
        let compact_badge = format_timeline_clip_badge(Some(long_name), true);
        assert!(wide_badge.ends_with('…'));
        assert!(compact_badge.ends_with('…'));
        assert!(compact_badge.chars().count() < wide_badge.chars().count());

        let pr_title_narrow = format_piano_roll_title(Some(long_name), 680.0);
        assert!(pr_title_narrow.ends_with('…'));

        assert_eq!(adjust_velocity_with_shift(80, 20.0, false), 100);
        assert_eq!(adjust_velocity_with_shift(80, 20.0, true), 82);
        assert_eq!(
            reset_velocity_on_double_click(200, 64),
            DEFAULT_NOTE_VELOCITY
        );
        assert_eq!(reset_velocity_on_double_click(500, 64), 64);
        let note_tip = piano_roll_note_tooltip_desc(60, 100);
        assert!(note_tip.parameter_name.contains("C4"));
        assert!(note_tip.gesture_hint.contains("Shift"));

        assert_eq!(adjust_fade_ticks_with_shift(480, 100.0, false, 1920), 580);
        assert_eq!(adjust_fade_ticks_with_shift(480, 100.0, true, 1920), 490);
        assert!((adjust_curvature_with_shift(0.0, 0.5, true) - 0.05).abs() < 1e-4);
        assert_eq!(reset_fade_curvature_on_double_click(250, 0.7), 0.0);
        assert!((reset_fade_curvature_on_double_click(600, 0.7) - 0.7).abs() < 1e-4);
        let fade_tip = fade_handle_tooltip_desc("淡入时长", "120 ms");
        assert_eq!(fade_tip.formatted_value, "120 ms");

        assert_eq!(
            adjust_warp_anchor_tick_with_shift(1000, 200.0, true, 0, 4000),
            1020
        );
        assert!(is_warp_double_click_reset(300));
        assert!(!is_warp_double_click_reset(500));
        let warp_tip = warp_anchor_tooltip_desc(1.25);
        assert_eq!(warp_tip.parameter_name, "弹性锚点");
    }

    #[test]
    fn vpolish_w2_zero_layout_shift_and_offscreen_matrix() {
        let app_unselected = VpolishW2DemoApp::new(1280.0, 800.0, true, false);
        let Ok(mut h_unselected) = OffscreenTestHarness::try_new(app_unselected, 1280, 800) else {
            return;
        };
        h_unselected.runtime_mut().set_theme(ThemeKind::Dark);
        let _ = h_unselected.render_frame(0.0).expect("render unselected");

        let app_selected = VpolishW2DemoApp::new(1280.0, 800.0, true, true);
        let Ok(mut h_selected) = OffscreenTestHarness::try_new(app_selected, 1280, 800) else {
            return;
        };
        h_selected.runtime_mut().set_theme(ThemeKind::Dark);
        let _ = h_selected.render_frame(0.0).expect("render selected");

        for key in [
            KEY_TIMELINE_SPLIT_BTN,
            KEY_TIMELINE_DUP_BTN,
            KEY_TIMELINE_DEL_BTN,
            KEY_PIANO_ROLL_APPLY_Q_BTN,
            KEY_PIANO_ROLL_DEL_BTN,
        ] {
            let r0 = h_unselected
                .runtime_mut()
                .widget_rect(key)
                .expect("unselected button rect");
            let r1 = h_selected
                .runtime_mut()
                .widget_rect(key)
                .expect("selected button rect");
            assert!(
                (r0.origin.x - r1.origin.x).abs() < 0.01,
                "layout shift detected for key {key:#x}: {} vs {}",
                r0.origin.x,
                r1.origin.x
            );
        }

        let capture_dir = std::env::var_os("VPOLISH_W2_CAPTURE_DIR").map(std::path::PathBuf::from);
        if let Some(dir) = &capture_dir {
            let _ = std::fs::create_dir_all(dir);
        }

        let matrix = [
            ("vpolish_w2_1280x800_dark", 1280u32, 800u32, ThemeKind::Dark),
            (
                "vpolish_w2_1280x800_light",
                1280u32,
                800u32,
                ThemeKind::Light,
            ),
            ("vpolish_w2_1024x720_dark", 1024u32, 720u32, ThemeKind::Dark),
            (
                "vpolish_w2_1024x720_light",
                1024u32,
                720u32,
                ThemeKind::Light,
            ),
        ];

        let mut dark_std_img = None;
        for (name, w, h, theme) in matrix {
            let is_dark = !matches!(theme, ThemeKind::Light);
            let app = VpolishW2DemoApp::new(w as f32, h as f32, is_dark, true);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
                return;
            };
            harness.runtime_mut().set_theme(theme);
            let img = harness.render_frame(0.0).expect("render matrix frame");
            let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
            assert!(!img.region_is_uniform(full_rect));

            for key in [KEY_TIMELINE_SPLIT_BTN, KEY_PIANO_ROLL_APPLY_Q_BTN] {
                let rect = harness.runtime_mut().widget_rect(key).expect("btn rect");
                assert!(rect.origin.x + rect.size.x <= w as f32 + 1.0);
            }
            if w <= 1024 {
                let tl_more = harness.runtime_mut().widget_rect(KEY_TIMELINE_OVERFLOW_BTN);
                let pr_more = harness
                    .runtime_mut()
                    .widget_rect(KEY_PIANO_ROLL_OVERFLOW_BTN);
                if let Some(r) = tl_more {
                    assert!(r.origin.x + r.size.x <= w as f32 + 1.0);
                }
                if let Some(r) = pr_more {
                    assert!(r.origin.x + r.size.x <= w as f32 + 1.0);
                }
            }

            if let Some(dir) = &capture_dir {
                let png_path = dir.join(format!("{name}.png"));
                img.save_png(&png_path).expect("save vpolish screenshot");
            }

            if name == "vpolish_w2_1280x800_dark" {
                dark_std_img = Some(img);
            } else if name == "vpolish_w2_1280x800_light"
                && let Some(dark_img) = &dark_std_img
            {
                assert!(img.diff_region_ratio(dark_img, full_rect, 4) > 0.01);
            }
        }
    }
}
