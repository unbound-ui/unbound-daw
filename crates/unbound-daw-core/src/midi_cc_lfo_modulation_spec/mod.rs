#[cfg(test)]
mod tests;

use std::error::Error;
use std::f64::consts::TAU;
use std::fmt;

const PPQ: u64 = 960;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_FREE_HZ: f64 = 0.01;
const MAX_FREE_HZ: f64 = 50.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_MIDI_CC: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_SMOOTHING_MS: f64 = 10_000.0;
const MAX_STEPPED_LEVELS: u8 = 64;
const MIN_STEPPED_LEVELS: u8 = 2;
const MAX_BATCH_FRAMES: usize = 4_096;
const MAX_SLEW_PER_SEC: f64 = 1_000.0;
const DEFAULT_SEED: u64 = 0x5A3C_9E71_B2D4_806F;

#[derive(Clone, Debug, PartialEq)]
pub enum MidiCcLfoError {
    InvalidChannel {
        channel: u8,
    },
    InvalidCcNumber {
        cc_number: u8,
    },
    InvalidCcRange {
        min_cc: u8,
        max_cc: u8,
    },
    NonFiniteParameter {
        name: &'static str,
    },
    ParameterOutOfRange {
        name: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidRateHz {
        rate_hz: f64,
    },
    InvalidBpm {
        bpm: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidSwingRatio {
        ratio: f64,
    },
    InvalidLimitBounds {
        min_limit: f64,
        max_limit: f64,
    },
    InvalidSteppedLevels {
        steps: u8,
    },
    InvalidPulseDuty {
        duty: f64,
    },
    InvalidBlockFrames {
        frames: usize,
    },
}

impl fmt::Display for MidiCcLfoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道 {channel} 超出合法范围 0..=15")
            }
            Self::InvalidCcNumber { cc_number } => {
                write!(f, "MIDI CC 编号 {cc_number} 超出合法范围 0..=127")
            }
            Self::InvalidCcRange { min_cc, max_cc } => {
                write!(f, "MIDI CC 输出范围无效：下限 {min_cc} 大于上限 {max_cc}")
            }
            Self::NonFiniteParameter { name } => {
                write!(f, "参数「{name}」必须为有限数值")
            }
            Self::ParameterOutOfRange {
                name,
                value,
                min,
                max,
            } => {
                write!(f, "参数「{name}」数值 {value} 超出范围 [{min}, {max}]")
            }
            Self::InvalidRateHz { rate_hz } => {
                write!(
                    f,
                    "自由运行频率 {rate_hz} Hz 超出范围 [{MIN_FREE_HZ}, {MAX_FREE_HZ}]"
                )
            }
            Self::InvalidBpm { bpm } => {
                write!(f, "速度 {bpm} BPM 超出范围 [{MIN_BPM}, {MAX_BPM}]")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 超出范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}]"
                )
            }
            Self::InvalidSwingRatio { ratio } => {
                write!(f, "摇摆比例 {ratio} 超出范围 [0.5, 0.75]")
            }
            Self::InvalidLimitBounds {
                min_limit,
                max_limit,
            } => {
                write!(f, "输出限幅区间无效：下限 {min_limit} 大于上限 {max_limit}")
            }
            Self::InvalidSteppedLevels { steps } => {
                write!(
                    f,
                    "阶梯波形级数 {steps} 无效，合法范围为 {MIN_STEPPED_LEVELS}..={MAX_STEPPED_LEVELS}"
                )
            }
            Self::InvalidPulseDuty { duty } => {
                write!(f, "脉冲占空比 {duty} 超出范围 [0.05, 0.95]")
            }
            Self::InvalidBlockFrames { frames } => {
                write!(
                    f,
                    "批处理帧数 {frames} 无效，合法范围为 1..={MAX_BATCH_FRAMES}"
                )
            }
        }
    }
}

