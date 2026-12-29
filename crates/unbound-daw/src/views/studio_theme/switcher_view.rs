use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, SegmentedDesc,
    TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::StudioThemeAction;
use crate::views::studio_theme::StudioThemeManager;
use crate::views::studio_theme::copy::{
    COPY_ACC_COMPACT_BAR, COPY_ACC_CYCLE_BTN, COPY_ACC_GALLERY_ROOT, COPY_ACC_SWATCH_PREVIEW,
    COPY_BADGE_ACTIVE, COPY_BADGE_AVAILABLE, COPY_BADGE_CONTRAST_AA, COPY_BADGE_CONTRAST_AAA,
    COPY_BTN_APPLY, COPY_BTN_RESET_DEFAULT, COPY_BTN_SELECTED, COPY_COMPACT_CYCLE_BTN,
    COPY_COMPACT_SWITCHER_LABEL, COPY_GALLERY_SUBTITLE, COPY_GALLERY_TITLE,
    COPY_THEME_DAYLIGHT_SHORT, COPY_THEME_MIDNIGHT_SHORT, COPY_THEME_WARM_SHORT,
    format_apply_theme_accessible_name, format_transaction_badge,
};
use crate::views::studio_theme::palette::{StudioThemePalette, palette_for};
use crate::views::studio_theme::preset::StudioThemeId;

pub const fn studio_theme_key(name: &str) -> u64 {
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

pub const KEY_STUDIO_THEME_COMPACT_BAR: u64 = studio_theme_key("daw_studio_theme_compact_bar");
pub const KEY_STUDIO_THEME_SEGMENTED: u64 = studio_theme_key("daw_studio_theme_segmented");
pub const KEY_STUDIO_THEME_CYCLE_BTN: u64 = studio_theme_key("daw_studio_theme_cycle_btn");
pub const KEY_STUDIO_THEME_GALLERY_ROOT: u64 = studio_theme_key("daw_studio_theme_gallery_root");
pub const KEY_STUDIO_THEME_RESET_BTN: u64 = studio_theme_key("daw_studio_theme_reset_btn");
pub const KEY_STUDIO_THEME_CARD_BASE: u64 = studio_theme_key("daw_studio_theme_card");
pub const KEY_STUDIO_THEME_PREVIEW_BASE: u64 = studio_theme_key("daw_studio_theme_preview");
pub const KEY_STUDIO_THEME_APPLY_BTN_BASE: u64 = studio_theme_key("daw_studio_theme_apply_btn");

pub const fn theme_scoped_key(base: u64, id: StudioThemeId) -> u64 {
    base ^ ((id.index() as u64) + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StudioThemeViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub card_width: f32,
    pub preview_canvas_size: Vec2,
    pub compact_layout: bool,
}

impl StudioThemeViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let clamped_w = width.max(640.0);
        let clamped_h = height.max(420.0);
        let compact_layout = clamped_w < 1080.0;
        let card_width = ((clamped_w - 64.0) / 3.0).clamp(240.0, 420.0);
        let preview_w = (card_width - 24.0).clamp(210.0, 396.0);
        let preview_h = if compact_layout { 164.0 } else { 196.0 };
        Self {
            viewport_width: clamped_w,
            viewport_height: clamped_h,
            scale_factor: scale_factor.clamp(1.0, 3.0),
            card_width,
            preview_canvas_size: Vec2::new(preview_w, preview_h),
            compact_layout,
        }
    }
}

