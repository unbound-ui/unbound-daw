use unbound_app::ViewBuilder;
use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::design_system::canvas_palette::{
    CanvasSemanticPalette, EQ_SEMANTIC_CHANNEL_COUNT,
};
use crate::views::design_system::layout_tokens::{
    ElevationCard, RadiusScale, SpacingScale, SurfaceElevation,
};
use crate::views::design_system::micro_interactions::{
    HoverTooltipDesc, PeakHoldBallistics, build_tooltip_overlay,
};
use crate::views::design_system::typography::{
    TypographyRole, format_db_tabular, format_hz_tabular, format_lufs_tabular, tabular_text_style,
    text_style,
};
use crate::views::studio_theme::preset::StudioThemeId;

const fn ds_key(name: &str) -> u64 {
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

pub const KEY_DS_SHOWCASE_ROOT: u64 = ds_key("daw_design_system_showcase_root");
pub const KEY_DS_TYPOGRAPHY_CARD: u64 = ds_key("daw_design_system_typography_card");
pub const KEY_DS_ELEVATION_CARD: u64 = ds_key("daw_design_system_elevation_card");
pub const KEY_DS_TOOLTIP_OVERLAY: u64 = ds_key("daw_design_system_tooltip_overlay");
pub const KEY_DS_PALETTE_CANVAS: u64 = ds_key("daw_design_system_palette_canvas");
pub const KEY_DS_BALLISTICS_CANVAS: u64 = ds_key("daw_design_system_ballistics_canvas");

pub const DESIGN_SYSTEM_UI_COPY_CATALOG: &[&str] = &[
    "商业旗舰设计系统展示板",
    "六级语义字阶与等宽数字",
    "四级表面层级与悬浮提示",
    "三主题画布语义色板与六段均衡曲线",
    "表头峰值保持与重力回落帧",
    "主输出响度",
    "低切频率",
    "峰值电平",
    "双击复位 · 按住 Shift 10× 精调",
];

#[derive(Debug, Clone, PartialEq)]
pub struct DesignSystemShowcaseState {
    pub theme_id: StudioThemeId,
    pub sample_lufs: f32,
    pub sample_freq_hz: f32,
    pub sample_peak_db: f32,
    pub tooltip: HoverTooltipDesc,
}

impl DesignSystemShowcaseState {
    pub fn for_theme(theme_id: StudioThemeId) -> Self {
        Self {
            theme_id,
            sample_lufs: -14.0,
            sample_freq_hz: 1250.0,
            sample_peak_db: -3.2,
            tooltip: HoverTooltipDesc::new("低切频率", format_hz_tabular(80.0)),
        }
    }
}

pub fn build_palette_preview_commands(
    theme_id: StudioThemeId,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let w = width.max(240.0);
    let h = height.max(140.0);
    let palette = CanvasSemanticPalette::from_theme(theme_id);
    let mut cmds = Vec::with_capacity(96);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: RadiusScale::Control.radii(),
        fill: palette.canvas_bg.to_draw2d(),
        stroke: palette.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let plot_top = 12.0;
    let plot_bottom = h - 42.0;
    let plot_h = (plot_bottom - plot_top).max(48.0);
    let plot_left = 12.0;
    let plot_right = w - 12.0;
    let plot_w = (plot_right - plot_left).max(120.0);

    for i in 1..8 {
        let x = plot_left + plot_w * (i as f32 / 8.0);
        let color = if i % 2 == 0 {
            palette.grid_major.to_draw2d()
        } else {
            palette.grid_minor.to_draw2d()
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot_top),
            end: Vec2::new(x, plot_bottom),
            color,
            width: 1.0,
            opacity: 1.0,
        });
    }

    for i in 1..4 {
        let y = plot_top + plot_h * (i as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_left, y),
            end: Vec2::new(plot_right, y),
            color: palette.grid_minor.to_draw2d(),
            width: 1.0,
            opacity: 1.0,
        });
    }

    let zero_y = plot_top + plot_h * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot_left, zero_y),
        end: Vec2::new(plot_right, zero_y),
        color: palette.zero_db_reference.to_draw2d(),
        width: 1.5,
        opacity: 1.0,
    });

    let sel_x = plot_left + plot_w * 0.28;
    let sel_w = plot_w * 0.24;
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(sel_x, plot_top + 4.0, sel_w, plot_h - 8.0),
        fill: palette.selection_fill.to_draw2d(),
        stroke: palette.selection_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let eq_offsets = [-0.22_f32, 0.18, -0.14, 0.26, -0.10, 0.20];
    for (band, &gain) in eq_offsets
        .iter()
        .enumerate()
        .take(EQ_SEMANTIC_CHANNEL_COUNT)
    {
        let mut pts = Vec::with_capacity(13);
        let center = (band as f32 + 0.5) / EQ_SEMANTIC_CHANNEL_COUNT as f32;
        for step in 0..=12 {
            let t = step as f32 / 12.0;
            let dist = (t - center) * 6.5;
            let bell = (-dist * dist).exp();
            let x = plot_left + plot_w * t;
            let y = zero_y - plot_h * gain * bell;
            pts.push(Vec2::new(x, y));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: pts,
            color: palette.eq_channel_draw2d(band),
            width: 2.0,
            closed: false,
            opacity: 1.0,
        });
        let node_x = plot_left + plot_w * center;
        let node_y = zero_y - plot_h * gain;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(node_x, node_y),
            radius: 4.5,
            fill: palette.eq_channel_draw2d(band),
            stroke: palette.canvas_bg.to_draw2d(),
            stroke_width: 1.5,
            opacity: 1.0,
        });
    }

    let auto_pts = vec![
        Vec2::new(plot_left + plot_w * 0.06, plot_bottom - plot_h * 0.24),
        Vec2::new(plot_left + plot_w * 0.30, plot_top + plot_h * 0.28),
        Vec2::new(plot_left + plot_w * 0.62, plot_top + plot_h * 0.36),
        Vec2::new(plot_left + plot_w * 0.92, plot_top + plot_h * 0.18),
    ];
    cmds.push(Draw2dCommand::Polyline {
        points: auto_pts.clone(),
        color: palette.automation_curve.to_draw2d(),
        width: 2.0,
        closed: false,
        opacity: 1.0,
    });
    for pt in auto_pts {
        cmds.push(Draw2dCommand::Circle {
            center: pt,
            radius: 3.5,
            fill: palette.automation_node.to_draw2d(),
            stroke: palette.canvas_bg.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    let playhead_x = plot_left + plot_w * 0.56;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(playhead_x, plot_top),
        end: Vec2::new(playhead_x, plot_bottom),
        color: palette.playhead.to_draw2d(),
        width: 2.0,
        opacity: 1.0,
    });

    let swatch_y = h - 30.0;
    let swatch_h = 18.0;
    let swatch_gap = 6.0;
    let theme_swatches = [
        CanvasSemanticPalette::from_theme(StudioThemeId::MidnightStudio),
        CanvasSemanticPalette::from_theme(StudioThemeId::WarmAnalog),
        CanvasSemanticPalette::from_theme(StudioThemeId::DaylightHighContrast),
    ];
    let group_w = (plot_w - swatch_gap * 2.0) / 3.0;
    for (idx, sp) in theme_swatches.iter().enumerate() {
        let gx = plot_left + idx as f32 * (group_w + swatch_gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(gx, swatch_y, group_w, swatch_h),
            radii: RadiusScale::Micro.radii(),
            fill: sp.canvas_bg.to_draw2d(),
            stroke: sp.border_strong.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let chip_w = ((group_w - 14.0) / 6.0).max(4.0);
        for band in 0..EQ_SEMANTIC_CHANNEL_COUNT {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    gx + 4.0 + band as f32 * (chip_w + 1.0),
                    swatch_y + 4.0,
                    chip_w,
                    swatch_h - 8.0,
                ),
                fill: sp.eq_channel_draw2d(band),
                stroke: CanvasSemanticPalette::transparent(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    cmds
}

pub fn build_ballistics_preview_commands(
    theme_id: StudioThemeId,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let w = width.max(220.0);
    let h = height.max(140.0);
    let palette = CanvasSemanticPalette::from_theme(theme_id);
    let mut cmds = Vec::with_capacity(64);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: RadiusScale::Control.radii(),
        fill: palette.canvas_bg.to_draw2d(),
        stroke: palette.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mut meter = PeakHoldBallistics::new();
    let f0 = meter.update(-3.0, 0.0);
    let f1 = meter.update(-60.0, 1500.0);
    let f2 = meter.update(-60.0, 500.0);
    let f3 = meter.update(-60.0, 500.0);
    let frames = [f0, f1, f2, f3];

    let pad = 16.0;
    let inner_w = (w - pad * 2.0).max(120.0);
    let inner_h = (h - pad * 2.0).max(80.0);
    let gap = 14.0;
    let bar_w = ((inner_w - gap * 3.0) / 4.0).max(20.0);

    let zero_y = pad + inner_h * 0.15;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(pad, zero_y),
        end: Vec2::new(w - pad, zero_y),
        color: palette.zero_db_reference.to_draw2d(),
        width: 1.5,
        opacity: 1.0,
    });

    for (idx, &peak_db) in frames.iter().enumerate() {
        let bx = pad + idx as f32 * (bar_w + gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, pad, bar_w, inner_h),
            radii: RadiusScale::Micro.radii(),
            fill: palette.meter_track_bg.to_draw2d(),
            stroke: palette.border_subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let norm = ((peak_db - (-60.0)) / (0.0 - (-60.0))).clamp(0.0, 1.0);
        let fill_h = (inner_h - 4.0) * norm;
        let fill_y = pad + inner_h - 2.0 - fill_h;
        let bar_color = if peak_db > -6.0 {
            palette.meter_red.to_draw2d()
        } else if peak_db > -18.0 {
            palette.meter_amber.to_draw2d()
        } else {
            palette.meter_green.to_draw2d()
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx + 2.0, fill_y, bar_w - 4.0, fill_h.max(2.0)),
            radii: RadiusScale::Micro.radii(),
            fill: bar_color,
            stroke: CanvasSemanticPalette::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(bx + 2.0, (fill_y - 3.0).max(pad + 2.0), bar_w - 4.0, 3.0),
            fill: palette.meter_peak_hold.to_draw2d(),
            stroke: CanvasSemanticPalette::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds
}

pub fn build_design_system_showcase(
    state: &DesignSystemShowcaseState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) {
    let w = width_px.max(640.0);
    let h = height_px.max(480.0);
    let palette = CanvasSemanticPalette::from_theme(state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(w))
        .height(Dim::px(h))
        .fill_rgba(palette.surface_base.to_rgba_array())
        .padding(SpacingScale::Modal.edges())
        .gap(SpacingScale::Card.gap_px());

    view.container(KEY_DS_SHOWCASE_ROOT, root_desc, |root| {
        let header_card = ElevationCard::raised()
            .with_theme(state.theme_id)
            .with_spacing(SpacingScale::Standard)
            .with_width(Dim::percent(100.0))
            .row();
        header_card.build(ds_key("daw_ds_header"), root, |header| {
            header.text(
                ds_key("daw_ds_header_title"),
                "商业旗舰设计系统展示板",
                text_style(TypographyRole::DisplayStage),
            );
            header.badge(
                ds_key("daw_ds_theme_badge"),
                BadgeDesc::label(state.theme_id.display_name()),
            );
            header.text(
                ds_key("daw_ds_header_readout"),
                format!(
                    "{}  |  {}  |  {}",
                    format_lufs_tabular(state.sample_lufs),
                    format_hz_tabular(state.sample_freq_hz),
                    format_db_tabular(state.sample_peak_db),
                ),
                tabular_text_style(TypographyRole::MicroReadout),
            );
        });

        let top_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Card.gap_px());
        root.container(ds_key("daw_ds_top_row"), top_row_desc, |top| {
            let type_card = ElevationCard::raised()
                .with_theme(state.theme_id)
                .with_spacing(SpacingScale::Card)
                .with_flex_grow(1.0);
            type_card.build(KEY_DS_TYPOGRAPHY_CARD, top, |card| {
                card.text(
                    ds_key("daw_ds_type_heading"),
                    "六级语义字阶与等宽数字",
                    text_style(TypographyRole::PanelTitle),
                );
                for (idx, role) in TypographyRole::ALL.into_iter().enumerate() {
                    card.text(
                        ds_key("daw_ds_type_row") ^ (idx as u64 + 1),
                        format!("{}（{:.1} 像素）", role.display_name(), role.font_size_px()),
                        role.text_style(),
                    );
                }
            });

            let elev_card = ElevationCard::raised()
                .with_theme(state.theme_id)
                .with_spacing(SpacingScale::Card)
                .with_flex_grow(1.0);
            elev_card.build(KEY_DS_ELEVATION_CARD, top, |card| {
                card.text(
                    ds_key("daw_ds_elev_heading"),
                    "四级表面层级与悬浮提示",
                    text_style(TypographyRole::PanelTitle),
                );
                let tiers_row = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(SpacingScale::Compact.gap_px());
                card.container(ds_key("daw_ds_tiers_row"), tiers_row, |row| {
                    for (idx, elev) in SurfaceElevation::ALL.into_iter().enumerate() {
                        ElevationCard::new(elev)
                            .with_theme(state.theme_id)
                            .with_spacing(SpacingScale::Compact)
                            .with_flex_grow(1.0)
                            .build(ds_key("daw_ds_tier_item") ^ (idx as u64 + 1), row, |tier| {
                                tier.text(
                                    ds_key("daw_ds_tier_label") ^ (idx as u64 + 1),
                                    elev.display_name(),
                                    text_style(TypographyRole::CaptionLabel),
                                );
                            });
                    }
                });
                build_tooltip_overlay(KEY_DS_TOOLTIP_OVERLAY, &state.tooltip, state.theme_id, card);
            });
        });

        let bottom_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(SpacingScale::Card.gap_px());
        let canvas_h = (h * 0.40).clamp(160.0, 320.0);
        let left_canvas_w = ((w - 64.0) * 0.60).max(280.0);
        let right_canvas_w = ((w - 64.0) * 0.36).max(220.0);

        root.container(ds_key("daw_ds_bottom_row"), bottom_row_desc, |bottom| {
            let palette_card = ElevationCard::raised()
                .with_theme(state.theme_id)
                .with_spacing(SpacingScale::Card)
                .with_flex_grow(1.5);
            palette_card.build(ds_key("daw_ds_palette_card"), bottom, |card| {
                card.text(
                    ds_key("daw_ds_palette_heading"),
                    "三主题画布语义色板与六段均衡曲线",
                    text_style(TypographyRole::SectionTitle),
                );
                let cmds = build_palette_preview_commands(state.theme_id, left_canvas_w, canvas_h);
                card.canvas_draw_list(
                    KEY_DS_PALETTE_CANVAS,
                    Some(Vec2::new(left_canvas_w, canvas_h)),
                    cmds,
                );
            });

            let meter_card = ElevationCard::raised()
                .with_theme(state.theme_id)
                .with_spacing(SpacingScale::Card)
                .with_flex_grow(1.0);
            meter_card.build(ds_key("daw_ds_meter_card"), bottom, |card| {
                card.text(
                    ds_key("daw_ds_meter_heading"),
                    "表头峰值保持与重力回落帧",
                    text_style(TypographyRole::SectionTitle),
                );
                let cmds =
                    build_ballistics_preview_commands(state.theme_id, right_canvas_w, canvas_h);
                card.canvas_draw_list(
                    KEY_DS_BALLISTICS_CANVAS,
                    Some(Vec2::new(right_canvas_w, canvas_h)),
                    cmds,
                );
            });
        });

        root.declare_semantic(KEY_DS_SHOWCASE_ROOT, Role::Group, "商业旗舰设计系统展示板");
    });
}
