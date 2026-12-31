use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use super::copy::copy_value;
use super::state::{
    AudiogramRenderStats, AudiogramSymbolVm, AudiogramViewport,
    CLINICAL_AUDIOGRAM_MAX_DRAW_COMMANDS, ClinicalAudiogramOaeViewState, DPOAE_BORDERLINE_SNR_DB,
    DPOAE_PASS_SNR_DB, MAX_DB_HL, MAX_OAE_SNR_DB, MAX_RENDERED_OAE_POINTS, MAX_RENDERED_SYMBOLS,
    MIN_DB_HL, MIN_OAE_SNR_DB, NORMAL_HEARING_LIMIT_DB_HL, STANDARD_FREQS_HZ,
};

fn transparent() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn theme_name_zh(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => copy_value("theme_dark"),
        DawThemeId::Light => copy_value("theme_light"),
        DawThemeId::WarmAnalog => copy_value("theme_warm"),
        DawThemeId::HighContrast => copy_value("theme_high_contrast"),
    }
}

fn freq_to_norm_x(freq_hz: u32) -> f32 {
    let clamped = (freq_hz as f32).clamp(125.0, 8000.0);
    let min_log = 125.0_f32.log2();
    let max_log = 8000.0_f32.log2();
    ((clamped.log2() - min_log) / (max_log - min_log)).clamp(0.0, 1.0)
}

fn hl_to_norm_y(db_hl: f32) -> f32 {
    let clamped = db_hl.clamp(MIN_DB_HL, MAX_DB_HL);
    ((clamped - MIN_DB_HL) / (MAX_DB_HL - MIN_DB_HL)).clamp(0.0, 1.0)
}

fn snr_to_norm_y(snr_db: f32) -> f32 {
    let clamped = snr_db.clamp(MIN_OAE_SNR_DB, MAX_OAE_SNR_DB);
    (1.0 - (clamped - MIN_OAE_SNR_DB) / (MAX_OAE_SNR_DB - MIN_OAE_SNR_DB)).clamp(0.0, 1.0)
}

fn push_line(
    cmds: &mut Vec<Draw2dCommand>,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    color: Draw2dColor,
    width: f32,
    opacity: f32,
) {
    if cmds.len() >= CLINICAL_AUDIOGRAM_MAX_DRAW_COMMANDS {
        return;
    }
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(x1, y1),
        end: Vec2::new(x2, y2),
        color,
        width,
        opacity,
    });
}

fn push_rect(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
    opacity: f32,
) {
    if cmds.len() >= CLINICAL_AUDIOGRAM_MAX_DRAW_COMMANDS {
        return;
    }
    cmds.push(Draw2dCommand::Rect {
        rect,
        fill,
        stroke,
        stroke_width,
        opacity,
    });
}

fn push_rounded_rect(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
    opacity: f32,
) {
    if cmds.len() >= CLINICAL_AUDIOGRAM_MAX_DRAW_COMMANDS {
        return;
    }
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius, radius, radius, radius],
        fill,
        stroke,
        stroke_width,
        opacity,
    });
}

fn push_circle(
    cmds: &mut Vec<Draw2dCommand>,
    cx: f32,
    cy: f32,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
    opacity: f32,
) {
    if cmds.len() >= CLINICAL_AUDIOGRAM_MAX_DRAW_COMMANDS {
        return;
    }
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cx, cy),
        radius,
        fill,
        stroke,
        stroke_width,
        opacity,
    });
}

fn push_polyline(
    cmds: &mut Vec<Draw2dCommand>,
    points: Vec<Vec2>,
    color: Draw2dColor,
    width: f32,
    closed: bool,
    opacity: f32,
) {
    if points.len() < 2 || cmds.len() >= CLINICAL_AUDIOGRAM_MAX_DRAW_COMMANDS {
        return;
    }
    cmds.push(Draw2dCommand::Polyline {
        points,
        color,
        width,
        closed,
        opacity,
    });
}

