use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ViewBuilder, ui_key,
};
use unbound_app::Edges;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::contrast::audit_palette_contrast;
use crate::views::studio_theme::copy::{
    COPY_ACC_COMPACT_STRIP, COPY_ACC_PREVIEW_PANEL, COPY_ACC_SWATCH_CANVAS, COPY_BADGE_ACTIVE,
    COPY_BTN_ACTIVE_THEME, COPY_BTN_CYCLE_NEXT, COPY_BTN_RESET_DEFAULT, COPY_BTN_SELECT_THEME,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_STRIP_LABEL, COPY_SWATCH_METER,
    COPY_SWATCH_SURFACE, COPY_SWATCH_TRACKS, format_contrast_badge,
    format_theme_card_accessible_name, format_theme_strip_button_accessible_name,
};
use crate::views::studio_theme::palette::{StudioThemePalette, palette_for_theme};
use crate::views::studio_theme::preset::{ALL_STUDIO_THEMES, StudioThemeId};
use crate::views::studio_theme::{StudioThemeAction, StudioThemeManager};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StudioThemeViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub compact_layout: bool,
    pub swatch_canvas_size: Vec2,
}

impl StudioThemeViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let clamped_w = width.max(360.0);
        let clamped_h = height.max(240.0);
        let compact_layout = clamped_w < 1100.0;
        let swatch_w = if compact_layout { 256.0 } else { 312.0 };
        let swatch_h = if compact_layout { 84.0 } else { 96.0 };
        Self {
            viewport_width: clamped_w,
            viewport_height: clamped_h,
            scale_factor: scale_factor.clamp(1.0, 3.0),
            compact_layout,
            swatch_canvas_size: Vec2::new(swatch_w, swatch_h),
        }
    }
}

pub fn build_theme_swatch_canvas_commands(
    palette: &StudioThemePalette,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let w = width.max(120.0);
    let h = height.max(60.0);
    let mut cmds = Vec::with_capacity(28);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: palette.surface.base.to_draw2d(),
        stroke: palette.border.strong.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = 8.0;
    let inner_w = (w - pad * 2.0).max(40.0);
    let surface_h = 18.0;
    let tier_w = (inner_w - 9.0) / 4.0;
    let surface_colors = [
        palette.surface.sunken,
        palette.surface.base,
        palette.surface.raised,
        palette.surface.overlay,
    ];
    for (idx, color) in surface_colors.iter().enumerate() {
        let x = pad + (idx as f32) * (tier_w + 3.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, pad, tier_w, surface_h),
            radii: [3.0; 4],
            fill: color.to_draw2d(),
            stroke: palette.border.subtle.to_draw2d(),
            stroke_width: 0.75,
            opacity: 1.0,
        });
    }

    let mid_y = pad + surface_h + 7.0;
    let mid_h = 24.0;
    let lcd_w = inner_w * 0.48;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(pad, mid_y, lcd_w, mid_h),
        radii: [4.0; 4],
        fill: palette.lcd.panel_bg.to_draw2d(),
        stroke: palette.lcd.panel_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(pad + 8.0, mid_y + mid_h * 0.5),
        end: Vec2::new(pad + lcd_w - 10.0, mid_y + mid_h * 0.5),
        color: palette.lcd.readout_primary.to_draw2d(),
        width: 2.5,
        opacity: 1.0,
    });

    let meter_x = pad + lcd_w + 8.0;
    let meter_w = (inner_w - lcd_w - 8.0).max(36.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(meter_x, mid_y, meter_w, mid_h),
        radii: [4.0; 4],
        fill: palette.surface.sunken.to_draw2d(),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: 0.75,
        opacity: 1.0,
    });
    let seg_pad = 4.0;
    let seg_total_w = (meter_w - seg_pad * 2.0 - 6.0).max(18.0);
    let green_w = seg_total_w * 0.56;
    let amber_w = seg_total_w * 0.26;
    let red_w = seg_total_w * 0.18;
    let seg_y = mid_y + 6.0;
    let seg_h = mid_h - 12.0;
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(meter_x + seg_pad, seg_y, green_w, seg_h),
        fill: palette.meter.led_green.to_draw2d(),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(meter_x + seg_pad + green_w + 3.0, seg_y, amber_w, seg_h),
        fill: palette.meter.led_amber.to_draw2d(),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            meter_x + seg_pad + green_w + amber_w + 6.0,
            seg_y,
            red_w,
            seg_h,
        ),
        fill: palette.meter.led_red.to_draw2d(),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let track_y = mid_y + mid_h + 7.0;
    let track_h = (h - track_y - pad).clamp(10.0, 18.0);
    let track_gap = 3.0;
    let track_w = ((inner_w - track_gap * 7.0) / 8.0).max(6.0);
    for (idx, color) in palette.track_categories.iter().enumerate() {
        let x = pad + (idx as f32) * (track_w + track_gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, track_y, track_w, track_h),
            radii: [2.0; 4],
            fill: color.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds
}

