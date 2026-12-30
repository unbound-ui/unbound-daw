use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::surround_matrix_ui::copy::{
    COPY_BINAURAL_SECTION_TITLE, COPY_DOWNMIX_TO_20, COPY_DOWNMIX_TO_51, COPY_EXT_OFF_BADGE,
    COPY_EXT_ON_BADGE, COPY_LCD_EXT_LABEL, COPY_LCD_ILD_LABEL, COPY_LCD_ITD_LABEL,
    COPY_MODE_BINAURAL, COPY_MODE_DOWNMIX, COPY_PHASE_METER_TITLE, COPY_PINNA_CONCHA_TAG,
    COPY_PINNA_CURVE_TITLE, COPY_PINNA_NOTCH_N1_TAG, COPY_PINNA_NOTCH_N2_TAG, format_ext_ratio,
    format_ild_db, format_itd_us, format_phase_correlation, phase_status_label_zh,
};
use crate::views::surround_matrix_ui::state::{
    DownmixTargetMode, MonitorOutputMode, SurroundMatrixAction, SurroundMatrixState,
};
use crate::views::surround_matrix_ui::theme_bridge::SurroundMatrixColors;

const CURVE_SEGMENTS: usize = 24;
const FREQ_MIN_HZ: f32 = 200.0;
const FREQ_MAX_HZ: f32 = 16_000.0;
const DB_MIN: f32 = -15.0;
const DB_MAX: f32 = 9.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralPanelLayoutMetrics {
    pub width: f32,
    pub height: f32,
    pub mode_pills: [Rect; 2],
    pub downmix_pills: [Rect; 2],
    pub ext_pill: Rect,
    pub lcd_cards: [Rect; 3],
    pub curve_card: Rect,
    pub phase_card: Rect,
}

impl BinauralPanelLayoutMetrics {
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        let w = width.max(400.0);
        let h = height.max(320.0);

        let pill_y = 34.0;
        let pill_h = 24.0;
        let mode_w = ((w - 44.0) * 0.21).clamp(76.0, 98.0);
        let dm_w = ((w - 44.0) * 0.175).clamp(64.0, 82.0);
        let mode_pills = [
            Rect::new(12.0, pill_y, mode_w, pill_h),
            Rect::new(18.0 + mode_w, pill_y, mode_w, pill_h),
        ];
        let dm_start = 28.0 + 2.0 * mode_w;
        let downmix_pills = [
            Rect::new(dm_start, pill_y, dm_w, pill_h),
            Rect::new(dm_start + dm_w + 5.0, pill_y, dm_w, pill_h),
        ];
        let ext_x = dm_start + 2.0 * dm_w + 13.0;
        let ext_w = (w - ext_x - 12.0).max(70.0);
        let ext_pill = Rect::new(ext_x, pill_y, ext_w, pill_h);

        let lcd_y = 66.0;
        let lcd_h = 52.0;
        let lcd_gap = 8.0;
        let lcd_w = (w - 24.0 - 2.0 * lcd_gap) / 3.0;
        let lcd_cards = [
            Rect::new(12.0, lcd_y, lcd_w, lcd_h),
            Rect::new(12.0 + lcd_w + lcd_gap, lcd_y, lcd_w, lcd_h),
            Rect::new(12.0 + 2.0 * (lcd_w + lcd_gap), lcd_y, lcd_w, lcd_h),
        ];

        let phase_h = 74.0;
        let phase_y = h - phase_h - 10.0;
        let phase_card = Rect::new(12.0, phase_y, w - 24.0, phase_h);

        let curve_y = lcd_y + lcd_h + 8.0;
        let curve_h = (phase_y - curve_y - 8.0).max(120.0);
        let curve_card = Rect::new(12.0, curve_y, w - 24.0, curve_h);

        Self {
            width: w,
            height: h,
            mode_pills,
            downmix_pills,
            ext_pill,
            lcd_cards,
            curve_card,
            phase_card,
        }
    }
}

fn contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

fn freq_to_x(freq_hz: f32, plot_x: f32, plot_w: f32) -> f32 {
    let min_ln = FREQ_MIN_HZ.ln();
    let max_ln = FREQ_MAX_HZ.ln();
    let t = ((freq_hz.clamp(FREQ_MIN_HZ, FREQ_MAX_HZ).ln() - min_ln) / (max_ln - min_ln))
        .clamp(0.0, 1.0);
    plot_x + t * plot_w
}

