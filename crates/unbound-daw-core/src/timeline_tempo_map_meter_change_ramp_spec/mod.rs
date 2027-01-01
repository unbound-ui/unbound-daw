use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_BPM: f64 = 1.0;
const MAX_BPM: f64 = 999.0;
const MIN_PPQN: u16 = 1;
const MAX_PPQN: u16 = 15360;
const DEFAULT_PPQN: u16 = 960;
const MIN_CURVE_EXPONENT: f64 = 0.1;
const MAX_CURVE_EXPONENT: f64 = 10.0;
const MAX_METER_NUMERATOR: u16 = 64;
const MAX_METER_DENOMINATOR: u16 = 64;
const MAX_SMF_US_PER_QUARTER: u32 = 0x00FF_FFFF;
const MICROSECONDS_PER_MINUTE: f64 = 60_000_000.0;
const SECONDS_PER_MINUTE: f64 = 60.0;
const EPSILON_BPM: f64 = 1e-12;
const EPSILON_TIME: f64 = 1e-12;
const BISECTION_MAX_ITERS: usize = 96;
const QUADRATURE_SUBINTERVALS: usize = 16;

const GAUSS_8_NODES: [f64; 8] = [
    -0.960_289_856_497_536_3,
    -0.796_666_477_413_626_7,
    -0.525_532_409_916_329,
    -0.183_434_642_495_649_8,
    0.183_434_642_495_649_8,
    0.525_532_409_916_329,
    0.796_666_477_413_626_7,
    0.960_289_856_497_536_3,
];

const GAUSS_8_WEIGHTS: [f64; 8] = [
    0.101_228_536_290_376_26,
    0.222_381_034_453_374_47,
    0.313_706_645_877_887_3,
    0.362_683_783_378_362,
    0.362_683_783_378_362,
    0.313_706_645_877_887_3,
    0.222_381_034_453_374_47,
    0.101_228_536_290_376_26,
];

#[derive(Debug, Clone, PartialEq)]
pub enum TempoMapError {
    InvalidPpqn {
        ppqn: u16,
    },
    InvalidBpm {
        bpm: f64,
    },
    InvalidCurveExponent {
        exponent: f64,
    },
    DuplicateTempoNode {
        tick: u64,
    },
    DuplicateMeterNode {
        tick: u64,
    },
    MissingInitialTempoNode,
    MissingInitialMeterNode,
    InvalidMeterNumerator {
        numerator: u16,
    },
    InvalidMeterDenominator {
        denominator: u16,
    },
    IncompatiblePpqnForMeter {
        ppqn: u16,
        denominator: u16,
    },
    InvalidPickupLength {
        pickup_ticks: u64,
        first_bar_ticks: u64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTickValue {
        tick: f64,
    },
    NegativeOrNonFiniteTime {
        seconds: f64,
    },
    InvalidBarBeatPosition {
        bar: u32,
        beat: u16,
        sub_tick: u64,
    },
    InvalidSmfTempoValue {
        microseconds_per_quarter: u32,
    },
    InvalidSmfMetaHeader {
        length: usize,
    },
    InvalidTimeRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidScaleFactor {
        factor: f64,
    },
    NumericConvergenceFailed {
        target_seconds: f64,
    },
}

impl fmt::Display for TempoMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpqn { ppqn } => write!(
                f,
                "每四分音符刻度数无效：{}，合法范围为 {} 至 {}",
                ppqn, MIN_PPQN, MAX_PPQN
            ),
            Self::InvalidBpm { bpm } => write!(
                f,
                "速度值无效：{}，必须为有限数值且位于 {:.1} 至 {:.1} 之间",
                bpm, MIN_BPM, MAX_BPM
            ),
            Self::InvalidCurveExponent { exponent } => write!(
                f,
                "变速斜坡幂指数无效：{}，必须为有限正数且位于 {:.1} 至 {:.1} 之间",
                exponent, MIN_CURVE_EXPONENT, MAX_CURVE_EXPONENT
            ),
            Self::DuplicateTempoNode { tick } => {
                write!(f, "刻度 {} 处存在重复的速度节点冲突", tick)
            }
            Self::DuplicateMeterNode { tick } => {
                write!(f, "刻度 {} 处存在重复的拍号节点冲突", tick)
            }
            Self::MissingInitialTempoNode => {
                write!(f, "速度时间表缺少刻度 0 处的初始速度节点")
            }
            Self::MissingInitialMeterNode => {
                write!(f, "拍号时间表缺少刻度 0 处的初始拍号节点")
            }
            Self::InvalidMeterNumerator { numerator } => write!(
                f,
                "拍号分子无效：{}，必须位于 1 至 {} 之间",
                numerator, MAX_METER_NUMERATOR
            ),
            Self::InvalidMeterDenominator { denominator } => write!(
                f,
                "拍号分母无效：{}，必须为 2 的幂次且位于 1 至 {} 之间",
                denominator, MAX_METER_DENOMINATOR
            ),
            Self::IncompatiblePpqnForMeter { ppqn, denominator } => write!(
                f,
                "每四分音符刻度数 {} 无法整除拍号分母 {} 对应的拍长",
                ppqn, denominator
            ),
            Self::InvalidPickupLength {
                pickup_ticks,
                first_bar_ticks,
            } => write!(
                f,
                "不完全小节长度无效：{} 刻度，必须大于 0 且小于首个完整小节长度 {}",
                pickup_ticks, first_bar_ticks
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效或不受支持：{} 赫兹", sample_rate_hz)
            }
            Self::InvalidTickValue { tick } => {
                write!(f, "刻度值无效：{}，必须为非负有限数值", tick)
            }
            Self::NegativeOrNonFiniteTime { seconds } => {
                write!(f, "物理时间无效：{} 秒，必须为非负有限数值", seconds)
            }
            Self::InvalidBarBeatPosition {
                bar,
                beat,
                sub_tick,
            } => write!(
                f,
                "小节拍子位置无效：第 {} 小节第 {} 拍附加 {} 刻度",
                bar, beat, sub_tick
            ),
            Self::InvalidSmfTempoValue {
                microseconds_per_quarter,
            } => write!(
                f,
                "标准音乐文件速度微秒值越界：{}，必须位于 1 至 {} 之间",
                microseconds_per_quarter, MAX_SMF_US_PER_QUARTER
            ),
            Self::InvalidSmfMetaHeader { length } => write!(
                f,
                "标准音乐文件速度元事件头或字节长度无效：收到 {} 字节，期望 6 字节且前缀为 0xFF 0x51 0x03",
                length
            ),
            Self::InvalidTimeRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "变速编辑区间无效：起始刻度 {} 必须严格小于结束刻度 {}",
                start_tick, end_tick
            ),
            Self::InvalidScaleFactor { factor } => {
                write!(f, "变速缩放比例无效：{}，必须为有限正数", factor)
            }
            Self::NumericConvergenceFailed { target_seconds } => {
                write!(f, "目标物理时间 {} 秒的数值反解未能收敛", target_seconds)
            }
        }
    }
}

