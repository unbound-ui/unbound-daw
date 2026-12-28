use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::audio_clip::WaveformPeaks;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::timeline::waveform::select_waveform_peak_level;
use crate::views::timeline_elastic::copy::{
    COPY_ACC_CYCLE_CURVE, COPY_ACC_ELASTIC_CANVAS, COPY_ACC_REDO, COPY_ACC_RESET_ALL,
    COPY_ACC_RESET_ANCHOR, COPY_ACC_TOGGLE_SNAP, COPY_ACC_UNDO, COPY_BTN_CYCLE_CURVE,
    COPY_BTN_REDO, COPY_BTN_RESET_ALL, COPY_BTN_RESET_ANCHOR, COPY_BTN_UNDO, COPY_EMPTY_CLIP_HINT,
    COPY_PANEL_TITLE, COPY_SNAP_OFF, COPY_SNAP_ON, fade_curve_label, format_crossfade_capsule,
    format_curvature_capsule, format_fade_duration_capsule, format_warp_ratio_badge,
    format_warp_summary, stretch_mode_label,
};
use crate::views::timeline_elastic::fade_handles::push_fade_overlay_commands;
use crate::views::timeline_elastic::warp_markers::{
    WarpRatioBadgeLayout, push_warp_overlay_commands,
};
use crate::views::timeline_elastic::{
    ElasticClipOverlayModel, ElasticDragPreview, TimelineElasticAction, TimelineElasticState,
};
use crate::views::tracks::is_dark_theme;
use crate::views::viewmodel::TimelineViewState;

const fn elastic_key(name: &str) -> u64 {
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

pub const KEY_ELASTIC_ROOT: u64 = elastic_key("daw_timeline_elastic_root");
pub const KEY_ELASTIC_TOOLBAR: u64 = elastic_key("daw_timeline_elastic_toolbar");
pub const KEY_ELASTIC_CAPSULE_ROW: u64 = elastic_key("daw_timeline_elastic_capsule_row");
pub const KEY_ELASTIC_CANVAS: u64 = elastic_key("daw_timeline_elastic_canvas");
pub const KEY_ELASTIC_CYCLE_CURVE_BTN: u64 = elastic_key("daw_timeline_elastic_cycle_curve_btn");
pub const KEY_ELASTIC_SNAP_BTN: u64 = elastic_key("daw_timeline_elastic_snap_btn");
pub const KEY_ELASTIC_RESET_ANCHOR_BTN: u64 = elastic_key("daw_timeline_elastic_reset_anchor_btn");
pub const KEY_ELASTIC_RESET_ALL_BTN: u64 = elastic_key("daw_timeline_elastic_reset_all_btn");
pub const KEY_ELASTIC_UNDO_BTN: u64 = elastic_key("daw_timeline_elastic_undo_btn");
pub const KEY_ELASTIC_REDO_BTN: u64 = elastic_key("daw_timeline_elastic_redo_btn");

pub struct TimelineElasticViewProps<'a> {
    pub model: Option<&'a ElasticClipOverlayModel>,
    pub waveform: Option<&'a WaveformPeaks>,
    pub view_state: &'a TimelineViewState,
    pub bpm_milli: u32,
    pub can_undo: bool,
    pub can_redo: bool,
    pub canvas_size: Vec2,
}

pub fn build_timeline_elastic_canvas_commands(
    state: &TimelineElasticState,
    model: &ElasticClipOverlayModel,
    waveform: Option<&WaveformPeaks>,
    view_state: &TimelineViewState,
    canvas_w: f32,
    canvas_h: f32,
) -> (Vec<Draw2dCommand>, Vec<WarpRatioBadgeLayout>) {
    let is_dark = is_dark_theme(state.theme);
    let resolved = state.resolved_preview_model(model);
    let mut cmds = Vec::with_capacity(128);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: if is_dark {
            Draw2dColor::Rgba([17, 24, 39, 255])
        } else {
            Draw2dColor::Rgba([248, 250, 252, 255])
        },
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let clip_start = resolved.clip_start_tick;
    let clip_end = clip_start.saturating_add(resolved.clip_duration_ticks);
    let x0 = view_state.tick_to_x(clip_start).clamp(6.0, canvas_w - 12.0);
    let x1 = view_state
        .tick_to_x(clip_end)
        .clamp(x0 + 8.0, canvas_w - 6.0);
    let clip_rect = Rect::new(x0, 8.0, (x1 - x0).max(8.0), (canvas_h - 16.0).max(24.0));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clip_rect,
        radii: [5.0; 4],
        fill: if is_dark {
            Draw2dColor::Rgba([30, 41, 59, 230])
        } else {
            Draw2dColor::Rgba([226, 232, 240, 235])
        },
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_waveform_bars(&mut cmds, clip_rect, waveform, is_dark);

    let active_fade_in = matches!(
        state.active_drag,
        Some(ElasticDragPreview::FadeIn { .. } | ElasticDragPreview::FadeInCurvature { .. })
    );
    let active_fade_out = matches!(
        state.active_drag,
        Some(ElasticDragPreview::FadeOut { .. } | ElasticDragPreview::FadeOutCurvature { .. })
    );
    push_fade_overlay_commands(
        &mut cmds,
        &resolved,
        clip_rect,
        view_state,
        is_dark,
        active_fade_in,
        active_fade_out,
    );

    let active_anchor_id = match state.active_drag {
        Some(ElasticDragPreview::WarpAnchor { anchor_id, .. }) => Some(anchor_id),
        _ => state.selected_anchor_id,
    };
    let badges = push_warp_overlay_commands(
        &mut cmds,
        &resolved,
        clip_rect,
        view_state,
        state.scale_factor,
        is_dark,
        active_anchor_id,
    );

    (cmds, badges)
}

