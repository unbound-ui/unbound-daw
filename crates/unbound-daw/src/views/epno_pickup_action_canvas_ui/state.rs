use crate::views::studio_theme::ssot::DawThemeId;

pub const EPNO_W4_PRIMITIVE_BUDGET: usize = 1300;
pub const EPNO_PICKUP_CURVE_POINTS: usize = 64;
pub const EPNO_VELOCITY_CURVE_POINTS: usize = 32;
pub const EPNO_HARMONIC_COUNT: usize = 8;

pub const EPNO_MIN_HORIZONTAL_OFFSET: f32 = -1.0;
pub const EPNO_MAX_HORIZONTAL_OFFSET: f32 = 1.0;
pub const EPNO_MIN_VERTICAL_DISTANCE: f32 = 0.1;
pub const EPNO_MAX_VERTICAL_DISTANCE: f32 = 1.0;

pub const KEY_EPNO_CANVAS_ROOT: u64 = 0x4550_4E4F_5734_0001;
pub const KEY_EPNO_CANVAS_DRAW: u64 = 0x4550_4E4F_5734_0002;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EpnoCanvasModelKind {
    #[default]
    Stage1973Tine,
    MarkI1978Bark,
    Reed200AClassic,
    ClavinetD6Funk,
}

impl EpnoCanvasModelKind {
    pub const ALL: [Self; 4] = [
        Self::Stage1973Tine,
        Self::MarkI1978Bark,
        Self::Reed200AClassic,
        Self::ClavinetD6Funk,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Stage1973Tine => 0,
            Self::MarkI1978Bark => 1,
            Self::Reed200AClassic => 2,
            Self::ClavinetD6Funk => 3,
        }
    }

    #[must_use]
    pub const fn dipole_gain_scale(self) -> f32 {
        match self {
            Self::Stage1973Tine => 1.0,
            Self::MarkI1978Bark => 1.38,
            Self::Reed200AClassic => 1.18,
            Self::ClavinetD6Funk => 1.55,
        }
    }

    #[must_use]
    pub const fn asymmetry_factor(self) -> f32 {
        match self {
            Self::Stage1973Tine => 0.25,
            Self::MarkI1978Bark => 0.42,
            Self::Reed200AClassic => -0.18,
            Self::ClavinetD6Funk => 0.56,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EpnoCanvasTelemetry {
    pub tine_displacement: f32,
    pub harmonic_levels: [f32; EPNO_HARMONIC_COUNT],
    pub tremolo_phase_rad: f32,
    pub active_voices: u8,
    pub bark_intensity: f32,
    pub output_peak_l: f32,
    pub output_peak_r: f32,
}

impl Default for EpnoCanvasTelemetry {
    fn default() -> Self {
        Self {
            tine_displacement: 0.46,
            harmonic_levels: [0.92, 0.68, 0.52, 0.38, 0.29, 0.22, 0.16, 0.11],
            tremolo_phase_rad: 0.78,
            active_voices: 6,
            bark_intensity: 0.58,
            output_peak_l: 0.76,
            output_peak_r: 0.64,
        }
    }
}

impl EpnoCanvasTelemetry {
    #[must_use]
    pub fn sanitized(self) -> Self {
        let mut harmonic_levels = self.harmonic_levels;
        for level in &mut harmonic_levels {
            *level = clamp_unit(*level, 0.0);
        }
        Self {
            tine_displacement: clamp_signed_unit(self.tine_displacement, 0.0),
            harmonic_levels,
            tremolo_phase_rad: if self.tremolo_phase_rad.is_finite() {
                self.tremolo_phase_rad.rem_euclid(std::f32::consts::TAU)
            } else {
                0.0
            },
            active_voices: self.active_voices.min(32),
            bark_intensity: clamp_unit(self.bark_intensity, 0.0),
            output_peak_l: clamp_unit(self.output_peak_l, 0.0),
            output_peak_r: clamp_unit(self.output_peak_r, 0.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EpnoPickupCanvasState {
    pub theme_id: DawThemeId,
    pub model: EpnoCanvasModelKind,
    pub horizontal_offset: f32,
    pub vertical_distance: f32,
    pub pickup_bias: f32,
    pub velocity_curve: f32,
    pub hammer_hardness: f32,
    pub tremolo_depth: f32,
    pub tremolo_rate_hz: f32,
    pub stereo_spread: f32,
    pub telemetry: EpnoCanvasTelemetry,
}

impl Default for EpnoPickupCanvasState {
    fn default() -> Self {
        Self::full_load_showcase()
    }
}

impl EpnoPickupCanvasState {
    #[must_use]
    pub fn full_load_showcase() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            model: EpnoCanvasModelKind::Stage1973Tine,
            horizontal_offset: 0.28,
            vertical_distance: 0.34,
            pickup_bias: 0.12,
            velocity_curve: 0.22,
            hammer_hardness: 0.68,
            tremolo_depth: 0.72,
            tremolo_rate_hz: 4.8,
            stereo_spread: 0.84,
            telemetry: EpnoCanvasTelemetry::default(),
        }
    }

    #[must_use]
    pub fn for_model(model: EpnoCanvasModelKind) -> Self {
        match model {
            EpnoCanvasModelKind::Stage1973Tine => Self::full_load_showcase(),
            EpnoCanvasModelKind::MarkI1978Bark => Self {
                theme_id: DawThemeId::Dark,
                model,
                horizontal_offset: 0.54,
                vertical_distance: 0.20,
                pickup_bias: 0.24,
                velocity_curve: 0.45,
                hammer_hardness: 0.86,
                tremolo_depth: 0.65,
                tremolo_rate_hz: 5.4,
                stereo_spread: 0.90,
                telemetry: EpnoCanvasTelemetry {
                    tine_displacement: 0.72,
                    harmonic_levels: [0.95, 0.84, 0.72, 0.56, 0.44, 0.35, 0.26, 0.19],
                    tremolo_phase_rad: 1.35,
                    active_voices: 8,
                    bark_intensity: 0.84,
                    output_peak_l: 0.86,
                    output_peak_r: 0.71,
                },
            },
            EpnoCanvasModelKind::Reed200AClassic => Self {
                theme_id: DawThemeId::Dark,
                model,
                horizontal_offset: -0.24,
                vertical_distance: 0.42,
                pickup_bias: -0.14,
                velocity_curve: -0.18,
                hammer_hardness: 0.62,
                tremolo_depth: 0.58,
                tremolo_rate_hz: 6.2,
                stereo_spread: 0.40,
                telemetry: EpnoCanvasTelemetry {
                    tine_displacement: -0.52,
                    harmonic_levels: [0.90, 0.58, 0.78, 0.42, 0.52, 0.28, 0.31, 0.16],
                    tremolo_phase_rad: 2.40,
                    active_voices: 5,
                    bark_intensity: 0.64,
                    output_peak_l: 0.72,
                    output_peak_r: 0.74,
                },
            },
            EpnoCanvasModelKind::ClavinetD6Funk => Self {
                theme_id: DawThemeId::Dark,
                model,
                horizontal_offset: 0.66,
                vertical_distance: 0.16,
                pickup_bias: 0.30,
                velocity_curve: 0.62,
                hammer_hardness: 0.94,
                tremolo_depth: 0.28,
                tremolo_rate_hz: 3.6,
                stereo_spread: 0.52,
                telemetry: EpnoCanvasTelemetry {
                    tine_displacement: 0.82,
                    harmonic_levels: [0.88, 0.82, 0.79, 0.71, 0.63, 0.54, 0.45, 0.38],
                    tremolo_phase_rad: 4.10,
                    active_voices: 10,
                    bark_intensity: 0.91,
                    output_peak_l: 0.89,
                    output_peak_r: 0.81,
                },
            },
        }
    }

    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            theme_id: self.theme_id,
            model: self.model,
            horizontal_offset: clamp_range(
                self.horizontal_offset,
                EPNO_MIN_HORIZONTAL_OFFSET,
                EPNO_MAX_HORIZONTAL_OFFSET,
                0.0,
            ),
            vertical_distance: clamp_range(
                self.vertical_distance,
                EPNO_MIN_VERTICAL_DISTANCE,
                EPNO_MAX_VERTICAL_DISTANCE,
                0.35,
            ),
            pickup_bias: clamp_range(self.pickup_bias, -0.5, 0.5, 0.0),
            velocity_curve: clamp_signed_unit(self.velocity_curve, 0.0),
            hammer_hardness: clamp_unit(self.hammer_hardness, 0.5),
            tremolo_depth: clamp_unit(self.tremolo_depth, 0.5),
            tremolo_rate_hz: clamp_range(self.tremolo_rate_hz, 0.5, 14.0, 4.5),
            stereo_spread: clamp_unit(self.stereo_spread, 0.7),
            telemetry: self.telemetry.sanitized(),
        }
    }

    #[must_use]
    pub fn evaluate_pickup_transfer(&self, input_y: f32) -> f32 {
        let clean = self.sanitized();
        let y = clamp_signed_unit(input_y, 0.0);
        let x0 = clean.horizontal_offset * 0.75
            + clean.pickup_bias * 0.35
            + clean.model.asymmetry_factor() * 0.15;
        let d = (0.28 + clean.vertical_distance * 0.95).max(0.18);
        let d2 = d * d;
        let raw_at = |pos: f32| -> f32 {
            let denom = (pos * pos + d2).powf(1.5);
            if denom > 1e-6 { pos / denom } else { 0.0 }
        };
        let dc = raw_at(x0);
        let val = (raw_at(y + x0) - dc) * clean.model.dipole_gain_scale();
        let max_pos = (raw_at(1.0 + x0) - dc).abs();
        let max_neg = (raw_at(-1.0 + x0) - dc).abs();
        let norm = max_pos.max(max_neg).max(0.25);
        (val / norm).clamp(-1.0, 1.0)
    }

    #[must_use]
    pub fn evaluate_pickup_curve_64(&self) -> [f32; EPNO_PICKUP_CURVE_POINTS] {
        let mut out = [0.0_f32; EPNO_PICKUP_CURVE_POINTS];
        let denom = (EPNO_PICKUP_CURVE_POINTS - 1) as f32;
        for (i, slot) in out.iter_mut().enumerate() {
            let y = -1.0 + 2.0 * (i as f32 / denom);
            *slot = self.evaluate_pickup_transfer(y);
        }
        out
    }

    #[must_use]
    pub fn evaluate_velocity_curve_32(&self) -> [f32; EPNO_VELOCITY_CURVE_POINTS] {
        let clean = self.sanitized();
        let mut out = [0.0_f32; EPNO_VELOCITY_CURVE_POINTS];
        let denom = (EPNO_VELOCITY_CURVE_POINTS - 1) as f32;
        let exponent = (2.0_f32).powf(clean.velocity_curve * 1.35);
        let hardness_lift = (clean.hammer_hardness - 0.5) * 0.22;
        let model_bias = match clean.model {
            EpnoCanvasModelKind::Stage1973Tine => 0.0,
            EpnoCanvasModelKind::MarkI1978Bark => 0.06,
            EpnoCanvasModelKind::Reed200AClassic => -0.05,
            EpnoCanvasModelKind::ClavinetD6Funk => 0.12,
        };
        for (i, slot) in out.iter_mut().enumerate() {
            let x = i as f32 / denom;
            let shaped = x.powf(exponent);
            let s_blend = x * x * (3.0 - 2.0 * x);
            let combined =
                shaped * 0.80 + s_blend * 0.20 + (hardness_lift + model_bias) * x * (1.0 - x);
            *slot = combined.clamp(0.0, 1.0);
        }
        out
    }

    #[must_use]
    pub fn computed_bark_intensity(&self) -> f32 {
        let clean = self.sanitized();
        let proximity = 1.0
            - (clean.vertical_distance - EPNO_MIN_VERTICAL_DISTANCE)
                / (EPNO_MAX_VERTICAL_DISTANCE - EPNO_MIN_VERTICAL_DISTANCE);
        let asymmetry = clean.horizontal_offset.abs();
        let model_boost = match clean.model {
            EpnoCanvasModelKind::Stage1973Tine => 0.0,
            EpnoCanvasModelKind::MarkI1978Bark => 0.14,
            EpnoCanvasModelKind::Reed200AClassic => 0.08,
            EpnoCanvasModelKind::ClavinetD6Funk => 0.18,
        };
        (proximity * 0.55 + asymmetry * 0.27 + clean.hammer_hardness * 0.18 + model_boost)
            .clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EpnoCanvasIntent {
    DragPickupCrosshair {
        horizontal_offset: f32,
        vertical_distance: f32,
    },
    SelectModel(EpnoCanvasModelKind),
    SetVelocityCurve(f32),
    ResetPickupGeometry,
}

pub fn apply_epno_canvas_intent(state: &mut EpnoPickupCanvasState, intent: EpnoCanvasIntent) {
    match intent {
        EpnoCanvasIntent::DragPickupCrosshair {
            horizontal_offset,
            vertical_distance,
        } => {
            state.horizontal_offset = clamp_range(
                horizontal_offset,
                EPNO_MIN_HORIZONTAL_OFFSET,
                EPNO_MAX_HORIZONTAL_OFFSET,
                0.0,
            );
            state.vertical_distance = clamp_range(
                vertical_distance,
                EPNO_MIN_VERTICAL_DISTANCE,
                EPNO_MAX_VERTICAL_DISTANCE,
                0.35,
            );
            state.telemetry.bark_intensity = state.computed_bark_intensity();
        }
        EpnoCanvasIntent::SelectModel(model) => {
            state.model = model;
            state.telemetry.bark_intensity = state.computed_bark_intensity();
        }
        EpnoCanvasIntent::SetVelocityCurve(curve) => {
            state.velocity_curve = clamp_signed_unit(curve, 0.0);
        }
        EpnoCanvasIntent::ResetPickupGeometry => {
            state.horizontal_offset = 0.0;
            state.vertical_distance = 0.35;
            state.telemetry.bark_intensity = state.computed_bark_intensity();
        }
    }
}

#[must_use]
fn clamp_range(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[must_use]
fn clamp_unit(value: f32, fallback: f32) -> f32 {
    clamp_range(value, 0.0, 1.0, fallback)
}

#[must_use]
fn clamp_signed_unit(value: f32, fallback: f32) -> f32 {
    clamp_range(value, -1.0, 1.0, fallback)
}
