use std::collections::BTreeSet;

use unbound_app::Edges;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, BadgeDesc, ButtonDesc, ButtonVariant, Dim, DirtyFlags,
    EventOutcome, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_daw_core::mix_ergonomics::{PanLinkMode, RecallScope};
use unbound_daw_core::model::{BusTarget, MAX_TRACK_GAIN_DB, MIN_TRACK_GAIN_DB};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::mix_ergonomics::copy::{
    COPY_ACC_BATCH_BAR, COPY_ACC_INSPECTOR, COPY_ACC_ROOT, COPY_ACC_SNAPSHOT_BAR,
    COPY_ACC_STRIP_CANVAS, COPY_ATTR_SUMMARY_FADER, COPY_ATTR_SUMMARY_FULL,
    COPY_ATTR_SUMMARY_MIRROR, COPY_BADGE_CLUTCH_BANNER, COPY_BADGE_HOVER_LINK,
    COPY_BADGE_MASTER_OUT, COPY_BADGE_REORDER_ACTIVE, COPY_BTN_AB_TOGGLE, COPY_BTN_BATCH_ADD_SEND,
    COPY_BTN_CAPTURE, COPY_BTN_CLUTCH_OFF, COPY_BTN_CLUTCH_ON, COPY_BTN_CREATE_GROUP_BUS,
    COPY_BTN_LOUDNESS_OFF, COPY_BTN_LOUDNESS_ON, COPY_BTN_ROUTE_FIRST_GROUP, COPY_BTN_ROUTE_MASTER,
    COPY_BTN_UNDO, COPY_SCOPE_ALL, COPY_SCOPE_LEVELS_PAN, COPY_SCOPE_SELECTED, COPY_SCOPE_SENDS,
    COPY_SECTION_LINK_GROUPS, COPY_SECTION_SNAPSHOT_DETAIL, COPY_WORKBENCH_TITLE,
    format_compensation_readout, format_db_readout, format_member_count, format_mute_button_label,
    format_pan_readout, format_ramp_summary, format_selected_count, format_solo_button_label,
    snapshot_slot_short_label,
};
use crate::views::mix_ergonomics::state::MixErgonomicsViewState;
use crate::views::mix_ergonomics::types::{
    KEY_MIX_AB_TOGGLE_BTN, KEY_MIX_BATCH_BAR, KEY_MIX_BATCH_SEND_BTN, KEY_MIX_BODY_ROW,
    KEY_MIX_CAPTURE_BTN, KEY_MIX_CLEAR_MUTE_BTN, KEY_MIX_CLEAR_SOLO_BTN, KEY_MIX_CLUTCH_BTN,
    KEY_MIX_CREATE_GROUP_BTN, KEY_MIX_ERGO_ROOT, KEY_MIX_INSPECTOR_PANEL, KEY_MIX_LOUDNESS_BTN,
    KEY_MIX_ROUTE_GROUP_BTN, KEY_MIX_ROUTE_MASTER_BTN, KEY_MIX_SCOPE_BTN, KEY_MIX_SLOT_BTN_BASE,
    KEY_MIX_SNAPSHOT_BAR, KEY_MIX_STRIP_CANVAS, KEY_MIX_THEME_BTN, KEY_MIX_UNDO_BTN,
    MixErgonomicsAction, MixErgonomicsPalette, MixErgonomicsViewportMetrics,
    QUICK_SNAPSHOT_SLOT_COUNT, indexed_mix_ergo_key, mix_ergo_key,
};

fn db_to_fader_norm(db: f64) -> f32 {
    let min_db = -60.0_f64.max(MIN_TRACK_GAIN_DB);
    let max_db = MAX_TRACK_GAIN_DB;
    ((db.clamp(min_db, max_db) - min_db) / (max_db - min_db)) as f32
}

fn db_to_meter_norm(db: f32) -> f32 {
    ((db.clamp(-60.0, 0.0) + 60.0) / 60.0).clamp(0.0, 1.0)
}

