#![cfg_attr(not(test), no_std)]

use core::fmt;

const REF_SAMPLE_RATE_HZ: f64 = 29761.0;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192000.0;
const MAX_PRE_DELAY_MS: f32 = 25.0;
const MIN_BANDWIDTH: f32 = 0.0001;
const MAX_DIFFUSION: f32 = 0.95;
const MAX_OUTPUT_GAIN: f32 = 4.0;
const MAX_STEREO_OFFSET: usize = 64;
const PRE_DELAY_CAPACITY: usize = 4800;
const STAGE_COUNT: usize = 4;
const REF_DELAYS: [f64; STAGE_COUNT] = [142.0, 107.0, 379.0, 277.0];
const STAGE_1_CAPACITY: usize = 1024;
const STAGE_2_CAPACITY: usize = 768;
const STAGE_3_CAPACITY: usize = 2560;
const STAGE_4_CAPACITY: usize = 1920;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DattorroDiffuserError {
    InvalidSampleRate,
    InvalidPreDelay,
    InvalidBandwidth,
    InvalidDiffusionStage1,
    InvalidDiffusionStage2,
    InvalidMix,
    InvalidOutputGain,
    InvalidStereoOffset,
    ChannelLengthMismatch,
    EmptyBuffer,
}

impl DattorroDiffuserError {
    pub fn as_str_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 192000 Hz 且为有限值",
            Self::InvalidPreDelay => "预延迟时间无效，必须在 0 至 25 ms 且为有限值",
            Self::InvalidBandwidth => "带宽预滤波系数无效，必须在 0.0001 至 1.0 且为有限值",
            Self::InvalidDiffusionStage1 => "第一组全通扩散系数无效，必须在 0.0 至 0.95 且为有限值",
            Self::InvalidDiffusionStage2 => "第二组全通扩散系数无效，必须在 0.0 至 0.95 且为有限值",
            Self::InvalidMix => "干湿混合比无效，必须在 0.0 至 1.0 且为有限值",
            Self::InvalidOutputGain => "输出增益无效，必须在 0.0 至 4.0 且为有限值",
            Self::InvalidStereoOffset => "立体声偏移采样数超出范围，必须在 0 至 64 之间",
            Self::ChannelLengthMismatch => "左右声道缓冲区长度不一致",
            Self::EmptyBuffer => "音频处理缓冲区不能为空",
        }
    }
}

impl fmt::Display for DattorroDiffuserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DattorroDiffuserConfig {
    pub sample_rate_hz: f32,
    pub pre_delay_ms: f32,
    pub bandwidth: f32,
    pub diffusion_1: f32,
    pub diffusion_2: f32,
    pub mix: f32,
    pub output_gain: f32,
    pub stereo_offset_samples: usize,
    pub bypassed: bool,
}

impl Default for DattorroDiffuserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            pre_delay_ms: 0.0,
            bandwidth: 0.85,
            diffusion_1: 0.75,
            diffusion_2: 0.625,
            mix: 1.0,
            output_gain: 1.0,
            stereo_offset_samples: 11,
            bypassed: false,
        }
    }
}

