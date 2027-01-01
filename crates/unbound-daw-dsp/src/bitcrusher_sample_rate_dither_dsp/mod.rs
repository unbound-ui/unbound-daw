use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_BIT_DEPTH: f32 = 1.0;
const MAX_BIT_DEPTH: f32 = 24.0;
const MIN_DOWNSAMPLE_FACTOR: f32 = 1.0;
const MAX_DOWNSAMPLE_FACTOR: f32 = 512.0;
const MIN_PRE_FILTER_HZ: f32 = 20.0;
const MIN_DRIVE_DB: f32 = 0.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_DITHER_LSB: f32 = 0.0;
const MAX_DITHER_LSB: f32 = 2.0;
const MIN_OUTPUT_GAIN_DB: f32 = -48.0;
const MAX_OUTPUT_GAIN_DB: f32 = 24.0;
const MIN_SMOOTH_TIME_MS: f32 = 0.0;
const MAX_SMOOTH_TIME_MS: f32 = 500.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const PI_F32: f32 = core::f32::consts::PI;
const LOG2_10_OVER_20: f32 = 0.166_096_4;
const LN_2_F32: f32 = core::f32::consts::LN_2;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantizeMode {
    MidTread,
    MidRiser,
    Truncate,
}

impl QuantizeMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MidTread => "中梯量化",
            Self::MidRiser => "中升量化",
            Self::Truncate => "截断量化",
        }
    }
}

impl fmt::Display for QuantizeMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveCurve {
    Clean,
    SoftTanh,
    CubicSoft,
    ArctanSoft,
}

impl DriveCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Clean => "线性直通",
            Self::SoftTanh => "双曲正切软削波",
            Self::CubicSoft => "三次软削波",
            Self::ArctanSoft => "反正切软削波",
        }
    }
}

impl fmt::Display for DriveCurve {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DitherMode {
    Off,
    Tpdf,
    HighPassTpdf,
}

impl DitherMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭抖动",
            Self::Tpdf => "三角概率密度抖动",
            Self::HighPassTpdf => "高通三角概率密度抖动",
        }
    }
}

impl fmt::Display for DitherMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AntiAliasSlope {
    Off,
    OnePole,
    TwoPoleCascade,
}

impl AntiAliasSlope {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭预滤波",
            Self::OnePole => "一阶低通预滤波",
            Self::TwoPoleCascade => "二阶级联低通预滤波",
        }
    }
}

impl fmt::Display for AntiAliasSlope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BitcrusherError {
    InvalidSampleRate,
    InvalidBitDepth,
    InvalidDownsampleFactor,
    InvalidTargetSampleRate,
    InvalidPreFilterCutoff,
    InvalidDriveDb,
    InvalidDitherLsb,
    InvalidMix,
    InvalidOutputGainDb,
    InvalidSmoothTimeMs,
    ChannelLengthMismatch,
}

impl BitcrusherError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 至 384000 赫兹范围内",
            Self::InvalidBitDepth => "量化位深必须为有限值且位于 1 至 24 位范围内",
            Self::InvalidDownsampleFactor => "降采样倍率必须为有限值且位于 1 至 512 倍范围内",
            Self::InvalidTargetSampleRate => {
                "目标降采样率必须为有限值且介于 16 赫兹与当前采样率之间"
            }
            Self::InvalidPreFilterCutoff => "抗混叠预滤波截止频率必须为有限值且低于奈奎斯特频率",
            Self::InvalidDriveDb => "驱动增益必须为有限值且位于 0 至 36 分贝范围内",
            Self::InvalidDitherLsb => "抖动幅度必须为有限值且位于 0 至 2 最低有效位范围内",
            Self::InvalidMix => "干湿混合比例必须为有限值且位于 0 至 1 范围内",
            Self::InvalidOutputGainDb => "输出增益必须为有限值且位于 -48 至 24 分贝范围内",
            Self::InvalidSmoothTimeMs => "参数平滑时间必须为有限值且位于 0 至 500 毫秒范围内",
            Self::ChannelLengthMismatch => "左右声道采样缓冲长度不一致",
        }
    }
}

