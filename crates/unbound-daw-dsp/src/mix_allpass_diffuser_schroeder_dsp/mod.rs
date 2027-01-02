#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MAX_STAGES: usize = 8;
const MAX_DELAY_SAMPLES: usize = 4096;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_FEEDBACK_GAIN: f32 = -0.95;
const MAX_FEEDBACK_GAIN: f32 = 0.95;
const MIN_SPREAD_RATIO: f64 = 1.05;
const MAX_SPREAD_RATIO: f64 = 4.0;
const DENORMAL_EPS: f32 = 1.0e-20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchroederDiffuserError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidFeedbackGain,
    InvalidMix,
    InvalidDelaySamples,
    NonPrimeDelay,
    DuplicateDelay,
    InvalidSpreadRatio,
    InvalidStageIndex,
    DelayOverflow,
}

impl SchroederDiffuserError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidStageCount => "全通级联级数必须位于 1 至 8 之间",
            Self::InvalidFeedbackGain => "全通反馈系数必须为有限值且绝对值不超过 0.95",
            Self::InvalidMix => "干湿比必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidDelaySamples => "延迟采样点必须位于 1 至 4096 之间",
            Self::NonPrimeDelay => "级联延迟采样点必须为素数",
            Self::DuplicateDelay => "级联延迟采样点不能重复",
            Self::InvalidSpreadRatio => "延迟素数比扩展系数必须为有限值且位于 1.05 至 4.0 之间",
            Self::InvalidStageIndex => "级联级索引超出当前有效级数范围",
            Self::DelayOverflow => "计算得到的素数延迟采样点超出最大缓冲上限 4096",
        }
    }
}

impl fmt::Display for SchroederDiffuserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for SchroederDiffuserError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DelayRatioReport {
    pub stage_count: usize,
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub pairwise_coprime: bool,
    pub all_prime: bool,
}

pub fn is_prime(n: usize) -> bool {
    if n < 2 {
        return false;
    }
    if n == 2 || n == 3 {
        return true;
    }
    if n % 2 == 0 || n % 3 == 0 {
        return false;
    }
    let mut d = 5usize;
    while let Some(sq) = d.checked_mul(d) {
        if sq > n {
            break;
        }
        if n % d == 0 || n % (d + 2) == 0 {
            return false;
        }
        d += 6;
    }
    true
}

