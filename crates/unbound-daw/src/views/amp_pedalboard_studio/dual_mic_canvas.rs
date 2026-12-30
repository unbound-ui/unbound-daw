use std::f32::consts::PI;

use unbound_app::Edges;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::amp_pedalboard_studio::state::{
    AmpPedalboardStudioState, AmpStudioAction, AmpStudioViewportMetrics, COPY_ACC_MIC_CANVAS,
    COPY_BTN_IMPORT_IMPULSE, COPY_BTN_PHASE_INVERT, COPY_BTN_PHASE_NORMAL, COPY_LABEL_CENTER_DOME,
    COPY_LABEL_CONE_EDGE, COPY_LABEL_FREQ_TITLE, COPY_LABEL_MIC_PRIMARY, COPY_LABEL_MIC_SECONDARY,
    COPY_SECTION_DUAL_MIC, CabinetModelKind, FREQ_RESPONSE_POINTS, KEY_AMP_CAB_BTN_BASE,
    KEY_AMP_DUAL_MIC_CANVAS, KEY_AMP_DUAL_MIC_PANEL, KEY_AMP_IMPORT_IMPULSE_BTN,
    KEY_AMP_MIC_MODEL_BTN, KEY_AMP_MIC_SELECT_BTN_BASE, KEY_AMP_PHASE_BTN, MicChannel,
    amp_studio_key, indexed_amp_key, mic_placement_to_canvas_point, palette_for_theme,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DualMicCanvasRegions {
    pub placement_plot: Rect,
    pub response_plot: Rect,
}

pub fn compute_dual_mic_regions(canvas_size: Vec2) -> DualMicCanvasRegions {
    let w = canvas_size.x.max(360.0);
    let h = canvas_size.y.max(210.0);
    let left_w = (w * 0.50).max(168.0);
    let right_x = left_w + 10.0;
    let right_w = (w - right_x - 10.0).max(150.0);
    let placement_plot = Rect::new(14.0, 28.0, left_w - 20.0, (h - 52.0).max(110.0));
    let response_plot = Rect::new(right_x + 6.0, 28.0, right_w - 12.0, (h - 52.0).max(110.0));
    DualMicCanvasRegions {
        placement_plot,
        response_plot,
    }
}

pub fn build_dual_mic_canvas_commands(
    state: &AmpPedalboardStudioState,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let palette = palette_for_theme(state.theme);
    let w = canvas_size.x.max(360.0);
    let h = canvas_size.y.max(210.0);
    let regions = compute_dual_mic_regions(canvas_size);
    let p_rect = regions.placement_plot;
    let r_rect = regions.response_plot;
    let mut cmds = Vec::with_capacity(110);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [10.0; 4],
        fill: palette.surface.raised.to_draw2d(),
        stroke: palette.border.strong.to_draw2d(),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: p_rect,
        radii: [6.0; 4],
        fill: palette.surface.sunken.to_draw2d(),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(p_rect.origin.x, 8.0, p_rect.size.x, 16.0),
        format!("双麦二维摆位（{}）", state.cabinet_model.short_label()),
        if compact { 10.5 } else { 11.5 },
        palette.text.primary.to_draw2d(),
    ));

    let speaker_center = Vec2::new(
        p_rect.origin.x + p_rect.size.x * 0.24,
        p_rect.origin.y + p_rect.size.y * 0.48,
    );
    let max_speaker_r = (p_rect.size.x.min(p_rect.size.y) * 0.36).max(26.0);

    cmds.push(Draw2dCommand::Circle {
        center: speaker_center,
        radius: max_speaker_r,
        fill: palette.surface.raised.to_draw2d(),
        stroke: palette.border.strong.to_draw2d(),
        stroke_width: 1.4,
        opacity: 0.9,
    });
    cmds.push(Draw2dCommand::Circle {
        center: speaker_center,
        radius: max_speaker_r * 0.68,
        fill: Draw2dColor::Token(Token::NONE),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 0.8,
    });
    cmds.push(Draw2dCommand::Circle {
        center: speaker_center,
        radius: max_speaker_r * 0.30,
        fill: palette.surface.sunken.to_draw2d(),
        stroke: palette.border.strong.to_draw2d(),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    for step in 1..4 {
        let frac = step as f32 / 4.0;
        let gx = p_rect.origin.x + p_rect.size.x * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, p_rect.origin.y),
            end: Vec2::new(gx, p_rect.origin.y + p_rect.size.y),
            color: palette.timeline.grid_subdivision.to_draw2d(),
            width: 0.8,
            opacity: 0.55,
        });
        let gy = p_rect.origin.y + p_rect.size.y * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(p_rect.origin.x, gy),
            end: Vec2::new(p_rect.origin.x + p_rect.size.x, gy),
            color: palette.timeline.grid_subdivision.to_draw2d(),
            width: 0.8,
            opacity: 0.55,
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            p_rect.origin.x + 2.0,
            p_rect.origin.y + p_rect.size.y + 4.0,
            68.0,
            14.0,
        ),
        COPY_LABEL_CENTER_DOME,
        9.5,
        palette.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            p_rect.origin.x + p_rect.size.x - 54.0,
            p_rect.origin.y + p_rect.size.y + 4.0,
            54.0,
            14.0,
        ),
        COPY_LABEL_CONE_EDGE,
        9.5,
        palette.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            p_rect.origin.x + p_rect.size.x - 42.0,
            p_rect.origin.y + 2.0,
            40.0,
            13.0,
        ),
        "近距",
        9.0,
        palette.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            p_rect.origin.x + p_rect.size.x - 42.0,
            p_rect.origin.y + p_rect.size.y - 16.0,
            40.0,
            13.0,
        ),
        "远距",
        9.0,
        palette.text.secondary.to_draw2d(),
    ));

    let primary_pt = mic_placement_to_canvas_point(
        p_rect,
        state.mic_primary.axis_offset,
        state.mic_primary.distance_cm,
    );
    let secondary_pt = mic_placement_to_canvas_point(
        p_rect,
        state.mic_secondary.axis_offset,
        state.mic_secondary.distance_cm,
    );

    draw_mic_target(
        &mut cmds,
        primary_pt,
        state.mic_primary.angle_deg,
        COPY_LABEL_MIC_PRIMARY,
        state.active_mic == MicChannel::Primary,
        palette.accent.primary.to_draw2d(),
        palette.text.primary.to_draw2d(),
        palette.surface.raised.to_draw2d(),
    );

    draw_mic_target(
        &mut cmds,
        secondary_pt,
        state.mic_secondary.angle_deg,
        COPY_LABEL_MIC_SECONDARY,
        state.active_mic == MicChannel::Secondary,
        palette.status.warning.to_draw2d(),
        palette.text.primary.to_draw2d(),
        palette.surface.raised.to_draw2d(),
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: r_rect,
        radii: [6.0; 4],
        fill: palette.surface.sunken.to_draw2d(),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let curve_header = if let Some(name) = &state.custom_impulse_name {
        format!("脉冲响应：{name}")
    } else {
        COPY_LABEL_FREQ_TITLE.to_string()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(r_rect.origin.x, 8.0, r_rect.size.x, 16.0),
        curve_header,
        if compact { 10.5 } else { 11.5 },
        palette.text.primary.to_draw2d(),
    ));

    let zero_db_y = r_rect.origin.y + r_rect.size.y * (12.0 / 36.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(r_rect.origin.x, zero_db_y),
        end: Vec2::new(r_rect.origin.x + r_rect.size.x, zero_db_y),
        color: palette.border.strong.to_draw2d(),
        width: 1.0,
        opacity: 0.7,
    });

    for band_idx in 1..4 {
        let gx = r_rect.origin.x + r_rect.size.x * (band_idx as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, r_rect.origin.y),
            end: Vec2::new(gx, r_rect.origin.y + r_rect.size.y),
            color: palette.timeline.grid_subdivision.to_draw2d(),
            width: 0.8,
            opacity: 0.55,
        });
    }

    let response_db = state.compute_cabinet_response_db();
    let mut curve_pts = Vec::with_capacity(FREQ_RESPONSE_POINTS);
    for (idx, db) in response_db.iter().copied().enumerate() {
        let t = idx as f32 / (FREQ_RESPONSE_POINTS - 1) as f32;
        let x = r_rect.origin.x + t * r_rect.size.x;
        let norm_y = ((12.0 - db.clamp(-24.0, 12.0)) / 36.0).clamp(0.0, 1.0);
        let y = r_rect.origin.y + norm_y * r_rect.size.y;
        curve_pts.push(Vec2::new(x, y));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: curve_pts,
        color: palette.waveform.envelope_line.to_draw2d(),
        width: 2.4,
        closed: false,
        opacity: 1.0,
    });

    let freq_labels = ["六十赫兹", "五百赫兹", "两千赫兹", "一万赫兹"];
    for (idx, lbl) in freq_labels.iter().copied().enumerate() {
        let lx = r_rect.origin.x + r_rect.size.x * (idx as f32 / 4.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(lx, r_rect.origin.y + r_rect.size.y + 4.0, 56.0, 14.0),
            lbl,
            8.8,
            palette.text.secondary.to_draw2d(),
        ));
    }

    cmds
}