fn recall_scope_label(scope: &RecallScope) -> &'static str {
    match scope {
        RecallScope::All => COPY_SCOPE_ALL,
        RecallScope::LevelsAndPan => COPY_SCOPE_LEVELS_PAN,
        RecallScope::SendsOnly => COPY_SCOPE_SENDS,
        RecallScope::SelectedTracksOnly(_) => COPY_SCOPE_SELECTED,
    }
}

pub fn build_strip_workbench_canvas_commands(
    state: &MixErgonomicsViewState,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let palette = MixErgonomicsPalette::for_theme(state.theme);
    let w = canvas_size.x.max(520.0);
    let h = canvas_size.y.max(320.0);
    let mut cmds = Vec::with_capacity(280);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [10.0; 4],
        fill: MixErgonomicsPalette::to_draw2d(palette.canvas_bg),
        stroke: MixErgonomicsPalette::to_draw2d(palette.border),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    let pad = if compact { 10.0 } else { 14.0 };
    let header_h = if state.core.clutch_active { 48.0 } else { 30.0 };

    if state.core.clutch_active {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(pad, pad, w - pad * 2.0, 34.0),
            radii: [6.0; 4],
            fill: MixErgonomicsPalette::to_draw2d(palette.clutch_banner_bg),
            stroke: MixErgonomicsPalette::to_draw2d(palette.clutch_banner_border),
            stroke_width: 1.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(pad + 10.0, pad + 8.0, w - pad * 2.0 - 20.0, 18.0),
            COPY_BADGE_CLUTCH_BANNER.to_string(),
            12.0,
            MixErgonomicsPalette::to_draw2d(palette.text_primary),
        ));
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(pad + 2.0, pad, 260.0, 20.0),
            COPY_BADGE_HOVER_LINK.to_string(),
            12.0,
            MixErgonomicsPalette::to_draw2d(palette.text_secondary),
        ));
        if state.drag_reorder_source.is_some() {
            cmds.push(Draw2dCommand::text(
                Rect::new((w - 220.0).max(pad + 260.0), pad, 200.0, 20.0),
                COPY_BADGE_REORDER_ACTIVE.to_string(),
                12.0,
                MixErgonomicsPalette::to_draw2d(palette.drop_indicator),
            ));
        }
    }

    let hovered_peers: BTreeSet<_> = state
        .hovered_track
        .map(|tid| state.core.linked_peers_for_track(tid))
        .unwrap_or_default();

    let strip_count = state.core.strip_order.len().max(1);
    let strip_gap = if compact { 6.0 } else { 8.0 };
    let usable_w = (w - pad * 2.0 - strip_gap * (strip_count.saturating_sub(1) as f32)).max(240.0);
    let strip_w = (usable_w / (strip_count as f32)).clamp(58.0, 124.0);
    let strip_top = pad + header_h + 14.0;
    let strip_h = (h - strip_top - pad).max(200.0);

    let mut hovered_span_min_x: Option<f32> = None;
    let mut hovered_span_max_x: Option<f32> = None;
    let mut hovered_group_color: Option<Draw2dColor> = None;

    for (idx, track_id) in state.core.strip_order.iter().enumerate() {
        let Some(track) = state.project.tracks.get(track_id) else {
            continue;
        };
        let x = pad + (idx as f32) * (strip_w + strip_gap);
        if x + strip_w > w - pad + 1.0 {
            break;
        }

        let is_selected = state.selected_tracks.contains(track_id);
        let is_hover_linked = !state.core.clutch_active && hovered_peers.contains(track_id);
        let is_dragged = state.drag_reorder_source == Some(*track_id);
        let primary_group = state.core.primary_group_for_track(*track_id);

        if is_hover_linked {
            hovered_span_min_x = Some(hovered_span_min_x.map_or(x, |cur| cur.min(x)));
            hovered_span_max_x =
                Some(hovered_span_max_x.map_or(x + strip_w, |cur| cur.max(x + strip_w)));
            if hovered_group_color.is_none()
                && let Some(group) = primary_group
            {
                hovered_group_color = Some(MixErgonomicsPalette::to_draw2d(
                    MixErgonomicsPalette::link_group_color(group.color_index),
                ));
            }
        }

        let bg = if is_dragged {
            palette.strip_drag_ghost_bg
        } else if is_hover_linked {
            palette.strip_hover_bg
        } else if is_selected {
            palette.strip_selected_bg
        } else {
            palette.strip_bg
        };

        let border = if is_hover_linked {
            primary_group
                .map(|g| MixErgonomicsPalette::link_group_color(g.color_index))
                .unwrap_or(palette.selected_border)
        } else if is_selected {
            palette.selected_border
        } else {
            palette.border
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, strip_top, strip_w, strip_h),
            radii: [7.0; 4],
            fill: MixErgonomicsPalette::to_draw2d(bg),
            stroke: MixErgonomicsPalette::to_draw2d(border),
            stroke_width: if is_hover_linked || is_selected {
                2.0
            } else {
                1.0
            },
            opacity: if is_dragged { 0.72 } else { 1.0 },
        });

        if let Some(group) = primary_group {
            let swatch = MixErgonomicsPalette::to_draw2d(MixErgonomicsPalette::link_group_color(
                group.color_index,
            ));
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x + 4.0, strip_top + 4.0, strip_w - 8.0, 6.0),
                radii: [3.0; 4],
                fill: swatch,
                stroke: swatch,
                stroke_width: 0.0,
                opacity: if group.enabled { 1.0 } else { 0.35 },
            });
        }

        cmds.push(Draw2dCommand::text(
            Rect::new(x + 5.0, strip_top + 14.0, strip_w - 10.0, 18.0),
            track.name.as_str().to_string(),
            if compact { 11.0 } else { 12.0 },
            MixErgonomicsPalette::to_draw2d(palette.text_primary),
        ));

        let bus_label = match track.output_target {
            BusTarget::Master => COPY_BADGE_MASTER_OUT.to_string(),
            BusTarget::Bus(bus_id) => state
                .project
                .buses
                .get(&bus_id)
                .map(|bus| bus.name.as_str().to_string())
                .unwrap_or_else(|| COPY_BADGE_MASTER_OUT.to_string()),
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 5.0, strip_top + 32.0, strip_w - 10.0, 15.0),
            bus_label,
            10.0,
            MixErgonomicsPalette::to_draw2d(palette.text_secondary),
        ));

        let pan_y = strip_top + 52.0;
        let pan_w = (strip_w - 14.0).max(24.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x + 7.0, pan_y, pan_w, 6.0),
            radii: [3.0; 4],
            fill: MixErgonomicsPalette::to_draw2d(palette.fader_track),
            stroke: MixErgonomicsPalette::to_draw2d(palette.border),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        let pan_center = x + 7.0 + pan_w * 0.5;
        let pan_pos = pan_center + (track.pan.get() as f32) * (pan_w * 0.46);
        let fill_x = pan_center.min(pan_pos);
        let fill_w = (pan_pos - pan_center).abs().max(3.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(fill_x, pan_y, fill_w, 6.0),
            radii: [2.0; 4],
            fill: MixErgonomicsPalette::to_draw2d(palette.fader_fill),
            stroke: MixErgonomicsPalette::to_draw2d(palette.fader_fill),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 4.0, pan_y + 9.0, strip_w - 8.0, 14.0),
            format_pan_readout(track.pan.get()),
            9.5,
            MixErgonomicsPalette::to_draw2d(palette.text_secondary),
        ));

        let fader_top = strip_top + 80.0;
        let fader_h = (strip_h - 148.0).max(80.0);
        let fader_track_x = x + strip_w * 0.34;
        let meter_x = x + strip_w * 0.64;

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(fader_track_x - 3.0, fader_top, 6.0, fader_h),
            radii: [3.0; 4],
            fill: MixErgonomicsPalette::to_draw2d(palette.fader_track),
            stroke: MixErgonomicsPalette::to_draw2d(palette.border),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        let norm = db_to_fader_norm(track.gain_db.get());
        let cap_y = fader_top + (1.0 - norm) * (fader_h - 16.0);
        let fill_h = (fader_top + fader_h - (cap_y + 8.0)).max(0.0);
        if fill_h > 1.0 {
            let fader_tint = primary_group
                .map(|g| MixErgonomicsPalette::link_group_color(g.color_index))
                .unwrap_or(palette.fader_fill);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(fader_track_x - 2.5, cap_y + 8.0, 5.0, fill_h),
                radii: [2.0; 4],
                fill: MixErgonomicsPalette::to_draw2d(fader_tint),
                stroke: MixErgonomicsPalette::to_draw2d(fader_tint),
                stroke_width: 0.0,
                opacity: 0.85,
            });
        }

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(fader_track_x - 12.0, cap_y, 24.0, 14.0),
            radii: [3.0; 4],
            fill: MixErgonomicsPalette::to_draw2d(palette.fader_cap),
            stroke: MixErgonomicsPalette::to_draw2d(palette.border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(fader_track_x - 9.0, cap_y + 7.0),
            end: Vec2::new(fader_track_x + 9.0, cap_y + 7.0),
            color: MixErgonomicsPalette::to_draw2d(palette.fader_cap_line),
            width: 1.6,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(meter_x, fader_top, 10.0, fader_h),
            radii: [3.0; 4],
            fill: MixErgonomicsPalette::to_draw2d(palette.meter_bg),
            stroke: MixErgonomicsPalette::to_draw2d(palette.border),
            stroke_width: 0.6,
            opacity: 1.0,
        });
        let meter_db = state
            .track_meter_levels_db
            .get(track_id)
            .copied()
            .unwrap_or(-24.0);
        let meter_norm = if track.mute {
            0.05
        } else {
            db_to_meter_norm(meter_db)
        };
        let meter_fill_h = (fader_h * meter_norm).max(2.0);
        let meter_color = if meter_db > -3.0 {
            palette.meter_hot
        } else if meter_db > -12.0 {
            palette.meter_mid
        } else {
            palette.meter_low
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                meter_x + 1.5,
                fader_top + fader_h - meter_fill_h,
                7.0,
                meter_fill_h,
            ),
            radii: [2.0; 4],
            fill: MixErgonomicsPalette::to_draw2d(meter_color),
            stroke: MixErgonomicsPalette::to_draw2d(meter_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let readout_y = fader_top + fader_h + 8.0;
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 4.0, readout_y, strip_w - 8.0, 16.0),
            format_db_readout(track.gain_db.get()),
            10.5,
            MixErgonomicsPalette::to_draw2d(palette.text_primary),
        ));

        let badge_y = readout_y + 20.0;
        let half_w = ((strip_w - 14.0) * 0.5).max(18.0);
        let mute_fill = if track.mute {
            palette.mute_active
        } else {
            palette.fader_track
        };
        let solo_fill = if track.solo {
            palette.solo_active
        } else {
            palette.fader_track
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x + 5.0, badge_y, half_w, 18.0),
            radii: [4.0; 4],
            fill: MixErgonomicsPalette::to_draw2d(mute_fill),
            stroke: MixErgonomicsPalette::to_draw2d(palette.border),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 7.0, badge_y + 2.0, half_w - 4.0, 14.0),
            "静".to_string(),
            10.0,
            MixErgonomicsPalette::to_draw2d(palette.text_primary),
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x + 9.0 + half_w, badge_y, half_w, 18.0),
            radii: [4.0; 4],
            fill: MixErgonomicsPalette::to_draw2d(solo_fill),
            stroke: MixErgonomicsPalette::to_draw2d(palette.border),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 11.0 + half_w, badge_y + 2.0, half_w - 4.0, 14.0),
            "独".to_string(),
            10.0,
            MixErgonomicsPalette::to_draw2d(palette.text_primary),
        ));
    }

    if let (Some(min_x), Some(max_x), Some(group_color)) =
        (hovered_span_min_x, hovered_span_max_x, hovered_group_color)
    {
        let bridge_y = strip_top - 7.0;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(min_x + 8.0, bridge_y),
            end: Vec2::new(max_x - 8.0, bridge_y),
            color: group_color,
            width: 3.0,
            opacity: 0.95,
        });
    }

    if let Some(target_idx) = state.drag_reorder_target_index {
        let clamped_idx = target_idx.min(strip_count);
        let line_x = (pad + (clamped_idx as f32) * (strip_w + strip_gap) - strip_gap * 0.5)
            .clamp(pad, w - pad);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(line_x, strip_top - 4.0),
            end: Vec2::new(line_x, strip_top + strip_h + 4.0),
            color: MixErgonomicsPalette::to_draw2d(palette.drop_indicator),
            width: 3.2,
            opacity: 1.0,
        });
    }

    cmds
}