fn push_text(
    cmds: &mut Vec<Draw2dCommand>,
    bounds: Rect,
    text: impl Into<String>,
    font_size: f32,
    color: Draw2dColor,
) {
    if cmds.len() >= CLINICAL_AUDIOGRAM_MAX_DRAW_COMMANDS {
        return;
    }
    cmds.push(Draw2dCommand::text(bounds, text, font_size, color));
}

fn draw_audiogram_symbol(
    cmds: &mut Vec<Draw2dCommand>,
    sym: &AudiogramSymbolVm,
    cx: f32,
    cy: f32,
    color: Draw2dColor,
    bg_fill: Draw2dColor,
) {
    let r = 6.0_f32;
    if sym.is_bone {
        let pts = if sym.is_left_ear {
            if sym.masked {
                vec![
                    Vec2::new(cx - r * 0.4, cy - r),
                    Vec2::new(cx + r * 0.7, cy - r),
                    Vec2::new(cx + r * 0.7, cy + r),
                    Vec2::new(cx - r * 0.4, cy + r),
                ]
            } else {
                vec![
                    Vec2::new(cx - r * 0.3, cy - r),
                    Vec2::new(cx + r * 0.7, cy),
                    Vec2::new(cx - r * 0.3, cy + r),
                ]
            }
        } else if sym.masked {
            vec![
                Vec2::new(cx + r * 0.4, cy - r),
                Vec2::new(cx - r * 0.7, cy - r),
                Vec2::new(cx - r * 0.7, cy + r),
                Vec2::new(cx + r * 0.4, cy + r),
            ]
        } else {
            vec![
                Vec2::new(cx + r * 0.3, cy - r),
                Vec2::new(cx - r * 0.7, cy),
                Vec2::new(cx + r * 0.3, cy + r),
            ]
        };
        push_polyline(cmds, pts, color, 2.0, false, 1.0);
        return;
    }

    if sym.is_left_ear {
        if sym.masked {
            push_rect(
                cmds,
                Rect::new(cx - r, cy - r, r * 2.0, r * 2.0),
                bg_fill,
                color,
                2.0,
                1.0,
            );
        } else {
            push_line(cmds, cx - r, cy - r, cx + r, cy + r, color, 2.0, 1.0);
            push_line(cmds, cx + r, cy - r, cx - r, cy + r, color, 2.0, 1.0);
        }
    } else if sym.masked {
        let tri = vec![
            Vec2::new(cx, cy - r),
            Vec2::new(cx + r, cy + r * 0.85),
            Vec2::new(cx - r, cy + r * 0.85),
        ];
        push_polyline(cmds, tri, color, 2.0, true, 1.0);
    } else {
        push_circle(cmds, cx, cy, r, bg_fill, color, 2.0, 1.0);
    }
}

fn collect_sorted_series(
    points: &[AudiogramSymbolVm],
    is_left_ear: bool,
    is_bone: bool,
    plot: Rect,
) -> Vec<Vec2> {
    let mut pairs: Vec<(u32, f32)> = points
        .iter()
        .filter(|pt| pt.is_left_ear == is_left_ear && pt.is_bone == is_bone)
        .take(MAX_RENDERED_SYMBOLS)
        .map(|pt| (pt.freq_hz, pt.threshold_db_hl))
        .collect();
    pairs.sort_by_key(|(freq, _)| *freq);
    pairs
        .into_iter()
        .map(|(freq, db_hl)| {
            let x = plot.origin.x + freq_to_norm_x(freq) * plot.size.x;
            let y = plot.origin.y + hl_to_norm_y(db_hl) * plot.size.y;
            Vec2::new(x, y)
        })
        .collect()
}

