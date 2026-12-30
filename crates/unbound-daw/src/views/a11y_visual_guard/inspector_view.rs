use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, SegmentedDesc,
    TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::a11y_visual_guard::copy::{
    COPY_BADGE_ALL_PASS, COPY_BADGE_NEEDS_FIX, COPY_CVD_SHORT_DEUTERANOPIA, COPY_CVD_SHORT_NORMAL,
    COPY_CVD_SHORT_PROTANOPIA, COPY_CVD_SHORT_TRITANOPIA, COPY_PANEL_ACC_CANVAS,
    COPY_PANEL_ACC_ROOT, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_SECTION_CONTRAST,
    COPY_SECTION_HIT_TARGET, COPY_SECTION_METER, COPY_SECTION_STATUS, COPY_SECTION_TRACKS,
    COPY_TOGGLE_CONTRAST_OVERRIDE_OFF, COPY_TOGGLE_CONTRAST_OVERRIDE_ON,
    COPY_TOGGLE_HIT_OVERLAY_OFF, COPY_TOGGLE_HIT_OVERLAY_ON, COPY_TOGGLE_SAFE_PALETTE_OFF,
    COPY_TOGGLE_SAFE_PALETTE_ON, format_contrast_pass_summary, format_cvd_pass_summary,
    format_hit_target_summary,
};
use crate::views::a11y_visual_guard::cvd_sim::{CvdSimulationMode, simulate_cvd};
use crate::views::a11y_visual_guard::safe_palette::{MeterSegmentRole, NonColorPattern};
use crate::views::a11y_visual_guard::{A11yVisualAuditSnapshot, A11yVisualGuardAction};
use crate::views::studio_theme::copy::{
    COPY_SSOT_THEME_DARK_SHORT, COPY_SSOT_THEME_HC_SHORT, COPY_SSOT_THEME_LIGHT_SHORT,
    COPY_SSOT_THEME_WARM_SHORT,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const MAX_INSPECTOR_DRAW2D_PRIMITIVES: usize = 320;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct A11yVisualInspectorState {
    pub theme_id: DawThemeId,
    pub cvd_mode: CvdSimulationMode,
    pub cvd_safe_enabled: bool,
    pub contrast_override_enabled: bool,
    pub show_hit_target_overlay: bool,
}

impl Default for A11yVisualInspectorState {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            cvd_mode: CvdSimulationMode::Normal,
            cvd_safe_enabled: true,
            contrast_override_enabled: true,
            show_hit_target_overlay: true,
        }
    }
}

fn simulated_draw2d(color: Rgba8, mode: CvdSimulationMode) -> Draw2dColor {
    simulate_cvd(color, mode).to_draw2d()
}

fn push_pattern_overlay(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    pattern: NonColorPattern,
    stroke: Draw2dColor,
) {
    let x0 = rect.origin.x + 3.0;
    let y0 = rect.origin.y + 3.0;
    let x1 = rect.origin.x + rect.size.x - 3.0;
    let y1 = rect.origin.y + rect.size.y - 3.0;
    if x1 <= x0 || y1 <= y0 {
        return;
    }

    match pattern {
        NonColorPattern::Solid => {}
        NonColorPattern::HorizontalBars => {
            let mid_y = (y0 + y1) * 0.5;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, mid_y),
                end: Vec2::new(x1, mid_y),
                color: stroke,
                width: 1.5,
                opacity: 1.0,
            });
        }
        NonColorPattern::DiagonalHatch => {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, y1),
                end: Vec2::new(x1, y0),
                color: stroke,
                width: 1.5,
                opacity: 1.0,
            });
        }
        NonColorPattern::CrossHatch => {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, y1),
                end: Vec2::new(x1, y0),
                color: stroke,
                width: 1.5,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, y0),
                end: Vec2::new(x1, y1),
                color: stroke,
                width: 1.5,
                opacity: 1.0,
            });
        }
        NonColorPattern::Dotted => {
            let cx = (x0 + x1) * 0.5;
            let cy = (y0 + y1) * 0.5;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(cx - 2.0, cy - 2.0, 4.0, 4.0),
                radii: [2.0; 4],
                fill: stroke,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        NonColorPattern::DoubleBorder => {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x0, y0, x1 - x0, y1 - y0),
                radii: [3.0; 4],
                fill: Draw2dColor::Token(Token::NONE),
                stroke,
                stroke_width: 1.2,
                opacity: 1.0,
            });
        }
    }
}