pub fn build_mix_ergonomics_view(
    state: &MixErgonomicsViewState,
    metrics: MixErgonomicsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let outer_pad = if metrics.compact { 8.0 } else { 12.0 };
    let gap = if metrics.compact { 8.0 } else { 10.0 };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width_px))
        .height(Dim::px(metrics.viewport_height_px))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(outer_pad, outer_pad, outer_pad, outer_pad))
        .gap(gap);

    view.container(KEY_MIX_ERGO_ROOT, root_desc, |root| {
        build_snapshot_bar(state, metrics, root);

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .height(Dim::px(metrics.body_height_px))
            .gap(gap);
        root.container(KEY_MIX_BODY_ROW, body_desc, |body| {
            let canvas_cmds = build_strip_workbench_canvas_commands(
                state,
                metrics.strip_canvas_size,
                metrics.compact,
            );
            body.canvas_draw_list(
                KEY_MIX_STRIP_CANVAS,
                Some(metrics.strip_canvas_size),
                canvas_cmds,
            );
            body.declare_semantic(KEY_MIX_STRIP_CANVAS, Role::Group, COPY_ACC_STRIP_CANVAS);

            build_inspector_panel(state, metrics, body);
        });

        build_batch_routing_bar(state, metrics, root);
        root.declare_semantic(KEY_MIX_ERGO_ROOT, Role::Group, COPY_ACC_ROOT);
    });
}

