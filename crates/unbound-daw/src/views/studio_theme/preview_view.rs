use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, SegmentedDesc,
    TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::copy::{
    COPY_ACC_SHOWCASE_CANVAS, COPY_ACC_SHOWCASE_ROOT, COPY_BADGE_CONTRAST_AA,
    COPY_BADGE_CONTRAST_AAA, COPY_SHOWCASE_CONTROLS_TITLE, COPY_SHOWCASE_LAYER_CANVAS,
    COPY_SHOWCASE_LAYER_CARD, COPY_SHOWCASE_LAYER_OVERLAY, COPY_SHOWCASE_LAYER_PANEL,
    COPY_SHOWCASE_LAYERS_TITLE, COPY_SHOWCASE_METER_TITLE, COPY_SHOWCASE_PALETTE_TITLE,
    COPY_SHOWCASE_SUBTITLE, COPY_SHOWCASE_TEXT_DISABLED, COPY_SHOWCASE_TEXT_PRIMARY,
    COPY_SHOWCASE_TEXT_SECONDARY, COPY_SHOWCASE_TITLE, COPY_SSOT_THEME_DARK_SHORT,
    COPY_SSOT_THEME_HC_SHORT, COPY_SSOT_THEME_LIGHT_SHORT, COPY_SSOT_THEME_WARM_SHORT,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};
use crate::views::studio_theme::switcher_view::{StudioThemeViewportMetrics, studio_theme_key};

pub const KEY_THEME_SSOT_SHOWCASE_ROOT: u64 = studio_theme_key("daw_theme_ssot_showcase_root");
pub const KEY_THEME_SSOT_SEGMENTED: u64 = studio_theme_key("daw_theme_ssot_segmented");
pub const KEY_THEME_SSOT_CANVAS: u64 = studio_theme_key("daw_theme_ssot_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeShowcaseAction {
    SelectDawTheme(DawThemeId),
    SelectDawThemeByIndex(usize),
}

