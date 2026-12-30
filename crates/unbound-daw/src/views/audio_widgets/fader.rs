use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand, GradientDirection};

use crate::views::audio_widgets::AudioWidgetAction;
use crate::views::audio_widgets::copy::{
    COPY_FADER_NEG_INF, format_decibel, format_fader_accessible_name, format_fader_diff_badge,
    format_fader_edit_accessible_name,
};
use crate::views::audio_widgets::inline_edit::{
    InlineEditError, InlineEditTarget, InlineNumericEditorState, ParamUnit,
    build_inline_numeric_editor_for_target,
};
use crate::views::audio_widgets::value_bubble::{ValueBubbleModel, build_value_bubble_overlay};

pub const FADER_MIN_DB: f64 = -60.0;
pub const FADER_MAX_DB: f64 = 6.0;
pub const FADER_UNITY_DB: f64 = 0.0;
pub const FADER_FINE_PRECISION_SCALE: f64 = 10.0;
pub const FADER_UNITY_DETENT_PX: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderCurvePoint {
    pub db: f64,
    pub norm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderScaleTick {
    pub db: f64,
    pub label: &'static str,
    pub major: bool,
}

pub const STANDARD_FADER_TICKS: [FaderScaleTick; 7] = [
    FaderScaleTick {
        db: 6.0,
        label: "+6",
        major: true,
    },
    FaderScaleTick {
        db: 0.0,
        label: "0",
        major: true,
    },
    FaderScaleTick {
        db: -6.0,
        label: "-6",
        major: false,
    },
    FaderScaleTick {
        db: -12.0,
        label: "-12",
        major: true,
    },
    FaderScaleTick {
        db: -24.0,
        label: "-24",
        major: true,
    },
    FaderScaleTick {
        db: -48.0,
        label: "-48",
        major: false,
    },
    FaderScaleTick {
        db: -60.0,
        label: COPY_FADER_NEG_INF,
        major: true,
    },
];

#[derive(Debug, Clone, PartialEq)]
pub enum FaderError {
    TooFewCurvePoints,
    NonFiniteCurvePoint,
    NonMonotonicCurve,
    InvalidCurveBounds,
    DefaultOutOfRange {
        default_db: f64,
        min_db: f64,
        max_db: f64,
    },
    InvalidFineScale(f64),
    NonFiniteGain(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaderCurve {
    points: Vec<FaderCurvePoint>,
}

impl FaderCurve {
    pub fn from_points(points: Vec<FaderCurvePoint>) -> Result<Self, FaderError> {
        if points.len() < 2 {
            return Err(FaderError::TooFewCurvePoints);
        }
        for p in &points {
            if !p.db.is_finite() || !p.norm.is_finite() {
                return Err(FaderError::NonFiniteCurvePoint);
            }
        }
        if (points[0].norm - 0.0).abs() > 1e-6 || (points[points.len() - 1].norm - 1.0).abs() > 1e-6
        {
            return Err(FaderError::InvalidCurveBounds);
        }
        for pair in points.windows(2) {
            if pair[1].db <= pair[0].db || pair[1].norm <= pair[0].norm {
                return Err(FaderError::NonMonotonicCurve);
            }
        }
        Ok(Self { points })
    }

    pub fn console_standard() -> Self {
        Self {
            points: vec![
                FaderCurvePoint {
                    db: FADER_MIN_DB,
                    norm: 0.0,
                },
                FaderCurvePoint {
                    db: -48.0,
                    norm: 0.08,
                },
                FaderCurvePoint {
                    db: -24.0,
                    norm: 0.28,
                },
                FaderCurvePoint {
                    db: -12.0,
                    norm: 0.50,
                },
                FaderCurvePoint {
                    db: -6.0,
                    norm: 0.65,
                },
                FaderCurvePoint {
                    db: 0.0,
                    norm: 0.80,
                },
                FaderCurvePoint {
                    db: FADER_MAX_DB,
                    norm: 1.0,
                },
            ],
        }
    }

    pub fn min_db(&self) -> f64 {
        self.points[0].db
    }

    pub fn max_db(&self) -> f64 {
        self.points[self.points.len() - 1].db
    }

    pub fn points(&self) -> &[FaderCurvePoint] {
        &self.points
    }

    pub fn db_to_norm(&self, db: f64) -> f64 {
        if !db.is_finite() || db <= self.min_db() {
            return 0.0;
        }
        if db >= self.max_db() {
            return 1.0;
        }
        for pair in self.points.windows(2) {
            if db >= pair[0].db && db <= pair[1].db {
                let t = (db - pair[0].db) / (pair[1].db - pair[0].db);
                return (pair[0].norm + t * (pair[1].norm - pair[0].norm)).clamp(0.0, 1.0);
            }
        }
        0.0
    }

    pub fn norm_to_db(&self, norm: f64) -> f64 {
        if !norm.is_finite() || norm <= 0.0 {
            return self.min_db();
        }
        if norm >= 1.0 {
            return self.max_db();
        }
        for pair in self.points.windows(2) {
            if norm >= pair[0].norm && norm <= pair[1].norm {
                let t = (norm - pair[0].norm) / (pair[1].norm - pair[0].norm);
                return pair[0].db + t * (pair[1].db - pair[0].db);
            }
        }
        self.min_db()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderDiffOverlay {
    pub before_db: f64,
    pub after_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaderSpec {
    pub id: u64,
    pub label: String,
    pub default_db: f64,
    pub curve: FaderCurve,
    pub ticks: Vec<FaderScaleTick>,
    pub fine_scale: f64,
    pub track_height_px: f32,
    pub width_px: f32,
}

impl FaderSpec {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: u64,
        label: impl Into<String>,
        default_db: f64,
        curve: FaderCurve,
        ticks: Vec<FaderScaleTick>,
        fine_scale: f64,
        track_height_px: f32,
        width_px: f32,
    ) -> Result<Self, FaderError> {
        if !default_db.is_finite() || default_db < curve.min_db() || default_db > curve.max_db() {
            return Err(FaderError::DefaultOutOfRange {
                default_db,
                min_db: curve.min_db(),
                max_db: curve.max_db(),
            });
        }
        if !fine_scale.is_finite() || fine_scale < 1.0 {
            return Err(FaderError::InvalidFineScale(fine_scale));
        }
        Ok(Self {
            id,
            label: label.into(),
            default_db,
            curve,
            ticks,
            fine_scale,
            track_height_px: track_height_px.clamp(120.0, 360.0),
            width_px: width_px.clamp(68.0, 140.0),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaderState {
    pub spec: FaderSpec,
    pub gain_db: f64,
    pub hovered: bool,
    pub active: bool,
    pub focused: bool,
    pub fine_mode: bool,
    pub dragging: bool,
    pub drag_anchor_y: f32,
    pub drag_anchor_norm: f64,
    pub last_pointer_y: f32,
    pub drag_start_db: f64,
    pub detent_snapped: bool,
    pub inline_editor: InlineNumericEditorState,
    pub diff_overlay: Option<FaderDiffOverlay>,
    pub revision: u64,
}

impl FaderState {
    pub fn new(spec: FaderSpec, initial_db: f64) -> Result<Self, FaderError> {
        if !initial_db.is_finite() {
            return Err(FaderError::NonFiniteGain(initial_db));
        }
        let clamped = initial_db.clamp(spec.curve.min_db(), spec.curve.max_db());
        Ok(Self {
            spec,
            gain_db: clamped,
            hovered: false,
            active: false,
            focused: false,
            fine_mode: false,
            dragging: false,
            drag_anchor_y: 0.0,
            drag_anchor_norm: 0.0,
            last_pointer_y: 0.0,
            drag_start_db: clamped,
            detent_snapped: false,
            inline_editor: InlineNumericEditorState::new(),
            diff_overlay: None,
            revision: 0,
        })
    }

    pub fn norm(&self) -> f64 {
        self.spec.curve.db_to_norm(self.gain_db)
    }

    pub fn formatted_db(&self) -> String {
        format_decibel(self.gain_db, self.spec.curve.min_db())
    }

    pub fn value_bubble(&self) -> ValueBubbleModel {
        ValueBubbleModel::from_fader(self)
    }

    pub fn set_db(&mut self, gain_db: f64) -> Result<bool, FaderError> {
        if !gain_db.is_finite() {
            return Err(FaderError::NonFiniteGain(gain_db));
        }
        let next = gain_db.clamp(self.spec.curve.min_db(), self.spec.curve.max_db());
        if (next - self.gain_db).abs() <= 1e-9 {
            return Ok(false);
        }
        self.gain_db = next;
        self.revision = self.revision.saturating_add(1);
        Ok(true)
    }

    pub fn set_diff_overlay(&mut self, overlay: Option<FaderDiffOverlay>) {
        self.diff_overlay = overlay;
        self.revision = self.revision.saturating_add(1);
    }

    pub fn begin_drag(&mut self, pointer_y: f32) {
        let safe_y = if pointer_y.is_finite() {
            pointer_y
        } else {
            0.0
        };
        self.dragging = true;
        self.active = true;
        self.fine_mode = false;
        self.drag_anchor_y = safe_y;
        self.last_pointer_y = safe_y;
        self.drag_anchor_norm = self.norm();
        self.drag_start_db = self.gain_db;
        self.detent_snapped = false;
    }

    pub fn drag_to(&mut self, pointer_y: f32, shift_held: bool) -> bool {
        if !self.dragging || !pointer_y.is_finite() {
            return false;
        }
        if self.fine_mode != shift_held {
            self.drag_anchor_y = self.last_pointer_y;
            self.drag_anchor_norm = self.norm();
            self.fine_mode = shift_held;
        }
        self.last_pointer_y = pointer_y;
        let travel_px = f64::from((self.spec.track_height_px - 28.0).max(40.0));
        let divisor = if shift_held {
            travel_px * self.spec.fine_scale
        } else {
            travel_px
        };
        let dy = f64::from(self.drag_anchor_y - pointer_y);
        let raw_norm = (self.drag_anchor_norm + dy / divisor).clamp(0.0, 1.0);
        let unity_norm = self.spec.curve.db_to_norm(FADER_UNITY_DB);
        let detent_norm = f64::from(FADER_UNITY_DETENT_PX) / travel_px;
        let next_norm = if !shift_held && (raw_norm - unity_norm).abs() <= detent_norm {
            self.detent_snapped = true;
            unity_norm
        } else {
            self.detent_snapped = false;
            raw_norm
        };
        let next_db = self.spec.curve.norm_to_db(next_norm);
        if (next_db - self.gain_db).abs() <= 1e-9 {
            return false;
        }
        self.gain_db = next_db;
        self.revision = self.revision.saturating_add(1);
        true
    }

    pub fn end_drag(&mut self) {
        self.dragging = false;
        self.active = false;
        self.fine_mode = false;
        self.detent_snapped = false;
    }

    pub fn apply_wheel(&mut self, wheel_steps: f32, shift_held: bool) -> bool {
        if !wheel_steps.is_finite() || wheel_steps.abs() <= f32::EPSILON {
            return false;
        }
        self.fine_mode = shift_held;
        let step_db = if shift_held {
            1.0 / self.spec.fine_scale
        } else {
            1.0
        };
        let next_db = (self.gain_db + f64::from(wheel_steps) * step_db)
            .clamp(self.spec.curve.min_db(), self.spec.curve.max_db());
        if (next_db - self.gain_db).abs() <= 1e-9 {
            return false;
        }
        self.gain_db = next_db;
        self.revision = self.revision.saturating_add(1);
        true
    }

    pub fn double_click_reset(&mut self) -> bool {
        self.detent_snapped = false;
        if (self.gain_db - self.spec.default_db).abs() <= 1e-9 {
            return false;
        }
        self.gain_db = self.spec.default_db;
        self.revision = self.revision.saturating_add(1);
        true
    }

    pub fn open_inline_edit(&mut self) {
        let text = self.formatted_db();
        self.inline_editor.open(text);
        self.revision = self.revision.saturating_add(1);
    }

    pub fn cancel_inline_edit(&mut self) {
        self.inline_editor.cancel();
        self.revision = self.revision.saturating_add(1);
    }

    pub fn commit_inline_edit(&mut self, raw_text: &str) -> Result<f64, InlineEditError> {
        self.inline_editor.set_draft(raw_text);
        let result = self.inline_editor.commit(
            ParamUnit::Decibel,
            self.spec.curve.min_db(),
            self.spec.curve.max_db(),
        );
        self.revision = self.revision.saturating_add(1);
        match result {
            Ok(parsed) => {
                self.gain_db = parsed;
                Ok(parsed)
            }
            Err(err) => Err(err),
        }
    }

    pub fn cap_rect_for_canvas(&self, canvas_size: Vec2) -> Rect {
        let w = canvas_size.x.max(68.0);
        let h = canvas_size.y.max(120.0);
        let pad_y = 14.0;
        let track_top = pad_y;
        let track_bottom = h - pad_y;
        let center_x = w * 0.5;
        let cap_w = 24.0;
        let cap_h = 18.0;
        let current_y = fader_norm_to_y(self.norm(), track_top, track_bottom);
        Rect::new(
            center_x - cap_w * 0.5,
            current_y - cap_h * 0.5,
            cap_w,
            cap_h,
        )
    }

    pub fn track_slot_rect_for_canvas(&self, canvas_size: Vec2) -> Rect {
        let w = canvas_size.x.max(68.0);
        let h = canvas_size.y.max(120.0);
        let pad_y = 14.0;
        let track_top = pad_y;
        let track_bottom = h - pad_y;
        let center_x = w * 0.5;
        let slot_w = 6.0;
        Rect::new(
            center_x - slot_w * 0.5,
            track_top,
            slot_w,
            track_bottom - track_top,
        )
    }

    pub fn is_point_on_cap_or_slot(&self, point: Vec2, canvas_size: Vec2) -> bool {
        if !point.x.is_finite() || !point.y.is_finite() {
            return false;
        }
        let cap = self.cap_rect_for_canvas(canvas_size);
        let slot = self.track_slot_rect_for_canvas(canvas_size);
        rect_contains(cap, point) || rect_contains(slot, point)
    }

    pub fn double_click_track_at(&mut self, point: Vec2, canvas_size: Vec2) -> bool {
        if !self.is_point_on_cap_or_slot(point, canvas_size) {
            return false;
        }
        self.double_click_reset()
    }
}

fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

pub fn fader_norm_to_y(norm: f64, track_top: f32, track_bottom: f32) -> f32 {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    track_bottom - clamped * (track_bottom - track_top)
}

pub fn build_fader_draw_commands(
    state: &FaderState,
    dark: bool,
    canvas_size: Vec2,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(68.0);
    let h = canvas_size.y.max(120.0);
    let pad_y = 14.0;
    let track_top = pad_y;
    let track_bottom = h - pad_y;
    let center_x = w * 0.5;
    let slot_w = 6.0;
    let cap_w = 24.0;
    let cap_h = 18.0;

    let housing_bg = if dark {
        Draw2dColor::Rgba([22, 26, 34, 255])
    } else {
        Draw2dColor::Rgba([238, 241, 247, 255])
    };
    let housing_border = if state.focused {
        Draw2dColor::Rgba([255, 196, 72, 255])
    } else if dark {
        Draw2dColor::Rgba([52, 60, 76, 255])
    } else {
        Draw2dColor::Rgba([194, 202, 214, 255])
    };
    let slot_fill = if dark {
        Draw2dColor::Rgba([10, 12, 18, 255])
    } else {
        Draw2dColor::Rgba([170, 178, 190, 255])
    };
    let tick_minor = if dark {
        Draw2dColor::Rgba([88, 98, 118, 255])
    } else {
        Draw2dColor::Rgba([138, 148, 164, 255])
    };
    let tick_major = if dark {
        Draw2dColor::Rgba([154, 166, 186, 255])
    } else {
        Draw2dColor::Rgba([78, 88, 104, 255])
    };
    let unity_color = if dark {
        Draw2dColor::Rgba([76, 194, 255, 255])
    } else {
        Draw2dColor::Rgba([20, 112, 204, 255])
    };
    let text_color = if dark {
        Draw2dColor::Rgba([170, 180, 198, 255])
    } else {
        Draw2dColor::Rgba([62, 70, 84, 255])
    };

    let mut cmds = Vec::with_capacity(48);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: housing_bg,
        stroke: housing_border,
        stroke_width: if state.focused { 2.0 } else { 1.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            center_x - slot_w * 0.5,
            track_top,
            slot_w,
            track_bottom - track_top,
        ),
        radii: [3.0; 4],
        fill: slot_fill,
        stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    for tick in &state.spec.ticks {
        let norm = state.spec.curve.db_to_norm(tick.db);
        let y = fader_norm_to_y(norm, track_top, track_bottom);
        let is_unity = (tick.db - FADER_UNITY_DB).abs() < 1e-3;
        let line_color = if is_unity {
            unity_color
        } else if tick.major {
            tick_major
        } else {
            tick_minor
        };
        let tick_len = if is_unity {
            10.0
        } else if tick.major {
            7.0
        } else {
            4.5
        };
        let half_gap = slot_w * 0.5 + 3.0;

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(center_x - half_gap - tick_len, y),
            end: Vec2::new(center_x - half_gap, y),
            color: line_color,
            width: if is_unity { 1.8 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(center_x + half_gap, y),
            end: Vec2::new(center_x + half_gap + tick_len, y),
            color: line_color,
            width: if is_unity { 1.8 } else { 1.0 },
            opacity: 1.0,
        });

        if tick.major {
            cmds.push(Draw2dCommand::text(
                Rect::new(2.0, y - 6.0, 22.0, 12.0),
                tick.label,
                9.0,
                if is_unity { unity_color } else { text_color },
            ));
        }
    }

    let current_y = fader_norm_to_y(state.norm(), track_top, track_bottom);
    if current_y < track_bottom - 1.0 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                center_x - 1.5,
                current_y,
                3.0,
                (track_bottom - current_y).max(0.0),
            ),
            fill: unity_color,
            stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
            stroke_width: 0.0,
            opacity: 0.8,
        });
    }

    if let Some(diff) = state.diff_overlay {
        let before_y = fader_norm_to_y(
            state.spec.curve.db_to_norm(diff.before_db),
            track_top,
            track_bottom,
        );
        let after_y = fader_norm_to_y(
            state.spec.curve.db_to_norm(diff.after_db),
            track_top,
            track_bottom,
        );
        let ghost_top = before_y.min(after_y);
        let ghost_h = (before_y - after_y).abs().max(2.0);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(center_x + slot_w * 0.5 + 1.0, ghost_top, 3.0, ghost_h),
            fill: Draw2dColor::Rgba([245, 178, 56, 200]),
            stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
            stroke_width: 0.0,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(center_x - cap_w * 0.5, before_y - cap_h * 0.5, cap_w, cap_h),
            radii: [3.0; 4],
            fill: Draw2dColor::Rgba([245, 178, 56, 48]),
            stroke: Draw2dColor::Rgba([245, 178, 56, 220]),
            stroke_width: 1.2,
            opacity: 0.85,
        });
    }

    let cap_rect = Rect::new(
        center_x - cap_w * 0.5,
        current_y - cap_h * 0.5,
        cap_w,
        cap_h,
    );
    let (cap_start, cap_end) = if dark {
        ([118, 128, 146, 255], [56, 62, 74, 255])
    } else {
        ([248, 250, 254, 255], [182, 190, 204, 255])
    };
    cmds.push(Draw2dCommand::GradientRect {
        rect: cap_rect,
        direction: GradientDirection::Vertical,
        start_rgba: cap_start,
        end_rgba: cap_end,
        exponent: 1.0,
        radii: [3.5; 4],
        opacity: 1.0,
    });

    let cap_stroke = if state.fine_mode {
        Draw2dColor::Rgba([245, 178, 56, 255])
    } else if state.active || state.hovered {
        unity_color
    } else if dark {
        Draw2dColor::Rgba([144, 154, 172, 255])
    } else {
        Draw2dColor::Rgba([120, 130, 146, 255])
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: cap_rect,
        radii: [3.5; 4],
        fill: Draw2dColor::Rgba([0, 0, 0, 0]),
        stroke: cap_stroke,
        stroke_width: if state.active || state.hovered {
            1.6
        } else {
            1.0
        },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cap_rect.origin.x + 2.0, cap_rect.origin.y + 1.5),
        end: Vec2::new(
            cap_rect.origin.x + cap_rect.size.x - 2.0,
            cap_rect.origin.y + 1.5,
        ),
        color: Draw2dColor::Rgba([255, 255, 255, 160]),
        width: 1.0,
        opacity: 0.85,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cap_rect.origin.x + 3.0, current_y),
        end: Vec2::new(cap_rect.origin.x + cap_rect.size.x - 3.0, current_y),
        color: if dark {
            Draw2dColor::Rgba([18, 22, 28, 255])
        } else {
            Draw2dColor::Rgba([40, 48, 60, 255])
        },
        width: 2.0,
        opacity: 1.0,
    });

    cmds
}