fn push_waveform_bars(
    cmds: &mut Vec<Draw2dCommand>,
    clip_rect: Rect,
    waveform: Option<&WaveformPeaks>,
    is_dark: bool,
) {
    let Some(peaks) = waveform else {
        return;
    };
    if peaks.is_empty() || clip_rect.size.x <= 4.0 {
        return;
    }
    let frames_per_px = (peaks.source_frame_count as f64 / f64::from(clip_rect.size.x)).max(1.0);
    let Some(level) = select_waveform_peak_level(peaks, frames_per_px) else {
        return;
    };
    let bar_count = ((clip_rect.size.x / 3.0).floor() as usize).clamp(8, 96);
    let step_x = clip_rect.size.x / bar_count as f32;
    let mid_y = clip_rect.origin.y + clip_rect.size.y * 0.5;
    let half_h = (clip_rect.size.y * 0.42).max(4.0);
    let wave_color = if is_dark {
        Draw2dColor::Rgba([226, 232, 240, 210])
    } else {
        Draw2dColor::Rgba([30, 41, 59, 195])
    };
    let buckets = &level.buckets;
    for i in 0..bar_count {
        let b_idx = (i * buckets.len()) / bar_count;
        let (min_v, max_v) = buckets[b_idx.min(buckets.len() - 1)].mono_min_max();
        let top = mid_y - max_v.clamp(-1.0, 1.0) * half_h;
        let bottom = mid_y - min_v.clamp(-1.0, 1.0) * half_h;
        let h = (bottom - top).abs().max(1.5);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                clip_rect.origin.x + i as f32 * step_x,
                top.min(bottom),
                (step_x - 1.0).max(1.2),
                h,
            ),
            fill: wave_color,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.85,
        });
    }
}

pub fn build_timeline_elastic_panel(
    state: &TimelineElasticState,
    props: &TimelineElasticViewProps<'_>,
    view: &mut ViewBuilder<'_>,
) {
    let is_dark = is_dark_theme(state.theme);
    let compact = state.is_compact_viewport();
    let surface = if is_dark {
        Token::SURFACE_RAISED
    } else {
        Token::SURFACE
    };

    let root_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .fill(surface.raw())
        .gap(6.0);

    view.container(KEY_ELASTIC_ROOT, root_desc, |root| {
        build_toolbar(state, props, compact, root);

        let Some(model) = props.model else {
            root.text(
                ui_key!("daw_elastic_empty_hint"),
                COPY_EMPTY_CLIP_HINT,
                TextStyle::sized(12.0),
            );
            return;
        };

        let resolved = state.resolved_preview_model(model);
        build_capsule_row(state, &resolved, props.bpm_milli, compact, root);

        let canvas_w = props.canvas_size.x.max(240.0);
        let canvas_h = props.canvas_size.y.max(96.0);
        let (cmds, badges) = build_timeline_elastic_canvas_commands(
            state,
            &resolved,
            props.waveform,
            props.view_state,
            canvas_w,
            canvas_h,
        );
        root.canvas_draw_list(
            KEY_ELASTIC_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );
        root.declare_semantic(KEY_ELASTIC_CANVAS, Role::Canvas, COPY_ACC_ELASTIC_CANVAS);

        if !badges.is_empty() {
            let badge_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(4.0);
            root.container(ui_key!("daw_elastic_ratio_badges"), badge_row, |row| {
                for (idx, badge) in badges.iter().enumerate() {
                    row.badge(
                        elastic_key("daw_elastic_ratio_badge").wrapping_add(idx as u64),
                        BadgeDesc::label(badge.text.clone()),
                    );
                }
            });
        }
    });
}

