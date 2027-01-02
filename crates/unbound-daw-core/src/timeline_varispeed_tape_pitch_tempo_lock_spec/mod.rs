use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SPEED_RATIO: f64 = 0.25;
const MAX_SPEED_RATIO: f64 = 4.0;
const MIN_SEMITONES: f64 = -24.0;
const MAX_SEMITONES: f64 = 24.0;
const MIN_CENTS: f64 = -2400.0;
const MAX_CENTS: f64 = 2400.0;
const MIN_PERCENT_DELTA: f64 = -75.0;
const MAX_PERCENT_DELTA: f64 = 300.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BPM: f64 = 10.0;
const MAX_BPM: f64 = 999.0;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 15_360;
const Q32_SHIFT: u32 = 32;
const Q32_ONE: u64 = 1_u64 << Q32_SHIFT;
const Q32_ONE_U128: u128 = 1_u128 << Q32_SHIFT;
const Q32_ONE_F64: f64 = 4_294_967_296.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VarispeedLimits {
    pub min_speed_ratio: f64,
    pub max_speed_ratio: f64,
    pub min_semitones: f64,
    pub max_semitones: f64,
    pub q32_unit: u64,
}

pub fn varispeed_limits() -> VarispeedLimits {
    VarispeedLimits {
        min_speed_ratio: MIN_SPEED_RATIO,
        max_speed_ratio: MAX_SPEED_RATIO,
        min_semitones: MIN_SEMITONES,
        max_semitones: MAX_SEMITONES,
        q32_unit: Q32_ONE,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum VarispeedSpecError {
    NonFiniteValue(String),
    OutOfRange {
        unit: VarispeedUnit,
        value: f64,
        min_val: f64,
        max_val: f64,
    },
    InvalidSampleRate(u32),
    InvalidNominalBpm(f64),
    InvalidPpq(u32),
    InvalidTolerance(String, f64),
    InvalidRampParameter(u64, u32),
    UnsupportedTrackModeCombination(VarispeedMode, TrackDomain),
    DuplicateTakeId(u64),
    TakeNotFound(u64),
    InvalidTakeDuration(u64),
    NegativeCompensationWindow {
        take_id: u64,
        start_sample: u64,
        latency_samples: u64,
    },
    ClockArithmeticOverflow(String),
    InvalidCrossfadeSamples(u64, u64),
    InvalidAnchorInterval(u64),
}

impl fmt::Display for VarispeedSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue(k) => write!(f, "字段「{k}」包含非有限数值"),
            Self::OutOfRange {
                unit,
                value,
                min_val,
                max_val,
            } => {
                let u = unit.label_zh();
                write!(f, "{u}取值 {value:.6} 越界 [{min_val:.6}, {max_val:.6}]")
            }
            Self::InvalidSampleRate(sr) => write!(f, "采样率 {sr} Hz 无效"),
            Self::InvalidNominalBpm(bpm) => write!(f, "标称速度 {bpm:.4} BPM 无效"),
            Self::InvalidPpq(ppq) => write!(f, "刻度数 {ppq} PPQ 无效"),
            Self::InvalidTolerance(k, v) => write!(f, "容差「{k}」={v:.12} 须为正数"),
            Self::InvalidRampParameter(n, s) => write!(f, "斜坡参数非法：帧={n}，步={s}"),
            Self::UnsupportedTrackModeCombination(m, d) => {
                write!(
                    f,
                    "模式「{}」与音轨域「{}」不兼容",
                    m.label_zh(),
                    d.label_zh()
                )
            }
            Self::DuplicateTakeId(id) => write!(f, "录音片段 {id} 已存在"),
            Self::TakeNotFound(id) => write!(f, "未找到录音片段 {id}"),
            Self::InvalidTakeDuration(id) => write!(f, "录音片段 {id} 帧数须大于 0"),
            Self::NegativeCompensationWindow {
                take_id,
                start_sample,
                latency_samples,
            } => {
                write!(
                    f,
                    "片段 {take_id} 起点 {start_sample} 小于延迟 {latency_samples}"
                )
            }
            Self::ClockArithmeticOverflow(ctx) => write!(f, "主时钟定点运算溢出：{ctx}"),
            Self::InvalidCrossfadeSamples(x, s) => write!(f, "淡化窗 {x} 超过跨度 {s}"),
            Self::InvalidAnchorInterval(iv) => write!(f, "锚点重锁间隔 {iv} 须大于 0"),
        }
    }
}

impl std::error::Error for VarispeedSpecError {}

fn ensure_finite(field: &str, value: f64) -> Result<f64, VarispeedSpecError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(VarispeedSpecError::NonFiniteValue(field.to_string()))
    }
}

fn overflow(ctx: &str) -> VarispeedSpecError {
    VarispeedSpecError::ClockArithmeticOverflow(ctx.to_string())
}

fn check_range(
    unit: VarispeedUnit,
    field: &str,
    value: f64,
    min_val: f64,
    max_val: f64,
) -> Result<f64, VarispeedSpecError> {
    let v = ensure_finite(field, value)?;
    if !(min_val..=max_val).contains(&v) {
        return Err(VarispeedSpecError::OutOfRange {
            unit,
            value: v,
            min_val,
            max_val,
        });
    }
    Ok(v)
}

fn neg_window(take_id: u64, start_sample: u64, latency_samples: u64) -> VarispeedSpecError {
    VarispeedSpecError::NegativeCompensationWindow {
        take_id,
        start_sample,
        latency_samples,
    }
}

fn resolve_formant(policy: FormantPreservationPolicy, cents: f64) -> f64 {
    match policy {
        FormantPreservationPolicy::PreserveOriginalFormant => 0.0,
        FormantPreservationPolicy::FollowTapePhysics
        | FormantPreservationPolicy::IndependentFormantOffset => cents,
    }
}