pub fn build_compact_theme_switcher(manager: &StudioThemeManager, view: &mut ViewBuilder<'_>) {
    let bar_desc = RawNodeDesc::container()
        .row()
        .gap(8.0)
        .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
        .fill(Token::SURFACE_RAISED.raw());

    view.container(KEY_STUDIO_THEME_COMPACT_BAR, bar_desc, |bar| {
        bar.text(
            studio_theme_key("daw_studio_theme_compact_label"),
            COPY_COMPACT_SWITCHER_LABEL,
            TextStyle::sized(12.0),
        );
        let labels = [
            COPY_THEME_MIDNIGHT_SHORT,
            COPY_THEME_WARM_SHORT,
            COPY_THEME_DAYLIGHT_SHORT,
        ];
        let seg =
            SegmentedDesc::new(Rect::ZERO, &labels).with_selected(manager.active_id().index());
        bar.segmented_action(
            KEY_STUDIO_THEME_SEGMENTED,
            seg,
            StudioThemeAction::SelectThemeByIndex,
        );
        let cycle_btn = ButtonDesc::new(Rect::ZERO, COPY_COMPACT_CYCLE_BTN)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_ACC_CYCLE_BTN);
        bar.button_action(
            KEY_STUDIO_THEME_CYCLE_BTN,
            cycle_btn,
            StudioThemeAction::CycleNextTheme,
        );
        bar.declare_semantic(
            KEY_STUDIO_THEME_COMPACT_BAR,
            Role::Group,
            COPY_ACC_COMPACT_BAR,
        );
    });
}

