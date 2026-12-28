pub const EXPR_NARROW_VIEWPORT_WIDTH_PX: f32 = 1100.0;
pub const EXPR_DEFAULT_LANE_HEIGHT_PX: f32 = 112.0;
pub const EXPR_MIN_LANE_HEIGHT_PX: f32 = 72.0;
pub const EXPR_MAX_LANE_HEIGHT_PX: f32 = 220.0;
pub const EXPR_HUMANIZE_STEP_PCT: i8 = 10;
pub const EXPR_MAX_TIMING_JITTER_TICKS: i64 = 30;
pub const EXPR_MAX_VELOCITY_JITTER: i16 = 24;
pub const VELOCITY_MIN: i32 = 1;
pub const VELOCITY_MAX: i32 = 127;
pub const VELOCITY_DEFAULT: i32 = 100;
pub const CC_MIN: i32 = 0;
pub const CC_MAX: i32 = 127;
pub const MOD_WHEEL_DEFAULT: i32 = 0;
pub const EXPRESSION_DEFAULT: i32 = 100;
pub const PITCH_BEND_MIN: i32 = -8192;
pub const PITCH_BEND_MAX: i32 = 8191;
pub const PITCH_BEND_DEFAULT: i32 = 0;
pub const EXPR_SCALE_DOWN_FACTOR: f32 = 0.85;
pub const EXPR_SCALE_UP_FACTOR: f32 = 1.15;

pub const KEY_EXPR_ROOT: u64 = 0xD2E0_0001;
pub const KEY_EXPR_TOOLBAR_ROW: u64 = 0xD2E0_0002;
pub const KEY_EXPR_HUMANIZE_ROW: u64 = 0xD2E0_0003;
pub const KEY_EXPR_CANVAS: u64 = 0xD2E0_0004;
pub const KEY_EXPR_LANE_SEG: u64 = 0xD2E0_0005;
pub const KEY_EXPR_TOOL_SEG: u64 = 0xD2E0_0006;
pub const KEY_EXPR_SCALE_DOWN_BTN: u64 = 0xD2E0_0007;
pub const KEY_EXPR_SCALE_UP_BTN: u64 = 0xD2E0_0008;
pub const KEY_EXPR_RAMP_BTN: u64 = 0xD2E0_0009;
pub const KEY_EXPR_RESET_LANE_BTN: u64 = 0xD2E0_000A;
pub const KEY_EXPR_UNDO_BTN: u64 = 0xD2E0_000B;
pub const KEY_EXPR_REDO_BTN: u64 = 0xD2E0_000C;
pub const KEY_EXPR_SCALE_HIGHLIGHT_BTN: u64 = 0xD2E0_000D;
pub const KEY_EXPR_SCALE_SNAP_BTN: u64 = 0xD2E0_000E;
pub const KEY_EXPR_SCALE_ROOT_PREV_BTN: u64 = 0xD2E0_000F;
pub const KEY_EXPR_SCALE_ROOT_NEXT_BTN: u64 = 0xD2E0_0010;
pub const KEY_EXPR_SCALE_KIND_NEXT_BTN: u64 = 0xD2E0_0011;
pub const KEY_EXPR_APPLY_SCALE_BTN: u64 = 0xD2E0_0012;
pub const KEY_EXPR_LEGATO_BTN: u64 = 0xD2E0_0013;
pub const KEY_EXPR_HUMANIZE_TIMING_DEC_BTN: u64 = 0xD2E0_0014;
pub const KEY_EXPR_HUMANIZE_TIMING_INC_BTN: u64 = 0xD2E0_0015;
pub const KEY_EXPR_HUMANIZE_VEL_DEC_BTN: u64 = 0xD2E0_0016;
pub const KEY_EXPR_HUMANIZE_VEL_INC_BTN: u64 = 0xD2E0_0017;
pub const KEY_EXPR_HUMANIZE_APPLY_BTN: u64 = 0xD2E0_0018;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ExpressionLaneKind {
    #[default]
    Velocity,
    ModWheel,
    Expression,
    PitchBend,
}

