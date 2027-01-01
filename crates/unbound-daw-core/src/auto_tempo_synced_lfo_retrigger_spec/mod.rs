use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::TAU;
use std::fmt::{Display, Formatter};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MIN_BPM: f64 = 1.0;
const MAX_BPM: f64 = 999.0;
const MIN_SAMPLE_RATE_HZ: f64 = 1000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MAX_SMOOTHING_MS: f64 = 2000.0;
const MIN_DUTY_CYCLE: f64 = 0.05;
const MAX_DUTY_CYCLE: f64 = 0.95;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SampleAndHold,
    SmoothRandom,
}

impl LfoWaveform {
    pub fn all() -> &'static [Self] {
        &[
            Self::Sine,
            Self::Triangle,
            Self::SawUp,
            Self::SawDown,
            Self::Square,
            Self::SampleAndHold,
            Self::SmoothRandom,
        ]
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Sine => 0,
            Self::Triangle => 1,
            Self::SawUp => 2,
            Self::SawDown => 3,
            Self::Square => 4,
            Self::SampleAndHold => 5,
            Self::SmoothRandom => 6,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sine => "正弦波",
            Self::Triangle => "三角波",
            Self::SawUp => "上升锯齿波",
            Self::SawDown => "下降锯齿波",
            Self::Square => "方波",
            Self::SampleAndHold => "采样保持",
            Self::SmoothRandom => "平滑随机",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TempoSyncDivision {
    Bar4,
    Bar2,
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

impl TempoSyncDivision {
    pub fn all() -> &'static [Self] {
        &[
            Self::Bar4,
            Self::Bar2,
            Self::Whole,
            Self::HalfDotted,
            Self::Half,
            Self::HalfTriplet,
            Self::QuarterDotted,
            Self::Quarter,
            Self::QuarterTriplet,
            Self::EighthDotted,
            Self::Eighth,
            Self::EighthTriplet,
            Self::SixteenthDotted,
            Self::Sixteenth,
            Self::SixteenthTriplet,
            Self::ThirtySecond,
        ]
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Bar4 => 0,
            Self::Bar2 => 1,
            Self::Whole => 2,
            Self::HalfDotted => 3,
            Self::Half => 4,
            Self::HalfTriplet => 5,
            Self::QuarterDotted => 6,
            Self::Quarter => 7,
            Self::QuarterTriplet => 8,
            Self::EighthDotted => 9,
            Self::Eighth => 10,
            Self::EighthTriplet => 11,
            Self::SixteenthDotted => 12,
            Self::Sixteenth => 13,
            Self::SixteenthTriplet => 14,
            Self::ThirtySecond => 15,
        }
    }

    pub fn beats(self) -> f64 {
        match self {
            Self::Bar4 => 16.0,
            Self::Bar2 => 8.0,
            Self::Whole => 4.0,
            Self::HalfDotted => 3.0,
            Self::Half => 2.0,
            Self::HalfTriplet => 4.0 / 3.0,
            Self::QuarterDotted => 1.5,
            Self::Quarter => 1.0,
            Self::QuarterTriplet => 2.0 / 3.0,
            Self::EighthDotted => 0.75,
            Self::Eighth => 0.5,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::SixteenthDotted => 0.375,
            Self::Sixteenth => 0.25,
            Self::SixteenthTriplet => 1.0 / 6.0,
            Self::ThirtySecond => 0.125,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bar4 => "四小节",
            Self::Bar2 => "二小节",
            Self::Whole => "全音符",
            Self::HalfDotted => "附点二分音符",
            Self::Half => "二分音符",
            Self::HalfTriplet => "二分三连音",
            Self::QuarterDotted => "附点四分音符",
            Self::Quarter => "四分音符",
            Self::QuarterTriplet => "四分三连音",
            Self::EighthDotted => "附点八分音符",
            Self::Eighth => "八分音符",
            Self::EighthTriplet => "八分三连音",
            Self::SixteenthDotted => "附点十六分音符",
            Self::Sixteenth => "十六分音符",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecond => "三十二分音符",
        }
    }