pub fn build_fader_widget(state: &FaderState, dark: bool, view: &mut ViewBuilder<'_>) {
    let widget_id = state.spec.id;
    let value_text = state.formatted_db();
    let acc_name = format_fader_accessible_name(&state.spec.label, &value_text, state.fine_mode);
    let container_w = state.spec.width_px.max(96.0);

    let col_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(container_w))
        .gap(4.0);
    view.container(widget_id, col_desc, |col| {
        col.text(
            widget_id ^ 0x4641_4445_0001,
            state.spec.label.clone(),
            TextStyle::sized(11.5),
        );

        let canvas_size = Vec2::new(state.spec.width_px, state.spec.track_height_px);
        let cmds = build_fader_draw_commands(state, dark, canvas_size);
        let canvas_key = widget_id ^ 0x4641_4445_0002;
        col.canvas_draw_list(canvas_key, Some(canvas_size), cmds);
        col.declare_semantic(canvas_key, Role::Slider, acc_name);

        if state.inline_editor.active {
            build_inline_numeric_editor_for_target(
                widget_id,
                InlineEditTarget::Fader,
                &state.inline_editor,
                container_w,
                col,
            );
        } else {
            let edit_btn = ButtonDesc::new(Rect::ZERO, value_text.clone())
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(format_fader_edit_accessible_name(
                    &state.spec.label,
                    &value_text,
                ));
            col.button_action(
                widget_id ^ 0x4641_4445_0003,
                edit_btn,
                AudioWidgetAction::OpenFaderInlineEdit { widget_id },
            );

            if let Some(err) = &state.inline_editor.last_error {
                col.text(
                    widget_id ^ 0x4641_4445_0005,
                    err.clone(),
                    TextStyle::sized(10.0),
                );
            }
        }

        if let Some(diff) = state.diff_overlay {
            col.badge(
                widget_id ^ 0x4641_4445_0004,
                BadgeDesc::label(format_fader_diff_badge(
                    diff.before_db,
                    diff.after_db,
                    state.spec.curve.min_db(),
                )),
            );
        }
    });

    let bubble = state.value_bubble();
    if bubble.visible {
        let anchor_rect = view
            .widget_rect(widget_id)
            .unwrap_or_else(|| Rect::new(0.0, 0.0, container_w, state.spec.track_height_px + 48.0));
        let viewport = view.viewport_rect();
        build_value_bubble_overlay(&bubble, anchor_rect, viewport, dark, view);
    }
}
