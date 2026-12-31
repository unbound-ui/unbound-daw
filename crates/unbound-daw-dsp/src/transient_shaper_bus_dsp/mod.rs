use std::f32::consts::PI;
use std::fmt;

pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
pub const MIN_SHAPER_GAIN_DB: f32 = -24.0;
pub const MAX_SHAPER_GAIN_DB: f32 = 24.0;
pub const MIN_FAST_ATTACK_MS: f32 = 0.1;
pub const MAX_FAST_ATTACK_MS: f32 = 100.0;
pub const DEFAULT_FAST_ATTACK_MS: f32 = 1.5;
pub const DEFAULT_FAST_RELEASE_MS: f32 = 45.0;
pub const MIN_SLOW_TIME_MS: f32 = 10.0;
pub const MAX_SLOW_TIME_MS: f32 = 2_000.0;
pub const DEFAULT_SLOW_TIME_MS: f32 = 160.0;
pub const MIN_SIDECHAIN_HPF_HZ: f32 = 20.0;
pub const MAX_SIDECHAIN_HPF_HZ: f32 = 2_000.0;
pub const DEFAULT_SIDECHAIN_HPF_HZ: f32 = 120.0;
pub const DEFAULT_GAIN_SMOOTH_MS: f32 = 0.6;
pub const SOFT_CLIP_THRESHOLD: f32 = 0.9;
pub const DETECTOR_FLOOR: f32 = 1.0e-6;
pub const DENORMAL_EPS: f32 = 1.0e-18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransientShaperError {
    InvalidSampleRate,
    InvalidAttackGain,
    InvalidSustainGain,
    InvalidFastAttackTime,
    InvalidSlowTime,
    InvalidStereoLink,
    InvalidMix,
    InvalidOutputTrim,
    InvalidSidechainHpf,
    MismatchedChannelLengths,
    OddInterleavedLength,
    NonFiniteInput,
}

impl TransientShaperError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidAttackGain => "起音瞬态增益必须为有限值且位于 -24.0 dB 至 +24.0 dB 之间",
            Self::InvalidSustainGain => "延音持续增益必须为有限值且位于 -24.0 dB 至 +24.0 dB 之间",
            Self::InvalidFastAttackTime => {
                "快包络起音时间必须为有限值且位于 0.1 ms 至 100.0 ms 之间"
            }
            Self::InvalidSlowTime => "慢包络跟踪时间必须为有限值且位于 10.0 ms 至 2000.0 ms 之间",
            Self::InvalidStereoLink => "立体声联动系数必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿比参数必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputTrim => "输出修剪增益必须为有限值且位于 -24.0 dB 至 +24.0 dB 之间",
            Self::InvalidSidechainHpf => {
                "侧链高通截止频率必须为有限值且位于 20.0 Hz 至 2000.0 Hz 之间"
            }
            Self::MismatchedChannelLengths => "左右声道音频缓冲长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲长度必须为偶数",
            Self::NonFiniteInput => "输入音频缓冲包含非有限采样值",
        }
    }
}

impl fmt::Display for TransientShaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for TransientShaperError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperConfig {
    pub sample_rate_hz: f32,
    pub attack_gain_db: f32,
    pub sustain_gain_db: f32,
    pub fast_attack_ms: f32,
    pub slow_time_ms: f32,
    pub stereo_link: f32,
    pub mix: f32,
    pub output_trim_db: f32,
    pub sidechain_hpf_hz: f32,
    pub sidechain_hpf_enabled: bool,
    pub soft_clip_enabled: bool,
    pub bypass: bool,
}

impl Default for TransientShaperConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            attack_gain_db: 0.0,
            sustain_gain_db: 0.0,
            fast_attack_ms: DEFAULT_FAST_ATTACK_MS,
            slow_time_ms: DEFAULT_SLOW_TIME_MS,
            stereo_link: 1.0,
            mix: 1.0,
            output_trim_db: 0.0,
            sidechain_hpf_hz: DEFAULT_SIDECHAIN_HPF_HZ,
            sidechain_hpf_enabled: true,
            soft_clip_enabled: false,
            bypass: false,
        }
    }
}

