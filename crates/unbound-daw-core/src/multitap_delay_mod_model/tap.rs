use super::error::ModFxModelError;
use super::{MODFX_MAX_TAPS, sanitize_finite_clamp};

pub const TAP_DELAY_MS_MIN: f32 = 0.5;
pub const TAP_DELAY_MS_MAX: f32 = 4000.0;
pub const TAP_GROOVE_OFFSET_PCT_MIN: f32 = -50.0;
pub const TAP_GROOVE_OFFSET_PCT_MAX: f32 = 50.0;
pub const TAP_GAIN_DB_MIN: f32 = -60.0;
pub const TAP_GAIN_DB_MAX: f32 = 12.0;
pub const TAP_PAN_MIN: f32 = -1.0;
pub const TAP_PAN_MAX: f32 = 1.0;
pub const TAP_FEEDBACK_SEND_MIN: f32 = 0.0;
pub const TAP_FEEDBACK_SEND_MAX: f32 = 1.1;
pub const TAP_LOW_CUT_HZ_MIN: f32 = 20.0;
pub const TAP_LOW_CUT_HZ_MAX: f32 = 18000.0;
pub const TAP_HIGH_CUT_HZ_MIN: f32 = 80.0;
pub const TAP_HIGH_CUT_HZ_MAX: f32 = 20000.0;

pub const FEEDBACK_MATRIX_MIN: f32 = -1.1;
pub const FEEDBACK_MATRIX_MAX: f32 = 1.1;
pub const FEEDBACK_RESONANCE_Q_MIN: f32 = 0.5;
pub const FEEDBACK_RESONANCE_Q_MAX: f32 = 8.0;
pub const FEEDBACK_DIFFUSION_AMOUNT_MIN: f32 = 0.0;
pub const FEEDBACK_DIFFUSION_AMOUNT_MAX: f32 = 1.0;
pub const FEEDBACK_DIFFUSION_SIZE_MS_MIN: f32 = 3.0;
pub const FEEDBACK_DIFFUSION_SIZE_MS_MAX: f32 = 19.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TapTimeMode {
    Milliseconds,
    TempoSync,
}