pub fn gcd_usize(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

pub fn next_prime_at_least(start: usize) -> Option<usize> {
    if start > MAX_DELAY_SAMPLES {
        return None;
    }
    let mut candidate = if start < 2 { 2 } else { start };
    while candidate <= MAX_DELAY_SAMPLES {
        if is_prime(candidate) {
            return Some(candidate);
        }
        candidate = candidate.checked_add(1)?;
    }
    None
}

pub fn are_pairwise_coprime(delays: &[usize]) -> bool {
    let mut i = 0usize;
    while i < delays.len() {
        if delays[i] == 0 {
            return false;
        }
        let mut j = i + 1;
        while j < delays.len() {
            if gcd_usize(delays[i], delays[j]) != 1 {
                return false;
            }
            j += 1;
        }
        i += 1;
    }
    true
}

pub fn analyze_prime_ratios(delays: &[usize]) -> Result<DelayRatioReport, SchroederDiffuserError> {
    if delays.is_empty() || delays.len() > MAX_STAGES {
        return Err(SchroederDiffuserError::InvalidStageCount);
    }
    let mut all_prime = true;
    let mut i = 0usize;
    while i < delays.len() {
        let d = delays[i];
        if d == 0 || d > MAX_DELAY_SAMPLES {
            return Err(SchroederDiffuserError::InvalidDelaySamples);
        }
        if !is_prime(d) {
            all_prime = false;
        }
        let mut j = i + 1;
        while j < delays.len() {
            if delays[j] == d {
                return Err(SchroederDiffuserError::DuplicateDelay);
            }
            j += 1;
        }
        i += 1;
    }

    let mut sorted = [0usize; MAX_STAGES];
    let mut k = 0usize;
    while k < delays.len() {
        sorted[k] = delays[k];
        k += 1;
    }
    let count = delays.len();
    let mut a = 0usize;
    while a < count {
        let mut b = a + 1;
        while b < count {
            if sorted[b] < sorted[a] {
                sorted.swap(a, b);
            }
            b += 1;
        }
        a += 1;
    }

    let mut min_ratio = 1.0_f64;
    let mut max_ratio = 1.0_f64;
    if count >= 2 {
        min_ratio = f64::MAX;
        max_ratio = 0.0;
        let mut idx = 0usize;
        while idx + 1 < count {
            let ratio = sorted[idx + 1] as f64 / sorted[idx] as f64;
            if ratio < min_ratio {
                min_ratio = ratio;
            }
            if ratio > max_ratio {
                max_ratio = ratio;
            }
            idx += 1;
        }
    }

    Ok(DelayRatioReport {
        stage_count: count,
        min_ratio,
        max_ratio,
        pairwise_coprime: are_pairwise_coprime(delays),
        all_prime,
    })
}

pub fn compute_prime_delay_schedule(
    base_delay_samples: usize,
    stage_count: usize,
    spread_ratio: f64,
) -> Result<[usize; MAX_STAGES], SchroederDiffuserError> {
    if stage_count == 0 || stage_count > MAX_STAGES {
        return Err(SchroederDiffuserError::InvalidStageCount);
    }
    if base_delay_samples == 0 || base_delay_samples > MAX_DELAY_SAMPLES {
        return Err(SchroederDiffuserError::InvalidDelaySamples);
    }
    if !spread_ratio.is_finite()
        || spread_ratio < MIN_SPREAD_RATIO
        || spread_ratio > MAX_SPREAD_RATIO
    {
        return Err(SchroederDiffuserError::InvalidSpreadRatio);
    }

    let mut schedule = [0usize; MAX_STAGES];
    let mut target = base_delay_samples as f64;
    let mut prev = 0usize;
    let mut i = 0usize;
    while i < stage_count {
        let rounded = (target + 0.5) as usize;
        let start = if rounded <= prev {
            prev.saturating_add(1)
        } else {
            rounded
        };
        let prime = next_prime_at_least(start).ok_or(SchroederDiffuserError::DelayOverflow)?;
        schedule[i] = prime;
        prev = prime;
        target = (prime as f64) * spread_ratio;
        i += 1;
    }

    Ok(schedule)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SchroederDiffuserConfig {
    pub sample_rate_hz: f64,
    pub stage_count: usize,
    pub delays_samples: [usize; MAX_STAGES],
    pub gains: [f32; MAX_STAGES],
    pub wet_mix: f32,
}

impl SchroederDiffuserConfig {
    pub fn new_prime_cascade(
        sample_rate_hz: f64,
        stage_count: usize,
        base_delay_samples: usize,
        spread_ratio: f64,
        feedback_gain: f32,
        wet_mix: f32,
    ) -> Result<Self, SchroederDiffuserError> {
        let delays_samples =
            compute_prime_delay_schedule(base_delay_samples, stage_count, spread_ratio)?;
        let mut gains = [0.0_f32; MAX_STAGES];
        let mut i = 0usize;
        while i < stage_count {
            gains[i] = feedback_gain;
            i += 1;
        }
        let config = Self {
            sample_rate_hz,
            stage_count,
            delays_samples,
            gains,
            wet_mix,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), SchroederDiffuserError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SchroederDiffuserError::InvalidSampleRate);
        }
        if self.stage_count == 0 || self.stage_count > MAX_STAGES {
            return Err(SchroederDiffuserError::InvalidStageCount);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(SchroederDiffuserError::InvalidMix);
        }

        let mut i = 0usize;
        while i < self.stage_count {
            let delay = self.delays_samples[i];
            if delay == 0 || delay > MAX_DELAY_SAMPLES {
                return Err(SchroederDiffuserError::InvalidDelaySamples);
            }
            if !is_prime(delay) {
                return Err(SchroederDiffuserError::NonPrimeDelay);
            }
            let mut j = i + 1;
            while j < self.stage_count {
                if self.delays_samples[j] == delay {
                    return Err(SchroederDiffuserError::DuplicateDelay);
                }
                j += 1;
            }
            let gain = self.gains[i];
            if !gain.is_finite() || gain < MIN_FEEDBACK_GAIN || gain > MAX_FEEDBACK_GAIN {
                return Err(SchroederDiffuserError::InvalidFeedbackGain);
            }
            i += 1;
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
struct AllpassStage {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_index: usize,
    delay_samples: usize,
    gain: f32,
}

impl AllpassStage {
    fn empty() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_index: 0,
            delay_samples: 1,
            gain: 0.0,
        }
    }

    fn configure(&mut self, delay_samples: usize, gain: f32) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_index = 0;
        self.delay_samples = delay_samples;
        self.gain = gain;
    }

    fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_index = 0;
    }

    fn process_sample(&mut self, input: f32) -> f32 {
        let safe_input = if input.is_finite() { input } else { 0.0 };
        let read_index = if self.write_index >= self.delay_samples {
            self.write_index - self.delay_samples
        } else {
            self.write_index + MAX_DELAY_SAMPLES - self.delay_samples
        };
        let delayed = self.buffer[read_index];
        let state = safe_input - self.gain * delayed;
        let flushed = if state.abs() < DENORMAL_EPS {
            0.0
        } else {
            state
        };
        self.buffer[self.write_index] = flushed;
        self.write_index += 1;
        if self.write_index >= MAX_DELAY_SAMPLES {
            self.write_index = 0;
        }
        let output = self.gain * flushed + delayed;
        if output.abs() < DENORMAL_EPS || !output.is_finite() {
            0.0
        } else {
            output
        }
    }
}