impl TransientShaperConfig {
    pub const fn drum_bus_punch(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            attack_gain_db: 6.0,
            sustain_gain_db: -3.0,
            fast_attack_ms: 1.2,
            slow_time_ms: 140.0,
            stereo_link: 1.0,
            mix: 1.0,
            output_trim_db: -1.5,
            sidechain_hpf_hz: 110.0,
            sidechain_hpf_enabled: true,
            soft_clip_enabled: true,
            bypass: false,
        }
    }

    pub const fn bus_glue_tame(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            attack_gain_db: -4.5,
            sustain_gain_db: 2.0,
            fast_attack_ms: 0.8,
            slow_time_ms: 180.0,
            stereo_link: 1.0,
            mix: 0.85,
            output_trim_db: 0.5,
            sidechain_hpf_hz: 90.0,
            sidechain_hpf_enabled: true,
            soft_clip_enabled: false,
            bypass: false,
        }
    }

    pub const fn room_sustain_bloom(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            attack_gain_db: -1.5,
            sustain_gain_db: 8.0,
            fast_attack_ms: 2.5,
            slow_time_ms: 240.0,
            stereo_link: 0.9,
            mix: 0.75,
            output_trim_db: -2.0,
            sidechain_hpf_hz: 150.0,
            sidechain_hpf_enabled: true,
            soft_clip_enabled: true,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), TransientShaperError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TransientShaperError::InvalidSampleRate);
        }
        if !self.attack_gain_db.is_finite()
            || self.attack_gain_db < MIN_SHAPER_GAIN_DB
            || self.attack_gain_db > MAX_SHAPER_GAIN_DB
        {
            return Err(TransientShaperError::InvalidAttackGain);
        }
        if !self.sustain_gain_db.is_finite()
            || self.sustain_gain_db < MIN_SHAPER_GAIN_DB
            || self.sustain_gain_db > MAX_SHAPER_GAIN_DB
        {
            return Err(TransientShaperError::InvalidSustainGain);
        }
        if !self.fast_attack_ms.is_finite()
            || self.fast_attack_ms < MIN_FAST_ATTACK_MS
            || self.fast_attack_ms > MAX_FAST_ATTACK_MS
        {
            return Err(TransientShaperError::InvalidFastAttackTime);
        }
        if !self.slow_time_ms.is_finite()
            || self.slow_time_ms < MIN_SLOW_TIME_MS
            || self.slow_time_ms > MAX_SLOW_TIME_MS
        {
            return Err(TransientShaperError::InvalidSlowTime);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(TransientShaperError::InvalidStereoLink);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TransientShaperError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_SHAPER_GAIN_DB
            || self.output_trim_db > MAX_SHAPER_GAIN_DB
        {
            return Err(TransientShaperError::InvalidOutputTrim);
        }
        if !self.sidechain_hpf_hz.is_finite()
            || self.sidechain_hpf_hz < MIN_SIDECHAIN_HPF_HZ
            || self.sidechain_hpf_hz > MAX_SIDECHAIN_HPF_HZ
        {
            return Err(TransientShaperError::InvalidSidechainHpf);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperTelemetry {
    pub last_attack_delta_db: f32,
    pub last_sustain_delta_db: f32,
    pub peak_attack_delta_abs_db: f32,
    pub peak_sustain_delta_abs_db: f32,
    pub peak_output_abs: f32,
    pub processed_frames: u64,
    pub soft_clipped_frames: u64,
}

impl Default for TransientShaperTelemetry {
    fn default() -> Self {
        Self {
            last_attack_delta_db: 0.0,
            last_sustain_delta_db: 0.0,
            peak_attack_delta_abs_db: 0.0,
            peak_sustain_delta_abs_db: 0.0,
            peak_output_abs: 0.0,
            processed_frames: 0,
            soft_clipped_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHighPass {
    alpha: f32,
    prev_in: f32,
    prev_out: f32,
}

impl OnePoleHighPass {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let mut filter = Self {
            alpha: 1.0,
            prev_in: 0.0,
            prev_out: 0.0,
        };
        filter.update(cutoff_hz, sample_rate_hz);
        filter
    }

    fn update(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        let max_cutoff = (sample_rate_hz * 0.45).max(MIN_SIDECHAIN_HPF_HZ);
        let clamped_hz = cutoff_hz.clamp(MIN_SIDECHAIN_HPF_HZ, max_cutoff);
        let omega = 2.0 * PI * clamped_hz / sample_rate_hz;
        self.alpha = 1.0 / (1.0 + omega);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let out = self.alpha * (self.prev_out + input - self.prev_in);
        let clean = flush_denormal(out);
        self.prev_in = input;
        self.prev_out = clean;
        clean
    }
}

#[derive(Debug, Clone, Copy)]
struct DualEnvelopePair {
    fast: f32,
    slow: f32,
    smoothed_delta_db: f32,
}

impl DualEnvelopePair {
    const fn new() -> Self {
        Self {
            fast: 0.0,
            slow: 0.0,
            smoothed_delta_db: 0.0,
        }
    }

    fn reset(&mut self) {
        self.fast = 0.0;
        self.slow = 0.0;
        self.smoothed_delta_db = 0.0;
    }

    fn advance(
        &mut self,
        level: f32,
        coeffs: &ShaperCoeffs,
        config: &TransientShaperConfig,
    ) -> (f32, f32, f32) {
        let fast_coeff = if level > self.fast {
            coeffs.fast_attack
        } else {
            coeffs.fast_release
        };
        self.fast = flush_denormal(fast_coeff * self.fast + (1.0 - fast_coeff) * level);

        let slow_coeff = if level > self.slow {
            coeffs.slow_attack
        } else {
            coeffs.slow_release
        };
        self.slow = flush_denormal(slow_coeff * self.slow + (1.0 - slow_coeff) * level);

        let denom = self.fast.max(self.slow) + DETECTOR_FLOOR;
        let diff = self.fast - self.slow;
        let attack_ratio = if diff > 0.0 {
            (diff / denom).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let sustain_ratio = if diff < 0.0 {
            (-diff / denom).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let attack_db = attack_ratio * config.attack_gain_db;
        let sustain_db = sustain_ratio * config.sustain_gain_db;
        let raw_delta_db = (attack_db + sustain_db).clamp(MIN_SHAPER_GAIN_DB, MAX_SHAPER_GAIN_DB);

        self.smoothed_delta_db = flush_denormal(
            coeffs.gain_smooth * self.smoothed_delta_db + (1.0 - coeffs.gain_smooth) * raw_delta_db,
        );

        let gain_linear = db_to_linear(self.smoothed_delta_db);
        (gain_linear, attack_db, sustain_db)
    }
}

#[derive(Debug, Clone, Copy)]
struct ShaperCoeffs {
    fast_attack: f32,
    fast_release: f32,
    slow_attack: f32,
    slow_release: f32,
    gain_smooth: f32,
    output_trim_linear: f32,
}

impl ShaperCoeffs {
    fn from_config(config: &TransientShaperConfig) -> Self {
        let fast_release_ms = (config.fast_attack_ms * 18.0)
            .max(DEFAULT_FAST_RELEASE_MS)
            .min(config.slow_time_ms * 0.75);
        let slow_attack_ms = (config.slow_time_ms * 0.18).max(config.fast_attack_ms * 4.0);
        let slow_release_ms = (config.slow_time_ms * 1.4).max(fast_release_ms * 1.5);
        Self {
            fast_attack: time_constant_ms(config.fast_attack_ms, config.sample_rate_hz),
            fast_release: time_constant_ms(fast_release_ms, config.sample_rate_hz),
            slow_attack: time_constant_ms(slow_attack_ms, config.sample_rate_hz),
            slow_release: time_constant_ms(slow_release_ms, config.sample_rate_hz),
            gain_smooth: time_constant_ms(DEFAULT_GAIN_SMOOTH_MS, config.sample_rate_hz),
            output_trim_linear: db_to_linear(config.output_trim_db),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TransientShaperBusDsp {
    config: TransientShaperConfig,
    coeffs: ShaperCoeffs,
    hpf_left: OnePoleHighPass,
    hpf_right: OnePoleHighPass,
    env_left: DualEnvelopePair,
    env_right: DualEnvelopePair,
    telemetry: TransientShaperTelemetry,
}

impl TransientShaperBusDsp {
    pub fn new(config: TransientShaperConfig) -> Result<Self, TransientShaperError> {
        config.validate()?;
        let coeffs = ShaperCoeffs::from_config(&config);
        Ok(Self {
            config,
            coeffs,
            hpf_left: OnePoleHighPass::new(config.sidechain_hpf_hz, config.sample_rate_hz),
            hpf_right: OnePoleHighPass::new(config.sidechain_hpf_hz, config.sample_rate_hz),
            env_left: DualEnvelopePair::new(),
            env_right: DualEnvelopePair::new(),
            telemetry: TransientShaperTelemetry::default(),
        })
    }

    pub const fn config(&self) -> TransientShaperConfig {
        self.config
    }

    pub fn set_config(
        &mut self,
        config: TransientShaperConfig,
    ) -> Result<(), TransientShaperError> {
        config.validate()?;
        let rate_changed = (self.config.sample_rate_hz - config.sample_rate_hz).abs() > 1.0e-3;
        self.config = config;
        self.coeffs = ShaperCoeffs::from_config(&config);
        self.hpf_left
            .update(config.sidechain_hpf_hz, config.sample_rate_hz);
        self.hpf_right
            .update(config.sidechain_hpf_hz, config.sample_rate_hz);
        if rate_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.hpf_left.reset();
        self.hpf_right.reset();
        self.env_left.reset();
        self.env_right.reset();
        self.telemetry = TransientShaperTelemetry::default();
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = TransientShaperTelemetry::default();
    }

    pub const fn telemetry(&self) -> TransientShaperTelemetry {
        self.telemetry
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);

        if self.config.bypass {
            self.telemetry.last_attack_delta_db = 0.0;
            self.telemetry.last_sustain_delta_db = 0.0;
            self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
            let peak = dry_l.abs().max(dry_r.abs());
            if peak > self.telemetry.peak_output_abs {
                self.telemetry.peak_output_abs = peak;
            }
            return (dry_l, dry_r);
        }

        let sc_l = if self.config.sidechain_hpf_enabled {
            self.hpf_left.process(dry_l)
        } else {
            dry_l
        };
        let sc_r = if self.config.sidechain_hpf_enabled {
            self.hpf_right.process(dry_r)
        } else {
            dry_r
        };

        let abs_l = sc_l.abs();
        let abs_r = sc_r.abs();
        let max_abs = abs_l.max(abs_r);
        let linked_l = abs_l + self.config.stereo_link * (max_abs - abs_l);
        let linked_r = abs_r + self.config.stereo_link * (max_abs - abs_r);

        let (gain_l, atk_l, sus_l) = self.env_left.advance(linked_l, &self.coeffs, &self.config);
        let (gain_r, atk_r, sus_r) = self.env_right.advance(linked_r, &self.coeffs, &self.config);

        let wet_l = dry_l * gain_l * self.coeffs.output_trim_linear;
        let wet_r = dry_r * gain_r * self.coeffs.output_trim_linear;

        let mix = self.config.mix;
        let mut out_l = dry_l + mix * (wet_l - dry_l);
        let mut out_r = dry_r + mix * (wet_r - dry_r);

        let mut clipped = false;
        if self.config.soft_clip_enabled {
            let (cl, was_l) = soft_clip_knee(out_l);
            let (cr, was_r) = soft_clip_knee(out_r);
            out_l = cl;
            out_r = cr;
            clipped = was_l || was_r;
        }

        let atk_delta = if atk_l.abs() >= atk_r.abs() {
            atk_l
        } else {
            atk_r
        };
        let sus_delta = if sus_l.abs() >= sus_r.abs() {
            sus_l
        } else {
            sus_r
        };

        self.telemetry.last_attack_delta_db = atk_delta;
        self.telemetry.last_sustain_delta_db = sus_delta;
        if atk_delta.abs() > self.telemetry.peak_attack_delta_abs_db {
            self.telemetry.peak_attack_delta_abs_db = atk_delta.abs();
        }
        if sus_delta.abs() > self.telemetry.peak_sustain_delta_abs_db {
            self.telemetry.peak_sustain_delta_abs_db = sus_delta.abs();
        }
        let peak_out = out_l.abs().max(out_r.abs());
        if peak_out > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = peak_out;
        }
        if clipped {
            self.telemetry.soft_clipped_frames =
                self.telemetry.soft_clipped_frames.saturating_add(1);
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        (flush_denormal(out_l), flush_denormal(out_r))
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TransientShaperError> {
        if left.len() != right.len() {
            return Err(TransientShaperError::MismatchedChannelLengths);
        }
        if left.iter().any(|s| !s.is_finite()) || right.iter().any(|s| !s.is_finite()) {
            return Err(TransientShaperError::NonFiniteInput);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), TransientShaperError> {
        if interleaved.len() % 2 != 0 {
            return Err(TransientShaperError::OddInterleavedLength);
        }
        if interleaved.iter().any(|s| !s.is_finite()) {
            return Err(TransientShaperError::NonFiniteInput);
        }
        for pair in interleaved.chunks_exact_mut(2) {
            let (out_l, out_r) = self.process_sample(pair[0], pair[1]);
            pair[0] = out_l;
            pair[1] = out_r;
        }
        Ok(())
    }
}

#[inline]
fn time_constant_ms(ms: f32, sample_rate_hz: f32) -> f32 {
    let seconds = (ms * 0.001).max(1.0e-5);
    (-1.0 / (seconds * sample_rate_hz))
        .exp()
        .clamp(0.0, 0.99999)
}

#[inline]
fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db * 0.05)
}

#[inline]
fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}

#[inline]
fn flush_denormal(value: f32) -> f32 {
    if value.abs() < DENORMAL_EPS {
        0.0
    } else {
        value
    }
}

#[inline]
fn soft_clip_knee(sample: f32) -> (f32, bool) {
    let abs = sample.abs();
    if abs <= SOFT_CLIP_THRESHOLD {
        return (sample, false);
    }
    let sign = if sample < 0.0 { -1.0 } else { 1.0 };
    let excess = (abs - SOFT_CLIP_THRESHOLD) / (1.0 - SOFT_CLIP_THRESHOLD);
    let shaped = SOFT_CLIP_THRESHOLD + (1.0 - SOFT_CLIP_THRESHOLD) * excess.tanh();
    (sign * shaped, true)
}

#[cfg(test)]
mod tests;