pub fn build_theme_ssot_canvas_commands(
    tokens: &StudioThemeTokens,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let w = canvas_w.max(360.0);
    let h = canvas_h.max(260.0);
    let mut cmds = Vec::with_capacity(128);
    let border_w = if tokens.id.is_high_contrast() {
        2.0
    } else {
        1.0
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [10.0; 4],
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: tokens.border.control_border.to_draw2d(),
        stroke_width: border_w,
        opacity: 1.0,
    });

    let pad = 14.0;
    let gap = 12.0;
    let top_h = (h * 0.24).clamp(68.0, 96.0);
    let top_rect = Rect::new(pad, pad, w - pad * 2.0, top_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: top_rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.control_border.to_draw2d(),
        stroke_width: border_w,
        opacity: 1.0,
    });

    let layer_colors = [
        tokens.surface.canvas,
        tokens.surface.panel,
        tokens.surface.card,
        tokens.surface.overlay,
    ];
    let left_block_w = top_rect.size.x * 0.44;
    let chip_gap = 8.0;
    let layer_w = ((left_block_w - 20.0 - chip_gap * 3.0) / 4.0).max(28.0);
    let layer_h = (top_h - 22.0).max(32.0);
    for (idx, color) in layer_colors.into_iter().enumerate() {
        let lx = top_rect.origin.x + 10.0 + (idx as f32) * (layer_w + chip_gap);
        let ly = top_rect.origin.y + 11.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(lx, ly, layer_w, layer_h),
            radii: [6.0; 4],
            fill: color.to_draw2d(),
            stroke: tokens.border.strong.to_draw2d(),
            stroke_width: border_w,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(lx + 8.0, ly + 10.0, (layer_w - 16.0).max(8.0), 5.0),
            fill: tokens.text.primary.to_draw2d(),
            stroke: tokens.text.primary.to_draw2d(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(lx + 8.0, ly + 20.0, (layer_w - 20.0).max(6.0), 4.0),
            fill: tokens.text.secondary.to_draw2d(),
            stroke: tokens.text.secondary.to_draw2d(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let lcd_x = top_rect.origin.x + left_block_w + 10.0;
    let lcd_w = (top_rect.size.x * 0.28).max(110.0);
    let lcd_rect = Rect::new(lcd_x, top_rect.origin.y + 10.0, lcd_w, top_h - 20.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lcd_rect,
        radii: [6.0; 4],
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.lcd.border.to_draw2d(),
        stroke_width: border_w,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            lcd_rect.origin.x + 10.0,
            lcd_rect.origin.y + 12.0,
            lcd_rect.size.x * 0.56,
            10.0,
        ),
        fill: tokens.lcd.primary_digits.to_draw2d(),
        stroke: tokens.lcd.primary_digits.to_draw2d(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            lcd_rect.origin.x + 10.0,
            lcd_rect.origin.y + 28.0,
            lcd_rect.size.x * 0.74,
            6.0,
        ),
        fill: tokens.lcd.secondary_label.to_draw2d(),
        stroke: tokens.lcd.secondary_label.to_draw2d(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let btn_x = lcd_rect.origin.x + lcd_rect.size.x + 12.0;
    let btn_area_w = (top_rect.origin.x + top_rect.size.x - btn_x - 10.0).max(80.0);
    let btn_h = ((top_h - 28.0) * 0.5).max(16.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(btn_x, top_rect.origin.y + 10.0, btn_area_w, btn_h),
        radii: [6.0; 4],
        fill: tokens.accent.primary.to_draw2d(),
        stroke: tokens.accent.hover.to_draw2d(),
        stroke_width: border_w,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            btn_x + 12.0,
            top_rect.origin.y + 10.0 + btn_h * 0.35,
            (btn_area_w - 24.0).max(16.0),
            5.0,
        ),
        fill: tokens.text.on_accent.to_draw2d(),
        stroke: tokens.text.on_accent.to_draw2d(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(btn_x, top_rect.origin.y + 18.0 + btn_h, btn_area_w, btn_h),
        radii: [6.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.focus_ring.to_draw2d(),
        stroke_width: 2.5,
        opacity: 1.0,
    });

    let strip_h = 34.0;
    let mid_y = top_rect.origin.y + top_rect.size.y + gap;
    let mid_h = (h - mid_y - strip_h - pad - gap).max(120.0);
    let meter_w = 88.0;
    let controls_w = (w * 0.24).clamp(150.0, 230.0);
    let timeline_w = (w - pad * 2.0 - meter_w - controls_w - gap * 2.0).max(180.0);

    let timeline_rect = Rect::new(pad, mid_y, timeline_w, mid_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: timeline_rect,
        radii: [8.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.control_border.to_draw2d(),
        stroke_width: border_w,
        opacity: 1.0,
    });

    let ruler_h = 18.0;
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            timeline_rect.origin.x + 1.0,
            timeline_rect.origin.y + 1.0,
            timeline_rect.size.x - 2.0,
            ruler_h,
        ),
        fill: tokens.timeline.ruler_bg.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 1..=7 {
        let gx = timeline_rect.origin.x + timeline_rect.size.x * (step as f32) / 8.0;
        let color = if step % 2 == 0 {
            tokens.timeline.grid_bar.to_draw2d()
        } else {
            tokens.timeline.grid_beat.to_draw2d()
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, timeline_rect.origin.y + ruler_h),
            end: Vec2::new(gx, timeline_rect.origin.y + timeline_rect.size.y - 2.0),
            color,
            width: 1.0,
            opacity: 0.9,
        });
    }

    let lane_area_y = timeline_rect.origin.y + ruler_h + 8.0;
    let lane_h = ((timeline_rect.size.y - ruler_h - 24.0) / 4.0).max(18.0);
    let clips = [
        (0usize, 0.05_f32, 0.48_f32, true),
        (1usize, 0.18_f32, 0.56_f32, false),
        (3usize, 0.10_f32, 0.42_f32, false),
        (4usize, 0.34_f32, 0.52_f32, false),
    ];
    for (idx, (track_idx, start_frac, width_frac, selected)) in clips.into_iter().enumerate() {
        let swatch = tokens.track_swatch(track_idx);
        let cx = timeline_rect.origin.x + timeline_rect.size.x * start_frac;
        let cy = lane_area_y + (idx as f32) * (lane_h + 4.0);
        let cw = (timeline_rect.size.x * width_frac).max(40.0);
        let ch = (lane_h - 3.0).max(14.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx, cy, cw, ch),
            radii: [4.0; 4],
            fill: swatch.fill_draw2d(),
            stroke: if selected {
                tokens.accent.selection_border.to_draw2d()
            } else {
                swatch.border.to_draw2d()
            },
            stroke_width: if selected { 2.0 } else { border_w },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(cx + 1.0, cy + 1.0, cw - 2.0, 4.0),
            fill: swatch.accent_bar_draw2d(),
            stroke: swatch.accent_bar_draw2d(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(cx + 8.0, cy + ch * 0.48, (cw * 0.36).max(18.0), 4.0),
            fill: swatch.label_draw2d(),
            stroke: swatch.label_draw2d(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        if idx == 1 {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(cx + 6.0, cy + ch - 4.0),
                end: Vec2::new(cx + cw - 6.0, cy + 7.0),
                color: tokens.waveform.envelope_line.to_draw2d(),
                width: 2.0,
                opacity: 1.0,
            });
        }
    }

    let playhead_x = timeline_rect.origin.x + timeline_rect.size.x * 0.56;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(playhead_x, timeline_rect.origin.y + 1.0),
        end: Vec2::new(
            playhead_x,
            timeline_rect.origin.y + timeline_rect.size.y - 2.0,
        ),
        color: tokens.timeline.playhead.to_draw2d(),
        width: 2.5,
        opacity: 1.0,
    });

    let controls_x = timeline_rect.origin.x + timeline_rect.size.x + gap;
    let controls_rect = Rect::new(controls_x, mid_y, controls_w, mid_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: controls_rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.control_border.to_draw2d(),
        stroke_width: border_w,
        opacity: 1.0,
    });

    let knob_r = 18.0;
    let knob_y = controls_rect.origin.y + 34.0;
    for k in 0..3 {
        let kx = controls_rect.origin.x + 30.0 + (k as f32) * ((controls_w - 60.0) / 2.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(kx - knob_r, knob_y - knob_r, knob_r * 2.0, knob_r * 2.0),
            radii: [knob_r; 4],
            fill: tokens.surface.overlay.to_draw2d(),
            stroke: if k == 0 {
                tokens.border.focus_ring.to_draw2d()
            } else {
                tokens.border.strong.to_draw2d()
            },
            stroke_width: if k == 0 { 2.0 } else { border_w },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(kx, knob_y),
            end: Vec2::new(kx + (k as f32 - 1.0) * 8.0, knob_y - 12.0),
            color: tokens.accent.primary.to_draw2d(),
            width: 2.5,
            opacity: 1.0,
        });
    }

    let fader_y = knob_y + 34.0;
    let fader_h = (controls_rect.origin.y + controls_rect.size.y - fader_y - 14.0).max(52.0);
    for f in 0..3 {
        let fx = controls_rect.origin.x + 28.0 + (f as f32) * ((controls_w - 56.0) / 2.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(fx - 4.0, fader_y, 8.0, fader_h),
            radii: [4.0; 4],
            fill: tokens.surface.canvas.to_draw2d(),
            stroke: tokens.border.strong.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let level_frac = match f {
            0 => 0.28_f32,
            1 => 0.54_f32,
            _ => 0.72_f32,
        };
        let cap_y = fader_y + fader_h * (1.0 - level_frac) - 7.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(fx - 13.0, cap_y, 26.0, 14.0),
            radii: [3.0; 4],
            fill: tokens.surface.card.to_draw2d(),
            stroke: tokens.accent.primary.to_draw2d(),
            stroke_width: 1.5,
            opacity: 1.0,
        });
    }

    let meter_x = controls_rect.origin.x + controls_rect.size.x + gap;
    let meter_rect = Rect::new(meter_x, mid_y, meter_w, mid_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: meter_rect,
        radii: [8.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.control_border.to_draw2d(),
        stroke_width: border_w,
        opacity: 1.0,
    });

    let segments = 14usize;
    let seg_gap = 2.5;
    let seg_h =
        ((meter_rect.size.y - 24.0 - (segments as f32 - 1.0) * seg_gap) / segments as f32).max(3.0);
    let col_w = ((meter_rect.size.x - 24.0) / 2.0).max(12.0);
    for seg_idx in 0..segments {
        let from_bottom = segments - 1 - seg_idx;
        let sy = meter_rect.origin.y + 12.0 + (seg_idx as f32) * (seg_h + seg_gap);
        let zone_color = if from_bottom >= 13 {
            tokens.acoustic_meter.clip.to_draw2d()
        } else if from_bottom >= 11 {
            tokens.acoustic_meter.red.to_draw2d()
        } else if from_bottom >= 8 {
            tokens.acoustic_meter.yellow.to_draw2d()
        } else {
            tokens.acoustic_meter.green.to_draw2d()
        };
        let left_fill = zone_color;
        let right_fill = if from_bottom <= 11 {
            zone_color
        } else {
            tokens.acoustic_meter.segment_off.to_draw2d()
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(meter_rect.origin.x + 8.0, sy, col_w, seg_h),
            fill: left_fill,
            stroke: left_fill,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(meter_rect.origin.x + 14.0 + col_w, sy, col_w, seg_h),
            fill: right_fill,
            stroke: right_fill,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(meter_rect.origin.x + 6.0, meter_rect.origin.y + 9.0),
        end: Vec2::new(
            meter_rect.origin.x + meter_rect.size.x - 6.0,
            meter_rect.origin.y + 9.0,
        ),
        color: tokens.acoustic_meter.peak_hold.to_draw2d(),
        width: 2.0,
        opacity: 1.0,
    });

    let strip_y = mid_y + mid_h + gap;
    let total_chips = tokens.tracks.len() + 4;
    let swatch_gap = 5.0;
    let swatch_w =
        ((w - pad * 2.0 - (total_chips as f32 - 1.0) * swatch_gap) / total_chips as f32).max(12.0);
    for (idx, swatch) in tokens.tracks.iter().enumerate() {
        let sx = pad + (idx as f32) * (swatch_w + swatch_gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(sx, strip_y, swatch_w, strip_h),
            radii: [5.0; 4],
            fill: swatch.fill_draw2d(),
            stroke: swatch.border.to_draw2d(),
            stroke_width: border_w,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(sx + 4.0, strip_y + strip_h - 8.0, swatch_w - 8.0, 4.0),
            fill: swatch.label_draw2d(),
            stroke: swatch.label_draw2d(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let status_swatches = [
        tokens.status.success,
        tokens.status.warning,
        tokens.status.error,
        tokens.status.collab_diff,
    ];
    for (offset, color) in status_swatches.into_iter().enumerate() {
        let idx = tokens.tracks.len() + offset;
        let sx = pad + (idx as f32) * (swatch_w + swatch_gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(sx, strip_y + 4.0, swatch_w, strip_h - 8.0),
            radii: [5.0; 4],
            fill: color.to_draw2d(),
            stroke: tokens.border.strong.to_draw2d(),
            stroke_width: border_w,
            opacity: 1.0,
        });
    }

    cmds
}

pub fn build_theme_ssot_showcase(
    active_theme: DawThemeId,
    metrics: StudioThemeViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let tokens = tokens_for(active_theme);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(16.0, 12.0, 16.0, 12.0))
        .gap(10.0);

    view.container(KEY_THEME_SSOT_SHOWCASE_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(12.0);
        root.container(
            studio_theme_key("daw_theme_ssot_header"),
            header_desc,
            |header| {
                let title_col = RawNodeDesc::container().column().flex_grow(1.0).gap(4.0);
                header.container(
                    studio_theme_key("daw_theme_ssot_title_col"),
                    title_col,
                    |col| {
                        col.text(
                            studio_theme_key("daw_theme_ssot_title"),
                            COPY_SHOWCASE_TITLE,
                            TextStyle::sized(18.0),
                        );
                        col.text(
                            studio_theme_key("daw_theme_ssot_subtitle"),
                            COPY_SHOWCASE_SUBTITLE,
                            TextStyle::sized(12.0),
                        );
                    },
                );
                let labels = [
                    COPY_SSOT_THEME_DARK_SHORT,
                    COPY_SSOT_THEME_LIGHT_SHORT,
                    COPY_SSOT_THEME_WARM_SHORT,
                    COPY_SSOT_THEME_HC_SHORT,
                ];
                let seg = SegmentedDesc::new(Rect::ZERO, &labels)
                    .with_selected(active_theme.index());
                header.segmented_action(
                    KEY_THEME_SSOT_SEGMENTED,
                    seg,
                    ThemeShowcaseAction::SelectDawThemeByIndex,
                );
            },
        );

        let badge_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(
            studio_theme_key("daw_theme_ssot_badges"),
            badge_row,
            |row| {
                row.badge(
                    studio_theme_key("daw_theme_ssot_active_name"),
                    BadgeDesc::label(active_theme.display_name()),
                );
                row.badge(
                    studio_theme_key("daw_theme_ssot_env"),
                    BadgeDesc::label(active_theme.recommended_environment()),
                );
                row.badge(
                    studio_theme_key("daw_theme_ssot_contrast"),
                    BadgeDesc::label(if active_theme.is_high_contrast() {
                        COPY_BADGE_CONTRAST_AAA
                    } else {
                        COPY_BADGE_CONTRAST_AA
                    }),
                );
                let apply_btn = ButtonDesc::new(Rect::ZERO, active_theme.display_name())
                    .with_variant(ButtonVariant::Primary)
                    .compact();
                row.button_action(
                    studio_theme_key("daw_theme_ssot_primary_btn"),
                    apply_btn,
                    ThemeShowcaseAction::SelectDawTheme(active_theme),
                );
            },
        );

        root.divider(
            studio_theme_key("daw_theme_ssot_div"),
            DividerDesc::rule(),
        );

        let info_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(12.0);
        root.container(
            studio_theme_key("daw_theme_ssot_info_row"),
            info_row,
            |row| {
                row.text(
                    studio_theme_key("daw_theme_ssot_layers_label"),
                    format!(
                        "{COPY_SHOWCASE_LAYERS_TITLE}：{COPY_SHOWCASE_LAYER_CANVAS} / {COPY_SHOWCASE_LAYER_PANEL} / {COPY_SHOWCASE_LAYER_CARD} / {COPY_SHOWCASE_LAYER_OVERLAY}"
                    ),
                    TextStyle::sized(11.0),
                );
                row.text(
                    studio_theme_key("daw_theme_ssot_text_label"),
                    format!(
                        "{COPY_SHOWCASE_TEXT_PRIMARY} · {COPY_SHOWCASE_TEXT_SECONDARY} · {COPY_SHOWCASE_TEXT_DISABLED}"
                    ),
                    TextStyle::sized(11.0),
                );
                row.text(
                    studio_theme_key("daw_theme_ssot_controls_label"),
                    format!(
                        "{COPY_SHOWCASE_CONTROLS_TITLE} · {COPY_SHOWCASE_METER_TITLE} · {COPY_SHOWCASE_PALETTE_TITLE}"
                    ),
                    TextStyle::sized(11.0),
                );
            },
        );

        let canvas_w = (metrics.viewport_width - 32.0).max(400.0);
        let canvas_h = (metrics.viewport_height - 178.0).max(280.0);
        let cmds = build_theme_ssot_canvas_commands(tokens, canvas_w, canvas_h);
        root.canvas_draw_list(
            KEY_THEME_SSOT_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );
        root.declare_semantic(KEY_THEME_SSOT_CANVAS, Role::Image, COPY_ACC_SHOWCASE_CANVAS);

        root.text(
            studio_theme_key("daw_theme_ssot_tagline"),
            active_theme.tagline(),
            TextStyle::sized(12.0),
        );

        root.declare_semantic(
            KEY_THEME_SSOT_SHOWCASE_ROOT,
            Role::Group,
            COPY_ACC_SHOWCASE_ROOT,
        );
    });
}
