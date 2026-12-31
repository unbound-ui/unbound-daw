use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_DRIVE_DB: f64 = -12.0;
const MAX_DRIVE_DB: f64 = 18.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_CROSSTALK_DB: f64 = -120.0;
const MAX_CROSSTALK_DB: f64 = -12.0;
const MIN_CROSSTALK_HPF_HZ: f64 = 80.0;
const MAX_CROSSTALK_HPF_HZ: f64 = 12_000.0;
const MIN_HARMONIC_AMOUNT: f64 = 0.0;
const MAX_HARMONIC_AMOUNT: f64 = 1.0;
const MIN_MIX: f64 = 0.0;
const MAX_MIX: f64 = 1.0;
const MAX_BUS_CHANNELS: usize = 32;
const DC_BLOCK_HZ: f64 = 12.0;
const CROSSTALK_OFF_DB: f64 = -119.5;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const LN10_OVER_20: f64 = 0.115_129_254_649_702_29;
const TWO_PI: f64 = 2.0 * core::f64::consts::PI;
const EVEN_HARMONIC_SCALE: f64 = 0.18;
const ODD_HARMONIC_SCALE: f64 = 0.85;
const SATURATION_FLOOR_GAIN: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConsoleTopology {
    #[default]
    DiscreteClassA,
    TransformerBalanced,
    SolidStateBus,
}

impl ConsoleTopology {
    const fn harmonic_profile(self) -> (f64, f64, f64) {
        match self {
            Self::DiscreteClassA => (1.15, 0.70, 1.05),
            Self::TransformerBalanced => (0.90, 0.95, 1.12),
            Self::SolidStateBus => (0.45, 1.10, 0.98),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummingError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidOutputTrimDb,
    InvalidCrosstalkDb,
    InvalidCrosstalkHpfHz,
    InvalidEvenAmount,
    InvalidOddAmount,
    InvalidMix,
    EmptyBusInput,
    TooManyChannels,
    BufferLengthMismatch,
}

impl SummingError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出有效范围或非有限数值",
            Self::InvalidDriveDb => "输入驱动增益超出有效范围或非有限数值",
            Self::InvalidOutputTrimDb => "输出补偿增益超出有效范围或非有限数值",
            Self::InvalidCrosstalkDb => "声道串扰电平超出有效范围或非有限数值",
            Self::InvalidCrosstalkHpfHz => "串扰高通截止频率超出有效范围或非有限数值",
            Self::InvalidEvenAmount => "偶次谐波染色量超出有效范围或非有限数值",
            Self::InvalidOddAmount => "奇次谐波染色量超出有效范围或非有限数值",
            Self::InvalidMix => "干湿混合比例超出有效范围或非有限数值",
            Self::EmptyBusInput => "待求和通道列表不能为空",
            Self::TooManyChannels => "待求和通道数量超出总线最大上限",
            Self::BufferLengthMismatch => "输入与输出缓冲长度不一致",
        }
    }
}

impl fmt::Display for SummingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StereoFrame {
    pub left: f64,
    pub right: f64,
}