fn active_speed_ratio(mode: VarispeedMode, vs: &CanonicalVarispeed) -> f64 {
    if mode == VarispeedMode::Bypass {
        1.0
    } else {
        vs.speed_ratio
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VarispeedUnit {
    Semitones,
    Cents,
    PercentDelta,
    SpeedRatio,
}

impl VarispeedUnit {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Semitones => "半音偏移",
            Self::Cents => "音分偏移",
            Self::PercentDelta => "百分比变速增量",
            Self::SpeedRatio => "速度倍率",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VarispeedRepresentation {
    Semitones(f64),
    Cents(f64),
    PercentDelta(f64),
    SpeedRatio(f64),
}

impl VarispeedRepresentation {
    pub fn unit(self) -> VarispeedUnit {
        match self {
            Self::Semitones(_) => VarispeedUnit::Semitones,
            Self::Cents(_) => VarispeedUnit::Cents,
            Self::PercentDelta(_) => VarispeedUnit::PercentDelta,
            Self::SpeedRatio(_) => VarispeedUnit::SpeedRatio,
        }
    }

    pub fn to_canonical(self) -> Result<CanonicalVarispeed, VarispeedSpecError> {
        match self {
            Self::Semitones(v) => CanonicalVarispeed::from_semitones(v),
            Self::Cents(v) => CanonicalVarispeed::from_cents(v),
            Self::PercentDelta(v) => CanonicalVarispeed::from_percent_delta(v),
            Self::SpeedRatio(v) => CanonicalVarispeed::from_speed_ratio(v),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClassicTapePreset {
    NominalUnity,
    HalfSpeedOctaveDown,
    DoubleSpeedOctaveUp,
    ReelToReelMinusSixPercent,
    ReelToReelPlusSixPercent,
    PalFilmSpeedup,
    NtscPullDown,
    NtscPullUp,
}

impl ClassicTapePreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NominalUnity => "标称原速原调（1.0x / 0 半音）",
            Self::HalfSpeedOctaveDown => "半速降八度（0.5x / -12 半音）",
            Self::DoubleSpeedOctaveUp => "倍速升八度（2.0x / +12 半音）",
            Self::ReelToReelMinusSixPercent => "开盘磁带慢速微调（-6%）",
            Self::ReelToReelPlusSixPercent => "开盘磁带快速微调（+6%）",
            Self::PalFilmSpeedup => "影视 PAL 24->25fps 拉速（+4.1667%）",
            Self::NtscPullDown => "影视 NTSC 0.1% 下拉（1000/1001）",
            Self::NtscPullUp => "影视 NTSC 0.1% 上拉（1001/1000）",
        }
    }

    pub fn to_canonical(self) -> Result<CanonicalVarispeed, VarispeedSpecError> {
        match self {
            Self::NominalUnity => CanonicalVarispeed::from_speed_ratio(1.0),
            Self::HalfSpeedOctaveDown => CanonicalVarispeed::from_semitones(-12.0),
            Self::DoubleSpeedOctaveUp => CanonicalVarispeed::from_semitones(12.0),
            Self::ReelToReelMinusSixPercent => CanonicalVarispeed::from_percent_delta(-6.0),
            Self::ReelToReelPlusSixPercent => CanonicalVarispeed::from_percent_delta(6.0),
            Self::PalFilmSpeedup => CanonicalVarispeed::from_speed_ratio(25.0 / 24.0),
            Self::NtscPullDown => CanonicalVarispeed::from_speed_ratio(1000.0 / 1001.0),
            Self::NtscPullUp => CanonicalVarispeed::from_speed_ratio(1001.0 / 1000.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanonicalVarispeed {
    pub speed_ratio: f64,
    pub semitones: f64,
    pub cents: f64,
    pub percent_delta: f64,
    pub micro_cents_quantized: i64,
    pub speed_ppm_quantized: u64,
}

impl CanonicalVarispeed {
    pub fn unity() -> Self {
        Self {
            speed_ratio: 1.0,
            semitones: 0.0,
            cents: 0.0,
            percent_delta: 0.0,
            micro_cents_quantized: 0,
            speed_ppm_quantized: 1_000_000,
        }
    }

    pub fn from_speed_ratio(ratio: f64) -> Result<Self, VarispeedSpecError> {
        let r = check_range(
            VarispeedUnit::SpeedRatio,
            "speed_ratio",
            ratio,
            MIN_SPEED_RATIO,
            MAX_SPEED_RATIO,
        )?;
        let l = r.log2();
        Ok(Self::build(r, 12.0 * l, 1200.0 * l, (r - 1.0) * 100.0))
    }

    pub fn from_semitones(semitones: f64) -> Result<Self, VarispeedSpecError> {
        let s = check_range(
            VarispeedUnit::Semitones,
            "semitones",
            semitones,
            MIN_SEMITONES,
            MAX_SEMITONES,
        )?;
        let r = (s / 12.0).exp2();
        Ok(Self::build(r, s, s * 100.0, (r - 1.0) * 100.0))
    }

    pub fn from_cents(cents: f64) -> Result<Self, VarispeedSpecError> {
        let c = check_range(VarispeedUnit::Cents, "cents", cents, MIN_CENTS, MAX_CENTS)?;
        let r = (c / 1200.0).exp2();
        Ok(Self::build(r, c / 100.0, c, (r - 1.0) * 100.0))
    }

    pub fn from_percent_delta(percent_delta: f64) -> Result<Self, VarispeedSpecError> {
        let d = check_range(
            VarispeedUnit::PercentDelta,
            "percent_delta",
            percent_delta,
            MIN_PERCENT_DELTA,
            MAX_PERCENT_DELTA,
        )?;
        let r = 1.0 + (d / 100.0);
        let l = r.log2();
        Ok(Self::build(r, 12.0 * l, 1200.0 * l, d))
    }

    fn build(speed_ratio: f64, semitones: f64, cents: f64, percent_delta: f64) -> Self {
        Self {
            speed_ratio,
            semitones,
            cents,
            percent_delta,
            micro_cents_quantized: (cents * 1000.0).round() as i64,
            speed_ppm_quantized: (speed_ratio * 1_000_000.0).round() as u64,
        }
    }

    pub fn is_unity(&self, ratio_epsilon: f64) -> bool {
        (self.speed_ratio - 1.0).abs() <= ratio_epsilon
    }

    pub fn to_representation(&self, unit: VarispeedUnit) -> VarispeedRepresentation {
        match unit {
            VarispeedUnit::Semitones => VarispeedRepresentation::Semitones(self.semitones),
            VarispeedUnit::Cents => VarispeedRepresentation::Cents(self.cents),
            VarispeedUnit::PercentDelta => {
                VarispeedRepresentation::PercentDelta(self.percent_delta)
            }
            VarispeedUnit::SpeedRatio => VarispeedRepresentation::SpeedRatio(self.speed_ratio),
        }
    }

    pub fn compose(&self, other: &Self) -> Result<Self, VarispeedSpecError> {
        Self::from_speed_ratio(self.speed_ratio * other.speed_ratio)
    }

    pub fn inverse(&self) -> Result<Self, VarispeedSpecError> {
        Self::from_speed_ratio(1.0 / self.speed_ratio)
    }

    pub fn step_q32(&self) -> Result<u64, VarispeedSpecError> {
        let scaled = (self.speed_ratio * Q32_ONE_F64).round();
        if !scaled.is_finite() || scaled < 1.0 || scaled > (u64::MAX as f64) {
            return Err(overflow("速度倍率转 Q32 定点步长越界"));
        }
        Ok(scaled as u64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConversionToleranceSpec {
    pub max_cent_error: f64,
    pub max_ratio_error: f64,
    pub max_percent_error: f64,
}

impl ConversionToleranceSpec {
    pub fn strict_default() -> Self {
        Self {
            max_cent_error: 1e-9,
            max_ratio_error: 1e-12,
            max_percent_error: 1e-10,
        }
    }

    pub fn validate(&self) -> Result<(), VarispeedSpecError> {
        for (field, val) in [
            ("max_cent_error", self.max_cent_error),
            ("max_ratio_error", self.max_ratio_error),
            ("max_percent_error", self.max_percent_error),
        ] {
            let v = ensure_finite(field, val)?;
            if v <= 0.0 {
                return Err(VarispeedSpecError::InvalidTolerance(field.to_string(), v));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoundTripAuditReport {
    pub source_unit: VarispeedUnit,
    pub via_semitones_cent_error: f64,
    pub via_cents_ratio_error: f64,
    pub via_percent_ratio_error: f64,
    pub via_percent_delta_error: f64,
    pub passed: bool,
}

pub fn audit_lossless_roundtrip(
    input: VarispeedRepresentation,
    tolerance: ConversionToleranceSpec,
) -> Result<RoundTripAuditReport, VarispeedSpecError> {
    tolerance.validate()?;
    let base = input.to_canonical()?;
    let via_semi = CanonicalVarispeed::from_semitones(base.semitones)?;
    let via_cents = CanonicalVarispeed::from_cents(via_semi.cents)?;
    let via_percent = CanonicalVarispeed::from_percent_delta(via_cents.percent_delta)?;
    let back_to_ratio = CanonicalVarispeed::from_speed_ratio(via_percent.speed_ratio)?;

    let via_semitones_cent_error = (via_semi.cents - base.cents).abs();
    let via_cents_ratio_error = (via_cents.speed_ratio - base.speed_ratio).abs();
    let via_percent_ratio_error = (back_to_ratio.speed_ratio - base.speed_ratio).abs();
    let via_percent_delta_error = (back_to_ratio.percent_delta - base.percent_delta).abs();
    let passed = via_semitones_cent_error <= tolerance.max_cent_error
        && via_cents_ratio_error <= tolerance.max_ratio_error
        && via_percent_ratio_error <= tolerance.max_ratio_error
        && via_percent_delta_error <= tolerance.max_percent_error;

    Ok(RoundTripAuditReport {
        source_unit: input.unit(),
        via_semitones_cent_error,
        via_cents_ratio_error,
        via_percent_ratio_error,
        via_percent_delta_error,
        passed,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VarispeedMode {
    Bypass,
    SpeedOnlyTimeStretch,
    TapeLinkedPitchSpeed,
    TapeLinkedMidiFollow,
    PitchLockedDetuneOverride,
}

impl VarispeedMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bypass => "旁路原速原调",
            Self::SpeedOnlyTimeStretch => "纯变速（音高锁定时间伸缩）",
            Self::TapeLinkedPitchSpeed => "磁带联动（变速变调）",
            Self::TapeLinkedMidiFollow => "磁带联动与 MIDI 弯音跟随",
            Self::PitchLockedDetuneOverride => "纯变速叠加独立移调偏置",
        }
    }

    pub fn all() -> [Self; 5] {
        [
            Self::Bypass,
            Self::SpeedOnlyTimeStretch,
            Self::TapeLinkedPitchSpeed,
            Self::TapeLinkedMidiFollow,
            Self::PitchLockedDetuneOverride,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackDomain {
    AudioElastic,
    AudioTapeRaw,
    MidiInstrument,
    AutomationLane,
    TimecodeReference,
    MetronomeClick,
    AuxBusDelay,
}

impl TrackDomain {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioElastic => "弹性音频轨",
            Self::AudioTapeRaw => "原始磁带音频轨",
            Self::MidiInstrument => "MIDI 乐器轨",
            Self::AutomationLane => "自动化包络轨",
            Self::TimecodeReference => "时间码参考轨",
            Self::MetronomeClick => "节拍器提示音轨",
            Self::AuxBusDelay => "同步延迟效果母线",
        }
    }

    pub fn all() -> [Self; 7] {
        [
            Self::AudioElastic,
            Self::AudioTapeRaw,
            Self::MidiInstrument,
            Self::AutomationLane,
            Self::TimecodeReference,
            Self::MetronomeClick,
            Self::AuxBusDelay,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResamplerQualityTier {
    LowLatencyLinear,
    BalancedHermite,
    MasteringSinc64,
    MasteringSinc256,
}

impl ResamplerQualityTier {
    pub fn lookahead_samples(self) -> u64 {
        match self {
            Self::LowLatencyLinear => 2,
            Self::BalancedHermite => 8,
            Self::MasteringSinc64 => 32,
            Self::MasteringSinc256 => 128,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeStretchAlgorithmClass {
    None,
    WsolaTransient,
    PhaseVocoderPolyphonic,
    HybridElasticPro,
}

impl TimeStretchAlgorithmClass {
    pub fn algorithmic_latency_samples(self) -> u64 {
        match self {
            Self::None => 0,
            Self::WsolaTransient => 512,
            Self::PhaseVocoderPolyphonic => 2048,
            Self::HybridElasticPro => 1024,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FormantPreservationPolicy {
    FollowTapePhysics,
    PreserveOriginalFormant,
    IndependentFormantOffset,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModeMatrixConfig {
    pub varispeed: CanonicalVarispeed,
    pub independent_detune_cents: f64,
    pub resampler_quality: ResamplerQualityTier,
    pub stretch_algorithm: TimeStretchAlgorithmClass,
    pub formant_policy: FormantPreservationPolicy,
    pub strict_raw_tape_guard: bool,
}

impl ModeMatrixConfig {
    pub fn validate(&self) -> Result<(), VarispeedSpecError> {
        check_range(
            VarispeedUnit::Cents,
            "independent_detune_cents",
            self.independent_detune_cents,
            MIN_CENTS,
            MAX_CENTS,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModeMatrixCell {
    pub mode: VarispeedMode,
    pub track_domain: TrackDomain,
    pub effective_speed_ratio: f64,
    pub effective_pitch_cents: f64,
    pub formant_shift_cents: f64,
    pub uses_time_stretch: bool,
    pub uses_tape_resampler: bool,
    pub midi_pitch_bend_cents: f64,
    pub algorithmic_latency_samples: u64,
    pub tempo_sync_delay_scale: f64,
    pub allowed_in_live_record: bool,
    pub requires_offline_hq_render: bool,
}

impl ModeMatrixCell {
    fn baseline(mode: VarispeedMode, track_domain: TrackDomain, speed: f64) -> Self {
        Self {
            mode,
            track_domain,
            effective_speed_ratio: speed,
            effective_pitch_cents: 0.0,
            formant_shift_cents: 0.0,
            uses_time_stretch: false,
            uses_tape_resampler: false,
            midi_pitch_bend_cents: 0.0,
            algorithmic_latency_samples: 0,
            tempo_sync_delay_scale: 1.0 / speed,
            allowed_in_live_record: true,
            requires_offline_hq_render: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VarispeedModeMatrix {
    cells: BTreeMap<(VarispeedMode, TrackDomain), ModeMatrixCell>,
    rejected_combinations: BTreeSet<(VarispeedMode, TrackDomain)>,
}

impl VarispeedModeMatrix {
    pub fn build(config: &ModeMatrixConfig) -> Result<Self, VarispeedSpecError> {
        config.validate()?;
        let mut cells = BTreeMap::new();
        let mut rejected_combinations = BTreeSet::new();
        for mode in VarispeedMode::all() {
            for track_domain in TrackDomain::all() {
                match Self::evaluate_cell(mode, track_domain, config) {
                    Ok(cell) => {
                        cells.insert((mode, track_domain), cell);
                    }
                    Err(VarispeedSpecError::UnsupportedTrackModeCombination(_, _)) => {
                        rejected_combinations.insert((mode, track_domain));
                    }
                    Err(err) => return Err(err),
                }
            }
        }
        Ok(Self {
            cells,
            rejected_combinations,
        })
    }

    pub fn evaluate_cell(
        mode: VarispeedMode,
        track_domain: TrackDomain,
        config: &ModeMatrixConfig,
    ) -> Result<ModeMatrixCell, VarispeedSpecError> {
        config.validate()?;
        let is_stretch_or_detune = matches!(
            mode,
            VarispeedMode::SpeedOnlyTimeStretch | VarispeedMode::PitchLockedDetuneOverride
        );
        if config.strict_raw_tape_guard
            && track_domain == TrackDomain::AudioTapeRaw
            && is_stretch_or_detune
        {
            return Err(VarispeedSpecError::UnsupportedTrackModeCombination(
                mode,
                track_domain,
            ));
        }
        if track_domain == TrackDomain::TimecodeReference {
            return Ok(ModeMatrixCell::baseline(mode, track_domain, 1.0));
        }
        let speed = active_speed_ratio(mode, &config.varispeed);
        let mut cell = ModeMatrixCell::baseline(mode, track_domain, speed);
        if mode == VarispeedMode::Bypass {
            return Ok(cell);
        }
        let coupled_cents = config.varispeed.cents;
        let resampler_lat = config.resampler_quality.lookahead_samples();
        let stretch_lat = match config.stretch_algorithm {
            TimeStretchAlgorithmClass::None => {
                TimeStretchAlgorithmClass::HybridElasticPro.algorithmic_latency_samples()
            }
            other => other.algorithmic_latency_samples(),
        };
        match track_domain {
            TrackDomain::AudioElastic => match mode {
                VarispeedMode::Bypass => {}
                VarispeedMode::SpeedOnlyTimeStretch => {
                    cell.uses_time_stretch = true;
                    cell.algorithmic_latency_samples = stretch_lat;
                    cell.allowed_in_live_record = stretch_lat <= 1024;
                    cell.requires_offline_hq_render = (speed - 1.0).abs() > 0.35;
                }
                VarispeedMode::TapeLinkedPitchSpeed | VarispeedMode::TapeLinkedMidiFollow => {
                    cell.effective_pitch_cents = coupled_cents;
                    cell.formant_shift_cents =
                        resolve_formant(config.formant_policy, coupled_cents);
                    cell.uses_tape_resampler = true;
                    cell.algorithmic_latency_samples = resampler_lat;
                }
                VarispeedMode::PitchLockedDetuneOverride => {
                    cell.effective_pitch_cents = config.independent_detune_cents;
                    cell.formant_shift_cents =
                        resolve_formant(config.formant_policy, config.independent_detune_cents);
                    cell.uses_time_stretch = true;
                    cell.algorithmic_latency_samples = stretch_lat;
                    cell.allowed_in_live_record = false;
                    cell.requires_offline_hq_render = true;
                }
            },
            TrackDomain::AudioTapeRaw => {
                cell.effective_pitch_cents = coupled_cents;
                cell.formant_shift_cents = coupled_cents;
                cell.uses_tape_resampler = true;
                cell.algorithmic_latency_samples = resampler_lat;
                cell.requires_offline_hq_render = is_stretch_or_detune;
            }
            TrackDomain::MidiInstrument => match mode {
                VarispeedMode::TapeLinkedMidiFollow => {
                    cell.effective_pitch_cents = coupled_cents;
                    cell.midi_pitch_bend_cents = coupled_cents;
                }
                VarispeedMode::PitchLockedDetuneOverride => {
                    cell.effective_pitch_cents = config.independent_detune_cents;
                    cell.midi_pitch_bend_cents = config.independent_detune_cents;
                }
                _ => {}
            },
            _ => {}
        }
        Ok(cell)
    }

    pub fn get(&self, mode: VarispeedMode, track_domain: TrackDomain) -> Option<&ModeMatrixCell> {
        self.cells.get(&(mode, track_domain))
    }

    pub fn is_rejected(&self, mode: VarispeedMode, track_domain: TrackDomain) -> bool {
        self.rejected_combinations.contains(&(mode, track_domain))
    }

    pub fn cell_count(&self) -> usize {
        self.cells.len()
    }

    pub fn rejected_count(&self) -> usize {
        self.rejected_combinations.len()
    }

    pub fn max_latency_for_mode(&self, mode: VarispeedMode) -> u64 {
        self.cells.iter().fold(0_u64, |acc, ((m, _), c)| {
            if *m == mode {
                acc.max(c.algorithmic_latency_samples)
            } else {
                acc
            }
        })
    }

    pub fn live_record_compatible_domains(&self, mode: VarispeedMode) -> BTreeSet<TrackDomain> {
        self.cells
            .iter()
            .filter(|((m, _), cell)| *m == mode && cell.allowed_in_live_record)
            .map(|((_, domain), _)| *domain)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeatLockTimebasePolicy {
    LockToNominalGrid,
    LockToWallClockSeconds,
    HybridCueAnchor { anchor_interval_ticks: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimebaseClockConfig {
    pub sample_rate_hz: u32,
    pub nominal_bpm: f64,
    pub ppq: u32,
    pub policy: BeatLockTimebasePolicy,
}

impl TimebaseClockConfig {
    pub fn validate(&self) -> Result<(), VarispeedSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(VarispeedSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        let bpm = ensure_finite("nominal_bpm", self.nominal_bpm)?;
        if !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return Err(VarispeedSpecError::InvalidNominalBpm(bpm));
        }
        if !(MIN_PPQ..=MAX_PPQ).contains(&self.ppq) {
            return Err(VarispeedSpecError::InvalidPpq(self.ppq));
        }
        if let BeatLockTimebasePolicy::HybridCueAnchor {
            anchor_interval_ticks: 0,
        } = self.policy
        {
            return Err(VarispeedSpecError::InvalidAnchorInterval(0));
        }
        Ok(())
    }

    pub fn nominal_ticks_per_second(&self) -> f64 {
        (self.nominal_bpm / 60.0) * (self.ppq as f64)
    }

    pub fn nominal_ticks_per_sample(&self) -> f64 {
        self.nominal_ticks_per_second() / (self.sample_rate_hz as f64)
    }

    pub fn nominal_samples_per_tick(&self) -> f64 {
        (self.sample_rate_hz as f64) / self.nominal_ticks_per_second()
    }

    pub fn effective_bpm(&self, varispeed: &CanonicalVarispeed) -> f64 {
        match self.policy {
            BeatLockTimebasePolicy::LockToNominalGrid
            | BeatLockTimebasePolicy::HybridCueAnchor { .. } => {
                self.nominal_bpm * varispeed.speed_ratio
            }
            BeatLockTimebasePolicy::LockToWallClockSeconds => self.nominal_bpm,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FixedPointPosition {
    pub whole: u64,
    pub frac_q32: u64,
}

impl FixedPointPosition {
    pub fn zero() -> Self {
        Self {
            whole: 0,
            frac_q32: 0,
        }
    }

    pub fn from_f64(value: f64) -> Result<Self, VarispeedSpecError> {
        let value = ensure_finite("fixed_point_position", value)?;
        if value < 0.0 {
            return Err(overflow("定点位置不能为负数"));
        }
        let whole_f = value.floor();
        if whole_f > (u64::MAX as f64) {
            return Err(overflow("定点位置整数部分超出 u64 上限"));
        }
        let mut whole = whole_f as u64;
        let frac = ((value - whole_f) * Q32_ONE_F64).round() as u64;
        let frac_q32 = if frac >= Q32_ONE {
            whole = whole
                .checked_add(1)
                .ok_or_else(|| overflow("定点位置进位溢出"))?;
            frac - Q32_ONE
        } else {
            frac
        };
        Ok(Self { whole, frac_q32 })
    }

    pub fn as_f64(&self) -> f64 {
        (self.whole as f64) + ((self.frac_q32 as f64) / Q32_ONE_F64)
    }

    pub fn add_q32_delta(&mut self, delta_q32: u128) -> Result<(), VarispeedSpecError> {
        let total = (self.frac_q32 as u128)
            .checked_add(delta_q32)
            .ok_or_else(|| overflow("Q32 分数相位累加溢出"))?;
        let carry = total >> Q32_SHIFT;
        if carry > (u64::MAX as u128) {
            return Err(overflow("定点整数进位超出 u64 上限"));
        }
        self.whole = self
            .whole
            .checked_add(carry as u64)
            .ok_or_else(|| overflow("定点位置整数部分累加溢出"))?;
        self.frac_q32 = (total & (Q32_ONE_U128 - 1)) as u64;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockBlockAdvanceSnapshot {
    pub host_frames_advanced: u64,
    pub host_sample_pos: u64,
    pub tape_position: FixedPointPosition,
    pub musical_tick_position: FixedPointPosition,
    pub effective_bpm: f64,
    pub anchor_relock_events: u64,
    pub anchor_drift_residual_ticks: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MasterClockAccumulator {
    config: TimebaseClockConfig,
    pub host_sample_pos: u64,
    pub tape_position: FixedPointPosition,
    pub musical_tick_position: FixedPointPosition,
    pub anchor_relock_count: u64,
    last_anchor_drift_ticks: f64,
}

impl MasterClockAccumulator {
    pub fn new(config: TimebaseClockConfig) -> Result<Self, VarispeedSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            host_sample_pos: 0,
            tape_position: FixedPointPosition::zero(),
            musical_tick_position: FixedPointPosition::zero(),
            anchor_relock_count: 0,
            last_anchor_drift_ticks: 0.0,
        })
    }

    pub fn advance_block(
        &mut self,
        host_frames: u64,
        varispeed: &CanonicalVarispeed,
    ) -> Result<ClockBlockAdvanceSnapshot, VarispeedSpecError> {
        self.host_sample_pos = self
            .host_sample_pos
            .checked_add(host_frames)
            .ok_or_else(|| overflow("主机物理采样计数器溢出"))?;
        let tape_delta_q32 = (host_frames as u128)
            .checked_mul(varispeed.step_q32()? as u128)
            .ok_or_else(|| overflow("磁带采样增量乘法溢出"))?;
        self.tape_position.add_q32_delta(tape_delta_q32)?;

        let ticks_per_host = match self.config.policy {
            BeatLockTimebasePolicy::LockToWallClockSeconds => {
                self.config.nominal_ticks_per_sample()
            }
            _ => self.config.nominal_ticks_per_sample() * varispeed.speed_ratio,
        };
        let tick_step_f = (ticks_per_host * Q32_ONE_F64).round();
        if !tick_step_f.is_finite() || tick_step_f < 0.0 || tick_step_f > (u64::MAX as f64) {
            return Err(overflow("节拍刻度步长转 Q32 定点数越界"));
        }
        let tick_delta_q32 = (host_frames as u128)
            .checked_mul(tick_step_f as u128)
            .ok_or_else(|| overflow("音乐节拍刻度增量乘法溢出"))?;

        let prev_tick_whole = self.musical_tick_position.whole;
        self.musical_tick_position.add_q32_delta(tick_delta_q32)?;

        let mut relocks_this_block = 0_u64;
        if let BeatLockTimebasePolicy::HybridCueAnchor {
            anchor_interval_ticks,
        } = self.config.policy
        {
            let prev_b = prev_tick_whole / anchor_interval_ticks;
            let curr_b = self.musical_tick_position.whole / anchor_interval_ticks;
            if curr_b > prev_b {
                relocks_this_block = curr_b - prev_b;
                let ideal = self.tape_position.as_f64() * self.config.nominal_ticks_per_sample();
                self.last_anchor_drift_ticks = self.musical_tick_position.as_f64() - ideal;
                self.musical_tick_position = FixedPointPosition::from_f64(ideal)?;
                self.anchor_relock_count = self
                    .anchor_relock_count
                    .checked_add(relocks_this_block)
                    .ok_or_else(|| overflow("锚点重锁计数溢出"))?;
            }
        }
        Ok(ClockBlockAdvanceSnapshot {
            host_frames_advanced: host_frames,
            host_sample_pos: self.host_sample_pos,
            tape_position: self.tape_position,
            musical_tick_position: self.musical_tick_position,
            effective_bpm: self.config.effective_bpm(varispeed),
            anchor_relock_events: relocks_this_block,
            anchor_drift_residual_ticks: self.last_anchor_drift_ticks,
        })
    }

    pub fn advance_ramp(
        &mut self,
        segment: &VarispeedRampSegment,
    ) -> Result<RampAdvanceReport, VarispeedSpecError> {
        segment.validate()?;
        let start_tape = self.tape_position.as_f64();
        let start_ticks = self.musical_tick_position.as_f64();
        let base_frames = segment.host_frames / (segment.substeps as u64);
        let remainder = segment.host_frames % (segment.substeps as u64);
        let mut total_relocks = 0_u64;
        let mut progressed = 0_u64;

        for idx in 0..segment.substeps {
            let chunk = base_frames + u64::from((idx as u64) < remainder);
            if chunk == 0 {
                continue;
            }
            let mid = ((progressed as f64) + (chunk as f64) * 0.5) / (segment.host_frames as f64);
            let snap = self.advance_block(chunk, &segment.sample_at_progress(mid)?)?;
            total_relocks = total_relocks.saturating_add(snap.anchor_relock_events);
            progressed = progressed.saturating_add(chunk);
        }
        let analytic_tape_delta = segment.analytic_tape_samples()?;
        let accumulated_tape_delta = self.tape_position.as_f64() - start_tape;
        Ok(RampAdvanceReport {
            host_frames: segment.host_frames,
            accumulated_tape_delta,
            analytic_tape_delta,
            integration_error_samples: (accumulated_tape_delta - analytic_tape_delta).abs(),
            accumulated_tick_delta: self.musical_tick_position.as_f64() - start_ticks,
            anchor_relock_events: total_relocks,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VarispeedRampCurve {
    StepHold,
    LinearSpeedRatio,
    LinearSemitone,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VarispeedRampSegment {
    pub start: CanonicalVarispeed,
    pub end: CanonicalVarispeed,
    pub host_frames: u64,
    pub substeps: u32,
    pub curve: VarispeedRampCurve,
}

impl VarispeedRampSegment {
    pub fn validate(&self) -> Result<(), VarispeedSpecError> {
        if self.host_frames == 0 || self.substeps == 0 {
            return Err(VarispeedSpecError::InvalidRampParameter(
                self.host_frames,
                self.substeps,
            ));
        }
        Ok(())
    }

    pub fn sample_at_progress(
        &self,
        progress: f64,
    ) -> Result<CanonicalVarispeed, VarispeedSpecError> {
        let p = ensure_finite("ramp_progress", progress)?.clamp(0.0, 1.0);
        match self.curve {
            VarispeedRampCurve::StepHold => Ok(self.start),
            VarispeedRampCurve::LinearSpeedRatio => {
                let ratio =
                    self.start.speed_ratio + (self.end.speed_ratio - self.start.speed_ratio) * p;
                CanonicalVarispeed::from_speed_ratio(ratio)
            }
            VarispeedRampCurve::LinearSemitone => {
                let semi = self.start.semitones + (self.end.semitones - self.start.semitones) * p;
                CanonicalVarispeed::from_semitones(semi)
            }
        }
    }

    pub fn analytic_tape_samples(&self) -> Result<f64, VarispeedSpecError> {
        self.validate()?;
        let n = self.host_frames as f64;
        let r0 = self.start.speed_ratio;
        let r1 = self.end.speed_ratio;
        let result = match self.curve {
            VarispeedRampCurve::StepHold => n * r0,
            VarispeedRampCurve::LinearSpeedRatio => n * 0.5 * (r0 + r1),
            VarispeedRampCurve::LinearSemitone => {
                let ln_ratio = (r1 / r0).ln();
                if ln_ratio.abs() <= 1e-12 {
                    n * 0.5 * (r0 + r1)
                } else {
                    n * (r1 - r0) / ln_ratio
                }
            }
        };
        ensure_finite("analytic_tape_samples", result)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RampAdvanceReport {
    pub host_frames: u64,
    pub accumulated_tape_delta: f64,
    pub analytic_tape_delta: f64,
    pub integration_error_samples: f64,
    pub accumulated_tick_delta: f64,
    pub anchor_relock_events: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatGridProjection {
    pub musical_tick: u64,
    pub tape_sample: f64,
    pub host_sample: f64,
    pub wall_clock_seconds: f64,
}

pub fn musical_ticks_for_host_frames(
    host_frames: u64,
    config: &TimebaseClockConfig,
    varispeed: &CanonicalVarispeed,
) -> Result<f64, VarispeedSpecError> {
    config.validate()?;
    let rate = match config.policy {
        BeatLockTimebasePolicy::LockToNominalGrid
        | BeatLockTimebasePolicy::HybridCueAnchor { .. } => {
            config.nominal_ticks_per_sample() * varispeed.speed_ratio
        }
        BeatLockTimebasePolicy::LockToWallClockSeconds => config.nominal_ticks_per_sample(),
    };
    ensure_finite("musical_ticks", (host_frames as f64) * rate)
}

pub fn project_beat_grid_to_host_samples(
    start_tick: u64,
    step_ticks: u64,
    count: usize,
    config: &TimebaseClockConfig,
    varispeed: &CanonicalVarispeed,
) -> Result<Vec<BeatGridProjection>, VarispeedSpecError> {
    config.validate()?;
    if step_ticks == 0 {
        return Err(VarispeedSpecError::InvalidAnchorInterval(step_ticks));
    }
    let samples_per_tick = config.nominal_samples_per_tick();
    let mut result = Vec::with_capacity(count);
    for i in 0..count {
        let offset = (i as u64)
            .checked_mul(step_ticks)
            .ok_or_else(|| overflow("节拍网格投影刻度偏移溢出"))?;
        let tick = start_tick
            .checked_add(offset)
            .ok_or_else(|| overflow("节拍网格投影刻度位置溢出"))?;
        let tape_sample = ensure_finite("tape_samples", (tick as f64) * samples_per_tick)?;
        let host_sample = match config.policy {
            BeatLockTimebasePolicy::LockToNominalGrid
            | BeatLockTimebasePolicy::HybridCueAnchor { .. } => {
                ensure_finite("host_frames", tape_sample / varispeed.speed_ratio)?
            }
            BeatLockTimebasePolicy::LockToWallClockSeconds => tape_sample,
        };
        result.push(BeatGridProjection {
            musical_tick: tick,
            tape_sample,
            host_sample,
            wall_clock_seconds: host_sample / (config.sample_rate_hz as f64),
        });
    }
    Ok(result)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonitoringPathMode {
    DirectHardwareZeroLatency,
    SoftwareTapeResampled,
    SoftwarePitchPreserved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HardwareLatencyProfile {
    pub adc_samples: u64,
    pub dac_samples: u64,
    pub safety_offset_samples: u64,
    pub resampler_lookahead_samples: u64,
    pub time_stretch_latency_samples: u64,
}

impl HardwareLatencyProfile {
    pub fn total_host_roundtrip_samples(
        &self,
        monitoring: MonitoringPathMode,
    ) -> Result<u64, VarispeedSpecError> {
        let base = self
            .adc_samples
            .checked_add(self.dac_samples)
            .and_then(|v| v.checked_add(self.safety_offset_samples))
            .ok_or_else(|| overflow("硬件往返基础延迟累加溢出"))?;
        let extra = match monitoring {
            MonitoringPathMode::DirectHardwareZeroLatency => 0,
            MonitoringPathMode::SoftwareTapeResampled => self.resampler_lookahead_samples,
            MonitoringPathMode::SoftwarePitchPreserved => self.time_stretch_latency_samples,
        };
        base.checked_add(extra)
            .ok_or_else(|| overflow("监听路径附加延迟累加溢出"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlignmentVerdict {
    ExactAligned,
    SubSampleCompensated,
    RequiresResampleRender,
    OutOfTolerance,
}

impl AlignmentVerdict {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExactAligned => "采样级精确对齐",
            Self::SubSampleCompensated => "亚采样相位补偿对齐",
            Self::RequiresResampleRender => "需重采样或伸缩渲染后对齐",
            Self::OutOfTolerance => "超出对齐容差阈值",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordedTakeDescriptor {
    pub take_id: u64,
    pub sample_rate_hz: u32,
    pub host_punch_in_sample: u64,
    pub tape_punch_in: FixedPointPosition,
    pub captured_host_frames: u64,
    pub capture_mode: VarispeedMode,
    pub capture_varispeed: CanonicalVarispeed,
    pub monitoring_mode: MonitoringPathMode,
    pub latency_profile: HardwareLatencyProfile,
    pub requested_crossfade_samples: u64,
}

impl RecordedTakeDescriptor {
    pub fn validate(&self) -> Result<(), VarispeedSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(VarispeedSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.captured_host_frames == 0 {
            return Err(VarispeedSpecError::InvalidTakeDuration(self.take_id));
        }
        let roundtrip = self
            .latency_profile
            .total_host_roundtrip_samples(self.monitoring_mode)?;
        if self.host_punch_in_sample < roundtrip {
            return Err(neg_window(
                self.take_id,
                self.host_punch_in_sample,
                roundtrip,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordPlaybackAlignmentPlan {
    pub take_id: u64,
    pub host_roundtrip_latency_samples: u64,
    pub tape_domain_latency_offset_samples: f64,
    pub aligned_timeline_start: FixedPointPosition,
    pub aligned_timeline_span_samples: f64,
    pub playback_resample_ratio: f64,
    pub playback_pitch_delta_cents: f64,
    pub requires_time_stretch_restore: bool,
    pub punch_crossfade_samples: u64,
    pub drift_residual_samples: f64,
    pub verdict: AlignmentVerdict,
}

pub fn compute_record_playback_alignment(
    take: &RecordedTakeDescriptor,
    playback_mode: VarispeedMode,
    playback_varispeed: &CanonicalVarispeed,
) -> Result<RecordPlaybackAlignmentPlan, VarispeedSpecError> {
    take.validate()?;
    let host_roundtrip = take
        .latency_profile
        .total_host_roundtrip_samples(take.monitoring_mode)?;
    let capture_ratio = active_speed_ratio(take.capture_mode, &take.capture_varispeed);
    let playback_ratio = active_speed_ratio(playback_mode, playback_varispeed);
    let tape_latency_offset = (host_roundtrip as f64) * capture_ratio;
    let raw_tape_start = take.tape_punch_in.as_f64();
    if raw_tape_start < tape_latency_offset {
        return Err(neg_window(
            take.take_id,
            take.tape_punch_in.whole,
            tape_latency_offset.ceil() as u64,
        ));
    }
    let aligned_start_f64 = raw_tape_start - tape_latency_offset;
    let aligned_timeline_start = FixedPointPosition::from_f64(aligned_start_f64)?;
    let aligned_timeline_span_samples = (take.captured_host_frames as f64) * capture_ratio;
    let span_floor = aligned_timeline_span_samples.floor() as u64;
    if take.requested_crossfade_samples > span_floor {
        return Err(VarispeedSpecError::InvalidCrossfadeSamples(
            take.requested_crossfade_samples,
            span_floor,
        ));
    }
    let playback_resample_ratio = playback_ratio / capture_ratio;
    let coupled_pitch_delta = 1200.0 * playback_resample_ratio.log2();
    let (playback_pitch_delta_cents, requires_time_stretch_restore) =
        match (take.capture_mode, playback_mode) {
            (VarispeedMode::SpeedOnlyTimeStretch, _) | (_, VarispeedMode::SpeedOnlyTimeStretch) => {
                (0.0, (playback_resample_ratio - 1.0).abs() > 1e-12)
            }
            (VarispeedMode::PitchLockedDetuneOverride, _)
            | (_, VarispeedMode::PitchLockedDetuneOverride) => (0.0, true),
            _ => (coupled_pitch_delta, false),
        };
    let target_host_playback_frames = aligned_timeline_span_samples / playback_ratio;
    let drift_residual_samples =
        (target_host_playback_frames * playback_ratio - aligned_timeline_span_samples).abs();
    let subsample_frac = (aligned_start_f64 - aligned_start_f64.round()).abs();
    let verdict = if drift_residual_samples > 2.0 {
        AlignmentVerdict::OutOfTolerance
    } else if requires_time_stretch_restore || (playback_resample_ratio - 1.0).abs() > 1e-6 {
        AlignmentVerdict::RequiresResampleRender
    } else if subsample_frac <= 1e-6 {
        AlignmentVerdict::ExactAligned
    } else if subsample_frac <= 0.5 {
        AlignmentVerdict::SubSampleCompensated
    } else {
        AlignmentVerdict::OutOfTolerance
    };
    Ok(RecordPlaybackAlignmentPlan {
        take_id: take.take_id,
        host_roundtrip_latency_samples: host_roundtrip,
        tape_domain_latency_offset_samples: tape_latency_offset,
        aligned_timeline_start,
        aligned_timeline_span_samples,
        playback_resample_ratio,
        playback_pitch_delta_cents,
        requires_time_stretch_restore,
        punch_crossfade_samples: take.requested_crossfade_samples,
        drift_residual_samples,
        verdict,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionAlignmentSummary {
    pub total_takes: usize,
    pub exact_aligned_count: usize,
    pub subsample_compensated_count: usize,
    pub resample_render_required_count: usize,
    pub out_of_tolerance_count: usize,
    pub max_drift_residual_samples: f64,
    pub max_abs_pitch_delta_cents: f64,
    pub earliest_timeline_start: Option<FixedPointPosition>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VarispeedSessionLedger {
    takes: BTreeMap<u64, RecordedTakeDescriptor>,
}

impl VarispeedSessionLedger {
    pub fn new() -> Self {
        Self {
            takes: BTreeMap::new(),
        }
    }

    pub fn register_take(
        &mut self,
        take: RecordedTakeDescriptor,
    ) -> Result<(), VarispeedSpecError> {
        take.validate()?;
        if self.takes.contains_key(&take.take_id) {
            return Err(VarispeedSpecError::DuplicateTakeId(take.take_id));
        }
        self.takes.insert(take.take_id, take);
        Ok(())
    }

    pub fn remove_take(
        &mut self,
        take_id: u64,
    ) -> Result<RecordedTakeDescriptor, VarispeedSpecError> {
        self.takes
            .remove(&take_id)
            .ok_or(VarispeedSpecError::TakeNotFound(take_id))
    }

    pub fn get_take(&self, take_id: u64) -> Option<&RecordedTakeDescriptor> {
        self.takes.get(&take_id)
    }

    pub fn take_count(&self) -> usize {
        self.takes.len()
    }

    pub fn summarize_alignment(
        &self,
        playback_mode: VarispeedMode,
        playback_varispeed: &CanonicalVarispeed,
    ) -> Result<SessionAlignmentSummary, VarispeedSpecError> {
        let mut s = SessionAlignmentSummary {
            total_takes: self.takes.len(),
            exact_aligned_count: 0,
            subsample_compensated_count: 0,
            resample_render_required_count: 0,
            out_of_tolerance_count: 0,
            max_drift_residual_samples: 0.0,
            max_abs_pitch_delta_cents: 0.0,
            earliest_timeline_start: None,
        };
        for take in self.takes.values() {
            let plan = compute_record_playback_alignment(take, playback_mode, playback_varispeed)?;
            match plan.verdict {
                AlignmentVerdict::ExactAligned => s.exact_aligned_count += 1,
                AlignmentVerdict::SubSampleCompensated => s.subsample_compensated_count += 1,
                AlignmentVerdict::RequiresResampleRender => s.resample_render_required_count += 1,
                AlignmentVerdict::OutOfTolerance => s.out_of_tolerance_count += 1,
            }
            s.max_drift_residual_samples = s
                .max_drift_residual_samples
                .max(plan.drift_residual_samples);
            s.max_abs_pitch_delta_cents = s
                .max_abs_pitch_delta_cents
                .max(plan.playback_pitch_delta_cents.abs());
            s.earliest_timeline_start = Some(match s.earliest_timeline_start {
                None => plan.aligned_timeline_start,
                Some(cur) => cur.min(plan.aligned_timeline_start),
            });
        }
        Ok(s)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VarispeedComplianceSnapshot {
    pub canonical: CanonicalVarispeed,
    pub mode: VarispeedMode,
    pub effective_bpm: f64,
    pub max_mode_latency_samples: u64,
    pub roundtrip_passed: bool,
    pub aligned_takes: usize,
    pub out_of_tolerance_takes: usize,
}

pub fn evaluate_session_compliance(
    input: VarispeedRepresentation,
    mode: VarispeedMode,
    matrix_config: &ModeMatrixConfig,
    clock_config: &TimebaseClockConfig,
    ledger: &VarispeedSessionLedger,
) -> Result<VarispeedComplianceSnapshot, VarispeedSpecError> {
    clock_config.validate()?;
    let canonical = input.to_canonical()?;
    let roundtrip = audit_lossless_roundtrip(input, ConversionToleranceSpec::strict_default())?;
    let matrix = VarispeedModeMatrix::build(matrix_config)?;
    let summary = ledger.summarize_alignment(mode, &canonical)?;

    Ok(VarispeedComplianceSnapshot {
        canonical,
        mode,
        effective_bpm: clock_config.effective_bpm(&canonical),
        max_mode_latency_samples: matrix.max_latency_for_mode(mode),
        roundtrip_passed: roundtrip.passed,
        aligned_takes: summary
            .total_takes
            .saturating_sub(summary.out_of_tolerance_count),
        out_of_tolerance_takes: summary.out_of_tolerance_count,
    })
}

#[cfg(test)]
mod tests;
