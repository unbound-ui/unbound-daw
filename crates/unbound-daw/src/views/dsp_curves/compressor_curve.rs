use std::collections::VecDeque;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_dsp::nodes::compressor::CompressorParams;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::dsp_curves::copy::{
    COPY_COMP_ACC_CANVAS, COPY_COMP_ACTIVE_COMPRESSING, COPY_COMP_BELOW_THRESHOLD,
    COPY_COMP_LABEL_INPUT, COPY_COMP_LABEL_KNEE, COPY_COMP_LABEL_MAKEUP, COPY_COMP_LABEL_OUTPUT,
    COPY_COMP_LABEL_RATIO, COPY_COMP_LABEL_THRESHOLD, COPY_COMP_RESET_PARAMS,
    COPY_COMP_SECTION_TITLE,
};
use crate::views::dsp_curves::dsp_curve_key;
use crate::views::tracks::is_dark_theme;

pub const COMP_MIN_DB: f64 = -60.0;
pub const COMP_MAX_DB: f64 = 0.0;
pub const COMP_MIN_THRESHOLD_DB: f64 = -48.0;
pub const COMP_MAX_THRESHOLD_DB: f64 = 0.0;
pub const COMP_MIN_RATIO: f64 = 1.0;
pub const COMP_MAX_RATIO: f64 = 20.0;
pub const COMP_MIN_KNEE_DB: f64 = 0.0;
pub const COMP_MAX_KNEE_DB: f64 = 12.0;
pub const COMP_MIN_MAKEUP_DB: f64 = -12.0;
pub const COMP_MAX_MAKEUP_DB: f64 = 24.0;
pub const COMP_HANDLE_HIT_RADIUS_PX: f32 = 14.0;
pub const COMP_TRAIL_CAPACITY: usize = 24;
pub const COMP_FINE_TUNE_SCALE: f64 = 0.25;

