use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const DEFAULT_PPQ: u32 = 960;
pub const MIN_PPQ: u32 = 24;
pub const MAX_PPQ: u32 = 9600;
pub const MAX_MIDI_CHANNEL: u8 = 15;
pub const MAX_MIDI_PITCH: u8 = 127;
pub const MIN_MIDI_VELOCITY: u8 = 1;
pub const MAX_MIDI_VELOCITY: u8 = 127;
pub const BPS_SCALE: u32 = 10_000;
pub const STRAIGHT_SWING_RATIO_BPS: u16 = 5_000;
pub const MIN_SWING_RATIO_BPS: u16 = 2_500;
pub const MAX_SWING_RATIO_BPS: u16 = 7_500;
pub const TRIPLET_SWING_RATIO_BPS: u16 = 6_667;
pub const CLASSIC_SWING_16TH_LIGHT_BPS: u16 = 5_400;
pub const CLASSIC_SWING_16TH_MEDIUM_BPS: u16 = 5_800;
pub const CLASSIC_SWING_16TH_HEAVY_BPS: u16 = 6_200;
pub const MAX_CYCLE_STEPS: usize = 16;
pub const MAX_MICRO_OFFSET_TICKS: i32 = 480;
pub const MAX_HUMANIZE_TIMING_TICKS: u16 = 240;
pub const MAX_HUMANIZE_VELOCITY: u8 = 64;
pub const MAX_HUMANIZE_BIAS_TICKS: i16 = 240;
pub const MIN_NOTE_DURATION_TICKS: u64 = 1;

const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0000_0100_0000_01b3;
const SALT_TIMING: u64 = 0x5449_4d49_4e47_0001;
const SALT_VELOCITY: u64 = 0x5645_4c4f_4349_0002;
const SALT_DURATION: u64 = 0x4455_5241_5449_0003;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwingHumanizeError {
    InvalidPpq { ppq: u32 },
    InvalidLegacyPpq { ppq: u32 },
    GridTooFine { grid: &'static str, ppq: u32 },
    SwingRatioOutOfRange { ratio_bps: u16 },
    StrengthOutOfRange { strength_bps: u16 },
    VelocityStrengthOutOfRange { strength_bps: u16 },
    ActiveStepsOutOfRange { steps: usize },
    MicroOffsetOutOfRange { step: usize, offset_ticks: i32 },
    VelocityOffsetOutOfRange { step: usize, offset: i16 },
    HumanizeTimingOutOfRange { ticks: u16 },
    HumanizeDurationOutOfRange { ticks: u16 },
    HumanizeVelocityOutOfRange { velocity: u8 },
    HumanizeBiasOutOfRange { ticks: i16 },
    InvalidChannel { note_id: u64, channel: u8 },
    InvalidPitch { note_id: u64, pitch: u8 },
    InvalidDuration { note_id: u64 },
    InvalidVelocity { note_id: u64, velocity: u8 },
    InvalidMinDuration { ticks: u64 },
    NumericOverflow,
}

impl fmt::Display for SwingHumanizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(
                    f,
                    "每四分音符刻度数（PPQ）无效：{ppq}，合法范围为 {MIN_PPQ}..={MAX_PPQ}"
                )
            }
            Self::InvalidLegacyPpq { ppq } => {
                write!(f, "历史工程 PPQ 无效：{ppq}，合法范围为 1..={MAX_PPQ}")
            }
            Self::GridTooFine { grid, ppq } => {
                write!(f, "量化网格 {grid} 在 PPQ={ppq} 下小于 1 刻度，无法处理")
            }
            Self::SwingRatioOutOfRange { ratio_bps } => {
                write!(
                    f,
                    "摇摆比例无效：{ratio_bps} 基点，合法范围为 {MIN_SWING_RATIO_BPS}..={MAX_SWING_RATIO_BPS}"
                )
            }
            Self::StrengthOutOfRange { strength_bps } => {
                write!(
                    f,
                    "量化强度无效：{strength_bps} 基点，合法范围为 0..={BPS_SCALE}"
                )
            }
            Self::VelocityStrengthOutOfRange { strength_bps } => {
                write!(
                    f,
                    "力度模板强度无效：{strength_bps} 基点，合法范围为 0..={BPS_SCALE}"
                )
            }
            Self::ActiveStepsOutOfRange { steps } => {
                write!(
                    f,
                    "模板有效步数无效：{steps}，合法范围为 1..={MAX_CYCLE_STEPS}"
                )
            }
            Self::MicroOffsetOutOfRange { step, offset_ticks } => {
                write!(
                    f,
                    "第 {step} 步微偏移量超出范围：{offset_ticks} 刻度，合法范围为 -{MAX_MICRO_OFFSET_TICKS}..={MAX_MICRO_OFFSET_TICKS}"
                )
            }
            Self::VelocityOffsetOutOfRange { step, offset } => {
                write!(
                    f,
                    "第 {step} 步力度偏移量超出范围：{offset}，合法范围为 -127..=127"
                )
            }
            Self::HumanizeTimingOutOfRange { ticks } => {
                write!(
                    f,
                    "人性化时机抖动上限无效：{ticks} 刻度，合法范围为 0..={MAX_HUMANIZE_TIMING_TICKS}"
                )
            }
            Self::HumanizeDurationOutOfRange { ticks } => {
                write!(
                    f,
                    "人性化时值抖动上限无效：{ticks} 刻度，合法范围为 0..={MAX_HUMANIZE_TIMING_TICKS}"
                )
            }
            Self::HumanizeVelocityOutOfRange { velocity } => {
                write!(
                    f,
                    "人性化力度抖动上限无效：{velocity}，合法范围为 0..={MAX_HUMANIZE_VELOCITY}"
                )
            }
            Self::HumanizeBiasOutOfRange { ticks } => {
                write!(
                    f,
                    "人性化整体偏移量超出范围：{ticks} 刻度，合法范围为 -{MAX_HUMANIZE_BIAS_TICKS}..={MAX_HUMANIZE_BIAS_TICKS}"
                )
            }
            Self::InvalidChannel { note_id, channel } => {
                write!(
                    f,
                    "音符 {note_id} 通道无效：{channel}，合法范围为 0..={MAX_MIDI_CHANNEL}"
                )
            }
            Self::InvalidPitch { note_id, pitch } => {
                write!(
                    f,
                    "音符 {note_id} 音高无效：{pitch}，合法范围为 0..={MAX_MIDI_PITCH}"
                )
            }
            Self::InvalidDuration { note_id } => {
                write!(f, "音符 {note_id} 时值无效，必须大于或等于 1 刻度")
            }
            Self::InvalidVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 力度无效：{velocity}，合法范围为 {MIN_MIDI_VELOCITY}..={MAX_MIDI_VELOCITY}"
                )
            }
            Self::InvalidMinDuration { ticks } => {
                write!(
                    f,
                    "最小音符时值无效：{ticks} 刻度，必须大于或等于 {MIN_NOTE_DURATION_TICKS}"
                )
            }
            Self::NumericOverflow => write!(f, "计算过程发生数值溢出"),
        }
    }
}