fn build_snapshot_bar(
    state: &MixErgonomicsViewState,
    metrics: MixErgonomicsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::px(metrics.snapshot_bar_height_px))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(if metrics.compact { 6.0 } else { 8.0 });

    view.container(KEY_MIX_SNAPSHOT_BAR, bar_desc, |bar| {
        bar.text(
            mix_ergo_key("daw_mix_ergo_title"),
            COPY_WORKBENCH_TITLE,
            TextStyle::sized(if metrics.compact { 14.0 } else { 16.0 }),
        );

        for slot in 0..QUICK_SNAPSHOT_SLOT_COUNT {
            let slot_u8 = slot as u8;
            let active = state.core.active_snapshot_slot == Some(slot_u8);
            let label = snapshot_slot_short_label(slot_u8);
            let btn = ButtonDesc::new(Rect::ZERO, label)
                .with_variant(if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(label);
            bar.button_action(
                indexed_mix_ergo_key(KEY_MIX_SLOT_BTN_BASE, slot),
                btn,
                MixErgonomicsAction::RecallSnapshotSlot(slot_u8),
            );
        }

        let ab_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_AB_TOGGLE)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_AB_TOGGLE);
        bar.button_action(
            KEY_MIX_AB_TOGGLE_BTN,
            ab_btn,
            MixErgonomicsAction::ToggleAbSnapshot,
        );

        let loud_label = if state.core.loudness_match_enabled {
            COPY_BTN_LOUDNESS_ON
        } else {
            COPY_BTN_LOUDNESS_OFF
        };
        let loud_btn = ButtonDesc::new(Rect::ZERO, loud_label)
            .with_variant(if state.core.loudness_match_enabled {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(loud_label);
        bar.button_action(
            KEY_MIX_LOUDNESS_BTN,
            loud_btn,
            MixErgonomicsAction::ToggleLoudnessMatch,
        );

        bar.badge(
            mix_ergo_key("daw_mix_ergo_comp_badge"),
            BadgeDesc::label(format_compensation_readout(state.core.last_compensation_db)),
        );

        let scope_label = recall_scope_label(&state.core.recall_scope);
        let scope_btn = ButtonDesc::new(Rect::ZERO, scope_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(scope_label);
        bar.button_action(
            KEY_MIX_SCOPE_BTN,
            scope_btn,
            MixErgonomicsAction::CycleRecallScope,
        );

        let cap_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CAPTURE)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_CAPTURE);
        bar.button_action(
            KEY_MIX_CAPTURE_BTN,
            cap_btn,
            MixErgonomicsAction::CaptureActiveSnapshot,
        );

        let undo_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_UNDO)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_UNDO);
        bar.button_action(KEY_MIX_UNDO_BTN, undo_btn, MixErgonomicsAction::Undo);

        let theme_label = state.theme.label();
        let theme_btn = ButtonDesc::new(Rect::ZERO, theme_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(theme_label);
        bar.button_action(
            KEY_MIX_THEME_BTN,
            theme_btn,
            MixErgonomicsAction::ToggleTheme,
        );

        bar.declare_semantic(KEY_MIX_SNAPSHOT_BAR, Role::Group, COPY_ACC_SNAPSHOT_BAR);
    });
}