pub fn build_theme_swatch_canvas_commands(
    palette: &StudioThemePalette,
    canvas_w: f32,
    canvas_h: f32,
    is_selected: bool,
) -> Vec<Draw2dCommand> {
    let w = canvas_w.max(180.0);
    let h = canvas_h.max(120.0);
    let mut cmds = Vec::with_capacity(64);

    let outer_stroke = if is_selected {
        palette.accent.selection_border.to_draw2d()
    } else {
        palette.border.strong.to_draw2d()
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: palette.surface.base.to_draw2d(),
        stroke: outer_stroke,
        stroke_width: if is_selected { 2.0 } else { 1.0 },
        opacity: 1.0,
    });

    let pad = 8.0;
    let top_bar_h = 28.0;
    let top_rect = Rect::new(pad, pad, w - pad * 2.0, top_bar_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: top_rect,
        radii: [4.0; 4],
        fill: palette.surface.raised.to_draw2d(),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let lcd_w = (top_rect.size.x * 0.44).max(76.0);
    let lcd_x = top_rect.origin.x + 6.0;
    let lcd_y = top_rect.origin.y + 4.0;
    let lcd_h = top_bar_h - 8.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(lcd_x, lcd_y, lcd_w, lcd_h),
        radii: [3.0; 4],
        fill: palette.lcd.background.to_draw2d(),
        stroke: palette.lcd.border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(lcd_x + 4.0, lcd_y + 4.0, lcd_w * 0.48, 5.0),
        fill: palette.lcd.primary_digits.to_draw2d(),
        stroke: palette.lcd.primary_digits.to_draw2d(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(lcd_x + 4.0, lcd_y + 12.0, lcd_w * 0.72, 3.0),
        fill: palette.lcd.secondary_label.to_draw2d(),
        stroke: palette.lcd.secondary_label.to_draw2d(),
        stroke_width: 0.0,
        opacity: 0.9,
    });

    let pill_x = lcd_x + lcd_w + 8.0;
    let pill_w = ((top_rect.origin.x + top_rect.size.x) - pill_x - 6.0).max(24.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(pill_x, lcd_y + 2.0, pill_w * 0.56, lcd_h - 4.0),
        radii: [3.0; 4],
        fill: palette.accent.primary.to_draw2d(),
        stroke: palette.accent.hover.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            pill_x + pill_w * 0.62,
            lcd_y + 2.0,
            pill_w * 0.38,
            lcd_h - 4.0,
        ),
        radii: [3.0; 4],
        fill: palette.accent.soft.to_draw2d(),
        stroke: palette.border.focus_ring.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let body_y = top_rect.origin.y + top_bar_h + 6.0;
    let swatch_strip_h = 20.0;
    let body_h = (h - body_y - swatch_strip_h - pad * 2.0).max(46.0);
    let meter_col_w = 28.0;
    let timeline_w = (w - pad * 2.0 - meter_col_w - 6.0).max(100.0);
    let timeline_rect = Rect::new(pad, body_y, timeline_w, body_h);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: timeline_rect,
        radii: [4.0; 4],
        fill: palette.surface.sunken.to_draw2d(),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let ruler_h = 10.0;
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            timeline_rect.origin.x + 1.0,
            timeline_rect.origin.y + 1.0,
            timeline_rect.size.x - 2.0,
            ruler_h,
        ),
        fill: palette.timeline.ruler_bg.to_draw2d(),
        stroke: palette.border.divider.to_draw2d(),
        stroke_width: 0.5,
        opacity: 1.0,
    });

    for step in 1..=7 {
        let gx = timeline_rect.origin.x + (timeline_rect.size.x * (step as f32) / 8.0);
        let grid_color = if step % 2 == 0 {
            palette.timeline.grid_bar.to_draw2d()
        } else {
            palette.timeline.grid_beat.to_draw2d()
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, timeline_rect.origin.y + ruler_h),
            end: Vec2::new(gx, timeline_rect.origin.y + timeline_rect.size.y - 1.0),
            color: grid_color,
            width: 1.0,
            opacity: 0.85,
        });
    }

    let lane_area_y = timeline_rect.origin.y + ruler_h + 4.0;
    let lane_h = ((timeline_rect.size.y - ruler_h - 10.0) / 3.0).max(10.0);
    let clip_specs = [
        (0usize, 0.06_f32, 0.44_f32, true),
        (3usize, 0.24_f32, 0.52_f32, false),
        (5usize, 0.14_f32, 0.62_f32, false),
    ];
    for (lane_idx, (track_idx, start_frac, width_frac, is_selected_clip)) in
        clip_specs.into_iter().enumerate()
    {
        let swatch = palette.track_swatch(track_idx);
        let cx = timeline_rect.origin.x + timeline_rect.size.x * start_frac;
        let cy = lane_area_y + (lane_idx as f32) * (lane_h + 2.0);
        let cw = (timeline_rect.size.x * width_frac).max(24.0);
        let ch = (lane_h - 2.0).max(8.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx, cy, cw, ch),
            radii: [3.0; 4],
            fill: swatch.fill.to_draw2d(),
            stroke: if is_selected_clip {
                palette.accent.selection_border.to_draw2d()
            } else {
                swatch.border.to_draw2d()
            },
            stroke_width: if is_selected_clip { 1.5 } else { 1.0 },
            opacity: 0.94,
        });
        let mid_y = cy + ch * 0.5;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cx + 4.0, mid_y),
            end: Vec2::new(cx + cw - 4.0, mid_y),
            color: palette.waveform.peak_stroke.to_draw2d(),
            width: 1.5,
            opacity: 0.9,
        });
        if lane_idx == 1 {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(cx + 4.0, cy + ch - 3.0),
                end: Vec2::new(cx + cw - 4.0, cy + 3.0),
                color: palette.waveform.envelope_line.to_draw2d(),
                width: 1.5,
                opacity: 1.0,
            });
        }
    }

    let playhead_x = timeline_rect.origin.x + timeline_rect.size.x * 0.58;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(playhead_x, timeline_rect.origin.y + 1.0),
        end: Vec2::new(
            playhead_x,
            timeline_rect.origin.y + timeline_rect.size.y - 1.0,
        ),
        color: palette.timeline.playhead.to_draw2d(),
        width: 2.0,
        opacity: 1.0,
    });

    let meter_x = timeline_rect.origin.x + timeline_rect.size.x + 6.0;
    let meter_rect = Rect::new(meter_x, body_y, meter_col_w, body_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: meter_rect,
        radii: [4.0; 4],
        fill: palette.meter.track_bg.to_draw2d(),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let segments = 10usize;
    let seg_gap = 2.0;
    let seg_h =
        ((meter_rect.size.y - 8.0 - (segments as f32 - 1.0) * seg_gap) / segments as f32).max(2.0);
    let col_w = ((meter_rect.size.x - 10.0) / 2.0).max(4.0);
    for seg_idx in 0..segments {
        let from_bottom = segments - 1 - seg_idx;
        let sy = meter_rect.origin.y + 4.0 + (seg_idx as f32) * (seg_h + seg_gap);
        let lit_color = if from_bottom >= 8 {
            palette.meter.red.to_draw2d()
        } else if from_bottom >= 6 {
            palette.meter.amber.to_draw2d()
        } else {
            palette.meter.green.to_draw2d()
        };
        let left_color = if from_bottom <= 8 {
            lit_color
        } else {
            palette.meter.segment_off.to_draw2d()
        };
        let right_color = if from_bottom <= 7 {
            lit_color
        } else {
            palette.meter.segment_off.to_draw2d()
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(meter_rect.origin.x + 3.0, sy, col_w, seg_h),
            fill: left_color,
            stroke: left_color,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(meter_rect.origin.x + 6.0 + col_w, sy, col_w, seg_h),
            fill: right_color,
            stroke: right_color,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(meter_rect.origin.x + 3.0, meter_rect.origin.y + 6.0),
        end: Vec2::new(
            meter_rect.origin.x + meter_rect.size.x - 3.0,
            meter_rect.origin.y + 6.0,
        ),
        color: palette.meter.peak_hold.to_draw2d(),
        width: 1.5,
        opacity: 1.0,
    });

    let strip_y = body_y + body_h + 6.0;
    let total_swatches = palette.tracks.len() + 4;
    let chip_gap = 3.0;
    let chip_w = ((w - pad * 2.0 - (total_swatches as f32 - 1.0) * chip_gap)
        / total_swatches as f32)
        .max(8.0);
    for (idx, swatch) in palette.tracks.iter().enumerate() {
        let sx = pad + (idx as f32) * (chip_w + chip_gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(sx, strip_y, chip_w, swatch_strip_h - 4.0),
            radii: [3.0; 4],
            fill: swatch.fill.to_draw2d(),
            stroke: swatch.border.to_draw2d(),
            stroke_width: 0.8,
            opacity: 1.0,
        });
    }
    let status_colors = [
        palette.status.success,
        palette.status.warning,
        palette.status.error,
        palette.status.collab_diff,
    ];
    for (offset, color) in status_colors.into_iter().enumerate() {
        let idx = palette.tracks.len() + offset;
        let sx = pad + (idx as f32) * (chip_w + chip_gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(sx, strip_y + 2.0, chip_w, swatch_strip_h - 8.0),
            radii: [3.0; 4],
            fill: color.to_draw2d(),
            stroke: palette.border.subtle.to_draw2d(),
            stroke_width: 0.5,
            opacity: 1.0,
        });
    }

    cmds
}