#[must_use]
pub fn build_a11y_inspector_canvas_commands(
    state: &A11yVisualInspectorState,
    snapshot: &A11yVisualAuditSnapshot,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let w = canvas_w.max(360.0);
    let h = canvas_h.max(240.0);
    let tokens = StudioThemeTokens::for_theme(state.theme_id);
    let border_w = if state.theme_id.is_high_contrast() {
        2.0
    } else {
        1.0
    };
    let effective_border = if state.contrast_override_enabled {
        snapshot.token_override.border_subtle
    } else {
        tokens.border.subtle
    };
    let effective_divider = if state.contrast_override_enabled {
        snapshot.token_override.border_divider
    } else {
        tokens.border.divider
    };
    let effective_focus = if state.contrast_override_enabled {
        snapshot.token_override.border_focus_ring
    } else {
        tokens.border.focus_ring
    };

    let mut cmds = Vec::with_capacity(144);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [10.0; 4],
        fill: simulated_draw2d(tokens.surface.canvas, state.cvd_mode),
        stroke: simulated_draw2d(effective_border, state.cvd_mode),
        stroke_width: border_w,
        opacity: 1.0,
    });

    let pad = 12.0;
    let gap = 10.0;
    let inner_w = w - pad * 2.0;
    let top_h = (h * 0.30).clamp(64.0, 96.0);
    let mid_h = (h * 0.28).clamp(58.0, 88.0);
    let bot_y = pad + top_h + gap + mid_h + gap;
    let bot_h = (h - bot_y - pad).max(48.0);

    let left_w = (inner_w - gap) * 0.52;
    let right_w = inner_w - gap - left_w;

    let meter_card = Rect::new(pad, pad, left_w, top_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: meter_card,
        radii: [8.0; 4],
        fill: simulated_draw2d(tokens.surface.panel, state.cvd_mode),
        stroke: simulated_draw2d(effective_border, state.cvd_mode),
        stroke_width: border_w,
        opacity: 1.0,
    });

    let meter_inner = Rect::new(
        meter_card.origin.x + 10.0,
        meter_card.origin.y + 12.0,
        (meter_card.size.x - 20.0).max(40.0),
        (meter_card.size.y - 24.0).max(20.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: meter_inner,
        radii: [5.0; 4],
        fill: simulated_draw2d(snapshot.palette.meter.track_bg, state.cvd_mode),
        stroke: simulated_draw2d(effective_divider, state.cvd_mode),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let seg_gap = 6.0;
    let seg_w = ((meter_inner.size.x - seg_gap * 5.0) / 4.0).max(8.0);
    let seg_h = (meter_inner.size.y - 10.0).max(12.0);
    let cue_ink = simulated_draw2d(tokens.surface.canvas, state.cvd_mode);
    for (idx, role) in MeterSegmentRole::ALL.iter().enumerate() {
        let sx = meter_inner.origin.x + seg_gap + (idx as f32) * (seg_w + seg_gap);
        let sy = meter_inner.origin.y + 5.0;
        let seg_rect = Rect::new(sx, sy, seg_w, seg_h);
        let seg_color = snapshot.palette.meter.color_for_role(*role);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: seg_rect,
            radii: [4.0; 4],
            fill: simulated_draw2d(seg_color, state.cvd_mode),
            stroke: simulated_draw2d(effective_border, state.cvd_mode),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        push_pattern_overlay(&mut cmds, seg_rect, role.redundant_cue().pattern, cue_ink);
    }

    let status_card = Rect::new(pad + left_w + gap, pad, right_w, top_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: status_card,
        radii: [8.0; 4],
        fill: simulated_draw2d(tokens.surface.panel, state.cvd_mode),
        stroke: simulated_draw2d(effective_border, state.cvd_mode),
        stroke_width: border_w,
        opacity: 1.0,
    });

    let status_colors = [
        (snapshot.palette.status.success, NonColorPattern::Solid),
        (
            snapshot.palette.status.warning,
            NonColorPattern::HorizontalBars,
        ),
        (snapshot.palette.status.error, NonColorPattern::CrossHatch),
    ];
    let st_gap = 8.0;
    let st_w = ((status_card.size.x - st_gap * 4.0) / 3.0).max(12.0);
    let st_h = (status_card.size.y - 24.0).max(18.0);
    for (idx, (color, pattern)) in status_colors.iter().enumerate() {
        let rx = status_card.origin.x + st_gap + (idx as f32) * (st_w + st_gap);
        let ry = status_card.origin.y + 12.0;
        let rect = Rect::new(rx, ry, st_w, st_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: simulated_draw2d(*color, state.cvd_mode),
            stroke: simulated_draw2d(effective_border, state.cvd_mode),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        push_pattern_overlay(&mut cmds, rect, *pattern, cue_ink);
    }

    let tracks_card = Rect::new(pad, pad + top_h + gap, inner_w, mid_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: tracks_card,
        radii: [8.0; 4],
        fill: simulated_draw2d(tokens.surface.card, state.cvd_mode),
        stroke: simulated_draw2d(effective_border, state.cvd_mode),
        stroke_width: border_w,
        opacity: 1.0,
    });

    let tr_gap = 5.0;
    let tr_count = snapshot.palette.tracks.len() as f32;
    let tr_w = ((tracks_card.size.x - tr_gap * (tr_count + 1.0)) / tr_count).max(8.0);
    let tr_h = (tracks_card.size.y - 18.0).max(16.0);
    for (idx, swatch) in snapshot.palette.tracks.iter().enumerate() {
        let tx = tracks_card.origin.x + tr_gap + (idx as f32) * (tr_w + tr_gap);
        let ty = tracks_card.origin.y + 9.0;
        let rect = Rect::new(tx, ty, tr_w, tr_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [4.0; 4],
            fill: simulated_draw2d(swatch.fill, state.cvd_mode),
            stroke: simulated_draw2d(swatch.border, state.cvd_mode),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        push_pattern_overlay(
            &mut cmds,
            rect,
            swatch.cue.pattern,
            simulated_draw2d(swatch.label_on_fill, state.cvd_mode),
        );
    }

    let hit_card = Rect::new(pad, bot_y, inner_w, bot_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hit_card,
        radii: [8.0; 4],
        fill: simulated_draw2d(tokens.surface.panel, state.cvd_mode),
        stroke: simulated_draw2d(effective_border, state.cvd_mode),
        stroke_width: border_w,
        opacity: 1.0,
    });

    let preview_entries = snapshot.hit_target_report.entries.len().min(6);
    if preview_entries > 0 {
        let slot_gap = 10.0;
        let slot_w = ((hit_card.size.x - slot_gap * ((preview_entries as f32) + 1.0))
            / (preview_entries as f32))
            .max(28.0);
        let slot_h = (hit_card.size.y - 16.0).max(24.0);
        for (idx, entry) in snapshot
            .hit_target_report
            .entries
            .iter()
            .take(preview_entries)
            .enumerate()
        {
            let sx = hit_card.origin.x + slot_gap + (idx as f32) * (slot_w + slot_gap);
            let sy = hit_card.origin.y + 8.0;
            let visual_w = entry.visual_rect.size.x.clamp(4.0, slot_w - 6.0);
            let visual_h = entry.visual_rect.size.y.clamp(4.0, slot_h - 6.0);
            let cx = sx + slot_w * 0.5;
            let cy = sy + slot_h * 0.5;
            let visual_preview =
                Rect::new(cx - visual_w * 0.5, cy - visual_h * 0.5, visual_w, visual_h);

            if state.show_hit_target_overlay && entry.needs_expansion {
                let exp_w = visual_w.max(24.0).min(slot_w);
                let exp_h = visual_h.max(24.0).min(slot_h);
                let exp_rect = Rect::new(cx - exp_w * 0.5, cy - exp_h * 0.5, exp_w, exp_h);
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: exp_rect,
                    radii: [4.0; 4],
                    fill: Draw2dColor::Token(Token::NONE),
                    stroke: simulated_draw2d(effective_focus, state.cvd_mode),
                    stroke_width: 1.5,
                    opacity: 0.9,
                });
            }

            let fill_color = if entry.passed {
                snapshot.palette.status.success
            } else {
                snapshot.palette.status.warning
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: visual_preview,
                radii: [3.0; 4],
                fill: simulated_draw2d(fill_color, state.cvd_mode),
                stroke: simulated_draw2d(effective_border, state.cvd_mode),
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }
    }

    cmds.truncate(MAX_INSPECTOR_DRAW2D_PRIMITIVES);
    cmds
}