fn build_inspector_panel(
    state: &MixErgonomicsViewState,
    metrics: MixErgonomicsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.inspector_width_px))
        .height(Dim::px(metrics.body_height_px))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 10.0, 10.0, 10.0))
        .gap(8.0);

    view.container(KEY_MIX_INSPECTOR_PANEL, panel_desc, |panel| {
        panel.text(
            mix_ergo_key("daw_mix_ergo_groups_hdr"),
            COPY_SECTION_LINK_GROUPS,
            TextStyle::sized(if metrics.compact { 13.0 } else { 15.0 }),
        );

        let clutch_label = if state.core.clutch_active {
            COPY_BTN_CLUTCH_ON
        } else {
            COPY_BTN_CLUTCH_OFF
        };
        let clutch_btn = ButtonDesc::new(Rect::ZERO, clutch_label)
            .with_variant(if state.core.clutch_active {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(clutch_label);
        panel.button_action(
            KEY_MIX_CLUTCH_BTN,
            clutch_btn,
            MixErgonomicsAction::ToggleClutch,
        );

        for (idx, group) in state.core.link_groups.values().enumerate() {
            let card_desc = RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .fill(Token::SURFACE.raw())
                .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
                .gap(4.0);
            panel.container(
                indexed_mix_ergo_key(mix_ergo_key("daw_mix_ergo_group_card"), idx),
                card_desc,
                |card| {
                    card.text(
                        indexed_mix_ergo_key(mix_ergo_key("daw_mix_ergo_group_name"), idx),
                        group.name.as_str(),
                        TextStyle::sized(13.0),
                    );
                    card.badge(
                        indexed_mix_ergo_key(mix_ergo_key("daw_mix_ergo_group_count"), idx),
                        BadgeDesc::label(format_member_count(group.members.len())),
                    );
                    let summary = if group.attributes.pan_mode == PanLinkMode::Mirrored {
                        COPY_ATTR_SUMMARY_MIRROR
                    } else if group.attributes.mute && group.attributes.solo {
                        COPY_ATTR_SUMMARY_FULL
                    } else {
                        COPY_ATTR_SUMMARY_FADER
                    };
                    card.text(
                        indexed_mix_ergo_key(mix_ergo_key("daw_mix_ergo_group_attr"), idx),
                        summary,
                        TextStyle::sized(11.0),
                    );
                },
            );
        }

        panel.text(
            mix_ergo_key("daw_mix_ergo_snap_detail_hdr"),
            COPY_SECTION_SNAPSHOT_DETAIL,
            TextStyle::sized(14.0),
        );
        panel.badge(
            mix_ergo_key("daw_mix_ergo_ramp_badge"),
            BadgeDesc::label(format_ramp_summary(state.core.ramp_ms)),
        );
        panel.text(
            mix_ergo_key("daw_mix_ergo_status_notice"),
            state.status_notice.clone(),
            TextStyle::sized(11.5),
        );

        panel.declare_semantic(KEY_MIX_INSPECTOR_PANEL, Role::Group, COPY_ACC_INSPECTOR);
    });
}

fn build_batch_routing_bar(
    state: &MixErgonomicsViewState,
    metrics: MixErgonomicsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::px(metrics.batch_bar_height_px))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(if metrics.compact { 6.0 } else { 8.0 });

    view.container(KEY_MIX_BATCH_BAR, bar_desc, |bar| {
        bar.badge(
            mix_ergo_key("daw_mix_ergo_sel_badge"),
            BadgeDesc::label(format_selected_count(state.selected_tracks.len())),
        );

        let route_master = ButtonDesc::new(Rect::ZERO, COPY_BTN_ROUTE_MASTER)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_ROUTE_MASTER);
        bar.button_action(
            KEY_MIX_ROUTE_MASTER_BTN,
            route_master,
            MixErgonomicsAction::BatchAssignOutput(BusTarget::Master),
        );

        if let Some(group_bus) = state.primary_group_bus {
            let route_group = ButtonDesc::new(Rect::ZERO, COPY_BTN_ROUTE_FIRST_GROUP)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_ROUTE_FIRST_GROUP);
            bar.button_action(
                KEY_MIX_ROUTE_GROUP_BTN,
                route_group,
                MixErgonomicsAction::BatchAssignOutput(BusTarget::Bus(group_bus)),
            );
        }

        let create_group = ButtonDesc::new(Rect::ZERO, COPY_BTN_CREATE_GROUP_BUS)
            .with_variant(ButtonVariant::Primary)
            .compact()
            .with_accessible_name(COPY_BTN_CREATE_GROUP_BUS);
        bar.button_action(
            KEY_MIX_CREATE_GROUP_BTN,
            create_group,
            MixErgonomicsAction::CreateGroupBusForSelected,
        );

        if let Some(return_bus) = state.primary_return_bus {
            let add_send = ButtonDesc::new(Rect::ZERO, COPY_BTN_BATCH_ADD_SEND)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_BATCH_ADD_SEND);
            bar.button_action(
                KEY_MIX_BATCH_SEND_BTN,
                add_send,
                MixErgonomicsAction::BatchAddSend(return_bus),
            );
        }

        let solo_count = state.active_solo_count();
        let solo_label =
            format_solo_button_label(solo_count, state.core.clear_memory.has_saved_solo());
        let clear_solo = ButtonDesc::new(Rect::ZERO, solo_label.clone())
            .with_variant(if solo_count > 0 {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(solo_label);
        bar.button_action(
            KEY_MIX_CLEAR_SOLO_BTN,
            clear_solo,
            MixErgonomicsAction::ToggleClearAllSolo,
        );

        let mute_count = state.active_mute_count();
        let mute_label =
            format_mute_button_label(mute_count, state.core.clear_memory.has_saved_mute());
        let clear_mute = ButtonDesc::new(Rect::ZERO, mute_label.clone())
            .with_variant(if mute_count > 0 {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(mute_label);
        bar.button_action(
            KEY_MIX_CLEAR_MUTE_BTN,
            clear_mute,
            MixErgonomicsAction::ToggleClearAllMute,
        );

        bar.declare_semantic(KEY_MIX_BATCH_BAR, Role::Group, COPY_ACC_BATCH_BAR);
    });
}

pub struct MixErgonomicsHarnessApp {
    pub initial_state: MixErgonomicsViewState,
    pub metrics: MixErgonomicsViewportMetrics,
}

impl MixErgonomicsHarnessApp {
    pub fn new(state: MixErgonomicsViewState, width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            initial_state: state,
            metrics: MixErgonomicsViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for MixErgonomicsHarnessApp {
    type State = MixErgonomicsViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<MixErgonomicsAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_mix_ergonomics_view(state, self.metrics, builder);
    }
}
