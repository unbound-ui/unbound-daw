#![cfg_attr(not(test), no_std)]

use core::fmt;

const DELAY_BUFFER_CAPACITY: usize = 8192;
const DELAY_BUFFER_MASK: usize = DELAY_BUFFER_CAPACITY - 1;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_DELAY_MS: f32 = 0.1;
const MAX_DELAY_MS: f32 = 35.0;
const MIN_AIR_DAMPING_HZ: f32 = 500.0;
const MIN_LOW_BYPASS_HZ: f32 = 20.0;
const MAX_LOW_BYPASS_HZ: f32 = 1_000.0;
const MIN_SMOOTHING_MS: f32 = 0.5;
const MAX_SMOOTHING_MS: f32 = 200.0;
const MAX_GUARD_ATTENUATION: f32 = 0.85;
const EPSILON: f32 = 1.0e-12;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HaasSide {
    Left,
    Right,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    Hermite,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HaasCombGuardError {
    InvalidSampleRate,
    InvalidDelayMs,
    InvalidAirDampingHz,
    InvalidLowBypassHz,
    InvalidUnitRange,
    InvalidSmoothingMs,
    ChannelLengthMismatch,
    EmptyBlock,
}

impl fmt::Display for HaasCombGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 192000 Hz 之间",
            Self::InvalidDelayMs => "哈斯延迟时间必须为有限值且位于 0.1 ms 至 35.0 ms 之间",
            Self::InvalidAirDampingHz => {
                "高频空气吸收低通截止频率必须为有限值且位于 500 Hz 至奈奎斯特频率的 0.45 倍之间"
            }
            Self::InvalidLowBypassHz => {
                "低频旁通分频点必须为有限值且位于 20 Hz 至 1000 Hz 之间且低于奈奎斯特频率的 0.45 倍"
            }
            Self::InvalidUnitRange => "归一化参数必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidSmoothingMs => {
                "参数平滑时间常数必须为有限值且位于 0.5 ms 至 200.0 ms 之间"
            }
            Self::ChannelLengthMismatch => "左右声道输入缓冲长度不一致",
            Self::EmptyBlock => "音频处理块长度不能为零",
        };
        f.write_str(message)
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct HaasCombGuardConfig {
    pub sample_rate_hz: f32,
    pub delayed_side: HaasSide,
    pub interpolation: InterpolationMode,
    pub delay_ms: f32,
    pub wet_mix: f32,
    pub haas_gain: f32,
    pub air_damping_hz: f32,
    pub air_damping_amount: f32,
    pub low_bypass_enabled: bool,
    pub low_bypass_hz: f32,
    pub comb_guard_threshold: f32,
    pub comb_guard_strength: f32,
    pub smoothing_ms: f32,
}

impl Default for HaasCombGuardConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            delayed_side: HaasSide::Right,
            interpolation: InterpolationMode::Hermite,
            delay_ms: 8.0,
            wet_mix: 1.0,
            haas_gain: 1.0,
            air_damping_hz: 6_500.0,
            air_damping_amount: 0.35,
            low_bypass_enabled: true,
            low_bypass_hz: 180.0,
            comb_guard_threshold: 0.25,
            comb_guard_strength: 0.8,
            smoothing_ms: 12.0,
        }
    }
}

