use core::error::Error;
use core::fmt;

const FRAC_1_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_DB: f64 = -120.0;
const EPSILON: f64 = 1.0e-12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsMatrixMode {
    EnergyPreserving,
    StandardHalf,
}

impl Default for MsMatrixMode {
    fn default() -> Self {
        Self::EnergyPreserving
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelCompressorConfig {
    pub enabled: bool,
    pub threshold_db: f64,
    pub ratio: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub knee_db: f64,
    pub makeup_db: f64,
}

impl Default for ChannelCompressorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            threshold_db: -18.0,
            ratio: 3.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            knee_db: 4.0,
            makeup_db: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidechainHpfConfig {
    pub enabled: bool,
    pub cutoff_hz: f64,
}

impl Default for SidechainHpfConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            cutoff_hz: 90.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutputProtectionConfig {
    pub enabled: bool,
    pub ceiling_db: f64,
    pub mid_trim_db: f64,
    pub side_trim_db: f64,
    pub balance_guard_enabled: bool,
    pub max_balance_skew: f64,
}

impl Default for OutputProtectionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ceiling_db: -0.3,
            mid_trim_db: 0.0,
            side_trim_db: 0.0,
            balance_guard_enabled: true,
            max_balance_skew: 0.85,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidSideCompressorConfig {
    pub sample_rate_hz: f64,
    pub matrix_mode: MsMatrixMode,
    pub mid: ChannelCompressorConfig,
    pub side: ChannelCompressorConfig,
    pub link_percent: f64,
    pub sidechain_hpf: SidechainHpfConfig,
    pub output_protection: OutputProtectionConfig,
    pub mix: f64,
    pub bypass: bool,
}

impl Default for MidSideCompressorConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            matrix_mode: MsMatrixMode::EnergyPreserving,
            mid: ChannelCompressorConfig::default(),
            side: ChannelCompressorConfig {
                enabled: true,
                threshold_db: -16.0,
                ratio: 2.5,
                attack_ms: 15.0,
                release_ms: 150.0,
                knee_db: 4.0,
                makeup_db: 0.0,
            },
            link_percent: 50.0,
            sidechain_hpf: SidechainHpfConfig::default(),
            output_protection: OutputProtectionConfig::default(),
            mix: 1.0,
            bypass: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidSideCompressorError {
    InvalidSampleRate,
    InvalidMidThreshold,
    InvalidMidRatio,
    InvalidMidAttack,
    InvalidMidRelease,
    InvalidMidKnee,
    InvalidMidMakeup,
    InvalidSideThreshold,
    InvalidSideRatio,
    InvalidSideAttack,
    InvalidSideRelease,
    InvalidSideKnee,
    InvalidSideMakeup,
    InvalidLinkPercent,
    InvalidSidechainHpfCutoff,
    InvalidOutputCeiling,
    InvalidOutputTrim,
    InvalidMaxBalanceSkew,
    InvalidMix,
    BufferLengthMismatch,
    OddInterleavedLength,
}

impl MidSideCompressorError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是有限数值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidMidThreshold => "中置通道阈值必须是有限数值且位于 -80 dB 至 0 dB 之间",
            Self::InvalidMidRatio => "中置通道压缩比必须是有限数值且位于 1.0 至 40.0 之间",
            Self::InvalidMidAttack => "中置通道启动时间必须是有限数值且位于 0.1 ms 至 500 ms 之间",
            Self::InvalidMidRelease => "中置通道释放时间必须是有限数值且位于 5 ms 至 5000 ms 之间",
            Self::InvalidMidKnee => "中置通道拐点宽度必须是有限数值且位于 0 dB 至 24 dB 之间",
            Self::InvalidMidMakeup => "中置通道补偿增益必须是有限数值且位于 -24 dB 至 24 dB 之间",
            Self::InvalidSideThreshold => "侧向通道阈值必须是有限数值且位于 -80 dB 至 0 dB 之间",
            Self::InvalidSideRatio => "侧向通道压缩比必须是有限数值且位于 1.0 至 40.0 之间",
            Self::InvalidSideAttack => "侧向通道启动时间必须是有限数值且位于 0.1 ms 至 500 ms 之间",
            Self::InvalidSideRelease => "侧向通道释放时间必须是有限数值且位于 5 ms 至 5000 ms 之间",
            Self::InvalidSideKnee => "侧向通道拐点宽度必须是有限数值且位于 0 dB 至 24 dB 之间",
            Self::InvalidSideMakeup => "侧向通道补偿增益必须是有限数值且位于 -24 dB 至 24 dB 之间",
            Self::InvalidLinkPercent => "立体声联动系数必须是有限数值且位于 0% 至 100% 之间",
            Self::InvalidSidechainHpfCutoff => {
                "侧链高通截止频率必须是有限数值且位于 10 Hz 至采样率 45% 之间"
            }
            Self::InvalidOutputCeiling => "输出保护上限必须是有限数值且位于 -24 dB 至 6 dB 之间",
            Self::InvalidOutputTrim => "中侧输出微调增益必须是有限数值且位于 -24 dB 至 24 dB 之间",
            Self::InvalidMaxBalanceSkew => "立体声平衡偏移上限必须是有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿比必须是有限数值且位于 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "左右声道输入与输出缓冲区长度必须完全一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for MidSideCompressorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for MidSideCompressorError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidSideCompressorTelemetry {
    pub mid_gain_reduction_db: f64,
    pub side_gain_reduction_db: f64,
    pub peak_gain_reduction_db: f64,
    pub mid_detector_db: f64,
    pub side_detector_db: f64,
    pub peak_output_lin: f64,
    pub processed_frames: u64,
    pub sanitized_samples: u64,
    pub protected_samples: u64,
    pub stereo_balance: f64,
}

impl Default for MidSideCompressorTelemetry {
    fn default() -> Self {
        Self {
            mid_gain_reduction_db: 0.0,
            side_gain_reduction_db: 0.0,
            peak_gain_reduction_db: 0.0,
            mid_detector_db: MIN_DB,
            side_detector_db: MIN_DB,
            peak_output_lin: 0.0,
            processed_frames: 0,
            sanitized_samples: 0,
            protected_samples: 0,
            stereo_balance: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadHighPass {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadHighPass {
    fn neutral() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn update(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let omega = TAU * cutoff_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w * FRAC_1_SQRT_2;
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = ((1.0 + cos_w) * 0.5) * inv_a0;
        self.b1 = (-(1.0 + cos_w)) * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let output = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * output + self.z2;
        self.z2 = self.b2 * input - self.a2 * output;
        output
    }
}

#[derive(Clone, Copy, Debug)]
struct EnvelopeState {
    attack_coeff: f64,
    release_coeff: f64,
    level: f64,
}

impl EnvelopeState {
    fn new() -> Self {
        Self {
            attack_coeff: 0.0,
            release_coeff: 0.0,
            level: 0.0,
        }
    }

    fn update_times(&mut self, sample_rate_hz: f64, attack_ms: f64, release_ms: f64) {
        let attack_sec = attack_ms * 0.001;
        let release_sec = release_ms * 0.001;
        self.attack_coeff = exp_f64(-1.0 / (attack_sec * sample_rate_hz));
        self.release_coeff = exp_f64(-1.0 / (release_sec * sample_rate_hz));
    }

    fn reset(&mut self) {
        self.level = 0.0;
    }

    fn process(&mut self, abs_sample: f64) -> f64 {
        let coeff = if abs_sample > self.level {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.level = coeff * self.level + (1.0 - coeff) * abs_sample;
        self.level
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MidSideStereoCompressor {
    config: MidSideCompressorConfig,
    mid_hpf: BiquadHighPass,
    side_hpf: BiquadHighPass,
    mid_env: EnvelopeState,
    side_env: EnvelopeState,
    mid_makeup_lin: f64,
    side_makeup_lin: f64,
    mid_trim_lin: f64,
    side_trim_lin: f64,
    ceiling_lin: f64,
    telemetry: MidSideCompressorTelemetry,
}

impl MidSideStereoCompressor {
    pub fn new(config: MidSideCompressorConfig) -> Result<Self, MidSideCompressorError> {
        validate_config(&config)?;
        let mut instance = Self {
            config,
            mid_hpf: BiquadHighPass::neutral(),
            side_hpf: BiquadHighPass::neutral(),
            mid_env: EnvelopeState::new(),
            side_env: EnvelopeState::new(),
            mid_makeup_lin: 1.0,
            side_makeup_lin: 1.0,
            mid_trim_lin: 1.0,
            side_trim_lin: 1.0,
            ceiling_lin: 1.0,
            telemetry: MidSideCompressorTelemetry::default(),
        };
        instance.recompute_coefficients();
        Ok(instance)
    }

    pub fn config(&self) -> MidSideCompressorConfig {
        self.config
    }

    pub fn set_config(
        &mut self,
        config: MidSideCompressorConfig,
    ) -> Result<(), MidSideCompressorError> {
        validate_config(&config)?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.mid_hpf.reset();
        self.side_hpf.reset();
        self.mid_env.reset();
        self.side_env.reset();
        self.telemetry = MidSideCompressorTelemetry::default();
    }

    pub fn telemetry(&self) -> MidSideCompressorTelemetry {
        self.telemetry
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (clean_l, sanitized_l) = sanitize_sample(left);
        let (clean_r, sanitized_r) = sanitize_sample(right);
        self.telemetry.sanitized_samples = self
            .telemetry
            .sanitized_samples
            .saturating_add(u64::from(sanitized_l) + u64::from(sanitized_r));
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        if self.config.bypass {
            self.telemetry.mid_gain_reduction_db = 0.0;
            self.telemetry.side_gain_reduction_db = 0.0;
            self.telemetry.peak_gain_reduction_db = 0.0;
            let peak = max_f64(abs_f64(clean_l), abs_f64(clean_r));
            if peak > self.telemetry.peak_output_lin {
                self.telemetry.peak_output_lin = peak;
            }
            self.telemetry.stereo_balance = compute_balance(clean_l, clean_r);
            return (clean_l, clean_r);
        }

        let (mid_in, side_in) = encode_ms(clean_l, clean_r, self.config.matrix_mode);

        let mid_sc = if self.config.sidechain_hpf.enabled {
            self.mid_hpf.process(mid_in)
        } else {
            mid_in
        };
        let side_sc = if self.config.sidechain_hpf.enabled {
            self.side_hpf.process(side_in)
        } else {
            side_in
        };

        let mid_level = self.mid_env.process(abs_f64(mid_sc));
        let side_level = self.side_env.process(abs_f64(side_sc));
        let mid_det_db = linear_to_db(mid_level);
        let side_det_db = linear_to_db(side_level);

        let raw_mid_gr = if self.config.mid.enabled {
            compute_gain_reduction_db(
                mid_det_db,
                self.config.mid.threshold_db,
                self.config.mid.ratio,
                self.config.mid.knee_db,
            )
        } else {
            0.0
        };
        let raw_side_gr = if self.config.side.enabled {
            compute_gain_reduction_db(
                side_det_db,
                self.config.side.threshold_db,
                self.config.side.ratio,
                self.config.side.knee_db,
            )
        } else {
            0.0
        };

        let link_ratio = self.config.link_percent * 0.01;
        let max_gr = max_f64(raw_mid_gr, raw_side_gr);
        let applied_mid_gr = raw_mid_gr + (max_gr - raw_mid_gr) * link_ratio;
        let applied_side_gr = raw_side_gr + (max_gr - raw_side_gr) * link_ratio;

        let mid_gain = if self.config.mid.enabled {
            db_to_linear(-applied_mid_gr) * self.mid_makeup_lin
        } else {
            1.0
        };
        let side_gain = if self.config.side.enabled {
            db_to_linear(-applied_side_gr) * self.side_makeup_lin
        } else {
            1.0
        };

        let mid_wet = mid_in * mid_gain * self.mid_trim_lin;
        let side_wet = side_in * side_gain * self.side_trim_lin;

        let (wet_l, wet_r) = decode_ms(mid_wet, side_wet, self.config.matrix_mode);
        let mix = self.config.mix;
        let mut out_l = clean_l + (wet_l - clean_l) * mix;
        let mut out_r = clean_r + (wet_r - clean_r) * mix;

        let mut protected = false;
        if self.config.output_protection.enabled {
            if self.config.output_protection.balance_guard_enabled {
                let (bal_l, bal_r, changed) = apply_balance_guard(
                    out_l,
                    out_r,
                    self.config.output_protection.max_balance_skew,
                );
                out_l = bal_l;
                out_r = bal_r;
                if changed {
                    protected = true;
                }
            }
            let peak = max_f64(abs_f64(out_l), abs_f64(out_r));
            if peak > self.ceiling_lin && peak > EPSILON {
                let scale = self.ceiling_lin / peak;
                out_l *= scale;
                out_r *= scale;
                protected = true;
            }
        }

        if protected {
            self.telemetry.protected_samples = self.telemetry.protected_samples.saturating_add(1);
        }

        let (final_l, bad_l) = sanitize_sample(out_l);
        let (final_r, bad_r) = sanitize_sample(out_r);
        if bad_l || bad_r {
            self.telemetry.sanitized_samples = self
                .telemetry
                .sanitized_samples
                .saturating_add(u64::from(bad_l) + u64::from(bad_r));
        }

        self.telemetry.mid_detector_db = mid_det_db;
        self.telemetry.side_detector_db = side_det_db;
        self.telemetry.mid_gain_reduction_db = applied_mid_gr;
        self.telemetry.side_gain_reduction_db = applied_side_gr;
        let peak_gr = max_f64(applied_mid_gr, applied_side_gr);
        if peak_gr > self.telemetry.peak_gain_reduction_db {
            self.telemetry.peak_gain_reduction_db = peak_gr;
        }
        let out_peak = max_f64(abs_f64(final_l), abs_f64(final_r));
        if out_peak > self.telemetry.peak_output_lin {
            self.telemetry.peak_output_lin = out_peak;
        }
        self.telemetry.stereo_balance = compute_balance(final_l, final_r);

        (final_l, final_r)
    }

    pub fn process_frame_f32(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_frame(f64::from(left), f64::from(right));
        (out_l as f32, out_r as f32)
    }

    pub fn process_block(
        &mut self,
        in_left: &[f64],
        in_right: &[f64],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<(), MidSideCompressorError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(MidSideCompressorError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < len {
            let (l, r) = self.process_frame(in_left[idx], in_right[idx]);
            out_left[idx] = l;
            out_right[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), MidSideCompressorError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(MidSideCompressorError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < len {
            let (l, r) = self.process_frame_f32(in_left[idx], in_right[idx]);
            out_left[idx] = l;
            out_right[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved(
        &mut self,
        buffer: &mut [f64],
    ) -> Result<(), MidSideCompressorError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(MidSideCompressorError::OddInterleavedLength);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (l, r) = self.process_frame(buffer[idx], buffer[idx + 1]);
            buffer[idx] = l;
            buffer[idx + 1] = r;
            idx += 2;
        }
        Ok(())
    }

    pub fn process_interleaved_f32(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), MidSideCompressorError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(MidSideCompressorError::OddInterleavedLength);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (l, r) = self.process_frame_f32(buffer[idx], buffer[idx + 1]);
            buffer[idx] = l;
            buffer[idx + 1] = r;
            idx += 2;
        }
        Ok(())
    }

    fn recompute_coefficients(&mut self) {
        self.mid_hpf.update(
            self.config.sample_rate_hz,
            self.config.sidechain_hpf.cutoff_hz,
        );
        self.side_hpf.update(
            self.config.sample_rate_hz,
            self.config.sidechain_hpf.cutoff_hz,
        );
        self.mid_env.update_times(
            self.config.sample_rate_hz,
            self.config.mid.attack_ms,
            self.config.mid.release_ms,
        );
        self.side_env.update_times(
            self.config.sample_rate_hz,
            self.config.side.attack_ms,
            self.config.side.release_ms,
        );
        self.mid_makeup_lin = db_to_linear(self.config.mid.makeup_db);
        self.side_makeup_lin = db_to_linear(self.config.side.makeup_db);
        self.mid_trim_lin = db_to_linear(self.config.output_protection.mid_trim_db);
        self.side_trim_lin = db_to_linear(self.config.output_protection.side_trim_db);
        self.ceiling_lin = db_to_linear(self.config.output_protection.ceiling_db);
    }
}

pub fn encode_ms(left: f64, right: f64, mode: MsMatrixMode) -> (f64, f64) {
    match mode {
        MsMatrixMode::EnergyPreserving => (
            (left + right) * FRAC_1_SQRT_2,
            (left - right) * FRAC_1_SQRT_2,
        ),
        MsMatrixMode::StandardHalf => ((left + right) * 0.5, (left - right) * 0.5),
    }
}

pub fn decode_ms(mid: f64, side: f64, mode: MsMatrixMode) -> (f64, f64) {
    match mode {
        MsMatrixMode::EnergyPreserving => {
            ((mid + side) * FRAC_1_SQRT_2, (mid - side) * FRAC_1_SQRT_2)
        }
        MsMatrixMode::StandardHalf => (mid + side, mid - side),
    }
}

pub fn compute_gain_reduction_db(
    level_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
) -> f64 {
    if !level_db.is_finite() || !threshold_db.is_finite() || !ratio.is_finite() || ratio <= 1.0 {
        return 0.0;
    }
    let knee = if knee_db.is_finite() && knee_db > 0.0 {
        knee_db
    } else {
        0.0
    };
    let slope = 1.0 - 1.0 / ratio;
    let delta = level_db - threshold_db;
    if knee <= EPSILON {
        if delta <= 0.0 { 0.0 } else { delta * slope }
    } else if 2.0 * delta < -knee {
        0.0
    } else if 2.0 * delta <= knee {
        let shifted = delta + knee * 0.5;
        slope * shifted * shifted / (2.0 * knee)
    } else {
        delta * slope
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= MIN_DB {
        return 0.0;
    }
    pow10_f64(db * 0.05)
}

pub fn linear_to_db(linear: f64) -> f64 {
    let mag = abs_f64(linear);
    if !mag.is_finite() || mag <= EPSILON {
        return MIN_DB;
    }
    max_f64(20.0 * log10_f64(mag), MIN_DB)
}

fn validate_config(config: &MidSideCompressorConfig) -> Result<(), MidSideCompressorError> {
    if !in_range(
        config.sample_rate_hz,
        MIN_SAMPLE_RATE_HZ,
        MAX_SAMPLE_RATE_HZ,
    ) {
        return Err(MidSideCompressorError::InvalidSampleRate);
    }
    validate_channel(
        &config.mid,
        MidSideCompressorError::InvalidMidThreshold,
        MidSideCompressorError::InvalidMidRatio,
        MidSideCompressorError::InvalidMidAttack,
        MidSideCompressorError::InvalidMidRelease,
        MidSideCompressorError::InvalidMidKnee,
        MidSideCompressorError::InvalidMidMakeup,
    )?;
    validate_channel(
        &config.side,
        MidSideCompressorError::InvalidSideThreshold,
        MidSideCompressorError::InvalidSideRatio,
        MidSideCompressorError::InvalidSideAttack,
        MidSideCompressorError::InvalidSideRelease,
        MidSideCompressorError::InvalidSideKnee,
        MidSideCompressorError::InvalidSideMakeup,
    )?;
    if !in_range(config.link_percent, 0.0, 100.0) {
        return Err(MidSideCompressorError::InvalidLinkPercent);
    }
    let max_hpf = config.sample_rate_hz * 0.45;
    if !in_range(config.sidechain_hpf.cutoff_hz, 10.0, max_hpf) {
        return Err(MidSideCompressorError::InvalidSidechainHpfCutoff);
    }
    if !in_range(config.output_protection.ceiling_db, -24.0, 6.0) {
        return Err(MidSideCompressorError::InvalidOutputCeiling);
    }
    if !in_range(config.output_protection.mid_trim_db, -24.0, 24.0)
        || !in_range(config.output_protection.side_trim_db, -24.0, 24.0)
    {
        return Err(MidSideCompressorError::InvalidOutputTrim);
    }
    if !in_range(config.output_protection.max_balance_skew, 0.0, 1.0) {
        return Err(MidSideCompressorError::InvalidMaxBalanceSkew);
    }
    if !in_range(config.mix, 0.0, 1.0) {
        return Err(MidSideCompressorError::InvalidMix);
    }
    Ok(())
}

fn validate_channel(
    ch: &ChannelCompressorConfig,
    err_threshold: MidSideCompressorError,
    err_ratio: MidSideCompressorError,
    err_attack: MidSideCompressorError,
    err_release: MidSideCompressorError,
    err_knee: MidSideCompressorError,
    err_makeup: MidSideCompressorError,
) -> Result<(), MidSideCompressorError> {
    if !in_range(ch.threshold_db, -80.0, 0.0) {
        return Err(err_threshold);
    }
    if !in_range(ch.ratio, 1.0, 40.0) {
        return Err(err_ratio);
    }
    if !in_range(ch.attack_ms, 0.1, 500.0) {
        return Err(err_attack);
    }
    if !in_range(ch.release_ms, 5.0, 5_000.0) {
        return Err(err_release);
    }
    if !in_range(ch.knee_db, 0.0, 24.0) {
        return Err(err_knee);
    }
    if !in_range(ch.makeup_db, -24.0, 24.0) {
        return Err(err_makeup);
    }
    Ok(())
}

fn in_range(val: f64, lo: f64, hi: f64) -> bool {
    val.is_finite() && val >= lo && val <= hi
}

fn sanitize_sample(sample: f64) -> (f64, bool) {
    if sample.is_finite() {
        (sample, false)
    } else {
        (0.0, true)
    }
}

fn compute_balance(left: f64, right: f64) -> f64 {
    let abs_l = abs_f64(left);
    let abs_r = abs_f64(right);
    let total = abs_l + abs_r;
    if total <= EPSILON {
        0.0
    } else {
        (abs_r - abs_l) / total
    }
}

fn apply_balance_guard(left: f64, right: f64, max_skew: f64) -> (f64, f64, bool) {
    let abs_l = abs_f64(left);
    let abs_r = abs_f64(right);
    let total = abs_l + abs_r;
    if total <= EPSILON {
        return (left, right, false);
    }
    let skew = abs_f64(abs_r - abs_l) / total;
    if skew <= max_skew {
        return (left, right, false);
    }
    let target_hi = total * (1.0 + max_skew) * 0.5;
    let target_lo = total * (1.0 - max_skew) * 0.5;
    let sign_l = if left < 0.0 { -1.0 } else { 1.0 };
    let sign_r = if right < 0.0 { -1.0 } else { 1.0 };
    let (new_l, new_r) = if abs_r > abs_l {
        (sign_l * target_lo, sign_r * target_hi)
    } else {
        (sign_l * target_hi, sign_r * target_lo)
    };
    (new_l, new_r, true)
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn floor_f64(x: f64) -> f64 {
    let trunc = x as i64 as f64;
    if x < trunc { trunc - 1.0 } else { trunc }
}

fn exp_f64(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x <= -708.0 {
        return 0.0;
    }
    if x >= 709.0 {
        return f64::MAX;
    }
    let k = floor_f64(x / LN_2 + 0.5) as i64;
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let scale_exp = k + 1023;
    if scale_exp <= 0 {
        return 0.0;
    }
    if scale_exp >= 2047 {
        return f64::MAX;
    }
    let pow2k = f64::from_bits((scale_exp as u64) << 52);
    sum * pow2k
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || x.is_nan() {
        return f64::NAN;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let mut k = raw_exp - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    if m > SQRT_2 {
        m *= 0.5;
        k += 1;
    } else if m < FRAC_1_SQRT_2 {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow = t;
    let mut sum = t;
    let mut n = 1;
    while n <= 12 {
        pow *= t2;
        sum += pow / ((2 * n + 1) as f64);
        n += 1;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let mut y = x - floor_f64(x / TAU + 0.5) * TAU;
    let mut sign_sin = 1.0;
    let mut sign_cos = 1.0;
    if y > PI * 0.5 {
        y = PI - y;
        sign_cos = -1.0;
    } else if y < -PI * 0.5 {
        y = -PI - y;
        sign_cos = -1.0;
    }
    if y > PI * 0.25 {
        let z = PI * 0.5 - y;
        let (s, c) = poly_sin_cos(z);
        return (sign_sin * c, sign_cos * s);
    }
    if y < -PI * 0.25 {
        sign_sin = -1.0;
        let z = PI * 0.5 + y;
        let (s, c) = poly_sin_cos(z);
        return (sign_sin * c, sign_cos * s);
    }
    let (s, c) = poly_sin_cos(y);
    (sign_sin * s, sign_cos * c)
}

fn poly_sin_cos(z: f64) -> (f64, f64) {
    let z2 = z * z;
    let mut s_term = z;
    let mut s_sum = z;
    let mut c_term = 1.0;
    let mut c_sum = 1.0;
    let mut n = 1;
    while n <= 7 {
        s_term *= -z2 / (((2 * n) * (2 * n + 1)) as f64);
        s_sum += s_term;
        c_term *= -z2 / (((2 * n - 1) * (2 * n)) as f64);
        c_sum += c_term;
        n += 1;
    }
    (s_sum, c_sum)
}

#[cfg(test)]
mod tests;