impl fmt::Display for BitcrusherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for BitcrusherError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BitcrusherParams {
    pub sample_rate_hz: f32,
    pub bit_depth: f32,
    pub quantize_mode: QuantizeMode,
    pub downsample_factor: f32,
    pub anti_alias_slope: AntiAliasSlope,
    pub anti_alias_cutoff_hz: f32,
    pub drive_db: f32,
    pub drive_curve: DriveCurve,
    pub dither_mode: DitherMode,
    pub dither_amplitude_lsb: f32,
    pub dc_block_enabled: bool,
    pub mix: f32,
    pub output_gain_db: f32,
    pub smooth_time_ms: f32,
    pub bypass: bool,
    pub seed: u64,
}

impl Default for BitcrusherParams {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            bit_depth: 12.0,
            quantize_mode: QuantizeMode::MidTread,
            downsample_factor: 4.0,
            anti_alias_slope: AntiAliasSlope::OnePole,
            anti_alias_cutoff_hz: 5_500.0,
            drive_db: 3.0,
            drive_curve: DriveCurve::SoftTanh,
            dither_mode: DitherMode::Tpdf,
            dither_amplitude_lsb: 1.0,
            dc_block_enabled: true,
            mix: 1.0,
            output_gain_db: 0.0,
            smooth_time_ms: 8.0,
            bypass: false,
            seed: 0x5741_3132_375f_4453,
        }
    }
}

impl BitcrusherParams {
    pub fn preset_warm_lofi(sample_rate_hz: f32) -> Self {
        let mut p = Self::default();
        p.sample_rate_hz = sample_rate_hz;
        p.bit_depth = 10.5;
        p.downsample_factor = 4.0;
        p.anti_alias_slope = AntiAliasSlope::TwoPoleCascade;
        p.anti_alias_cutoff_hz = clamp_f32(sample_rate_hz * 0.11, 200.0, sample_rate_hz * 0.45);
        p.drive_db = 4.5;
        p.drive_curve = DriveCurve::SoftTanh;
        p.dither_mode = DitherMode::Tpdf;
        p.dither_amplitude_lsb = 1.0;
        p.mix = 0.75;
        p
    }

    pub fn preset_retro_12bit(sample_rate_hz: f32) -> Self {
        let mut p = Self::default();
        p.sample_rate_hz = sample_rate_hz;
        p.bit_depth = 12.0;
        p.downsample_factor = 2.0;
        p.anti_alias_slope = AntiAliasSlope::OnePole;
        p.anti_alias_cutoff_hz = clamp_f32(sample_rate_hz * 0.22, 400.0, sample_rate_hz * 0.48);
        p.drive_db = 1.5;
        p.drive_curve = DriveCurve::CubicSoft;
        p.dither_mode = DitherMode::HighPassTpdf;
        p.dither_amplitude_lsb = 0.85;
        p.mix = 1.0;
        p
    }

    pub fn preset_arcade_8bit(sample_rate_hz: f32) -> Self {
        let mut p = Self::default();
        p.sample_rate_hz = sample_rate_hz;
        p.bit_depth = 8.0;
        p.quantize_mode = QuantizeMode::MidRiser;
        p.downsample_factor = 6.0;
        p.anti_alias_slope = AntiAliasSlope::Off;
        p.anti_alias_cutoff_hz = clamp_f32(sample_rate_hz * 0.25, 400.0, sample_rate_hz * 0.48);
        p.drive_db = 6.0;
        p.drive_curve = DriveCurve::ArctanSoft;
        p.dither_mode = DitherMode::Off;
        p.dither_amplitude_lsb = 0.0;
        p.mix = 1.0;
        p
    }

    pub fn preset_subtle_dither(sample_rate_hz: f32) -> Self {
        let mut p = Self::default();
        p.sample_rate_hz = sample_rate_hz;
        p.bit_depth = 16.0;
        p.downsample_factor = 1.0;
        p.anti_alias_slope = AntiAliasSlope::Off;
        p.anti_alias_cutoff_hz = clamp_f32(sample_rate_hz * 0.45, 400.0, sample_rate_hz * 0.49);
        p.drive_db = 0.0;
        p.drive_curve = DriveCurve::Clean;
        p.dither_mode = DitherMode::HighPassTpdf;
        p.dither_amplitude_lsb = 1.0;
        p.dc_block_enabled = false;
        p.mix = 1.0;
        p
    }