pub const KEY_COMP_CURVE_ROOT: u64 = dsp_curve_key("daw_dsp_comp_curve_root");
pub const KEY_COMP_CURVE_CANVAS: u64 = dsp_curve_key("daw_dsp_comp_curve_canvas");
pub const KEY_COMP_RESET_BTN: u64 = dsp_curve_key("daw_dsp_comp_reset_btn");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressorPlotBounds {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl CompressorPlotBounds {
    pub fn from_canvas_size(canvas_size: Vec2) -> Self {
        let w = if canvas_size.x.is_finite() {
            canvas_size.x.max(180.0)
        } else {
            260.0
        };
        let h = if canvas_size.y.is_finite() {
            canvas_size.y.max(160.0)
        } else {
            220.0
        };
        let left = 38.0_f32;
        let right = 12.0_f32;
        let top = 12.0_f32;
        let bottom = 22.0_f32;
        Self {
            left,
            top,
            width: (w - left - right).max(60.0),
            height: (h - top - bottom).max(60.0),
        }
    }
}

pub fn sanitize_compressor_params(params: CompressorParams) -> CompressorParams {
    CompressorParams {
        threshold_db: if params.threshold_db.is_finite() {
            params
                .threshold_db
                .clamp(COMP_MIN_THRESHOLD_DB, COMP_MAX_THRESHOLD_DB)
        } else {
            -18.0
        },
        ratio: if params.ratio.is_finite() {
            params.ratio.clamp(COMP_MIN_RATIO, COMP_MAX_RATIO)
        } else {
            4.0
        },
        knee_db: if params.knee_db.is_finite() {
            params.knee_db.clamp(COMP_MIN_KNEE_DB, COMP_MAX_KNEE_DB)
        } else {
            6.0
        },
        attack_ms: if params.attack_ms.is_finite() {
            params.attack_ms.clamp(0.5, 200.0)
        } else {
            10.0
        },
        release_ms: if params.release_ms.is_finite() {
            params.release_ms.clamp(10.0, 1_000.0)
        } else {
            120.0
        },
        makeup_gain_db: if params.makeup_gain_db.is_finite() {
            params
                .makeup_gain_db
                .clamp(COMP_MIN_MAKEUP_DB, COMP_MAX_MAKEUP_DB)
        } else {
            0.0
        },
        mix: if params.mix.is_finite() {
            params.mix.clamp(0.0, 1.0)
        } else {
            1.0
        },
    }
}

pub fn evaluate_compressor_gain_reduction_db(
    input_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
) -> f64 {
    if !input_db.is_finite() {
        return 0.0;
    }
    let thr = if threshold_db.is_finite() {
        threshold_db.clamp(COMP_MIN_THRESHOLD_DB, COMP_MAX_THRESHOLD_DB)
    } else {
        -18.0
    };
    let r = if ratio.is_finite() {
        ratio.clamp(COMP_MIN_RATIO, COMP_MAX_RATIO)
    } else {
        4.0
    };
    let k = if knee_db.is_finite() {
        knee_db.clamp(COMP_MIN_KNEE_DB, COMP_MAX_KNEE_DB)
    } else {
        6.0
    };
    let over_db = input_db - thr;
    let slope = 1.0 - 1.0 / r.max(1.0);
    if k <= 1e-6 {
        if over_db > 0.0 { over_db * slope } else { 0.0 }
    } else {
        let half_knee = 0.5 * k;
        if over_db <= -half_knee {
            0.0
        } else if over_db >= half_knee {
            over_db * slope
        } else {
            let x = over_db + half_knee;
            (x * x / (2.0 * k)) * slope
        }
    }
}

pub fn evaluate_compressor_output_db(input_db: f64, params: CompressorParams) -> f64 {
    let clean = sanitize_compressor_params(params);
    let in_db = if input_db.is_finite() {
        input_db.clamp(COMP_MIN_DB, COMP_MAX_DB)
    } else {
        COMP_MIN_DB
    };
    let gr_db = evaluate_compressor_gain_reduction_db(
        in_db,
        clean.threshold_db,
        clean.ratio,
        clean.knee_db,
    );
    (in_db - gr_db + clean.makeup_gain_db).clamp(COMP_MIN_DB, COMP_MAX_DB)
}

pub fn comp_db_to_x(db: f64, bounds: CompressorPlotBounds) -> f32 {
    let clamped = if db.is_finite() {
        db.clamp(COMP_MIN_DB, COMP_MAX_DB)
    } else {
        COMP_MIN_DB
    };
    let norm = ((clamped - COMP_MIN_DB) / (COMP_MAX_DB - COMP_MIN_DB)).clamp(0.0, 1.0) as f32;
    bounds.left + norm * bounds.width
}

pub fn comp_x_to_db(x: f32, bounds: CompressorPlotBounds) -> f64 {
    let norm = if x.is_finite() {
        ((x - bounds.left) / bounds.width.max(1.0)).clamp(0.0, 1.0) as f64
    } else {
        0.5
    };
    (COMP_MIN_DB + norm * (COMP_MAX_DB - COMP_MIN_DB)).clamp(COMP_MIN_DB, COMP_MAX_DB)
}

pub fn comp_db_to_y(db: f64, bounds: CompressorPlotBounds) -> f32 {
    let clamped = if db.is_finite() {
        db.clamp(COMP_MIN_DB, COMP_MAX_DB)
    } else {
        COMP_MIN_DB
    };
    let norm = ((COMP_MAX_DB - clamped) / (COMP_MAX_DB - COMP_MIN_DB)).clamp(0.0, 1.0) as f32;
    bounds.top + norm * bounds.height
}

pub fn comp_y_to_db(y: f32, bounds: CompressorPlotBounds) -> f64 {
    let norm = if y.is_finite() {
        ((y - bounds.top) / bounds.height.max(1.0)).clamp(0.0, 1.0) as f64
    } else {
        0.5
    };
    (COMP_MAX_DB - norm * (COMP_MAX_DB - COMP_MIN_DB)).clamp(COMP_MIN_DB, COMP_MAX_DB)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressorDragHandle {
    Threshold,
    RatioSlope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressorParamField {
    ThresholdDb,
    Ratio,
    KneeDb,
    MakeupGainDb,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressorParamTransactionEvent {
    pub field: CompressorParamField,
    pub before_value: f64,
    pub after_value: f64,
    pub gesture_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressorDragSession {
    pub handle: CompressorDragHandle,
    pub start_pos: Vec2,
    pub start_threshold_db: f64,
    pub start_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CompressorCurveAction {
    SetThresholdDb(f64),
    SetRatio(f64),
    SetKneeDb(f64),
    SetMakeupGainDb(f64),
    ResetDefaults,
    PushLiveOperatingPoint {
        input_db: f64,
        output_db: f64,
    },
    PointerDown {
        pos: Vec2,
        canvas_size: Vec2,
    },
    PointerMove {
        pos: Vec2,
        canvas_size: Vec2,
        fine_tune: bool,
    },
    PointerUp,
}

#[derive(Debug, Clone)]
pub struct CompressorCurveState {
    pub params: CompressorParams,
    pub active_drag: Option<CompressorDragSession>,
    pub hovered_handle: Option<CompressorDragHandle>,
    pub live_input_db: f64,
    pub live_output_db: f64,
    pub trail_points: VecDeque<(f64, f64)>,
    pub pending_events: Vec<CompressorParamTransactionEvent>,
    pub revision: u64,
}

impl Default for CompressorCurveState {
    fn default() -> Self {
        let params = CompressorParams::default();
        Self {
            params,
            active_drag: None,
            hovered_handle: None,
            live_input_db: COMP_MIN_DB,
            live_output_db: COMP_MIN_DB,
            trail_points: VecDeque::with_capacity(COMP_TRAIL_CAPACITY),
            pending_events: Vec::new(),
            revision: 0,
        }
    }
}

impl CompressorCurveState {
    pub fn from_params(params: CompressorParams) -> Self {
        Self {
            params: sanitize_compressor_params(params),
            ..Self::default()
        }
    }

    pub fn drain_transaction_events(&mut self) -> Vec<CompressorParamTransactionEvent> {
        std::mem::take(&mut self.pending_events)
    }

    pub fn threshold_handle_pos(&self, bounds: CompressorPlotBounds) -> Vec2 {
        let thr = self.params.threshold_db;
        let out_db = evaluate_compressor_output_db(thr, self.params);
        Vec2::new(comp_db_to_x(thr, bounds), comp_db_to_y(out_db, bounds))
    }

    pub fn ratio_handle_pos(&self, bounds: CompressorPlotBounds) -> Vec2 {
        let ref_in_db = (self.params.threshold_db + 12.0).min(0.0);
        let out_db = evaluate_compressor_output_db(ref_in_db, self.params);
        Vec2::new(
            comp_db_to_x(ref_in_db, bounds),
            comp_db_to_y(out_db, bounds),
        )
    }

    pub fn hit_test_handle(&self, pos: Vec2, canvas_size: Vec2) -> Option<CompressorDragHandle> {
        if !pos.x.is_finite() || !pos.y.is_finite() {
            return None;
        }
        let bounds = CompressorPlotBounds::from_canvas_size(canvas_size);
        let thr_pos = self.threshold_handle_pos(bounds);
        let ratio_pos = self.ratio_handle_pos(bounds);
        let d_thr = ((pos.x - thr_pos.x).powi(2) + (pos.y - thr_pos.y).powi(2)).sqrt();
        let d_ratio = ((pos.x - ratio_pos.x).powi(2) + (pos.y - ratio_pos.y).powi(2)).sqrt();
        if d_thr <= COMP_HANDLE_HIT_RADIUS_PX && d_thr <= d_ratio {
            Some(CompressorDragHandle::Threshold)
        } else if d_ratio <= COMP_HANDLE_HIT_RADIUS_PX {
            Some(CompressorDragHandle::RatioSlope)
        } else {
            None
        }
    }

    pub fn apply_action(&mut self, action: CompressorCurveAction) -> bool {
        self.params = sanitize_compressor_params(self.params);
        match action {
            CompressorCurveAction::SetThresholdDb(val) => self.set_threshold_internal(val, false),
            CompressorCurveAction::SetRatio(val) => self.set_ratio_internal(val, false),
            CompressorCurveAction::SetKneeDb(val) => {
                if !val.is_finite() {
                    return false;
                }
                let next = val.clamp(COMP_MIN_KNEE_DB, COMP_MAX_KNEE_DB);
                if (self.params.knee_db - next).abs() <= 1e-6 {
                    return false;
                }
                let before = self.params.knee_db;
                self.params.knee_db = next;
                self.pending_events.push(CompressorParamTransactionEvent {
                    field: CompressorParamField::KneeDb,
                    before_value: before,
                    after_value: next,
                    gesture_active: false,
                });
                self.revision = self.revision.saturating_add(1);
                true
            }
            CompressorCurveAction::SetMakeupGainDb(val) => {
                if !val.is_finite() {
                    return false;
                }
                let next = val.clamp(COMP_MIN_MAKEUP_DB, COMP_MAX_MAKEUP_DB);
                if (self.params.makeup_gain_db - next).abs() <= 1e-6 {
                    return false;
                }
                let before = self.params.makeup_gain_db;
                self.params.makeup_gain_db = next;
                self.pending_events.push(CompressorParamTransactionEvent {
                    field: CompressorParamField::MakeupGainDb,
                    before_value: before,
                    after_value: next,
                    gesture_active: false,
                });
                self.revision = self.revision.saturating_add(1);
                true
            }
            CompressorCurveAction::ResetDefaults => {
                let defaults = CompressorParams::default();
                let before_thr = self.params.threshold_db;
                let before_ratio = self.params.ratio;
                self.params = defaults;
                self.pending_events.push(CompressorParamTransactionEvent {
                    field: CompressorParamField::ThresholdDb,
                    before_value: before_thr,
                    after_value: defaults.threshold_db,
                    gesture_active: false,
                });
                self.pending_events.push(CompressorParamTransactionEvent {
                    field: CompressorParamField::Ratio,
                    before_value: before_ratio,
                    after_value: defaults.ratio,
                    gesture_active: false,
                });
                self.revision = self.revision.saturating_add(1);
                true
            }
            CompressorCurveAction::PushLiveOperatingPoint {
                input_db,
                output_db,
            } => {
                let in_clean = if input_db.is_finite() {
                    input_db.clamp(COMP_MIN_DB, COMP_MAX_DB)
                } else {
                    COMP_MIN_DB
                };
                let out_clean = if output_db.is_finite() {
                    output_db.clamp(COMP_MIN_DB, COMP_MAX_DB)
                } else {
                    evaluate_compressor_output_db(in_clean, self.params)
                };
                self.live_input_db = in_clean;
                self.live_output_db = out_clean;
                if self.trail_points.len() >= COMP_TRAIL_CAPACITY {
                    self.trail_points.pop_front();
                }
                self.trail_points.push_back((in_clean, out_clean));
                self.revision = self.revision.saturating_add(1);
                true
            }
            CompressorCurveAction::PointerDown { pos, canvas_size } => {
                if let Some(handle) = self.hit_test_handle(pos, canvas_size) {
                    self.hovered_handle = Some(handle);
                    self.active_drag = Some(CompressorDragSession {
                        handle,
                        start_pos: pos,
                        start_threshold_db: self.params.threshold_db,
                        start_ratio: self.params.ratio,
                    });
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            CompressorCurveAction::PointerMove {
                pos,
                canvas_size,
                fine_tune,
            } => {
                if !pos.x.is_finite() || !pos.y.is_finite() {
                    return false;
                }
                let bounds = CompressorPlotBounds::from_canvas_size(canvas_size);
                if let Some(drag) = self.active_drag {
                    let effective_pos = if fine_tune {
                        Vec2::new(
                            drag.start_pos.x
                                + (pos.x - drag.start_pos.x) * COMP_FINE_TUNE_SCALE as f32,
                            drag.start_pos.y
                                + (pos.y - drag.start_pos.y) * COMP_FINE_TUNE_SCALE as f32,
                        )
                    } else {
                        pos
                    };
                    match drag.handle {
                        CompressorDragHandle::Threshold => {
                            let target_thr = comp_x_to_db(effective_pos.x, bounds);
                            return self.set_threshold_internal(target_thr, true);
                        }
                        CompressorDragHandle::RatioSlope => {
                            let ref_in_db = (self.params.threshold_db + 12.0).min(0.0);
                            let over = (ref_in_db - self.params.threshold_db).max(1.0);
                            let target_out =
                                comp_y_to_db(effective_pos.y, bounds) - self.params.makeup_gain_db;
                            let target_gr = (ref_in_db - target_out).clamp(0.0, over * 0.95);
                            let slope = (target_gr / over).clamp(0.0, 0.95);
                            let target_ratio = 1.0 / (1.0 - slope).max(0.05);
                            return self.set_ratio_internal(target_ratio, true);
                        }
                    }
                }
                let hit = self.hit_test_handle(pos, canvas_size);
                if hit != self.hovered_handle {
                    self.hovered_handle = hit;
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            CompressorCurveAction::PointerUp => {
                if let Some(drag) = self.active_drag.take() {
                    match drag.handle {
                        CompressorDragHandle::Threshold => {
                            if (self.params.threshold_db - drag.start_threshold_db).abs() > 1e-6 {
                                self.pending_events.push(CompressorParamTransactionEvent {
                                    field: CompressorParamField::ThresholdDb,
                                    before_value: drag.start_threshold_db,
                                    after_value: self.params.threshold_db,
                                    gesture_active: false,
                                });
                            }
                        }
                        CompressorDragHandle::RatioSlope => {
                            if (self.params.ratio - drag.start_ratio).abs() > 1e-6 {
                                self.pending_events.push(CompressorParamTransactionEvent {
                                    field: CompressorParamField::Ratio,
                                    before_value: drag.start_ratio,
                                    after_value: self.params.ratio,
                                    gesture_active: false,
                                });
                            }
                        }
                    }
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
        }
    }

    fn set_threshold_internal(&mut self, value: f64, gesture_active: bool) -> bool {
        if !value.is_finite() {
            return false;
        }
        let next = value.clamp(COMP_MIN_THRESHOLD_DB, COMP_MAX_THRESHOLD_DB);
        if (self.params.threshold_db - next).abs() <= 1e-6 {
            return false;
        }
        let before = self.params.threshold_db;
        self.params.threshold_db = next;
        self.pending_events.push(CompressorParamTransactionEvent {
            field: CompressorParamField::ThresholdDb,
            before_value: before,
            after_value: next,
            gesture_active,
        });
        self.revision = self.revision.saturating_add(1);
        true
    }

    fn set_ratio_internal(&mut self, value: f64, gesture_active: bool) -> bool {
        if !value.is_finite() {
            return false;
        }
        let next = value.clamp(COMP_MIN_RATIO, COMP_MAX_RATIO);
        if (self.params.ratio - next).abs() <= 1e-6 {
            return false;
        }
        let before = self.params.ratio;
        self.params.ratio = next;
        self.pending_events.push(CompressorParamTransactionEvent {
            field: CompressorParamField::Ratio,
            before_value: before,
            after_value: next,
            gesture_active,
        });
        self.revision = self.revision.saturating_add(1);
        true
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CompressorCurveViewProps {
    pub theme: ThemeKind,
    pub canvas_size: Vec2,
    pub scale_factor: f32,
}

pub fn build_compressor_curve_canvas_commands(
    state: &CompressorCurveState,
    props: CompressorCurveViewProps,
) -> Vec<Draw2dCommand> {
    let w = if props.canvas_size.x.is_finite() {
        props.canvas_size.x.max(180.0)
    } else {
        260.0
    };
    let h = if props.canvas_size.y.is_finite() {
        props.canvas_size.y.max(160.0)
    } else {
        220.0
    };
    let bounds = CompressorPlotBounds::from_canvas_size(Vec2::new(w, h));
    let dark = is_dark_theme(props.theme);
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
    let diag_color = if dark {
        Draw2dColor::Rgba([100, 116, 139, 175])
    } else {
        Draw2dColor::Rgba([148, 163, 184, 185])
    };
    let curve_color = if dark {
        Draw2dColor::Rgba([56, 189, 248, 255])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 255])
    };
    let knee_band_color = if dark {
        Draw2dColor::Rgba([251, 146, 60, 42])
    } else {
        Draw2dColor::Rgba([234, 88, 12, 34])
    };
    let live_dot_color = if dark {
        Draw2dColor::Rgba([251, 146, 60, 255])
    } else {
        Draw2dColor::Rgba([234, 88, 12, 255])
    };
    let label_color = if dark {
        Draw2dColor::Rgba([168, 180, 202, 255])
    } else {
        Draw2dColor::Rgba([76, 88, 108, 255])
    };

    let mut cmds = Vec::with_capacity(96);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for tick in [-60.0_f64, -48.0, -36.0, -24.0, -12.0, 0.0] {
        let x = comp_db_to_x(tick, bounds);
        let y = comp_db_to_y(tick, bounds);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, bounds.top),
            end: Vec2::new(x, bounds.top + bounds.height),
            color: grid,
            width: 1.0,
            opacity: 0.65,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(bounds.left, y),
            end: Vec2::new(bounds.left + bounds.width, y),
            color: grid,
            width: 1.0,
            opacity: 0.65,
        });
        cmds.push(
            Draw2dCommand::text(
                Rect::new(4.0, (y - 6.0).max(2.0), 30.0, 12.0),
                format!("{tick:.0}"),
                9.0,
                label_color,
            )
            .with_opacity(0.84),
        );
    }

    if state.params.knee_db > 0.1 {
        let half_knee = 0.5 * state.params.knee_db;
        let x0 = comp_db_to_x(state.params.threshold_db - half_knee, bounds);
        let x1 = comp_db_to_x(state.params.threshold_db + half_knee, bounds);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x0, bounds.top, (x1 - x0).max(2.0), bounds.height),
            fill: knee_band_color,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.85,
        });
    }

    let thr_x = comp_db_to_x(state.params.threshold_db, bounds);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(thr_x, bounds.top),
        end: Vec2::new(thr_x, bounds.top + bounds.height),
        color: live_dot_color,
        width: 1.0,
        opacity: 0.42,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(bounds.left, bounds.top + bounds.height),
        end: Vec2::new(bounds.left + bounds.width, bounds.top),
        color: diag_color,
        width: 1.2,
        opacity: 0.72,
    });

    let curve_steps = 64_usize;
    let mut curve_pts = Vec::with_capacity(curve_steps);
    for i in 0..curve_steps {
        let t = i as f64 / (curve_steps - 1) as f64;
        let in_db = COMP_MIN_DB + t * (COMP_MAX_DB - COMP_MIN_DB);
        let out_db = evaluate_compressor_output_db(in_db, state.params);
        curve_pts.push(Vec2::new(
            comp_db_to_x(in_db, bounds),
            comp_db_to_y(out_db, bounds),
        ));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: curve_pts,
        color: curve_color,
        width: 2.3,
        closed: false,
        opacity: 0.98,
    });

    let trail_len = state.trail_points.len();
    for (idx, &(in_db, out_db)) in state.trail_points.iter().enumerate() {
        let age_frac = (idx + 1) as f32 / trail_len.max(1) as f32;
        let pt = Vec2::new(comp_db_to_x(in_db, bounds), comp_db_to_y(out_db, bounds));
        cmds.push(Draw2dCommand::Circle {
            center: pt,
            radius: 2.0 + age_frac * 2.4,
            fill: live_dot_color,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.12 + age_frac * 0.42,
        });
    }

    if state.live_input_db > COMP_MIN_DB + 0.5 {
        let live_pt = Vec2::new(
            comp_db_to_x(state.live_input_db, bounds),
            comp_db_to_y(state.live_output_db, bounds),
        );
        cmds.push(Draw2dCommand::Circle {
            center: live_pt,
            radius: 9.0,
            fill: live_dot_color,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.24,
        });
        cmds.push(Draw2dCommand::Circle {
            center: live_pt,
            radius: 4.5,
            fill: live_dot_color,
            stroke: Draw2dColor::Rgba([255, 255, 255, 240]),
            stroke_width: 1.5,
            opacity: 1.0,
        });
    }

    let thr_pos = state.threshold_handle_pos(bounds);
    let thr_active = state.hovered_handle == Some(CompressorDragHandle::Threshold)
        || state
            .active_drag
            .is_some_and(|d| d.handle == CompressorDragHandle::Threshold);
    cmds.push(Draw2dCommand::Circle {
        center: thr_pos,
        radius: if thr_active { 7.0 } else { 5.5 },
        fill: curve_color,
        stroke: Draw2dColor::Rgba([255, 255, 255, 245]),
        stroke_width: 1.8,
        opacity: 1.0,
    });

    let ratio_pos = state.ratio_handle_pos(bounds);
    let ratio_active = state.hovered_handle == Some(CompressorDragHandle::RatioSlope)
        || state
            .active_drag
            .is_some_and(|d| d.handle == CompressorDragHandle::RatioSlope);
    cmds.push(Draw2dCommand::Circle {
        center: ratio_pos,
        radius: if ratio_active { 6.5 } else { 5.0 },
        fill: live_dot_color,
        stroke: Draw2dColor::Rgba([255, 255, 255, 245]),
        stroke_width: 1.6,
        opacity: 0.98,
    });

    cmds
}

pub fn build_compressor_curve_panel(
    state: &CompressorCurveState,
    props: CompressorCurveViewProps,
    view: &mut ViewBuilder<'_>,
) {
    let compressing = state.live_input_db > state.params.threshold_db - state.params.knee_db * 0.5;
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);
    view.container(KEY_COMP_CURVE_ROOT, root_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(ui_key!("daw_dsp_comp_header"), header_desc, |row| {
            row.text(
                ui_key!("daw_dsp_comp_title"),
                COPY_COMP_SECTION_TITLE,
                TextStyle::sized(13.0),
            );
            row.badge(
                ui_key!("daw_dsp_comp_state_badge"),
                BadgeDesc::label(if compressing {
                    COPY_COMP_ACTIVE_COMPRESSING
                } else {
                    COPY_COMP_BELOW_THRESHOLD
                }),
            );
            let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_COMP_RESET_PARAMS)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_COMP_RESET_PARAMS);
            row.button_action(
                KEY_COMP_RESET_BTN,
                reset_btn,
                CompressorCurveAction::ResetDefaults,
            );
        });

        let cmds = build_compressor_curve_canvas_commands(state, props);
        let canvas_w = props.canvas_size.x.max(180.0);
        let canvas_h = props.canvas_size.y.max(160.0);
        panel.canvas_draw_list(
            KEY_COMP_CURVE_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(KEY_COMP_CURVE_CANVAS, Role::Canvas, COPY_COMP_ACC_CANVAS);

        let stats_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(ui_key!("daw_dsp_comp_stats"), stats_desc, |row| {
            row.badge(
                ui_key!("daw_dsp_comp_thr"),
                BadgeDesc::label(format!(
                    "{COPY_COMP_LABEL_THRESHOLD} {:.1} dB",
                    state.params.threshold_db
                )),
            );
            row.badge(
                ui_key!("daw_dsp_comp_ratio"),
                BadgeDesc::label(format!(
                    "{COPY_COMP_LABEL_RATIO} {:.1}:1",
                    state.params.ratio
                )),
            );
            row.badge(
                ui_key!("daw_dsp_comp_knee"),
                BadgeDesc::label(format!(
                    "{COPY_COMP_LABEL_KNEE} {:.1} dB",
                    state.params.knee_db
                )),
            );
            row.badge(
                ui_key!("daw_dsp_comp_makeup"),
                BadgeDesc::label(format!(
                    "{COPY_COMP_LABEL_MAKEUP} {:+.1} dB",
                    state.params.makeup_gain_db
                )),
            );
            row.badge(
                ui_key!("daw_dsp_comp_io"),
                BadgeDesc::label(format!(
                    "{COPY_COMP_LABEL_INPUT} {:.1} dB / {COPY_COMP_LABEL_OUTPUT} {:.1} dB",
                    state.live_input_db, state.live_output_db
                )),
            );
        });
    });
}