impl StereoFrame {
    pub const fn zero() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
        }
    }

    pub const fn new(left: f64, right: f64) -> Self {
        Self { left, right }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SummingConfig {
    pub sample_rate_hz: f64,
    pub topology: ConsoleTopology,
    pub drive_db: f64,
    pub output_trim_db: f64,
    pub crosstalk_db: f64,
    pub crosstalk_hpf_hz: f64,
    pub even_amount: f64,
    pub odd_amount: f64,
    pub mix: f64,
    pub dc_block_enabled: bool,
}

impl Default for SummingConfig {
    fn default() -> Self {
        Self::discrete_class_a(DEFAULT_SAMPLE_RATE_HZ)
    }
}

impl SummingConfig {
    pub const fn discrete_class_a(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            topology: ConsoleTopology::DiscreteClassA,
            drive_db: 0.0,
            output_trim_db: 0.0,
            crosstalk_db: -60.0,
            crosstalk_hpf_hz: 1_200.0,
            even_amount: 0.35,
            odd_amount: 0.20,
            mix: 1.0,
            dc_block_enabled: true,
        }
    }

    pub const fn transformer_balanced(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            topology: ConsoleTopology::TransformerBalanced,
            drive_db: 1.5,
            output_trim_db: -1.5,
            crosstalk_db: -54.0,
            crosstalk_hpf_hz: 900.0,
            even_amount: 0.28,
            odd_amount: 0.32,
            mix: 1.0,
            dc_block_enabled: true,
        }
    }

    pub const fn solid_state_bus(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            topology: ConsoleTopology::SolidStateBus,
            drive_db: 0.0,
            output_trim_db: 0.0,
            crosstalk_db: -72.0,
            crosstalk_hpf_hz: 2_000.0,
            even_amount: 0.12,
            odd_amount: 0.25,
            mix: 1.0,
            dc_block_enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), SummingError> {
        if !in_range_finite(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(SummingError::InvalidSampleRate);
        }
        if !in_range_finite(self.drive_db, MIN_DRIVE_DB, MAX_DRIVE_DB) {
            return Err(SummingError::InvalidDriveDb);
        }
        if !in_range_finite(self.output_trim_db, MIN_TRIM_DB, MAX_TRIM_DB) {
            return Err(SummingError::InvalidOutputTrimDb);
        }
        if !in_range_finite(self.crosstalk_db, MIN_CROSSTALK_DB, MAX_CROSSTALK_DB) {
            return Err(SummingError::InvalidCrosstalkDb);
        }
        let max_hpf = min_f64(MAX_CROSSTALK_HPF_HZ, self.sample_rate_hz * 0.45);
        if !in_range_finite(self.crosstalk_hpf_hz, MIN_CROSSTALK_HPF_HZ, max_hpf) {
            return Err(SummingError::InvalidCrosstalkHpfHz);
        }
        if !in_range_finite(self.even_amount, MIN_HARMONIC_AMOUNT, MAX_HARMONIC_AMOUNT) {
            return Err(SummingError::InvalidEvenAmount);
        }
        if !in_range_finite(self.odd_amount, MIN_HARMONIC_AMOUNT, MAX_HARMONIC_AMOUNT) {
            return Err(SummingError::InvalidOddAmount);
        }
        if !in_range_finite(self.mix, MIN_MIX, MAX_MIX) {
            return Err(SummingError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHpf {
    alpha: f64,
    prev_in: f64,
    prev_out: f64,
}

impl OnePoleHpf {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            alpha: compute_hpf_alpha(cutoff_hz, sample_rate_hz),
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.alpha = compute_hpf_alpha(cutoff_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.alpha * (self.prev_out + input - self.prev_in);
        let clean = flush_denormal(out);
        self.prev_in = flush_denormal(input);
        self.prev_out = clean;
        clean
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AnalogConsoleSummingBus {
    config: SummingConfig,
    drive_linear: f64,
    trim_linear: f64,
    crosstalk_linear: f64,
    xtalk_hpf_l: OnePoleHpf,
    xtalk_hpf_r: OnePoleHpf,
    dc_block_l: OnePoleHpf,
    dc_block_r: OnePoleHpf,
    prev_colored_l: f64,
    prev_colored_r: f64,
    total_frames_processed: u64,
}

impl AnalogConsoleSummingBus {
    pub fn new(config: SummingConfig) -> Result<Self, SummingError> {
        config.validate()?;
        let crosstalk_linear = if config.crosstalk_db <= CROSSTALK_OFF_DB {
            0.0
        } else {
            db_to_linear(config.crosstalk_db)
        };
        Ok(Self {
            config,
            drive_linear: db_to_linear(config.drive_db),
            trim_linear: db_to_linear(config.output_trim_db),
            crosstalk_linear,
            xtalk_hpf_l: OnePoleHpf::new(config.crosstalk_hpf_hz, config.sample_rate_hz),
            xtalk_hpf_r: OnePoleHpf::new(config.crosstalk_hpf_hz, config.sample_rate_hz),
            dc_block_l: OnePoleHpf::new(DC_BLOCK_HZ, config.sample_rate_hz),
            dc_block_r: OnePoleHpf::new(DC_BLOCK_HZ, config.sample_rate_hz),
            prev_colored_l: 0.0,
            prev_colored_r: 0.0,
            total_frames_processed: 0,
        })
    }

    pub const fn config(&self) -> SummingConfig {
        self.config
    }

    pub const fn max_bus_channels(&self) -> usize {
        MAX_BUS_CHANNELS
    }

    pub const fn total_frames_processed(&self) -> u64 {
        self.total_frames_processed
    }

    pub fn set_config(&mut self, config: SummingConfig) -> Result<(), SummingError> {
        config.validate()?;
        self.config = config;
        self.drive_linear = db_to_linear(config.drive_db);
        self.trim_linear = db_to_linear(config.output_trim_db);
        self.crosstalk_linear = if config.crosstalk_db <= CROSSTALK_OFF_DB {
            0.0
        } else {
            db_to_linear(config.crosstalk_db)
        };
        self.xtalk_hpf_l
            .set_cutoff(config.crosstalk_hpf_hz, config.sample_rate_hz);
        self.xtalk_hpf_r
            .set_cutoff(config.crosstalk_hpf_hz, config.sample_rate_hz);
        self.dc_block_l
            .set_cutoff(DC_BLOCK_HZ, config.sample_rate_hz);
        self.dc_block_r
            .set_cutoff(DC_BLOCK_HZ, config.sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.xtalk_hpf_l.reset();
        self.xtalk_hpf_r.reset();
        self.dc_block_l.reset();
        self.dc_block_r.reset();
        self.prev_colored_l = 0.0;
        self.prev_colored_r = 0.0;
        self.total_frames_processed = 0;
    }

    pub fn process_frame(&mut self, input: StereoFrame) -> StereoFrame {
        let dry_l = sanitize_sample(input.left);
        let dry_r = sanitize_sample(input.right);

        let leak_from_r = self.xtalk_hpf_r.process(self.prev_colored_r) * self.crosstalk_linear;
        let leak_from_l = self.xtalk_hpf_l.process(self.prev_colored_l) * self.crosstalk_linear;

        let driven_l = (dry_l + leak_from_r) * self.drive_linear;
        let driven_r = (dry_r + leak_from_l) * self.drive_linear;

        let (topo_even, topo_odd, topo_drive) = self.config.topology.harmonic_profile();
        let even_w = self.config.even_amount * topo_even * EVEN_HARMONIC_SCALE;
        let odd_w = self.config.odd_amount * topo_odd * ODD_HARMONIC_SCALE;

        let colored_l = color_sample(driven_l, topo_drive, even_w, odd_w);
        let colored_r = color_sample(driven_r, topo_drive, even_w, odd_w);

        self.prev_colored_l = flush_denormal(colored_l);
        self.prev_colored_r = flush_denormal(colored_r);

        let wet_l = if self.config.dc_block_enabled {
            self.dc_block_l.process(colored_l)
        } else {
            colored_l
        };
        let wet_r = if self.config.dc_block_enabled {
            self.dc_block_r.process(colored_r)
        } else {
            colored_r
        };

        let mix = self.config.mix;
        let dry_mix = 1.0 - mix;
        let out_l = flush_denormal((dry_l * dry_mix + wet_l * mix) * self.trim_linear);
        let out_r = flush_denormal((dry_r * dry_mix + wet_r * mix) * self.trim_linear);

        self.total_frames_processed = self.total_frames_processed.saturating_add(1);
        StereoFrame::new(out_l, out_r)
    }

    pub fn sum_stereo_channels(
        &mut self,
        channels: &[StereoFrame],
    ) -> Result<StereoFrame, SummingError> {
        if channels.is_empty() {
            return Err(SummingError::EmptyBusInput);
        }
        if channels.len() > MAX_BUS_CHANNELS {
            return Err(SummingError::TooManyChannels);
        }
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        for frame in channels {
            sum_l += sanitize_sample(frame.left);
            sum_r += sanitize_sample(frame.right);
        }
        Ok(self.process_frame(StereoFrame::new(sum_l, sum_r)))
    }

    pub fn process_interleaved(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<usize, SummingError> {
        if input.len() != output.len() || input.len() % 2 != 0 {
            return Err(SummingError::BufferLengthMismatch);
        }
        let frames = input.len() / 2;
        let mut idx = 0;
        while idx < frames {
            let base = idx * 2;
            let frame = self.process_frame(StereoFrame::new(input[base], input[base + 1]));
            output[base] = frame.left;
            output[base + 1] = frame.right;
            idx += 1;
        }
        Ok(frames)
    }

    pub fn process_split(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<usize, SummingError> {
        if left.len() != right.len() {
            return Err(SummingError::BufferLengthMismatch);
        }
        let frames = left.len();
        let mut idx = 0;
        while idx < frames {
            let frame = self.process_frame(StereoFrame::new(left[idx], right[idx]));
            left[idx] = frame.left;
            right[idx] = frame.right;
            idx += 1;
        }
        Ok(frames)
    }

    pub fn sum_split_buses(
        &mut self,
        left_channels: &[&[f64]],
        right_channels: &[&[f64]],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<usize, SummingError> {
        if left_channels.is_empty() || right_channels.is_empty() {
            return Err(SummingError::EmptyBusInput);
        }
        if left_channels.len() != right_channels.len() {
            return Err(SummingError::BufferLengthMismatch);
        }
        if left_channels.len() > MAX_BUS_CHANNELS {
            return Err(SummingError::TooManyChannels);
        }
        if out_left.len() != out_right.len() {
            return Err(SummingError::BufferLengthMismatch);
        }
        let frames = out_left.len();
        let mut ch = 0;
        while ch < left_channels.len() {
            if left_channels[ch].len() != frames || right_channels[ch].len() != frames {
                return Err(SummingError::BufferLengthMismatch);
            }
            ch += 1;
        }
        let mut idx = 0;
        while idx < frames {
            let mut sum_l = 0.0;
            let mut sum_r = 0.0;
            let mut bus_idx = 0;
            while bus_idx < left_channels.len() {
                sum_l += sanitize_sample(left_channels[bus_idx][idx]);
                sum_r += sanitize_sample(right_channels[bus_idx][idx]);
                bus_idx += 1;
            }
            let out = self.process_frame(StereoFrame::new(sum_l, sum_r));
            out_left[idx] = out.left;
            out_right[idx] = out.right;
            idx += 1;
        }
        Ok(frames)
    }
}

fn in_range_finite(value: f64, min_val: f64, max_val: f64) -> bool {
    value.is_finite() && value >= min_val && value <= max_val
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() {
        0.0
    } else {
        flush_denormal(x)
    }
}

fn exp_approx(x: f64) -> f64 {
    let clamped = clamp_f64(x, -20.0, 20.0);
    let mut reduced = clamped;
    let mut k = 0_i32;
    while reduced > 0.5 {
        reduced *= 0.5;
        k += 1;
    }
    while reduced < -0.5 {
        reduced *= 0.5;
        k += 1;
    }
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= reduced / (n as f64);
        sum += term;
        n += 1;
    }
    let mut result = sum;
    let mut i = 0;
    while i < k {
        result *= result;
        i += 1;
    }
    result
}

fn db_to_linear(db: f64) -> f64 {
    exp_approx(db * LN10_OVER_20)
}

fn compute_hpf_alpha(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let alpha = exp_approx(-TWO_PI * cutoff_hz / sample_rate_hz);
    clamp_f64(alpha, 0.0, 0.999_999)
}

fn tanh_pade(x: f64) -> f64 {
    let clamped = clamp_f64(x, -3.0, 3.0);
    if clamped >= 3.0 {
        return 1.0;
    }
    if clamped <= -3.0 {
        return -1.0;
    }
    let x2 = clamped * clamped;
    clamped * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn color_sample(x: f64, drive_scale: f64, even_w: f64, odd_w: f64) -> f64 {
    if even_w <= 0.0 && odd_w <= 0.0 {
        return x;
    }
    let even_term = even_w * (x * x) / (1.0 + abs_f64(x));
    let biased = x + even_term;
    let shaper_drive = SATURATION_FLOOR_GAIN + odd_w * drive_scale;
    if odd_w <= 0.0 {
        return biased;
    }
    let shaped = tanh_pade(biased * shaper_drive) / shaper_drive;
    flush_denormal(shaped)
}

#[cfg(test)]
mod tests;