    pub fn frequency_hz(self, bpm: f64) -> Result<f64, LfoRetriggerError> {
        validate_bpm(bpm)?;
        let beats_per_sec = bpm / 60.0;
        Ok(beats_per_sec / self.beats())
    }

    pub fn period_seconds(self, bpm: f64) -> Result<f64, LfoRetriggerError> {
        let freq = self.frequency_hz(bpm)?;
        Ok(1.0 / freq)
    }

    pub fn period_samples(self, bpm: f64, sample_rate_hz: f64) -> Result<f64, LfoRetriggerError> {
        validate_sample_rate(sample_rate_hz)?;
        let period_sec = self.period_seconds(bpm)?;
        Ok(period_sec * sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RetriggerMode {
    FreeRun,
    TransportSync,
    BarBoundary,
    NoteOn,
    TransientGate,
    ManualReset,
}

impl RetriggerMode {
    pub fn code(self) -> u8 {
        match self {
            Self::FreeRun => 0,
            Self::TransportSync => 1,
            Self::BarBoundary => 2,
            Self::NoteOn => 3,
            Self::TransientGate => 4,
            Self::ManualReset => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FreeRun => "自由运行",
            Self::TransportSync => "走带同步",
            Self::BarBoundary => "小节边界重触发",
            Self::NoteOn => "音符触发重置",
            Self::TransientGate => "瞬态门控重触发",
            Self::ManualReset => "手动重置",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PolarityMode {
    Bipolar,
    Unipolar,
}

impl PolarityMode {
    pub fn code(self) -> u8 {
        match self {
            Self::Bipolar => 0,
            Self::Unipolar => 1,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bipolar => "双极性输出",
            Self::Unipolar => "单极性输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LfoRetriggerReason {
    TransportStart,
    LoopWrap,
    BarCrossing,
    NoteTrigger,
    TransientTrigger,
    ManualTrigger,
}

impl LfoRetriggerReason {
    pub fn code(self) -> u8 {
        match self {
            Self::TransportStart => 0,
            Self::LoopWrap => 1,
            Self::BarCrossing => 2,
            Self::NoteTrigger => 3,
            Self::TransientTrigger => 4,
            Self::ManualTrigger => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TransportStart => "走带起点触发",
            Self::LoopWrap => "循环回绕触发",
            Self::BarCrossing => "跨小节触发",
            Self::NoteTrigger => "音符按下触发",
            Self::TransientTrigger => "瞬态检测触发",
            Self::ManualTrigger => "手动重触发",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LfoRetriggerError {
    InvalidBpm(f64),
    InvalidSampleRate(f64),
    InvalidDepth(f64),
    InvalidBias(f64),
    InvalidPhaseDegrees(f64),
    InvalidSmoothingMs(f64),
    InvalidDutyCycle(f64),
    InvalidBeatsPerBar(u8),
    InvalidBeatPosition(f64),
    InvalidLoopRange(f64, f64),
}

impl LfoRetriggerError {
    pub fn message_zh(&self) -> String {
        match *self {
            Self::InvalidBpm(bpm) => {
                format!("速度参数无效：{}，有效范围为 1.0 至 999.0 拍每分钟", bpm)
            }
            Self::InvalidSampleRate(rate) => {
                format!(
                    "采样率参数无效：{}，有效范围为 1000.0 至 384000.0 赫兹",
                    rate
                )
            }
            Self::InvalidDepth(depth) => {
                format!("调制深度无效：{}，有效范围为 0.0 至 1.0", depth)
            }
            Self::InvalidBias(bias) => {
                format!("输出偏置无效：{}，有效范围为 -1.0 至 1.0", bias)
            }
            Self::InvalidPhaseDegrees(deg) => {
                format!("相位偏移无效：{}，有效范围为 0.0 至 360.0 度", deg)
            }
            Self::InvalidSmoothingMs(ms) => {
                format!("平滑时间无效：{}，有效范围为 0.0 至 2000.0 毫秒", ms)
            }
            Self::InvalidDutyCycle(duty) => {
                format!("方波占空比无效：{}，有效范围为 0.05 至 0.95", duty)
            }
            Self::InvalidBeatsPerBar(beats) => {
                format!("每小节拍数无效：{}，有效范围为 1 至 16", beats)
            }
            Self::InvalidBeatPosition(pos) => {
                format!("节拍位置无效：{}，必须为有限非负数值", pos)
            }
            Self::InvalidLoopRange(start, end) => {
                format!(
                    "循环区间无效：起点 {} 与终点 {} 必须有限且满足终点大于起点",
                    start, end
                )
            }
        }
    }
}

impl Display for LfoRetriggerError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for LfoRetriggerError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseOffsetSpec {
    pub degrees: f64,
}

impl PhaseOffsetSpec {
    pub fn new(degrees: f64) -> Result<Self, LfoRetriggerError> {
        let spec = Self { degrees };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), LfoRetriggerError> {
        if !self.degrees.is_finite() || self.degrees < 0.0 || self.degrees > 360.0 {
            return Err(LfoRetriggerError::InvalidPhaseDegrees(self.degrees));
        }
        Ok(())
    }

    pub fn normalized(&self) -> f64 {
        wrap_unit_phase(self.degrees / 360.0)
    }
}

impl Default for PhaseOffsetSpec {
    fn default() -> Self {
        Self { degrees: 0.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothingSpec {
    pub time_ms: f64,
}

impl SmoothingSpec {
    pub fn new(time_ms: f64) -> Result<Self, LfoRetriggerError> {
        let spec = Self { time_ms };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), LfoRetriggerError> {
        if !self.time_ms.is_finite() || self.time_ms < 0.0 || self.time_ms > MAX_SMOOTHING_MS {
            return Err(LfoRetriggerError::InvalidSmoothingMs(self.time_ms));
        }
        Ok(())
    }

    pub fn coeff(&self, sample_rate_hz: f64) -> Result<f64, LfoRetriggerError> {
        validate_sample_rate(sample_rate_hz)?;
        self.validate()?;
        if self.time_ms <= 0.0 {
            return Ok(1.0);
        }
        let tau_samples = (self.time_ms * 0.001) * sample_rate_hz;
        Ok(1.0 - (-1.0 / tau_samples).exp())
    }
}

impl Default for SmoothingSpec {
    fn default() -> Self {
        Self { time_ms: 0.0 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoRetriggerConfig {
    pub waveform: LfoWaveform,
    pub division: TempoSyncDivision,
    pub retrigger_mode: RetriggerMode,
    pub polarity: PolarityMode,
    pub invert: bool,
    pub depth: f64,
    pub bias: f64,
    pub phase_offset: PhaseOffsetSpec,
    pub smoothing: SmoothingSpec,
    pub duty_cycle: f64,
    pub seed: u64,
    pub beats_per_bar: u8,
}

impl Default for LfoRetriggerConfig {
    fn default() -> Self {
        Self {
            waveform: LfoWaveform::Sine,
            division: TempoSyncDivision::Quarter,
            retrigger_mode: RetriggerMode::TransportSync,
            polarity: PolarityMode::Bipolar,
            invert: false,
            depth: 1.0,
            bias: 0.0,
            phase_offset: PhaseOffsetSpec::default(),
            smoothing: SmoothingSpec::default(),
            duty_cycle: 0.5,
            seed: 0x5eed_cafe_1234_5678,
            beats_per_bar: 4,
        }
    }
}

impl LfoRetriggerConfig {
    pub fn validate(&self) -> Result<(), LfoRetriggerError> {
        if !self.depth.is_finite() || self.depth < 0.0 || self.depth > 1.0 {
            return Err(LfoRetriggerError::InvalidDepth(self.depth));
        }
        if !self.bias.is_finite() || self.bias < -1.0 || self.bias > 1.0 {
            return Err(LfoRetriggerError::InvalidBias(self.bias));
        }
        self.phase_offset.validate()?;
        self.smoothing.validate()?;
        if !self.duty_cycle.is_finite()
            || self.duty_cycle < MIN_DUTY_CYCLE
            || self.duty_cycle > MAX_DUTY_CYCLE
        {
            return Err(LfoRetriggerError::InvalidDutyCycle(self.duty_cycle));
        }
        if self.beats_per_bar == 0 || self.beats_per_bar > 16 {
            return Err(LfoRetriggerError::InvalidBeatsPerBar(self.beats_per_bar));
        }
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_u8(hash, self.waveform.code());
        hash = fnv1a_u8(hash, self.division.code());
        hash = fnv1a_u8(hash, self.retrigger_mode.code());
        hash = fnv1a_u8(hash, self.polarity.code());
        hash = fnv1a_u8(hash, u8::from(self.invert));
        hash = fnv1a_f64(hash, self.depth);
        hash = fnv1a_f64(hash, self.bias);
        hash = fnv1a_f64(hash, self.phase_offset.degrees);
        hash = fnv1a_f64(hash, self.smoothing.time_ms);
        hash = fnv1a_f64(hash, self.duty_cycle);
        hash = fnv1a_u64(hash, self.seed);
        hash = fnv1a_u8(hash, self.beats_per_bar);
        hash
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoRetriggerEvent {
    pub sample_index: u64,
    pub beat_position: f64,
    pub reason: LfoRetriggerReason,
    pub previous_phase: f64,
    pub target_phase: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoRetriggerSchedule {
    pub events: Vec<LfoRetriggerEvent>,
    by_reason: BTreeMap<u8, usize>,
}

impl Default for LfoRetriggerSchedule {
    fn default() -> Self {
        Self::new()
    }
}

impl LfoRetriggerSchedule {
    pub fn new() -> Self {
        Self {
            events: Vec::new(),
            by_reason: BTreeMap::new(),
        }
    }

    pub fn push(&mut self, event: LfoRetriggerEvent) {
        let key = event.reason.code();
        let entry = self.by_reason.entry(key).or_insert(0);
        *entry += 1;
        self.events.push(event);
    }

    pub fn total_count(&self) -> usize {
        self.events.len()
    }

    pub fn count_for_reason(&self, reason: LfoRetriggerReason) -> usize {
        match self.by_reason.get(&reason.code()) {
            Some(&count) => count,
            None => 0,
        }
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_u64(hash, self.events.len() as u64);
        for event in &self.events {
            hash = fnv1a_u64(hash, event.sample_index);
            hash = fnv1a_f64(hash, event.beat_position);
            hash = fnv1a_u8(hash, event.reason.code());
            hash = fnv1a_f64(hash, event.previous_phase);
            hash = fnv1a_f64(hash, event.target_phase);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoRetriggerState {
    pub phase: f64,
    pub cycle_index: u64,
    pub current_sample: u64,
    pub last_bar_index: i64,
    pub smoothed_value: f64,
    pub last_output: f64,
    pub rng_state: u64,
    pub held_value: f64,
    pub prev_random_value: f64,
    pub next_random_value: f64,
    pub retrigger_count: u64,
    pub initialized: bool,
}

#[derive(Debug, Clone)]
pub struct LfoRetriggerEngine {
    config: LfoRetriggerConfig,
    sample_rate_hz: f64,
    bpm: f64,
    state: LfoRetriggerState,
}

impl LfoRetriggerEngine {
    pub fn new(
        config: LfoRetriggerConfig,
        sample_rate_hz: f64,
        bpm: f64,
    ) -> Result<Self, LfoRetriggerError> {
        config.validate()?;
        validate_sample_rate(sample_rate_hz)?;
        validate_bpm(bpm)?;
        let state = initial_state(&config);
        Ok(Self {
            config,
            sample_rate_hz,
            bpm,
            state,
        })
    }

    pub fn config(&self) -> &LfoRetriggerConfig {
        &self.config
    }

    pub fn state(&self) -> &LfoRetriggerState {
        &self.state
    }

    pub fn bpm(&self) -> f64 {
        self.bpm
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn set_bpm(&mut self, bpm: f64) -> Result<(), LfoRetriggerError> {
        validate_bpm(bpm)?;
        self.bpm = bpm;
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), LfoRetriggerError> {
        validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        Ok(())
    }

    pub fn set_config(&mut self, config: LfoRetriggerConfig) -> Result<(), LfoRetriggerError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.state = initial_state(&self.config);
    }

    pub fn trigger(&mut self, reason: LfoRetriggerReason, beat_position: f64) -> LfoRetriggerEvent {
        let previous_phase = self.state.phase;
        let target_phase = self.config.phase_offset.normalized();
        self.state.phase = target_phase;
        self.state.cycle_index = 0;
        self.state.retrigger_count += 1;
        if matches!(
            self.config.waveform,
            LfoWaveform::SampleAndHold | LfoWaveform::SmoothRandom
        ) {
            self.state.rng_state = seed_or_default(self.config.seed);
            let first = next_bipolar_random(&mut self.state.rng_state);
            let second = next_bipolar_random(&mut self.state.rng_state);
            self.state.held_value = first;
            self.state.prev_random_value = first;
            self.state.next_random_value = second;
        }
        LfoRetriggerEvent {
            sample_index: self.state.current_sample,
            beat_position,
            reason,
            previous_phase,
            target_phase,
        }
    }

    pub fn sync_to_beat(
        &mut self,
        beat_position: f64,
        loop_range: Option<(f64, f64)>,
    ) -> Result<Option<LfoRetriggerEvent>, LfoRetriggerError> {
        validate_beat_position(beat_position)?;
        let effective_beat = match loop_range {
            Some((start, end)) => {
                validate_loop_range(start, end)?;
                if beat_position < start {
                    beat_position
                } else {
                    start + (beat_position - start).rem_euclid(end - start)
                }
            }
            None => beat_position,
        };
        let bar_index = (effective_beat / f64::from(self.config.beats_per_bar)).floor() as i64;
        if !self.state.initialized {
            self.state.initialized = true;
            self.state.last_bar_index = bar_index;
            if self.config.retrigger_mode == RetriggerMode::TransportSync {
                return Ok(Some(
                    self.trigger(LfoRetriggerReason::TransportStart, effective_beat),
                ));
            }
            return Ok(None);
        }
        if let Some((start, end)) = loop_range {
            let span = end - start;
            let raw_offset = beat_position - start;
            if raw_offset >= span && (effective_beat - start).abs() < self.beats_per_sample() {
                self.state.last_bar_index = bar_index;
                if matches!(
                    self.config.retrigger_mode,
                    RetriggerMode::TransportSync | RetriggerMode::BarBoundary
                ) {
                    return Ok(Some(
                        self.trigger(LfoRetriggerReason::LoopWrap, effective_beat),
                    ));
                }
            }
        }
        if self.config.retrigger_mode == RetriggerMode::BarBoundary
            && bar_index > self.state.last_bar_index
        {
            self.state.last_bar_index = bar_index;
            return Ok(Some(
                self.trigger(LfoRetriggerReason::BarCrossing, effective_beat),
            ));
        }
        self.state.last_bar_index = bar_index;
        if self.config.retrigger_mode == RetriggerMode::TransportSync {
            let division_beats = self.config.division.beats();
            let offset = self.config.phase_offset.normalized();
            self.state.phase = wrap_unit_phase((effective_beat / division_beats) + offset);
            self.state.cycle_index = (effective_beat / division_beats).floor() as u64;
        }
        Ok(None)
    }

    pub fn advance_sample(&mut self, beat_position: f64) -> Result<f64, LfoRetriggerError> {
        validate_beat_position(beat_position)?;
        let phase_inc = self.phase_increment_per_sample();
        let raw_bipolar = evaluate_waveform(
            self.config.waveform,
            self.state.phase,
            self.config.duty_cycle,
            self.state.held_value,
            self.state.prev_random_value,
            self.state.next_random_value,
        );
        let mapped = map_output(
            raw_bipolar,
            self.config.polarity,
            self.config.invert,
            self.config.depth,
            self.config.bias,
        );
        let coeff = self.config.smoothing.coeff(self.sample_rate_hz)?;
        let output = if self.state.current_sample == 0 && self.config.smoothing.time_ms <= 0.0 {
            mapped
        } else {
            self.state.smoothed_value + coeff * (mapped - self.state.smoothed_value)
        };
        self.state.smoothed_value = output;
        self.state.last_output = output;
        let next_phase = self.state.phase + phase_inc;
        if next_phase >= 1.0 {
            let wraps = next_phase.floor() as u64;
            self.state.cycle_index += wraps;
            self.state.phase = wrap_unit_phase(next_phase);
            if matches!(
                self.config.waveform,
                LfoWaveform::SampleAndHold | LfoWaveform::SmoothRandom
            ) {
                for _ in 0..wraps {
                    self.state.prev_random_value = self.state.next_random_value;
                    let sampled = next_bipolar_random(&mut self.state.rng_state);
                    self.state.next_random_value = sampled;
                    self.state.held_value = self.state.prev_random_value;
                }
            }
        } else {
            self.state.phase = next_phase;
        }
        self.state.current_sample += 1;
        Ok(output)
    }

    pub fn render_block(
        &mut self,
        start_beat: f64,
        num_samples: usize,
        loop_range: Option<(f64, f64)>,
    ) -> Result<(Vec<f64>, LfoRetriggerSchedule), LfoRetriggerError> {
        validate_beat_position(start_beat)?;
        if let Some((start, end)) = loop_range {
            validate_loop_range(start, end)?;
        }
        let beats_inc = self.beats_per_sample();
        let mut samples = Vec::with_capacity(num_samples);
        let mut schedule = LfoRetriggerSchedule::new();
        for idx in 0..num_samples {
            let beat = start_beat + (idx as f64) * beats_inc;
            if let Some(event) = self.sync_to_beat(beat, loop_range)? {
                schedule.push(event);
            }
            samples.push(self.advance_sample(beat)?);
        }
        Ok((samples, schedule))
    }

    pub fn render_with_external_triggers(
        &mut self,
        start_beat: f64,
        num_samples: usize,
        external_triggers: &[(usize, LfoRetriggerReason)],
    ) -> Result<(Vec<f64>, LfoRetriggerSchedule), LfoRetriggerError> {
        validate_beat_position(start_beat)?;
        let beats_inc = self.beats_per_sample();
        let mut trigger_map: BTreeMap<usize, Vec<LfoRetriggerReason>> = BTreeMap::new();
        for &(offset, reason) in external_triggers {
            if offset < num_samples {
                trigger_map.entry(offset).or_default().push(reason);
            }
        }
        let mut samples = Vec::with_capacity(num_samples);
        let mut schedule = LfoRetriggerSchedule::new();
        for idx in 0..num_samples {
            let beat = start_beat + (idx as f64) * beats_inc;
            if let Some(reasons) = trigger_map.get(&idx) {
                for &reason in reasons {
                    let event = self.trigger(reason, beat);
                    schedule.push(event);
                }
            } else if let Some(event) = self.sync_to_beat(beat, None)? {
                schedule.push(event);
            }
            samples.push(self.advance_sample(beat)?);
        }
        Ok((samples, schedule))
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut hash = self.config.fingerprint();
        hash = fnv1a_f64(hash, self.sample_rate_hz);
        hash = fnv1a_f64(hash, self.bpm);
        hash = fnv1a_f64(hash, self.state.phase);
        hash = fnv1a_u64(hash, self.state.cycle_index);
        hash = fnv1a_u64(hash, self.state.current_sample);
        hash = fnv1a_u64(hash, self.state.retrigger_count);
        hash = fnv1a_f64(hash, self.state.last_output);
        hash = fnv1a_u64(hash, self.state.rng_state);
        hash
    }

    fn beats_per_sample(&self) -> f64 {
        (self.bpm / 60.0) / self.sample_rate_hz
    }

    fn phase_increment_per_sample(&self) -> f64 {
        let beats_per_sec = self.bpm / 60.0;
        let freq_hz = beats_per_sec / self.config.division.beats();
        freq_hz / self.sample_rate_hz
    }
}

fn initial_state(config: &LfoRetriggerConfig) -> LfoRetriggerState {
    let mut rng_state = seed_or_default(config.seed);
    let first = next_bipolar_random(&mut rng_state);
    let second = next_bipolar_random(&mut rng_state);
    let phase = config.phase_offset.normalized();
    LfoRetriggerState {
        phase,
        cycle_index: 0,
        current_sample: 0,
        last_bar_index: 0,
        smoothed_value: 0.0,
        last_output: 0.0,
        rng_state,
        held_value: first,
        prev_random_value: first,
        next_random_value: second,
        retrigger_count: 0,
        initialized: false,
    }
}

fn evaluate_waveform(
    waveform: LfoWaveform,
    phase: f64,
    duty_cycle: f64,
    held_value: f64,
    prev_random_value: f64,
    next_random_value: f64,
) -> f64 {
    let p = wrap_unit_phase(phase);
    match waveform {
        LfoWaveform::Sine => (p * TAU).sin(),
        LfoWaveform::Triangle => {
            if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            }
        }
        LfoWaveform::SawUp => 2.0 * p - 1.0,
        LfoWaveform::SawDown => 1.0 - 2.0 * p,
        LfoWaveform::Square => {
            if p < duty_cycle {
                1.0
            } else {
                -1.0
            }
        }
        LfoWaveform::SampleAndHold => held_value,
        LfoWaveform::SmoothRandom => {
            let t = p * p * (3.0 - 2.0 * p);
            prev_random_value + t * (next_random_value - prev_random_value)
        }
    }
}

fn map_output(
    raw_bipolar: f64,
    polarity: PolarityMode,
    invert: bool,
    depth: f64,
    bias: f64,
) -> f64 {
    let shaped = if invert { -raw_bipolar } else { raw_bipolar };
    let scaled = shaped * depth;
    match polarity {
        PolarityMode::Bipolar => (scaled + bias).clamp(-1.0, 1.0),
        PolarityMode::Unipolar => (((scaled + 1.0) * 0.5) + bias).clamp(0.0, 1.0),
    }
}

fn validate_bpm(bpm: f64) -> Result<(), LfoRetriggerError> {
    if !bpm.is_finite() || bpm < MIN_BPM || bpm > MAX_BPM {
        return Err(LfoRetriggerError::InvalidBpm(bpm));
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), LfoRetriggerError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(LfoRetriggerError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

fn validate_beat_position(beat_position: f64) -> Result<(), LfoRetriggerError> {
    if !beat_position.is_finite() || beat_position < 0.0 {
        return Err(LfoRetriggerError::InvalidBeatPosition(beat_position));
    }
    Ok(())
}

fn validate_loop_range(start: f64, end: f64) -> Result<(), LfoRetriggerError> {
    if !start.is_finite() || !end.is_finite() || end <= start || start < 0.0 {
        return Err(LfoRetriggerError::InvalidLoopRange(start, end));
    }
    Ok(())
}

fn wrap_unit_phase(value: f64) -> f64 {
    let wrapped = value.rem_euclid(1.0);
    if wrapped == 0.0 { 0.0 } else { wrapped }
}

fn seed_or_default(seed: u64) -> u64 {
    if seed == 0 {
        0x9e37_79b9_7f4a_7c15
    } else {
        seed
    }
}

fn next_bipolar_random(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    let unit = (z as f64) / (u64::MAX as f64);
    (unit * 2.0 - 1.0).clamp(-1.0, 1.0)
}

fn fnv1a_u8(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash = fnv1a_u8(hash, byte);
    }
    hash
}

fn fnv1a_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_u64(hash, normalized.to_bits())
}

#[cfg(test)]
mod tests;
