use unbound_daw_core::sidechain_routing::SidechainFilterSpec;
use unbound_daw_dsp::sidechain_bus::{
    DuckingTelemetryFrame, DuckingTelemetryRing, TELEMETRY_RING_CAPACITY,
    evaluate_sidechain_filter_magnitude_db,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::tracks::is_dark_theme;

pub const MAX_FILTER_CURVE_DRAW_COMMANDS: usize = 128;
pub const MAX_DUCKING_SCOPE_DRAW_COMMANDS: usize = 256;

const FILTER_MIN_HZ: f64 = 20.0;
const FILTER_MAX_HZ: f64 = 20_000.0;
const FILTER_MIN_DB: f64 = -36.0;
const FILTER_MAX_DB: f64 = 12.0;
const SCOPE_MAX_GR_DB: f32 = 24.0;
const SCOPE_FLOOR_DB: f32 = -60.0;

pub fn build_sidechain_filter_curve_commands(
    spec: SidechainFilterSpec,
    sample_rate_hz: f64,
    theme: ThemeKind,
    size: Vec2,
) -> Vec<Draw2dCommand> {
    let w = if size.x.is_finite() {
        size.x.max(180.0)
    } else {
        360.0
    };
    let h = if size.y.is_finite() {
        size.y.max(88.0)
    } else {
        118.0
    };
    let dark = is_dark_theme(theme);

    let bg = if dark {
        Draw2dColor::Rgba([16, 20, 29, 255])
    } else {
        Draw2dColor::Rgba([246, 248, 252, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([46, 56, 74, 255])
    } else {
        Draw2dColor::Rgba([206, 214, 226, 255])
    };
    let grid = if dark {
        Draw2dColor::Rgba([38, 46, 62, 255])
    } else {
        Draw2dColor::Rgba([220, 226, 236, 255])
    };
    let text_color = if dark {
        Draw2dColor::Rgba([176, 188, 208, 255])
    } else {
        Draw2dColor::Rgba([76, 88, 108, 255])
    };
    let curve_color = if dark {
        Draw2dColor::Rgba([56, 189, 248, 245])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 245])
    };
    let cutoff_color = if dark {
        Draw2dColor::Rgba([251, 146, 60, 240])
    } else {
        Draw2dColor::Rgba([220, 68, 18, 240])
    };

    let pad_l = 34.0_f32;
    let pad_r = 10.0_f32;
    let pad_t = 10.0_f32;
    let pad_b = 18.0_f32;
    let plot_w = (w - pad_l - pad_r).max(40.0);
    let plot_h = (h - pad_t - pad_b).max(36.0);

    let mut cmds = Vec::with_capacity(32);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for db_tick in [0.0_f64, -12.0, -24.0, -36.0] {
        let norm = ((db_tick - FILTER_MIN_DB) / (FILTER_MAX_DB - FILTER_MIN_DB)).clamp(0.0, 1.0);
        let y = pad_t + (1.0 - norm as f32) * plot_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(pad_l, y),
            end: Vec2::new(pad_l + plot_w, y),
            color: grid,
            width: if db_tick == 0.0 { 1.2 } else { 0.9 },
            opacity: if db_tick == 0.0 { 0.9 } else { 0.65 },
        });
        cmds.push(
            Draw2dCommand::text(
                Rect::new(3.0, (y - 6.0).max(1.0), 28.0, 12.0),
                format!("{db_tick:.0}"),
                9.0,
                text_color,
            )
            .with_opacity(0.85),
        );
    }

    let log_min = FILTER_MIN_HZ.ln();
    let log_span = FILTER_MAX_HZ.ln() - log_min;
    for (freq, label) in [
        (50.0_f64, "50"),
        (120.0, "120"),
        (500.0, "500"),
        (2_000.0, "2k"),
        (8_000.0, "8k"),
    ] {
        let frac = ((freq.ln() - log_min) / log_span).clamp(0.0, 1.0) as f32;
        let x = pad_l + frac * plot_w;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, pad_t),
            end: Vec2::new(x, pad_t + plot_h),
            color: grid,
            width: 0.9,
            opacity: 0.55,
        });
        cmds.push(
            Draw2dCommand::text(
                Rect::new((x - 10.0).max(pad_l), pad_t + plot_h + 2.0, 24.0, 12.0),
                label.to_string(),
                9.0,
                text_color,
            )
            .with_opacity(0.82),
        );
    }

    let sample_points = 48usize;
    let mut curve_pts = Vec::with_capacity(sample_points);
    for i in 0..sample_points {
        let frac = i as f64 / (sample_points - 1) as f64;
        let freq = (log_min + frac * log_span).exp();
        let db = evaluate_sidechain_filter_magnitude_db(spec, freq, sample_rate_hz)
            .clamp(FILTER_MIN_DB, FILTER_MAX_DB);
        let y_norm = ((db - FILTER_MIN_DB) / (FILTER_MAX_DB - FILTER_MIN_DB)).clamp(0.0, 1.0);
        let x = pad_l + frac as f32 * plot_w;
        let y = pad_t + (1.0 - y_norm as f32) * plot_h;
        curve_pts.push(Vec2::new(x, y));
    }

    cmds.push(Draw2dCommand::Polyline {
        points: curve_pts,
        color: curve_color,
        width: 2.0,
        closed: false,
        opacity: 0.96,
    });

    let cutoff_frac = ((spec.cutoff_hz.clamp(FILTER_MIN_HZ, FILTER_MAX_HZ).ln() - log_min)
        / log_span)
        .clamp(0.0, 1.0) as f32;
    let cutoff_x = pad_l + cutoff_frac * plot_w;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cutoff_x, pad_t),
        end: Vec2::new(cutoff_x, pad_t + plot_h),
        color: cutoff_color,
        width: 1.4,
        opacity: 0.9,
    });

    debug_assert!(cmds.len() <= MAX_FILTER_CURVE_DRAW_COMMANDS);
    cmds
}

