use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle, ui_key};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::render_hidpi_snap::auditor::HiDpiAlignmentAuditor;
use crate::views::render_hidpi_snap::baseline::{BaselineAligner, TextAnchorKind};
use crate::views::render_hidpi_snap::copy::{
    COPY_A11Y_PANEL_GROUP, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_SECTION_BASELINE,
    COPY_SECTION_GRID, COPY_SECTION_PAN_STABILITY, format_audit_summary, format_scale_badge,
    preset_display_label,
};
use crate::views::render_hidpi_snap::scale::{HiDpiPreset, HiDpiScaleContext};
use crate::views::render_hidpi_snap::snapper::PixelSnapper;
use crate::views::studio_theme::palette::palette_for;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderHiDpiPreviewState {
    pub theme_id: DawThemeId,
    pub scale: HiDpiScaleContext,
    pub pan_offset_logical: f32,
}

impl Default for RenderHiDpiPreviewState {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            scale: HiDpiScaleContext::from_preset(HiDpiPreset::Scale150),
            pan_offset_logical: 0.0,
        }
    }
}

impl RenderHiDpiPreviewState {
    #[must_use]
    pub const fn new(theme_id: DawThemeId, preset: HiDpiPreset) -> Self {
        Self {
            theme_id,
            scale: HiDpiScaleContext::from_preset(preset),
            pan_offset_logical: 0.0,
        }
    }
}

fn studio_theme_id_for(theme_id: DawThemeId) -> StudioThemeId {
    match theme_id {
        DawThemeId::Dark => StudioThemeId::MidnightStudio,
        DawThemeId::WarmAnalog => StudioThemeId::WarmAnalog,
        DawThemeId::Light | DawThemeId::HighContrast => StudioThemeId::DaylightHighContrast,
    }
}

#[must_use]
pub fn build_hidpi_snap_preview_commands(
    state: &RenderHiDpiPreviewState,
    width_px: f32,
    height_px: f32,
) -> Vec<Draw2dCommand> {
    let w = width_px.max(320.0);
    let h = height_px.max(180.0);
    let snapper = PixelSnapper::new(state.scale);
    let aligner = BaselineAligner::new(state.scale);
    let tokens = StudioThemeTokens::for_theme(state.theme_id);
    let palette = palette_for(studio_theme_id_for(state.theme_id));

    let mut cmds = Vec::with_capacity(96);

    let bg = snapper.snap_rect(Rect::new(0.0, 0.0, w, h));
    cmds.push(Draw2dCommand::Rect {
        rect: bg.rect,
        fill: palette.surface.sunken.to_draw2d(),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: snapper.snap_hairline_stroke().logical_width,
        opacity: 1.0,
    });

    let ruler_h = 28.0_f32;
    let ruler_rect = snapper.snap_rect(Rect::new(0.0, 0.0, w, ruler_h));
    cmds.push(Draw2dCommand::Rect {
        rect: ruler_rect.rect,
        fill: palette.timeline.ruler_bg.to_draw2d(),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let ruler_sep = snapper.snap_horizontal_line(0.0, w, ruler_h, 1.0);
    cmds.push(Draw2dCommand::Line {
        start: ruler_sep.start,
        end: ruler_sep.end,
        color: palette.border.strong.to_draw2d(),
        width: ruler_sep.stroke.logical_width,
        opacity: 1.0,
    });

    let beat_spacing = 48.0_f32;
    let grid_count = ((w / beat_spacing).ceil() as usize).clamp(4, 32);
    let grid_lines = snapper.snap_grid_positions(
        16.0 + state.pan_offset_logical,
        beat_spacing,
        grid_count,
        1.0,
    );
    let mut tick_xs = Vec::with_capacity(grid_lines.len());

    for (idx, (line_x, stroke)) in grid_lines.iter().enumerate() {
        if *line_x < 0.0 || *line_x > w {
            continue;
        }
        let color = if idx % 4 == 0 {
            palette.timeline.grid_bar.to_draw2d()
        } else {
            palette.timeline.grid_beat.to_draw2d()
        };
        let vline = snapper.snap_vertical_line(*line_x, ruler_h, h, stroke.logical_width);
        cmds.push(Draw2dCommand::Line {
            start: vline.start,
            end: vline.end,
            color,
            width: vline.stroke.logical_width,
            opacity: 1.0,
        });
        if idx % 2 == 0 {
            tick_xs.push(*line_x + 4.0);
        }
    }

    let ruler_labels = aligner.align_ruler_labels(&tick_xs, 19.0, 38.0, 14.0, 10.0);
    for (idx, layout) in ruler_labels.iter().enumerate() {
        cmds.push(Draw2dCommand::text(
            layout.bounds,
            format!("{}.1", idx + 1),
            layout.font_size,
            palette.timeline.ruler_text.to_draw2d(),
        ));
    }

    let lane_count = 4_usize;
    let lane_h = ((h - ruler_h - 16.0) / lane_count as f32).max(24.0);
    for lane in 0..lane_count {
        let lane_y = ruler_h + 8.0 + lane as f32 * lane_h;
        let lane_sep = snapper.snap_horizontal_line(0.0, w, lane_y, 1.0);
        cmds.push(Draw2dCommand::Line {
            start: lane_sep.start,
            end: lane_sep.end,
            color: palette.border.divider.to_draw2d(),
            width: lane_sep.stroke.logical_width,
            opacity: 1.0,
        });

        let clip_x = 24.0 + lane as f32 * 56.0 + state.pan_offset_logical;
        let clip_w = (w * 0.28).clamp(84.0, 220.0);
        let clip_rect = snapper.snap_rect(Rect::new(clip_x, lane_y + 4.0, clip_w, lane_h - 8.0));
        let swatch = tokens.track_swatch(lane);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clip_rect.rect,
            radii: [4.0, 4.0, 4.0, 4.0],
            fill: swatch.fill.to_draw2d(),
            stroke: swatch.border.to_draw2d(),
            stroke_width: snapper.snap_hairline_stroke().logical_width,
            opacity: 1.0,
        });
    }

    let meter_tick_ys = [ruler_h + 24.0, ruler_h + 64.0, ruler_h + 104.0];
    let meter_labels = aligner.align_vertical_scale_labels(
        &meter_tick_ys,
        (w - 58.0).max(8.0),
        50.0,
        14.0,
        9.5,
        TextAnchorKind::MeterScale,
    );
    let meter_texts = ["0 dB", "-6 dB", "-12 dB"];
    for (layout, label) in meter_labels.iter().zip(meter_texts.iter()) {
        cmds.push(Draw2dCommand::text(
            layout.bounds,
            *label,
            layout.font_size,
            palette.text.secondary.to_draw2d(),
        ));
    }

    let playhead_x = (w * 0.42 + state.pan_offset_logical).clamp(12.0, w - 12.0);
    let playhead = snapper.snap_vertical_line(playhead_x, 0.0, h, 2.0);
    cmds.push(Draw2dCommand::Line {
        start: playhead.start,
        end: playhead.end,
        color: palette.timeline.playhead.to_draw2d(),
        width: playhead.stroke.logical_width,
        opacity: 1.0,
    });

    cmds
}