fn db_to_y(db: f32, plot_y: f32, plot_h: f32) -> f32 {
    let t = ((db.clamp(DB_MIN, DB_MAX) - DB_MIN) / (DB_MAX - DB_MIN)).clamp(0.0, 1.0);
    plot_y + (1.0 - t) * plot_h
}

#[must_use]
pub fn build_binaural_panel_draw_commands(
    state: &SurroundMatrixState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = BinauralPanelLayoutMetrics::new(width, height);
    let colors = SurroundMatrixColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(200);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [8.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.card_bg),
        stroke: SurroundMatrixColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, 10.0, 240.0, 18.0),
        COPY_BINAURAL_SECTION_TITLE,
        13.0,
        SurroundMatrixColors::draw2d(colors.text_primary),
    ));

    let mode_labels = [COPY_MODE_BINAURAL, COPY_MODE_DOWNMIX];
    for (idx, mode) in MonitorOutputMode::ALL.iter().enumerate() {
        let rect = metrics.mode_pills[idx];
        let active = state.binaural.monitor_mode == *mode;
        let fill = if active {
            if *mode == MonitorOutputMode::BinauralHrtf {
                colors.accent_primary
            } else {
                colors.compare_accent
            }
        } else {
            colors.overlay_bg
        };
        let fg = if active {
            colors.text_on_accent
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: SurroundMatrixColors::draw2d(fill),
            stroke: SurroundMatrixColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 5.0,
                rect.size.x - 12.0,
                14.0,
            ),
            mode_labels[idx],
            10.0,
            SurroundMatrixColors::draw2d(fg),
        ));
    }

    let dm_labels = [COPY_DOWNMIX_TO_20, COPY_DOWNMIX_TO_51];
    for (idx, target) in DownmixTargetMode::ALL.iter().enumerate() {
        let rect = metrics.downmix_pills[idx];
        let active = state.binaural.downmix_target == *target;
        let fill = if active {
            colors.accent_selection_fill
        } else {
            colors.overlay_bg
        };
        let stroke = if active {
            colors.accent_selection_border
        } else {
            colors.control_border
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: SurroundMatrixColors::draw2d(fill),
            stroke: SurroundMatrixColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 5.0,
                rect.size.x - 10.0,
                14.0,
            ),
            dm_labels[idx],
            9.5,
            SurroundMatrixColors::draw2d(colors.text_primary),
        ));
    }

    let (ext_bg, ext_fg, ext_text) = if state.binaural.externalization_enabled {
        (
            colors.status_success_soft,
            colors.text_primary,
            COPY_EXT_ON_BADGE,
        )
    } else {
        (colors.overlay_bg, colors.text_secondary, COPY_EXT_OFF_BADGE)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.ext_pill,
        radii: [6.0; 4],
        fill: SurroundMatrixColors::draw2d(ext_bg),
        stroke: SurroundMatrixColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.ext_pill.origin.x + 6.0,
            metrics.ext_pill.origin.y + 5.0,
            metrics.ext_pill.size.x - 10.0,
            14.0,
        ),
        ext_text,
        9.5,
        SurroundMatrixColors::draw2d(ext_fg),
    ));

    let itd_us = state.binaural.woodworth_itd_us();
    let ild_db = state.binaural.brown_duda_ild_db(4000.0);
    let lcd_items = [
        (COPY_LCD_ITD_LABEL, format_itd_us(itd_us)),
        (COPY_LCD_ILD_LABEL, format_ild_db(ild_db)),
        (
            COPY_LCD_EXT_LABEL,
            format_ext_ratio(
                state.binaural.externalization_wetness,
                state.binaural.wall_absorption,
            ),
        ),
    ];
    for (idx, (label, value)) in lcd_items.iter().enumerate() {
        let rect = metrics.lcd_cards[idx];
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: SurroundMatrixColors::draw2d(colors.lcd_bg),
            stroke: SurroundMatrixColors::draw2d(colors.lcd_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 7.0,
                rect.size.x - 14.0,
                14.0,
            ),
            *label,
            9.5,
            SurroundMatrixColors::draw2d(colors.lcd_label),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 26.0,
                rect.size.x - 14.0,
                18.0,
            ),
            value.clone(),
            12.5,
            SurroundMatrixColors::draw2d(colors.lcd_digits),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.curve_card,
        radii: [7.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.canvas_bg),
        stroke: SurroundMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.curve_card.origin.x + 10.0,
            metrics.curve_card.origin.y + 8.0,
            160.0,
            14.0,
        ),
        COPY_PINNA_CURVE_TITLE,
        10.5,
        SurroundMatrixColors::draw2d(colors.text_secondary),
    ));

    let legend_x = metrics.curve_card.origin.x + metrics.curve_card.size.x - 110.0;
    let legend_y = metrics.curve_card.origin.y + 10.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(legend_x, legend_y + 2.0, 10.0, 6.0),
        radii: [2.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.curve_left),
        stroke: colors.transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x + 14.0, legend_y - 1.0, 32.0, 12.0),
        "左耳",
        9.0,
        SurroundMatrixColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(legend_x + 52.0, legend_y + 2.0, 10.0, 6.0),
        radii: [2.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.curve_right),
        stroke: colors.transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x + 66.0, legend_y - 1.0, 32.0, 12.0),
        "右耳",
        9.0,
        SurroundMatrixColors::draw2d(colors.text_secondary),
    ));

    let plot_x = metrics.curve_card.origin.x + 34.0;
    let plot_y = metrics.curve_card.origin.y + 28.0;
    let plot_w = (metrics.curve_card.size.x - 46.0).max(200.0);
    let plot_h = (metrics.curve_card.size.y - 52.0).max(76.0);

    for db_tick in [6.0_f32, 0.0, -6.0, -12.0] {
        let y = db_to_y(db_tick, plot_y, plot_h);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_x, y),
            end: Vec2::new(plot_x + plot_w, y),
            color: SurroundMatrixColors::draw2d(if db_tick.abs() < 0.1 {
                colors.border_strong
            } else {
                colors.border_subtle
            }),
            width: if db_tick.abs() < 0.1 { 1.2 } else { 0.8 },
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(metrics.curve_card.origin.x + 4.0, y - 6.0, 28.0, 12.0),
            format!("{db_tick:+.0}"),
            8.5,
            SurroundMatrixColors::draw2d(colors.meter_scale_text),
        ));
    }

    let freq_ticks: [(f32, &str); 7] = [
        (200.0, "200"),
        (500.0, "500"),
        (1000.0, "1k"),
        (2000.0, "2k"),
        (4000.0, "4k"),
        (8000.0, "8k"),
        (16000.0, "16k"),
    ];
    for (freq, label) in freq_ticks {
        let x = freq_to_x(freq, plot_x, plot_w);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot_y),
            end: Vec2::new(x, plot_y + plot_h),
            color: SurroundMatrixColors::draw2d(colors.border_subtle),
            width: 0.8,
            opacity: 0.65,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x - 10.0, plot_y + plot_h + 4.0, 26.0, 12.0),
            label,
            8.5,
            SurroundMatrixColors::draw2d(colors.meter_scale_text),
        ));
    }

    let min_ln = FREQ_MIN_HZ.ln();
    let max_ln = FREQ_MAX_HZ.ln();
    for is_left in [true, false] {
        let color = if is_left {
            colors.curve_left
        } else {
            colors.curve_right
        };
        let mut prev = None;
        for step in 0..=CURVE_SEGMENTS {
            let t = step as f32 / CURVE_SEGMENTS as f32;
            let freq = (min_ln + t * (max_ln - min_ln)).exp();
            let db = state.binaural.pinna_response_db(freq, is_left);
            let pt = Vec2::new(freq_to_x(freq, plot_x, plot_w), db_to_y(db, plot_y, plot_h));
            if let Some(p0) = prev {
                cmds.push(Draw2dCommand::Line {
                    start: p0,
                    end: pt,
                    color: SurroundMatrixColors::draw2d(color),
                    width: if is_left { 2.0 } else { 1.6 },
                    opacity: if is_left { 0.95 } else { 0.82 },
                });
            }
            prev = Some(pt);
        }
    }

    let n1_hz = state.binaural.pinna_notch_n1_hz();
    let markers: [(f32, &str, f32); 3] = [
        (4000.0, COPY_PINNA_CONCHA_TAG, plot_y + 4.0),
        (n1_hz, COPY_PINNA_NOTCH_N1_TAG, plot_y + plot_h - 18.0),
        (8500.0, COPY_PINNA_NOTCH_N2_TAG, plot_y + 18.0),
    ];
    for (freq, label, ly) in markers {
        let mx = freq_to_x(freq, plot_x, plot_w);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(mx, plot_y),
            end: Vec2::new(mx, plot_y + plot_h),
            color: SurroundMatrixColors::draw2d(colors.accent_primary),
            width: 1.0,
            opacity: 0.55,
        });
        let lx = (mx - 24.0).clamp(plot_x + 2.0, plot_x + plot_w - 58.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(lx, ly, 58.0, 12.0),
            label,
            8.5,
            SurroundMatrixColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.phase_card,
        radii: [7.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.canvas_bg),
        stroke: SurroundMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.phase_card.origin.x + 10.0,
            metrics.phase_card.origin.y + 8.0,
            150.0,
            14.0,
        ),
        COPY_PHASE_METER_TITLE,
        10.5,
        SurroundMatrixColors::draw2d(colors.text_secondary),
    ));

    let corr = state.binaural.phase_correlation.clamp(-1.0, 1.0);
    let phase_status = phase_status_label_zh(corr);
    let (status_bg, bar_color) = if corr < 0.0 {
        (colors.status_error_soft, colors.status_error)
    } else if corr < 0.35 {
        (colors.status_warning_soft, colors.status_warning)
    } else {
        (colors.status_success_soft, colors.meter_green)
    };
    let status_pill = Rect::new(
        metrics.phase_card.origin.x + metrics.phase_card.size.x - 144.0,
        metrics.phase_card.origin.y + 6.0,
        74.0,
        20.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: status_pill,
        radii: [4.0; 4],
        fill: SurroundMatrixColors::draw2d(status_bg),
        stroke: colors.transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            status_pill.origin.x + 8.0,
            status_pill.origin.y + 3.0,
            60.0,
            14.0,
        ),
        phase_status,
        9.5,
        SurroundMatrixColors::draw2d(colors.text_primary),
    ));

    let corr_lcd = Rect::new(
        metrics.phase_card.origin.x + metrics.phase_card.size.x - 64.0,
        metrics.phase_card.origin.y + 6.0,
        54.0,
        20.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: corr_lcd,
        radii: [4.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.lcd_bg),
        stroke: SurroundMatrixColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(corr_lcd.origin.x + 7.0, corr_lcd.origin.y + 3.0, 42.0, 14.0),
        format_phase_correlation(corr),
        10.0,
        SurroundMatrixColors::draw2d(colors.lcd_digits),
    ));

    let track_x = metrics.phase_card.origin.x + 12.0;
    let track_y = metrics.phase_card.origin.y + 34.0;
    let track_w = metrics.phase_card.size.x - 24.0;
    let track_h = 16.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track_x, track_y, track_w, track_h),
        radii: [4.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.meter_track),
        stroke: SurroundMatrixColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mid_x = track_x + track_w * 0.5;
    let val_x = track_x + ((corr + 1.0) * 0.5) * track_w;
    let bar_left = mid_x.min(val_x);
    let bar_w = (val_x - mid_x).abs().max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_left, track_y + 2.0, bar_w, track_h - 4.0),
        radii: [3.0; 4],
        fill: SurroundMatrixColors::draw2d(bar_color),
        stroke: colors.transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(mid_x, track_y - 2.0),
        end: Vec2::new(mid_x, track_y + track_h + 2.0),
        color: SurroundMatrixColors::draw2d(colors.border_strong),
        width: 1.4,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(val_x - 2.5, track_y - 2.0, 5.0, track_h + 4.0),
        radii: [2.5; 4],
        fill: SurroundMatrixColors::draw2d(colors.meter_peak_hold),
        stroke: colors.transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    for (frac, label) in [(0.0_f32, "-1.0"), (0.5, "0.0"), (1.0, "+1.0")] {
        let tx = (track_x + frac * track_w - 10.0).clamp(track_x, track_x + track_w - 28.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(tx, track_y + track_h + 4.0, 32.0, 12.0),
            label,
            8.5,
            SurroundMatrixColors::draw2d(colors.meter_scale_text),
        ));
    }

    cmds
}

#[must_use]
pub fn hit_test_binaural_panel(
    width: f32,
    height: f32,
    local_x: f32,
    local_y: f32,
) -> Option<SurroundMatrixAction> {
    let metrics = BinauralPanelLayoutMetrics::new(width, height);
    for (idx, mode) in MonitorOutputMode::ALL.iter().enumerate() {
        if contains(metrics.mode_pills[idx], local_x, local_y) {
            return Some(SurroundMatrixAction::SetMonitorMode(*mode));
        }
    }
    for (idx, target) in DownmixTargetMode::ALL.iter().enumerate() {
        if contains(metrics.downmix_pills[idx], local_x, local_y) {
            return Some(SurroundMatrixAction::SetDownmixTarget(*target));
        }
    }
    if contains(metrics.ext_pill, local_x, local_y) {
        return Some(SurroundMatrixAction::ToggleExternalization);
    }
    None
}