fn render_header(
    cmds: &mut Vec<Draw2dCommand>,
    header: Rect,
    state: &ClinicalAudiogramOaeViewState,
    tokens: &StudioThemeTokens,
    theme: DawThemeId,
) {
    push_rounded_rect(
        cmds,
        header,
        10.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
        1.0,
    );
    push_circle(
        cmds,
        header.origin.x + 20.0,
        header.origin.y + header.size.y * 0.5,
        6.0,
        tokens.accent.primary.to_draw2d(),
        transparent(),
        0.0,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(header.origin.x + 36.0, header.origin.y + 8.0, 360.0, 22.0),
        copy_value("panel_title"),
        16.0,
        tokens.text.primary.to_draw2d(),
    );
    let case_line = format!(
        "{}：{}",
        copy_value("label_case_prefix"),
        state.subject_case_code
    );
    push_text(
        cmds,
        Rect::new(header.origin.x + 36.0, header.origin.y + 32.0, 280.0, 16.0),
        case_line,
        12.0,
        tokens.text.secondary.to_draw2d(),
    );

    let badge_y = header.origin.y + 16.0;
    let badge_h = 26.0;
    let right_edge = header.origin.x + header.size.x - 16.0;

    let theme_w = 104.0;
    let theme_x = right_edge - theme_w;
    push_rounded_rect(
        cmds,
        Rect::new(theme_x, badge_y, theme_w, badge_h),
        6.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.strong.to_draw2d(),
        1.0,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(theme_x + 10.0, badge_y, theme_w - 20.0, badge_h),
        theme_name_zh(theme),
        11.0,
        tokens.text.primary.to_draw2d(),
    );

    let loss_w = 128.0;
    let loss_x = theme_x - 10.0 - loss_w;
    let loss_label = if state.loss_type_label_zh.trim().is_empty() {
        copy_value("label_loss_default")
    } else {
        state.loss_type_label_zh.as_str()
    };
    push_rounded_rect(
        cmds,
        Rect::new(loss_x, badge_y, loss_w, badge_h),
        6.0,
        tokens.accent.soft.to_draw2d(),
        tokens.accent.selection_border.to_draw2d(),
        1.0,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(loss_x + 10.0, badge_y, loss_w - 20.0, badge_h),
        loss_label,
        11.0,
        tokens.text.primary.to_draw2d(),
    );

    let mask_w = 128.0;
    let mask_x = loss_x - 10.0 - mask_w;
    let (mask_fill, mask_stroke, mask_label) = if state.masking_recommended {
        (
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
            copy_value("label_masking_needed"),
        )
    } else {
        (
            tokens.surface.card.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            copy_value("label_masking_standby"),
        )
    };
    push_rounded_rect(
        cmds,
        Rect::new(mask_x, badge_y, mask_w, badge_h),
        6.0,
        mask_fill,
        mask_stroke,
        1.0,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(mask_x + 10.0, badge_y, mask_w - 20.0, badge_h),
        mask_label,
        11.0,
        tokens.text.primary.to_draw2d(),
    );

    let cal_w = 112.0;
    let cal_x = mask_x - 10.0 - cal_w;
    let (cal_fill, cal_stroke, cal_label) = if state.calibration_valid {
        (
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
            copy_value("label_calibration_ok"),
        )
    } else {
        (
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
            copy_value("label_calibration_warn"),
        )
    };
    push_rounded_rect(
        cmds,
        Rect::new(cal_x, badge_y, cal_w, badge_h),
        6.0,
        cal_fill,
        cal_stroke,
        1.0,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(cal_x + 10.0, badge_y, cal_w - 20.0, badge_h),
        cal_label,
        11.0,
        tokens.text.primary.to_draw2d(),
    );
}