#[derive(Clone, Debug)]
pub struct SchroederDiffuserNetwork {
    sample_rate_hz: f64,
    stage_count: usize,
    stages: [AllpassStage; MAX_STAGES],
    delays_samples: [usize; MAX_STAGES],
    wet_mix: f32,
}

impl SchroederDiffuserNetwork {
    pub fn new(config: SchroederDiffuserConfig) -> Result<Self, SchroederDiffuserError> {
        config.validate()?;
        let mut stages = [
            AllpassStage::empty(),
            AllpassStage::empty(),
            AllpassStage::empty(),
            AllpassStage::empty(),
            AllpassStage::empty(),
            AllpassStage::empty(),
            AllpassStage::empty(),
            AllpassStage::empty(),
        ];
        let mut i = 0usize;
        while i < config.stage_count {
            stages[i].configure(config.delays_samples[i], config.gains[i]);
            i += 1;
        }
        Ok(Self {
            sample_rate_hz: config.sample_rate_hz,
            stage_count: config.stage_count,
            stages,
            delays_samples: config.delays_samples,
            wet_mix: config.wet_mix,
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn active_stage_count(&self) -> usize {
        self.stage_count
    }

    pub fn total_delay_samples(&self) -> usize {
        let mut sum = 0usize;
        let mut i = 0usize;
        while i < self.stage_count {
            sum += self.delays_samples[i];
            i += 1;
        }
        sum
    }

    pub fn wet_mix(&self) -> f32 {
        self.wet_mix
    }

    pub fn set_wet_mix(&mut self, wet_mix: f32) -> Result<(), SchroederDiffuserError> {
        if !wet_mix.is_finite() || wet_mix < 0.0 || wet_mix > 1.0 {
            return Err(SchroederDiffuserError::InvalidMix);
        }
        self.wet_mix = wet_mix;
        Ok(())
    }

    pub fn set_stage_gain(
        &mut self,
        stage_index: usize,
        gain: f32,
    ) -> Result<(), SchroederDiffuserError> {
        if stage_index >= self.stage_count {
            return Err(SchroederDiffuserError::InvalidStageIndex);
        }
        if !gain.is_finite() || gain < MIN_FEEDBACK_GAIN || gain > MAX_FEEDBACK_GAIN {
            return Err(SchroederDiffuserError::InvalidFeedbackGain);
        }
        self.stages[stage_index].gain = gain;
        Ok(())
    }

    pub fn delay_ratio_report(&self) -> Result<DelayRatioReport, SchroederDiffuserError> {
        analyze_prime_ratios(&self.delays_samples[..self.stage_count])
    }

    pub fn reset(&mut self) {
        let mut i = 0usize;
        while i < self.stage_count {
            self.stages[i].reset();
            i += 1;
        }
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let dry = if input.is_finite() { input } else { 0.0 };
        let mut signal = dry;
        let mut i = 0usize;
        while i < self.stage_count {
            signal = self.stages[i].process_sample(signal);
            i += 1;
        }
        dry * (1.0 - self.wet_mix) + signal * self.wet_mix
    }

    pub fn process_block_in_place(&mut self, samples: &mut [f32]) {
        for sample in samples.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

#[cfg(test)]
mod tests;
