use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SPLITMIX_INCREMENT: u64 = 0x9e37_79b9_7f4a_7c15;
const SPLITMIX_MUL_A: u64 = 0xbf58_476d_1ce4_e5b9;
const SPLITMIX_MUL_B: u64 = 0x94d0_49bb_1331_11eb;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const STREAM_TAG_TIMING: u64 = 0x11a5_22b6_33c7_44d8;
const STREAM_TAG_VELOCITY: u64 = 0x55e9_66fa_770b_881c;
const STREAM_TAG_GATE: u64 = 0x992d_aa3e_bb4f_cc50;
const MS_PER_MINUTE: f64 = 60_000.0;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_VALUE: u8 = 127;
const MIN_CLT_SAMPLES: u8 = 4;
const MAX_CLT_SAMPLES: u8 = 24;

#[derive(Debug, Clone, PartialEq)]
pub enum HumanizeError {
    InvalidPpq(u32),
    InvalidTempoBpm(f64),
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    InvalidCltSamples(u8),
    InvalidTruncateSigma(f64),
    InvalidTimingSpread(f64),
    InvalidVelocitySigma(f64),
    InvalidVelocityRange { min_velocity: u8, max_velocity: u8 },
    InvalidVelocityGateCoupling(f64),
    InvalidGateConfig(String),
    InvalidBeatWeight(String),
    InvalidChordConfig(String),
    InvalidNote { note_id: u64, reason: String },
    DuplicateNoteId(u64),
}

impl fmt::Display for HumanizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(ppq) => {
                write!(
                    f,
                    "无效的四分音符分辨率（PPQ）：{}，必须大于 0 且不超过 96000",
                    ppq
                )
            }
            Self::InvalidTempoBpm(bpm) => {
                write!(
                    f,
                    "无效的曲速（BPM）：{}，必须为有限数值且位于 20.0 至 999.0 之间",
                    bpm
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "无效的拍号 {}/{}：分子须在 1 至 32 之间，分母须为 1、2、4、8、16 或 32",
                    numerator, denominator
                )
            }
            Self::InvalidCltSamples(samples) => {
                write!(
                    f,
                    "无效的中心极限定理采样阶数：{}，允许范围为 {} 至 {}",
                    samples, MIN_CLT_SAMPLES, MAX_CLT_SAMPLES
                )
            }
            Self::InvalidTruncateSigma(sigma) => {
                write!(
                    f,
                    "无效的高斯截断标准差倍数：{}，必须为有限数值且位于 0.5 至 6.0 之间",
                    sigma
                )
            }
            Self::InvalidTimingSpread(spread) => {
                write!(f, "无效的微时序抖动幅度：{}，必须为有限非负数值", spread)
            }
            Self::InvalidVelocitySigma(sigma) => {
                write!(
                    f,
                    "无效的力度标准差：{}，必须为有限非负数值且不超过 64.0",
                    sigma
                )
            }
            Self::InvalidVelocityRange {
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "无效的力度范围 [{}..={}]：须满足 1 <= 最小力度 <= 最大力度 <= 127",
                    min_velocity, max_velocity
                )
            }
            Self::InvalidVelocityGateCoupling(coupling) => {
                write!(
                    f,
                    "无效的力度与时值联动系数：{}，必须为有限数值且位于 -1.0 至 1.0 之间",
                    coupling
                )
            }
            Self::InvalidGateConfig(detail) => {
                write!(f, "无效的时值（Gate）配置：{}", detail)
            }
            Self::InvalidBeatWeight(detail) => {
                write!(f, "无效的节拍锚点权重配置：{}", detail)
            }
            Self::InvalidChordConfig(detail) => {
                write!(f, "无效的和弦与连奏防倒置约束配置：{}", detail)
            }
            Self::InvalidNote { note_id, reason } => {
                write!(f, "音符（编号 {}）校验失败：{}", note_id, reason)
            }
            Self::DuplicateNoteId(note_id) => {
                write!(f, "存在重复的音符编号：{}", note_id)
            }
        }
    }
}