fn build_toolbar(
    state: &TimelineElasticState,
    props: &TimelineElasticViewProps<'_>,
    compact: bool,
    root: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    root.container(KEY_ELASTIC_TOOLBAR, row_desc, |bar| {
        if !compact {
            bar.text(
                ui_key!("daw_elastic_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(12.5),
            );
        }

        let curve_text = props
            .model
            .map_or(COPY_BTN_CYCLE_CURVE, |m| fade_curve_label(m.fade_curve));
        bar.button_action(
            KEY_ELASTIC_CYCLE_CURVE_BTN,
            ButtonDesc::new(Rect::ZERO, curve_text)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            TimelineElasticAction::CycleFadeCurve,
        );
        bar.declare_semantic(
            KEY_ELASTIC_CYCLE_CURVE_BTN,
            Role::Button,
            COPY_ACC_CYCLE_CURVE,
        );

        let snap_text = if state.snap_to_grid {
            COPY_SNAP_ON
        } else {
            COPY_SNAP_OFF
        };
        bar.button_action(
            KEY_ELASTIC_SNAP_BTN,
            ButtonDesc::new(Rect::ZERO, snap_text)
                .with_variant(if state.snap_to_grid {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            TimelineElasticAction::ToggleGridSnap,
        );
        bar.declare_semantic(KEY_ELASTIC_SNAP_BTN, Role::Button, COPY_ACC_TOGGLE_SNAP);

        bar.button_action(
            KEY_ELASTIC_RESET_ANCHOR_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_ANCHOR)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            TimelineElasticAction::ResetSelectedAnchor,
        );
        bar.declare_semantic(
            KEY_ELASTIC_RESET_ANCHOR_BTN,
            Role::Button,
            COPY_ACC_RESET_ANCHOR,
        );

        bar.button_action(
            KEY_ELASTIC_RESET_ALL_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_ALL)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            TimelineElasticAction::ResetAllAnchors,
        );
        bar.declare_semantic(KEY_ELASTIC_RESET_ALL_BTN, Role::Button, COPY_ACC_RESET_ALL);

        bar.button_action(
            KEY_ELASTIC_UNDO_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_UNDO)
                .with_variant(if props.can_undo {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            TimelineElasticAction::Undo,
        );
        bar.declare_semantic(KEY_ELASTIC_UNDO_BTN, Role::Button, COPY_ACC_UNDO);

        bar.button_action(
            KEY_ELASTIC_REDO_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_REDO)
                .with_variant(if props.can_redo {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            TimelineElasticAction::Redo,
        );
        bar.declare_semantic(KEY_ELASTIC_REDO_BTN, Role::Button, COPY_ACC_REDO);
    });
}

fn build_capsule_row(
    state: &TimelineElasticState,
    model: &ElasticClipOverlayModel,
    bpm_milli: u32,
    compact: bool,
    root: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    root.container(KEY_ELASTIC_CAPSULE_ROW, row_desc, |row| {
        row.badge(
            ui_key!("daw_elastic_badge_fade_in"),
            BadgeDesc::label(format_fade_duration_capsule(
                true,
                model.fade_in_ticks,
                bpm_milli,
            )),
        );
        row.badge(
            ui_key!("daw_elastic_badge_fade_out"),
            BadgeDesc::label(format_fade_duration_capsule(
                false,
                model.fade_out_ticks,
                bpm_milli,
            )),
        );
        row.badge(
            ui_key!("daw_elastic_badge_mode"),
            BadgeDesc::label(stretch_mode_label(model.stretch_mode)),
        );

        if let Some(drag) = &state.active_drag {
            let live_text = match *drag {
                ElasticDragPreview::FadeIn { preview_ticks, .. } => {
                    format_fade_duration_capsule(true, preview_ticks, bpm_milli)
                }
                ElasticDragPreview::FadeOut { preview_ticks, .. } => {
                    format_fade_duration_capsule(false, preview_ticks, bpm_milli)
                }
                ElasticDragPreview::FadeInCurvature {
                    preview_curvature, ..
                }
                | ElasticDragPreview::FadeOutCurvature {
                    preview_curvature, ..
                } => format_curvature_capsule(preview_curvature),
                ElasticDragPreview::WarpAnchor { local_ratio, .. } => {
                    format_warp_ratio_badge(local_ratio)
                }
            };
            row.badge(
                ui_key!("daw_elastic_badge_live_drag"),
                BadgeDesc::label(live_text),
            );
        } else if let Some(first_cf) = model.crossfades.first() {
            let cf_ticks = first_cf.end_tick.saturating_sub(first_cf.start_tick);
            row.badge(
                ui_key!("daw_elastic_badge_crossfade"),
                BadgeDesc::label(format_crossfade_capsule(cf_ticks, bpm_milli)),
            );
        } else if !compact {
            row.badge(
                ui_key!("daw_elastic_badge_warp_summary"),
                BadgeDesc::label(format_warp_summary(
                    model.warp_anchors.len(),
                    model.transients_ticks.len(),
                )),
            );
        }
    });
}
