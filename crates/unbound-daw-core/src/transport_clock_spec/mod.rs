use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const PPQ: u64 = 960;
pub const PPQ_F64: f64 = 960.0;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MIN_BPM: f64 = 20.0;
pub const MAX_BPM: f64 = 999.0;
pub const MAX_NUMERATOR: u16 = 64;
pub const MAX_COUNT_IN_BARS: u32 = 16;

const BPM_EPSILON: f64 = 1e-12;
const TIME_EPSILON: f64 = 1e-9;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransportClockError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidBpm {
        value_bits: u64,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    EmptyTempoMap,
    EmptyTimeSignatureMap,
    NonMonotonicTick {
        previous: u64,
        current: u64,
    },
    NonMonotonicBar {
        previous: u64,
        current: u64,
    },
    MissingInitialAnchor,
    InvalidLoopRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidBlockFrames,
    InvalidSubdivision {
        value: u16,
    },
    InvalidCountInBars {
        bars: u32,
    },
    InvalidBeatIndex {
        beat: u16,
        numerator: u16,
    },
    InvalidTickInBeat {
        tick_in_beat: u64,
        ticks_per_beat: u64,
    },
    InvalidStateTransition {
        from: &'static str,
        to: &'static str,
    },
    NumericOverflow,
}

impl fmt::Display for TransportClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率超出合法范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）：{value}"
                )
            }
            Self::InvalidBpm { value_bits } => {
                let value = f64::from_bits(*value_bits);
                write!(
                    f,
                    "速度 BPM 非法或超出范围（{MIN_BPM}..={MAX_BPM}）：{value}"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号非法：{numerator}/{denominator}")
            }
            Self::EmptyTempoMap => write!(f, "变速曲线不能为空"),
            Self::EmptyTimeSignatureMap => write!(f, "拍号表不能为空"),
            Self::NonMonotonicTick { previous, current } => {
                write!(
                    f,
                    "变速点 Tick 必须严格递增：前一点 {previous}，当前点 {current}"
                )
            }
            Self::NonMonotonicBar { previous, current } => {
                write!(
                    f,
                    "拍号变更小节号必须严格递增：前一点 {previous}，当前点 {current}"
                )
            }
            Self::MissingInitialAnchor => write!(f, "时间映射必须包含起始位置 0 的锚点"),
            Self::InvalidLoopRange {
                start_tick,
                end_tick,
            } => {
                write!(f, "循环区间非法：起点 {start_tick} 必须小于终点 {end_tick}")
            }
            Self::InvalidBlockFrames => write!(f, "音频块帧数必须大于 0"),
            Self::InvalidSubdivision { value } => {
                write!(f, "节拍细分份数非法（需大于 0）：{value}")
            }
            Self::InvalidCountInBars { bars } => {
                write!(
                    f,
                    "预备拍小节数超出合法范围（0..={MAX_COUNT_IN_BARS}）：{bars}"
                )
            }
            Self::InvalidBeatIndex { beat, numerator } => {
                write!(f, "拍索引超出拍号分子范围：索引 {beat}，分子 {numerator}")
            }
            Self::InvalidTickInBeat {
                tick_in_beat,
                ticks_per_beat,
            } => {
                write!(
                    f,
                    "拍内 Tick 超出当前拍长：值 {tick_in_beat}，拍长 {ticks_per_beat}"
                )
            }
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法传输状态转换：不能从“{from}”切换到“{to}”")
            }
            Self::NumericOverflow => write!(f, "时间换算发生数值溢出"),
        }
    }
}

impl Error for TransportClockError {}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<u32, TransportClockError> {
    if (MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        Ok(sample_rate_hz)
    } else {
        Err(TransportClockError::InvalidSampleRate {
            value: sample_rate_hz,
        })
    }
}