impl HaasCombGuardConfig {
    pub fn validate(&self) -> Result<(), HaasCombGuardError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(HaasCombGuardError::InvalidSampleRate);
        }
        if !self.delay_ms.is_finite()
            || self.delay_ms < MIN_DELAY_MS
            || self.delay_ms > MAX_DELAY_MS
        {
            return Err(HaasCombGuardError::InvalidDelayMs);
        }
        let max_filter_hz = self.sample_rate_hz * 0.45;
        if !self.air_damping_hz.is_finite()
            || self.air_damping_hz < MIN_AIR_DAMPING_HZ
            || self.air_damping_hz > max_filter_hz
        {
            return Err(HaasCombGuardError::InvalidAirDampingHz);
        }
        if !self.low_bypass_hz.is_finite()
            || self.low_bypass_hz < MIN_LOW_BYPASS_HZ
            || self.low_bypass_hz > MAX_LOW_BYPASS_HZ
            || self.low_bypass_hz > max_filter_hz
        {
            return Err(HaasCombGuardError::InvalidLowBypassHz);
        }
        if !is_unit_finite(self.wet_mix)
            || !is_unit_finite(self.haas_gain)
            || !is_unit_finite(self.air_damping_amount)
            || !is_unit_finite(self.comb_guard_threshold)
            || !is_unit_finite(self.comb_guard_strength)
        {
            return Err(HaasCombGuardError::InvalidUnitRange);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(HaasCombGuardError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BlockTelemetry {
    pub processed_frames: usize,
    pub stereo_width: f32,
    pub mono_compatibility: f32,
    pub phase_correlation: f32,
    pub comb_risk: f32,
    pub comb_guard_gain: f32,
    pub comb_guard_reduction_db: f32,
    pub comb_guard_engaged: bool,
    pub effective_delay_ms: f32,
    pub peak_output: f32,
}

impl Default for BlockTelemetry {
    fn default() -> Self {
        Self {
            processed_frames: 0,
            stereo_width: 0.0,
            mono_compatibility: 1.0,
            phase_correlation: 1.0,
            comb_risk: 0.0,
            comb_guard_gain: 1.0,
            comb_guard_reduction_db: 0.0,
            comb_guard_engaged: false,
            effective_delay_ms: 0.0,
            peak_output: 0.0,
        }
    }
}

#[derive(Copy, Clone, Debug)]
struct OnePoleTpt {
    state: f32,
}

impl OnePoleTpt {
    const fn new() -> Self {
        Self { state: 0.0 }
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process_lp(&mut self, input: f32, coeff: f32) -> f32 {
        let v = (input - self.state) * coeff;
        let lp = v + self.state;
        self.state = lp + v;
        lp
    }
}

#[derive(Copy, Clone, Debug)]
struct Lr2Crossover {
    lp_stage_a: OnePoleTpt,
    lp_stage_b: OnePoleTpt,
    hp_stage_a: OnePoleTpt,
    hp_stage_b: OnePoleTpt,
}

impl Lr2Crossover {
    const fn new() -> Self {
        Self {
            lp_stage_a: OnePoleTpt::new(),
            lp_stage_b: OnePoleTpt::new(),
            hp_stage_a: OnePoleTpt::new(),
            hp_stage_b: OnePoleTpt::new(),
        }
    }

    fn reset(&mut self) {
        self.lp_stage_a.reset();
        self.lp_stage_b.reset();
        self.hp_stage_a.reset();
        self.hp_stage_b.reset();
    }

    fn split(&mut self, input: f32, coeff: f32) -> (f32, f32) {
        let lp1 = self.lp_stage_a.process_lp(input, coeff);
        let lp2 = self.lp_stage_b.process_lp(lp1, coeff);

        let hp1_lp = self.hp_stage_a.process_lp(input, coeff);
        let hp1 = input - hp1_lp;
        let hp2_lp = self.hp_stage_b.process_lp(hp1, coeff);
        let hp2 = hp1 - hp2_lp;

        (lp2, -hp2)
    }
}

#[derive(Copy, Clone, Debug)]
struct ParamSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl ParamSmoother {
    fn new(initial: f32, coeff: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn set_coeff(&mut self, coeff: f32) {
        self.coeff = coeff;
    }

    fn snap(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f32 {
        self.current += (self.target - self.current) * self.coeff;
        self.current
    }
}

#[derive(Copy, Clone, Debug)]
struct FractionalDelayLine {
    buffer: [f32; DELAY_BUFFER_CAPACITY],
    write_pos: usize,
}

impl FractionalDelayLine {
    const fn new() -> Self {
        Self {
            buffer: [0.0; DELAY_BUFFER_CAPACITY],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        let mut idx = 0;
        while idx < DELAY_BUFFER_CAPACITY {
            self.buffer[idx] = 0.0;
            idx += 1;
        }
        self.write_pos = 0;
    }

    fn push(&mut self, sample: f32) {
        self.buffer[self.write_pos] = sample;
        self.write_pos = (self.write_pos + 1) & DELAY_BUFFER_MASK;
    }

    fn read(&self, delay_samples: f32, mode: InterpolationMode) -> f32 {
        let max_delay = (DELAY_BUFFER_CAPACITY - 4) as f32;
        let clamped = delay_samples.clamp(1.0, max_delay);
        let int_delay = clamped as usize;
        let frac = clamped - (int_delay as f32);

        let newest = (self.write_pos + DELAY_BUFFER_CAPACITY - 1) & DELAY_BUFFER_MASK;
        let idx0 = (newest + DELAY_BUFFER_CAPACITY - int_delay) & DELAY_BUFFER_MASK;
        let idx1 = (idx0 + DELAY_BUFFER_CAPACITY - 1) & DELAY_BUFFER_MASK;

        let y0 = self.buffer[idx0];
        let y1 = self.buffer[idx1];

        match mode {
            InterpolationMode::Linear => y0 + (y1 - y0) * frac,
            InterpolationMode::Hermite => {
                let idx_m1 = (idx0 + 1) & DELAY_BUFFER_MASK;
                let idx2 = (idx1 + DELAY_BUFFER_CAPACITY - 1) & DELAY_BUFFER_MASK;
                let ym1 = self.buffer[idx_m1];
                let y2 = self.buffer[idx2];

                let c0 = y0;
                let c1 = 0.5 * (y1 - ym1);
                let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
                let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
                ((c3 * frac + c2) * frac + c1) * frac + c0
            }
        }
    }
}

#[derive(Copy, Clone, Debug)]
struct CombDetector {
    dry_energy: f32,
    delayed_energy: f32,
    mono_sum_energy: f32,
    cross_corr: f32,
    smoothed_risk: f32,
    guard_gain: f32,
    env_coeff: f32,
    attack_coeff: f32,
    release_coeff: f32,
}

impl CombDetector {
    fn new(sample_rate_hz: f32) -> Self {
        Self {
            dry_energy: 0.0,
            delayed_energy: 0.0,
            mono_sum_energy: 0.0,
            cross_corr: 0.0,
            smoothed_risk: 0.0,
            guard_gain: 1.0,
            env_coeff: time_constant_coeff(8.0, sample_rate_hz),
            attack_coeff: time_constant_coeff(4.0, sample_rate_hz),
            release_coeff: time_constant_coeff(60.0, sample_rate_hz),
        }
    }

    fn update_sample_rate(&mut self, sample_rate_hz: f32) {
        self.env_coeff = time_constant_coeff(8.0, sample_rate_hz);
        self.attack_coeff = time_constant_coeff(4.0, sample_rate_hz);
        self.release_coeff = time_constant_coeff(60.0, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.dry_energy = 0.0;
        self.delayed_energy = 0.0;
        self.mono_sum_energy = 0.0;
        self.cross_corr = 0.0;
        self.smoothed_risk = 0.0;
        self.guard_gain = 1.0;
    }

    fn update(
        &mut self,
        dry_hp: f32,
        delayed_hp: f32,
        threshold: f32,
        strength: f32,
    ) -> (f32, f32) {
        let a = self.env_coeff;
        self.dry_energy += (dry_hp * dry_hp - self.dry_energy) * a;
        self.delayed_energy += (delayed_hp * delayed_hp - self.delayed_energy) * a;
        let mono = 0.5 * (dry_hp + delayed_hp);
        self.mono_sum_energy += (mono * mono - self.mono_sum_energy) * a;
        self.cross_corr += (dry_hp * delayed_hp - self.cross_corr) * a;

        let incoherent_mono = 0.25 * (self.dry_energy + self.delayed_energy);
        let instant_risk = if incoherent_mono > 1.0e-8 {
            let deficit = ((incoherent_mono - self.mono_sum_energy) / (incoherent_mono + EPSILON))
                .clamp(0.0, 1.0);
            let denom = approx_sqrt(self.dry_energy * self.delayed_energy + EPSILON);
            let corr = (self.cross_corr / (denom + EPSILON)).clamp(-1.0, 1.0);
            let anti_phase = (-corr).clamp(0.0, 1.0);
            if deficit > anti_phase {
                deficit
            } else {
                anti_phase
            }
        } else {
            0.0
        };

        let risk_coeff = if instant_risk > self.smoothed_risk {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.smoothed_risk += (instant_risk - self.smoothed_risk) * risk_coeff;

        let target_gain = if self.smoothed_risk > threshold && strength > 0.0 {
            let span = (1.0 - threshold).max(1.0e-4);
            let excess = ((self.smoothed_risk - threshold) / span).clamp(0.0, 1.0);
            (1.0 - strength * MAX_GUARD_ATTENUATION * excess)
                .clamp(1.0 - MAX_GUARD_ATTENUATION, 1.0)
        } else {
            1.0
        };

        let gain_coeff = if target_gain < self.guard_gain {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.guard_gain += (target_gain - self.guard_gain) * gain_coeff;

        (self.smoothed_risk, self.guard_gain)
    }
}

pub struct StereoHaasPrecedenceCombGuardDsp {
    config: HaasCombGuardConfig,
    left_crossover: Lr2Crossover,
    right_crossover: Lr2Crossover,
    delay_line: FractionalDelayLine,
    air_filter: OnePoleTpt,
    comb_detector: CombDetector,
    delay_samples_smoother: ParamSmoother,
    wet_mix_smoother: ParamSmoother,
    haas_gain_smoother: ParamSmoother,
    air_damping_amount_smoother: ParamSmoother,
    air_filter_coeff: f32,
    crossover_coeff: f32,
    last_telemetry: BlockTelemetry,
}

impl StereoHaasPrecedenceCombGuardDsp {
    pub fn new(config: HaasCombGuardConfig) -> Result<Self, HaasCombGuardError> {
        config.validate()?;
        let smooth_coeff = time_constant_coeff(config.smoothing_ms, config.sample_rate_hz);
        let delay_samples = config.delay_ms * 0.001 * config.sample_rate_hz;
        let air_filter_coeff = tpt_coeff(config.air_damping_hz, config.sample_rate_hz);
        let crossover_coeff = tpt_coeff(config.low_bypass_hz, config.sample_rate_hz);

        Ok(Self {
            config,
            left_crossover: Lr2Crossover::new(),
            right_crossover: Lr2Crossover::new(),
            delay_line: FractionalDelayLine::new(),
            air_filter: OnePoleTpt::new(),
            comb_detector: CombDetector::new(config.sample_rate_hz),
            delay_samples_smoother: ParamSmoother::new(delay_samples, smooth_coeff),
            wet_mix_smoother: ParamSmoother::new(config.wet_mix, smooth_coeff),
            haas_gain_smoother: ParamSmoother::new(config.haas_gain, smooth_coeff),
            air_damping_amount_smoother: ParamSmoother::new(
                config.air_damping_amount,
                smooth_coeff,
            ),
            air_filter_coeff,
            crossover_coeff,
            last_telemetry: BlockTelemetry {
                effective_delay_ms: config.delay_ms,
                ..BlockTelemetry::default()
            },
        })
    }

    pub fn config(&self) -> HaasCombGuardConfig {
        self.config
    }

    pub fn last_telemetry(&self) -> BlockTelemetry {
        self.last_telemetry
    }

    pub fn update_config(&mut self, config: HaasCombGuardConfig) -> Result<(), HaasCombGuardError> {
        config.validate()?;
        let sample_rate_changed =
            (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1.0e-3;
        let side_changed = config.delayed_side != self.config.delayed_side;

        let smooth_coeff = time_constant_coeff(config.smoothing_ms, config.sample_rate_hz);
        self.delay_samples_smoother.set_coeff(smooth_coeff);
        self.wet_mix_smoother.set_coeff(smooth_coeff);
        self.haas_gain_smoother.set_coeff(smooth_coeff);
        self.air_damping_amount_smoother.set_coeff(smooth_coeff);

        let delay_samples = config.delay_ms * 0.001 * config.sample_rate_hz;
        self.delay_samples_smoother.set_target(delay_samples);
        self.wet_mix_smoother.set_target(config.wet_mix);
        self.haas_gain_smoother.set_target(config.haas_gain);
        self.air_damping_amount_smoother
            .set_target(config.air_damping_amount);

        self.air_filter_coeff = tpt_coeff(config.air_damping_hz, config.sample_rate_hz);
        self.crossover_coeff = tpt_coeff(config.low_bypass_hz, config.sample_rate_hz);

        if sample_rate_changed {
            self.comb_detector.update_sample_rate(config.sample_rate_hz);
        }
        if side_changed {
            self.delay_line.reset();
            self.air_filter.reset();
        }

        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left_crossover.reset();
        self.right_crossover.reset();
        self.delay_line.reset();
        self.air_filter.reset();
        self.comb_detector.reset();

        let delay_samples = self.config.delay_ms * 0.001 * self.config.sample_rate_hz;
        self.delay_samples_smoother.snap(delay_samples);
        self.wet_mix_smoother.snap(self.config.wet_mix);
        self.haas_gain_smoother.snap(self.config.haas_gain);
        self.air_damping_amount_smoother
            .snap(self.config.air_damping_amount);

        self.last_telemetry = BlockTelemetry {
            effective_delay_ms: self.config.delay_ms,
            ..BlockTelemetry::default()
        };
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);

        let delay_samples = self.delay_samples_smoother.next();
        let wet_mix = self.wet_mix_smoother.next();
        let haas_gain = self.haas_gain_smoother.next();
        let air_amount = self.air_damping_amount_smoother.next();

        let (low_l, high_l, low_r, high_r) = if self.config.low_bypass_enabled {
            let (ll, hl) = self.left_crossover.split(in_l, self.crossover_coeff);
            let (lr, hr) = self.right_crossover.split(in_r, self.crossover_coeff);
            (ll, hl, lr, hr)
        } else {
            (0.0, in_l, 0.0, in_r)
        };

        let (ref_hp, target_hp) = match self.config.delayed_side {
            HaasSide::Left => (high_r, high_l),
            HaasSide::Right => (high_l, high_r),
        };

        self.delay_line.push(target_hp);
        let delayed_raw = self
            .delay_line
            .read(delay_samples, self.config.interpolation);
        let delayed_lp = self
            .air_filter
            .process_lp(delayed_raw, self.air_filter_coeff);
        let delayed_damped = delayed_raw + (delayed_lp - delayed_raw) * air_amount;

        let (_, guard_gain) = self.comb_detector.update(
            ref_hp,
            delayed_damped * haas_gain,
            self.config.comb_guard_threshold,
            self.config.comb_guard_strength,
        );

        let processed_target_hp =
            target_hp * (1.0 - wet_mix) + delayed_damped * haas_gain * guard_gain * wet_mix;

        match self.config.delayed_side {
            HaasSide::Left => (low_l + processed_target_hp, low_r + high_r),
            HaasSide::Right => (low_l + high_l, low_r + processed_target_hp),
        }
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<BlockTelemetry, HaasCombGuardError> {
        if left.len() != right.len() {
            return Err(HaasCombGuardError::ChannelLengthMismatch);
        }
        if left.is_empty() {
            return Err(HaasCombGuardError::EmptyBlock);
        }

        let mut mid_energy = 0.0_f32;
        let mut side_energy = 0.0_f32;
        let mut left_energy = 0.0_f32;
        let mut right_energy = 0.0_f32;
        let mut cross_sum = 0.0_f32;
        let mut peak_output = 0.0_f32;
        let mut max_comb_risk = 0.0_f32;
        let mut min_guard_gain = 1.0_f32;

        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;

            let mid = 0.5 * (out_l + out_r);
            let side = 0.5 * (out_l - out_r);
            mid_energy += mid * mid;
            side_energy += side * side;
            left_energy += out_l * out_l;
            right_energy += out_r * out_r;
            cross_sum += out_l * out_r;

            let abs_l = out_l.abs();
            let abs_r = out_r.abs();
            if abs_l > peak_output {
                peak_output = abs_l;
            }
            if abs_r > peak_output {
                peak_output = abs_r;
            }

            if self.comb_detector.smoothed_risk > max_comb_risk {
                max_comb_risk = self.comb_detector.smoothed_risk;
            }
            if self.comb_detector.guard_gain < min_guard_gain {
                min_guard_gain = self.comb_detector.guard_gain;
            }

            idx += 1;
        }

        let total_ms = mid_energy + side_energy;
        let (stereo_width, mono_compatibility) = if total_ms > EPSILON {
            let width = (side_energy / total_ms).clamp(0.0, 1.0);
            let compat = (mid_energy / total_ms).clamp(0.0, 1.0);
            (width, compat)
        } else {
            (0.0, 1.0)
        };

        let lr_denom = approx_sqrt(left_energy * right_energy);
        let phase_correlation = if lr_denom > EPSILON {
            (cross_sum / lr_denom).clamp(-1.0, 1.0)
        } else {
            1.0
        };

        let comb_guard_reduction_db = gain_to_reduction_db(min_guard_gain);
        let effective_delay_ms =
            (self.delay_samples_smoother.current / self.config.sample_rate_hz) * 1000.0;

        let telemetry = BlockTelemetry {
            processed_frames: left.len(),
            stereo_width,
            mono_compatibility,
            phase_correlation,
            comb_risk: max_comb_risk,
            comb_guard_gain: min_guard_gain,
            comb_guard_reduction_db,
            comb_guard_engaged: min_guard_gain < 0.995,
            effective_delay_ms,
            peak_output,
        };
        self.last_telemetry = telemetry;
        Ok(telemetry)
    }
}

fn is_unit_finite(value: f32) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}

fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}

fn approx_sqrt(value: f32) -> f32 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    let half_bits = (value.to_bits() >> 1) + 0x1fc0_0000;
    let mut y = f32::from_bits(half_bits);
    y = 0.5 * (y + value / y);
    y = 0.5 * (y + value / y);
    y = 0.5 * (y + value / y);
    y = 0.5 * (y + value / y);
    y
}

fn approx_exp_neg(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 1.0;
    }
    if x >= 20.0 {
        return 0.0;
    }
    let t = x * (1.0 / 64.0);
    let mut r =
        1.0 - t * (1.0 - t * (0.5 - t * ((1.0 / 6.0) - t * ((1.0 / 24.0) - t * (1.0 / 120.0)))));
    r *= r;
    r *= r;
    r *= r;
    r *= r;
    r *= r;
    r *= r;
    r.clamp(0.0, 1.0)
}

fn time_constant_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let samples = (time_ms * 0.001 * sample_rate_hz).max(1.0);
    1.0 - approx_exp_neg(1.0 / samples)
}

fn tpt_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let ratio = (cutoff_hz / sample_rate_hz).clamp(1.0e-5, 0.45);
    let x = core::f32::consts::PI * ratio;
    let x2 = x * x;
    let sin_x = x
        * (1.0
            - x2 * ((1.0 / 6.0)
                - x2 * ((1.0 / 120.0) - x2 * ((1.0 / 5_040.0) - x2 * (1.0 / 362_880.0)))));
    let cos_x =
        1.0 - x2 * (0.5 - x2 * ((1.0 / 24.0) - x2 * ((1.0 / 720.0) - x2 * (1.0 / 40_320.0))));
    let g = sin_x / cos_x.max(1.0e-6);
    g / (1.0 + g)
}

fn gain_to_reduction_db(gain: f32) -> f32 {
    let g = gain.clamp(1.0e-4, 1.0);
    let bits = g.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32 - 127;
    let mant = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    let y = (mant - 1.0) / (mant + 1.0);
    let y2 = y * y;
    let ln_mant = 2.0 * y * (1.0 + y2 * ((1.0 / 3.0) + y2 * ((1.0 / 5.0) + y2 * (1.0 / 7.0))));
    let ln_g = (exp as f32) * core::f32::consts::LN_2 + ln_mant;
    let db = -20.0 * (ln_g / core::f32::consts::LN_10);
    db.clamp(0.0, 80.0)
}

#[cfg(test)]
mod tests;