impl Error for HumanizeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn from_domain_seed(base_seed: u64, stream_tag: u64, item_index: u64) -> Self {
        let mut mixer = Self::new(base_seed ^ stream_tag);
        let first = mixer.next_u64();
        let mixed = first ^ item_index.wrapping_mul(SPLITMIX_INCREMENT);
        let mut derived = Self::new(mixed);
        let _ = derived.next_u64();
        derived
    }

    pub fn state(&self) -> u64 {
        self.state
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(SPLITMIX_INCREMENT);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(SPLITMIX_MUL_A);
        z = (z ^ (z >> 27)).wrapping_mul(SPLITMIX_MUL_B);
        z ^ (z >> 31)
    }

    pub fn next_unit_f64(&mut self) -> f64 {
        let mantissa = self.next_u64() >> 11;
        (mantissa as f64) * (1.0 / ((1_u64 << 53) as f64))
    }

    pub fn next_clt_gaussian(&mut self, clt_samples: u8, truncate_sigma: f64) -> f64 {
        let n = usize::from(clt_samples.clamp(MIN_CLT_SAMPLES, MAX_CLT_SAMPLES));
        let mut sum = 0.0;
        for _ in 0..n {
            sum += self.next_unit_f64();
        }
        let n_f64 = n as f64;
        let mean = n_f64 * 0.5;
        let std_dev = (n_f64 / 12.0).sqrt();
        let z = (sum - mean) / std_dev;
        let bound = truncate_sigma.abs();
        z.clamp(-bound, bound)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeatAnchorStrength {
    Downbeat,
    SecondaryStrong,
    WeakBeat,
    Subdivision,
}

impl BeatAnchorStrength {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Downbeat => "小节首强拍",
            Self::SecondaryStrong => "次强拍",
            Self::WeakBeat => "常规弱拍",
            Self::Subdivision => "细分切分拍",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, HumanizeError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_denom {
            return Err(HumanizeError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn beat_ticks(self, ppq: u32) -> u64 {
        let whole_ticks = u64::from(ppq).saturating_mul(4);
        let denom = u64::from(self.denominator).max(1);
        (whole_ticks / denom).max(1)
    }

    pub fn bar_ticks(self, ppq: u32) -> u64 {
        self.beat_ticks(ppq)
            .saturating_mul(u64::from(self.numerator))
            .max(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeatAnchorPosition {
    pub bar_index: u64,
    pub beat_index: u8,
    pub tick_in_beat: u64,
    pub strength: BeatAnchorStrength,
}

pub fn classify_beat_anchor(
    tick: u64,
    ppq: u32,
    signature: TimeSignature,
) -> Result<BeatAnchorPosition, HumanizeError> {
    if ppq == 0 || ppq > 96_000 {
        return Err(HumanizeError::InvalidPpq(ppq));
    }
    let _ = TimeSignature::new(signature.numerator, signature.denominator)?;
    let beat_ticks = signature.beat_ticks(ppq);
    let bar_ticks = signature.bar_ticks(ppq);
    let bar_index = tick / bar_ticks;
    let tick_in_bar = tick % bar_ticks;
    let beat_index = (tick_in_bar / beat_ticks) as u8;
    let tick_in_beat = tick_in_bar % beat_ticks;

    let tolerance = (beat_ticks / 32).max(1);
    let near_beat_boundary =
        tick_in_beat <= tolerance || beat_ticks.saturating_sub(tick_in_beat) <= tolerance;

    let effective_beat = if beat_ticks.saturating_sub(tick_in_beat) <= tolerance {
        (beat_index + 1) % signature.numerator
    } else {
        beat_index
    };

    let strength = if !near_beat_boundary {
        BeatAnchorStrength::Subdivision
    } else if effective_beat == 0 {
        BeatAnchorStrength::Downbeat
    } else if is_secondary_strong_beat(effective_beat, signature) {
        BeatAnchorStrength::SecondaryStrong
    } else {
        BeatAnchorStrength::WeakBeat
    };

    Ok(BeatAnchorPosition {
        bar_index,
        beat_index,
        tick_in_beat,
        strength,
    })
}

fn is_secondary_strong_beat(beat_index: u8, signature: TimeSignature) -> bool {
    if signature.denominator == 8
        && signature.numerator >= 6
        && signature.numerator.is_multiple_of(3)
    {
        return beat_index > 0 && beat_index.is_multiple_of(3);
    }
    if signature.numerator >= 4 && signature.numerator.is_multiple_of(2) {
        return beat_index == signature.numerator / 2;
    }
    false
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatAnchorRule {
    pub timing_weight: f64,
    pub velocity_weight: f64,
    pub velocity_accent_bias: f64,
    pub push_pull_scale: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatWeightProfile {
    pub downbeat: BeatAnchorRule,
    pub secondary_strong: BeatAnchorRule,
    pub weak_beat: BeatAnchorRule,
    pub subdivision: BeatAnchorRule,
    pub anchor_lock_downbeat: bool,
}

impl BeatWeightProfile {
    pub fn balanced() -> Self {
        Self {
            downbeat: BeatAnchorRule {
                timing_weight: 0.25,
                velocity_weight: 0.55,
                velocity_accent_bias: 4.0,
                push_pull_scale: 0.30,
            },
            secondary_strong: BeatAnchorRule {
                timing_weight: 0.55,
                velocity_weight: 0.75,
                velocity_accent_bias: 1.5,
                push_pull_scale: 0.65,
            },
            weak_beat: BeatAnchorRule {
                timing_weight: 0.85,
                velocity_weight: 0.90,
                velocity_accent_bias: 0.0,
                push_pull_scale: 0.90,
            },
            subdivision: BeatAnchorRule {
                timing_weight: 1.0,
                velocity_weight: 1.0,
                velocity_accent_bias: -2.0,
                push_pull_scale: 1.0,
            },
            anchor_lock_downbeat: false,
        }
    }

    pub fn rule_for(&self, strength: BeatAnchorStrength) -> BeatAnchorRule {
        match strength {
            BeatAnchorStrength::Downbeat => self.downbeat,
            BeatAnchorStrength::SecondaryStrong => self.secondary_strong,
            BeatAnchorStrength::WeakBeat => self.weak_beat,
            BeatAnchorStrength::Subdivision => self.subdivision,
        }
    }

    pub fn validate(&self) -> Result<(), HumanizeError> {
        let pairs = [
            ("小节首强拍", self.downbeat),
            ("次强拍", self.secondary_strong),
            ("常规弱拍", self.weak_beat),
            ("细分切分拍", self.subdivision),
        ];
        for (name, rule) in pairs {
            if !rule.timing_weight.is_finite() || !(0.0..=2.0).contains(&rule.timing_weight) {
                return Err(HumanizeError::InvalidBeatWeight(format!(
                    "{}的时序权重 {} 超出允许范围 [0.0..=2.0]",
                    name, rule.timing_weight
                )));
            }
            if !rule.velocity_weight.is_finite() || !(0.0..=2.0).contains(&rule.velocity_weight) {
                return Err(HumanizeError::InvalidBeatWeight(format!(
                    "{}的力度权重 {} 超出允许范围 [0.0..=2.0]",
                    name, rule.velocity_weight
                )));
            }
            if !rule.velocity_accent_bias.is_finite()
                || !(-40.0..=40.0).contains(&rule.velocity_accent_bias)
            {
                return Err(HumanizeError::InvalidBeatWeight(format!(
                    "{}的重音偏置 {} 超出允许范围 [-40.0..=40.0]",
                    name, rule.velocity_accent_bias
                )));
            }
            if !rule.push_pull_scale.is_finite() || !(0.0..=2.0).contains(&rule.push_pull_scale) {
                return Err(HumanizeError::InvalidBeatWeight(format!(
                    "{}的抢拍/拖拍缩放 {} 超出允许范围 [0.0..=2.0]",
                    name, rule.push_pull_scale
                )));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimingReferenceUnit {
    Ticks,
    Milliseconds,
    HybridMin,
    HybridMax,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimingHumanizeConfig {
    pub unit: TimingReferenceUnit,
    pub sigma_ticks: f64,
    pub sigma_ms: f64,
    pub push_pull_bias_ticks: f64,
    pub push_pull_bias_ms: f64,
    pub max_abs_offset_ticks: i64,
    pub clamp_non_negative: bool,
}

impl TimingHumanizeConfig {
    pub fn validate(&self) -> Result<(), HumanizeError> {
        if !self.sigma_ticks.is_finite() || self.sigma_ticks < 0.0 {
            return Err(HumanizeError::InvalidTimingSpread(self.sigma_ticks));
        }
        if !self.sigma_ms.is_finite() || self.sigma_ms < 0.0 {
            return Err(HumanizeError::InvalidTimingSpread(self.sigma_ms));
        }
        if !self.push_pull_bias_ticks.is_finite() {
            return Err(HumanizeError::InvalidTimingSpread(
                self.push_pull_bias_ticks,
            ));
        }
        if !self.push_pull_bias_ms.is_finite() {
            return Err(HumanizeError::InvalidTimingSpread(self.push_pull_bias_ms));
        }
        if self.max_abs_offset_ticks < 0 {
            return Err(HumanizeError::InvalidTimingSpread(
                self.max_abs_offset_ticks as f64,
            ));
        }
        Ok(())
    }

    pub fn effective_sigma_ticks(&self, ppq: u32, tempo_bpm: f64) -> f64 {
        let ms_as_ticks = ms_to_ticks(self.sigma_ms, ppq, tempo_bpm);
        match self.unit {
            TimingReferenceUnit::Ticks => self.sigma_ticks,
            TimingReferenceUnit::Milliseconds => ms_as_ticks,
            TimingReferenceUnit::HybridMin => self.sigma_ticks.min(ms_as_ticks),
            TimingReferenceUnit::HybridMax => self.sigma_ticks.max(ms_as_ticks),
        }
    }

    pub fn effective_bias_ticks(&self, ppq: u32, tempo_bpm: f64) -> f64 {
        let ms_as_ticks = ms_to_ticks(self.push_pull_bias_ms, ppq, tempo_bpm);
        match self.unit {
            TimingReferenceUnit::Ticks => self.push_pull_bias_ticks,
            TimingReferenceUnit::Milliseconds => ms_as_ticks,
            TimingReferenceUnit::HybridMin => {
                if self.push_pull_bias_ticks.abs() <= ms_as_ticks.abs() {
                    self.push_pull_bias_ticks
                } else {
                    ms_as_ticks
                }
            }
            TimingReferenceUnit::HybridMax => {
                if self.push_pull_bias_ticks.abs() >= ms_as_ticks.abs() {
                    self.push_pull_bias_ticks
                } else {
                    ms_as_ticks
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityGateConfig {
    pub velocity_sigma: f64,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub velocity_gate_coupling: f64,
    pub gate_sigma_ratio: f64,
    pub min_gate_ratio: f64,
    pub max_gate_ratio: f64,
    pub min_duration_ticks: u64,
}

impl VelocityGateConfig {
    pub fn validate(&self) -> Result<(), HumanizeError> {
        if !self.velocity_sigma.is_finite() || !(0.0..=64.0).contains(&self.velocity_sigma) {
            return Err(HumanizeError::InvalidVelocitySigma(self.velocity_sigma));
        }
        if self.min_velocity == 0
            || self.max_velocity > MAX_MIDI_VALUE
            || self.min_velocity > self.max_velocity
        {
            return Err(HumanizeError::InvalidVelocityRange {
                min_velocity: self.min_velocity,
                max_velocity: self.max_velocity,
            });
        }
        if !self.velocity_gate_coupling.is_finite()
            || !(-1.0..=1.0).contains(&self.velocity_gate_coupling)
        {
            return Err(HumanizeError::InvalidVelocityGateCoupling(
                self.velocity_gate_coupling,
            ));
        }
        if !self.gate_sigma_ratio.is_finite() || !(0.0..=0.5).contains(&self.gate_sigma_ratio) {
            return Err(HumanizeError::InvalidGateConfig(format!(
                "时值比例标准差 {} 超出允许范围 [0.0..=0.5]",
                self.gate_sigma_ratio
            )));
        }
        if !self.min_gate_ratio.is_finite()
            || !self.max_gate_ratio.is_finite()
            || self.min_gate_ratio <= 0.0
            || self.min_gate_ratio > self.max_gate_ratio
            || self.max_gate_ratio > 2.0
        {
            return Err(HumanizeError::InvalidGateConfig(format!(
                "时值缩放上下限 [{:.3}..={:.3}] 无效，须满足 0.0 < 下限 <= 上限 <= 2.0",
                self.min_gate_ratio, self.max_gate_ratio
            )));
        }
        if self.min_duration_ticks == 0 {
            return Err(HumanizeError::InvalidGateConfig(
                "最小时值（Tick）必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordOrderMode {
    PreserveOriginal,
    LowToHigh,
    HighToLow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordLegatoConstraintConfig {
    pub chord_window_ticks: u64,
    pub max_chord_spread_ticks: u64,
    pub chord_order_mode: ChordOrderMode,
    pub min_same_pitch_separation_ticks: u64,
    pub min_same_pitch_gap_ticks: u64,
    pub legato_threshold_ticks: u64,
    pub prevent_same_pitch_overlap: bool,
}

impl ChordLegatoConstraintConfig {
    pub fn validate(&self) -> Result<(), HumanizeError> {
        if self.chord_window_ticks > 1920 {
            return Err(HumanizeError::InvalidChordConfig(format!(
                "和弦判定窗口 {} Tick 过大，上限为 1920 Tick",
                self.chord_window_ticks
            )));
        }
        if self.max_chord_spread_ticks > 3840 {
            return Err(HumanizeError::InvalidChordConfig(format!(
                "和弦最大起音跨度 {} Tick 过大，上限为 3840 Tick",
                self.max_chord_spread_ticks
            )));
        }
        if self.min_same_pitch_separation_ticks == 0 {
            return Err(HumanizeError::InvalidChordConfig(
                "同音高相邻音符最小起音间隔必须大于 0 Tick".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeConfig {
    pub seed: u64,
    pub ppq: u32,
    pub tempo_bpm: f64,
    pub time_signature: TimeSignature,
    pub clt_samples: u8,
    pub truncate_sigma: f64,
    pub beat_weights: BeatWeightProfile,
    pub timing: TimingHumanizeConfig,
    pub velocity_gate: VelocityGateConfig,
    pub chord_legato: ChordLegatoConstraintConfig,
}

impl HumanizeConfig {
    pub fn studio_default(seed: u64) -> Self {
        Self {
            seed,
            ppq: 480,
            tempo_bpm: 120.0,
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            clt_samples: 12,
            truncate_sigma: 2.5,
            beat_weights: BeatWeightProfile::balanced(),
            timing: TimingHumanizeConfig {
                unit: TimingReferenceUnit::HybridMin,
                sigma_ticks: 14.0,
                sigma_ms: 12.0,
                push_pull_bias_ticks: 0.0,
                push_pull_bias_ms: 0.0,
                max_abs_offset_ticks: 45,
                clamp_non_negative: true,
            },
            velocity_gate: VelocityGateConfig {
                velocity_sigma: 8.0,
                min_velocity: 12,
                max_velocity: 124,
                velocity_gate_coupling: 0.25,
                gate_sigma_ratio: 0.06,
                min_gate_ratio: 0.65,
                max_gate_ratio: 1.25,
                min_duration_ticks: 12,
            },
            chord_legato: ChordLegatoConstraintConfig {
                chord_window_ticks: 12,
                max_chord_spread_ticks: 18,
                chord_order_mode: ChordOrderMode::PreserveOriginal,
                min_same_pitch_separation_ticks: 4,
                min_same_pitch_gap_ticks: 2,
                legato_threshold_ticks: 24,
                prevent_same_pitch_overlap: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), HumanizeError> {
        if self.ppq == 0 || self.ppq > 96_000 {
            return Err(HumanizeError::InvalidPpq(self.ppq));
        }
        if !self.tempo_bpm.is_finite() || !(20.0..=999.0).contains(&self.tempo_bpm) {
            return Err(HumanizeError::InvalidTempoBpm(self.tempo_bpm));
        }
        let _ = TimeSignature::new(
            self.time_signature.numerator,
            self.time_signature.denominator,
        )?;
        if !(MIN_CLT_SAMPLES..=MAX_CLT_SAMPLES).contains(&self.clt_samples) {
            return Err(HumanizeError::InvalidCltSamples(self.clt_samples));
        }
        if !self.truncate_sigma.is_finite() || !(0.5..=6.0).contains(&self.truncate_sigma) {
            return Err(HumanizeError::InvalidTruncateSigma(self.truncate_sigma));
        }
        self.beat_weights.validate()?;
        self.timing.validate()?;
        self.velocity_gate.validate()?;
        self.chord_legato.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

impl MidiNoteEvent {
    pub fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }

    pub fn validate(&self) -> Result<(), HumanizeError> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(HumanizeError::InvalidNote {
                note_id: self.note_id,
                reason: format!("MIDI 通道 {} 超出允许范围 0..=15", self.channel),
            });
        }
        if self.pitch > MAX_MIDI_VALUE {
            return Err(HumanizeError::InvalidNote {
                note_id: self.note_id,
                reason: format!("MIDI 音高 {} 超出允许范围 0..=127", self.pitch),
            });
        }
        if self.duration_ticks == 0 {
            return Err(HumanizeError::InvalidNote {
                note_id: self.note_id,
                reason: "音符持续时值（Tick）必须大于 0".to_string(),
            });
        }
        if self.velocity == 0 || self.velocity > MAX_MIDI_VALUE {
            return Err(HumanizeError::InvalidNote {
                note_id: self.note_id,
                reason: format!("MIDI 力度 {} 超出允许范围 1..=127", self.velocity),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConstraintAdjustmentKind {
    DownbeatAnchorLocked,
    NonNegativeStartClamped,
    MaxOffsetClamped,
    ChordSpreadClamped,
    ChordOrderPreserved,
    SamePitchInversionPrevented,
    LegatoOverlapTrimmed,
}

impl ConstraintAdjustmentKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DownbeatAnchorLocked => "小节首强拍锚点零偏移锁定",
            Self::NonNegativeStartClamped => "零刻度非负起点钳位",
            Self::MaxOffsetClamped => "最大绝对偏移上限钳位",
            Self::ChordSpreadClamped => "同和弦起音跨度收束",
            Self::ChordOrderPreserved => "同和弦音符顺序防倒置",
            Self::SamePitchInversionPrevented => "同音高音符起音防倒置",
            Self::LegatoOverlapTrimmed => "连奏防重叠时值裁剪",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizedNote {
    pub original: MidiNoteEvent,
    pub humanized: MidiNoteEvent,
    pub beat_anchor: BeatAnchorPosition,
    pub raw_timing_offset_ticks: i64,
    pub final_timing_offset_ticks: i64,
    pub timing_offset_ms: f64,
    pub velocity_delta: i16,
    pub gate_ratio: f64,
    pub adjustments: Vec<ConstraintAdjustmentKind>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OffsetDistributionStats {
    pub mean_ticks: f64,
    pub std_dev_ticks: f64,
    pub min_ticks: i64,
    pub max_ticks: i64,
    pub mean_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityDistributionStats {
    pub mean_delta: f64,
    pub std_dev_delta: f64,
    pub min_velocity: u8,
    pub max_velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnchorAuditBucket {
    pub note_count: usize,
    pub mean_abs_offset_ticks: f64,
    pub mean_signed_offset_ticks: f64,
    pub mean_velocity_delta: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReproducibilityAudit {
    pub seed: u64,
    pub clt_samples: u8,
    pub note_count: usize,
    pub input_fingerprint: u64,
    pub config_fingerprint: u64,
    pub output_fingerprint: u64,
    pub timing_stats: OffsetDistributionStats,
    pub velocity_stats: VelocityDistributionStats,
    pub anchor_breakdown: BTreeMap<BeatAnchorStrength, AnchorAuditBucket>,
    pub chord_clusters_detected: usize,
    pub chord_spread_clamps: usize,
    pub inversion_prevented_count: usize,
    pub legato_trims_count: usize,
    pub downbeat_locks_count: usize,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeReport {
    pub notes: Vec<HumanizedNote>,
    pub audit: ReproducibilityAudit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReproducibilityCheck {
    pub is_reproducible: bool,
    pub prior_output_fingerprint: u64,
    pub recomputed_output_fingerprint: u64,
    pub mismatched_note_ids: Vec<u64>,
    pub summary_zh: String,
}

pub fn ms_to_ticks(ms: f64, ppq: u32, tempo_bpm: f64) -> f64 {
    ms * (tempo_bpm * f64::from(ppq)) / MS_PER_MINUTE
}

pub fn ticks_to_ms(ticks: f64, ppq: u32, tempo_bpm: f64) -> f64 {
    if ppq == 0 || tempo_bpm <= 0.0 {
        return 0.0;
    }
    ticks * MS_PER_MINUTE / (tempo_bpm * f64::from(ppq))
}

struct DraftNote {
    original_index: usize,
    original: MidiNoteEvent,
    beat_anchor: BeatAnchorPosition,
    raw_timing_offset_ticks: i64,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
    gate_ratio: f64,
    adjustments: BTreeSet<ConstraintAdjustmentKind>,
}

pub fn humanize_sequence(
    config: &HumanizeConfig,
    notes: &[MidiNoteEvent],
) -> Result<HumanizeReport, HumanizeError> {
    config.validate()?;

    let mut seen_ids = BTreeSet::new();
    for note in notes {
        note.validate()?;
        if !seen_ids.insert(note.note_id) {
            return Err(HumanizeError::DuplicateNoteId(note.note_id));
        }
    }

    let input_fingerprint = fingerprint_notes(notes);
    let config_fingerprint = fingerprint_config(config);

    let effective_sigma_ticks = config
        .timing
        .effective_sigma_ticks(config.ppq, config.tempo_bpm);
    let effective_bias_ticks = config
        .timing
        .effective_bias_ticks(config.ppq, config.tempo_bpm);

    let mut drafts = Vec::with_capacity(notes.len());
    let mut downbeat_locks_count: usize = 0;

    for (idx, note) in notes.iter().enumerate() {
        let beat_anchor = classify_beat_anchor(note.start_tick, config.ppq, config.time_signature)?;
        let rule = config.beat_weights.rule_for(beat_anchor.strength);

        let mut adjustments = BTreeSet::new();

        let mut timing_rng =
            SplitMix64::from_domain_seed(config.seed, STREAM_TAG_TIMING, note.note_id);
        let z_timing = timing_rng.next_clt_gaussian(config.clt_samples, config.truncate_sigma);

        let (raw_offset_ticks, mut start_tick) = if beat_anchor.strength
            == BeatAnchorStrength::Downbeat
            && config.beat_weights.anchor_lock_downbeat
        {
            adjustments.insert(ConstraintAdjustmentKind::DownbeatAnchorLocked);
            downbeat_locks_count += 1;
            (0_i64, note.start_tick)
        } else {
            let raw_f = z_timing * effective_sigma_ticks * rule.timing_weight
                + effective_bias_ticks * rule.push_pull_scale;
            let raw_i = raw_f.round() as i64;
            let bounded = clamp_i64(
                raw_i,
                -config.timing.max_abs_offset_ticks,
                config.timing.max_abs_offset_ticks,
            );
            if bounded != raw_i {
                adjustments.insert(ConstraintAdjustmentKind::MaxOffsetClamped);
            }
            let shifted = i128::from(note.start_tick) + i128::from(bounded);
            let final_start = if shifted < 0 {
                if config.timing.clamp_non_negative {
                    adjustments.insert(ConstraintAdjustmentKind::NonNegativeStartClamped);
                }
                0_u64
            } else if shifted > i128::from(u64::MAX) {
                u64::MAX
            } else {
                shifted as u64
            };
            (raw_i, final_start)
        };

        if !config.timing.clamp_non_negative && start_tick == 0 && raw_offset_ticks < 0 {
            start_tick = 0;
        }

        let mut vel_rng =
            SplitMix64::from_domain_seed(config.seed, STREAM_TAG_VELOCITY, note.note_id);
        let z_vel = vel_rng.next_clt_gaussian(config.clt_samples, config.truncate_sigma);
        let vel_delta_f = z_vel * config.velocity_gate.velocity_sigma * rule.velocity_weight
            + rule.velocity_accent_bias;
        let vel_candidate = (f64::from(note.velocity) + vel_delta_f).round() as i32;
        let min_v = i32::from(config.velocity_gate.min_velocity);
        let max_v = i32::from(config.velocity_gate.max_velocity);
        let final_velocity = vel_candidate.clamp(min_v, max_v) as u8;

        let mut gate_rng = SplitMix64::from_domain_seed(config.seed, STREAM_TAG_GATE, note.note_id);
        let z_gate = gate_rng.next_clt_gaussian(config.clt_samples, config.truncate_sigma);
        let normalized_vel_delta = (f64::from(final_velocity) - f64::from(note.velocity)) / 64.0;
        let raw_gate_ratio = 1.0
            + z_gate * config.velocity_gate.gate_sigma_ratio
            + normalized_vel_delta * config.velocity_gate.velocity_gate_coupling;
        let gate_ratio = raw_gate_ratio.clamp(
            config.velocity_gate.min_gate_ratio,
            config.velocity_gate.max_gate_ratio,
        );
        let scaled_duration = ((note.duration_ticks as f64) * gate_ratio).round() as u64;
        let duration_ticks = scaled_duration.max(config.velocity_gate.min_duration_ticks);

        drafts.push(DraftNote {
            original_index: idx,
            original: *note,
            beat_anchor,
            raw_timing_offset_ticks: raw_offset_ticks,
            start_tick,
            duration_ticks,
            velocity: final_velocity,
            gate_ratio,
            adjustments,
        });
    }

    let (chord_clusters_detected, chord_spread_clamps, chord_order_fixes) =
        apply_chord_constraints(config, &mut drafts);

    let (same_pitch_inversions, legato_trims_count) =
        apply_same_pitch_legato_constraints(config, &mut drafts);

    let inversion_prevented_count = chord_order_fixes + same_pitch_inversions;

    drafts.sort_by_key(|d| d.original_index);

    let mut humanized_notes = Vec::with_capacity(drafts.len());
    for draft in drafts {
        let final_offset = (i128::from(draft.start_tick) - i128::from(draft.original.start_tick))
            .clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
        let offset_ms = ticks_to_ms(final_offset as f64, config.ppq, config.tempo_bpm);
        let velocity_delta = i16::from(draft.velocity) - i16::from(draft.original.velocity);
        let final_gate_ratio = if draft.original.duration_ticks > 0 {
            (draft.duration_ticks as f64) / (draft.original.duration_ticks as f64)
        } else {
            draft.gate_ratio
        };
        let humanized = MidiNoteEvent {
            note_id: draft.original.note_id,
            channel: draft.original.channel,
            pitch: draft.original.pitch,
            start_tick: draft.start_tick,
            duration_ticks: draft.duration_ticks,
            velocity: draft.velocity,
        };
        humanized_notes.push(HumanizedNote {
            original: draft.original,
            humanized,
            beat_anchor: draft.beat_anchor,
            raw_timing_offset_ticks: draft.raw_timing_offset_ticks,
            final_timing_offset_ticks: final_offset,
            timing_offset_ms: offset_ms,
            velocity_delta,
            gate_ratio: final_gate_ratio,
            adjustments: draft.adjustments.into_iter().collect(),
        });
    }

    let output_events: Vec<MidiNoteEvent> = humanized_notes.iter().map(|n| n.humanized).collect();
    let output_fingerprint = fingerprint_notes(&output_events);

    let timing_stats = compute_timing_stats(&humanized_notes, config.ppq, config.tempo_bpm);
    let velocity_stats = compute_velocity_stats(&humanized_notes);
    let anchor_breakdown = compute_anchor_breakdown(&humanized_notes);

    let diagnostics = build_diagnostics(
        &humanized_notes,
        chord_clusters_detected,
        chord_spread_clamps,
        inversion_prevented_count,
        legato_trims_count,
        downbeat_locks_count,
        &timing_stats,
    );

    let audit = ReproducibilityAudit {
        seed: config.seed,
        clt_samples: config.clt_samples,
        note_count: humanized_notes.len(),
        input_fingerprint,
        config_fingerprint,
        output_fingerprint,
        timing_stats,
        velocity_stats,
        anchor_breakdown,
        chord_clusters_detected,
        chord_spread_clamps,
        inversion_prevented_count,
        legato_trims_count,
        downbeat_locks_count,
        diagnostics,
    };

    Ok(HumanizeReport {
        notes: humanized_notes,
        audit,
    })
}

pub fn verify_reproducibility(
    config: &HumanizeConfig,
    notes: &[MidiNoteEvent],
    prior_report: &HumanizeReport,
) -> Result<ReproducibilityCheck, HumanizeError> {
    let recomputed = humanize_sequence(config, notes)?;
    let mut mismatched_note_ids = Vec::new();
    let count = prior_report.notes.len().max(recomputed.notes.len());
    for i in 0..count {
        match (prior_report.notes.get(i), recomputed.notes.get(i)) {
            (Some(a), Some(b)) => {
                if a.humanized != b.humanized
                    || a.final_timing_offset_ticks != b.final_timing_offset_ticks
                    || a.velocity_delta != b.velocity_delta
                {
                    mismatched_note_ids.push(a.original.note_id);
                }
            }
            (Some(a), None) => mismatched_note_ids.push(a.original.note_id),
            (None, Some(b)) => mismatched_note_ids.push(b.original.note_id),
            (None, None) => {}
        }
    }

    let is_reproducible = prior_report.audit.output_fingerprint
        == recomputed.audit.output_fingerprint
        && mismatched_note_ids.is_empty();

    let summary_zh = if is_reproducible {
        format!(
            "可复现审计通过：共 {} 个音符，重算输出指纹 {:016x} 与基线完全一致。",
            recomputed.notes.len(),
            recomputed.audit.output_fingerprint
        )
    } else {
        format!(
            "可复现审计失败：基线指纹 {:016x}，重算指纹 {:016x}，存在 {} 个差异音符。",
            prior_report.audit.output_fingerprint,
            recomputed.audit.output_fingerprint,
            mismatched_note_ids.len()
        )
    };

    Ok(ReproducibilityCheck {
        is_reproducible,
        prior_output_fingerprint: prior_report.audit.output_fingerprint,
        recomputed_output_fingerprint: recomputed.audit.output_fingerprint,
        mismatched_note_ids,
        summary_zh,
    })
}

fn apply_chord_constraints(
    config: &HumanizeConfig,
    drafts: &mut [DraftNote],
) -> (usize, usize, usize) {
    let mut by_channel: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    for (idx, draft) in drafts.iter().enumerate() {
        by_channel
            .entry(draft.original.channel)
            .or_default()
            .push(idx);
    }

    let mut clusters_detected: usize = 0;
    let mut spread_clamps: usize = 0;
    let mut order_fixes: usize = 0;
    let window = config.chord_legato.chord_window_ticks;
    let max_spread = config.chord_legato.max_chord_spread_ticks;

    for indices in by_channel.values_mut() {
        indices.sort_by_key(|&idx| {
            (
                drafts[idx].original.start_tick,
                drafts[idx].original.pitch,
                drafts[idx].original.note_id,
            )
        });

        let mut cursor = 0;
        while cursor < indices.len() {
            let anchor_start = drafts[indices[cursor]].original.start_tick;
            let mut end = cursor + 1;
            while end < indices.len()
                && drafts[indices[end]]
                    .original
                    .start_tick
                    .saturating_sub(anchor_start)
                    <= window
            {
                end += 1;
            }

            if end - cursor >= 2 {
                clusters_detected += 1;
                let mut cluster: Vec<usize> = indices[cursor..end].to_vec();

                match config.chord_legato.chord_order_mode {
                    ChordOrderMode::PreserveOriginal => {
                        cluster.sort_by_key(|&idx| {
                            (
                                drafts[idx].original.start_tick,
                                drafts[idx].original.pitch,
                                drafts[idx].original.note_id,
                            )
                        });
                    }
                    ChordOrderMode::LowToHigh => {
                        cluster.sort_by_key(|&idx| {
                            (
                                drafts[idx].original.pitch,
                                drafts[idx].original.start_tick,
                                drafts[idx].original.note_id,
                            )
                        });
                    }
                    ChordOrderMode::HighToLow => {
                        cluster.sort_by_key(|&idx| {
                            (
                                std::cmp::Reverse(drafts[idx].original.pitch),
                                drafts[idx].original.start_tick,
                                drafts[idx].original.note_id,
                            )
                        });
                    }
                }

                let mut prev_start = drafts[cluster[0]].start_tick;
                for &idx in cluster.iter().skip(1) {
                    if drafts[idx].start_tick < prev_start {
                        drafts[idx].start_tick = prev_start;
                        drafts[idx]
                            .adjustments
                            .insert(ConstraintAdjustmentKind::ChordOrderPreserved);
                        order_fixes += 1;
                    }
                    prev_start = drafts[idx].start_tick;
                }

                let min_start = drafts[cluster[0]].start_tick;
                let last_idx = cluster[cluster.len() - 1];
                let max_start = drafts[last_idx].start_tick;
                if max_start.saturating_sub(min_start) > max_spread {
                    let center = min_start.saturating_add(max_start.saturating_sub(min_start) / 2);
                    let half = max_spread / 2;
                    let low_bound = center.saturating_sub(half);
                    let high_bound = low_bound.saturating_add(max_spread);
                    for &idx in &cluster {
                        let clamped = drafts[idx].start_tick.clamp(low_bound, high_bound);
                        if clamped != drafts[idx].start_tick {
                            drafts[idx].start_tick = clamped;
                            drafts[idx]
                                .adjustments
                                .insert(ConstraintAdjustmentKind::ChordSpreadClamped);
                            spread_clamps += 1;
                        }
                    }
                    let mut mono_prev = drafts[cluster[0]].start_tick;
                    for &idx in cluster.iter().skip(1) {
                        if drafts[idx].start_tick < mono_prev {
                            drafts[idx].start_tick = mono_prev;
                        }
                        mono_prev = drafts[idx].start_tick;
                    }
                }
            }

            cursor = end;
        }
    }

    (clusters_detected, spread_clamps, order_fixes)
}

fn apply_same_pitch_legato_constraints(
    config: &HumanizeConfig,
    drafts: &mut [DraftNote],
) -> (usize, usize) {
    let mut by_channel_pitch: BTreeMap<(u8, u8), Vec<usize>> = BTreeMap::new();
    for (idx, draft) in drafts.iter().enumerate() {
        by_channel_pitch
            .entry((draft.original.channel, draft.original.pitch))
            .or_default()
            .push(idx);
    }

    let mut inversions_prevented: usize = 0;
    let mut legato_trims: usize = 0;
    let min_sep = config.chord_legato.min_same_pitch_separation_ticks;
    let min_gap = config.chord_legato.min_same_pitch_gap_ticks;
    let legato_window = config.chord_legato.legato_threshold_ticks;
    let min_dur = config.velocity_gate.min_duration_ticks;

    for indices in by_channel_pitch.values_mut() {
        indices.sort_by_key(|&idx| {
            (
                drafts[idx].original.start_tick,
                drafts[idx].original.note_id,
            )
        });

        for pair_idx in 1..indices.len() {
            let prev_i = indices[pair_idx - 1];
            let curr_i = indices[pair_idx];

            let prev_start = drafts[prev_i].start_tick;
            let min_allowed_curr_start = prev_start.saturating_add(min_sep);
            if drafts[curr_i].start_tick < min_allowed_curr_start {
                drafts[curr_i].start_tick = min_allowed_curr_start;
                drafts[curr_i]
                    .adjustments
                    .insert(ConstraintAdjustmentKind::SamePitchInversionPrevented);
                inversions_prevented += 1;
            }

            let orig_prev_end = drafts[prev_i].original.end_tick();
            let orig_curr_start = drafts[curr_i].original.start_tick;
            let originally_legato_or_non_overlap = orig_prev_end <= orig_curr_start
                && orig_curr_start.saturating_sub(orig_prev_end) <= legato_window;

            if config.chord_legato.prevent_same_pitch_overlap || originally_legato_or_non_overlap {
                let curr_start = drafts[curr_i].start_tick;
                let max_prev_end = curr_start.saturating_sub(min_gap);
                let prev_end = drafts[prev_i]
                    .start_tick
                    .saturating_add(drafts[prev_i].duration_ticks);
                if prev_end > max_prev_end {
                    let available = max_prev_end.saturating_sub(drafts[prev_i].start_tick);
                    let trimmed = if available >= min_dur {
                        available
                    } else if available > 0 {
                        available
                    } else {
                        1
                    };
                    if trimmed != drafts[prev_i].duration_ticks {
                        drafts[prev_i].duration_ticks = trimmed;
                        drafts[prev_i]
                            .adjustments
                            .insert(ConstraintAdjustmentKind::LegatoOverlapTrimmed);
                        legato_trims += 1;
                    }
                }
            }
        }
    }

    (inversions_prevented, legato_trims)
}

fn compute_timing_stats(
    notes: &[HumanizedNote],
    ppq: u32,
    tempo_bpm: f64,
) -> OffsetDistributionStats {
    if notes.is_empty() {
        return OffsetDistributionStats {
            mean_ticks: 0.0,
            std_dev_ticks: 0.0,
            min_ticks: 0,
            max_ticks: 0,
            mean_ms: 0.0,
        };
    }
    let mut sum = 0.0;
    let mut min_v = i64::MAX;
    let mut max_v = i64::MIN;
    for note in notes {
        let off = note.final_timing_offset_ticks;
        sum += off as f64;
        if off < min_v {
            min_v = off;
        }
        if off > max_v {
            max_v = off;
        }
    }
    let count = notes.len() as f64;
    let mean = sum / count;
    let mut var_sum = 0.0;
    for note in notes {
        let diff = (note.final_timing_offset_ticks as f64) - mean;
        var_sum += diff * diff;
    }
    let std_dev = (var_sum / count).sqrt();
    OffsetDistributionStats {
        mean_ticks: mean,
        std_dev_ticks: std_dev,
        min_ticks: min_v,
        max_ticks: max_v,
        mean_ms: ticks_to_ms(mean, ppq, tempo_bpm),
    }
}

fn compute_velocity_stats(notes: &[HumanizedNote]) -> VelocityDistributionStats {
    if notes.is_empty() {
        return VelocityDistributionStats {
            mean_delta: 0.0,
            std_dev_delta: 0.0,
            min_velocity: 0,
            max_velocity: 0,
        };
    }
    let mut sum = 0.0;
    let mut min_v = u8::MAX;
    let mut max_v = 0_u8;
    for note in notes {
        sum += f64::from(note.velocity_delta);
        if note.humanized.velocity < min_v {
            min_v = note.humanized.velocity;
        }
        if note.humanized.velocity > max_v {
            max_v = note.humanized.velocity;
        }
    }
    let count = notes.len() as f64;
    let mean = sum / count;
    let mut var_sum = 0.0;
    for note in notes {
        let diff = f64::from(note.velocity_delta) - mean;
        var_sum += diff * diff;
    }
    VelocityDistributionStats {
        mean_delta: mean,
        std_dev_delta: (var_sum / count).sqrt(),
        min_velocity: min_v,
        max_velocity: max_v,
    }
}

fn compute_anchor_breakdown(
    notes: &[HumanizedNote],
) -> BTreeMap<BeatAnchorStrength, AnchorAuditBucket> {
    let mut acc: BTreeMap<BeatAnchorStrength, (usize, f64, f64, f64)> = BTreeMap::new();
    for note in notes {
        let entry = acc
            .entry(note.beat_anchor.strength)
            .or_insert((0, 0.0, 0.0, 0.0));
        entry.0 += 1;
        entry.1 += (note.final_timing_offset_ticks as f64).abs();
        entry.2 += note.final_timing_offset_ticks as f64;
        entry.3 += f64::from(note.velocity_delta);
    }
    let mut result = BTreeMap::new();
    for (strength, (count, abs_sum, signed_sum, vel_sum)) in acc {
        let n = count as f64;
        result.insert(
            strength,
            AnchorAuditBucket {
                note_count: count,
                mean_abs_offset_ticks: abs_sum / n,
                mean_signed_offset_ticks: signed_sum / n,
                mean_velocity_delta: vel_sum / n,
            },
        );
    }
    result
}

fn build_diagnostics(
    notes: &[HumanizedNote],
    chord_clusters_detected: usize,
    chord_spread_clamps: usize,
    inversion_prevented_count: usize,
    legato_trims_count: usize,
    downbeat_locks_count: usize,
    timing_stats: &OffsetDistributionStats,
) -> Vec<String> {
    let mut out = Vec::new();
    out.push(format!(
        "共完成 {} 个 MIDI 音符的拟人化微时序与力度分布处理，平均偏移 {:.2} Tick（{:.2} 毫秒），标准差 {:.2} Tick。",
        notes.len(),
        timing_stats.mean_ticks,
        timing_stats.mean_ms,
        timing_stats.std_dev_ticks
    ));
    if downbeat_locks_count > 0 {
        out.push(format!(
            "已对 {} 个小节首强拍音符执行锚点零偏移锁定。",
            downbeat_locks_count
        ));
    }
    if chord_clusters_detected > 0 {
        out.push(format!(
            "识别到 {} 组同和弦音符簇，执行和弦跨度收束 {} 次。",
            chord_clusters_detected, chord_spread_clamps
        ));
    }
    if inversion_prevented_count > 0 {
        out.push(format!(
            "已拦截 {} 次潜在起音倒置（含和弦顺序与同音高序列）。",
            inversion_prevented_count
        ));
    }
    if legato_trims_count > 0 {
        out.push(format!(
            "已对 {} 个相邻同音高连奏音符执行防重叠时值裁剪。",
            legato_trims_count
        ));
    }
    out
}

fn clamp_i64(value: i64, low: i64, high: i64) -> i64 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

fn fnv1a_mix_u64(hash: u64, value: u64) -> u64 {
    let mut h = hash;
    for byte in value.to_le_bytes() {
        h ^= u64::from(byte);
        h = h.wrapping_mul(FNV1A_PRIME);
    }
    h
}

fn fnv1a_mix_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_mix_u64(hash, normalized.to_bits())
}

fn fingerprint_notes(notes: &[MidiNoteEvent]) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_mix_u64(h, notes.len() as u64);
    for note in notes {
        h = fnv1a_mix_u64(h, note.note_id);
        h = fnv1a_mix_u64(h, u64::from(note.channel));
        h = fnv1a_mix_u64(h, u64::from(note.pitch));
        h = fnv1a_mix_u64(h, note.start_tick);
        h = fnv1a_mix_u64(h, note.duration_ticks);
        h = fnv1a_mix_u64(h, u64::from(note.velocity));
    }
    h
}

fn fingerprint_config(config: &HumanizeConfig) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_mix_u64(h, config.seed);
    h = fnv1a_mix_u64(h, u64::from(config.ppq));
    h = fnv1a_mix_f64(h, config.tempo_bpm);
    h = fnv1a_mix_u64(h, u64::from(config.time_signature.numerator));
    h = fnv1a_mix_u64(h, u64::from(config.time_signature.denominator));
    h = fnv1a_mix_u64(h, u64::from(config.clt_samples));
    h = fnv1a_mix_f64(h, config.truncate_sigma);
    h = fnv1a_mix_u64(h, u64::from(config.beat_weights.anchor_lock_downbeat));
    for rule in [
        config.beat_weights.downbeat,
        config.beat_weights.secondary_strong,
        config.beat_weights.weak_beat,
        config.beat_weights.subdivision,
    ] {
        h = fnv1a_mix_f64(h, rule.timing_weight);
        h = fnv1a_mix_f64(h, rule.velocity_weight);
        h = fnv1a_mix_f64(h, rule.velocity_accent_bias);
        h = fnv1a_mix_f64(h, rule.push_pull_scale);
    }
    let unit_code: u64 = match config.timing.unit {
        TimingReferenceUnit::Ticks => 1,
        TimingReferenceUnit::Milliseconds => 2,
        TimingReferenceUnit::HybridMin => 3,
        TimingReferenceUnit::HybridMax => 4,
    };
    h = fnv1a_mix_u64(h, unit_code);
    h = fnv1a_mix_f64(h, config.timing.sigma_ticks);
    h = fnv1a_mix_f64(h, config.timing.sigma_ms);
    h = fnv1a_mix_f64(h, config.timing.push_pull_bias_ticks);
    h = fnv1a_mix_f64(h, config.timing.push_pull_bias_ms);
    h = fnv1a_mix_u64(h, config.timing.max_abs_offset_ticks as u64);
    h = fnv1a_mix_u64(h, u64::from(config.timing.clamp_non_negative));
    h = fnv1a_mix_f64(h, config.velocity_gate.velocity_sigma);
    h = fnv1a_mix_u64(h, u64::from(config.velocity_gate.min_velocity));
    h = fnv1a_mix_u64(h, u64::from(config.velocity_gate.max_velocity));
    h = fnv1a_mix_f64(h, config.velocity_gate.velocity_gate_coupling);
    h = fnv1a_mix_f64(h, config.velocity_gate.gate_sigma_ratio);
    h = fnv1a_mix_f64(h, config.velocity_gate.min_gate_ratio);
    h = fnv1a_mix_f64(h, config.velocity_gate.max_gate_ratio);
    h = fnv1a_mix_u64(h, config.velocity_gate.min_duration_ticks);
    h = fnv1a_mix_u64(h, config.chord_legato.chord_window_ticks);
    h = fnv1a_mix_u64(h, config.chord_legato.max_chord_spread_ticks);
    let order_code: u64 = match config.chord_legato.chord_order_mode {
        ChordOrderMode::PreserveOriginal => 1,
        ChordOrderMode::LowToHigh => 2,
        ChordOrderMode::HighToLow => 3,
    };
    h = fnv1a_mix_u64(h, order_code);
    h = fnv1a_mix_u64(h, config.chord_legato.min_same_pitch_separation_ticks);
    h = fnv1a_mix_u64(h, config.chord_legato.min_same_pitch_gap_ticks);
    h = fnv1a_mix_u64(h, config.chord_legato.legato_threshold_ticks);
    h = fnv1a_mix_u64(h, u64::from(config.chord_legato.prevent_same_pitch_overlap));
    h
}

#[cfg(test)]
mod tests;