pub fn build_studio_theme_gallery(
    manager: &StudioThemeManager,
    metrics: StudioThemeViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(16.0, 12.0, 16.0, 12.0))
        .gap(10.0);

    view.container(KEY_STUDIO_THEME_GALLERY_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(12.0);
        root.container(
            studio_theme_key("daw_studio_theme_gallery_header"),
            header_desc,
            |header| {
                let title_col = RawNodeDesc::container().column().flex_grow(1.0).gap(4.0);
                header.container(
                    studio_theme_key("daw_studio_theme_title_col"),
                    title_col,
                    |col| {
                        col.text(
                            studio_theme_key("daw_studio_theme_title"),
                            COPY_GALLERY_TITLE,
                            TextStyle::sized(18.0),
                        );
                        col.text(
                            studio_theme_key("daw_studio_theme_subtitle"),
                            COPY_GALLERY_SUBTITLE,
                            TextStyle::sized(12.0),
                        );
                    },
                );
                build_compact_theme_switcher(manager, header);
            },
        );

        let meta_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(
            studio_theme_key("daw_studio_theme_meta_row"),
            meta_row_desc,
            |meta| {
                meta.badge(
                    studio_theme_key("daw_studio_theme_active_badge"),
                    BadgeDesc::label(manager.active_id().display_name()),
                );
                meta.badge(
                    studio_theme_key("daw_studio_theme_source_badge"),
                    BadgeDesc::label(manager.resolution_source().label()),
                );
                meta.badge(
                    studio_theme_key("daw_studio_theme_tx_badge"),
                    BadgeDesc::label(format_transaction_badge(manager.revision())),
                );
                let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_DEFAULT)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_RESET_DEFAULT);
                meta.button_action(
                    KEY_STUDIO_THEME_RESET_BTN,
                    reset_btn,
                    StudioThemeAction::ResetToDefaultTheme,
                );
            },
        );

        root.divider(
            studio_theme_key("daw_studio_theme_div_top"),
            DividerDesc::rule(),
        );

        let cards_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(12.0);
        root.container(
            studio_theme_key("daw_studio_theme_cards_row"),
            cards_row_desc,
            |row| {
                for id in StudioThemeId::ALL {
                    let is_active = manager.active_id() == id;
                    let card_palette = palette_for(id);
                    let card_key = theme_scoped_key(KEY_STUDIO_THEME_CARD_BASE, id);
                    let card_desc = RawNodeDesc::container()
                        .column()
                        .width(Dim::px(metrics.card_width))
                        .fill(if is_active {
                            Token::ACCENT_SOFT.raw()
                        } else {
                            Token::SURFACE_RAISED.raw()
                        })
                        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
                        .gap(8.0);

                    row.container(card_key, card_desc, |card| {
                        let card_hdr = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(6.0);
                        card.container(
                            theme_scoped_key(studio_theme_key("daw_studio_theme_card_hdr"), id),
                            card_hdr,
                            |hdr| {
                                hdr.text(
                                    theme_scoped_key(
                                        studio_theme_key("daw_studio_theme_card_name"),
                                        id,
                                    ),
                                    id.display_name(),
                                    TextStyle::sized(15.0),
                                );
                                hdr.badge(
                                    theme_scoped_key(
                                        studio_theme_key("daw_studio_theme_card_state"),
                                        id,
                                    ),
                                    BadgeDesc::label(if is_active {
                                        COPY_BADGE_ACTIVE
                                    } else {
                                        COPY_BADGE_AVAILABLE
                                    }),
                                );
                            },
                        );

                        let badge_row = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(6.0);
                        card.container(
                            theme_scoped_key(studio_theme_key("daw_studio_theme_card_badges"), id),
                            badge_row,
                            |badges| {
                                badges.badge(
                                    theme_scoped_key(
                                        studio_theme_key("daw_studio_theme_card_env"),
                                        id,
                                    ),
                                    BadgeDesc::label(id.recommended_environment()),
                                );
                                badges.badge(
                                    theme_scoped_key(
                                        studio_theme_key("daw_studio_theme_card_contrast"),
                                        id,
                                    ),
                                    BadgeDesc::label(
                                        if id == StudioThemeId::DaylightHighContrast {
                                            COPY_BADGE_CONTRAST_AAA
                                        } else {
                                            COPY_BADGE_CONTRAST_AA
                                        },
                                    ),
                                );
                            },
                        );

                        card.text(
                            theme_scoped_key(studio_theme_key("daw_studio_theme_card_tagline"), id),
                            id.tagline(),
                            TextStyle::sized(11.0),
                        );

                        let swatch_cmds = build_theme_swatch_canvas_commands(
                            &card_palette,
                            metrics.preview_canvas_size.x,
                            metrics.preview_canvas_size.y,
                            is_active,
                        );
                        let preview_key = theme_scoped_key(KEY_STUDIO_THEME_PREVIEW_BASE, id);
                        card.canvas_draw_list(
                            preview_key,
                            Some(metrics.preview_canvas_size),
                            swatch_cmds,
                        );
                        card.declare_semantic(preview_key, Role::Image, COPY_ACC_SWATCH_PREVIEW);

                        let apply_btn = ButtonDesc::new(
                            Rect::ZERO,
                            if is_active {
                                COPY_BTN_SELECTED
                            } else {
                                COPY_BTN_APPLY
                            },
                        )
                        .with_variant(if is_active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .with_accessible_name(
                            format_apply_theme_accessible_name(id.display_name()),
                        );

                        card.button_action(
                            theme_scoped_key(KEY_STUDIO_THEME_APPLY_BTN_BASE, id),
                            apply_btn,
                            StudioThemeAction::SelectTheme(id),
                        );

                        card.declare_semantic(card_key, Role::Group, id.display_name());
                    });
                }
            },
        );

        root.divider(
            studio_theme_key("daw_studio_theme_div_bottom"),
            DividerDesc::rule(),
        );

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(
            studio_theme_key("daw_studio_theme_footer"),
            footer_desc,
            |footer| {
                footer.text(
                    studio_theme_key("daw_studio_theme_status"),
                    manager.status_message().to_string(),
                    TextStyle::sized(12.0),
                );
            },
        );

        root.declare_semantic(
            KEY_STUDIO_THEME_GALLERY_ROOT,
            Role::Group,
            COPY_ACC_GALLERY_ROOT,
        );
    });
}
