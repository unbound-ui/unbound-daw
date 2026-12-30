use std::f32::consts::TAU;

use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::tape_transport_deck_ui::copy::{
    COPY_FORMULA_250, COPY_FORMULA_456, COPY_FORMULA_900, COPY_FORMULA_GP9, COPY_SPEED_7_5,
    COPY_SPEED_15, COPY_SPEED_30, COPY_STATUS_CALIBRATED, COPY_STATUS_OVERLOAD, COPY_STATUS_READY,
    COPY_TRANSPORT_FAST_FORWARD, COPY_TRANSPORT_PLAYING, COPY_TRANSPORT_RECORDING,
    COPY_TRANSPORT_REWINDING, COPY_TRANSPORT_STOPPED,
};

pub const CHROME_MAX_PRIMITIVES: usize = 160;
pub const REEL_CANVAS_MAX_PRIMITIVES: usize = 420;
pub const ANALOG_VU_MAX_PRIMITIVES: usize = 340;
pub const HYSTERESIS_CURVE_MAX_PRIMITIVES: usize = 380;
pub const TAPE_TRANSPORT_DECK_MAX_PRIMITIVES: usize = 1300;

pub const VU_REFERENCE_DBFS: f32 = -18.0;
pub const VU_MIN_DB: f32 = -20.0;
pub const VU_MAX_DB: f32 = 3.0;
pub const VU_OVERLOAD_DB: f32 = 1.5;

pub const MIN_BIAS_TRIM_DB: f32 = -3.0;
pub const MAX_BIAS_TRIM_DB: f32 = 3.0;
pub const MIN_INPUT_DRIVE_DB: f32 = -12.0;
pub const MAX_INPUT_DRIVE_DB: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TapeSpeedIps {
    Ips7_5,
    #[default]
    Ips15,
    Ips30,
}

impl TapeSpeedIps {
    pub const ALL: [Self; 3] = [Self::Ips7_5, Self::Ips15, Self::Ips30];

    #[must_use]
    pub const fn ips_value(self) -> f32 {
        match self {
            Self::Ips7_5 => 7.5,
            Self::Ips15 => 15.0,
            Self::Ips30 => 30.0,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ips7_5 => COPY_SPEED_7_5,
            Self::Ips15 => COPY_SPEED_15,
            Self::Ips30 => COPY_SPEED_30,
        }
    }

    #[must_use]
    pub const fn head_bump_center_hz(self) -> f32 {
        match self {
            Self::Ips7_5 => 55.0,
            Self::Ips15 => 85.0,
            Self::Ips30 => 130.0,
        }
    }

    #[must_use]
    pub const fn hf_gap_rolloff_hz(self) -> f32 {
        match self {
            Self::Ips7_5 => 12_500.0,
            Self::Ips15 => 16_500.0,
            Self::Ips30 => 20_500.0,
        }
    }