pub fn build_ducking_scope_commands(
    ring: &DuckingTelemetryRing,
    theme: ThemeKind,
    size: Vec2,
) -> Vec<Draw2dCommand> {
    let w = if size.x.is_finite() {
        size.x.max(180.0)
    } else {
        360.0
    };
    let h = if size.y.is_finite() {
        size.y.max(96.0)
    } else {
        140.0
    };
    let dark = is_dark_theme(theme);

    let bg = if dark {
        Draw2dColor::Rgba([16, 20, 29, 255])
    } else {
        Draw2dColor::Rgba([246, 248, 252, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([46, 56, 74, 255])
    } else {
        Draw2dColor::Rgba([206, 214, 226, 255])
    };
    let grid = if dark {
        Draw2dColor::Rgba([38, 46, 62, 255])
    } else {
        Draw2dColor::Rgba([220, 226, 236, 255])
    };
    let text_color = if dark {
        Draw2dColor::Rgba([176, 188, 208, 255])
    } else {
        Draw2dColor::Rgba([76, 88, 108, 255])
    };
    let key_color = if dark {
        Draw2dColor::Rgba([52, 211, 153, 220])
    } else {
        Draw2dColor::Rgba([5, 150, 105, 220])
    };
    let main_color = if dark {
        Draw2dColor::Rgba([148, 163, 184, 205])
    } else {
        Draw2dColor::Rgba([100, 116, 139, 205])
    };
    let gr_fill = if dark {
        Draw2dColor::Rgba([249, 115, 22, 112])
    } else {
        Draw2dColor::Rgba([234, 88, 12, 92])
    };
    let gr_stroke = if dark {
        Draw2dColor::Rgba([251, 146, 60, 245])
    } else {
        Draw2dColor::Rgba([220, 68, 18, 245])
    };

    let pad_l = 36.0_f32;
    let pad_r = 10.0_f32;
    let pad_t = 12.0_f32;
    let pad_b = 14.0_f32;
    let plot_w = (w - pad_l - pad_r).max(40.0);
    let plot_h = (h - pad_t - pad_b).max(40.0);

    let mut cmds = Vec::with_capacity(96);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for tick_db in [0.0_f32, 6.0, 12.0, 18.0, 24.0] {
        let frac = (tick_db / SCOPE_MAX_GR_DB).clamp(0.0, 1.0);
        let y = pad_t + frac * plot_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(pad_l, y),
            end: Vec2::new(pad_l + plot_w, y),
            color: grid,
            width: if tick_db == 0.0 { 1.2 } else { 0.9 },
            opacity: if tick_db == 0.0 { 0.9 } else { 0.65 },
        });
        let label = if tick_db == 0.0 {
            "0 dB".to_string()
        } else {
            format!("-{tick_db:.0}")
        };
        cmds.push(
            Draw2dCommand::text(
                Rect::new(4.0, (y - 6.0).max(2.0), 30.0, 12.0),
                label,
                9.5,
                text_color,
            )
            .with_opacity(0.85),
        );
    }

    let mut buf = [DuckingTelemetryFrame::default(); TELEMETRY_RING_CAPACITY];
    let total = ring.copy_ordered_into(&mut buf);
    let max_bars = 96usize;
    let stride = (total / max_bars).max(1);
    let sampled_count = if total > 0 { total.div_ceil(stride) } else { 0 };

    if sampled_count >= 2 {
        let step_x = plot_w / (sampled_count - 1) as f32;
        let bar_w = step_x.max(1.5);
        let mut key_pts = Vec::with_capacity(sampled_count);
        let mut main_pts = Vec::with_capacity(sampled_count);
        let mut gr_pts = Vec::with_capacity(sampled_count);

        for out_idx in 0..sampled_count {
            let src_idx = (out_idx * stride).min(total - 1);
            let frame = buf[src_idx];
            let x = pad_l + out_idx as f32 * step_x;

            let key_norm =
                ((frame.key_level_db - SCOPE_FLOOR_DB) / (-SCOPE_FLOOR_DB)).clamp(0.0, 1.0);
            let main_norm =
                ((frame.main_level_db - SCOPE_FLOOR_DB) / (-SCOPE_FLOOR_DB)).clamp(0.0, 1.0);
            let gr_norm = (frame.gain_reduction_db / SCOPE_MAX_GR_DB).clamp(0.0, 1.0);

            let key_y = pad_t + (1.0 - key_norm) * plot_h;
            let main_y = pad_t + (1.0 - main_norm) * plot_h;
            let gr_h = gr_norm * plot_h;
            let gr_y = pad_t + gr_h;

            key_pts.push(Vec2::new(x, key_y));
            main_pts.push(Vec2::new(x, main_y));
            gr_pts.push(Vec2::new(x, gr_y));

            if gr_h > 0.5 && cmds.len() + 6 < MAX_DUCKING_SCOPE_DRAW_COMMANDS {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new((x - bar_w * 0.5).max(pad_l), pad_t, bar_w, gr_h),
                    fill: gr_fill,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 0.88,
                });
            }
        }

        cmds.push(Draw2dCommand::Polyline {
            points: main_pts,
            color: main_color,
            width: 1.3,
            closed: false,
            opacity: 0.82,
        });
        cmds.push(Draw2dCommand::Polyline {
            points: key_pts,
            color: key_color,
            width: 1.6,
            closed: false,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::Polyline {
            points: gr_pts,
            color: gr_stroke,
            width: 2.0,
            closed: false,
            opacity: 0.98,
        });
    }

    debug_assert!(cmds.len() <= MAX_DUCKING_SCOPE_DRAW_COMMANDS);
    cmds
}