impl Error for TempoMapError {}

pub fn min_bpm_limit() -> f64 {
    MIN_BPM
}

pub fn max_bpm_limit() -> f64 {
    MAX_BPM
}

pub fn default_ppqn() -> u16 {
    DEFAULT_PPQN
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StandardSampleRate {
    Hz44100,
    Hz48000,
    Hz96000,
    Hz192000,
}

impl StandardSampleRate {
    pub fn as_hz(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz96000 => 96_000,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn from_hz(sample_rate_hz: u32) -> Result<Self, TempoMapError> {
        match sample_rate_hz {
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            96_000 => Ok(Self::Hz96000),
            192_000 => Ok(Self::Hz192000),
            _ => Err(TempoMapError::InvalidSampleRate { sample_rate_hz }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleRoundingMode {
    Floor,
    Round,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempoTransitionCurve {
    Step,
    Linear,
    Power { exponent: f64 },
    Exponential,
}

impl TempoTransitionCurve {
    pub fn validate(self) -> Result<(), TempoMapError> {
        match self {
            Self::Step | Self::Linear | Self::Exponential => Ok(()),
            Self::Power { exponent } => {
                if !exponent.is_finite()
                    || !(MIN_CURVE_EXPONENT..=MAX_CURVE_EXPONENT).contains(&exponent)
                {
                    return Err(TempoMapError::InvalidCurveExponent { exponent });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoNode {
    pub tick: u64,
    pub bpm: f64,
    pub curve: TempoTransitionCurve,
}

impl TempoNode {
    pub fn new(tick: u64, bpm: f64, curve: TempoTransitionCurve) -> Result<Self, TempoMapError> {
        validate_bpm(bpm)?;
        curve.validate()?;
        Ok(Self { tick, bpm, curve })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatCountingMode {
    DenominatorUnit,
    CompoundDotted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl MeterSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, TempoMapError> {
        if numerator == 0 || numerator > MAX_METER_NUMERATOR {
            return Err(TempoMapError::InvalidMeterNumerator { numerator });
        }
        if denominator == 0 || denominator > MAX_METER_DENOMINATOR || !denominator.is_power_of_two()
        {
            return Err(TempoMapError::InvalidMeterDenominator { denominator });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn is_compound(self) -> bool {
        (self.denominator == 8 || self.denominator == 16)
            && self.numerator >= 6
            && self.numerator.is_multiple_of(3)
    }

    pub fn unit_ticks(self, ppqn: u16) -> Result<u64, TempoMapError> {
        validate_ppqn(ppqn)?;
        let whole_ticks = u64::from(ppqn) * 4;
        let denom = u64::from(self.denominator);
        if !whole_ticks.is_multiple_of(denom) {
            return Err(TempoMapError::IncompatiblePpqnForMeter {
                ppqn,
                denominator: self.denominator,
            });
        }
        Ok(whole_ticks / denom)
    }

    pub fn bar_ticks(self, ppqn: u16) -> Result<u64, TempoMapError> {
        let unit = self.unit_ticks(ppqn)?;
        Ok(unit * u64::from(self.numerator))
    }

    pub fn beat_ticks_for_mode(
        self,
        ppqn: u16,
        mode: BeatCountingMode,
    ) -> Result<u64, TempoMapError> {
        let unit = self.unit_ticks(ppqn)?;
        match mode {
            BeatCountingMode::DenominatorUnit => Ok(unit),
            BeatCountingMode::CompoundDotted => {
                if self.is_compound() {
                    Ok(unit * 3)
                } else {
                    Ok(unit)
                }
            }
        }
    }

    pub fn beats_per_bar_for_mode(self, mode: BeatCountingMode) -> u16 {
        match mode {
            BeatCountingMode::DenominatorUnit => self.numerator,
            BeatCountingMode::CompoundDotted => {
                if self.is_compound() {
                    self.numerator / 3
                } else {
                    self.numerator
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterNode {
    pub tick: u64,
    pub signature: MeterSignature,
}

impl MeterNode {
    pub fn new(tick: u64, numerator: u16, denominator: u16) -> Result<Self, TempoMapError> {
        let signature = MeterSignature::new(numerator, denominator)?;
        Ok(Self { tick, signature })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarBeatPosition {
    pub bar: u32,
    pub beat: u16,
    pub sub_tick: u64,
    pub is_pickup: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmfTempoMeta {
    pub microseconds_per_quarter: u32,
}

impl SmfTempoMeta {
    pub fn from_microseconds(microseconds_per_quarter: u32) -> Result<Self, TempoMapError> {
        if microseconds_per_quarter == 0 || microseconds_per_quarter > MAX_SMF_US_PER_QUARTER {
            return Err(TempoMapError::InvalidSmfTempoValue {
                microseconds_per_quarter,
            });
        }
        Ok(Self {
            microseconds_per_quarter,
        })
    }

    pub fn from_bpm(bpm: f64) -> Result<Self, TempoMapError> {
        validate_bpm(bpm)?;
        let raw = (MICROSECONDS_PER_MINUTE / bpm).round();
        if !raw.is_finite() || raw < 1.0 || raw > f64::from(MAX_SMF_US_PER_QUARTER) {
            return Err(TempoMapError::InvalidSmfTempoValue {
                microseconds_per_quarter: 0,
            });
        }
        Self::from_microseconds(raw as u32)
    }

    pub fn to_bpm(self) -> f64 {
        MICROSECONDS_PER_MINUTE / f64::from(self.microseconds_per_quarter)
    }

    pub fn encode_payload(self) -> [u8; 3] {
        [
            ((self.microseconds_per_quarter >> 16) & 0xFF) as u8,
            ((self.microseconds_per_quarter >> 8) & 0xFF) as u8,
            (self.microseconds_per_quarter & 0xFF) as u8,
        ]
    }

    pub fn decode_payload(bytes: [u8; 3]) -> Result<Self, TempoMapError> {
        let value = (u32::from(bytes[0]) << 16) | (u32::from(bytes[1]) << 8) | u32::from(bytes[2]);
        Self::from_microseconds(value)
    }

    pub fn encode_meta_event(self) -> [u8; 6] {
        let payload = self.encode_payload();
        [0xFF, 0x51, 0x03, payload[0], payload[1], payload[2]]
    }

    pub fn decode_meta_event(bytes: &[u8]) -> Result<Self, TempoMapError> {
        if bytes.len() != 6 || bytes[0] != 0xFF || bytes[1] != 0x51 || bytes[2] != 0x03 {
            return Err(TempoMapError::InvalidSmfMetaHeader {
                length: bytes.len(),
            });
        }
        Self::decode_payload([bytes[3], bytes[4], bytes[5]])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimebaseLockMode {
    LockMusicalTicks,
    LockPhysicalSeconds,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineEventAnchor {
    pub id: u64,
    pub tick: f64,
    pub duration_ticks: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemappedEvent {
    pub id: u64,
    pub old_tick: f64,
    pub new_tick: f64,
    pub old_seconds: f64,
    pub new_seconds: f64,
    pub old_duration_ticks: f64,
    pub new_duration_ticks: f64,
    pub old_duration_seconds: f64,
    pub new_duration_seconds: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct TempoSegment {
    start_tick: u64,
    end_tick: Option<u64>,
    start_bpm: f64,
    end_bpm: f64,
    curve: TempoTransitionCurve,
    start_seconds: f64,
    end_seconds: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MeterSpan {
    start_tick: u64,
    end_tick: Option<u64>,
    start_bar: u32,
    signature: MeterSignature,
    is_pickup_span: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMap {
    ppqn: u16,
    pickup_ticks: Option<u64>,
    tempo_nodes: BTreeMap<u64, TempoNode>,
    meter_nodes: BTreeMap<u64, MeterSignature>,
    segments: Vec<TempoSegment>,
    meter_spans: Vec<MeterSpan>,
}

impl TempoMap {
    pub fn new(
        ppqn: u16,
        tempo_nodes: Vec<TempoNode>,
        meter_nodes: Vec<MeterNode>,
        pickup_ticks: Option<u64>,
    ) -> Result<Self, TempoMapError> {
        validate_ppqn(ppqn)?;

        let mut tempo_map = BTreeMap::new();
        for node in tempo_nodes {
            validate_bpm(node.bpm)?;
            node.curve.validate()?;
            if tempo_map.insert(node.tick, node).is_some() {
                return Err(TempoMapError::DuplicateTempoNode { tick: node.tick });
            }
        }
        if !tempo_map.contains_key(&0) {
            return Err(TempoMapError::MissingInitialTempoNode);
        }

        let mut meter_map = BTreeMap::new();
        for node in meter_nodes {
            let sig = MeterSignature::new(node.signature.numerator, node.signature.denominator)?;
            let _ = sig.unit_ticks(ppqn)?;
            if meter_map.insert(node.tick, sig).is_some() {
                return Err(TempoMapError::DuplicateMeterNode { tick: node.tick });
            }
        }
        let first_meter = match meter_map.get(&0) {
            Some(sig) => *sig,
            None => return Err(TempoMapError::MissingInitialMeterNode),
        };

        if let Some(pickup) = pickup_ticks {
            let first_bar = first_meter.bar_ticks(ppqn)?;
            if pickup == 0 || pickup >= first_bar {
                return Err(TempoMapError::InvalidPickupLength {
                    pickup_ticks: pickup,
                    first_bar_ticks: first_bar,
                });
            }
        }

        let segments = build_tempo_segments(ppqn, &tempo_map);
        let meter_spans = build_meter_spans(ppqn, &meter_map, pickup_ticks)?;

        Ok(Self {
            ppqn,
            pickup_ticks,
            tempo_nodes: tempo_map,
            meter_nodes: meter_map,
            segments,
            meter_spans,
        })
    }

    pub fn constant(
        ppqn: u16,
        bpm: f64,
        numerator: u16,
        denominator: u16,
    ) -> Result<Self, TempoMapError> {
        let tempo = TempoNode::new(0, bpm, TempoTransitionCurve::Step)?;
        let meter = MeterNode::new(0, numerator, denominator)?;
        Self::new(ppqn, vec![tempo], vec![meter], None)
    }

    pub fn ppqn(&self) -> u16 {
        self.ppqn
    }

    pub fn pickup_ticks(&self) -> Option<u64> {
        self.pickup_ticks
    }

    pub fn tempo_nodes(&self) -> Vec<TempoNode> {
        self.tempo_nodes.values().copied().collect()
    }

    pub fn meter_nodes(&self) -> Vec<MeterNode> {
        self.meter_nodes
            .iter()
            .map(|(tick, signature)| MeterNode {
                tick: *tick,
                signature: *signature,
            })
            .collect()
    }

    pub fn tempo_change_ticks(&self) -> BTreeSet<u64> {
        self.tempo_nodes.keys().copied().collect()
    }

    pub fn meter_change_ticks(&self) -> BTreeSet<u64> {
        self.meter_nodes.keys().copied().collect()
    }

    pub fn bpm_at_tick(&self, tick: f64) -> Result<f64, TempoMapError> {
        validate_tick_f64(tick)?;
        let seg = self.find_segment_by_tick(tick);
        Ok(evaluate_segment_bpm(seg, tick))
    }

    pub fn bpm_at_seconds(&self, seconds: f64) -> Result<f64, TempoMapError> {
        let tick = self.seconds_to_tick(seconds)?;
        self.bpm_at_tick(tick)
    }

    pub fn tick_to_seconds(&self, tick: f64) -> Result<f64, TempoMapError> {
        validate_tick_f64(tick)?;
        let seg = self.find_segment_by_tick(tick);
        let local_dt = tick - seg.start_tick as f64;
        if local_dt <= 0.0 {
            return Ok(seg.start_seconds);
        }
        match seg.end_tick {
            None => {
                let delta_sec =
                    (SECONDS_PER_MINUTE * local_dt) / (f64::from(self.ppqn) * seg.start_bpm);
                Ok(seg.start_seconds + delta_sec)
            }
            Some(end_tick) => {
                let span_ticks = (end_tick - seg.start_tick) as f64;
                let u = (local_dt / span_ticks).clamp(0.0, 1.0);
                let delta_sec = integrate_segment_seconds(
                    self.ppqn,
                    span_ticks,
                    seg.start_bpm,
                    seg.end_bpm,
                    seg.curve,
                    u,
                );
                Ok(seg.start_seconds + delta_sec)
            }
        }
    }

    pub fn seconds_to_tick(&self, seconds: f64) -> Result<f64, TempoMapError> {
        validate_seconds(seconds)?;
        if seconds == 0.0 {
            return Ok(0.0);
        }
        let seg = self.find_segment_by_seconds(seconds);
        let target_delta = seconds - seg.start_seconds;
        if target_delta <= 0.0 {
            return Ok(seg.start_tick as f64);
        }
        match seg.end_tick {
            None => {
                let delta_ticks =
                    (target_delta * f64::from(self.ppqn) * seg.start_bpm) / SECONDS_PER_MINUTE;
                Ok(seg.start_tick as f64 + delta_ticks)
            }
            Some(end_tick) => {
                let span_ticks = (end_tick - seg.start_tick) as f64;
                let u = invert_segment_u(
                    self.ppqn,
                    span_ticks,
                    seg.start_bpm,
                    seg.end_bpm,
                    seg.curve,
                    target_delta,
                    seconds,
                )?;
                Ok(seg.start_tick as f64 + u * span_ticks)
            }
        }
    }

    pub fn seconds_to_samples(
        &self,
        seconds: f64,
        sample_rate_hz: u32,
        rounding: SampleRoundingMode,
    ) -> Result<u64, TempoMapError> {
        validate_seconds(seconds)?;
        validate_sample_rate(sample_rate_hz)?;
        let exact = seconds * f64::from(sample_rate_hz);
        let rounded = match rounding {
            SampleRoundingMode::Floor => exact.floor(),
            SampleRoundingMode::Round => exact.round(),
            SampleRoundingMode::Ceil => exact.ceil(),
        };
        Ok(rounded.max(0.0) as u64)
    }

    pub fn samples_to_seconds(
        &self,
        samples: u64,
        sample_rate_hz: u32,
    ) -> Result<f64, TempoMapError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(samples as f64 / f64::from(sample_rate_hz))
    }

    pub fn tick_to_samples(
        &self,
        tick: f64,
        sample_rate_hz: u32,
        rounding: SampleRoundingMode,
    ) -> Result<u64, TempoMapError> {
        let seconds = self.tick_to_seconds(tick)?;
        self.seconds_to_samples(seconds, sample_rate_hz, rounding)
    }

    pub fn samples_to_tick(&self, samples: u64, sample_rate_hz: u32) -> Result<f64, TempoMapError> {
        let seconds = self.samples_to_seconds(samples, sample_rate_hz)?;
        self.seconds_to_tick(seconds)
    }

    pub fn tick_to_samples_standard(
        &self,
        tick: f64,
        rate: StandardSampleRate,
        rounding: SampleRoundingMode,
    ) -> Result<u64, TempoMapError> {
        self.tick_to_samples(tick, rate.as_hz(), rounding)
    }

    pub fn samples_to_tick_standard(
        &self,
        samples: u64,
        rate: StandardSampleRate,
    ) -> Result<f64, TempoMapError> {
        self.samples_to_tick(samples, rate.as_hz())
    }

    pub fn meter_at_tick(&self, tick: u64) -> MeterSignature {
        let span = self.find_meter_span_by_tick(tick);
        span.signature
    }

    pub fn tick_to_bar_beat(
        &self,
        tick: u64,
        mode: BeatCountingMode,
    ) -> Result<BarBeatPosition, TempoMapError> {
        let span = self.find_meter_span_by_tick(tick);
        let beat_ticks = span.signature.beat_ticks_for_mode(self.ppqn, mode)?;
        let bar_ticks = span.signature.bar_ticks(self.ppqn)?;
        let offset = tick - span.start_tick;
        if span.is_pickup_span {
            let beat = (offset / beat_ticks) as u16 + 1;
            let sub_tick = offset % beat_ticks;
            return Ok(BarBeatPosition {
                bar: 0,
                beat,
                sub_tick,
                is_pickup: true,
            });
        }
        let bar_offset = (offset / bar_ticks) as u32;
        let in_bar_ticks = offset % bar_ticks;
        let beat = (in_bar_ticks / beat_ticks) as u16 + 1;
        let sub_tick = in_bar_ticks % beat_ticks;
        Ok(BarBeatPosition {
            bar: span.start_bar + bar_offset,
            beat,
            sub_tick,
            is_pickup: false,
        })
    }

    pub fn bar_beat_to_tick(
        &self,
        pos: BarBeatPosition,
        mode: BeatCountingMode,
    ) -> Result<u64, TempoMapError> {
        if pos.beat == 0 {
            return Err(TempoMapError::InvalidBarBeatPosition {
                bar: pos.bar,
                beat: pos.beat,
                sub_tick: pos.sub_tick,
            });
        }
        if pos.bar == 0 {
            let Some(pickup_len) = self.pickup_ticks else {
                return Err(TempoMapError::InvalidBarBeatPosition {
                    bar: pos.bar,
                    beat: pos.beat,
                    sub_tick: pos.sub_tick,
                });
            };
            let span = self.meter_spans[0];
            let beat_ticks = span.signature.beat_ticks_for_mode(self.ppqn, mode)?;
            if pos.sub_tick >= beat_ticks {
                return Err(TempoMapError::InvalidBarBeatPosition {
                    bar: pos.bar,
                    beat: pos.beat,
                    sub_tick: pos.sub_tick,
                });
            }
            let tick = u64::from(pos.beat - 1) * beat_ticks + pos.sub_tick;
            if tick >= pickup_len {
                return Err(TempoMapError::InvalidBarBeatPosition {
                    bar: pos.bar,
                    beat: pos.beat,
                    sub_tick: pos.sub_tick,
                });
            }
            return Ok(tick);
        }

        let span =
            self.find_meter_span_by_bar(pos.bar)
                .ok_or(TempoMapError::InvalidBarBeatPosition {
                    bar: pos.bar,
                    beat: pos.beat,
                    sub_tick: pos.sub_tick,
                })?;

        let beat_ticks = span.signature.beat_ticks_for_mode(self.ppqn, mode)?;
        let beats_per_bar = span.signature.beats_per_bar_for_mode(mode);
        if pos.beat > beats_per_bar || pos.sub_tick >= beat_ticks {
            return Err(TempoMapError::InvalidBarBeatPosition {
                bar: pos.bar,
                beat: pos.beat,
                sub_tick: pos.sub_tick,
            });
        }
        let bar_ticks = span.signature.bar_ticks(self.ppqn)?;
        let bar_delta = u64::from(pos.bar - span.start_bar);
        let tick = span.start_tick
            + bar_delta * bar_ticks
            + u64::from(pos.beat - 1) * beat_ticks
            + pos.sub_tick;

        if let Some(end_tick) = span.end_tick
            && tick >= end_tick
        {
            return Err(TempoMapError::InvalidBarBeatPosition {
                bar: pos.bar,
                beat: pos.beat,
                sub_tick: pos.sub_tick,
            });
        }
        Ok(tick)
    }

    pub fn scale_all_tempo_by_factor(&self, factor: f64) -> Result<Self, TempoMapError> {
        validate_scale_factor(factor)?;
        let mut new_nodes = Vec::with_capacity(self.tempo_nodes.len());
        for node in self.tempo_nodes.values() {
            let scaled_bpm = node.bpm * factor;
            validate_bpm(scaled_bpm)?;
            new_nodes.push(TempoNode {
                tick: node.tick,
                bpm: scaled_bpm,
                curve: node.curve,
            });
        }
        Self::new(self.ppqn, new_nodes, self.meter_nodes(), self.pickup_ticks)
    }

    pub fn scale_range_tempo_by_factor(
        &self,
        start_tick: u64,
        end_tick: u64,
        factor: f64,
    ) -> Result<Self, TempoMapError> {
        if start_tick >= end_tick {
            return Err(TempoMapError::InvalidTimeRange {
                start_tick,
                end_tick,
            });
        }
        validate_scale_factor(factor)?;

        let mut working = self.tempo_nodes.clone();

        if !working.contains_key(&start_tick) {
            let bpm_at_start = self.bpm_at_tick(start_tick as f64)?;
            let curve_at_start = self.find_segment_by_tick(start_tick as f64).curve;
            working.insert(
                start_tick,
                TempoNode {
                    tick: start_tick,
                    bpm: bpm_at_start,
                    curve: curve_at_start,
                },
            );
        }

        if !working.contains_key(&end_tick) {
            let bpm_at_end = self.bpm_at_tick(end_tick as f64)?;
            let curve_at_end = self.find_segment_by_tick(end_tick as f64).curve;
            working.insert(
                end_tick,
                TempoNode {
                    tick: end_tick,
                    bpm: bpm_at_end,
                    curve: curve_at_end,
                },
            );
        }

        let mut new_nodes = Vec::with_capacity(working.len());
        for (tick, node) in working {
            let bpm = if tick >= start_tick && tick < end_tick {
                let scaled = node.bpm * factor;
                validate_bpm(scaled)?;
                scaled
            } else {
                node.bpm
            };
            new_nodes.push(TempoNode {
                tick,
                bpm,
                curve: node.curve,
            });
        }

        Self::new(self.ppqn, new_nodes, self.meter_nodes(), self.pickup_ticks)
    }

    pub fn remap_events(
        &self,
        target: &Self,
        events: &[TimelineEventAnchor],
        mode: TimebaseLockMode,
    ) -> Result<Vec<RemappedEvent>, TempoMapError> {
        let mut results = Vec::with_capacity(events.len());
        for ev in events {
            validate_tick_f64(ev.tick)?;
            validate_tick_f64(ev.duration_ticks)?;
            let old_end_tick = ev.tick + ev.duration_ticks;
            let old_seconds = self.tick_to_seconds(ev.tick)?;
            let old_end_seconds = self.tick_to_seconds(old_end_tick)?;
            let old_duration_seconds = (old_end_seconds - old_seconds).max(0.0);

            match mode {
                TimebaseLockMode::LockMusicalTicks => {
                    let new_seconds = target.tick_to_seconds(ev.tick)?;
                    let new_end_seconds = target.tick_to_seconds(old_end_tick)?;
                    let new_duration_seconds = (new_end_seconds - new_seconds).max(0.0);
                    results.push(RemappedEvent {
                        id: ev.id,
                        old_tick: ev.tick,
                        new_tick: ev.tick,
                        old_seconds,
                        new_seconds,
                        old_duration_ticks: ev.duration_ticks,
                        new_duration_ticks: ev.duration_ticks,
                        old_duration_seconds,
                        new_duration_seconds,
                    });
                }
                TimebaseLockMode::LockPhysicalSeconds => {
                    let new_tick = target.seconds_to_tick(old_seconds)?;
                    let new_end_tick = target.seconds_to_tick(old_end_seconds)?;
                    let new_duration_ticks = (new_end_tick - new_tick).max(0.0);
                    results.push(RemappedEvent {
                        id: ev.id,
                        old_tick: ev.tick,
                        new_tick,
                        old_seconds,
                        new_seconds: old_seconds,
                        old_duration_ticks: ev.duration_ticks,
                        new_duration_ticks,
                        old_duration_seconds,
                        new_duration_seconds: old_duration_seconds,
                    });
                }
            }
        }
        Ok(results)
    }

    fn find_segment_by_tick(&self, tick: f64) -> &TempoSegment {
        let idx = self
            .segments
            .partition_point(|seg| (seg.start_tick as f64) <= tick);
        if idx == 0 {
            &self.segments[0]
        } else {
            &self.segments[idx - 1]
        }
    }

    fn find_segment_by_seconds(&self, seconds: f64) -> &TempoSegment {
        let idx = self
            .segments
            .partition_point(|seg| seg.start_seconds <= seconds);
        if idx == 0 {
            &self.segments[0]
        } else {
            &self.segments[idx - 1]
        }
    }

    fn find_meter_span_by_tick(&self, tick: u64) -> MeterSpan {
        let idx = self
            .meter_spans
            .partition_point(|span| span.start_tick <= tick);
        if idx == 0 {
            self.meter_spans[0]
        } else {
            self.meter_spans[idx - 1]
        }
    }

    fn find_meter_span_by_bar(&self, bar: u32) -> Option<MeterSpan> {
        let mut chosen = None;
        for span in &self.meter_spans {
            if span.is_pickup_span {
                continue;
            }
            if span.start_bar <= bar {
                chosen = Some(*span);
            } else {
                break;
            }
        }
        chosen
    }
}

fn validate_ppqn(ppqn: u16) -> Result<(), TempoMapError> {
    if !(MIN_PPQN..=MAX_PPQN).contains(&ppqn) {
        return Err(TempoMapError::InvalidPpqn { ppqn });
    }
    Ok(())
}

fn validate_bpm(bpm: f64) -> Result<(), TempoMapError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(TempoMapError::InvalidBpm { bpm });
    }
    Ok(())
}

fn validate_tick_f64(tick: f64) -> Result<(), TempoMapError> {
    if !tick.is_finite() || tick < 0.0 {
        return Err(TempoMapError::InvalidTickValue { tick });
    }
    Ok(())
}

fn validate_seconds(seconds: f64) -> Result<(), TempoMapError> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(TempoMapError::NegativeOrNonFiniteTime { seconds });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), TempoMapError> {
    if sample_rate_hz == 0 {
        return Err(TempoMapError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_scale_factor(factor: f64) -> Result<(), TempoMapError> {
    if !factor.is_finite() || factor <= 0.0 {
        return Err(TempoMapError::InvalidScaleFactor { factor });
    }
    Ok(())
}

fn build_tempo_segments(ppqn: u16, tempo_nodes: &BTreeMap<u64, TempoNode>) -> Vec<TempoSegment> {
    let nodes: Vec<TempoNode> = tempo_nodes.values().copied().collect();
    let mut segments = Vec::with_capacity(nodes.len());
    let mut current_seconds = 0.0;

    for idx in 0..nodes.len() {
        let current = nodes[idx];
        if idx + 1 < nodes.len() {
            let next = nodes[idx + 1];
            let span_ticks = (next.tick - current.tick) as f64;
            let duration = integrate_segment_seconds(
                ppqn,
                span_ticks,
                current.bpm,
                next.bpm,
                current.curve,
                1.0,
            );
            let end_seconds = current_seconds + duration;
            segments.push(TempoSegment {
                start_tick: current.tick,
                end_tick: Some(next.tick),
                start_bpm: current.bpm,
                end_bpm: next.bpm,
                curve: current.curve,
                start_seconds: current_seconds,
                end_seconds: Some(end_seconds),
            });
            current_seconds = end_seconds;
        } else {
            segments.push(TempoSegment {
                start_tick: current.tick,
                end_tick: None,
                start_bpm: current.bpm,
                end_bpm: current.bpm,
                curve: TempoTransitionCurve::Step,
                start_seconds: current_seconds,
                end_seconds: None,
            });
        }
    }

    segments
}

fn build_meter_spans(
    ppqn: u16,
    meter_nodes: &BTreeMap<u64, MeterSignature>,
    pickup_ticks: Option<u64>,
) -> Result<Vec<MeterSpan>, TempoMapError> {
    let mut spans = Vec::new();
    let entries: Vec<(u64, MeterSignature)> = meter_nodes.iter().map(|(k, v)| (*k, *v)).collect();

    if let Some(pickup) = pickup_ticks {
        let first_sig = entries[0].1;
        spans.push(MeterSpan {
            start_tick: 0,
            end_tick: Some(pickup),
            start_bar: 0,
            signature: first_sig,
            is_pickup_span: true,
        });
    }

    let mut current_bar: u32 = 1;
    let first_regular_tick = pickup_ticks.unwrap_or(0);

    let mut normalized: Vec<(u64, MeterSignature)> = Vec::new();
    for (tick, sig) in entries {
        if tick == 0 {
            normalized.push((first_regular_tick, sig));
        } else if tick <= first_regular_tick {
            if let Some(last) = normalized.last_mut() {
                *last = (first_regular_tick, sig);
            }
        } else {
            normalized.push((tick, sig));
        }
    }

    for idx in 0..normalized.len() {
        let (start_tick, sig) = normalized[idx];
        let end_tick = if idx + 1 < normalized.len() {
            Some(normalized[idx + 1].0)
        } else {
            None
        };
        spans.push(MeterSpan {
            start_tick,
            end_tick,
            start_bar: current_bar,
            signature: sig,
            is_pickup_span: false,
        });
        if let Some(end) = end_tick {
            let span_len = end - start_tick;
            let bar_len = sig.bar_ticks(ppqn)?;
            let bars_elapsed = span_len.div_ceil(bar_len) as u32;
            current_bar = current_bar.saturating_add(bars_elapsed.max(1));
        }
    }

    Ok(spans)
}

fn evaluate_curve_bpm(start_bpm: f64, end_bpm: f64, curve: TempoTransitionCurve, u: f64) -> f64 {
    let clamped = u.clamp(0.0, 1.0);
    match curve {
        TempoTransitionCurve::Step => start_bpm,
        TempoTransitionCurve::Linear => start_bpm + (end_bpm - start_bpm) * clamped,
        TempoTransitionCurve::Power { exponent } => {
            start_bpm + (end_bpm - start_bpm) * clamped.powf(exponent)
        }
        TempoTransitionCurve::Exponential => {
            if (end_bpm - start_bpm).abs() <= EPSILON_BPM {
                start_bpm
            } else {
                start_bpm * (end_bpm / start_bpm).powf(clamped)
            }
        }
    }
}

fn evaluate_segment_bpm(seg: &TempoSegment, tick: f64) -> f64 {
    match seg.end_tick {
        None => seg.start_bpm,
        Some(end_tick) => {
            let span = (end_tick - seg.start_tick) as f64;
            if span <= 0.0 {
                return seg.start_bpm;
            }
            let u = ((tick - seg.start_tick as f64) / span).clamp(0.0, 1.0);
            evaluate_curve_bpm(seg.start_bpm, seg.end_bpm, seg.curve, u)
        }
    }
}

fn integrate_segment_seconds(
    ppqn: u16,
    span_ticks: f64,
    start_bpm: f64,
    end_bpm: f64,
    curve: TempoTransitionCurve,
    u: f64,
) -> f64 {
    let clamped_u = u.clamp(0.0, 1.0);
    if clamped_u <= 0.0 || span_ticks <= 0.0 {
        return 0.0;
    }
    let scale = (SECONDS_PER_MINUTE * span_ticks) / f64::from(ppqn);

    match curve {
        TempoTransitionCurve::Step => scale * (clamped_u / start_bpm),
        TempoTransitionCurve::Linear => {
            let diff = end_bpm - start_bpm;
            if diff.abs() <= EPSILON_BPM {
                scale * (clamped_u / start_bpm)
            } else {
                let current_bpm = start_bpm + diff * clamped_u;
                scale * ((current_bpm / start_bpm).ln() / diff)
            }
        }
        TempoTransitionCurve::Exponential => {
            let diff = end_bpm - start_bpm;
            if diff.abs() <= EPSILON_BPM {
                scale * (clamped_u / start_bpm)
            } else {
                let k = (end_bpm / start_bpm).ln();
                let integral = -((-k * clamped_u).exp_m1()) / (start_bpm * k);
                scale * integral
            }
        }
        TempoTransitionCurve::Power { exponent } => {
            let diff = end_bpm - start_bpm;
            if diff.abs() <= EPSILON_BPM {
                return scale * (clamped_u / start_bpm);
            }
            if (exponent - 1.0).abs() <= EPSILON_BPM {
                let current_bpm = start_bpm + diff * clamped_u;
                return scale * ((current_bpm / start_bpm).ln() / diff);
            }
            let integral = integrate_power_reciprocal(start_bpm, diff, exponent, clamped_u);
            scale * integral
        }
    }
}

fn integrate_power_reciprocal(start_bpm: f64, diff: f64, exponent: f64, upper_u: f64) -> f64 {
    let step = upper_u / QUADRATURE_SUBINTERVALS as f64;
    let mut sum = 0.0;
    for sub in 0..QUADRATURE_SUBINTERVALS {
        let a = sub as f64 * step;
        let b = a + step;
        let mid = 0.5 * (a + b);
        let half = 0.5 * (b - a);
        let mut local = 0.0;
        for idx in 0..GAUSS_8_NODES.len() {
            let t = mid + half * GAUSS_8_NODES[idx];
            let bpm = start_bpm + diff * t.powf(exponent);
            local += GAUSS_8_WEIGHTS[idx] / bpm;
        }
        sum += half * local;
    }
    sum
}

fn invert_segment_u(
    ppqn: u16,
    span_ticks: f64,
    start_bpm: f64,
    end_bpm: f64,
    curve: TempoTransitionCurve,
    target_delta_sec: f64,
    target_abs_sec: f64,
) -> Result<f64, TempoMapError> {
    if target_delta_sec <= 0.0 {
        return Ok(0.0);
    }
    let scale = (SECONDS_PER_MINUTE * span_ticks) / f64::from(ppqn);
    let total_sec = integrate_segment_seconds(ppqn, span_ticks, start_bpm, end_bpm, curve, 1.0);
    if target_delta_sec >= total_sec - EPSILON_TIME {
        return Ok(1.0);
    }

    match curve {
        TempoTransitionCurve::Step => Ok((target_delta_sec * start_bpm / scale).clamp(0.0, 1.0)),
        TempoTransitionCurve::Linear => {
            let diff = end_bpm - start_bpm;
            if diff.abs() <= EPSILON_BPM {
                Ok((target_delta_sec * start_bpm / scale).clamp(0.0, 1.0))
            } else {
                let alpha = (target_delta_sec * diff) / scale;
                let u = (start_bpm * alpha.exp_m1()) / diff;
                Ok(u.clamp(0.0, 1.0))
            }
        }
        TempoTransitionCurve::Exponential => {
            let diff = end_bpm - start_bpm;
            if diff.abs() <= EPSILON_BPM {
                Ok((target_delta_sec * start_bpm / scale).clamp(0.0, 1.0))
            } else {
                let k = (end_bpm / start_bpm).ln();
                let beta = (target_delta_sec * start_bpm * k) / scale;
                if beta >= 1.0 {
                    return Ok(1.0);
                }
                let u = -((-beta).ln_1p()) / k;
                Ok(u.clamp(0.0, 1.0))
            }
        }
        TempoTransitionCurve::Power { .. } => {
            let mut lo = 0.0_f64;
            let mut hi = 1.0_f64;
            for _ in 0..BISECTION_MAX_ITERS {
                let mid = 0.5 * (lo + hi);
                let val =
                    integrate_segment_seconds(ppqn, span_ticks, start_bpm, end_bpm, curve, mid);
                if (val - target_delta_sec).abs() <= EPSILON_TIME {
                    return Ok(mid);
                }
                if val < target_delta_sec {
                    lo = mid;
                } else {
                    hi = mid;
                }
                if (hi - lo) <= 1e-15 {
                    return Ok(0.5 * (lo + hi));
                }
            }
            let mid = 0.5 * (lo + hi);
            let final_val =
                integrate_segment_seconds(ppqn, span_ticks, start_bpm, end_bpm, curve, mid);
            if (final_val - target_delta_sec).abs() <= 1e-9 {
                Ok(mid)
            } else {
                Err(TempoMapError::NumericConvergenceFailed {
                    target_seconds: target_abs_sec,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests;