pub fn build_studio_theme_compact_strip(
    manager: &StudioThemeManager,
    view: &mut ViewBuilder<'_>,
) {
    let active = manager.active_theme();
    let strip_desc = RawNodeDesc::container()
        .row()
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
        .gap(6.0);
    view.container(ui_key!("studio_theme_compact_strip"), strip_desc, |row| {
        row.text(
            ui_key!("studio_theme_strip_label"),
            COPY_STRIP_LABEL,
            TextStyle::sized(12.0),
        );
        for theme_id in ALL_STUDIO_THEMES {
            let selected = active == theme_id;
            let btn = ButtonDesc::new(Rect::ZERO, theme_id.short_label())
                .with_variant(if selected {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(format_theme_strip_button_accessible_name(
                    theme_id.display_name(),
                    selected,
                ));
            row.button_action(
                ui_key!("studio_theme_strip_btn") ^ (theme_id.index() as u64 + 1),
                btn,
                StudioThemeAction::SelectTheme(theme_id),
            );
        }
        row.declare_semantic(
            ui_key!("studio_theme_compact_strip"),
            Role::Group,
            COPY_ACC_COMPACT_STRIP,
        );
    });
}

pub fn build_studio_theme_preview_panel(
    manager: &StudioThemeManager,
    metrics: StudioThemeViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let active = manager.active_theme();
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width.max(360.0)))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(10.0);

    view.container(ui_key!("studio_theme_preview_root"), root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(ui_key!("studio_theme_preview_header"), header_desc, |hdr| {
            hdr.text(
                ui_key!("studio_theme_panel_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(15.0),
            );
            hdr.badge(
                ui_key!("studio_theme_active_badge"),
                BadgeDesc::label(active.display_name()),
            );
            hdr.badge(
                ui_key!("studio_theme_status_badge"),
                BadgeDesc::label(manager.status_message().to_string()),
            );

            let cycle_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CYCLE_NEXT)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_CYCLE_NEXT);
            hdr.button_action(
                ui_key!("studio_theme_cycle_btn"),
                cycle_btn,
                StudioThemeAction::CycleNextTheme,
            );

            let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_DEFAULT)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_RESET_DEFAULT);
            hdr.button_action(
                ui_key!("studio_theme_reset_btn"),
                reset_btn,
                StudioThemeAction::ResetDefault,
            );
        });

        root.text(
            ui_key!("studio_theme_panel_subtitle"),
            COPY_PANEL_SUBTITLE,
            TextStyle::sized(12.0),
        );

        let cards_desc = if metrics.compact_layout {
            RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .gap(8.0)
        } else {
            RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(10.0)
        };
        root.container(ui_key!("studio_theme_cards_wrap"), cards_desc, |cards| {
            for theme_id in ALL_STUDIO_THEMES {
                build_single_theme_card(theme_id, active == theme_id, metrics, cards);
            }
        });

        root.declare_semantic(
            ui_key!("studio_theme_preview_root"),
            Role::Group,
            COPY_ACC_PREVIEW_PANEL,
        );
    });
}

fn build_single_theme_card(
    theme_id: StudioThemeId,
    selected: bool,
    metrics: StudioThemeViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let seed = (theme_id.index() as u64 + 1).wrapping_mul(0x9E37_79B9);
    let palette = palette_for_theme(theme_id);
    let report = audit_palette_contrast(theme_id, palette);

    let card_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .fill(if selected {
            Token::ACCENT_SOFT.raw()
        } else {
            Token::SURFACE_RAISED.raw()
        })
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    view.container(ui_key!("studio_theme_card") ^ seed, card_desc, |card| {
        let top_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(ui_key!("studio_theme_card_top") ^ seed, top_desc, |top| {
            top.text(
                ui_key!("studio_theme_card_name") ^ seed,
                theme_id.display_name(),
                TextStyle::sized(14.0),
            );
            if selected {
                top.badge(
                    ui_key!("studio_theme_card_selected_badge") ^ seed,
                    BadgeDesc::label(COPY_BADGE_ACTIVE),
                );
            }
            top.badge(
                ui_key!("studio_theme_card_contrast_badge") ^ seed,
                BadgeDesc::label(format_contrast_badge(
                    report.min_body_ratio,
                    theme_id.is_high_contrast(),
                )),
            );
        });

        card.text(
            ui_key!("studio_theme_card_desc") ^ seed,
            theme_id.description(),
            TextStyle::sized(12.0),
        );

        let swatch_cmds = build_theme_swatch_canvas_commands(
            palette,
            metrics.swatch_canvas_size.x,
            metrics.swatch_canvas_size.y,
        );
        let canvas_key = ui_key!("studio_theme_card_swatch_canvas") ^ seed;
        card.canvas_draw_list(canvas_key, Some(metrics.swatch_canvas_size), swatch_cmds);
        card.declare_semantic(canvas_key, Role::Canvas, COPY_ACC_SWATCH_CANVAS);

        let legend_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(ui_key!("studio_theme_card_legend") ^ seed, legend_desc, |leg| {
            leg.badge(
                ui_key!("studio_theme_legend_surface") ^ seed,
                BadgeDesc::label(COPY_SWATCH_SURFACE),
            );
            leg.badge(
                ui_key!("studio_theme_legend_meter") ^ seed,
                BadgeDesc::label(COPY_SWATCH_METER),
            );
            leg.badge(
                ui_key!("studio_theme_legend_tracks") ^ seed,
                BadgeDesc::label(COPY_SWATCH_TRACKS),
            );
        });

        let action_btn = ButtonDesc::new(
            Rect::ZERO,
            if selected {
                COPY_BTN_ACTIVE_THEME
            } else {
                COPY_BTN_SELECT_THEME
            },
        )
        .with_variant(if selected {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Secondary
        })
        .compact()
        .with_accessible_name(format_theme_card_accessible_name(
            theme_id.display_name(),
            selected,
        ));
        card.button_action(
            ui_key!("studio_theme_card_select_btn") ^ seed,
            action_btn,
            StudioThemeAction::SelectTheme(theme_id),
        );
    });
}
