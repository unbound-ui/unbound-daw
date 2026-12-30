use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, Role};

use crate::views::design_system::layout_tokens::{ElevationCard, RadiusScale, SpacingScale};
use crate::views::design_system::typography::{TypographyRole, tabular_text_style, text_style};
use crate::views::studio_theme::preset::StudioThemeId;

pub const SHIFT_FINE_SCALE: f32 = 0.1;
pub const DOUBLE_CLICK_RESET_WINDOW_MS: u64 = 350;
pub const TOOLTIP_SHOW_DELAY_MS: u64 = 350;
pub const PEAK_HOLD_DURATION_MS: u64 = 1500;
pub const PEAK_DECAY_RATE_DB_PER_SEC: f32 = 18.0;
pub const PEAK_FLOOR_DB: f32 = -96.0;

pub const COPY_DEFAULT_GESTURE_HINT: &str = "双击复位 · 按住 Shift 10× 精调";

pub fn apply_shift_fine_delta(raw_delta: f32, shift_held: bool) -> f32 {
    if !raw_delta.is_finite() {
        return 0.0;
    }
    if shift_held {
        raw_delta * SHIFT_FINE_SCALE
    } else {
        raw_delta
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FineDragAnchor {
    anchor_pointer: f32,
    anchor_value: f32,
    current_value: f32,
    min_value: f32,
    max_value: f32,
    units_per_px: f32,
    fine_mode: bool,
}

impl FineDragAnchor {
    pub fn begin(
        pointer_pos: f32,
        current_value: f32,
        min_value: f32,
        max_value: f32,
        units_per_px: f32,
        fine_mode: bool,
    ) -> Self {
        let (lo, hi) = if min_value <= max_value {
            (min_value, max_value)
        } else {
            (max_value, min_value)
        };
        let sanitized_pointer = if pointer_pos.is_finite() {
            pointer_pos
        } else {
            0.0
        };
        let sanitized_val = if current_value.is_finite() {
            current_value.clamp(lo, hi)
        } else {
            lo
        };
        let sanitized_rate = if units_per_px.is_finite() {
            units_per_px
        } else {
            0.0
        };
        Self {
            anchor_pointer: sanitized_pointer,
            anchor_value: sanitized_val,
            current_value: sanitized_val,
            min_value: lo,
            max_value: hi,
            units_per_px: sanitized_rate,
            fine_mode,
        }
    }

    pub fn update(&mut self, pointer_pos: f32, fine_mode: bool) -> f32 {
        if !pointer_pos.is_finite() {
            return self.current_value;
        }
        if fine_mode != self.fine_mode {
            let prev_delta = pointer_pos - self.anchor_pointer;
            let prev_scaled =
                apply_shift_fine_delta(prev_delta * self.units_per_px, self.fine_mode);
            let reconciled =
                (self.anchor_value + prev_scaled).clamp(self.min_value, self.max_value);
            self.anchor_pointer = pointer_pos;
            self.anchor_value = reconciled;
            self.current_value = reconciled;
            self.fine_mode = fine_mode;
            return self.current_value;
        }
        let delta_px = pointer_pos - self.anchor_pointer;
        let scaled = apply_shift_fine_delta(delta_px * self.units_per_px, self.fine_mode);
        self.current_value = (self.anchor_value + scaled).clamp(self.min_value, self.max_value);
        self.current_value
    }

    pub const fn value(&self) -> f32 {
        self.current_value
    }

    pub const fn is_fine_mode(&self) -> bool {
        self.fine_mode
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoverTooltipDesc {
    pub parameter_name: String,
    pub formatted_value: String,
    pub gesture_hint: String,
}

impl HoverTooltipDesc {
    pub fn new(parameter_name: impl Into<String>, formatted_value: impl Into<String>) -> Self {
        Self {
            parameter_name: parameter_name.into(),
            formatted_value: formatted_value.into(),
            gesture_hint: COPY_DEFAULT_GESTURE_HINT.to_string(),
        }
    }

    pub fn with_gesture_hint(mut self, gesture_hint: impl Into<String>) -> Self {
        self.gesture_hint = gesture_hint.into();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HoverTooltipController {
    active_target_key: Option<u64>,
    hover_elapsed_ms: u64,
    visible: bool,
    continuous_session_active: bool,
    desc: Option<HoverTooltipDesc>,
}

impl HoverTooltipController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_pointer_enter(&mut self, target_key: u64, desc: HoverTooltipDesc) {
        let switched_target = self.active_target_key != Some(target_key);
        self.active_target_key = Some(target_key);
        self.desc = Some(desc);
        if self.continuous_session_active {
            self.visible = true;
            self.hover_elapsed_ms = TOOLTIP_SHOW_DELAY_MS;
        } else if switched_target {
            self.hover_elapsed_ms = 0;
            self.visible = false;
        }
    }

    pub fn on_value_changed(&mut self, formatted_value: impl Into<String>) {
        if let Some(desc) = &mut self.desc {
            desc.formatted_value = formatted_value.into();
        }
    }

    pub fn tick(&mut self, delta_ms: u64) -> bool {
        if self.active_target_key.is_none() {
            return false;
        }
        self.hover_elapsed_ms = self.hover_elapsed_ms.saturating_add(delta_ms);
        if self.hover_elapsed_ms >= TOOLTIP_SHOW_DELAY_MS {
            self.visible = true;
            self.continuous_session_active = true;
        }
        self.visible
    }

    pub fn on_pointer_leave(&mut self) {
        self.active_target_key = None;
        self.hover_elapsed_ms = 0;
        self.visible = false;
        self.continuous_session_active = false;
        self.desc = None;
    }

    pub fn active_desc(&self) -> Option<&HoverTooltipDesc> {
        if self.visible {
            self.desc.as_ref()
        } else {
            None
        }
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    pub const fn active_target_key(&self) -> Option<u64> {
        self.active_target_key
    }
}

pub fn build_tooltip_overlay(
    key: u64,
    desc: &HoverTooltipDesc,
    theme_id: StudioThemeId,
    view: &mut ViewBuilder<'_>,
) {
    let card = ElevationCard::overlay()
        .with_theme(theme_id)
        .with_spacing(SpacingScale::Standard)
        .with_radius(RadiusScale::Overlay)
        .with_width(Dim::AUTO);
    card.build(key, view, |tooltip| {
        let header_row = ElevationCard::overlay()
            .with_theme(theme_id)
            .with_spacing(SpacingScale::Compact)
            .with_border_width(0.0)
            .row();
        header_row.build(key ^ 0x101, tooltip, |row| {
            row.text(
                key ^ 0x102,
                desc.parameter_name.clone(),
                text_style(TypographyRole::CaptionLabel),
            );
            row.text(
                key ^ 0x103,
                desc.formatted_value.clone(),
                tabular_text_style(TypographyRole::MicroReadout),
            );
        });
        if !desc.gesture_hint.is_empty() {
            tooltip.text(
                key ^ 0x104,
                desc.gesture_hint.clone(),
                text_style(TypographyRole::CaptionLabel),
            );
        }
        tooltip.declare_semantic(
            key,
            Role::Tooltip,
            format!("{}：{}", desc.parameter_name, desc.formatted_value),
        );
    });
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakHoldBallistics {
    current_peak_db: f64,
    hold_remaining_ms: f64,
    floor_db: f64,
    hold_duration_ms: f64,
    decay_rate_db_per_sec: f64,
}

impl Default for PeakHoldBallistics {
    fn default() -> Self {
        Self::new()
    }
}

impl PeakHoldBallistics {
    pub const fn new() -> Self {
        Self {
            current_peak_db: PEAK_FLOOR_DB as f64,
            hold_remaining_ms: 0.0,
            floor_db: PEAK_FLOOR_DB as f64,
            hold_duration_ms: PEAK_HOLD_DURATION_MS as f64,
            decay_rate_db_per_sec: PEAK_DECAY_RATE_DB_PER_SEC as f64,
        }
    }

    pub fn with_config(floor_db: f32, hold_duration_ms: u64, decay_rate_db_per_sec: f32) -> Self {
        let floor = if floor_db.is_finite() {
            f64::from(floor_db)
        } else {
            f64::from(PEAK_FLOOR_DB)
        };
        let decay = if decay_rate_db_per_sec.is_finite() && decay_rate_db_per_sec > 0.0 {
            f64::from(decay_rate_db_per_sec)
        } else {
            f64::from(PEAK_DECAY_RATE_DB_PER_SEC)
        };
        Self {
            current_peak_db: floor,
            hold_remaining_ms: 0.0,
            floor_db: floor,
            hold_duration_ms: hold_duration_ms as f64,
            decay_rate_db_per_sec: decay,
        }
    }

    pub fn update(&mut self, sample_db: f32, delta_ms: f32) -> f32 {
        let sample = if sample_db.is_finite() {
            f64::from(sample_db).max(self.floor_db)
        } else {
            self.floor_db
        };
        let dt_ms = if delta_ms.is_finite() && delta_ms > 0.0 {
            f64::from(delta_ms)
        } else {
            0.0
        };

        if sample >= self.current_peak_db {
            self.current_peak_db = sample;
            self.hold_remaining_ms = self.hold_duration_ms;
            return self.current_peak_db as f32;
        }

        if dt_ms > 0.0 {
            if self.hold_remaining_ms >= dt_ms {
                self.hold_remaining_ms -= dt_ms;
            } else {
                let decay_ms = dt_ms - self.hold_remaining_ms;
                self.hold_remaining_ms = 0.0;
                let drop_db = self.decay_rate_db_per_sec * (decay_ms / 1000.0);
                self.current_peak_db = (self.current_peak_db - drop_db)
                    .max(sample)
                    .max(self.floor_db);
            }
        }

        self.current_peak_db as f32
    }

    pub fn reset(&mut self) {
        self.current_peak_db = self.floor_db;
        self.hold_remaining_ms = 0.0;
    }

    pub const fn peak_db(&self) -> f32 {
        self.current_peak_db as f32
    }

    pub fn is_holding(&self) -> bool {
        self.hold_remaining_ms > 0.0
    }

    pub const fn hold_remaining_ms(&self) -> f32 {
        self.hold_remaining_ms as f32
    }

    pub fn normalized_level(&self, min_db: f32, max_db: f32) -> f32 {
        if !min_db.is_finite() || !max_db.is_finite() || (max_db - min_db).abs() < f32::EPSILON {
            return 0.0;
        }
        ((self.peak_db() - min_db) / (max_db - min_db)).clamp(0.0, 1.0)
    }
}
