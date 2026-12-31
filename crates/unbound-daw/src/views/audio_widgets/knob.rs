use std::f32::consts::PI;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::audio_widgets::AudioWidgetAction;
use crate::views::audio_widgets::copy::{format_knob_accessible_name, format_knob_value};
use crate::views::audio_widgets::inline_edit::{
    InlineEditError, InlineNumericEditorState, ParamUnit, build_inline_numeric_editor,
};
use crate::views::audio_widgets::value_bubble::{ValueBubbleModel, build_value_bubble_overlay};
use crate::views::studio_theme::TRANSPARENT;

pub const KNOB_ARC_START_DEG: f32 = 135.0;
pub const KNOB_ARC_SWEEP_DEG: f32 = 270.0;
pub const KNOB_ARC_SEGMENTS: usize = 36;
pub const KNOB_DRAG_FULL_RANGE_PX: f32 = 160.0;
pub const KNOB_FINE_PRECISION_SCALE: f64 = 10.0;
pub const KNOB_CENTER_DETENT_PX: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KnobMode {
    Unipolar,
    Bipolar { center_value: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnobModulationKind {
    Modulation,
    Automation,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KnobModulationArc {
    pub amount_norm: f64,
    pub kind: KnobModulationKind,
}

impl KnobModulationArc {
    pub fn target_norm(&self, base_norm: f64) -> f64 {
        if !self.amount_norm.is_finite() || !base_norm.is_finite() {
            return base_norm.clamp(0.0, 1.0);
        }
        (base_norm + self.amount_norm).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnobKeyCommand {
    StepUp,
    StepDown,
    Reset,
}

#[derive(Debug, Clone, PartialEq)]
pub enum KnobError {
    NonFiniteRange,
    InvalidRange {
        min: f64,
        max: f64,
    },
    DefaultOutOfRange {
        default_value: f64,
        min: f64,
        max: f64,
    },
    CenterOutOfRange {
        center_value: f64,
        min: f64,
        max: f64,
    },
    InvalidFineScale(f64),
    InvalidWheelStep(f64),
    NonFiniteValue(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct KnobSpec {
    pub id: u64,
    pub label: String,
    pub unit: ParamUnit,
    pub mode: KnobMode,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub wheel_step_norm: f64,
    pub fine_scale: f64,
    pub diameter_px: f32,
}

impl KnobSpec {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: u64,
        label: impl Into<String>,
        unit: ParamUnit,
        mode: KnobMode,
        min_value: f64,
        max_value: f64,
        default_value: f64,
        wheel_step_norm: f64,
        fine_scale: f64,
        diameter_px: f32,
    ) -> Result<Self, KnobError> {
        if !min_value.is_finite() || !max_value.is_finite() {
            return Err(KnobError::NonFiniteRange);
        }
        if min_value >= max_value {
            return Err(KnobError::InvalidRange {
                min: min_value,
                max: max_value,
            });
        }
        if !default_value.is_finite() || default_value < min_value || default_value > max_value {
            return Err(KnobError::DefaultOutOfRange {
                default_value,
                min: min_value,
                max: max_value,
            });
        }
        if let KnobMode::Bipolar { center_value } = mode
            && (!center_value.is_finite() || center_value < min_value || center_value > max_value)
        {
            return Err(KnobError::CenterOutOfRange {
                center_value,
                min: min_value,
                max: max_value,
            });
        }
        if !fine_scale.is_finite() || fine_scale < 1.0 {
            return Err(KnobError::InvalidFineScale(fine_scale));
        }
        if !wheel_step_norm.is_finite() || wheel_step_norm <= 0.0 || wheel_step_norm > 1.0 {
            return Err(KnobError::InvalidWheelStep(wheel_step_norm));
        }
        Ok(Self {
            id,
            label: label.into(),
            unit,
            mode,
            min_value,
            max_value,
            default_value,
            wheel_step_norm,
            fine_scale,
            diameter_px: diameter_px.clamp(36.0, 96.0),
        })
    }

    pub fn value_to_norm(&self, value: f64) -> f64 {
        if !value.is_finite() {
            return self.value_to_norm(self.default_value);
        }
        let span = self.max_value - self.min_value;
        ((value.clamp(self.min_value, self.max_value) - self.min_value) / span).clamp(0.0, 1.0)
    }

    pub fn norm_to_value(&self, norm: f64) -> f64 {
        if !norm.is_finite() {
            return self.default_value;
        }
        let clamped = norm.clamp(0.0, 1.0);
        self.min_value + clamped * (self.max_value - self.min_value)
    }

    pub fn center_norm(&self) -> f64 {
        match self.mode {
            KnobMode::Unipolar => 0.0,
            KnobMode::Bipolar { center_value } => self.value_to_norm(center_value),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct KnobInteractionState {
    pub hovered: bool,
    pub active: bool,
    pub focused: bool,
    pub fine_mode: bool,
    pub dragging: bool,
    pub drag_anchor_y: f32,
    pub drag_anchor_norm: f64,
    pub last_pointer_y: f32,
    pub drag_start_value: f64,
    pub detent_snapped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KnobState {
    pub spec: KnobSpec,
    pub value: f64,
    pub interaction: KnobInteractionState,
    pub inline_editor: InlineNumericEditorState,
    pub modulation_arc: Option<KnobModulationArc>,
    pub revision: u64,
}

impl KnobState {
    pub fn new(spec: KnobSpec, initial_value: f64) -> Result<Self, KnobError> {
        if !initial_value.is_finite() {
            return Err(KnobError::NonFiniteValue(initial_value));
        }
        let clamped = initial_value.clamp(spec.min_value, spec.max_value);
        Ok(Self {
            spec,
            value: clamped,
            interaction: KnobInteractionState {
                drag_start_value: clamped,
                ..KnobInteractionState::default()
            },
            inline_editor: InlineNumericEditorState::new(),
            modulation_arc: None,
            revision: 0,
        })
    }

    pub fn norm(&self) -> f64 {
        self.spec.value_to_norm(self.value)
    }

    pub fn formatted_value(&self) -> String {
        format_knob_value(
            self.value,
            self.spec.unit,
            self.spec.min_value,
            self.spec.max_value,
        )
    }

    pub fn value_bubble(&self) -> ValueBubbleModel {
        ValueBubbleModel::from_knob(self)
    }

    pub fn set_modulation_arc(&mut self, arc: Option<KnobModulationArc>) {
        self.modulation_arc = arc;
        self.revision = self.revision.saturating_add(1);
    }

    pub fn set_value(&mut self, value: f64) -> Result<bool, KnobError> {
        if !value.is_finite() {
            return Err(KnobError::NonFiniteValue(value));
        }
        let next = value.clamp(self.spec.min_value, self.spec.max_value);
        if (next - self.value).abs() <= 1e-9 {
            return Ok(false);
        }
        self.value = next;
        self.revision = self.revision.saturating_add(1);
        Ok(true)
    }

    pub fn begin_drag(&mut self, pointer_y: f32) {
        let safe_y = if pointer_y.is_finite() {
            pointer_y
        } else {
            0.0
        };
        self.interaction.dragging = true;
        self.interaction.active = true;
        self.interaction.fine_mode = false;
        self.interaction.drag_anchor_y = safe_y;
        self.interaction.last_pointer_y = safe_y;
        self.interaction.drag_anchor_norm = self.norm();
        self.interaction.drag_start_value = self.value;
        self.interaction.detent_snapped = false;
    }

    pub fn drag_to(&mut self, pointer_y: f32, shift_held: bool) -> bool {
        if !self.interaction.dragging || !pointer_y.is_finite() {
            return false;
        }
        if self.interaction.fine_mode != shift_held {
            self.interaction.drag_anchor_y = self.interaction.last_pointer_y;
            self.interaction.drag_anchor_norm = self.norm();
            self.interaction.fine_mode = shift_held;
        }
        self.interaction.last_pointer_y = pointer_y;
        let dy = f64::from(self.interaction.drag_anchor_y - pointer_y);
        let divisor = if shift_held {
            f64::from(KNOB_DRAG_FULL_RANGE_PX) * self.spec.fine_scale
        } else {
            f64::from(KNOB_DRAG_FULL_RANGE_PX)
        };
        let raw_norm = (self.interaction.drag_anchor_norm + dy / divisor).clamp(0.0, 1.0);
        let next_norm = if !shift_held && matches!(self.spec.mode, KnobMode::Bipolar { .. }) {
            let center_norm = self.spec.center_norm();
            let detent_norm = f64::from(KNOB_CENTER_DETENT_PX) / f64::from(KNOB_DRAG_FULL_RANGE_PX);
            if (raw_norm - center_norm).abs() <= detent_norm {
                self.interaction.detent_snapped = true;
                center_norm
            } else {
                self.interaction.detent_snapped = false;
                raw_norm
            }
        } else {
            self.interaction.detent_snapped = false;
            raw_norm
        };
        let next_value = self.spec.norm_to_value(next_norm);
        if (next_value - self.value).abs() <= 1e-9 {
            return false;
        }
        self.value = next_value;
        self.revision = self.revision.saturating_add(1);
        true
    }

    pub fn drag_by_delta(&mut self, delta_y: f32, shift_held: bool) -> bool {
        if !delta_y.is_finite() {
            return false;
        }
        self.interaction.fine_mode = shift_held;
        let divisor = if shift_held {
            f64::from(KNOB_DRAG_FULL_RANGE_PX) * self.spec.fine_scale
        } else {
            f64::from(KNOB_DRAG_FULL_RANGE_PX)
        };
        let next_norm = (self.norm() + f64::from(-delta_y) / divisor).clamp(0.0, 1.0);
        let next_value = self.spec.norm_to_value(next_norm);
        if (next_value - self.value).abs() <= 1e-9 {
            return false;
        }
        self.value = next_value;
        self.revision = self.revision.saturating_add(1);
        true
    }

    pub fn end_drag(&mut self) {
        self.interaction.dragging = false;
        self.interaction.active = false;
        self.interaction.fine_mode = false;
        self.interaction.detent_snapped = false;
    }

    pub fn apply_wheel(&mut self, wheel_steps: f32, shift_held: bool) -> bool {
        if !wheel_steps.is_finite() || wheel_steps.abs() <= f32::EPSILON {
            return false;
        }
        self.interaction.fine_mode = shift_held;
        let step = if shift_held {
            self.spec.wheel_step_norm / self.spec.fine_scale
        } else {
            self.spec.wheel_step_norm
        };
        let next_norm = (self.norm() + f64::from(wheel_steps) * step).clamp(0.0, 1.0);
        let next_value = self.spec.norm_to_value(next_norm);
        if (next_value - self.value).abs() <= 1e-9 {
            return false;
        }
        self.value = next_value;
        self.revision = self.revision.saturating_add(1);
        true
    }

    pub fn apply_key(&mut self, command: KnobKeyCommand, shift_held: bool) -> bool {
        match command {
            KnobKeyCommand::StepUp => self.apply_wheel(1.0, shift_held),
            KnobKeyCommand::StepDown => self.apply_wheel(-1.0, shift_held),
            KnobKeyCommand::Reset => {
                self.interaction.detent_snapped = false;
                self.double_click_reset()
            }
        }
    }

    pub fn double_click_reset(&mut self) -> bool {
        if (self.value - self.spec.default_value).abs() <= 1e-9 {
            return false;
        }
        self.value = self.spec.default_value;
        self.revision = self.revision.saturating_add(1);
        true
    }

    pub fn open_inline_edit(&mut self) {
        let text = self.formatted_value();
        self.inline_editor.open(text);
        self.revision = self.revision.saturating_add(1);
    }

    pub fn cancel_inline_edit(&mut self) {
        self.inline_editor.cancel();
        self.revision = self.revision.saturating_add(1);
    }

    pub fn commit_inline_edit(&mut self, raw_text: &str) -> Result<f64, InlineEditError> {
        self.inline_editor.set_draft(raw_text);
        let result =
            self.inline_editor
                .commit(self.spec.unit, self.spec.min_value, self.spec.max_value);
        self.revision = self.revision.saturating_add(1);
        match result {
            Ok(parsed) => {
                self.value = parsed;
                Ok(parsed)
            }
            Err(err) => Err(err),
        }
    }
}

pub fn knob_norm_to_angle_rad(norm: f64) -> f32 {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let deg = KNOB_ARC_START_DEG + clamped * KNOB_ARC_SWEEP_DEG;
    deg * (PI / 180.0)
}

pub fn sample_knob_arc_points(
    center: Vec2,
    radius: f32,
    start_norm: f64,
    end_norm: f64,
    segments: usize,
) -> Vec<Vec2> {
    let steps = segments.max(2);
    let a0 = knob_norm_to_angle_rad(start_norm);
    let a1 = knob_norm_to_angle_rad(end_norm);
    let mut pts = Vec::with_capacity(steps + 1);
    for idx in 0..=steps {
        let t = idx as f32 / steps as f32;
        let angle = a0 + (a1 - a0) * t;
        pts.push(Vec2::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        ));
    }
    pts
}

pub fn build_knob_draw_commands(
    state: &KnobState,
    dark: bool,
    canvas_size: Vec2,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(40.0);
    let h = canvas_size.y.max(40.0);
    let center = Vec2::new(w * 0.5, h * 0.5);
    let outer_radius = (w.min(h) * 0.5 - 5.0).max(14.0);
    let arc_radius = outer_radius;
    let body_radius = (outer_radius - 6.0).max(10.0);

    let track_color = if dark {
        Draw2dColor::Rgba([48, 54, 68, 255])
    } else {
        Draw2dColor::Rgba([206, 212, 224, 255])
    };
    let fill_color = if state.interaction.fine_mode {
        Draw2dColor::Rgba([245, 178, 56, 255])
    } else if dark {
        Draw2dColor::Rgba([64, 178, 255, 255])
    } else {
        Draw2dColor::Rgba([24, 118, 210, 255])
    };
    let body_fill = if dark {
        Draw2dColor::Rgba([34, 39, 50, 255])
    } else {
        Draw2dColor::Rgba([242, 245, 250, 255])
    };
    let body_stroke = if state.interaction.active || state.interaction.hovered {
        fill_color
    } else if dark {
        Draw2dColor::Rgba([76, 86, 106, 255])
    } else {
        Draw2dColor::Rgba([162, 172, 188, 255])
    };
    let pointer_color = if dark {
        Draw2dColor::Rgba([240, 246, 255, 255])
    } else {
        Draw2dColor::Rgba([24, 32, 46, 255])
    };

    let mut cmds = Vec::with_capacity(14);

    if state.interaction.hovered || state.interaction.active || state.interaction.focused {
        let halo_color = if state.interaction.focused {
            Draw2dColor::Rgba([255, 196, 72, 180])
        } else {
            fill_color
        };
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: outer_radius + 3.0,
            fill: TRANSPARENT,
            stroke: halo_color,
            stroke_width: if state.interaction.focused { 2.0 } else { 1.5 },
            opacity: if state.interaction.active { 0.85 } else { 0.55 },
        });
    }

    let track_pts = sample_knob_arc_points(center, arc_radius, 0.0, 1.0, KNOB_ARC_SEGMENTS);
    cmds.push(Draw2dCommand::Polyline {
        points: track_pts,
        color: track_color,
        width: 3.5,
        closed: false,
        opacity: 1.0,
    });

    let current_norm = state.norm();
    let (arc_start, arc_end) = match state.spec.mode {
        KnobMode::Unipolar => (0.0, current_norm),
        KnobMode::Bipolar { .. } => {
            let mid = state.spec.center_norm();
            if current_norm >= mid {
                (mid, current_norm)
            } else {
                (current_norm, mid)
            }
        }
    };

    if (arc_end - arc_start).abs() > 1e-4 {
        let fill_pts = sample_knob_arc_points(
            center,
            arc_radius,
            arc_start,
            arc_end,
            ((arc_end - arc_start).abs() * KNOB_ARC_SEGMENTS as f64)
                .ceil()
                .max(4.0) as usize,
        );
        cmds.push(Draw2dCommand::Polyline {
            points: fill_pts,
            color: fill_color,
            width: 3.8,
            closed: false,
            opacity: 1.0,
        });
    }

    if let Some(mod_arc) = state.modulation_arc {
        let target_norm = mod_arc.target_norm(current_norm);
        if (target_norm - current_norm).abs() > 1e-4 {
            let (mod_start, mod_end) = if target_norm >= current_norm {
                (current_norm, target_norm)
            } else {
                (target_norm, current_norm)
            };
            let mod_color = match mod_arc.kind {
                KnobModulationKind::Modulation => {
                    if dark {
                        Draw2dColor::Rgba([72, 232, 184, 240])
                    } else {
                        Draw2dColor::Rgba([16, 158, 120, 240])
                    }
                }
                KnobModulationKind::Automation => {
                    if dark {
                        Draw2dColor::Rgba([196, 124, 255, 240])
                    } else {
                        Draw2dColor::Rgba([138, 66, 214, 240])
                    }
                }
            };
            let mod_pts = sample_knob_arc_points(
                center,
                arc_radius + 3.2,
                mod_start,
                mod_end,
                ((mod_end - mod_start).abs() * KNOB_ARC_SEGMENTS as f64)
                    .ceil()
                    .max(4.0) as usize,
            );
            cmds.push(Draw2dCommand::Polyline {
                points: mod_pts,
                color: mod_color,
                width: 2.2,
                closed: false,
                opacity: 0.95,
            });
        }
    }

    if let KnobMode::Bipolar { .. } = state.spec.mode {
        let mid_angle = knob_norm_to_angle_rad(state.spec.center_norm());
        let inner = arc_radius - 3.5;
        let outer = arc_radius + 3.5;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(
                center.x + inner * mid_angle.cos(),
                center.y + inner * mid_angle.sin(),
            ),
            end: Vec2::new(
                center.x + outer * mid_angle.cos(),
                center.y + outer * mid_angle.sin(),
            ),
            color: pointer_color,
            width: 1.5,
            opacity: 0.8,
        });
    }

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: body_radius,
        fill: body_fill,
        stroke: body_stroke,
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let angle = knob_norm_to_angle_rad(current_norm);
    let ptr_inner = body_radius * 0.25;
    let ptr_outer = body_radius - 2.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(
            center.x + ptr_inner * angle.cos(),
            center.y + ptr_inner * angle.sin(),
        ),
        end: Vec2::new(
            center.x + ptr_outer * angle.cos(),
            center.y + ptr_outer * angle.sin(),
        ),
        color: pointer_color,
        width: 2.4,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: 2.5,
        fill: fill_color,
        stroke: TRANSPARENT,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds
}

pub fn build_knob_widget(state: &KnobState, dark: bool, view: &mut ViewBuilder<'_>) {
    let widget_id = state.spec.id;
    let canvas_dim = state.spec.diameter_px + 12.0;
    let container_width = canvas_dim.max(124.0);
    let value_text = state.formatted_value();
    let acc_name =
        format_knob_accessible_name(&state.spec.label, &value_text, state.interaction.fine_mode);

    let col_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(container_width))
        .gap(4.0);
    view.container(widget_id, col_desc, |col| {
        col.text(
            widget_id ^ 0x4B4E_4F42_0001,
            state.spec.label.clone(),
            TextStyle::sized(11.5),
        );

        let canvas_size = Vec2::new(canvas_dim, canvas_dim);
        let cmds = build_knob_draw_commands(state, dark, canvas_size);
        let canvas_key = widget_id ^ 0x4B4E_4F42_0002;
        col.canvas_draw_list(canvas_key, Some(canvas_size), cmds);
        col.declare_semantic(canvas_key, Role::Slider, acc_name);

        if state.inline_editor.active {
            build_inline_numeric_editor(widget_id, &state.inline_editor, container_width, col);
        } else {
            let value_btn = ButtonDesc::new(Rect::ZERO, value_text.clone())
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(format!("编辑{}数值，当前为 {value_text}", state.spec.label));
            col.button_action(
                widget_id ^ 0x4B4E_4F42_0003,
                value_btn,
                AudioWidgetAction::OpenKnobInlineEdit { widget_id },
            );

            if let Some(err) = &state.inline_editor.last_error {
                col.text(
                    widget_id ^ 0x4B4E_4F42_0005,
                    err.clone(),
                    TextStyle::sized(10.0),
                );
            }
        }
    });

    let bubble = state.value_bubble();
    if bubble.visible {
        let anchor_rect = view
            .widget_rect(widget_id)
            .unwrap_or_else(|| Rect::new(0.0, 0.0, container_width, canvas_dim + 42.0));
        let viewport = view.viewport_rect();
        build_value_bubble_overlay(&bubble, anchor_rect, viewport, dark, view);
    }
}