impl Error for SwingHumanizeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SwingGrid {
    Quarter,
    QuarterTriplet,
    Eighth,
    EighthTriplet,
    #[default]
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    ThirtySecondTriplet,
    SixtyFourth,
    SixtyFourthTriplet,
}

impl SwingGrid {
    pub const ALL: [Self; 10] = [
        Self::Quarter,
        Self::QuarterTriplet,
        Self::Eighth,
        Self::EighthTriplet,
        Self::Sixteenth,
        Self::SixteenthTriplet,
        Self::ThirtySecond,
        Self::ThirtySecondTriplet,
        Self::SixtyFourth,
        Self::SixtyFourthTriplet,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Quarter => "1/4",
            Self::QuarterTriplet => "1/4T",
            Self::Eighth => "1/8",
            Self::EighthTriplet => "1/8T",
            Self::Sixteenth => "1/16",
            Self::SixteenthTriplet => "1/16T",
            Self::ThirtySecond => "1/32",
            Self::ThirtySecondTriplet => "1/32T",
            Self::SixtyFourth => "1/64",
            Self::SixtyFourthTriplet => "1/64T",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Quarter => 0,
            Self::QuarterTriplet => 1,
            Self::Eighth => 2,
            Self::EighthTriplet => 3,
            Self::Sixteenth => 4,
            Self::SixteenthTriplet => 5,
            Self::ThirtySecond => 6,
            Self::ThirtySecondTriplet => 7,
            Self::SixtyFourth => 8,
            Self::SixtyFourthTriplet => 9,
        }
    }

    pub const fn is_triplet(self) -> bool {
        matches!(
            self,
            Self::QuarterTriplet
                | Self::EighthTriplet
                | Self::SixteenthTriplet
                | Self::ThirtySecondTriplet
                | Self::SixtyFourthTriplet
        )
    }

    pub const fn numerator_denominator(self) -> (u32, u32) {
        match self {
            Self::Quarter => (1, 1),
            Self::QuarterTriplet => (2, 3),
            Self::Eighth => (1, 2),
            Self::EighthTriplet => (1, 3),
            Self::Sixteenth => (1, 4),
            Self::SixteenthTriplet => (1, 6),
            Self::ThirtySecond => (1, 8),
            Self::ThirtySecondTriplet => (1, 12),
            Self::SixtyFourth => (1, 16),
            Self::SixtyFourthTriplet => (1, 24),
        }
    }

    pub fn ticks(self, ppq: u32) -> Result<u32, SwingHumanizeError> {
        validate_ppq(ppq)?;
        let (num, den) = self.numerator_denominator();
        let numerator = u64::from(ppq)
            .checked_mul(u64::from(num))
            .ok_or(SwingHumanizeError::NumericOverflow)?;
        let result = numerator / u64::from(den);
        if result == 0 {
            return Err(SwingHumanizeError::GridTooFine {
                grid: self.label(),
                ppq,
            });
        }
        u32::try_from(result).map_err(|_| SwingHumanizeError::NumericOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SwingTemplateKind {
    #[default]
    Straight,
    SixteenthLight54,
    SixteenthMedium58,
    SixteenthHeavy62,
    SixteenthTripletFeel,
    EighthTripletFeel,
    LaidBackPocket,
    Custom,
}

impl SwingTemplateKind {
    pub const fn code(self) -> u8 {
        match self {
            Self::Straight => 0,
            Self::SixteenthLight54 => 1,
            Self::SixteenthMedium58 => 2,
            Self::SixteenthHeavy62 => 3,
            Self::SixteenthTripletFeel => 4,
            Self::EighthTripletFeel => 5,
            Self::LaidBackPocket => 6,
            Self::Custom => 7,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwingTemplate {
    pub kind: SwingTemplateKind,
    pub name: String,
    pub grid: SwingGrid,
    pub pair_ratio_bps: u16,
    pub active_steps: usize,
    pub step_micro_offsets_ticks: [i32; MAX_CYCLE_STEPS],
    pub step_velocity_offsets: [i16; MAX_CYCLE_STEPS],
}

impl Default for SwingTemplate {
    fn default() -> Self {
        Self::straight()
    }
}

impl SwingTemplate {
    pub fn straight() -> Self {
        Self {
            kind: SwingTemplateKind::Straight,
            name: String::from("直拍标准"),
            grid: SwingGrid::Sixteenth,
            pair_ratio_bps: STRAIGHT_SWING_RATIO_BPS,
            active_steps: MAX_CYCLE_STEPS,
            step_micro_offsets_ticks: [0; MAX_CYCLE_STEPS],
            step_velocity_offsets: [0; MAX_CYCLE_STEPS],
        }
    }

    pub fn swing_16th_54() -> Self {
        Self {
            kind: SwingTemplateKind::SixteenthLight54,
            name: String::from("十六分轻摇摆54"),
            grid: SwingGrid::Sixteenth,
            pair_ratio_bps: CLASSIC_SWING_16TH_LIGHT_BPS,
            active_steps: MAX_CYCLE_STEPS,
            step_micro_offsets_ticks: [0; MAX_CYCLE_STEPS],
            step_velocity_offsets: [8, -6, 2, -6, 6, -6, 2, -6, 8, -6, 2, -6, 6, -6, 2, -6],
        }
    }

    pub fn swing_16th_58() -> Self {
        Self {
            kind: SwingTemplateKind::SixteenthMedium58,
            name: String::from("十六分经典摇摆58"),
            grid: SwingGrid::Sixteenth,
            pair_ratio_bps: CLASSIC_SWING_16TH_MEDIUM_BPS,
            active_steps: MAX_CYCLE_STEPS,
            step_micro_offsets_ticks: [0; MAX_CYCLE_STEPS],
            step_velocity_offsets: [
                12, -10, 4, -8, 10, -10, 4, -8, 12, -10, 4, -8, 10, -10, 4, -8,
            ],
        }
    }

    pub fn swing_16th_62() -> Self {
        Self {
            kind: SwingTemplateKind::SixteenthHeavy62,
            name: String::from("十六分重摇摆62"),
            grid: SwingGrid::Sixteenth,
            pair_ratio_bps: CLASSIC_SWING_16TH_HEAVY_BPS,
            active_steps: MAX_CYCLE_STEPS,
            step_micro_offsets_ticks: [0; MAX_CYCLE_STEPS],
            step_velocity_offsets: [
                16, -12, 6, -10, 14, -12, 6, -10, 16, -12, 6, -10, 14, -12, 6, -10,
            ],
        }
    }

    pub fn swing_16th_triplet_feel() -> Self {
        Self {
            kind: SwingTemplateKind::SixteenthTripletFeel,
            name: String::from("十六分三连音律动"),
            grid: SwingGrid::Sixteenth,
            pair_ratio_bps: TRIPLET_SWING_RATIO_BPS,
            active_steps: MAX_CYCLE_STEPS,
            step_micro_offsets_ticks: [0; MAX_CYCLE_STEPS],
            step_velocity_offsets: [
                14, -10, 4, -10, 12, -10, 4, -10, 14, -10, 4, -10, 12, -10, 4, -10,
            ],
        }
    }

    pub fn swing_8th_triplet_feel() -> Self {
        Self {
            kind: SwingTemplateKind::EighthTripletFeel,
            name: String::from("八分三连音律动"),
            grid: SwingGrid::Eighth,
            pair_ratio_bps: TRIPLET_SWING_RATIO_BPS,
            active_steps: 8,
            step_micro_offsets_ticks: [0; MAX_CYCLE_STEPS],
            step_velocity_offsets: [12, -8, 6, -8, 10, -8, 6, -8, 0, 0, 0, 0, 0, 0, 0, 0],
        }
    }

    pub fn laid_back_pocket() -> Self {
        Self {
            kind: SwingTemplateKind::LaidBackPocket,
            name: String::from("后仰律动口袋"),
            grid: SwingGrid::Sixteenth,
            pair_ratio_bps: 5_600,
            active_steps: MAX_CYCLE_STEPS,
            step_micro_offsets_ticks: [0, 8, 12, 16, 10, 8, 12, 16, 0, 8, 12, 16, 10, 8, 12, 16],
            step_velocity_offsets: [
                10, -8, -4, -10, 14, -8, -2, -12, 10, -8, -4, -10, 14, -8, 0, -10,
            ],
        }
    }

    pub fn validate(&self) -> Result<(), SwingHumanizeError> {
        if !(MIN_SWING_RATIO_BPS..=MAX_SWING_RATIO_BPS).contains(&self.pair_ratio_bps) {
            return Err(SwingHumanizeError::SwingRatioOutOfRange {
                ratio_bps: self.pair_ratio_bps,
            });
        }
        if self.active_steps == 0 || self.active_steps > MAX_CYCLE_STEPS {
            return Err(SwingHumanizeError::ActiveStepsOutOfRange {
                steps: self.active_steps,
            });
        }
        for (step, &offset_ticks) in self.step_micro_offsets_ticks.iter().enumerate() {
            if !(-MAX_MICRO_OFFSET_TICKS..=MAX_MICRO_OFFSET_TICKS).contains(&offset_ticks) {
                return Err(SwingHumanizeError::MicroOffsetOutOfRange { step, offset_ticks });
            }
        }
        for (step, &offset) in self.step_velocity_offsets.iter().enumerate() {
            if !(-127..=127).contains(&offset) {
                return Err(SwingHumanizeError::VelocityOffsetOutOfRange { step, offset });
            }
        }
        Ok(())
    }

    pub fn pair_offset_ticks(&self, grid_ticks: u32) -> i64 {
        let delta_bps = i128::from(self.pair_ratio_bps) - i128::from(STRAIGHT_SWING_RATIO_BPS);
        let numerator = 2_i128 * i128::from(grid_ticks) * delta_bps;
        div_round_nearest_i128(numerator, i128::from(BPS_SCALE)) as i64
    }

    pub fn step_micro_offset(&self, step_index: u64) -> i32 {
        let idx = (step_index as usize) % self.active_steps.max(1);
        self.step_micro_offsets_ticks[idx]
    }

    pub fn step_velocity_offset(&self, step_index: u64) -> i16 {
        let idx = (step_index as usize) % self.active_steps.max(1);
        self.step_velocity_offsets[idx]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizeSettings {
    pub strength_bps: u16,
    pub velocity_strength_bps: u16,
    pub window_ticks: Option<u64>,
}

impl Default for QuantizeSettings {
    fn default() -> Self {
        Self {
            strength_bps: BPS_SCALE as u16,
            velocity_strength_bps: BPS_SCALE as u16,
            window_ticks: None,
        }
    }
}

impl QuantizeSettings {
    pub fn validate(&self) -> Result<(), SwingHumanizeError> {
        if u32::from(self.strength_bps) > BPS_SCALE {
            return Err(SwingHumanizeError::StrengthOutOfRange {
                strength_bps: self.strength_bps,
            });
        }
        if u32::from(self.velocity_strength_bps) > BPS_SCALE {
            return Err(SwingHumanizeError::VelocityStrengthOutOfRange {
                strength_bps: self.velocity_strength_bps,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizeSettings {
    pub seed: u64,
    pub timing_jitter_ticks: u16,
    pub velocity_jitter: u8,
    pub duration_jitter_ticks: u16,
    pub timing_bias_ticks: i16,
    pub enabled: bool,
}

impl Default for HumanizeSettings {
    fn default() -> Self {
        Self {
            seed: 0,
            timing_jitter_ticks: 0,
            velocity_jitter: 0,
            duration_jitter_ticks: 0,
            timing_bias_ticks: 0,
            enabled: false,
        }
    }
}

impl HumanizeSettings {
    pub fn validate(&self) -> Result<(), SwingHumanizeError> {
        if self.timing_jitter_ticks > MAX_HUMANIZE_TIMING_TICKS {
            return Err(SwingHumanizeError::HumanizeTimingOutOfRange {
                ticks: self.timing_jitter_ticks,
            });
        }
        if self.duration_jitter_ticks > MAX_HUMANIZE_TIMING_TICKS {
            return Err(SwingHumanizeError::HumanizeDurationOutOfRange {
                ticks: self.duration_jitter_ticks,
            });
        }
        if self.velocity_jitter > MAX_HUMANIZE_VELOCITY {
            return Err(SwingHumanizeError::HumanizeVelocityOutOfRange {
                velocity: self.velocity_jitter,
            });
        }
        if !(-MAX_HUMANIZE_BIAS_TICKS..=MAX_HUMANIZE_BIAS_TICKS).contains(&self.timing_bias_ticks) {
            return Err(SwingHumanizeError::HumanizeBiasOutOfRange {
                ticks: self.timing_bias_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    Preserve,
    Truncate {
        min_duration_ticks: u64,
        min_gap_ticks: u64,
    },
}

impl Default for OverlapPolicy {
    fn default() -> Self {
        Self::Truncate {
            min_duration_ticks: MIN_NOTE_DURATION_TICKS,
            min_gap_ticks: 0,
        }
    }
}

impl OverlapPolicy {
    pub fn validate(&self) -> Result<(), SwingHumanizeError> {
        if let Self::Truncate {
            min_duration_ticks, ..
        } = self
            && *min_duration_ticks < MIN_NOTE_DURATION_TICKS
        {
            return Err(SwingHumanizeError::InvalidMinDuration {
                ticks: *min_duration_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNote {
    pub id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

impl MidiNote {
    pub fn validate(&self) -> Result<(), SwingHumanizeError> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(SwingHumanizeError::InvalidChannel {
                note_id: self.id,
                channel: self.channel,
            });
        }
        if self.pitch > MAX_MIDI_PITCH {
            return Err(SwingHumanizeError::InvalidPitch {
                note_id: self.id,
                pitch: self.pitch,
            });
        }
        if self.duration_ticks == 0 {
            return Err(SwingHumanizeError::InvalidDuration { note_id: self.id });
        }
        if self.velocity < MIN_MIDI_VELOCITY || self.velocity > MAX_MIDI_VELOCITY {
            return Err(SwingHumanizeError::InvalidVelocity {
                note_id: self.id,
                velocity: self.velocity,
            });
        }
        Ok(())
    }

    pub fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn next_signed_range(&mut self, max_abs: i64) -> i64 {
        if max_abs <= 0 {
            return 0;
        }
        let span = (max_abs as u64).saturating_mul(2).saturating_add(1);
        let raw = self.next_u64() % span;
        (raw as i64) - max_abs
    }

    pub fn derive_signed_delta(
        seed: u64,
        note_id: u64,
        step_index: u64,
        channel: u8,
        salt: u64,
        max_abs: i64,
    ) -> i64 {
        if max_abs <= 0 {
            return 0;
        }
        let mut mixed = seed;
        mixed ^= note_id.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        mixed = mixed.rotate_left(17) ^ step_index.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = mixed.rotate_left(13) ^ u64::from(channel).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^= salt;
        let mut rng = Self::new(mixed);
        rng.next_signed_range(max_abs)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwingHumanizeConfig {
    pub ppq: u32,
    pub template: SwingTemplate,
    pub quantize: QuantizeSettings,
    pub humanize: HumanizeSettings,
    pub overlap_policy: OverlapPolicy,
}

impl Default for SwingHumanizeConfig {
    fn default() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            template: SwingTemplate::straight(),
            quantize: QuantizeSettings::default(),
            humanize: HumanizeSettings::default(),
            overlap_policy: OverlapPolicy::default(),
        }
    }
}

impl SwingHumanizeConfig {
    pub fn validate(&self) -> Result<(), SwingHumanizeError> {
        validate_ppq(self.ppq)?;
        self.template.validate()?;
        let _ = self.template.grid.ticks(self.ppq)?;
        self.quantize.validate()?;
        self.humanize.validate()?;
        self.overlap_policy.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessedNote {
    pub note: MidiNote,
    pub in_quantize_window: bool,
    pub quantize_delta_ticks: i64,
    pub humanize_delta_ticks: i64,
    pub humanize_velocity_delta: i16,
    pub overlap_trimmed_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwingHumanizeSummary {
    pub total_notes: usize,
    pub quantized_notes: usize,
    pub skipped_outside_window: usize,
    pub humanized_notes: usize,
    pub overlap_trimmed_notes: usize,
    pub total_trimmed_ticks: u64,
    pub max_abs_shift_ticks: u64,
    pub digest_fnv1a64: u64,
    pub digest_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwingHumanizeResult {
    pub notes: Vec<MidiNote>,
    pub details: Vec<ProcessedNote>,
    pub summary: SwingHumanizeSummary,
}

pub fn validate_ppq(ppq: u32) -> Result<(), SwingHumanizeError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(SwingHumanizeError::InvalidPpq { ppq });
    }
    Ok(())
}

pub fn normalize_legacy_tick(raw_tick: i64, source_ppq: u32) -> Result<i64, SwingHumanizeError> {
    if source_ppq == 0 || source_ppq > MAX_PPQ {
        return Err(SwingHumanizeError::InvalidLegacyPpq { ppq: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(DEFAULT_PPQ);
    let rounded = div_round_nearest_i128(numerator, i128::from(source_ppq));
    i64::try_from(rounded).map_err(|_| SwingHumanizeError::NumericOverflow)
}

pub fn process_notes(
    notes: &[MidiNote],
    config: &SwingHumanizeConfig,
) -> Result<SwingHumanizeResult, SwingHumanizeError> {
    config.validate()?;
    let grid_ticks = u64::from(config.template.grid.ticks(config.ppq)?);
    let swing_offset = config.template.pair_offset_ticks(grid_ticks as u32);

    let mut processed_notes = Vec::with_capacity(notes.len());
    let mut details = Vec::with_capacity(notes.len());
    let mut quantized_notes = 0_usize;
    let mut skipped_outside_window = 0_usize;
    let mut humanized_notes = 0_usize;
    let mut max_abs_shift_ticks = 0_u64;

    for note in notes {
        note.validate()?;
        let original_start = note.start_tick;
        let step_index = div_round_nearest_u64(original_start, grid_ticks);
        let snapped_tick = step_index
            .checked_mul(grid_ticks)
            .ok_or(SwingHumanizeError::NumericOverflow)?;
        let distance = original_start.abs_diff(snapped_tick);
        let in_window = config
            .quantize
            .window_ticks
            .is_none_or(|window| distance <= window);

        let mut target_start_i128 = i128::from(original_start);
        let mut quantize_delta_ticks = 0_i64;
        let mut new_velocity = note.velocity;

        if in_window {
            let pair_shift = if step_index % 2 == 1 { swing_offset } else { 0 };
            let micro_shift = i64::from(config.template.step_micro_offset(step_index));
            let ideal_start =
                (i128::from(snapped_tick) + i128::from(pair_shift) + i128::from(micro_shift))
                    .max(0);
            let raw_delta = ideal_start - i128::from(original_start);
            let scaled_delta = div_round_nearest_i128(
                raw_delta * i128::from(config.quantize.strength_bps),
                i128::from(BPS_SCALE),
            );
            target_start_i128 = (i128::from(original_start) + scaled_delta).max(0);
            quantize_delta_ticks = (target_start_i128 - i128::from(original_start)) as i64;
            if quantize_delta_ticks != 0 || config.quantize.strength_bps > 0 {
                quantized_notes += 1;
            }

            let template_vel_offset = i128::from(config.template.step_velocity_offset(step_index));
            let scaled_vel = div_round_nearest_i128(
                template_vel_offset * i128::from(config.quantize.velocity_strength_bps),
                i128::from(BPS_SCALE),
            );
            let vel_after_template = (i128::from(new_velocity) + scaled_vel)
                .clamp(i128::from(MIN_MIDI_VELOCITY), i128::from(MAX_MIDI_VELOCITY));
            new_velocity = vel_after_template as u8;
        } else {
            skipped_outside_window += 1;
        }

        let mut humanize_delta_ticks = 0_i64;
        let mut humanize_velocity_delta = 0_i16;
        let mut new_duration = note.duration_ticks;

        if config.humanize.enabled {
            let jitter_t = SplitMix64::derive_signed_delta(
                config.humanize.seed,
                note.id,
                step_index,
                note.channel,
                SALT_TIMING,
                i64::from(config.humanize.timing_jitter_ticks),
            );
            let bias_t = i64::from(config.humanize.timing_bias_ticks);
            let total_timing_h = jitter_t.saturating_add(bias_t);
            let shifted = (target_start_i128 + i128::from(total_timing_h)).max(0);
            humanize_delta_ticks = (shifted - target_start_i128) as i64;
            target_start_i128 = shifted;

            let jitter_v = SplitMix64::derive_signed_delta(
                config.humanize.seed,
                note.id,
                step_index,
                note.channel,
                SALT_VELOCITY,
                i64::from(config.humanize.velocity_jitter),
            );
            let vel_after_h = (i64::from(new_velocity) + jitter_v)
                .clamp(i64::from(MIN_MIDI_VELOCITY), i64::from(MAX_MIDI_VELOCITY));
            humanize_velocity_delta = (vel_after_h - i64::from(new_velocity)) as i16;
            new_velocity = vel_after_h as u8;

            let jitter_d = SplitMix64::derive_signed_delta(
                config.humanize.seed,
                note.id,
                step_index,
                note.channel,
                SALT_DURATION,
                i64::from(config.humanize.duration_jitter_ticks),
            );
            let dur_after_h = (i128::from(new_duration) + i128::from(jitter_d))
                .max(i128::from(MIN_NOTE_DURATION_TICKS));
            new_duration =
                u64::try_from(dur_after_h).map_err(|_| SwingHumanizeError::NumericOverflow)?;

            if humanize_delta_ticks != 0 || humanize_velocity_delta != 0 || jitter_d != 0 {
                humanized_notes += 1;
            }
        }

        let new_start_tick =
            u64::try_from(target_start_i128).map_err(|_| SwingHumanizeError::NumericOverflow)?;
        let abs_shift = new_start_tick.abs_diff(original_start);
        if abs_shift > max_abs_shift_ticks {
            max_abs_shift_ticks = abs_shift;
        }

        let updated = MidiNote {
            id: note.id,
            channel: note.channel,
            pitch: note.pitch,
            start_tick: new_start_tick,
            duration_ticks: new_duration,
            velocity: new_velocity,
        };
        processed_notes.push(updated);
        details.push(ProcessedNote {
            note: updated,
            in_quantize_window: in_window,
            quantize_delta_ticks,
            humanize_delta_ticks,
            humanize_velocity_delta,
            overlap_trimmed_ticks: 0,
        });
    }

    let mut overlap_trimmed_notes = 0_usize;
    let mut total_trimmed_ticks = 0_u64;
    if let OverlapPolicy::Truncate {
        min_duration_ticks,
        min_gap_ticks,
    } = config.overlap_policy
    {
        let (trimmed_count, trimmed_sum, trimmed_by_id) =
            resolve_overlaps(&mut processed_notes, min_duration_ticks, min_gap_ticks)?;
        overlap_trimmed_notes = trimmed_count;
        total_trimmed_ticks = trimmed_sum;

        let mut note_by_id = BTreeMap::new();
        for n in &processed_notes {
            note_by_id.insert(n.id, *n);
        }
        for detail in &mut details {
            if let Some(updated) = note_by_id.get(&detail.note.id) {
                detail.note = *updated;
            }
            if let Some(&trimmed) = trimmed_by_id.get(&detail.note.id) {
                detail.overlap_trimmed_ticks = trimmed;
            }
        }
    }

    processed_notes.sort_by_key(|n| (n.start_tick, n.channel, n.pitch, n.id));
    let digest_fnv1a64 = compute_deterministic_digest(&processed_notes, config);
    let digest_hex = format_digest_hex(digest_fnv1a64);

    Ok(SwingHumanizeResult {
        notes: processed_notes,
        details,
        summary: SwingHumanizeSummary {
            total_notes: notes.len(),
            quantized_notes,
            skipped_outside_window,
            humanized_notes,
            overlap_trimmed_notes,
            total_trimmed_ticks,
            max_abs_shift_ticks,
            digest_fnv1a64,
            digest_hex,
        },
    })
}

pub fn resolve_overlaps(
    notes: &mut [MidiNote],
    min_duration_ticks: u64,
    min_gap_ticks: u64,
) -> Result<(usize, u64, BTreeMap<u64, u64>), SwingHumanizeError> {
    if min_duration_ticks < MIN_NOTE_DURATION_TICKS {
        return Err(SwingHumanizeError::InvalidMinDuration {
            ticks: min_duration_ticks,
        });
    }
    let mut groups: BTreeMap<(u8, u8), Vec<usize>> = BTreeMap::new();
    for (idx, note) in notes.iter().enumerate() {
        groups
            .entry((note.channel, note.pitch))
            .or_default()
            .push(idx);
    }

    let mut trimmed_notes = 0_usize;
    let mut total_trimmed = 0_u64;
    let mut trimmed_by_id: BTreeMap<u64, u64> = BTreeMap::new();

    for indices in groups.values_mut() {
        indices.sort_by_key(|&i| (notes[i].start_tick, notes[i].id));
        for pair in indices.windows(2) {
            let prev_idx = pair[0];
            let next_idx = pair[1];
            let prev_start = notes[prev_idx].start_tick;
            let prev_dur = notes[prev_idx].duration_ticks;
            let prev_end = prev_start.saturating_add(prev_dur);
            let next_start = notes[next_idx].start_tick;
            let limit_end = next_start.saturating_sub(min_gap_ticks);

            if prev_end > limit_end {
                let allowed_dur = limit_end.saturating_sub(prev_start).max(min_duration_ticks);
                if allowed_dur < prev_dur {
                    let trimmed = prev_dur - allowed_dur;
                    notes[prev_idx].duration_ticks = allowed_dur;
                    trimmed_notes += 1;
                    total_trimmed = total_trimmed.saturating_add(trimmed);
                    trimmed_by_id.insert(notes[prev_idx].id, trimmed);
                }
            }
        }
    }

    Ok((trimmed_notes, total_trimmed, trimmed_by_id))
}

pub fn compute_deterministic_digest(notes: &[MidiNote], config: &SwingHumanizeConfig) -> u64 {
    let mut hash = FNV_OFFSET_BASIS_64;
    fnv_feed_u32(&mut hash, config.ppq);
    fnv_feed_u8(&mut hash, config.template.kind.code());
    fnv_feed_u8(&mut hash, config.template.grid.code());
    fnv_feed_u16(&mut hash, config.template.pair_ratio_bps);
    fnv_feed_u16(&mut hash, config.quantize.strength_bps);
    fnv_feed_u16(&mut hash, config.quantize.velocity_strength_bps);
    fnv_feed_u8(&mut hash, u8::from(config.quantize.window_ticks.is_some()));
    if let Some(window) = config.quantize.window_ticks {
        fnv_feed_u64(&mut hash, window);
    }
    fnv_feed_u8(&mut hash, u8::from(config.humanize.enabled));
    fnv_feed_u64(&mut hash, config.humanize.seed);
    fnv_feed_u16(&mut hash, config.humanize.timing_jitter_ticks);
    fnv_feed_u8(&mut hash, config.humanize.velocity_jitter);
    fnv_feed_u16(&mut hash, config.humanize.duration_jitter_ticks);
    fnv_feed_i16(&mut hash, config.humanize.timing_bias_ticks);

    let mut ordered = notes.to_vec();
    ordered.sort_by_key(|n| (n.start_tick, n.channel, n.pitch, n.id));
    fnv_feed_u64(&mut hash, ordered.len() as u64);
    for note in ordered {
        fnv_feed_u64(&mut hash, note.id);
        fnv_feed_u8(&mut hash, note.channel);
        fnv_feed_u8(&mut hash, note.pitch);
        fnv_feed_u64(&mut hash, note.start_tick);
        fnv_feed_u64(&mut hash, note.duration_ticks);
        fnv_feed_u8(&mut hash, note.velocity);
    }
    hash
}

pub fn format_digest_hex(digest: u64) -> String {
    format!("{digest:016x}")
}

fn div_round_nearest_u64(numerator: u64, denominator: u64) -> u64 {
    let n = u128::from(numerator);
    let d = u128::from(denominator);
    ((n + d / 2) / d) as u64
}

fn div_round_nearest_i128(numerator: i128, denominator: i128) -> i128 {
    if numerator >= 0 {
        (numerator + denominator / 2) / denominator
    } else {
        (numerator - denominator / 2) / denominator
    }
}

fn fnv_feed_byte(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(FNV_PRIME_64);
}

fn fnv_feed_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        fnv_feed_byte(hash, b);
    }
}

fn fnv_feed_u8(hash: &mut u64, value: u8) {
    fnv_feed_byte(hash, value);
}

fn fnv_feed_u16(hash: &mut u64, value: u16) {
    fnv_feed_bytes(hash, &value.to_le_bytes());
}

fn fnv_feed_i16(hash: &mut u64, value: i16) {
    fnv_feed_bytes(hash, &value.to_le_bytes());
}

fn fnv_feed_u32(hash: &mut u64, value: u32) {
    fnv_feed_bytes(hash, &value.to_le_bytes());
}

fn fnv_feed_u64(hash: &mut u64, value: u64) {
    fnv_feed_bytes(hash, &value.to_le_bytes());
}

#[cfg(test)]
mod tests;