impl Error for MidiCcLfoError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    Pulse { duty: f64 },
    SampleAndHold,
    SmoothRandom,
    Stepped { steps: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncDivision {
    Bars4,
    Bars2,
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

impl SyncDivision {
    pub fn ticks(self) -> u64 {
        match self {
            Self::Bars4 => PPQ * 16,
            Self::Bars2 => PPQ * 8,
            Self::Whole => PPQ * 4,
            Self::HalfDotted => PPQ * 3,
            Self::Half => PPQ * 2,
            Self::HalfTriplet => (PPQ * 4) / 3,
            Self::QuarterDotted => (PPQ * 3) / 2,
            Self::Quarter => PPQ,
            Self::QuarterTriplet => (PPQ * 2) / 3,
            Self::EighthDotted => (PPQ * 3) / 4,
            Self::Eighth => PPQ / 2,
            Self::EighthTriplet => PPQ / 3,
            Self::SixteenthDotted => (PPQ * 3) / 8,
            Self::Sixteenth => PPQ / 4,
            Self::SixteenthTriplet => PPQ / 6,
            Self::ThirtySecond => PPQ / 8,
        }
    }

    pub fn beats(self) -> f64 {
        self.ticks() as f64 / PPQ as f64
    }

    pub fn cycle_hz(self, bpm: f64) -> Result<f64, MidiCcLfoError> {
        validate_bpm(bpm)?;
        let beats_per_sec = bpm / 60.0;
        Ok(beats_per_sec / self.beats())
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bars4 => "4 小节",
            Self::Bars2 => "2 小节",
            Self::Whole => "1 小节",
            Self::HalfDotted => "附点二分",
            Self::Half => "二分音符",
            Self::HalfTriplet => "二分三连音",
            Self::QuarterDotted => "附点四分",
            Self::Quarter => "四分音符",
            Self::QuarterTriplet => "四分三连音",
            Self::EighthDotted => "附点八分",
            Self::Eighth => "八分音符",
            Self::EighthTriplet => "八分三连音",
            Self::SixteenthDotted => "附点十六分",
            Self::Sixteenth => "十六分音符",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecond => "三十二分音符",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LfoRateMode {
    FreeHz(f64),
    TempoSync(SyncDivision),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoPolarity {
    Bipolar,
    Unipolar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoPhaseResetMode {
    FreeRunning,
    RetriggerOnNote,
    SongPositionLocked,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SmootherKind {
    None,
    OnePole { attack_ms: f64, release_ms: f64 },
    SlewRate { max_delta_per_sec: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiCcTarget {
    pub channel: u8,
    pub cc_number: u8,
    pub min_cc: u8,
    pub max_cc: u8,
    pub deadband_cc: u8,
}

impl MidiCcTarget {
    pub fn validate(&self) -> Result<(), MidiCcLfoError> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(MidiCcLfoError::InvalidChannel {
                channel: self.channel,
            });
        }
        if self.cc_number > MAX_MIDI_CC {
            return Err(MidiCcLfoError::InvalidCcNumber {
                cc_number: self.cc_number,
            });
        }
        if self.min_cc > MAX_MIDI_CC {
            return Err(MidiCcLfoError::InvalidCcNumber {
                cc_number: self.min_cc,
            });
        }
        if self.max_cc > MAX_MIDI_CC {
            return Err(MidiCcLfoError::InvalidCcNumber {
                cc_number: self.max_cc,
            });
        }
        if self.min_cc > self.max_cc {
            return Err(MidiCcLfoError::InvalidCcRange {
                min_cc: self.min_cc,
                max_cc: self.max_cc,
            });
        }
        if self.deadband_cc > MAX_MIDI_CC {
            return Err(MidiCcLfoError::InvalidCcNumber {
                cc_number: self.deadband_cc,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LfoModulationConfig {
    pub waveform: LfoWaveform,
    pub rate: LfoRateMode,
    pub polarity: LfoPolarity,
    pub phase_offset: f64,
    pub depth: f64,
    pub offset: f64,
    pub swing_ratio: f64,
    pub min_limit: f64,
    pub max_limit: f64,
    pub smoother: SmootherKind,
    pub reset_mode: LfoPhaseResetMode,
    pub seed: u64,
    pub target: MidiCcTarget,
}

impl LfoModulationConfig {
    pub fn default_filter_sweep() -> Self {
        Self {
            waveform: LfoWaveform::Sine,
            rate: LfoRateMode::TempoSync(SyncDivision::Quarter),
            polarity: LfoPolarity::Unipolar,
            phase_offset: 0.0,
            depth: 1.0,
            offset: 0.0,
            swing_ratio: 0.5,
            min_limit: 0.0,
            max_limit: 1.0,
            smoother: SmootherKind::OnePole {
                attack_ms: 8.0,
                release_ms: 12.0,
            },
            reset_mode: LfoPhaseResetMode::SongPositionLocked,
            seed: DEFAULT_SEED,
            target: MidiCcTarget {
                channel: 0,
                cc_number: 74,
                min_cc: 0,
                max_cc: MAX_MIDI_CC,
                deadband_cc: 0,
            },
        }
    }

    pub fn validate(&self) -> Result<(), MidiCcLfoError> {
        self.target.validate()?;
        validate_waveform(self.waveform)?;
        match self.rate {
            LfoRateMode::FreeHz(hz) => {
                if !hz.is_finite() {
                    return Err(MidiCcLfoError::NonFiniteParameter {
                        name: "自由运行频率",
                    });
                }
                if !(MIN_FREE_HZ..=MAX_FREE_HZ).contains(&hz) {
                    return Err(MidiCcLfoError::InvalidRateHz { rate_hz: hz });
                }
            }
            LfoRateMode::TempoSync(_) => {}
        }
        validate_range("相位偏移", self.phase_offset, 0.0, 1.0)?;
        validate_range("调制深度", self.depth, 0.0, 1.0)?;
        validate_range("中心偏移", self.offset, -1.0, 1.0)?;
        if !self.swing_ratio.is_finite() {
            return Err(MidiCcLfoError::NonFiniteParameter {
                name: "摇摆比例"
            });
        }
        if !(0.5..=0.75).contains(&self.swing_ratio) {
            return Err(MidiCcLfoError::InvalidSwingRatio {
                ratio: self.swing_ratio,
            });
        }
        validate_range("输出下限", self.min_limit, 0.0, 1.0)?;
        validate_range("输出上限", self.max_limit, 0.0, 1.0)?;
        if self.min_limit > self.max_limit {
            return Err(MidiCcLfoError::InvalidLimitBounds {
                min_limit: self.min_limit,
                max_limit: self.max_limit,
            });
        }
        match self.smoother {
            SmootherKind::None => {}
            SmootherKind::OnePole {
                attack_ms,
                release_ms,
            } => {
                validate_range("启动平滑时间", attack_ms, 0.0, MAX_SMOOTHING_MS)?;
                validate_range("释放平滑时间", release_ms, 0.0, MAX_SMOOTHING_MS)?;
            }
            SmootherKind::SlewRate { max_delta_per_sec } => {
                validate_range("斜率限制", max_delta_per_sec, 0.01, MAX_SLEW_PER_SEC)?;
            }
        }
        Ok(())
    }

    pub fn effective_rate_hz(&self, bpm: f64) -> Result<f64, MidiCcLfoError> {
        match self.rate {
            LfoRateMode::FreeHz(hz) => {
                if !hz.is_finite() {
                    return Err(MidiCcLfoError::NonFiniteParameter {
                        name: "自由运行频率",
                    });
                }
                if !(MIN_FREE_HZ..=MAX_FREE_HZ).contains(&hz) {
                    return Err(MidiCcLfoError::InvalidRateHz { rate_hz: hz });
                }
                Ok(hz)
            }
            LfoRateMode::TempoSync(division) => division.cycle_hz(bpm),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidiCcEvent {
    pub frame_offset: u32,
    pub channel: u8,
    pub cc_number: u8,
    pub value: u8,
    pub normalized: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LfoEvaluationSnapshot {
    pub phase: f64,
    pub raw_sample: f64,
    pub shaped_sample: f64,
    pub smoothed_sample: f64,
    pub clamped_sample: f64,
    pub cc_value: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MidiCcLfoModulator {
    config: LfoModulationConfig,
    phase: f64,
    cycle_index: u64,
    prev_random: f64,
    curr_random: f64,
    smoothed: f64,
    last_emitted_cc: Option<u8>,
    initialized: bool,
    total_frames: u64,
}

impl MidiCcLfoModulator {
    pub fn new(config: LfoModulationConfig) -> Result<Self, MidiCcLfoError> {
        config.validate()?;
        let prev_random = deterministic_unit_bipolar(config.seed, 0);
        let curr_random = deterministic_unit_bipolar(config.seed, 1);
        Ok(Self {
            config,
            phase: wrap_unit_phase(config.phase_offset),
            cycle_index: 0,
            prev_random,
            curr_random,
            smoothed: 0.0,
            last_emitted_cc: None,
            initialized: false,
            total_frames: 0,
        })
    }

    pub fn config(&self) -> &LfoModulationConfig {
        &self.config
    }

    pub fn phase(&self) -> f64 {
        self.phase
    }

    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    pub fn reset(&mut self) {
        self.phase = wrap_unit_phase(self.config.phase_offset);
        self.cycle_index = 0;
        self.prev_random = deterministic_unit_bipolar(self.config.seed, 0);
        self.curr_random = deterministic_unit_bipolar(self.config.seed, 1);
        self.smoothed = 0.0;
        self.last_emitted_cc = None;
        self.initialized = false;
        self.total_frames = 0;
    }

    pub fn retrigger(&mut self) {
        if self.config.reset_mode == LfoPhaseResetMode::RetriggerOnNote {
            self.phase = wrap_unit_phase(self.config.phase_offset);
            self.cycle_index = self.cycle_index.wrapping_add(1);
            self.prev_random = self.curr_random;
            self.curr_random =
                deterministic_unit_bipolar(self.config.seed, self.cycle_index.wrapping_add(1));
        }
    }

    pub fn sync_to_tick(&mut self, tick: u64) -> Result<(), MidiCcLfoError> {
        if let LfoRateMode::TempoSync(division) = self.config.rate {
            let period = division.ticks();
            self.cycle_index = tick / period;
            self.phase = tick_to_lfo_phase(tick, division, self.config.phase_offset);
            self.prev_random = deterministic_unit_bipolar(self.config.seed, self.cycle_index);
            self.curr_random =
                deterministic_unit_bipolar(self.config.seed, self.cycle_index.wrapping_add(1));
        }
        Ok(())
    }

    pub fn step_frame(
        &mut self,
        bpm: f64,
        sample_rate_hz: f64,
    ) -> Result<(LfoEvaluationSnapshot, Option<MidiCcEvent>), MidiCcLfoError> {
        validate_bpm(bpm)?;
        validate_sample_rate(sample_rate_hz)?;

        let rate_hz = self.config.effective_rate_hz(bpm)?;
        let swung_phase = apply_swing_phase(self.phase, self.config.swing_ratio)?;
        let raw_sample = evaluate_waveform(
            self.config.waveform,
            swung_phase,
            self.prev_random,
            self.curr_random,
        )?;
        let shaped_sample = map_polarity_depth_offset(
            raw_sample,
            self.config.polarity,
            self.config.depth,
            self.config.offset,
        );

        let dt_sec = 1.0 / sample_rate_hz;
        let smoothed_sample = if !self.initialized {
            self.initialized = true;
            self.smoothed = shaped_sample;
            shaped_sample
        } else {
            let next = apply_smoother(self.config.smoother, self.smoothed, shaped_sample, dt_sec);
            self.smoothed = next;
            next
        };

        let clamped_sample = smoothed_sample.clamp(self.config.min_limit, self.config.max_limit);
        let cc_value = quantize_to_cc(
            clamped_sample,
            self.config.target.min_cc,
            self.config.target.max_cc,
        );

        let emit = match self.last_emitted_cc {
            None => true,
            Some(prev) => prev.abs_diff(cc_value) > self.config.target.deadband_cc,
        };

        let frame_offset = u32::try_from(self.total_frames).unwrap_or(u32::MAX);
        let event = if emit {
            self.last_emitted_cc = Some(cc_value);
            Some(MidiCcEvent {
                frame_offset,
                channel: self.config.target.channel,
                cc_number: self.config.target.cc_number,
                value: cc_value,
                normalized: clamped_sample,
            })
        } else {
            None
        };

        let snapshot = LfoEvaluationSnapshot {
            phase: self.phase,
            raw_sample,
            shaped_sample,
            smoothed_sample,
            clamped_sample,
            cc_value,
        };

        self.advance_phase(rate_hz / sample_rate_hz);
        self.total_frames = self.total_frames.saturating_add(1);
        Ok((snapshot, event))
    }

    pub fn render_block(
        &mut self,
        frames: usize,
        bpm: f64,
        sample_rate_hz: f64,
    ) -> Result<Vec<MidiCcEvent>, MidiCcLfoError> {
        if frames == 0 || frames > MAX_BATCH_FRAMES {
            return Err(MidiCcLfoError::InvalidBlockFrames { frames });
        }
        let base_frame = self.total_frames;
        let mut events = Vec::new();
        for idx in 0..frames {
            let (_, maybe_event) = self.step_frame(bpm, sample_rate_hz)?;
            if let Some(mut ev) = maybe_event {
                ev.frame_offset = u32::try_from(idx as u64).unwrap_or(u32::MAX);
                events.push(ev);
            }
        }
        let _ = base_frame;
        Ok(events)
    }

    fn advance_phase(&mut self, delta: f64) {
        let next = self.phase + delta;
        if next >= 1.0 {
            let wraps = next.floor() as u64;
            self.phase = next - next.floor();
            self.cycle_index = self.cycle_index.wrapping_add(wraps);
            self.prev_random = deterministic_unit_bipolar(self.config.seed, self.cycle_index);
            self.curr_random =
                deterministic_unit_bipolar(self.config.seed, self.cycle_index.wrapping_add(1));
        } else {
            self.phase = wrap_unit_phase(next);
        }
    }
}

pub fn ppq_ticks_per_quarter() -> u64 {
    PPQ
}

pub fn splitmix64(mut state: u64) -> u64 {
    state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn deterministic_unit_bipolar(seed: u64, index: u64) -> f64 {
    let mixed = splitmix64(seed ^ index.wrapping_mul(0xD6E8_FEB8_6659_FD93));
    let unit = (mixed >> 11) as f64 / ((1_u64 << 53) as f64);
    unit * 2.0 - 1.0
}

pub fn wrap_unit_phase(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase.rem_euclid(1.0);
    if wrapped >= 1.0 { 0.0 } else { wrapped }
}

pub fn tick_to_lfo_phase(tick: u64, division: SyncDivision, phase_offset: f64) -> f64 {
    let period = division.ticks() as f64;
    let base = (tick as f64 / period).rem_euclid(1.0);
    wrap_unit_phase(base + phase_offset)
}

pub fn apply_swing_phase(phase: f64, swing_ratio: f64) -> Result<f64, MidiCcLfoError> {
    if !swing_ratio.is_finite() {
        return Err(MidiCcLfoError::NonFiniteParameter {
            name: "摇摆比例"
        });
    }
    if !(0.5..=0.75).contains(&swing_ratio) {
        return Err(MidiCcLfoError::InvalidSwingRatio { ratio: swing_ratio });
    }
    let p = wrap_unit_phase(phase);
    if p < swing_ratio {
        Ok(0.5 * (p / swing_ratio))
    } else {
        Ok(0.5 + 0.5 * ((p - swing_ratio) / (1.0 - swing_ratio)))
    }
}

pub fn evaluate_waveform(
    waveform: LfoWaveform,
    phase: f64,
    prev_rand: f64,
    curr_rand: f64,
) -> Result<f64, MidiCcLfoError> {
    validate_waveform(waveform)?;
    let p = wrap_unit_phase(phase);
    let value = match waveform {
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
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        LfoWaveform::Pulse { duty } => {
            if p < duty {
                1.0
            } else {
                -1.0
            }
        }
        LfoWaveform::SampleAndHold => prev_rand.clamp(-1.0, 1.0),
        LfoWaveform::SmoothRandom => {
            let t = p * p * (3.0 - 2.0 * p);
            let a = prev_rand.clamp(-1.0, 1.0);
            let b = curr_rand.clamp(-1.0, 1.0);
            a + (b - a) * t
        }
        LfoWaveform::Stepped { steps } => {
            let denom = f64::from(steps - 1);
            let idx = (p * f64::from(steps)).floor().min(denom);
            (idx / denom) * 2.0 - 1.0
        }
    };
    Ok(value.clamp(-1.0, 1.0))
}

pub fn map_polarity_depth_offset(raw: f64, polarity: LfoPolarity, depth: f64, offset: f64) -> f64 {
    let clamped_raw = raw.clamp(-1.0, 1.0);
    let clamped_depth = depth.clamp(0.0, 1.0);
    let clamped_offset = offset.clamp(-1.0, 1.0);
    let base = match polarity {
        LfoPolarity::Bipolar => (clamped_raw * clamped_depth + clamped_offset) * 0.5 + 0.5,
        LfoPolarity::Unipolar => (clamped_raw * 0.5 + 0.5) * clamped_depth + clamped_offset,
    };
    base.clamp(0.0, 1.0)
}

pub fn quantize_to_cc(normalized: f64, min_cc: u8, max_cc: u8) -> u8 {
    let lo = f64::from(min_cc.min(max_cc).min(MAX_MIDI_CC));
    let hi = f64::from(max_cc.max(min_cc).min(MAX_MIDI_CC));
    let scaled = lo + normalized.clamp(0.0, 1.0) * (hi - lo);
    scaled.round().clamp(lo, hi) as u8
}

fn apply_smoother(kind: SmootherKind, current: f64, target: f64, dt_sec: f64) -> f64 {
    match kind {
        SmootherKind::None => target,
        SmootherKind::OnePole {
            attack_ms,
            release_ms,
        } => {
            let ms = if target >= current {
                attack_ms
            } else {
                release_ms
            };
            if ms <= 0.0 {
                return target;
            }
            let tau_sec = ms / 1_000.0;
            let coeff = 1.0 - (-dt_sec / tau_sec).exp();
            current + (target - current) * coeff.clamp(0.0, 1.0)
        }
        SmootherKind::SlewRate { max_delta_per_sec } => {
            let max_step = max_delta_per_sec * dt_sec;
            let delta = (target - current).clamp(-max_step, max_step);
            current + delta
        }
    }
}

fn validate_waveform(waveform: LfoWaveform) -> Result<(), MidiCcLfoError> {
    match waveform {
        LfoWaveform::Pulse { duty } => {
            if !duty.is_finite() {
                return Err(MidiCcLfoError::NonFiniteParameter {
                    name: "脉冲占空比"
                });
            }
            if !(0.05..=0.95).contains(&duty) {
                return Err(MidiCcLfoError::InvalidPulseDuty { duty });
            }
        }
        LfoWaveform::Stepped { steps } => {
            if !(MIN_STEPPED_LEVELS..=MAX_STEPPED_LEVELS).contains(&steps) {
                return Err(MidiCcLfoError::InvalidSteppedLevels { steps });
            }
        }
        _ => {}
    }
    Ok(())
}

fn validate_range(
    name: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), MidiCcLfoError> {
    if !value.is_finite() {
        return Err(MidiCcLfoError::NonFiniteParameter { name });
    }
    if !(min..=max).contains(&value) {
        return Err(MidiCcLfoError::ParameterOutOfRange {
            name,
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn validate_bpm(bpm: f64) -> Result<(), MidiCcLfoError> {
    if !bpm.is_finite() {
        return Err(MidiCcLfoError::NonFiniteParameter { name: "速度" });
    }
    if !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(MidiCcLfoError::InvalidBpm { bpm });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), MidiCcLfoError> {
    if !sample_rate_hz.is_finite() {
        return Err(MidiCcLfoError::NonFiniteParameter { name: "采样率" });
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(MidiCcLfoError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}
