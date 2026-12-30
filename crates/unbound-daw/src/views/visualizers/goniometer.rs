use std::f32::consts::FRAC_1_SQRT_2;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::tracks::is_dark_theme;
use crate::views::visualizers::copy::{
    COPY_AXIS_LEFT, COPY_AXIS_MID, COPY_AXIS_RIGHT, COPY_AXIS_SIDE, COPY_CORRELATION_SAFE,
    COPY_CORRELATION_WARN, COPY_CORRELATION_WIDE, format_correlation_value,
};
use crate::views::visualizers::telemetry_feed::{
    SCOPE_SAMPLE_COUNT, StereoScopeWindow, sanitize_sample,
};

pub const GONIOMETER_TRAIL_LAYERS: usize = 4;
pub const MAX_GONIOMETER_DRAW_COMMANDS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseHealthStatus {
    SafeInPhase,
    WideStereo,
    AntiPhaseWarning,
}

impl PhaseHealthStatus {
    pub fn from_correlation(corr: f32) -> Self {
        let c = if corr.is_finite() {
            corr.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if c < 0.0 {
            Self::AntiPhaseWarning
        } else if c < 0.35 {
            Self::WideStereo
        } else {
            Self::SafeInPhase
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SafeInPhase => COPY_CORRELATION_SAFE,
            Self::WideStereo => COPY_CORRELATION_WIDE,
            Self::AntiPhaseWarning => COPY_CORRELATION_WARN,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidSidePoint {
    pub side_x: f32,
    pub mid_y: f32,
}

pub fn stereo_to_goniometer_point(left: f32, right: f32) -> MidSidePoint {
    let l = sanitize_sample(left);
    let r = sanitize_sample(right);
    let side_x = ((r - l) * FRAC_1_SQRT_2).clamp(-1.0, 1.0);
    let mid_y = ((l + r) * FRAC_1_SQRT_2).clamp(-1.0, 1.0);
    MidSidePoint { side_x, mid_y }
}

pub fn compute_phase_correlation(window: &StereoScopeWindow) -> f32 {
    let n = window.len();
    if n == 0 {
        return 0.0;
    }
    let mut dot = 0.0_f64;
    let mut energy_l = 0.0_f64;
    let mut energy_r = 0.0_f64;
    for i in 0..n {
        let (l, r) = window.sanitized_pair(i);
        let lf = f64::from(l);
        let rf = f64::from(r);
        dot += lf * rf;
        energy_l += lf * lf;
        energy_r += rf * rf;
    }
    let denom = (energy_l * energy_r).sqrt();
    if !denom.is_finite() || denom <= 1e-12 {
        return 0.0;
    }
    let corr = (dot / denom) as f32;
    if corr.is_finite() {
        corr.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GoniometerTrailLayer {
    pub points: Vec<MidSidePoint>,
    pub age: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GoniometerState {
    pub trails: Vec<GoniometerTrailLayer>,
    pub raw_correlation: f32,
    pub smoothed_correlation: f32,
    pub health: PhaseHealthStatus,
}

impl Default for GoniometerState {
    fn default() -> Self {
        Self {
            trails: Vec::with_capacity(GONIOMETER_TRAIL_LAYERS),
            raw_correlation: 0.0,
            smoothed_correlation: 0.0,
            health: PhaseHealthStatus::SafeInPhase,
        }
    }
}

impl GoniometerState {
    pub fn ingest(&mut self, window: &StereoScopeWindow, dt_secs: f32) {
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(0.5)
        } else {
            1.0 / 60.0
        };
        let corr = compute_phase_correlation(window);
        self.raw_correlation = corr;
        let alpha = 1.0 - (-dt / 0.12).exp();
        let prev = if self.smoothed_correlation.is_finite() {
            self.smoothed_correlation.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self.smoothed_correlation = (prev + (corr - prev) * alpha).clamp(-1.0, 1.0);
        self.health = PhaseHealthStatus::from_correlation(self.smoothed_correlation);

        for layer in &mut self.trails {
            layer.age = layer.age.saturating_add(1);
        }
        self.trails
            .retain(|layer| usize::from(layer.age) < GONIOMETER_TRAIL_LAYERS);

        let n = window.len().min(SCOPE_SAMPLE_COUNT);
        if n > 0 {
            let mut pts = Vec::with_capacity(n);
            for i in 0..n {
                let (l, r) = window.sanitized_pair(i);
                pts.push(stereo_to_goniometer_point(l, r));
            }
            self.trails.push(GoniometerTrailLayer {
                points: pts,
                age: 0,
            });
        }
    }

    pub fn clear_trails(&mut self) {
        self.trails.clear();
    }
}

use crate::views::render_hidpi_snap::{
    BaselineAligner, HiDpiScaleContext, PixelSnapper, TextAnchorKind,
};
use unbound_ui::theme::Token;

pub fn correlation_bar_color(corr: f32, _is_dark: bool) -> Draw2dColor {
    match PhaseHealthStatus::from_correlation(corr) {
        PhaseHealthStatus::SafeInPhase => Draw2dColor::Token(Token::SUCCESS),
        PhaseHealthStatus::WideStereo => Draw2dColor::Token(Token::PRIMARY),
        PhaseHealthStatus::AntiPhaseWarning => Draw2dColor::Token(Token::ERROR),
    }
}

pub fn build_goniometer_draw_commands(
    state: &GoniometerState,
    canvas_w: f32,
    canvas_h: f32,
    theme: ThemeKind,
) -> Vec<Draw2dCommand> {
    build_goniometer_draw_commands_scaled(
        state,
        canvas_w,
        canvas_h,
        theme,
        1.0,
        MAX_GONIOMETER_DRAW_COMMANDS,
    )
}

pub fn build_goniometer_draw_commands_scaled(
    state: &GoniometerState,
    canvas_w: f32,
    canvas_h: f32,
    theme: ThemeKind,
    scale_factor: f32,
    primitive_budget: usize,
) -> Vec<Draw2dCommand> {
    let w = if canvas_w.is_finite() {
        canvas_w.max(120.0)
    } else {
        220.0
    };
    let h = if canvas_h.is_finite() {
        canvas_h.max(120.0)
    } else {
        220.0
    };
    let is_dark = is_dark_theme(theme);
    let scale_ctx = HiDpiScaleContext::from_raw_sanitized(scale_factor);
    let snapper = PixelSnapper::new(scale_ctx);
    let aligner = BaselineAligner::new(scale_ctx);
    let budget = primitive_budget.clamp(20, MAX_GONIOMETER_DRAW_COMMANDS);

    let bg = Draw2dColor::Token(Token::SURFACE_SUNKEN);
    let border = Draw2dColor::Token(Token::OUTLINE);
    let guide = Draw2dColor::Token(Token::GRID);
    let label_color = Draw2dColor::Token(Token::ON_SURFACE_MUTED);
    let trace_color = Draw2dColor::Token(Token::ACCENT);

    let corr_area_h = 34.0_f32;
    let scope_h = (h - corr_area_h - 8.0).max(72.0);
    let cx = w * 0.5;
    let cy = scope_h * 0.5 + 4.0;
    let radius = (w.min(scope_h) * 0.42).max(24.0);

    let mut cmds = Vec::with_capacity(budget);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for scale in [1.0_f32, 0.5] {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: radius * scale,
            fill: Draw2dColor::Token(Token::NONE),
            stroke: guide,
            stroke_width: 1.0,
            opacity: 0.72,
        });
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx, cy - radius),
        end: Vec2::new(cx, cy + radius),
        color: guide,
        width: 1.0,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx - radius, cy),
        end: Vec2::new(cx + radius, cy),
        color: guide,
        width: 1.0,
        opacity: 0.85,
    });

    let diag = radius * FRAC_1_SQRT_2;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx - diag, cy - diag),
        end: Vec2::new(cx + diag, cy + diag),
        color: guide,
        width: 1.0,
        opacity: 0.65,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx + diag, cy - diag),
        end: Vec2::new(cx - diag, cy + diag),
        color: guide,
        width: 1.0,
        opacity: 0.65,
    });

    for (raw_rect, text_str) in [
        (
            Rect::new(cx - 10.0, (cy - radius - 13.0).max(1.0), 22.0, 12.0),
            COPY_AXIS_MID,
        ),
        (
            Rect::new((cx + radius + 3.0).min(w - 14.0), cy - 6.0, 14.0, 12.0),
            COPY_AXIS_SIDE,
        ),
        (
            Rect::new(
                (cx - diag - 14.0).max(2.0),
                (cy - diag - 10.0).max(1.0),
                14.0,
                12.0,
            ),
            COPY_AXIS_LEFT,
        ),
        (
            Rect::new(
                (cx + diag + 2.0).min(w - 14.0),
                (cy - diag - 10.0).max(1.0),
                14.0,
                12.0,
            ),
            COPY_AXIS_RIGHT,
        ),
    ] {
        let aligned = aligner.align_text_box(
            raw_rect.origin,
            raw_rect.size.x,
            raw_rect.size.y,
            9.0,
            TextAnchorKind::SpectrumAxis,
        );
        cmds.push(Draw2dCommand::text(
            aligned.bounds,
            text_str,
            aligned.font_size,
            label_color,
        ));
    }

    let layer_opacities = [0.95_f32, 0.52, 0.26, 0.12];
    for layer in &state.trails {
        if layer.points.len() < 2 {
            continue;
        }
        let opacity = layer_opacities
            .get(usize::from(layer.age))
            .copied()
            .unwrap_or(0.1);
        let stride = (layer.points.len() / 64).max(1);
        let screen_pts: Vec<Vec2> = layer
            .points
            .iter()
            .step_by(stride)
            .map(|p| Vec2::new(cx + p.side_x * radius, cy - p.mid_y * radius))
            .collect();
        cmds.push(Draw2dCommand::Polyline {
            points: screen_pts,
            color: trace_color,
            width: if layer.age == 0 { 2.0 } else { 1.0 },
            closed: false,
            opacity,
        });
    }

    let bar_x = 12.0_f32;
    let bar_w = (w - 24.0).max(40.0);
    let bar_y = h - 24.0;
    let bar_h = 8.0_f32;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: guide,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let center_x = bar_x + bar_w * 0.5;
    let corr = if state.smoothed_correlation.is_finite() {
        state.smoothed_correlation.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let fill_color = correlation_bar_color(corr, is_dark);
    let fill_w = (corr.abs() * (bar_w * 0.5)).max(1.5);
    let fill_x = if corr >= 0.0 {
        center_x
    } else {
        center_x - fill_w
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(fill_x, bar_y + 1.0, fill_w, bar_h - 2.0),
        radii: [3.0; 4],
        fill: fill_color,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 0.96,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center_x, bar_y - 2.0),
        end: Vec2::new(center_x, bar_y + bar_h + 2.0),
        color: label_color,
        width: 1.0,
        opacity: 0.9,
    });

    let ticks_y = bar_y + bar_h + 2.0;
    let corr_str = format_correlation_value(corr);
    for (raw_rect, text_str, color) in [
        (Rect::new(bar_x, ticks_y, 20.0, 12.0), "-1", label_color),
        (
            Rect::new(center_x - 18.0, ticks_y, 38.0, 12.0),
            corr_str.as_str(),
            fill_color,
        ),
        (
            Rect::new((bar_x + bar_w - 16.0).max(bar_x), ticks_y, 18.0, 12.0),
            "+1",
            label_color,
        ),
    ] {
        let aligned = aligner.align_text_box(
            raw_rect.origin,
            raw_rect.size.x,
            raw_rect.size.y,
            8.5,
            TextAnchorKind::MeterScale,
        );
        cmds.push(Draw2dCommand::text(
            aligned.bounds,
            text_str,
            aligned.font_size,
            color,
        ));
    }

    cmds.truncate(budget);
    snapper.snap_draw_commands(&cmds)
}