    #[must_use]
    pub const fn base_angular_velocity_rad_s(self) -> f32 {
        match self {
            Self::Ips7_5 => 1.428,
            Self::Ips15 => 2.856,
            Self::Ips30 => 5.712,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeFormulaPhysicsVm {
    pub saturation_knee: f32,
    pub remanence_width: f32,
    pub coercivity: f32,
    pub head_bump_gain_db: f32,
    pub hf_extension_factor: f32,
    pub noise_floor_dbfs: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TapeFormulaVm {
    #[default]
    Formula456,
    Formula900,
    FormulaGp9,
    Formula250,
}

impl TapeFormulaVm {
    pub const ALL: [Self; 4] = [
        Self::Formula456,
        Self::Formula900,
        Self::FormulaGp9,
        Self::Formula250,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Formula456 => COPY_FORMULA_456,
            Self::Formula900 => COPY_FORMULA_900,
            Self::FormulaGp9 => COPY_FORMULA_GP9,
            Self::Formula250 => COPY_FORMULA_250,
        }
    }

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Formula456 => "456",
            Self::Formula900 => "900",
            Self::FormulaGp9 => "GP9",
            Self::Formula250 => "250",
        }
    }

    #[must_use]
    pub const fn physics(self) -> TapeFormulaPhysicsVm {
        match self {
            Self::Formula456 => TapeFormulaPhysicsVm {
                saturation_knee: 0.62,
                remanence_width: 0.44,
                coercivity: 0.36,
                head_bump_gain_db: 2.6,
                hf_extension_factor: 1.0,
                noise_floor_dbfs: -66.0,
            },
            Self::Formula900 => TapeFormulaPhysicsVm {
                saturation_knee: 0.76,
                remanence_width: 0.36,
                coercivity: 0.30,
                head_bump_gain_db: 2.0,
                hf_extension_factor: 1.08,
                noise_floor_dbfs: -70.0,
            },
            Self::FormulaGp9 => TapeFormulaPhysicsVm {
                saturation_knee: 0.88,
                remanence_width: 0.28,
                coercivity: 0.24,
                head_bump_gain_db: 1.5,
                hf_extension_factor: 1.16,
                noise_floor_dbfs: -74.0,
            },
            Self::Formula250 => TapeFormulaPhysicsVm {
                saturation_knee: 0.48,
                remanence_width: 0.56,
                coercivity: 0.46,
                head_bump_gain_db: 3.4,
                hf_extension_factor: 0.90,
                noise_floor_dbfs: -60.0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TapeTransportMode {
    Stopped,
    #[default]
    Playing,
    Recording,
    Rewinding,
    FastForward,
}

impl TapeTransportMode {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Stopped => COPY_TRANSPORT_STOPPED,
            Self::Playing => COPY_TRANSPORT_PLAYING,
            Self::Recording => COPY_TRANSPORT_RECORDING,
            Self::Rewinding => COPY_TRANSPORT_REWINDING,
            Self::FastForward => COPY_TRANSPORT_FAST_FORWARD,
        }
    }

    #[must_use]
    pub const fn velocity_multiplier(self) -> f32 {
        match self {
            Self::Stopped => 0.0,
            Self::Playing | Self::Recording => 1.0,
            Self::Rewinding => -3.2,
            Self::FastForward => 3.2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnalogVuBallistics {
    pub needle_norm: f32,
    pub velocity: f32,
    pub peak_norm: f32,
    pub peak_hold_sec: f32,
    pub overload_led: bool,
}

impl Default for AnalogVuBallistics {
    fn default() -> Self {
        Self::at_vu(VU_MIN_DB)
    }
}

impl AnalogVuBallistics {
    pub const OMEGA_N: f32 = 14.5;
    pub const ZETA: f32 = 0.80;

    #[must_use]
    pub fn at_vu(vu_db: f32) -> Self {
        let norm = vu_db_to_norm(vu_db);
        Self {
            needle_norm: norm,
            velocity: 0.0,
            peak_norm: norm,
            peak_hold_sec: 0.0,
            overload_led: vu_db >= VU_OVERLOAD_DB,
        }
    }

    #[must_use]
    pub fn vu_db(&self) -> f32 {
        norm_to_vu_db(self.needle_norm)
    }

    #[must_use]
    pub fn peak_vu_db(&self) -> f32 {
        norm_to_vu_db(self.peak_norm)
    }

    pub fn step_dbfs(&mut self, target_dbfs: f32, dt_sec: f32) {
        let vu_target = if target_dbfs.is_finite() {
            (target_dbfs - VU_REFERENCE_DBFS).clamp(VU_MIN_DB, VU_MAX_DB)
        } else {
            VU_MIN_DB
        };
        self.step_vu_db(vu_target, dt_sec);
    }

    pub fn step_vu_db(&mut self, target_vu_db: f32, dt_sec: f32) {
        if !dt_sec.is_finite() || dt_sec <= 0.0 {
            return;
        }
        let target_norm = vu_db_to_norm(target_vu_db);
        let total_dt = dt_sec.clamp(0.0, 2.0);
        let max_sub_dt = 0.002;
        let steps = ((total_dt / max_sub_dt).ceil() as usize).max(1);
        let h = total_dt / steps as f32;
        let w2 = Self::OMEGA_N * Self::OMEGA_N;
        let two_zw = 2.0 * Self::ZETA * Self::OMEGA_N;

        for _ in 0..steps {
            let err = target_norm - self.needle_norm;
            let accel = w2 * err - two_zw * self.velocity;
            self.velocity += accel * h;
            self.needle_norm += self.velocity * h;
            if !self.needle_norm.is_finite() || !self.velocity.is_finite() {
                self.needle_norm = 0.0;
                self.velocity = 0.0;
                break;
            }
            self.needle_norm = self.needle_norm.clamp(0.0, 1.04);
        }

        if self.needle_norm >= self.peak_norm {
            self.peak_norm = self.needle_norm.clamp(0.0, 1.0);
            self.peak_hold_sec = 1.2;
        } else if self.peak_hold_sec > 0.0 {
            self.peak_hold_sec = (self.peak_hold_sec - total_dt).max(0.0);
        } else {
            self.peak_norm =
                (self.peak_norm - total_dt * 0.28).max(self.needle_norm.clamp(0.0, 1.0));
        }

        self.overload_led = self.vu_db() >= VU_OVERLOAD_DB || self.peak_vu_db() >= VU_OVERLOAD_DB;
    }

    pub fn reset(&mut self) {
        self.needle_norm = 0.0;
        self.velocity = 0.0;
        self.peak_norm = 0.0;
        self.peak_hold_sec = 0.0;
        self.overload_led = false;
    }
}

#[must_use]
pub fn vu_db_to_norm(vu_db: f32) -> f32 {
    if !vu_db.is_finite() {
        return 0.0;
    }
    ((vu_db - VU_MIN_DB) / (VU_MAX_DB - VU_MIN_DB)).clamp(0.0, 1.0)
}

#[must_use]
pub fn norm_to_vu_db(norm: f32) -> f32 {
    if !norm.is_finite() {
        return VU_MIN_DB;
    }
    VU_MIN_DB + norm.clamp(0.0, 1.04) * (VU_MAX_DB - VU_MIN_DB)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TapeTransportDeckAction {
    SetSpeed(TapeSpeedIps),
    SetFormula(TapeFormulaVm),
    SetTransportMode(TapeTransportMode),
    ToggleBaselineCompare,
    TriggerCalibration,
    SetBiasTrimDb(f32),
    SetInputDriveDb(f32),
    AdvanceTime {
        dt_sec: f32,
        left_dbfs: f32,
        right_dbfs: f32,
    },
    ResetMeters,
    SetTheme(DawThemeId),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapeTransportDeckState {
    pub theme_id: DawThemeId,
    pub transport_mode: TapeTransportMode,
    pub speed: TapeSpeedIps,
    pub formula: TapeFormulaVm,
    pub bias_trim_db: f32,
    pub input_drive_db: f32,
    pub head_gap_um: f32,
    pub reel_angle_left_rad: f32,
    pub reel_angle_right_rad: f32,
    pub left_tape_ratio: f32,
    pub right_tape_ratio: f32,
    pub left_vu: AnalogVuBallistics,
    pub right_vu: AnalogVuBallistics,
    pub compare_baseline_enabled: bool,
    pub calibration_active: bool,
    pub calibration_count: u32,
    pub status_notice: &'static str,
}

impl Default for TapeTransportDeckState {
    fn default() -> Self {
        Self::playback_15ips_showcase(DawThemeId::Dark)
    }
}

impl TapeTransportDeckState {
    #[must_use]
    pub fn default_idle(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            transport_mode: TapeTransportMode::Stopped,
            speed: TapeSpeedIps::Ips15,
            formula: TapeFormulaVm::Formula456,
            bias_trim_db: 0.0,
            input_drive_db: 0.0,
            head_gap_um: 3.0,
            reel_angle_left_rad: 0.25,
            reel_angle_right_rad: 1.15,
            left_tape_ratio: 0.68,
            right_tape_ratio: 0.42,
            left_vu: AnalogVuBallistics::at_vu(-14.0),
            right_vu: AnalogVuBallistics::at_vu(-15.5),
            compare_baseline_enabled: true,
            calibration_active: false,
            calibration_count: 0,
            status_notice: COPY_STATUS_READY,
        }
    }

    #[must_use]
    pub fn playback_15ips_showcase(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            transport_mode: TapeTransportMode::Playing,
            speed: TapeSpeedIps::Ips15,
            formula: TapeFormulaVm::Formula456,
            bias_trim_db: 0.4,
            input_drive_db: 2.5,
            head_gap_um: 2.8,
            reel_angle_left_rad: 0.62,
            reel_angle_right_rad: 1.84,
            left_tape_ratio: 0.64,
            right_tape_ratio: 0.48,
            left_vu: AnalogVuBallistics::at_vu(-0.8),
            right_vu: AnalogVuBallistics::at_vu(-1.4),
            compare_baseline_enabled: true,
            calibration_active: false,
            calibration_count: 1,
            status_notice: COPY_STATUS_READY,
        }
    }

    #[must_use]
    pub fn recording_30ips_hot_showcase(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            transport_mode: TapeTransportMode::Recording,
            speed: TapeSpeedIps::Ips30,
            formula: TapeFormulaVm::FormulaGp9,
            bias_trim_db: -0.6,
            input_drive_db: 6.5,
            head_gap_um: 2.0,
            reel_angle_left_rad: 1.35,
            reel_angle_right_rad: 2.72,
            left_tape_ratio: 0.45,
            right_tape_ratio: 0.72,
            left_vu: AnalogVuBallistics::at_vu(2.1),
            right_vu: AnalogVuBallistics::at_vu(1.8),
            compare_baseline_enabled: true,
            calibration_active: true,
            calibration_count: 2,
            status_notice: COPY_STATUS_OVERLOAD,
        }
    }

    #[must_use]
    pub fn vintage_7_5ips_showcase(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            transport_mode: TapeTransportMode::Playing,
            speed: TapeSpeedIps::Ips7_5,
            formula: TapeFormulaVm::Formula250,
            bias_trim_db: -1.2,
            input_drive_db: 4.5,
            head_gap_um: 4.2,
            reel_angle_left_rad: 0.90,
            reel_angle_right_rad: 0.35,
            left_tape_ratio: 0.76,
            right_tape_ratio: 0.34,
            left_vu: AnalogVuBallistics::at_vu(0.4),
            right_vu: AnalogVuBallistics::at_vu(-0.2),
            compare_baseline_enabled: true,
            calibration_active: false,
            calibration_count: 0,
            status_notice: COPY_STATUS_READY,
        }
    }

    #[must_use]
    pub fn heavy_stress_showcase(theme_id: DawThemeId) -> Self {
        Self::recording_30ips_hot_showcase(theme_id)
    }

    #[must_use]
    pub fn left_angular_velocity_rad_s(&self) -> f32 {
        let base = self.speed.base_angular_velocity_rad_s();
        let dir = self.transport_mode.velocity_multiplier();
        let radius_factor = 1.0 / (0.45 + 0.55 * self.left_tape_ratio.clamp(0.0, 1.0));
        base * dir * radius_factor
    }

    #[must_use]
    pub fn right_angular_velocity_rad_s(&self) -> f32 {
        let base = self.speed.base_angular_velocity_rad_s();
        let dir = self.transport_mode.velocity_multiplier();
        let radius_factor = 1.0 / (0.45 + 0.55 * self.right_tape_ratio.clamp(0.0, 1.0));
        base * dir * radius_factor
    }
}

pub fn apply_deck_action(state: &mut TapeTransportDeckState, action: &TapeTransportDeckAction) {
    match action {
        TapeTransportDeckAction::SetSpeed(speed) => {
            state.speed = *speed;
        }
        TapeTransportDeckAction::SetFormula(formula) => {
            state.formula = *formula;
        }
        TapeTransportDeckAction::SetTransportMode(mode) => {
            state.transport_mode = *mode;
        }
        TapeTransportDeckAction::ToggleBaselineCompare => {
            state.compare_baseline_enabled = !state.compare_baseline_enabled;
        }
        TapeTransportDeckAction::TriggerCalibration => {
            state.calibration_active = true;
            state.calibration_count = state.calibration_count.saturating_add(1);
            state.bias_trim_db = 0.0;
            state.status_notice = COPY_STATUS_CALIBRATED;
        }
        TapeTransportDeckAction::SetBiasTrimDb(bias) => {
            if bias.is_finite() {
                state.bias_trim_db = bias.clamp(MIN_BIAS_TRIM_DB, MAX_BIAS_TRIM_DB);
                state.calibration_active = false;
            }
        }
        TapeTransportDeckAction::SetInputDriveDb(drive) => {
            if drive.is_finite() {
                state.input_drive_db = drive.clamp(MIN_INPUT_DRIVE_DB, MAX_INPUT_DRIVE_DB);
            }
        }
        TapeTransportDeckAction::AdvanceTime {
            dt_sec,
            left_dbfs,
            right_dbfs,
        } => {
            if dt_sec.is_finite() && *dt_sec > 0.0 {
                let dt = dt_sec.clamp(0.0, 1.0);
                let wl = state.left_angular_velocity_rad_s();
                let wr = state.right_angular_velocity_rad_s();
                state.reel_angle_left_rad = (state.reel_angle_left_rad + wl * dt).rem_euclid(TAU);
                state.reel_angle_right_rad = (state.reel_angle_right_rad + wr * dt).rem_euclid(TAU);
                state.left_vu.step_dbfs(*left_dbfs, dt);
                state.right_vu.step_dbfs(*right_dbfs, dt);
                if state.left_vu.overload_led || state.right_vu.overload_led {
                    state.status_notice = COPY_STATUS_OVERLOAD;
                }
            }
        }
        TapeTransportDeckAction::ResetMeters => {
            state.left_vu.reset();
            state.right_vu.reset();
            state.status_notice = COPY_STATUS_READY;
        }
        TapeTransportDeckAction::SetTheme(theme_id) => {
            state.theme_id = *theme_id;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TapeTransportDeckRenderStats {
    pub chrome_primitives: usize,
    pub reel_primitives: usize,
    pub vu_primitives: usize,
    pub curve_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct TapeTransportDeckLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub speed_rects: [Rect; 3],
    pub formula_rects: [Rect; 4],
    pub compare_toggle_rect: Rect,
    pub calibrate_btn_rect: Rect,
    pub reel_panel_rect: Rect,
    pub vu_panel_rect: Rect,
    pub vu_left_rect: Rect,
    pub vu_right_rect: Rect,
    pub curve_panel_rect: Rect,
    pub hysteresis_plot_rect: Rect,
    pub head_bump_plot_rect: Rect,
    pub footer_rect: Rect,
}

impl TapeTransportDeckLayout {
    #[must_use]
    pub fn compute(viewport: Vec2) -> Self {
        let w = if viewport.x.is_finite() {
            viewport.x.max(900.0)
        } else {
            1280.0
        };
        let h = if viewport.y.is_finite() {
            viewport.y.max(600.0)
        } else {
            800.0
        };
        let pad = 12.0;
        let gap = 10.0;
        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_h = 52.0;
        let footer_h = 30.0;
        let header_rect = Rect::new(pad, pad, w - pad * 2.0, header_h);
        let footer_rect = Rect::new(pad, h - pad - footer_h, w - pad * 2.0, footer_h);

        let right_x = header_rect.origin.x + header_rect.size.x - 10.0;
        let chip_h = 26.0;
        let chip_y = header_rect.origin.y + (header_h - chip_h) * 0.5;
        let calibrate_w = 80.0;
        let calibrate_btn_rect = Rect::new(right_x - calibrate_w, chip_y, calibrate_w, chip_h);
        let compare_w = 106.0;
        let compare_toggle_rect = Rect::new(
            calibrate_btn_rect.origin.x - gap - compare_w,
            chip_y,
            compare_w,
            chip_h,
        );

        let speed_w = 64.0;
        let speed_gap = 4.0;
        let speed_total_w = speed_w * 3.0 + speed_gap * 2.0;
        let speed_start_x = compare_toggle_rect.origin.x - gap - speed_total_w;
        let speed_rects = [
            Rect::new(speed_start_x, chip_y, speed_w, chip_h),
            Rect::new(speed_start_x + speed_w + speed_gap, chip_y, speed_w, chip_h),
            Rect::new(
                speed_start_x + (speed_w + speed_gap) * 2.0,
                chip_y,
                speed_w,
                chip_h,
            ),
        ];

        let formula_w = 78.0;
        let formula_gap = 4.0;
        let formula_total_w = formula_w * 4.0 + formula_gap * 3.0;
        let formula_start_x =
            (speed_start_x - gap - formula_total_w).max(header_rect.origin.x + 250.0);
        let formula_rects = [
            Rect::new(formula_start_x, chip_y, formula_w, chip_h),
            Rect::new(
                formula_start_x + formula_w + formula_gap,
                chip_y,
                formula_w,
                chip_h,
            ),
            Rect::new(
                formula_start_x + (formula_w + formula_gap) * 2.0,
                chip_y,
                formula_w,
                chip_h,
            ),
            Rect::new(
                formula_start_x + (formula_w + formula_gap) * 3.0,
                chip_y,
                formula_w,
                chip_h,
            ),
        ];

        let body_y = header_rect.origin.y + header_h + gap;
        let body_h = (footer_rect.origin.y - gap - body_y).max(380.0);
        let top_h = (body_h * 0.56).round().clamp(230.0, 410.0);
        let bottom_y = body_y + top_h + gap;
        let bottom_h = (footer_rect.origin.y - gap - bottom_y).max(160.0);

        let content_w = w - pad * 2.0;
        let reel_w = ((content_w - gap) * 0.58).round();
        let vu_w = content_w - gap - reel_w;

        let reel_panel_rect = Rect::new(pad, body_y, reel_w, top_h);
        let vu_panel_rect = Rect::new(pad + reel_w + gap, body_y, vu_w, top_h);

        let vu_inner_pad = 12.0;
        let vu_header_h = 34.0;
        let vu_meter_gap = 10.0;
        let vu_area_x = vu_panel_rect.origin.x + vu_inner_pad;
        let vu_area_y = vu_panel_rect.origin.y + vu_header_h;
        let vu_area_w = vu_panel_rect.size.x - vu_inner_pad * 2.0;
        let vu_area_h = (vu_panel_rect.size.y - vu_header_h - vu_inner_pad - 24.0).max(120.0);
        let single_vu_w = (vu_area_w - vu_meter_gap) * 0.5;
        let vu_left_rect = Rect::new(vu_area_x, vu_area_y, single_vu_w, vu_area_h);
        let vu_right_rect = Rect::new(
            vu_area_x + single_vu_w + vu_meter_gap,
            vu_area_y,
            single_vu_w,
            vu_area_h,
        );

        let curve_panel_rect = Rect::new(pad, bottom_y, content_w, bottom_h);
        let curve_inner_pad = 14.0;
        let curve_header_h = 38.0;
        let curve_gap = 18.0;
        let curve_area_y = curve_panel_rect.origin.y + curve_header_h;
        let curve_area_h = (curve_panel_rect.size.y - curve_header_h - 28.0).max(96.0);
        let half_curve_w = (curve_panel_rect.size.x - curve_inner_pad * 2.0 - curve_gap) * 0.5;
        let hysteresis_plot_rect = Rect::new(
            curve_panel_rect.origin.x + curve_inner_pad,
            curve_area_y,
            half_curve_w,
            curve_area_h,
        );
        let head_bump_plot_rect = Rect::new(
            curve_panel_rect.origin.x + curve_inner_pad + half_curve_w + curve_gap,
            curve_area_y,
            half_curve_w,
            curve_area_h,
        );

        Self {
            root_rect,
            header_rect,
            speed_rects,
            formula_rects,
            compare_toggle_rect,
            calibrate_btn_rect,
            reel_panel_rect,
            vu_panel_rect,
            vu_left_rect,
            vu_right_rect,
            curve_panel_rect,
            hysteresis_plot_rect,
            head_bump_plot_rect,
            footer_rect,
        }
    }
}