fn validate_bpm(bpm: f64) -> Result<f64, TransportClockError> {
    if bpm.is_finite() && (MIN_BPM..=MAX_BPM).contains(&bpm) {
        Ok(bpm)
    } else {
        Err(TransportClockError::InvalidBpm {
            value_bits: bpm.to_bits(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempoCurveMode {
    Step,
    Linear,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoPoint {
    pub tick: u64,
    pub bpm: f64,
    pub mode: TempoCurveMode,
}

impl TempoPoint {
    pub fn step(tick: u64, bpm: f64) -> Self {
        Self {
            tick,
            bpm,
            mode: TempoCurveMode::Step,
        }
    }

    pub fn linear(tick: u64, bpm: f64) -> Self {
        Self {
            tick,
            bpm,
            mode: TempoCurveMode::Linear,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TempoSegment {
    start_tick: u64,
    end_tick: Option<u64>,
    start_bpm: f64,
    end_bpm: f64,
    start_seconds: f64,
    end_seconds: Option<f64>,
}

impl TempoSegment {
    fn is_constant(&self) -> bool {
        (self.end_bpm - self.start_bpm).abs() < BPM_EPSILON || self.end_tick.is_none()
    }

    fn length_ticks(&self) -> f64 {
        match self.end_tick {
            Some(end) => end.saturating_sub(self.start_tick) as f64,
            None => 0.0,
        }
    }

    fn bpm_at_delta(&self, delta_ticks: f64) -> f64 {
        if self.is_constant() {
            return self.start_bpm;
        }
        let len = self.length_ticks();
        if len <= 0.0 {
            return self.start_bpm;
        }
        let ratio = (delta_ticks / len).clamp(0.0, 1.0);
        self.start_bpm + (self.end_bpm - self.start_bpm) * ratio
    }

    fn delta_ticks_to_seconds(&self, delta_ticks: f64) -> f64 {
        let clamped = delta_ticks.max(0.0);
        if clamped == 0.0 {
            return 0.0;
        }
        if self.is_constant() {
            return clamped * 60.0 / (PPQ_F64 * self.start_bpm);
        }
        let len = self.length_ticks();
        let slope = (self.end_bpm - self.start_bpm) / len;
        let x = clamped.min(len);
        let ratio = (slope * x) / self.start_bpm;
        (60.0 / (PPQ_F64 * slope)) * ratio.ln_1p()
    }

    fn delta_seconds_to_ticks(&self, delta_seconds: f64) -> f64 {
        let clamped = delta_seconds.max(0.0);
        if clamped == 0.0 {
            return 0.0;
        }
        if self.is_constant() {
            return clamped * PPQ_F64 * self.start_bpm / 60.0;
        }
        let len = self.length_ticks();
        let slope = (self.end_bpm - self.start_bpm) / len;
        let u = clamped * PPQ_F64 * slope / 60.0;
        let ticks = self.start_bpm * u.exp_m1() / slope;
        ticks.clamp(0.0, len)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoMap {
    segments: Vec<TempoSegment>,
}

impl TempoMap {
    pub fn constant(bpm: f64) -> Result<Self, TransportClockError> {
        Self::new(vec![TempoPoint::step(0, bpm)])
    }

    pub fn new(points: Vec<TempoPoint>) -> Result<Self, TransportClockError> {
        if points.is_empty() {
            return Err(TransportClockError::EmptyTempoMap);
        }
        if points[0].tick != 0 {
            return Err(TransportClockError::MissingInitialAnchor);
        }
        for pair in points.windows(2) {
            if pair[1].tick <= pair[0].tick {
                return Err(TransportClockError::NonMonotonicTick {
                    previous: pair[0].tick,
                    current: pair[1].tick,
                });
            }
        }
        for pt in &points {
            validate_bpm(pt.bpm)?;
        }

        let mut segments = Vec::with_capacity(points.len());
        let mut cumulative_seconds = 0.0;

        for idx in 0..points.len() {
            let curr = points[idx];
            let next = points.get(idx + 1).copied();
            let (end_tick, end_bpm) = match next {
                Some(n) => {
                    let target_bpm = match curr.mode {
                        TempoCurveMode::Step => curr.bpm,
                        TempoCurveMode::Linear => n.bpm,
                    };
                    (Some(n.tick), target_bpm)
                }
                None => (None, curr.bpm),
            };
            let mut seg = TempoSegment {
                start_tick: curr.tick,
                end_tick,
                start_bpm: curr.bpm,
                end_bpm,
                start_seconds: cumulative_seconds,
                end_seconds: None,
            };
            if let Some(end) = end_tick {
                let dur = seg.delta_ticks_to_seconds(end.saturating_sub(curr.tick) as f64);
                cumulative_seconds += dur;
                seg.end_seconds = Some(cumulative_seconds);
            }
            segments.push(seg);
        }

        Ok(Self { segments })
    }

    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    fn segment_index_for_tick(&self, tick: f64) -> usize {
        let mut lo = 0usize;
        let mut hi = self.segments.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if (self.segments[mid].start_tick as f64) <= tick {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    fn segment_index_for_seconds(&self, seconds: f64) -> usize {
        let mut lo = 0usize;
        let mut hi = self.segments.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.segments[mid].start_seconds <= seconds {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    pub fn bpm_at_tick(&self, tick: f64) -> f64 {
        let clamped = tick.max(0.0);
        let seg = self.segments[self.segment_index_for_tick(clamped)];
        seg.bpm_at_delta(clamped - seg.start_tick as f64)
    }

    pub fn ticks_to_seconds(&self, tick: f64) -> f64 {
        let clamped = tick.max(0.0);
        let seg = self.segments[self.segment_index_for_tick(clamped)];
        seg.start_seconds + seg.delta_ticks_to_seconds(clamped - seg.start_tick as f64)
    }

    pub fn seconds_to_ticks(&self, seconds: f64) -> f64 {
        let clamped = seconds.max(0.0);
        let seg = self.segments[self.segment_index_for_seconds(clamped)];
        seg.start_tick as f64 + seg.delta_seconds_to_ticks(clamped - seg.start_seconds)
    }

    pub fn ticks_to_samples_f64(&self, tick: f64, sample_rate_hz: u32) -> f64 {
        self.ticks_to_seconds(tick) * sample_rate_hz as f64
    }

    pub fn ticks_to_sample_round(&self, tick: f64, sample_rate_hz: u32) -> u64 {
        let samples = self.ticks_to_samples_f64(tick, sample_rate_hz);
        if samples <= 0.0 || !samples.is_finite() {
            0
        } else {
            samples.round() as u64
        }
    }

    pub fn samples_to_ticks(&self, samples: f64, sample_rate_hz: u32) -> f64 {
        if samples <= 0.0 || sample_rate_hz == 0 {
            return 0.0;
        }
        self.seconds_to_ticks(samples / sample_rate_hz as f64)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, TransportClockError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > MAX_NUMERATOR || !valid_denom {
            return Err(TransportClockError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn ticks_per_beat(self) -> u64 {
        PPQ * 4 / self.denominator as u64
    }

    pub fn ticks_per_bar(self) -> u64 {
        self.ticks_per_beat() * self.numerator as u64
    }

    pub fn is_compound(self) -> bool {
        self.denominator == 8 && self.numerator >= 6 && self.numerator.is_multiple_of(3)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSignaturePoint {
    pub bar: u64,
    pub signature: TimeSignature,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TimeSignatureSegment {
    start_bar: u64,
    start_tick: u64,
    end_bar: Option<u64>,
    end_tick: Option<u64>,
    signature: TimeSignature,
    ticks_per_beat: u64,
    ticks_per_bar: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MusicalPosition {
    pub bar: u64,
    pub beat: u16,
    pub tick_in_beat: u64,
    pub total_tick: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeSignatureMap {
    segments: Vec<TimeSignatureSegment>,
}

impl TimeSignatureMap {
    pub fn constant(signature: TimeSignature) -> Result<Self, TransportClockError> {
        Self::new(vec![TimeSignaturePoint { bar: 0, signature }])
    }

    pub fn new(points: Vec<TimeSignaturePoint>) -> Result<Self, TransportClockError> {
        if points.is_empty() {
            return Err(TransportClockError::EmptyTimeSignatureMap);
        }
        if points[0].bar != 0 {
            return Err(TransportClockError::MissingInitialAnchor);
        }
        for pair in points.windows(2) {
            if pair[1].bar <= pair[0].bar {
                return Err(TransportClockError::NonMonotonicBar {
                    previous: pair[0].bar,
                    current: pair[1].bar,
                });
            }
        }

        let mut segments = Vec::with_capacity(points.len());
        let mut current_tick = 0u64;

        for idx in 0..points.len() {
            let curr = points[idx];
            let sig = TimeSignature::new(curr.signature.numerator, curr.signature.denominator)?;
            let ticks_per_beat = sig.ticks_per_beat();
            let ticks_per_bar = sig.ticks_per_bar();
            let next = points.get(idx + 1).copied();
            let (end_bar, end_tick) = match next {
                Some(n) => {
                    let bars = n.bar.saturating_sub(curr.bar);
                    let span = bars
                        .checked_mul(ticks_per_bar)
                        .ok_or(TransportClockError::NumericOverflow)?;
                    let next_tick = current_tick
                        .checked_add(span)
                        .ok_or(TransportClockError::NumericOverflow)?;
                    (Some(n.bar), Some(next_tick))
                }
                None => (None, None),
            };
            segments.push(TimeSignatureSegment {
                start_bar: curr.bar,
                start_tick: current_tick,
                end_bar,
                end_tick,
                signature: sig,
                ticks_per_beat,
                ticks_per_bar,
            });
            if let Some(nt) = end_tick {
                current_tick = nt;
            }
        }

        Ok(Self { segments })
    }

    fn segment_index_for_tick(&self, tick: u64) -> usize {
        let mut lo = 0usize;
        let mut hi = self.segments.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.segments[mid].start_tick <= tick {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    fn segment_index_for_bar(&self, bar: u64) -> usize {
        let mut lo = 0usize;
        let mut hi = self.segments.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.segments[mid].start_bar <= bar {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    pub fn signature_at_tick(&self, tick: u64) -> TimeSignature {
        self.segments[self.segment_index_for_tick(tick)].signature
    }

    pub fn tick_to_position(&self, tick: u64) -> MusicalPosition {
        let seg = self.segments[self.segment_index_for_tick(tick)];
        let rel = tick.saturating_sub(seg.start_tick);
        let bar_offset = rel / seg.ticks_per_bar;
        let in_bar = rel % seg.ticks_per_bar;
        let beat = (in_bar / seg.ticks_per_beat) as u16;
        let tick_in_beat = in_bar % seg.ticks_per_beat;
        MusicalPosition {
            bar: seg.start_bar + bar_offset,
            beat,
            tick_in_beat,
            total_tick: tick,
        }
    }

    pub fn position_to_tick(
        &self,
        bar: u64,
        beat: u16,
        tick_in_beat: u64,
    ) -> Result<u64, TransportClockError> {
        let seg = self.segments[self.segment_index_for_bar(bar)];
        if beat >= seg.signature.numerator {
            return Err(TransportClockError::InvalidBeatIndex {
                beat,
                numerator: seg.signature.numerator,
            });
        }
        if tick_in_beat >= seg.ticks_per_beat {
            return Err(TransportClockError::InvalidTickInBeat {
                tick_in_beat,
                ticks_per_beat: seg.ticks_per_beat,
            });
        }
        let bars = bar.saturating_sub(seg.start_bar);
        let bar_ticks = bars
            .checked_mul(seg.ticks_per_bar)
            .ok_or(TransportClockError::NumericOverflow)?;
        let beat_ticks = (beat as u64)
            .checked_mul(seg.ticks_per_beat)
            .ok_or(TransportClockError::NumericOverflow)?;
        seg.start_tick
            .checked_add(bar_ticks)
            .and_then(|v| v.checked_add(beat_ticks))
            .and_then(|v| v.checked_add(tick_in_beat))
            .ok_or(TransportClockError::NumericOverflow)
    }

    pub fn align_to_bar_floor(&self, tick: u64) -> u64 {
        let seg = self.segments[self.segment_index_for_tick(tick)];
        let rel = tick.saturating_sub(seg.start_tick);
        let bar_offset = rel / seg.ticks_per_bar;
        seg.start_tick + bar_offset * seg.ticks_per_bar
    }

    pub fn align_to_bar_ceil(&self, tick: u64) -> u64 {
        let seg = self.segments[self.segment_index_for_tick(tick)];
        let rel = tick.saturating_sub(seg.start_tick);
        let rem = rel % seg.ticks_per_bar;
        if rem == 0 {
            return tick;
        }
        let next_tick = seg.start_tick + (rel / seg.ticks_per_bar + 1) * seg.ticks_per_bar;
        match seg.end_tick {
            Some(end) if next_tick > end => end,
            _ => next_tick,
        }
    }

    pub fn align_to_beat_floor(&self, tick: u64) -> u64 {
        let seg = self.segments[self.segment_index_for_tick(tick)];
        let rel = tick.saturating_sub(seg.start_tick);
        let beat_offset = rel / seg.ticks_per_beat;
        seg.start_tick + beat_offset * seg.ticks_per_beat
    }

    pub fn align_to_beat_ceil(&self, tick: u64) -> u64 {
        let seg = self.segments[self.segment_index_for_tick(tick)];
        let rel = tick.saturating_sub(seg.start_tick);
        let rem = rel % seg.ticks_per_beat;
        if rem == 0 {
            return tick;
        }
        let next_tick = seg.start_tick + (rel / seg.ticks_per_beat + 1) * seg.ticks_per_beat;
        match seg.end_tick {
            Some(end) if next_tick > end => end,
            _ => next_tick,
        }
    }

    pub fn bar_boundary_ticks(&self, start_tick: u64, end_tick: u64) -> Vec<u64> {
        let mut out = Vec::new();
        if end_tick <= start_tick {
            return out;
        }
        let mut cur = self.align_to_bar_ceil(start_tick);
        while cur < end_tick {
            out.push(cur);
            let seg = self.segments[self.segment_index_for_tick(cur)];
            let next = cur.saturating_add(seg.ticks_per_bar);
            cur = match seg.end_tick {
                Some(end) if next > end => end,
                _ => next,
            };
            if let Some(last) = out.last()
                && cur <= *last
            {
                break;
            }
        }
        out
    }

    pub fn segment_end_bar_for_tick(&self, tick: u64) -> Option<u64> {
        self.segments[self.segment_index_for_tick(tick)].end_bar
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeatAccent {
    Downbeat,
    SecondaryAccent,
    WeakBeat,
    Subdivision,
}

pub fn classify_beat_accent(
    signature: TimeSignature,
    beat_index: u16,
    subdivision_index: u16,
    accent_secondary: bool,
) -> BeatAccent {
    if subdivision_index > 0 {
        return BeatAccent::Subdivision;
    }
    if beat_index == 0 {
        return BeatAccent::Downbeat;
    }
    if accent_secondary {
        if signature.is_compound() && beat_index.is_multiple_of(3) {
            return BeatAccent::SecondaryAccent;
        }
        if signature.denominator == 4 && signature.numerator == 4 && beat_index == 2 {
            return BeatAccent::SecondaryAccent;
        }
        if signature.denominator == 4 && signature.numerator == 6 && beat_index == 3 {
            return BeatAccent::SecondaryAccent;
        }
        if signature.denominator == 2 && signature.numerator == 4 && beat_index == 2 {
            return BeatAccent::SecondaryAccent;
        }
    }
    BeatAccent::WeakBeat
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoopRegion {
    pub enabled: bool,
    pub start_tick: u64,
    pub end_tick: u64,
}

impl LoopRegion {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            start_tick: 0,
            end_tick: 0,
        }
    }

    pub fn new(enabled: bool, start_tick: u64, end_tick: u64) -> Result<Self, TransportClockError> {
        if enabled && end_tick <= start_tick {
            return Err(TransportClockError::InvalidLoopRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            enabled,
            start_tick,
            end_tick,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetronomeConfig {
    pub enabled: bool,
    pub subdivisions_per_beat: u16,
    pub accent_secondary: bool,
    pub count_in_bars: u32,
}

impl MetronomeConfig {
    pub fn new(
        enabled: bool,
        subdivisions_per_beat: u16,
        accent_secondary: bool,
        count_in_bars: u32,
    ) -> Result<Self, TransportClockError> {
        if subdivisions_per_beat == 0 {
            return Err(TransportClockError::InvalidSubdivision {
                value: subdivisions_per_beat,
            });
        }
        if count_in_bars > MAX_COUNT_IN_BARS {
            return Err(TransportClockError::InvalidCountInBars {
                bars: count_in_bars,
            });
        }
        Ok(Self {
            enabled,
            subdivisions_per_beat,
            accent_secondary,
            count_in_bars,
        })
    }

    pub fn default_enabled() -> Self {
        Self {
            enabled: true,
            subdivisions_per_beat: 1,
            accent_secondary: true,
            count_in_bars: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportState {
    Stopped,
    CountIn,
    Playing,
    Recording,
    Paused,
}

impl TransportState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::CountIn => "预备拍",
            Self::Playing => "播放中",
            Self::Recording => "录音中",
            Self::Paused => "已暂停",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransportSpan {
    pub frame_offset: u64,
    pub frame_count: u64,
    pub start_tick: f64,
    pub end_tick: f64,
    pub start_sample: f64,
    pub end_sample: f64,
    pub is_count_in: bool,
    pub wrapped_before: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetronomeEvent {
    pub frame_offset: u64,
    pub global_sample: u64,
    pub tick: u64,
    pub bar: u64,
    pub beat: u16,
    pub subdivision: u16,
    pub accent: BeatAccent,
    pub is_count_in: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlockOutput {
    pub spans: Vec<TransportSpan>,
    pub events: Vec<MetronomeEvent>,
    pub total_rendered_frames: u64,
    pub loop_wrap_count: u64,
}

#[derive(Clone, Copy, Debug)]
struct ActiveCountIn {
    target_state: TransportState,
    signature: TimeSignature,
    bpm: f64,
    start_bar: u64,
    total_bars: u32,
    samples_per_beat: f64,
    total_frames: u64,
    elapsed_frames: u64,
    next_step_index: u64,
}

#[derive(Clone, Debug)]
pub struct TransportClock {
    sample_rate_hz: u32,
    tempo_map: TempoMap,
    time_sig_map: TimeSignatureMap,
    loop_region: LoopRegion,
    metronome: MetronomeConfig,
    state: TransportState,
    anchor_sample: f64,
    elapsed_play_samples: u64,
    total_rendered_frames: u64,
    loop_wrap_count: u64,
    count_in: Option<ActiveCountIn>,
}

impl TransportClock {
    pub fn new(
        sample_rate_hz: u32,
        tempo_map: TempoMap,
        time_sig_map: TimeSignatureMap,
        loop_region: LoopRegion,
        metronome: MetronomeConfig,
    ) -> Result<Self, TransportClockError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        if loop_region.enabled && loop_region.end_tick <= loop_region.start_tick {
            return Err(TransportClockError::InvalidLoopRange {
                start_tick: loop_region.start_tick,
                end_tick: loop_region.end_tick,
            });
        }
        if metronome.subdivisions_per_beat == 0 {
            return Err(TransportClockError::InvalidSubdivision {
                value: metronome.subdivisions_per_beat,
            });
        }
        if metronome.count_in_bars > MAX_COUNT_IN_BARS {
            return Err(TransportClockError::InvalidCountInBars {
                bars: metronome.count_in_bars,
            });
        }
        Ok(Self {
            sample_rate_hz: sr,
            tempo_map,
            time_sig_map,
            loop_region,
            metronome,
            state: TransportState::Stopped,
            anchor_sample: 0.0,
            elapsed_play_samples: 0,
            total_rendered_frames: 0,
            loop_wrap_count: 0,
            count_in: None,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn state(&self) -> TransportState {
        self.state
    }

    pub fn tempo_map(&self) -> &TempoMap {
        &self.tempo_map
    }

    pub fn time_sig_map(&self) -> &TimeSignatureMap {
        &self.time_sig_map
    }

    pub fn loop_region(&self) -> LoopRegion {
        self.loop_region
    }

    pub fn metronome_config(&self) -> MetronomeConfig {
        self.metronome
    }

    pub fn total_rendered_frames(&self) -> u64 {
        self.total_rendered_frames
    }

    pub fn loop_wrap_count(&self) -> u64 {
        self.loop_wrap_count
    }

    pub fn count_in_bpm(&self) -> Option<f64> {
        self.count_in.map(|ci| ci.bpm)
    }

    pub fn set_loop_region(&mut self, region: LoopRegion) -> Result<(), TransportClockError> {
        if region.enabled && region.end_tick <= region.start_tick {
            return Err(TransportClockError::InvalidLoopRange {
                start_tick: region.start_tick,
                end_tick: region.end_tick,
            });
        }
        let current = self.current_sample_f64();
        self.loop_region = region;
        self.anchor_sample = current;
        self.elapsed_play_samples = 0;
        Ok(())
    }

    pub fn set_metronome_config(
        &mut self,
        config: MetronomeConfig,
    ) -> Result<(), TransportClockError> {
        if config.subdivisions_per_beat == 0 {
            return Err(TransportClockError::InvalidSubdivision {
                value: config.subdivisions_per_beat,
            });
        }
        if config.count_in_bars > MAX_COUNT_IN_BARS {
            return Err(TransportClockError::InvalidCountInBars {
                bars: config.count_in_bars,
            });
        }
        self.metronome = config;
        Ok(())
    }

    pub fn locate_tick(&mut self, tick: u64) {
        self.anchor_sample = self
            .tempo_map
            .ticks_to_samples_f64(tick as f64, self.sample_rate_hz);
        self.elapsed_play_samples = 0;
        self.count_in = None;
        if self.state == TransportState::CountIn {
            self.state = TransportState::Stopped;
        }
    }

    pub fn current_sample_f64(&self) -> f64 {
        let raw = self.anchor_sample + self.elapsed_play_samples as f64;
        if !self.loop_region.enabled {
            return raw;
        }
        let loop_start = self
            .tempo_map
            .ticks_to_samples_f64(self.loop_region.start_tick as f64, self.sample_rate_hz);
        let loop_end = self
            .tempo_map
            .ticks_to_samples_f64(self.loop_region.end_tick as f64, self.sample_rate_hz);
        let loop_len = loop_end - loop_start;
        if loop_len <= TIME_EPSILON || raw < loop_end - TIME_EPSILON {
            return raw;
        }
        let wrapped = (raw - loop_start) / loop_len;
        let wraps = (wrapped + TIME_EPSILON / loop_len).floor();
        raw - wraps * loop_len
    }

    pub fn current_tick_f64(&self) -> f64 {
        self.tempo_map
            .samples_to_ticks(self.current_sample_f64(), self.sample_rate_hz)
    }

    pub fn current_musical_position(&self) -> MusicalPosition {
        let tick = self.current_tick_f64().round().max(0.0) as u64;
        self.time_sig_map.tick_to_position(tick)
    }

    fn begin_count_in(&mut self, target_state: TransportState) {
        let start_tick = self.current_tick_f64().round().max(0.0) as u64;
        let sig = self.time_sig_map.signature_at_tick(start_tick);
        let bpm = self.tempo_map.bpm_at_tick(start_tick as f64);
        let beat_seconds = (60.0 / bpm) * (4.0 / sig.denominator as f64);
        let samples_per_beat = beat_seconds * self.sample_rate_hz as f64;
        let total_beats = sig.numerator as u64 * self.metronome.count_in_bars as u64;
        let total_frames = (total_beats as f64 * samples_per_beat).round().max(1.0) as u64;
        self.count_in = Some(ActiveCountIn {
            target_state,
            signature: sig,
            bpm,
            start_bar: self.time_sig_map.tick_to_position(start_tick).bar,
            total_bars: self.metronome.count_in_bars,
            samples_per_beat,
            total_frames,
            elapsed_frames: 0,
            next_step_index: 0,
        });
        self.state = TransportState::CountIn;
    }

    pub fn start_play(&mut self) -> Result<(), TransportClockError> {
        match self.state {
            TransportState::Stopped => {
                if self.metronome.count_in_bars > 0 {
                    self.begin_count_in(TransportState::Playing);
                } else {
                    self.state = TransportState::Playing;
                }
                Ok(())
            }
            TransportState::Paused => {
                self.state = TransportState::Playing;
                Ok(())
            }
            TransportState::Playing => Ok(()),
            other => Err(TransportClockError::InvalidStateTransition {
                from: other.label_zh(),
                to: TransportState::Playing.label_zh(),
            }),
        }
    }

    pub fn start_record(&mut self) -> Result<(), TransportClockError> {
        match self.state {
            TransportState::Stopped => {
                if self.metronome.count_in_bars > 0 {
                    self.begin_count_in(TransportState::Recording);
                } else {
                    self.state = TransportState::Recording;
                }
                Ok(())
            }
            TransportState::Paused => {
                self.state = TransportState::Recording;
                Ok(())
            }
            TransportState::Recording => Ok(()),
            other => Err(TransportClockError::InvalidStateTransition {
                from: other.label_zh(),
                to: TransportState::Recording.label_zh(),
            }),
        }
    }

    pub fn pause(&mut self) -> Result<(), TransportClockError> {
        match self.state {
            TransportState::Playing | TransportState::Recording | TransportState::CountIn => {
                self.count_in = None;
                self.state = TransportState::Paused;
                Ok(())
            }
            TransportState::Paused => Ok(()),
            other => Err(TransportClockError::InvalidStateTransition {
                from: other.label_zh(),
                to: TransportState::Paused.label_zh(),
            }),
        }
    }

    pub fn stop(&mut self) {
        self.count_in = None;
        self.state = TransportState::Stopped;
    }

    pub fn stop_and_rewind(&mut self, tick: u64) {
        self.stop();
        self.locate_tick(tick);
    }

    fn schedule_count_in_events(
        &mut self,
        frames: u64,
        block_offset: u64,
        events: &mut Vec<MetronomeEvent>,
    ) -> Option<(u64, TransportState)> {
        let mut ci = self.count_in?;
        let remaining = ci.total_frames.saturating_sub(ci.elapsed_frames);
        let consume = frames.min(remaining);
        let start_frame = ci.elapsed_frames;
        let end_frame = start_frame + consume;

        if self.metronome.enabled {
            let subs = self.metronome.subdivisions_per_beat as u64;
            let step_samples = ci.samples_per_beat / subs as f64;
            let total_steps = ci.signature.numerator as u64 * ci.total_bars as u64 * subs;
            while ci.next_step_index < total_steps {
                let step_frame = (ci.next_step_index as f64 * step_samples).round() as u64;
                if step_frame >= end_frame {
                    break;
                }
                if step_frame >= start_frame {
                    let beat_global = ci.next_step_index / subs;
                    let sub_idx = (ci.next_step_index % subs) as u16;
                    let bar_offset = beat_global / ci.signature.numerator as u64;
                    let beat_in_bar = (beat_global % ci.signature.numerator as u64) as u16;
                    let local_offset = step_frame - start_frame;
                    let accent = classify_beat_accent(
                        ci.signature,
                        beat_in_bar,
                        sub_idx,
                        self.metronome.accent_secondary,
                    );
                    let tick_per_sub = ci.signature.ticks_per_beat() / subs;
                    let rel_tick = ci.next_step_index * tick_per_sub;
                    events.push(MetronomeEvent {
                        frame_offset: block_offset + local_offset,
                        global_sample: self.total_rendered_frames + block_offset + local_offset,
                        tick: rel_tick,
                        bar: ci.start_bar.saturating_add(bar_offset),
                        beat: beat_in_bar,
                        subdivision: sub_idx,
                        accent,
                        is_count_in: true,
                    });
                }
                ci.next_step_index += 1;
            }
        }

        ci.elapsed_frames = end_frame;
        if ci.elapsed_frames >= ci.total_frames {
            let target = ci.target_state;
            self.count_in = None;
            self.state = target;
            Some((consume, target))
        } else {
            self.count_in = Some(ci);
            None
        }
    }

    fn schedule_timeline_events(&self, span: TransportSpan, events: &mut Vec<MetronomeEvent>) {
        if !self.metronome.enabled || span.frame_count == 0 {
            return;
        }
        let subs = self.metronome.subdivisions_per_beat as u64;
        let span_start_tick = span.start_tick;
        let span_end_tick = span.end_tick;
        if span_end_tick <= span_start_tick {
            return;
        }

        let start_tick_floor = span_start_tick.floor().max(0.0) as u64;
        let end_tick_ceil = span_end_tick.ceil().max(0.0) as u64;

        let mut seg_idx = self.time_sig_map.segment_index_for_tick(start_tick_floor);
        while seg_idx < self.time_sig_map.segments.len() {
            let seg = self.time_sig_map.segments[seg_idx];
            if seg.start_tick > end_tick_ceil {
                break;
            }
            let seg_limit = seg.end_tick.unwrap_or(end_tick_ceil.saturating_add(1));
            let win_start = start_tick_floor.max(seg.start_tick);
            let win_end = end_tick_ceil.min(seg_limit);

            let sub_ticks = seg.ticks_per_beat as f64 / subs as f64;
            let first_sub_idx = if win_start <= seg.start_tick {
                0u64
            } else {
                let rel = (win_start - seg.start_tick) as f64;
                (rel / sub_ticks).floor().max(0.0) as u64
            };

            let mut sub_global = first_sub_idx;
            loop {
                let ev_tick_f = seg.start_tick as f64 + sub_global as f64 * sub_ticks;
                if ev_tick_f >= seg_limit as f64 || ev_tick_f >= span_end_tick + TIME_EPSILON {
                    break;
                }
                let ev_sample = self
                    .tempo_map
                    .ticks_to_samples_f64(ev_tick_f, self.sample_rate_hz);
                let in_wrap_entry = span.wrapped_before
                    && self.loop_region.enabled
                    && (ev_tick_f - self.loop_region.start_tick as f64).abs() < TIME_EPSILON;
                if in_wrap_entry
                    || (ev_sample >= span.start_sample - TIME_EPSILON
                        && ev_sample < span.end_sample - TIME_EPSILON)
                {
                    let rel_frame = if in_wrap_entry {
                        0
                    } else {
                        (ev_sample - span.start_sample).round().max(0.0) as u64
                    };
                    if rel_frame < span.frame_count {
                        let ev_tick_u = ev_tick_f.round() as u64;
                        let pos = self.time_sig_map.tick_to_position(ev_tick_u);
                        let sub_idx = (sub_global % subs) as u16;
                        let accent = classify_beat_accent(
                            seg.signature,
                            pos.beat,
                            sub_idx,
                            self.metronome.accent_secondary,
                        );
                        events.push(MetronomeEvent {
                            frame_offset: span.frame_offset + rel_frame,
                            global_sample: self.total_rendered_frames
                                + span.frame_offset
                                + rel_frame,
                            tick: ev_tick_u,
                            bar: pos.bar,
                            beat: pos.beat,
                            subdivision: sub_idx,
                            accent,
                            is_count_in: false,
                        });
                    }
                }
                if win_end == win_start && ev_tick_f > span_end_tick {
                    break;
                }
                sub_global += 1;
            }
            seg_idx += 1;
        }
    }

    pub fn advance(&mut self, block_frames: u64) -> Result<BlockOutput, TransportClockError> {
        if block_frames == 0 {
            return Err(TransportClockError::InvalidBlockFrames);
        }

        let mut spans = Vec::new();
        let mut events = Vec::new();

        if matches!(self.state, TransportState::Stopped | TransportState::Paused) {
            return Ok(BlockOutput {
                spans,
                events,
                total_rendered_frames: self.total_rendered_frames,
                loop_wrap_count: self.loop_wrap_count,
            });
        }

        let mut offset = 0u64;
        let mut remaining = block_frames;

        if self.state == TransportState::CountIn {
            let before = remaining;
            let ci_done = self.schedule_count_in_events(remaining, offset, &mut events);
            let consumed = match ci_done {
                Some((c, _)) => c,
                None => before,
            };
            spans.push(TransportSpan {
                frame_offset: offset,
                frame_count: consumed,
                start_tick: 0.0,
                end_tick: 0.0,
                start_sample: 0.0,
                end_sample: consumed as f64,
                is_count_in: true,
                wrapped_before: false,
            });
            offset += consumed;
            remaining -= consumed;
        }

        if remaining > 0
            && matches!(
                self.state,
                TransportState::Playing | TransportState::Recording
            )
        {
            let loop_bounds = if self.loop_region.enabled {
                let ls = self
                    .tempo_map
                    .ticks_to_samples_f64(self.loop_region.start_tick as f64, self.sample_rate_hz);
                let le = self
                    .tempo_map
                    .ticks_to_samples_f64(self.loop_region.end_tick as f64, self.sample_rate_hz);
                let len = le - ls;
                if len > TIME_EPSILON {
                    Some((ls, le, len))
                } else {
                    None
                }
            } else {
                None
            };

            let mut wrapped_next = false;

            while remaining > 0 {
                let start_sample = self.current_sample_f64();
                let (take, did_wrap) = match loop_bounds {
                    Some((_, loop_end, _)) => {
                        if start_sample >= loop_end - TIME_EPSILON {
                            (0u64, true)
                        } else {
                            let dist = loop_end - start_sample;
                            if remaining as f64 >= dist - TIME_EPSILON {
                                let whole = dist.ceil().max(1.0) as u64;
                                let take = whole.min(remaining);
                                (take, true)
                            } else {
                                (remaining, false)
                            }
                        }
                    }
                    None => (remaining, false),
                };

                if take == 0 && did_wrap {
                    self.loop_wrap_count = self.loop_wrap_count.saturating_add(1);
                    wrapped_next = true;
                    continue;
                }

                let end_sample = match loop_bounds {
                    Some((_, loop_end, _)) if did_wrap => {
                        (start_sample + take as f64).min(loop_end)
                    }
                    _ => start_sample + take as f64,
                };

                let start_tick = self
                    .tempo_map
                    .samples_to_ticks(start_sample, self.sample_rate_hz);
                let end_tick = self
                    .tempo_map
                    .samples_to_ticks(end_sample, self.sample_rate_hz);

                let span = TransportSpan {
                    frame_offset: offset,
                    frame_count: take,
                    start_tick,
                    end_tick,
                    start_sample,
                    end_sample,
                    is_count_in: false,
                    wrapped_before: wrapped_next,
                };
                self.schedule_timeline_events(span, &mut events);
                spans.push(span);

                self.elapsed_play_samples = self.elapsed_play_samples.saturating_add(take);
                offset += take;
                remaining -= take;

                if did_wrap {
                    self.loop_wrap_count = self.loop_wrap_count.saturating_add(1);
                    wrapped_next = true;
                } else {
                    wrapped_next = false;
                }
            }
        }

        events.sort_by_key(|ev| (ev.frame_offset, ev.tick, ev.subdivision));
        self.total_rendered_frames = self.total_rendered_frames.saturating_add(block_frames);

        Ok(BlockOutput {
            spans,
            events,
            total_rendered_frames: self.total_rendered_frames,
            loop_wrap_count: self.loop_wrap_count,
        })
    }
}