impl ExpressionLaneKind {
    pub const ALL: [Self; 4] = [
        Self::Velocity,
        Self::ModWheel,
        Self::Expression,
        Self::PitchBend,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Velocity => 0,
            Self::ModWheel => 1,
            Self::Expression => 2,
            Self::PitchBend => 3,
        }
    }

    pub const fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::ModWheel,
            2 => Self::Expression,
            3 => Self::PitchBend,
            _ => Self::Velocity,
        }
    }

    pub const fn min_value(self) -> i32 {
        match self {
            Self::Velocity => VELOCITY_MIN,
            Self::ModWheel | Self::Expression => CC_MIN,
            Self::PitchBend => PITCH_BEND_MIN,
        }
    }

    pub const fn max_value(self) -> i32 {
        match self {
            Self::Velocity => VELOCITY_MAX,
            Self::ModWheel | Self::Expression => CC_MAX,
            Self::PitchBend => PITCH_BEND_MAX,
        }
    }

    pub const fn default_value(self) -> i32 {
        match self {
            Self::Velocity => VELOCITY_DEFAULT,
            Self::ModWheel => MOD_WHEEL_DEFAULT,
            Self::Expression => EXPRESSION_DEFAULT,
            Self::PitchBend => PITCH_BEND_DEFAULT,
        }
    }

    pub const fn is_bipolar(self) -> bool {
        matches!(self, Self::PitchBend)
    }

    pub const fn storage_tag(self) -> Option<&'static str> {
        match self {
            Self::Velocity => None,
            Self::ModWheel => Some("mod_wheel"),
            Self::Expression => Some("expression"),
            Self::PitchBend => Some("pitch_bend"),
        }
    }

    pub fn normalize(self, value: i32) -> f32 {
        let min = self.min_value() as f32;
        let max = self.max_value() as f32;
        let clamped = (value as f32).clamp(min, max);
        (clamped - min) / (max - min)
    }

    pub fn denormalize(self, norm: f32) -> i32 {
        let clamped = if norm.is_finite() {
            norm.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let min = self.min_value() as f32;
        let max = self.max_value() as f32;
        (min + (max - min) * clamped).round().clamp(min, max) as i32
    }

    pub fn value_to_bus_f64(self, value: i32) -> f64 {
        let clamped = value.clamp(self.min_value(), self.max_value());
        match self {
            Self::PitchBend => {
                if clamped >= 0 {
                    f64::from(clamped) / f64::from(PITCH_BEND_MAX)
                } else {
                    f64::from(clamped) / f64::from(-PITCH_BEND_MIN)
                }
            }
            Self::Velocity | Self::ModWheel | Self::Expression => {
                f64::from(clamped) / f64::from(CC_MAX)
            }
        }
    }

    pub fn bus_f64_to_value(self, raw: f64) -> i32 {
        if !raw.is_finite() {
            return self.default_value();
        }
        match self {
            Self::PitchBend => {
                let c = raw.clamp(-1.0, 1.0);
                let scaled = if c >= 0.0 {
                    c * f64::from(PITCH_BEND_MAX)
                } else {
                    c * f64::from(-PITCH_BEND_MIN)
                };
                scaled
                    .round()
                    .clamp(f64::from(PITCH_BEND_MIN), f64::from(PITCH_BEND_MAX))
                    as i32
            }
            Self::Velocity => (raw.clamp(0.0, 1.0) * f64::from(VELOCITY_MAX))
                .round()
                .clamp(f64::from(VELOCITY_MIN), f64::from(VELOCITY_MAX))
                as i32,
            Self::ModWheel | Self::Expression => (raw.clamp(0.0, 1.0) * f64::from(CC_MAX))
                .round()
                .clamp(f64::from(CC_MIN), f64::from(CC_MAX))
                as i32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ExpressionEditTool {
    #[default]
    Draw,
    MarqueeScale,
    LinearRamp,
}

impl ExpressionEditTool {
    pub const fn index(self) -> usize {
        match self {
            Self::Draw => 0,
            Self::MarqueeScale => 1,
            Self::LinearRamp => 2,
        }
    }

    pub const fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::MarqueeScale,
            2 => Self::LinearRamp,
            _ => Self::Draw,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MusicalScaleKind {
    Chromatic,
    #[default]
    Major,
    NaturalMinor,
    PentatonicMajor,
    PentatonicMinor,
    Dorian,
    HarmonicMinor,
}

impl MusicalScaleKind {
    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Self::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            Self::Major => &[0, 2, 4, 5, 7, 9, 11],
            Self::NaturalMinor => &[0, 2, 3, 5, 7, 8, 10],
            Self::PentatonicMajor => &[0, 2, 4, 7, 9],
            Self::PentatonicMinor => &[0, 3, 5, 7, 10],
            Self::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Self::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Chromatic => Self::Major,
            Self::Major => Self::NaturalMinor,
            Self::NaturalMinor => Self::PentatonicMajor,
            Self::PentatonicMajor => Self::PentatonicMinor,
            Self::PentatonicMinor => Self::Dorian,
            Self::Dorian => Self::HarmonicMinor,
            Self::HarmonicMinor => Self::Chromatic,
        }
    }

    pub fn is_pitch_in_scale(self, root_pitch_class: u8, pitch: u8) -> bool {
        let rel = (pitch + 12 - (root_pitch_class % 12)) % 12;
        self.intervals().contains(&rel)
    }

    pub fn snap_pitch(self, root_pitch_class: u8, pitch: u8) -> u8 {
        let clamped = pitch.min(127);
        if self.is_pitch_in_scale(root_pitch_class, clamped) {
            return clamped;
        }
        for delta in 1..=6_u8 {
            if let Some(down) = clamped.checked_sub(delta)
                && self.is_pitch_in_scale(root_pitch_class, down)
            {
                return down;
            }
            if let Some(up) = clamped.checked_add(delta)
                && up <= 127
                && self.is_pitch_in_scale(root_pitch_class, up)
            {
                return up;
            }
        }
        clamped
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleGuideConfig {
    pub root_pitch_class: u8,
    pub kind: MusicalScaleKind,
    pub highlight_enabled: bool,
    pub snap_enabled: bool,
}

impl Default for ScaleGuideConfig {
    fn default() -> Self {
        Self {
            root_pitch_class: 0,
            kind: MusicalScaleKind::Major,
            highlight_enabled: true,
            snap_enabled: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizeConfig {
    pub timing_strength_pct: u8,
    pub velocity_strength_pct: u8,
    pub seed: u64,
}

impl Default for HumanizeConfig {
    fn default() -> Self {
        Self {
            timing_strength_pct: 30,
            velocity_strength_pct: 25,
            seed: 0x2026_0180,
        }
    }
}

impl HumanizeConfig {
    pub fn adjust_timing(&mut self, delta: i8) -> bool {
        let next = (i16::from(self.timing_strength_pct) + i16::from(delta)).clamp(0, 100) as u8;
        if next == self.timing_strength_pct {
            return false;
        }
        self.timing_strength_pct = next;
        true
    }

    pub fn adjust_velocity(&mut self, delta: i8) -> bool {
        let next = (i16::from(self.velocity_strength_pct) + i16::from(delta)).clamp(0, 100) as u8;
        if next == self.velocity_strength_pct {
            return false;
        }
        self.velocity_strength_pct = next;
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpressionMarquee {
    pub start_tick: u64,
    pub end_tick: u64,
    pub min_norm: f32,
    pub max_norm: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpressionRampDraft {
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_value: i32,
    pub end_value: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpressionNodeDisplay {
    pub id_raw: u64,
    pub tick: u64,
    pub value: i32,
    pub normalized: f32,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PianoRollExprAction {
    SelectLane(ExpressionLaneKind),
    SelectTool(ExpressionEditTool),
    ToggleScaleHighlight,
    ToggleScaleSnap,
    StepScaleRoot(i8),
    CycleScaleKind,
    ApplyScaleSnap,
    ApplyLegato,
    ApplyLinearRamp,
    ScaleSelectedValues(f32),
    ResetActiveLane,
    AdjustHumanizeTiming(i8),
    AdjustHumanizeVelocity(i8),
    ApplyHumanize,
    Undo,
    Redo,
}