fn render_audiogram_card(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    state: &ClinicalAudiogramOaeViewState,
    tokens: &StudioThemeTokens,
) -> usize {
    push_rounded_rect(
        cmds,
        card,
        10.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(card.origin.x + 18.0, card.origin.y + 12.0, 220.0, 20.0),
        copy_value("tab_audiogram"),
        14.0,
        tokens.text.primary.to_draw2d(),
    );

    let right_color = tokens.status.error.to_draw2d();
    let left_color = tokens.accent.primary.to_draw2d();

    let legend_y = card.origin.y + 12.0;
    push_circle(
        cmds,
        card.origin.x + card.size.x - 246.0,
        legend_y + 10.0,
        5.0,
        tokens.surface.panel.to_draw2d(),
        right_color,
        2.0,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(card.origin.x + card.size.x - 236.0, legend_y, 72.0, 20.0),
        copy_value("label_right_ear"),
        11.0,
        tokens.text.secondary.to_draw2d(),
    );
    let lx = card.origin.x + card.size.x - 156.0;
    let ly = legend_y + 10.0;
    push_line(
        cmds,
        lx - 4.0,
        ly - 4.0,
        lx + 4.0,
        ly + 4.0,
        left_color,
        2.0,
        1.0,
    );
    push_line(
        cmds,
        lx + 4.0,
        ly - 4.0,
        lx - 4.0,
        ly + 4.0,
        left_color,
        2.0,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(lx + 10.0, legend_y, 72.0, 20.0),
        copy_value("label_left_ear"),
        11.0,
        tokens.text.secondary.to_draw2d(),
    );
    push_text(
        cmds,
        Rect::new(card.origin.x + card.size.x - 76.0, legend_y, 64.0, 20.0),
        copy_value("label_air_conduction"),
        11.0,
        tokens.text.disabled.to_draw2d(),
    );

    let plot = Rect::new(
        card.origin.x + 56.0,
        card.origin.y + 46.0,
        (card.size.x - 78.0).max(80.0),
        (card.size.y - 98.0).max(80.0),
    );
    push_rect(
        cmds,
        plot,
        tokens.lcd.background.to_draw2d(),
        tokens.border.strong.to_draw2d(),
        1.0,
        1.0,
    );

    let normal_h = hl_to_norm_y(NORMAL_HEARING_LIMIT_DB_HL) * plot.size.y;
    push_rect(
        cmds,
        Rect::new(
            plot.origin.x + 1.0,
            plot.origin.y + 1.0,
            plot.size.x - 2.0,
            normal_h,
        ),
        tokens.status.success_soft.to_draw2d(),
        transparent(),
        0.0,
        0.55,
    );
    push_text(
        cmds,
        Rect::new(plot.origin.x + 8.0, plot.origin.y + 6.0, 120.0, 16.0),
        copy_value("legend_normal_zone"),
        10.0,
        tokens.status.success.to_draw2d(),
    );

    let mut db = -10;
    while db <= 120 {
        let y = plot.origin.y + hl_to_norm_y(db as f32) * plot.size.y;
        let is_major = db == 0 || db == 20 || db == 60 || db == 100;
        let line_color = if is_major {
            tokens.timeline.grid_bar.to_draw2d()
        } else {
            tokens.timeline.grid_beat.to_draw2d()
        };
        push_line(
            cmds,
            plot.origin.x,
            y,
            plot.origin.x + plot.size.x,
            y,
            line_color,
            if is_major { 1.2 } else { 0.8 },
            if is_major { 0.85 } else { 0.5 },
        );
        if db % 20 == 0 || db == -10 || db == 120 {
            push_text(
                cmds,
                Rect::new(plot.origin.x - 42.0, y - 8.0, 36.0, 16.0),
                format!("{db}"),
                10.0,
                tokens.text.secondary.to_draw2d(),
            );
        }
        db += 10;
    }

    for freq in STANDARD_FREQS_HZ {
        let x = plot.origin.x + freq_to_norm_x(freq) * plot.size.x;
        push_line(
            cmds,
            x,
            plot.origin.y,
            x,
            plot.origin.y + plot.size.y,
            tokens.timeline.grid_beat.to_draw2d(),
            0.9,
            0.65,
        );
        push_text(
            cmds,
            Rect::new(x - 18.0, plot.origin.y + plot.size.y + 6.0, 36.0, 16.0),
            format!("{freq}"),
            10.0,
            tokens.text.secondary.to_draw2d(),
        );
    }

    push_text(
        cmds,
        Rect::new(
            plot.origin.x + plot.size.x * 0.5 - 64.0,
            plot.origin.y + plot.size.y + 24.0,
            128.0,
            16.0,
        ),
        copy_value("axis_freq_title"),
        11.0,
        tokens.text.secondary.to_draw2d(),
    );
    push_text(
        cmds,
        Rect::new(
            card.origin.x + 12.0,
            card.origin.y + card.size.y - 26.0,
            140.0,
            16.0,
        ),
        copy_value("axis_hl_title"),
        11.0,
        tokens.text.disabled.to_draw2d(),
    );

    if state.points.is_empty() {
        let empty_box = Rect::new(
            plot.origin.x + plot.size.x * 0.5 - 140.0,
            plot.origin.y + plot.size.y * 0.5 - 24.0,
            280.0,
            48.0,
        );
        push_rounded_rect(
            cmds,
            empty_box,
            8.0,
            tokens.surface.card.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
            0.95,
        );
        push_text(
            cmds,
            Rect::new(
                empty_box.origin.x + 20.0,
                empty_box.origin.y + 12.0,
                240.0,
                24.0,
            ),
            copy_value("empty_audiogram"),
            13.0,
            tokens.text.secondary.to_draw2d(),
        );
        return 0;
    }

    let right_air_line = collect_sorted_series(&state.points, false, false, plot);
    let left_air_line = collect_sorted_series(&state.points, true, false, plot);
    let right_bone_line = collect_sorted_series(&state.points, false, true, plot);
    let left_bone_line = collect_sorted_series(&state.points, true, true, plot);

    push_polyline(cmds, right_air_line, right_color, 2.2, false, 0.95);
    push_polyline(cmds, left_air_line, left_color, 2.2, false, 0.95);
    push_polyline(cmds, right_bone_line, right_color, 1.4, false, 0.65);
    push_polyline(cmds, left_bone_line, left_color, 1.4, false, 0.65);

    let bg_fill = tokens.lcd.background.to_draw2d();
    let mut rendered = 0_usize;
    for sym in state.points.iter().take(MAX_RENDERED_SYMBOLS) {
        let cx = plot.origin.x + freq_to_norm_x(sym.freq_hz) * plot.size.x;
        let cy = plot.origin.y + hl_to_norm_y(sym.threshold_db_hl) * plot.size.y;
        let color = if sym.is_left_ear {
            left_color
        } else {
            right_color
        };
        draw_audiogram_symbol(cmds, sym, cx, cy, color, bg_fill);
        rendered += 1;
    }
    rendered
}

