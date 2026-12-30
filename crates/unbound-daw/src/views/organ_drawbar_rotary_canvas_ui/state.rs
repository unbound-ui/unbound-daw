pub const W4_MAX_PRIMITIVES: usize = 1300;
pub const ORGAN_CANVAS_DRAWBAR_COUNT: usize = 9;
pub const ORGAN_CANVAS_CURVE_POINTS: usize = 64;

pub const ORGAN_MIN_CROSSOVER_HZ: f32 = 200.0;
pub const ORGAN_MAX_CROSSOVER_HZ: f32 = 3_000.0;
pub const ORGAN_MIN_MIC_ANGLE_DEG: f32 = 15.0;
pub const ORGAN_MAX_MIC_ANGLE_DEG: f32 = 180.0;

pub const KEY_ORGAN_CANVAS_ROOT: u64 = 0x0905_0001;
pub const KEY_ORGAN_CANVAS_DRAW: u64 = 0x0905_0002;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrganCanvasRotarySpeed {
    BrakeStop,
    ChoraleSlow,
    TremoloFast,
}

impl OrganCanvasRotarySpeed {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::BrakeStop => Self::ChoraleSlow,
            Self::ChoraleSlow => Self::TremoloFast,
            Self::TremoloFast => Self::BrakeStop,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrganCanvasViewState {
    pub drawbar_steps: [u8; ORGAN_CANVAS_DRAWBAR_COUNT],
    pub harmonic_levels: [f32; ORGAN_CANVAS_DRAWBAR_COUNT],
    pub selected_drawbar: usize,
    pub active_manual_index: u8,
    pub horn_angle_rad: f32,
    pub drum_angle_rad: f32,
    pub horn_rpm: f32,
    pub drum_rpm: f32,
    pub rotary_speed: OrganCanvasRotarySpeed,
    pub mic_angle_deg: f32,
    pub tube_drive_db: f32,
    pub tube_saturation_ratio: f32,
    pub crossover_hz: f32,
    pub transfer_curve: [f32; ORGAN_CANVAS_CURVE_POINTS],
    pub horn_hp_curve_db: [f32; ORGAN_CANVAS_CURVE_POINTS],
    pub drum_lp_curve_db: [f32; ORGAN_CANVAS_CURVE_POINTS],
    pub output_peak_l: f32,
    pub output_peak_r: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OrganCanvasAction {
    SelectDrawbar(usize),
    SetDrawbarStep { index: usize, step: u8 },
    ToggleRotarySpeed,
    AdjustMicAngleDeg(f32),
}

impl Default for OrganCanvasViewState {
    fn default() -> Self {
        Self::full_load_showcase()
    }
}

impl OrganCanvasViewState {
    #[must_use]
    pub fn full_load_showcase() -> Self {
        let drawbar_steps = [8, 8, 8, 6, 4, 5, 3, 2, 6];
        let harmonic_levels = [0.92, 0.78, 0.88, 0.68, 0.51, 0.60, 0.39, 0.28, 0.66];
        let crossover_hz = 800.0_f32;
        let mut transfer_curve = [0.0_f32; ORGAN_CANVAS_CURVE_POINTS];
        let mut horn_hp_curve_db = [0.0_f32; ORGAN_CANVAS_CURVE_POINTS];
        let mut drum_lp_curve_db = [0.0_f32; ORGAN_CANVAS_CURVE_POINTS];

        for i in 0..ORGAN_CANVAS_CURVE_POINTS {
            let t = i as f32 / (ORGAN_CANVAS_CURVE_POINTS - 1) as f32;
            let x = t * 2.0 - 1.0;
            let biased = x * 1.9 + 0.14;
            transfer_curve[i] = (biased.tanh() - 0.08 * biased * biased).clamp(-1.0, 1.0);

            let freq = 20.0 * (1_000.0_f32).powf(t);
            let ratio = (freq / crossover_hz).max(1e-3);
            let ratio4 = ratio * ratio * ratio * ratio;
            let inv_ratio = (crossover_hz / freq).max(1e-3);
            let inv_ratio4 = inv_ratio * inv_ratio * inv_ratio * inv_ratio;

            let hp_mag = (ratio4 / (1.0 + ratio4)).clamp(1e-4, 1.0);
            let lp_mag = (inv_ratio4 / (1.0 + inv_ratio4)).clamp(1e-4, 1.0);
            horn_hp_curve_db[i] = (20.0 * hp_mag.log10()).clamp(-36.0, 6.0);
            drum_lp_curve_db[i] = (20.0 * lp_mag.log10()).clamp(-36.0, 6.0);
        }

        Self {
            drawbar_steps,
            harmonic_levels,
            selected_drawbar: 2,
            active_manual_index: 0,
            horn_angle_rad: 0.72,
            drum_angle_rad: -1.18,
            horn_rpm: 408.0,
            drum_rpm: 342.0,
            rotary_speed: OrganCanvasRotarySpeed::TremoloFast,
            mic_angle_deg: 112.0,
            tube_drive_db: 11.5,
            tube_saturation_ratio: 0.68,
            crossover_hz,
            transfer_curve,
            horn_hp_curve_db,
            drum_lp_curve_db,
            output_peak_l: 0.84,
            output_peak_r: 0.79,
        }
    }

    #[must_use]
    pub fn sanitized_crossover_hz(&self) -> f32 {
        if self.crossover_hz.is_finite() {
            self.crossover_hz
                .clamp(ORGAN_MIN_CROSSOVER_HZ, ORGAN_MAX_CROSSOVER_HZ)
        } else {
            800.0
        }
    }

    #[must_use]
    pub fn sanitized_mic_angle_deg(&self) -> f32 {
        if self.mic_angle_deg.is_finite() {
            self.mic_angle_deg
                .clamp(ORGAN_MIN_MIC_ANGLE_DEG, ORGAN_MAX_MIC_ANGLE_DEG)
        } else {
            90.0
        }
    }

    #[must_use]
    pub fn sanitized_peak(v: f32) -> f32 {
        if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

pub fn apply_organ_canvas_action(state: &mut OrganCanvasViewState, action: OrganCanvasAction) {
    match action {
        OrganCanvasAction::SelectDrawbar(idx) => {
            state.selected_drawbar = idx.min(ORGAN_CANVAS_DRAWBAR_COUNT - 1);
        }
        OrganCanvasAction::SetDrawbarStep { index, step } => {
            let i = index.min(ORGAN_CANVAS_DRAWBAR_COUNT - 1);
            let clamped = step.min(8);
            state.drawbar_steps[i] = clamped;
            state.harmonic_levels[i] = f32::from(clamped) / 8.0;
            state.selected_drawbar = i;
        }
        OrganCanvasAction::ToggleRotarySpeed => {
            state.rotary_speed = state.rotary_speed.next();
            match state.rotary_speed {
                OrganCanvasRotarySpeed::BrakeStop => {
                    state.horn_rpm = 0.0;
                    state.drum_rpm = 0.0;
                }
                OrganCanvasRotarySpeed::ChoraleSlow => {
                    state.horn_rpm = 48.0;
                    state.drum_rpm = 40.0;
                }
                OrganCanvasRotarySpeed::TremoloFast => {
                    state.horn_rpm = 408.0;
                    state.drum_rpm = 342.0;
                }
            }
        }
        OrganCanvasAction::AdjustMicAngleDeg(deg) => {
            if deg.is_finite() {
                state.mic_angle_deg = deg.clamp(ORGAN_MIN_MIC_ANGLE_DEG, ORGAN_MAX_MIC_ANGLE_DEG);
            }
        }
    }
}