pub fn build_render_hidpi_preview_panel(
    state: &RenderHiDpiPreviewState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) {
    let w = width_px.max(480.0);
    let h = height_px.max(320.0);
    let palette = palette_for(studio_theme_id_for(state.theme_id));
    let canvas_w = (w - 32.0).max(320.0);
    let canvas_h = (h - 156.0).max(160.0);

    let cmds = build_hidpi_snap_preview_commands(state, canvas_w, canvas_h);
    let auditor = HiDpiAlignmentAuditor::with_default_tolerance(state.scale);
    let report = auditor.audit_commands(&cmds);
    let checked_total = report.checked_lines + report.checked_rects + report.checked_texts;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(w))
        .height(Dim::px(h))
        .fill_rgba(palette.surface.base.to_rgba_array())
        .padding(Edges::ltrb(16.0, 12.0, 16.0, 12.0))
        .gap(10.0);

    view.container(ui_key!("daw_render_hidpi_snap_root"), root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(palette.surface.raised.to_rgba_array())
            .padding(Edges::ltrb(12.0, 8.0, 12.0, 8.0))
            .gap(10.0);
        root.container(
            ui_key!("daw_render_hidpi_snap_header"),
            header_desc,
            |hdr| {
                hdr.text(
                    ui_key!("daw_render_hidpi_snap_title"),
                    COPY_PANEL_TITLE,
                    TextStyle::sized(15.0),
                );
                hdr.badge(
                    ui_key!("daw_render_hidpi_snap_scale_badge"),
                    BadgeDesc::label(format_scale_badge(state.scale.scale_percent())),
                );
                hdr.badge(
                    ui_key!("daw_render_hidpi_snap_audit_badge"),
                    BadgeDesc::label(format_audit_summary(report.is_clean(), checked_total)),
                );
            },
        );

        root.text(
            ui_key!("daw_render_hidpi_snap_subtitle"),
            COPY_PANEL_SUBTITLE,
            TextStyle::sized(12.0),
        );

        let presets_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(
            ui_key!("daw_render_hidpi_snap_presets"),
            presets_row,
            |row| {
                for (idx, preset) in HiDpiPreset::ALL.iter().enumerate() {
                    row.badge(
                        ui_key!("daw_render_hidpi_snap_preset_chip") ^ (idx as u64 + 1),
                        BadgeDesc::label(preset_display_label(*preset)),
                    );
                }
            },
        );

        let summary_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(12.0);
        root.container(
            ui_key!("daw_render_hidpi_snap_sections"),
            summary_row,
            |row| {
                row.text(
                    ui_key!("daw_render_hidpi_snap_sec_grid"),
                    COPY_SECTION_GRID,
                    TextStyle::sized(12.0),
                );
                row.text(
                    ui_key!("daw_render_hidpi_snap_sec_base"),
                    COPY_SECTION_BASELINE,
                    TextStyle::sized(12.0),
                );
                row.text(
                    ui_key!("daw_render_hidpi_snap_sec_pan"),
                    COPY_SECTION_PAN_STABILITY,
                    TextStyle::sized(12.0),
                );
            },
        );

        root.canvas_draw_list(
            ui_key!("daw_render_hidpi_snap_canvas"),
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );

        root.declare_semantic(
            ui_key!("daw_render_hidpi_snap_root"),
            Role::Group,
            COPY_A11Y_PANEL_GROUP,
        );
    });
}