#[allow(clippy::too_many_arguments)]
fn draw_mic_target(
    cmds: &mut Vec<Draw2dCommand>,
    center: Vec2,
    angle_deg: f32,
    label: &str,
    active: bool,
    color: Draw2dColor,
    text_color: Draw2dColor,
    fill_bg: Draw2dColor,
) {
    if active {
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: 13.5,
            fill: color,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.24,
        });
    }
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: 7.5,
        fill: fill_bg,
        stroke: color,
        stroke_width: if active { 2.2 } else { 1.5 },
        opacity: 1.0,
    });
    let rad = (angle_deg.clamp(0.0, 45.0) - 90.0) * PI / 180.0;
    cmds.push(Draw2dCommand::Line {
        start: center,
        end: Vec2::new(center.x + 15.0 * rad.cos(), center.y + 15.0 * rad.sin()),
        color,
        width: 1.8,
        opacity: 0.95,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(center.x + 9.0, center.y - 7.0, 42.0, 14.0),
        label,
        9.5,
        text_color,
    ));
}

pub fn build_dual_mic_panel(
    state: &AmpPedalboardStudioState,
    metrics: AmpStudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.dual_mic_canvas_size.x + 16.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);

    view.container(KEY_AMP_DUAL_MIC_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(amp_studio_key("daw_amp_mic_header"), header_desc, |row| {
            row.text(
                amp_studio_key("daw_amp_mic_title"),
                COPY_SECTION_DUAL_MIC,
                TextStyle::sized(13.0),
            );
            let import_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_IMPORT_IMPULSE)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_IMPORT_IMPULSE);
            row.button_action(
                KEY_AMP_IMPORT_IMPULSE_BTN,
                import_btn,
                AmpStudioAction::ImportCustomImpulse("自定义演播室脉冲".to_string()),
            );
        });

        let cab_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(amp_studio_key("daw_amp_cab_row"), cab_row_desc, |row| {
            for (idx, cab) in CabinetModelKind::ALL.iter().copied().enumerate() {
                let selected = state.cabinet_model == cab;
                let btn = ButtonDesc::new(Rect::ZERO, cab.short_label())
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("选择箱体 {}", cab.label()));
                row.button_action(
                    indexed_amp_key(KEY_AMP_CAB_BTN_BASE, idx),
                    btn,
                    AmpStudioAction::SelectCabinet(cab),
                );
            }
        });

        let mic_ctrl_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(
            amp_studio_key("daw_amp_mic_ctrl_row"),
            mic_ctrl_desc,
            |row| {
                for (idx, ch) in [MicChannel::Primary, MicChannel::Secondary]
                    .iter()
                    .copied()
                    .enumerate()
                {
                    let selected = state.active_mic == ch;
                    let btn = ButtonDesc::new(Rect::ZERO, ch.label())
                        .with_variant(if selected {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(format!("选中{}", ch.label()));
                    row.button_action(
                        indexed_amp_key(KEY_AMP_MIC_SELECT_BTN_BASE, idx),
                        btn,
                        AmpStudioAction::SelectMicChannel(ch),
                    );
                }

                let active_mic = state.active_mic_state();
                let model_btn = ButtonDesc::new(Rect::ZERO, active_mic.model.label())
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("切换当前话筒型号");
                row.button_action(
                    KEY_AMP_MIC_MODEL_BTN,
                    model_btn,
                    AmpStudioAction::CycleActiveMicModel,
                );

                let phase_label = if state.secondary_invert_phase {
                    COPY_BTN_PHASE_INVERT
                } else {
                    COPY_BTN_PHASE_NORMAL
                };
                let phase_btn = ButtonDesc::new(Rect::ZERO, phase_label)
                    .with_variant(if state.secondary_invert_phase {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(phase_label);
                row.button_action(
                    KEY_AMP_PHASE_BTN,
                    phase_btn,
                    AmpStudioAction::ToggleSecondaryPhaseInvert,
                );
            },
        );

        let readout_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(
            amp_studio_key("daw_amp_mic_readout_row"),
            readout_desc,
            |row| {
                let active_mic = state.active_mic_state();
                row.badge(
                    amp_studio_key("daw_amp_mic_dist_badge"),
                    BadgeDesc::label(format!(
                        "距离 {:.1} 厘米 · 离轴 {:.0} 度",
                        active_mic.distance_cm, active_mic.angle_deg
                    )),
                );
                row.badge(
                    amp_studio_key("daw_amp_mic_align_badge"),
                    BadgeDesc::label(format!(
                        "对齐 {:.2} 毫秒 · 混合 {}%",
                        state.secondary_delay_ms,
                        (state.mic_blend * 100.0).round() as i32
                    )),
                );
            },
        );

        let cmds =
            build_dual_mic_canvas_commands(state, metrics.dual_mic_canvas_size, metrics.compact);
        panel.canvas_draw_list(
            KEY_AMP_DUAL_MIC_CANVAS,
            Some(metrics.dual_mic_canvas_size),
            cmds,
        );
        panel.declare_semantic(KEY_AMP_DUAL_MIC_CANVAS, Role::Group, COPY_ACC_MIC_CANVAS);
    });
}