    pub fn with_target_sample_rate(mut self, target_hz: f32) -> Result<Self, BitcrusherError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(BitcrusherError::InvalidSampleRate);
        }
        if !target_hz.is_finite() || target_hz < 16.0 || target_hz > self.sample_rate_hz {
            return Err(BitcrusherError::InvalidTargetSampleRate);
        }
        let factor = clamp_f32(
            self.sample_rate_hz / target_hz,
            MIN_DOWNSAMPLE_FACTOR,
            MAX_DOWNSAMPLE_FACTOR,
        );
        self.downsample_factor = factor;
        Ok(self)
    }

    pub fn validate(&self) -> Result<(), BitcrusherError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(BitcrusherError::InvalidSampleRate);
        }
        if !self.bit_depth.is_finite()
            || self.bit_depth < MIN_BIT_DEPTH
            || self.bit_depth > MAX_BIT_DEPTH
        {
            return Err(BitcrusherError::InvalidBitDepth);
        }
        if !self.downsample_factor.is_finite()
            || self.downsample_factor < MIN_DOWNSAMPLE_FACTOR
            || self.downsample_factor > MAX_DOWNSAMPLE_FACTOR
        {
            return Err(BitcrusherError::InvalidDownsampleFactor);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.anti_alias_cutoff_hz.is_finite()
            || self.anti_alias_cutoff_hz < MIN_PRE_FILTER_HZ
            || self.anti_alias_cutoff_hz >= nyquist
        {
            return Err(BitcrusherError::InvalidPreFilterCutoff);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(BitcrusherError::InvalidDriveDb);
        }
        if !self.dither_amplitude_lsb.is_finite()
            || self.dither_amplitude_lsb < MIN_DITHER_LSB
            || self.dither_amplitude_lsb > MAX_DITHER_LSB
        {
            return Err(BitcrusherError::InvalidDitherLsb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(BitcrusherError::InvalidMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(BitcrusherError::InvalidOutputGainDb);
        }
        if !self.smooth_time_ms.is_finite()
            || self.smooth_time_ms < MIN_SMOOTH_TIME_MS
            || self.smooth_time_ms > MAX_SMOOTH_TIME_MS
        {
            return Err(BitcrusherError::InvalidSmoothTimeMs);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BitcrusherStats {
    pub frames_processed: u64,
    pub held_frames: u64,
    pub clipped_samples: u64,
    pub non_finite_sanitized: u64,
    pub input_peak: f32,
    pub output_peak: f32,
    pub quant_error_sq_sum: f64,
    pub fingerprint_fnv1a: u64,
}

impl Default for BitcrusherStats {
    fn default() -> Self {
        Self {
            frames_processed: 0,
            held_frames: 0,
            clipped_samples: 0,
            non_finite_sanitized: 0,
            input_peak: 0.0,
            output_peak: 0.0,
            quant_error_sq_sum: 0.0,
            fingerprint_fnv1a: FNV_OFFSET_BASIS,
        }
    }
}

impl BitcrusherStats {
    pub fn quant_error_rms(&self) -> f32 {
        if self.frames_processed == 0 {
            return 0.0;
        }
        let samples = (self.frames_processed as f64) * 2.0;
        let mean_sq = self.quant_error_sq_sum / samples;
        sqrt_f64(mean_sq) as f32
    }
}

#[derive(Clone, Copy, Debug)]
struct ParamSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl ParamSmoother {
    fn new(initial: f32, sample_rate_hz: f32, time_ms: f32) -> Self {
        let mut s = Self {
            current: initial,
            target: initial,
            coeff: 1.0,
        };
        s.set_time_ms(sample_rate_hz, time_ms);
        s
    }

    fn set_time_ms(&mut self, sample_rate_hz: f32, time_ms: f32) {
        if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
            self.coeff = 1.0;
            return;
        }
        let tau_samples = sample_rate_hz * (time_ms * 0.001);
        let a = exp_f32(-1.0 / tau_samples);
        self.coeff = clamp_f32(1.0 - a, 0.0, 1.0);
    }

    fn set_target(&mut self, target: f32) {
        self.target = sanitize_f32(target);
    }

    fn snap(&mut self, value: f32) {
        let clean = sanitize_f32(value);
        self.current = clean;
        self.target = clean;
    }

    fn next(&mut self) -> f32 {
        self.current += (self.target - self.current) * self.coeff;
        self.current = flush_denormal_f32(self.current);
        self.current
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleLowpass {
    z1: f32,
    alpha: f32,
}

impl OnePoleLowpass {
    fn new(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let mut lp = Self {
            z1: 0.0,
            alpha: 1.0,
        };
        lp.set_cutoff(sample_rate_hz, cutoff_hz);
        lp
    }

    fn set_cutoff(&mut self, sample_rate_hz: f32, cutoff_hz: f32) {
        if sample_rate_hz <= 0.0 {
            self.alpha = 1.0;
            return;
        }
        let fc = clamp_f32(cutoff_hz, MIN_PRE_FILTER_HZ, sample_rate_hz * 0.495);
        let w = 2.0 * PI_F32 * fc / sample_rate_hz;
        let a = exp_f32(-w);
        self.alpha = clamp_f32(1.0 - a, 0.0, 1.0);
    }

    fn process(&mut self, x: f32) -> f32 {
        self.z1 += (x - self.z1) * self.alpha;
        self.z1 = flush_denormal_f32(self.z1);
        self.z1
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    x1: f32,
    y1: f32,
    coeff: f32,
}

impl DcBlocker {
    fn new(sample_rate_hz: f32) -> Self {
        let mut dc = Self {
            x1: 0.0,
            y1: 0.0,
            coeff: 0.995,
        };
        dc.set_sample_rate(sample_rate_hz);
        dc
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f32) {
        if sample_rate_hz <= 0.0 {
            self.coeff = 0.995;
            return;
        }
        let fc = 10.0;
        let c = exp_f32(-2.0 * PI_F32 * fc / sample_rate_hz);
        self.coeff = clamp_f32(c, 0.9, 0.9999);
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + self.coeff * self.y1;
        self.x1 = flush_denormal_f32(x);
        self.y1 = flush_denormal_f32(y);
        self.y1
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct TpdfPrng {
    state: u64,
    prev_uniform: f32,
}

impl TpdfPrng {
    fn new(seed: u64, channel: u64) -> Self {
        let mixed = splitmix64(seed ^ channel.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        Self {
            state: if mixed == 0 {
                0x6a09_e667_f3bc_c909
            } else {
                mixed
            },
            prev_uniform: 0.0,
        }
    }

    fn next_uniform_signed(&mut self) -> f32 {
        let mut z = self.state;
        z ^= z >> 12;
        z ^= z << 25;
        z ^= z >> 27;
        self.state = z;
        let bits = z.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40;
        let norm = (bits as f32) * (1.0 / 16_777_216.0);
        norm - 0.5
    }

    fn next_dither(&mut self, mode: DitherMode) -> f32 {
        match mode {
            DitherMode::Off => 0.0,
            DitherMode::Tpdf => {
                let u1 = self.next_uniform_signed();
                let u2 = self.next_uniform_signed();
                u1 - u2
            }
            DitherMode::HighPassTpdf => {
                let u = self.next_uniform_signed();
                let out = u - self.prev_uniform;
                self.prev_uniform = u;
                out
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct ChannelState {
    pre_lp1: OnePoleLowpass,
    pre_lp2: OnePoleLowpass,
    dc: DcBlocker,
    prng: TpdfPrng,
    hold_sample: f32,
    phase: f32,
    primed: bool,
}

impl ChannelState {
    fn new(sample_rate_hz: f32, cutoff_hz: f32, seed: u64, channel: u64) -> Self {
        Self {
            pre_lp1: OnePoleLowpass::new(sample_rate_hz, cutoff_hz),
            pre_lp2: OnePoleLowpass::new(sample_rate_hz, cutoff_hz),
            dc: DcBlocker::new(sample_rate_hz),
            prng: TpdfPrng::new(seed, channel),
            hold_sample: 0.0,
            phase: 0.0,
            primed: false,
        }
    }

    fn reset(&mut self, seed: u64, channel: u64) {
        self.pre_lp1.reset();
        self.pre_lp2.reset();
        self.dc.reset();
        self.prng = TpdfPrng::new(seed, channel);
        self.hold_sample = 0.0;
        self.phase = 0.0;
        self.primed = false;
    }

    fn set_filter(&mut self, sample_rate_hz: f32, cutoff_hz: f32) {
        self.pre_lp1.set_cutoff(sample_rate_hz, cutoff_hz);
        self.pre_lp2.set_cutoff(sample_rate_hz, cutoff_hz);
        self.dc.set_sample_rate(sample_rate_hz);
    }
}

#[derive(Clone, Debug)]
pub struct BitcrusherProcessor {
    params: BitcrusherParams,
    channels: [ChannelState; 2],
    bit_depth_smoother: ParamSmoother,
    factor_smoother: ParamSmoother,
    drive_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    out_gain_smoother: ParamSmoother,
    stats: BitcrusherStats,
}

impl BitcrusherProcessor {
    pub fn new(params: BitcrusherParams) -> Result<Self, BitcrusherError> {
        params.validate()?;
        let sr = params.sample_rate_hz;
        let ms = params.smooth_time_ms;
        let drive_lin = db_to_linear_f32(params.drive_db);
        let out_lin = db_to_linear_f32(params.output_gain_db);
        Ok(Self {
            channels: [
                ChannelState::new(sr, params.anti_alias_cutoff_hz, params.seed, 0),
                ChannelState::new(sr, params.anti_alias_cutoff_hz, params.seed, 1),
            ],
            bit_depth_smoother: ParamSmoother::new(params.bit_depth, sr, ms),
            factor_smoother: ParamSmoother::new(params.downsample_factor, sr, ms),
            drive_smoother: ParamSmoother::new(drive_lin, sr, ms),
            mix_smoother: ParamSmoother::new(params.mix, sr, ms),
            out_gain_smoother: ParamSmoother::new(out_lin, sr, ms),
            stats: BitcrusherStats::default(),
            params,
        })
    }

    pub fn params(&self) -> BitcrusherParams {
        self.params
    }

    pub fn set_params(&mut self, params: BitcrusherParams) -> Result<(), BitcrusherError> {
        params.validate()?;
        let sr = params.sample_rate_hz;
        let ms = params.smooth_time_ms;
        self.bit_depth_smoother.set_time_ms(sr, ms);
        self.factor_smoother.set_time_ms(sr, ms);
        self.drive_smoother.set_time_ms(sr, ms);
        self.mix_smoother.set_time_ms(sr, ms);
        self.out_gain_smoother.set_time_ms(sr, ms);
        self.bit_depth_smoother.set_target(params.bit_depth);
        self.factor_smoother.set_target(params.downsample_factor);
        self.drive_smoother
            .set_target(db_to_linear_f32(params.drive_db));
        self.mix_smoother.set_target(params.mix);
        self.out_gain_smoother
            .set_target(db_to_linear_f32(params.output_gain_db));
        self.channels[0].set_filter(sr, params.anti_alias_cutoff_hz);
        self.channels[1].set_filter(sr, params.anti_alias_cutoff_hz);
        self.params = params;
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), BitcrusherError> {
        let mut next = self.params;
        next.sample_rate_hz = sample_rate_hz;
        let max_fc = sample_rate_hz * 0.49;
        if next.anti_alias_cutoff_hz >= sample_rate_hz * 0.5 && max_fc >= MIN_PRE_FILTER_HZ {
            next.anti_alias_cutoff_hz = max_fc;
        }
        self.set_params(next)
    }

    pub fn reset(&mut self) {
        self.channels[0].reset(self.params.seed, 0);
        self.channels[1].reset(self.params.seed, 1);
        self.bit_depth_smoother.snap(self.params.bit_depth);
        self.factor_smoother.snap(self.params.downsample_factor);
        self.drive_smoother
            .snap(db_to_linear_f32(self.params.drive_db));
        self.mix_smoother.snap(self.params.mix);
        self.out_gain_smoother
            .snap(db_to_linear_f32(self.params.output_gain_db));
        self.stats = BitcrusherStats::default();
    }

    pub fn stats(&self) -> BitcrusherStats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats = BitcrusherStats::default();
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (in_l, san_l) = clean_input_sample(left);
        let (in_r, san_r) = clean_input_sample(right);
        self.stats.non_finite_sanitized += u64::from(san_l) + u64::from(san_r);
        self.stats.frames_processed += 1;

        let in_peak = max_f32(abs_f32(in_l), abs_f32(in_r));
        if in_peak > self.stats.input_peak {
            self.stats.input_peak = in_peak;
        }

        if self.params.bypass {
            let out_peak = max_f32(abs_f32(in_l), abs_f32(in_r));
            if out_peak > self.stats.output_peak {
                self.stats.output_peak = out_peak;
            }
            self.stats.fingerprint_fnv1a = fnv1a_mix_f32(self.stats.fingerprint_fnv1a, in_l);
            self.stats.fingerprint_fnv1a = fnv1a_mix_f32(self.stats.fingerprint_fnv1a, in_r);
            return (in_l, in_r);
        }

        let bit_depth = clamp_f32(self.bit_depth_smoother.next(), MIN_BIT_DEPTH, MAX_BIT_DEPTH);
        let factor = clamp_f32(
            self.factor_smoother.next(),
            MIN_DOWNSAMPLE_FACTOR,
            MAX_DOWNSAMPLE_FACTOR,
        );
        let drive_lin = self.drive_smoother.next();
        let mix = clamp_f32(self.mix_smoother.next(), 0.0, 1.0);
        let out_gain = self.out_gain_smoother.next();

        let step = 2.0 / pow2_f32(bit_depth);
        let inv_step = 1.0 / step;
        let dither_scale = self.params.dither_amplitude_lsb * step;

        let (out_l, held_l, clip_l, err_l) = process_channel(
            &mut self.channels[0],
            in_l,
            &self.params,
            factor,
            drive_lin,
            step,
            inv_step,
            dither_scale,
            mix,
            out_gain,
        );
        let (out_r, held_r, clip_r, err_r) = process_channel(
            &mut self.channels[1],
            in_r,
            &self.params,
            factor,
            drive_lin,
            step,
            inv_step,
            dither_scale,
            mix,
            out_gain,
        );

        if held_l || held_r {
            self.stats.held_frames += 1;
        }
        self.stats.clipped_samples += u64::from(clip_l) + u64::from(clip_r);
        self.stats.quant_error_sq_sum += (err_l as f64) * (err_l as f64);
        self.stats.quant_error_sq_sum += (err_r as f64) * (err_r as f64);

        let out_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        if out_peak > self.stats.output_peak {
            self.stats.output_peak = out_peak;
        }
        self.stats.fingerprint_fnv1a = fnv1a_mix_f32(self.stats.fingerprint_fnv1a, out_l);
        self.stats.fingerprint_fnv1a = fnv1a_mix_f32(self.stats.fingerprint_fnv1a, out_r);
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<BitcrusherStats, BitcrusherError> {
        if left.len() != right.len() {
            return Err(BitcrusherError::ChannelLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_sample(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(self.stats)
    }

    pub fn process_mono_block(
        &mut self,
        samples: &mut [f32],
    ) -> Result<BitcrusherStats, BitcrusherError> {
        for s in samples.iter_mut() {
            let (ol, _) = self.process_sample(*s, *s);
            *s = ol;
        }
        Ok(self.stats)
    }
}

#[allow(clippy::too_many_arguments)]
fn process_channel(
    ch: &mut ChannelState,
    dry: f32,
    params: &BitcrusherParams,
    factor: f32,
    drive_lin: f32,
    step: f32,
    inv_step: f32,
    dither_scale: f32,
    mix: f32,
    out_gain: f32,
) -> (f32, bool, bool, f32) {
    let filtered = match params.anti_alias_slope {
        AntiAliasSlope::Off => dry,
        AntiAliasSlope::OnePole => ch.pre_lp1.process(dry),
        AntiAliasSlope::TwoPoleCascade => {
            let s1 = ch.pre_lp1.process(dry);
            ch.pre_lp2.process(s1)
        }
    };

    let held: bool;
    if !ch.primed || ch.phase >= factor {
        ch.primed = true;
        if ch.phase >= factor {
            ch.phase -= factor;
            if ch.phase >= factor {
                ch.phase = 0.0;
            }
        } else {
            ch.phase = 0.0;
        }
        ch.hold_sample = filtered;
        held = false;
    } else {
        held = true;
    }
    ch.phase += 1.0;

    let driven = apply_drive(ch.hold_sample * drive_lin, params.drive_curve);
    let clipped = abs_f32(ch.hold_sample * drive_lin) > 1.0;

    let dither = ch.prng.next_dither(params.dither_mode) * dither_scale;
    let dithered = driven + dither;
    let quantized = clamp_f32(
        quantize_sample(dithered, step, inv_step, params.quantize_mode),
        -1.0,
        1.0,
    );
    let quant_err = quantized - driven;

    let wet = if params.dc_block_enabled {
        ch.dc.process(quantized)
    } else {
        quantized
    };

    let blended = (dry * (1.0 - mix) + wet * mix) * out_gain;
    let out = flush_denormal_f32(sanitize_f32(blended));
    (out, held, clipped, quant_err)
}

fn apply_drive(x: f32, curve: DriveCurve) -> f32 {
    match curve {
        DriveCurve::Clean => clamp_f32(x, -1.0, 1.0),
        DriveCurve::SoftTanh => tanh_f32(x),
        DriveCurve::CubicSoft => {
            let c = clamp_f32(x, -1.5, 1.5);
            c - (c * c * c) * (4.0 / 27.0)
        }
        DriveCurve::ArctanSoft => (2.0 / PI_F32) * atan_f32(x),
    }
}

fn quantize_sample(x: f32, step: f32, inv_step: f32, mode: QuantizeMode) -> f32 {
    match mode {
        QuantizeMode::MidTread => round_f32(x * inv_step) * step,
        QuantizeMode::MidRiser => (floor_f32(x * inv_step) + 0.5) * step,
        QuantizeMode::Truncate => trunc_f32(x * inv_step) * step,
    }
}

fn clean_input_sample(x: f32) -> (f32, bool) {
    if !x.is_finite() {
        return (0.0, true);
    }
    (flush_denormal_f32(x), false)
}

fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() {
        flush_denormal_f32(x)
    } else {
        0.0
    }
}

fn flush_denormal_f32(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn floor_f32(x: f32) -> f32 {
    let clamped = clamp_f32(x, -1.0e15, 1.0e15);
    let i = clamped as i64;
    let f = i as f32;
    if clamped < f { f - 1.0 } else { f }
}

fn trunc_f32(x: f32) -> f32 {
    let clamped = clamp_f32(x, -1.0e15, 1.0e15);
    (clamped as i64) as f32
}

fn round_f32(x: f32) -> f32 {
    if x >= 0.0 {
        floor_f32(x + 0.5)
    } else {
        -floor_f32(-x + 0.5)
    }
}

fn pow2_f32(x: f32) -> f32 {
    let clamped = clamp_f32(x, -120.0, 120.0);
    let i = floor_f32(clamped);
    let f = clamped - i;
    let p = 1.0
        + f * (0.693_147_2
            + f * (0.240_226_5 + f * (0.055_504_1 + f * (0.009_618_1 + f * 0.001_333_4))));
    let exp_bits = ((i as i32 + 127) as u32) << 23;
    let scale = f32::from_bits(exp_bits);
    p * scale
}

fn exp_f32(x: f32) -> f32 {
    pow2_f32(x / LN_2_F32)
}

fn db_to_linear_f32(db: f32) -> f32 {
    pow2_f32(db * LOG2_10_OVER_20)
}

fn tanh_f32(x: f32) -> f32 {
    let c = clamp_f32(x, -9.0, 9.0);
    let e2 = exp_f32(2.0 * c);
    (e2 - 1.0) / (e2 + 1.0)
}

fn atan_f32(x: f32) -> f32 {
    let ax = abs_f32(x);
    let s = if x < 0.0 { -1.0 } else { 1.0 };
    if ax <= 1.0 {
        let x2 = ax * ax;
        let poly = ax
            * (0.999_866
                + x2 * (-0.330_299_5 + x2 * (0.180_141 + x2 * (-0.085_133 + x2 * 0.020_835_1))));
        s * poly
    } else {
        let inv = 1.0 / ax;
        let x2 = inv * inv;
        let poly = inv
            * (0.999_866
                + x2 * (-0.330_299_5 + x2 * (0.180_141 + x2 * (-0.085_133 + x2 * 0.020_835_1))));
        s * (PI_F32 * 0.5 - poly)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut idx = 0usize;
    while idx < 16 {
        g = 0.5 * (g + x / g);
        idx += 1;
    }
    g
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn fnv1a_mix_f32(mut hash: u64, value: f32) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    for b in normalized.to_bits().to_le_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