impl DattorroDiffuserConfig {
    pub fn validate(&self) -> Result<(), DattorroDiffuserError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DattorroDiffuserError::InvalidSampleRate);
        }
        if !self.pre_delay_ms.is_finite()
            || self.pre_delay_ms < 0.0
            || self.pre_delay_ms > MAX_PRE_DELAY_MS
        {
            return Err(DattorroDiffuserError::InvalidPreDelay);
        }
        if !self.bandwidth.is_finite() || self.bandwidth < MIN_BANDWIDTH || self.bandwidth > 1.0 {
            return Err(DattorroDiffuserError::InvalidBandwidth);
        }
        if !self.diffusion_1.is_finite()
            || self.diffusion_1 < 0.0
            || self.diffusion_1 > MAX_DIFFUSION
        {
            return Err(DattorroDiffuserError::InvalidDiffusionStage1);
        }
        if !self.diffusion_2.is_finite()
            || self.diffusion_2 < 0.0
            || self.diffusion_2 > MAX_DIFFUSION
        {
            return Err(DattorroDiffuserError::InvalidDiffusionStage2);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(DattorroDiffuserError::InvalidMix);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(DattorroDiffuserError::InvalidOutputGain);
        }
        if self.stereo_offset_samples > MAX_STEREO_OFFSET {
            return Err(DattorroDiffuserError::InvalidStereoOffset);
        }
        Ok(())
    }

    pub fn compute_pre_delay_samples(&self) -> usize {
        let raw = (self.pre_delay_ms as f64) * (self.sample_rate_hz as f64) * 0.001;
        clamp_usize(round_positive(raw), 0, PRE_DELAY_CAPACITY)
    }

    pub fn compute_stage_delays(&self, extra_offset: usize) -> [usize; STAGE_COUNT] {
        let scale = (self.sample_rate_hz as f64) / REF_SAMPLE_RATE_HZ;
        let d0 = clamp_usize(
            round_positive(REF_DELAYS[0] * scale) + extra_offset,
            1,
            STAGE_1_CAPACITY,
        );
        let d1 = clamp_usize(
            round_positive(REF_DELAYS[1] * scale) + extra_offset,
            1,
            STAGE_2_CAPACITY,
        );
        let d2 = clamp_usize(
            round_positive(REF_DELAYS[2] * scale) + extra_offset,
            1,
            STAGE_3_CAPACITY,
        );
        let d3 = clamp_usize(
            round_positive(REF_DELAYS[3] * scale) + extra_offset,
            1,
            STAGE_4_CAPACITY,
        );
        [d0, d1, d2, d3]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DattorroDiffuserTelemetry {
    pub effective_delays: [usize; STAGE_COUNT],
    pub pre_delay_samples: usize,
    pub peak_in: f32,
    pub peak_out: f32,
    pub rms_in: f32,
    pub rms_out: f32,
    pub processed_frames: u64,
    pub denormal_flushed_count: u64,
    pub non_finite_replaced_count: u64,
}

impl Default for DattorroDiffuserTelemetry {
    fn default() -> Self {
        Self {
            effective_delays: [142, 107, 379, 277],
            pre_delay_samples: 0,
            peak_in: 0.0,
            peak_out: 0.0,
            rms_in: 0.0,
            rms_out: 0.0,
            processed_frames: 0,
            denormal_flushed_count: 0,
            non_finite_replaced_count: 0,
        }
    }
}

#[derive(Debug, Clone)]
struct OnePoleBandwidthFilter {
    state: f32,
    bandwidth: f32,
}

impl OnePoleBandwidthFilter {
    fn new(bandwidth: f32) -> Self {
        Self {
            state: 0.0,
            bandwidth: clamp_f32(bandwidth, MIN_BANDWIDTH, 1.0),
        }
    }

    fn set_bandwidth(&mut self, bandwidth: f32) {
        self.bandwidth = clamp_f32(bandwidth, MIN_BANDWIDTH, 1.0);
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f32) -> (f32, bool) {
        let raw = self.bandwidth * input + (1.0 - self.bandwidth) * self.state;
        let (clean, flushed) = flush_denormal(raw);
        self.state = clean;
        (clean, flushed)
    }
}

#[derive(Debug, Clone)]
struct FixedDelayLine<const N: usize> {
    buffer: [f32; N],
    write_pos: usize,
    delay_samples: usize,
}

impl<const N: usize> FixedDelayLine<N> {
    fn new(delay_samples: usize) -> Self {
        Self {
            buffer: [0.0; N],
            write_pos: 0,
            delay_samples: clamp_usize(delay_samples, 0, N),
        }
    }

    fn set_delay(&mut self, delay_samples: usize) {
        self.delay_samples = clamp_usize(delay_samples, 0, N);
    }

    fn reset(&mut self) {
        let mut idx = 0;
        while idx < N {
            self.buffer[idx] = 0.0;
            idx += 1;
        }
        self.write_pos = 0;
    }

    fn process(&mut self, input: f32) -> f32 {
        if self.delay_samples == 0 || N == 0 {
            return input;
        }
        let read_pos = (self.write_pos + N - self.delay_samples) % N;
        let delayed = self.buffer[read_pos];
        self.buffer[self.write_pos] = input;
        self.write_pos += 1;
        if self.write_pos >= N {
            self.write_pos = 0;
        }
        delayed
    }
}

#[derive(Debug, Clone)]
struct FixedAllpassStage<const N: usize> {
    buffer: [f32; N],
    write_pos: usize,
    delay_samples: usize,
    gain: f32,
}

impl<const N: usize> FixedAllpassStage<N> {
    fn new(delay_samples: usize, gain: f32) -> Self {
        Self {
            buffer: [0.0; N],
            write_pos: 0,
            delay_samples: clamp_usize(delay_samples, 1, N),
            gain: clamp_f32(gain, 0.0, MAX_DIFFUSION),
        }
    }

    fn configure(&mut self, delay_samples: usize, gain: f32) {
        self.delay_samples = clamp_usize(delay_samples, 1, N);
        self.gain = clamp_f32(gain, 0.0, MAX_DIFFUSION);
    }

    fn reset(&mut self) {
        let mut idx = 0;
        while idx < N {
            self.buffer[idx] = 0.0;
            idx += 1;
        }
        self.write_pos = 0;
    }

    fn process(&mut self, input: f32) -> (f32, bool) {
        let read_pos = (self.write_pos + N - self.delay_samples) % N;
        let delayed = self.buffer[read_pos];
        let v_raw = input - self.gain * delayed;
        let (v, f1) = flush_denormal(v_raw);
        let y_raw = self.gain * v + delayed;
        let (y, f2) = flush_denormal(y_raw);
        self.buffer[self.write_pos] = v;
        self.write_pos += 1;
        if self.write_pos >= N {
            self.write_pos = 0;
        }
        (y, f1 || f2)
    }
}

#[derive(Debug, Clone)]
pub struct DattorroDiffuserChain {
    config: DattorroDiffuserConfig,
    pre_delay: FixedDelayLine<PRE_DELAY_CAPACITY>,
    bw_filter: OnePoleBandwidthFilter,
    stage1: FixedAllpassStage<STAGE_1_CAPACITY>,
    stage2: FixedAllpassStage<STAGE_2_CAPACITY>,
    stage3: FixedAllpassStage<STAGE_3_CAPACITY>,
    stage4: FixedAllpassStage<STAGE_4_CAPACITY>,
    telemetry: DattorroDiffuserTelemetry,
    sum_sq_in: f64,
    sum_sq_out: f64,
}

impl DattorroDiffuserChain {
    pub fn new(config: DattorroDiffuserConfig) -> Result<Self, DattorroDiffuserError> {
        Self::new_with_offset(config, 0)
    }

    fn new_with_offset(
        config: DattorroDiffuserConfig,
        extra_offset: usize,
    ) -> Result<Self, DattorroDiffuserError> {
        config.validate()?;
        let pre_delay_samples = config.compute_pre_delay_samples();
        let delays = config.compute_stage_delays(extra_offset);
        let mut telemetry = DattorroDiffuserTelemetry::default();
        telemetry.effective_delays = delays;
        telemetry.pre_delay_samples = pre_delay_samples;
        Ok(Self {
            config,
            pre_delay: FixedDelayLine::new(pre_delay_samples),
            bw_filter: OnePoleBandwidthFilter::new(config.bandwidth),
            stage1: FixedAllpassStage::new(delays[0], config.diffusion_1),
            stage2: FixedAllpassStage::new(delays[1], config.diffusion_1),
            stage3: FixedAllpassStage::new(delays[2], config.diffusion_2),
            stage4: FixedAllpassStage::new(delays[3], config.diffusion_2),
            telemetry,
            sum_sq_in: 0.0,
            sum_sq_out: 0.0,
        })
    }

    pub fn update_config(
        &mut self,
        config: DattorroDiffuserConfig,
    ) -> Result<(), DattorroDiffuserError> {
        self.update_config_with_offset(config, 0)
    }

    fn update_config_with_offset(
        &mut self,
        config: DattorroDiffuserConfig,
        extra_offset: usize,
    ) -> Result<(), DattorroDiffuserError> {
        config.validate()?;
        let pre_delay_samples = config.compute_pre_delay_samples();
        let delays = config.compute_stage_delays(extra_offset);
        self.pre_delay.set_delay(pre_delay_samples);
        self.bw_filter.set_bandwidth(config.bandwidth);
        self.stage1.configure(delays[0], config.diffusion_1);
        self.stage2.configure(delays[1], config.diffusion_1);
        self.stage3.configure(delays[2], config.diffusion_2);
        self.stage4.configure(delays[3], config.diffusion_2);
        self.config = config;
        self.telemetry.effective_delays = delays;
        self.telemetry.pre_delay_samples = pre_delay_samples;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.pre_delay.reset();
        self.bw_filter.reset();
        self.stage1.reset();
        self.stage2.reset();
        self.stage3.reset();
        self.stage4.reset();
        let delays = self.telemetry.effective_delays;
        let pre_delay_samples = self.telemetry.pre_delay_samples;
        self.telemetry = DattorroDiffuserTelemetry::default();
        self.telemetry.effective_delays = delays;
        self.telemetry.pre_delay_samples = pre_delay_samples;
        self.sum_sq_in = 0.0;
        self.sum_sq_out = 0.0;
    }

    pub fn config(&self) -> DattorroDiffuserConfig {
        self.config
    }

    pub fn telemetry(&self) -> DattorroDiffuserTelemetry {
        let mut snap = self.telemetry;
        if snap.processed_frames > 0 {
            let n = snap.processed_frames as f64;
            snap.rms_in = sqrt_f64(self.sum_sq_in / n) as f32;
            snap.rms_out = sqrt_f64(self.sum_sq_out / n) as f32;
        }
        snap
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let (dry, replaced_in, flushed_in) = sanitize_sample(input);
        if replaced_in {
            self.telemetry.non_finite_replaced_count += 1;
        }
        if flushed_in {
            self.telemetry.denormal_flushed_count += 1;
        }

        let abs_in = abs_f32(dry);
        if abs_in > self.telemetry.peak_in {
            self.telemetry.peak_in = abs_in;
        }
        self.sum_sq_in += (dry as f64) * (dry as f64);

        let output = if self.config.bypassed {
            dry
        } else {
            let delayed = self.pre_delay.process(dry);
            let (filtered, f0) = self.bw_filter.process(delayed);
            let (s1, f1) = self.stage1.process(filtered);
            let (s2, f2) = self.stage2.process(s1);
            let (s3, f3) = self.stage3.process(s2);
            let (s4, f4) = self.stage4.process(s3);
            if f0 || f1 || f2 || f3 || f4 {
                self.telemetry.denormal_flushed_count += 1;
            }
            let wet = s4;
            let blended =
                (dry * (1.0 - self.config.mix) + wet * self.config.mix) * self.config.output_gain;
            let (clean_out, replaced_out, flushed_out) = sanitize_sample(blended);
            if replaced_out {
                self.telemetry.non_finite_replaced_count += 1;
            }
            if flushed_out {
                self.telemetry.denormal_flushed_count += 1;
            }
            clean_out
        };

        let abs_out = abs_f32(output);
        if abs_out > self.telemetry.peak_out {
            self.telemetry.peak_out = abs_out;
        }
        self.sum_sq_out += (output as f64) * (output as f64);
        self.telemetry.processed_frames += 1;
        output
    }

    pub fn process_block(&mut self, samples: &mut [f32]) -> Result<(), DattorroDiffuserError> {
        if samples.is_empty() {
            return Err(DattorroDiffuserError::EmptyBuffer);
        }
        for sample in samples.iter_mut() {
            *sample = self.process_sample(*sample);
        }
        Ok(())
    }

    pub fn total_allpass_delay_samples(&self) -> usize {
        let d = self.telemetry.effective_delays;
        d[0] + d[1] + d[2] + d[3]
    }
}

#[derive(Debug, Clone)]
pub struct DattorroDiffuserStereo {
    left: DattorroDiffuserChain,
    right: DattorroDiffuserChain,
}

impl DattorroDiffuserStereo {
    pub fn new(config: DattorroDiffuserConfig) -> Result<Self, DattorroDiffuserError> {
        let left = DattorroDiffuserChain::new_with_offset(config, 0)?;
        let right = DattorroDiffuserChain::new_with_offset(config, config.stereo_offset_samples)?;
        Ok(Self { left, right })
    }

    pub fn update_config(
        &mut self,
        config: DattorroDiffuserConfig,
    ) -> Result<(), DattorroDiffuserError> {
        config.validate()?;
        self.left.update_config_with_offset(config, 0)?;
        self.right
            .update_config_with_offset(config, config.stereo_offset_samples)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let l = self.left.process_sample(left_in);
        let r = self.right.process_sample(right_in);
        (l, r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DattorroDiffuserError> {
        if left.is_empty() || right.is_empty() {
            return Err(DattorroDiffuserError::EmptyBuffer);
        }
        if left.len() != right.len() {
            return Err(DattorroDiffuserError::ChannelLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (l, r) = self.process_frame(left[idx], right[idx]);
            left[idx] = l;
            right[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    pub fn left_telemetry(&self) -> DattorroDiffuserTelemetry {
        self.left.telemetry()
    }

    pub fn right_telemetry(&self) -> DattorroDiffuserTelemetry {
        self.right.telemetry()
    }
}

fn abs_f32(value: f32) -> f32 {
    if value < 0.0 { -value } else { value }
}

fn clamp_f32(value: f32, low: f32, high: f32) -> f32 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

fn clamp_usize(value: usize, low: usize, high: usize) -> usize {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

fn round_positive(value: f64) -> usize {
    if !value.is_finite() || value <= 0.0 {
        0
    } else {
        (value + 0.5) as usize
    }
}

fn flush_denormal(value: f32) -> (f32, bool) {
    if abs_f32(value) < DENORMAL_THRESHOLD && value != 0.0 {
        (0.0, true)
    } else {
        (value, false)
    }
}

fn sanitize_sample(value: f32) -> (f32, bool, bool) {
    if !value.is_finite() {
        return (0.0, true, false);
    }
    let (clean, flushed) = flush_denormal(value);
    (clean, false, flushed)
}

fn sqrt_f64(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    let mut guess = if value >= 1.0 { value * 0.5 } else { 1.0 };
    let mut iter = 0;
    while iter < 16 {
        let next = 0.5 * (guess + value / guess);
        if (next - guess) == 0.0 {
            break;
        }
        guess = next;
        iter += 1;
    }
    guess
}

#[cfg(test)]
mod tests;