pub fn build_a11y_visual_inspector_view(
    state: &A11yVisualInspectorState,
    snapshot: &A11yVisualAuditSnapshot,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) {
    let clamped_w = width_px.max(520.0);
    let clamped_h = height_px.max(360.0);
    let root_key = ui_key!("a11y_visual_guard_root");
    let canvas_key = ui_key!("a11y_visual_guard_canvas");

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(clamped_w))
        .height(Dim::px(clamped_h))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(14.0, 12.0, 14.0, 12.0))
        .gap(10.0);

    view.container(root_key, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
            .gap(10.0);
        root.container(ui_key!("a11y_visual_guard_header"), header_desc, |hdr| {
            hdr.text(
                ui_key!("a11y_visual_guard_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(15.0),
            );
            let theme_labels = [
                COPY_SSOT_THEME_DARK_SHORT,
                COPY_SSOT_THEME_LIGHT_SHORT,
                COPY_SSOT_THEME_WARM_SHORT,
                COPY_SSOT_THEME_HC_SHORT,
            ];
            let theme_seg = SegmentedDesc::new(Rect::ZERO, &theme_labels)
                .with_selected(state.theme_id.index());
            hdr.segmented_action(
                ui_key!("a11y_visual_guard_theme_seg"),
                theme_seg,
                A11yVisualGuardAction::SelectThemeByIndex,
            );

            let cvd_labels = [
                COPY_CVD_SHORT_NORMAL,
                COPY_CVD_SHORT_DEUTERANOPIA,
                COPY_CVD_SHORT_PROTANOPIA,
                COPY_CVD_SHORT_TRITANOPIA,
            ];
            let cvd_seg =
                SegmentedDesc::new(Rect::ZERO, &cvd_labels).with_selected(state.cvd_mode.index());
            hdr.segmented_action(
                ui_key!("a11y_visual_guard_cvd_seg"),
                cvd_seg,
                A11yVisualGuardAction::SelectCvdModeByIndex,
            );
        });

        root.text(
            ui_key!("a11y_visual_guard_subtitle"),
            COPY_PANEL_SUBTITLE,
            TextStyle::sized(12.0),
        );

        let control_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(ui_key!("a11y_visual_guard_controls"), control_row, |row| {
            let safe_btn = ButtonDesc::new(
                Rect::ZERO,
                if state.cvd_safe_enabled {
                    COPY_TOGGLE_SAFE_PALETTE_ON
                } else {
                    COPY_TOGGLE_SAFE_PALETTE_OFF
                },
            )
            .with_variant(if state.cvd_safe_enabled {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            });
            row.button_action(
                ui_key!("a11y_visual_guard_safe_toggle"),
                safe_btn,
                A11yVisualGuardAction::ToggleCvdSafePalette,
            );

            let contrast_btn = ButtonDesc::new(
                Rect::ZERO,
                if state.contrast_override_enabled {
                    COPY_TOGGLE_CONTRAST_OVERRIDE_ON
                } else {
                    COPY_TOGGLE_CONTRAST_OVERRIDE_OFF
                },
            )
            .with_variant(if state.contrast_override_enabled {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            });
            row.button_action(
                ui_key!("a11y_visual_guard_contrast_toggle"),
                contrast_btn,
                A11yVisualGuardAction::ToggleContrastOverride,
            );

            let hit_btn = ButtonDesc::new(
                Rect::ZERO,
                if state.show_hit_target_overlay {
                    COPY_TOGGLE_HIT_OVERLAY_ON
                } else {
                    COPY_TOGGLE_HIT_OVERLAY_OFF
                },
            )
            .with_variant(ButtonVariant::Secondary);
            row.button_action(
                ui_key!("a11y_visual_guard_hit_toggle"),
                hit_btn,
                A11yVisualGuardAction::ToggleHitTargetOverlay,
            );
        });

        let summary_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(ui_key!("a11y_visual_guard_summary"), summary_row, |row| {
            let contrast_summary = format_contrast_pass_summary(
                snapshot.contrast_report.passed_count(),
                snapshot.contrast_report.total_count(),
            );
            let cvd_summary = format_cvd_pass_summary(
                snapshot.cvd_report.min_meter_delta_e_across_cvd,
                snapshot.cvd_report.min_status_delta_e_across_cvd,
                snapshot.cvd_report.all_passed(),
            );
            let hit_summary = format_hit_target_summary(
                snapshot.hit_target_report.passed_count,
                snapshot.hit_target_report.total_count,
                snapshot.hit_target_report.expanded_count,
            );

            row.badge(
                ui_key!("a11y_visual_guard_badge_status"),
                BadgeDesc::label(if snapshot.all_gates_passed() {
                    COPY_BADGE_ALL_PASS
                } else {
                    COPY_BADGE_NEEDS_FIX
                }),
            );
            row.badge(
                ui_key!("a11y_visual_guard_badge_contrast"),
                BadgeDesc::label(contrast_summary),
            );
            row.badge(
                ui_key!("a11y_visual_guard_badge_cvd"),
                BadgeDesc::label(cvd_summary),
            );
            row.badge(
                ui_key!("a11y_visual_guard_badge_hit"),
                BadgeDesc::label(hit_summary),
            );
        });

        root.divider(ui_key!("a11y_visual_guard_div"), DividerDesc::rule());

        root.text(
            ui_key!("a11y_visual_guard_sections"),
            format!(
                "{COPY_SECTION_CONTRAST} · {COPY_SECTION_METER} · {COPY_SECTION_STATUS} · {COPY_SECTION_TRACKS} · {COPY_SECTION_HIT_TARGET}"
            ),
            TextStyle::sized(11.0),
        );

        let canvas_w = (clamped_w - 28.0).max(360.0);
        let canvas_h = (clamped_h - 196.0).max(200.0);
        let cmds = build_a11y_inspector_canvas_commands(state, snapshot, canvas_w, canvas_h);
        root.canvas_draw_list(canvas_key, Some(Vec2::new(canvas_w, canvas_h)), cmds);
        root.declare_semantic(canvas_key, Role::Image, COPY_PANEL_ACC_CANVAS);
        root.declare_semantic(root_key, Role::Group, COPY_PANEL_ACC_ROOT);
    });
}