fn render_dpgram_card(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    state: &ClinicalAudiogramOaeViewState,
    tokens: &StudioThemeTokens,
) -> usize {
    push_rounded_rect(
        cmds,
        card,
        10.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(card.origin.x + 18.0, card.origin.y + 12.0, 220.0, 20.0),
        copy_value("tab_dpgram"),
        14.0,
        tokens.text.primary.to_draw2d(),
    );

    let plot = Rect::new(
        card.origin.x + 52.0,
        card.origin.y + 46.0,
        (card.size.x - 74.0).max(80.0),
        (card.size.y - 98.0).max(80.0),
    );
    push_rect(
        cmds,
        plot,
        tokens.lcd.background.to_draw2d(),
        tokens.border.strong.to_draw2d(),
        1.0,
        1.0,
    );

    let ticks = [-6, 0, 6, 12, 18, 24, 30];
    for val in ticks {
        let y = plot.origin.y + snr_to_norm_y(val as f32) * plot.size.y;
        push_line(
            cmds,
            plot.origin.x,
            y,
            plot.origin.x + plot.size.x,
            y,
            tokens.timeline.grid_beat.to_draw2d(),
            0.8,
            0.55,
        );
        push_text(
            cmds,
            Rect::new(plot.origin.x - 38.0, y - 8.0, 32.0, 16.0),
            format!("{val}"),
            10.0,
            tokens.text.secondary.to_draw2d(),
        );
    }

    let pass_y = plot.origin.y + snr_to_norm_y(DPOAE_PASS_SNR_DB) * plot.size.y;
    push_line(
        cmds,
        plot.origin.x,
        pass_y,
        plot.origin.x + plot.size.x,
        pass_y,
        tokens.status.success.to_draw2d(),
        1.8,
        0.95,
    );
    push_text(
        cmds,
        Rect::new(plot.origin.x + 8.0, pass_y - 17.0, 120.0, 15.0),
        copy_value("legend_dp_pass"),
        10.0,
        tokens.status.success.to_draw2d(),
    );

    let border_y = plot.origin.y + snr_to_norm_y(DPOAE_BORDERLINE_SNR_DB) * plot.size.y;
    push_line(
        cmds,
        plot.origin.x,
        border_y,
        plot.origin.x + plot.size.x,
        border_y,
        tokens.status.warning.to_draw2d(),
        1.4,
        0.9,
    );
    push_text(
        cmds,
        Rect::new(plot.origin.x + 8.0, border_y + 3.0, 120.0, 15.0),
        copy_value("legend_dp_borderline"),
        10.0,
        tokens.status.warning.to_draw2d(),
    );

    for freq in [500_u32, 1000, 2000, 4000, 8000] {
        let x = plot.origin.x + freq_to_norm_x(freq) * plot.size.x;
        push_line(
            cmds,
            x,
            plot.origin.y,
            x,
            plot.origin.y + plot.size.y,
            tokens.timeline.grid_beat.to_draw2d(),
            0.8,
            0.55,
        );
        push_text(
            cmds,
            Rect::new(x - 18.0, plot.origin.y + plot.size.y + 6.0, 36.0, 16.0),
            format!("{freq}"),
            10.0,
            tokens.text.secondary.to_draw2d(),
        );
    }

    push_text(
        cmds,
        Rect::new(
            plot.origin.x + plot.size.x * 0.5 - 64.0,
            plot.origin.y + plot.size.y + 24.0,
            128.0,
            16.0,
        ),
        copy_value("axis_freq_title"),
        11.0,
        tokens.text.secondary.to_draw2d(),
    );
    push_text(
        cmds,
        Rect::new(
            card.origin.x + 12.0,
            card.origin.y + card.size.y - 26.0,
            140.0,
            16.0,
        ),
        copy_value("axis_snr_title"),
        11.0,
        tokens.text.disabled.to_draw2d(),
    );

    if state.oae_snr_points_db.is_empty() {
        let empty_box = Rect::new(
            plot.origin.x + plot.size.x * 0.5 - 124.0,
            plot.origin.y + plot.size.y * 0.5 - 24.0,
            248.0,
            48.0,
        );
        push_rounded_rect(
            cmds,
            empty_box,
            8.0,
            tokens.surface.card.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
            0.95,
        );
        push_text(
            cmds,
            Rect::new(
                empty_box.origin.x + 16.0,
                empty_box.origin.y + 12.0,
                216.0,
                24.0,
            ),
            copy_value("empty_dpgram"),
            12.0,
            tokens.text.secondary.to_draw2d(),
        );
        return 0;
    }

    let mut sorted = state.oae_snr_points_db.clone();
    sorted.sort_by_key(|(freq, _)| *freq);
    let truncated: Vec<(u32, f32)> = sorted.into_iter().take(MAX_RENDERED_OAE_POINTS).collect();

    let curve_pts: Vec<Vec2> = truncated
        .iter()
        .map(|(freq, snr)| {
            Vec2::new(
                plot.origin.x + freq_to_norm_x(*freq) * plot.size.x,
                plot.origin.y + snr_to_norm_y(*snr) * plot.size.y,
            )
        })
        .collect();
    push_polyline(
        cmds,
        curve_pts,
        tokens.accent.primary.to_draw2d(),
        2.0,
        false,
        0.9,
    );

    let zero_y = plot.origin.y + snr_to_norm_y(0.0) * plot.size.y;
    for (freq, snr) in &truncated {
        let x = plot.origin.x + freq_to_norm_x(*freq) * plot.size.x;
        let y = plot.origin.y + snr_to_norm_y(*snr) * plot.size.y;
        let dot_color = if *snr >= DPOAE_PASS_SNR_DB {
            tokens.status.success.to_draw2d()
        } else if *snr >= DPOAE_BORDERLINE_SNR_DB {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.status.error.to_draw2d()
        };
        push_line(cmds, x, zero_y, x, y, dot_color, 3.0, 0.45);
        push_circle(
            cmds,
            x,
            y,
            5.0,
            dot_color,
            tokens.lcd.background.to_draw2d(),
            1.2,
            1.0,
        );
    }

    truncated.len()
}