impl TapTimeMode {
    pub(crate) const fn discriminant_u8(self) -> u8 {
        match self {
            Self::Milliseconds => 0,
            Self::TempoSync => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SyncNoteDivision {
    Whole,
    HalfDotted,
    Half,
    HalfTriplet,
    QuarterDotted,
    Quarter,
    QuarterTriplet,
    EighthDotted,
    Eighth,
    EighthTriplet,
    SixteenthDotted,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl SyncNoteDivision {
    pub(crate) const fn discriminant_u8(self) -> u8 {
        match self {
            Self::Whole => 0,
            Self::HalfDotted => 1,
            Self::Half => 2,
            Self::HalfTriplet => 3,
            Self::QuarterDotted => 4,
            Self::Quarter => 5,
            Self::QuarterTriplet => 6,
            Self::EighthDotted => 7,
            Self::Eighth => 8,
            Self::EighthTriplet => 9,
            Self::SixteenthDotted => 10,
            Self::Sixteenth => 11,
            Self::SixteenthTriplet => 12,
            Self::ThirtySecond => 13,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DelayInterpolationMode {
    LagrangeCubic,
    ThiranAllpass,
}

impl DelayInterpolationMode {
    pub(crate) const fn discriminant_u8(self) -> u8 {
        match self {
            Self::LagrangeCubic => 0,
            Self::ThiranAllpass => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FeedbackTopology {
    StereoDual,
    PingPong,
    CrossMatrix,
}

impl FeedbackTopology {
    pub(crate) const fn discriminant_u8(self) -> u8 {
        match self {
            Self::StereoDual => 0,
            Self::PingPong => 1,
            Self::CrossMatrix => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DelayTapSpec {
    pub tap_index: u8,
    pub enabled: bool,
    pub time_mode: TapTimeMode,
    pub delay_ms: f32,
    pub sync_division: SyncNoteDivision,
    pub groove_offset_pct: f32,
    pub gain_db: f32,
    pub pan: f32,
    pub invert_polarity: bool,
    pub feedback_send: f32,
    pub high_cut_hz: f32,
    pub low_cut_hz: f32,
}

impl DelayTapSpec {
    pub fn default_for_index(index: u8) -> Self {
        let clamped_idx = index.min((MODFX_MAX_TAPS - 1) as u8);
        Self {
            tap_index: clamped_idx,
            enabled: clamped_idx == 0,
            time_mode: TapTimeMode::TempoSync,
            delay_ms: (f32::from(clamped_idx) + 1.0) * 125.0,
            sync_division: SyncNoteDivision::Eighth,
            groove_offset_pct: 0.0,
            gain_db: if clamped_idx == 0 { 0.0 } else { -6.0 },
            pan: 0.0,
            invert_polarity: false,
            feedback_send: if clamped_idx == 0 { 0.35 } else { 0.0 },
            high_cut_hz: 12000.0,
            low_cut_hz: 80.0,
        }
    }

    pub fn sanitize(&mut self) {
        self.tap_index = self.tap_index.min((MODFX_MAX_TAPS - 1) as u8);
        self.delay_ms =
            sanitize_finite_clamp(self.delay_ms, TAP_DELAY_MS_MIN, TAP_DELAY_MS_MAX, 250.0);
        self.groove_offset_pct = sanitize_finite_clamp(
            self.groove_offset_pct,
            TAP_GROOVE_OFFSET_PCT_MIN,
            TAP_GROOVE_OFFSET_PCT_MAX,
            0.0,
        );
        self.gain_db = sanitize_finite_clamp(self.gain_db, TAP_GAIN_DB_MIN, TAP_GAIN_DB_MAX, 0.0);
        self.pan = sanitize_finite_clamp(self.pan, TAP_PAN_MIN, TAP_PAN_MAX, 0.0);
        self.feedback_send = sanitize_finite_clamp(
            self.feedback_send,
            TAP_FEEDBACK_SEND_MIN,
            TAP_FEEDBACK_SEND_MAX,
            0.0,
        );
        self.low_cut_hz = sanitize_finite_clamp(
            self.low_cut_hz,
            TAP_LOW_CUT_HZ_MIN,
            TAP_LOW_CUT_HZ_MAX,
            80.0,
        );
        self.high_cut_hz = sanitize_finite_clamp(
            self.high_cut_hz,
            TAP_HIGH_CUT_HZ_MIN,
            TAP_HIGH_CUT_HZ_MAX,
            12000.0,
        );
        enforce_filter_order(&mut self.low_cut_hz, &mut self.high_cut_hz);
    }

    pub fn validate(&self, expected_index: usize) -> Result<(), ModFxModelError> {
        if usize::from(self.tap_index) != expected_index || expected_index >= MODFX_MAX_TAPS {
            return Err(ModFxModelError::InvalidTapRange {
                tap_index: expected_index,
                field: "tap_index",
            });
        }
        check_tap_range(
            expected_index,
            "delay_ms",
            self.delay_ms,
            TAP_DELAY_MS_MIN,
            TAP_DELAY_MS_MAX,
        )?;
        check_tap_range(
            expected_index,
            "groove_offset_pct",
            self.groove_offset_pct,
            TAP_GROOVE_OFFSET_PCT_MIN,
            TAP_GROOVE_OFFSET_PCT_MAX,
        )?;
        check_tap_range(
            expected_index,
            "gain_db",
            self.gain_db,
            TAP_GAIN_DB_MIN,
            TAP_GAIN_DB_MAX,
        )?;
        check_tap_range(expected_index, "pan", self.pan, TAP_PAN_MIN, TAP_PAN_MAX)?;
        check_tap_range(
            expected_index,
            "feedback_send",
            self.feedback_send,
            TAP_FEEDBACK_SEND_MIN,
            TAP_FEEDBACK_SEND_MAX,
        )?;
        check_tap_range(
            expected_index,
            "low_cut_hz",
            self.low_cut_hz,
            TAP_LOW_CUT_HZ_MIN,
            TAP_LOW_CUT_HZ_MAX,
        )?;
        check_tap_range(
            expected_index,
            "high_cut_hz",
            self.high_cut_hz,
            TAP_HIGH_CUT_HZ_MIN,
            TAP_HIGH_CUT_HZ_MAX,
        )?;
        if self.low_cut_hz >= self.high_cut_hz {
            return Err(ModFxModelError::InvalidFilterOrder {
                context: "tap",
                low_cut_hz: self.low_cut_hz,
                high_cut_hz: self.high_cut_hz,
            });
        }
        Ok(())
    }
}

impl Default for DelayTapSpec {
    fn default() -> Self {
        Self::default_for_index(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FeedbackMatrixSpec {
    pub topology: FeedbackTopology,
    pub matrix_ll: f32,
    pub matrix_lr: f32,
    pub matrix_rl: f32,
    pub matrix_rr: f32,
    pub feedback_high_cut_hz: f32,
    pub feedback_low_cut_hz: f32,
    pub feedback_resonance_q: f32,
    pub diffusion_amount: f32,
    pub diffusion_size_ms: f32,
}

impl Default for FeedbackMatrixSpec {
    fn default() -> Self {
        Self {
            topology: FeedbackTopology::StereoDual,
            matrix_ll: 0.35,
            matrix_lr: 0.0,
            matrix_rl: 0.0,
            matrix_rr: 0.35,
            feedback_high_cut_hz: 8000.0,
            feedback_low_cut_hz: 100.0,
            feedback_resonance_q: 0.707,
            diffusion_amount: 0.2,
            diffusion_size_ms: 9.0,
        }
    }
}

impl FeedbackMatrixSpec {
    pub fn sanitize(&mut self) {
        self.matrix_ll = sanitize_finite_clamp(
            self.matrix_ll,
            FEEDBACK_MATRIX_MIN,
            FEEDBACK_MATRIX_MAX,
            0.35,
        );
        self.matrix_lr = sanitize_finite_clamp(
            self.matrix_lr,
            FEEDBACK_MATRIX_MIN,
            FEEDBACK_MATRIX_MAX,
            0.0,
        );
        self.matrix_rl = sanitize_finite_clamp(
            self.matrix_rl,
            FEEDBACK_MATRIX_MIN,
            FEEDBACK_MATRIX_MAX,
            0.0,
        );
        self.matrix_rr = sanitize_finite_clamp(
            self.matrix_rr,
            FEEDBACK_MATRIX_MIN,
            FEEDBACK_MATRIX_MAX,
            0.35,
        );
        self.feedback_low_cut_hz = sanitize_finite_clamp(
            self.feedback_low_cut_hz,
            TAP_LOW_CUT_HZ_MIN,
            TAP_LOW_CUT_HZ_MAX,
            100.0,
        );
        self.feedback_high_cut_hz = sanitize_finite_clamp(
            self.feedback_high_cut_hz,
            TAP_HIGH_CUT_HZ_MIN,
            TAP_HIGH_CUT_HZ_MAX,
            8000.0,
        );
        enforce_filter_order(
            &mut self.feedback_low_cut_hz,
            &mut self.feedback_high_cut_hz,
        );
        self.feedback_resonance_q = sanitize_finite_clamp(
            self.feedback_resonance_q,
            FEEDBACK_RESONANCE_Q_MIN,
            FEEDBACK_RESONANCE_Q_MAX,
            0.707,
        );
        self.diffusion_amount = sanitize_finite_clamp(
            self.diffusion_amount,
            FEEDBACK_DIFFUSION_AMOUNT_MIN,
            FEEDBACK_DIFFUSION_AMOUNT_MAX,
            0.2,
        );
        self.diffusion_size_ms = sanitize_finite_clamp(
            self.diffusion_size_ms,
            FEEDBACK_DIFFUSION_SIZE_MS_MIN,
            FEEDBACK_DIFFUSION_SIZE_MS_MAX,
            9.0,
        );
    }

    pub fn validate(&self) -> Result<(), ModFxModelError> {
        check_feedback_range(
            "matrix_ll",
            self.matrix_ll,
            FEEDBACK_MATRIX_MIN,
            FEEDBACK_MATRIX_MAX,
        )?;
        check_feedback_range(
            "matrix_lr",
            self.matrix_lr,
            FEEDBACK_MATRIX_MIN,
            FEEDBACK_MATRIX_MAX,
        )?;
        check_feedback_range(
            "matrix_rl",
            self.matrix_rl,
            FEEDBACK_MATRIX_MIN,
            FEEDBACK_MATRIX_MAX,
        )?;
        check_feedback_range(
            "matrix_rr",
            self.matrix_rr,
            FEEDBACK_MATRIX_MIN,
            FEEDBACK_MATRIX_MAX,
        )?;
        check_feedback_range(
            "feedback_low_cut_hz",
            self.feedback_low_cut_hz,
            TAP_LOW_CUT_HZ_MIN,
            TAP_LOW_CUT_HZ_MAX,
        )?;
        check_feedback_range(
            "feedback_high_cut_hz",
            self.feedback_high_cut_hz,
            TAP_HIGH_CUT_HZ_MIN,
            TAP_HIGH_CUT_HZ_MAX,
        )?;
        if self.feedback_low_cut_hz >= self.feedback_high_cut_hz {
            return Err(ModFxModelError::InvalidFilterOrder {
                context: "feedback",
                low_cut_hz: self.feedback_low_cut_hz,
                high_cut_hz: self.feedback_high_cut_hz,
            });
        }
        check_feedback_range(
            "feedback_resonance_q",
            self.feedback_resonance_q,
            FEEDBACK_RESONANCE_Q_MIN,
            FEEDBACK_RESONANCE_Q_MAX,
        )?;
        check_feedback_range(
            "diffusion_amount",
            self.diffusion_amount,
            FEEDBACK_DIFFUSION_AMOUNT_MIN,
            FEEDBACK_DIFFUSION_AMOUNT_MAX,
        )?;
        check_feedback_range(
            "diffusion_size_ms",
            self.diffusion_size_ms,
            FEEDBACK_DIFFUSION_SIZE_MS_MIN,
            FEEDBACK_DIFFUSION_SIZE_MS_MAX,
        )?;
        Ok(())
    }
}

fn check_tap_range(
    tap_index: usize,
    field: &'static str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), ModFxModelError> {
    if !value.is_finite() || value < min || value > max {
        return Err(ModFxModelError::InvalidTapRange { tap_index, field });
    }
    Ok(())
}

fn check_feedback_range(
    field: &'static str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), ModFxModelError> {
    if !value.is_finite() || value < min || value > max {
        return Err(ModFxModelError::InvalidFeedbackParam { field });
    }
    Ok(())
}

fn enforce_filter_order(low_cut_hz: &mut f32, high_cut_hz: &mut f32) {
    if *low_cut_hz >= *high_cut_hz {
        let bumped = (*low_cut_hz + 100.0).clamp(TAP_HIGH_CUT_HZ_MIN, TAP_HIGH_CUT_HZ_MAX);
        if *low_cut_hz < bumped {
            *high_cut_hz = bumped;
        } else {
            *high_cut_hz = TAP_HIGH_CUT_HZ_MAX;
            *low_cut_hz =
                (TAP_HIGH_CUT_HZ_MAX - 100.0).clamp(TAP_LOW_CUT_HZ_MIN, TAP_LOW_CUT_HZ_MAX);
        }
    }
}