fn render_footer(
    cmds: &mut Vec<Draw2dCommand>,
    footer: Rect,
    points_rendered: usize,
    oae_rendered: usize,
    tokens: &StudioThemeTokens,
    theme: DawThemeId,
) {
    push_rounded_rect(
        cmds,
        footer,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
        1.0,
    );
    let summary = format!(
        "{}：{}    {}：{}    {}：{}",
        copy_value("footer_points_label"),
        points_rendered,
        copy_value("footer_oae_label"),
        oae_rendered,
        copy_value("footer_theme_label"),
        theme_name_zh(theme)
    );
    push_text(
        cmds,
        Rect::new(
            footer.origin.x + 16.0,
            footer.origin.y + 8.0,
            footer.size.x - 32.0,
            20.0,
        ),
        summary,
        12.0,
        tokens.text.secondary.to_draw2d(),
    );
}

pub fn render_clinical_audiogram_oae_view(
    state: &ClinicalAudiogramOaeViewState,
    viewport: AudiogramViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, AudiogramRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let w = viewport.width.max(640.0);
    let h = viewport.height.max(420.0);
    let pad = 16.0_f32;
    let gap = 14.0_f32;
    let header_h = 58.0_f32;
    let footer_h = 36.0_f32;

    let mut cmds = Vec::with_capacity(256);
    push_rect(
        &mut cmds,
        Rect::new(0.0, 0.0, w, h),
        tokens.surface.canvas.to_draw2d(),
        transparent(),
        0.0,
        1.0,
    );

    let header = Rect::new(pad, pad, w - pad * 2.0, header_h);
    render_header(&mut cmds, header, state, tokens, theme);

    let body_y = pad + header_h + gap;
    let body_h = (h - body_y - pad - footer_h - gap).max(200.0);
    let left_w = ((w - pad * 2.0 - gap) * 0.58).floor();
    let right_w = w - pad * 2.0 - gap - left_w;

    let audiogram_card = Rect::new(pad, body_y, left_w, body_h);
    let dpgram_card = Rect::new(pad + left_w + gap, body_y, right_w, body_h);

    let points_rendered = render_audiogram_card(&mut cmds, audiogram_card, state, tokens);
    let oae_rendered = render_dpgram_card(&mut cmds, dpgram_card, state, tokens);

    let footer = Rect::new(pad, h - pad - footer_h, w - pad * 2.0, footer_h);
    render_footer(
        &mut cmds,
        footer,
        points_rendered,
        oae_rendered,
        tokens,
        theme,
    );

    let total_commands = cmds.len();
    let stats = AudiogramRenderStats {
        total_commands,
        points_rendered,
        within_budget: total_commands <= CLINICAL_AUDIOGRAM_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
