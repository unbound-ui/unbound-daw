use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const LN2_F64: f64 = core::f64::consts::LN_2;
const LN10_F64: f64 = core::f64::consts::LN_10;
const EPS_F32: f32 = 1.0e-12;

const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_CROSSOVER_HZ: f32 = 30.0;
const MAX_CROSSOVER_HZ: f32 = 400.0;
const MIN_SUBSONIC_HZ: f32 = 10.0;
const MAX_SUBSONIC_HZ: f32 = 120.0;
const MIN_PROTECT_HZ: f32 = 60.0;
const MAX_PROTECT_HZ: f32 = 1_200.0;
const MIN_DRIVE: f32 = 0.0;
const MAX_DRIVE: f32 = 1.0;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 24.0;
const MIN_SMOOTHING_MS: f32 = 0.0;
const MAX_SMOOTHING_MS: f32 = 250.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BassEnhancerError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidSubsonicFreq,
    InvalidProtectFreq,
    InvalidDrive,
    InvalidBalance,
    InvalidOutputTrim,
    InvalidSmoothingMs,
    ChannelLengthMismatch,
}

impl BassEnhancerError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 Hz 之间且为有限数值",
            Self::InvalidCrossoverFreq => {
                "分频频率无效，必须在 30 至 400 Hz 之间且低于奈奎斯特频率"
            }
            Self::InvalidSubsonicFreq => {
                "次低频高通保护频率无效，必须在 10 至 120 Hz 之间且低于分频频率"
            }
            Self::InvalidProtectFreq => {
                "谐波低通保护频率无效，必须在 60 至 1200 Hz 之间且高于分频频率"
            }
            Self::InvalidDrive => "谐波驱动量无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidBalance => "干湿混合比例无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidOutputTrim => "输出增益微调无效，必须在 -24.0 至 24.0 dB 之间且为有限数值",
            Self::InvalidSmoothingMs => {
                "参数平滑时间无效，必须在 0.0 至 250.0 毫秒之间且为有限数值"
            }
            Self::ChannelLengthMismatch => "左右声道采样缓冲区长度不一致",
        }
    }
}

impl fmt::Display for BassEnhancerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for BassEnhancerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonicMode {
    WarmEven,
    TightOdd,
    HybridPunch,
    SubOctaveBlend,
}

impl HarmonicMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WarmEven => "温暖偶次谐波",
            Self::TightOdd => "紧致奇次谐波",
            Self::HybridPunch => "混合冲击谐波",
            Self::SubOctaveBlend => "次八度融合",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossoverSlope {
    Lr12,
    Lr24,
}

impl CrossoverSlope {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lr12 => "二阶林克威茨-莱利 (12 dB/oct)",
            Self::Lr24 => "四阶林克威茨-莱利 (24 dB/oct)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditionMode {
    Main,
    HarmonicsOnly,
    SubBandOnly,
    HighBandOnly,
}

impl AuditionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Main => "主输出",
            Self::HarmonicsOnly => "仅听新增谐波",
            Self::SubBandOnly => "仅听低频分频带",
            Self::HighBandOnly => "仅听高频直通带",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BassEnhancerConfig {
    pub sample_rate: f32,
    pub crossover_hz: f32,
    pub subsonic_hp_hz: f32,
    pub harmonic_lp_hz: f32,
    pub drive: f32,
    pub mix: f32,
    pub output_trim_db: f32,
    pub smoothing_ms: f32,
    pub sub_octave_amount: f32,
    pub mode: HarmonicMode,
    pub slope: CrossoverSlope,
    pub audition: AuditionMode,
    pub enabled: bool,
}

impl Default for BassEnhancerConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            crossover_hz: 110.0,
            subsonic_hp_hz: 28.0,
            harmonic_lp_hz: 360.0,
            drive: 0.35,
            mix: 0.45,
            output_trim_db: 0.0,
            smoothing_ms: 15.0,
            sub_octave_amount: 0.25,
            mode: HarmonicMode::HybridPunch,
            slope: CrossoverSlope::Lr24,
            audition: AuditionMode::Main,
            enabled: true,
        }
    }
}

impl BassEnhancerConfig {
    pub fn validate(&self) -> Result<(), BassEnhancerError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(BassEnhancerError::InvalidSampleRate);
        }
        let nyquist = 0.5 * self.sample_rate;
        if !self.crossover_hz.is_finite()
            || self.crossover_hz < MIN_CROSSOVER_HZ
            || self.crossover_hz > MAX_CROSSOVER_HZ
            || self.crossover_hz >= nyquist * 0.85
        {
            return Err(BassEnhancerError::InvalidCrossoverFreq);
        }
        if !self.subsonic_hp_hz.is_finite()
            || self.subsonic_hp_hz < MIN_SUBSONIC_HZ
            || self.subsonic_hp_hz > MAX_SUBSONIC_HZ
            || self.subsonic_hp_hz >= self.crossover_hz
        {
            return Err(BassEnhancerError::InvalidSubsonicFreq);
        }
        if !self.harmonic_lp_hz.is_finite()
            || self.harmonic_lp_hz < MIN_PROTECT_HZ
            || self.harmonic_lp_hz > MAX_PROTECT_HZ
            || self.harmonic_lp_hz <= self.crossover_hz
            || self.harmonic_lp_hz >= nyquist * 0.85
        {
            return Err(BassEnhancerError::InvalidProtectFreq);
        }
        if !self.drive.is_finite() || self.drive < MIN_DRIVE || self.drive > MAX_DRIVE {
            return Err(BassEnhancerError::InvalidDrive);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(BassEnhancerError::InvalidBalance);
        }
        if !self.sub_octave_amount.is_finite()
            || self.sub_octave_amount < 0.0
            || self.sub_octave_amount > 1.0
        {
            return Err(BassEnhancerError::InvalidBalance);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(BassEnhancerError::InvalidOutputTrim);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(BassEnhancerError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BassEnhancerTelemetry {
    pub input_peak: f32,
    pub output_peak: f32,
    pub harmonic_rms: f32,
    pub sub_band_rms: f32,
    pub protected_clamp_count: u64,
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        (x + 0.5) as i64 as f64
    } else {
        (x - 0.5) as i64 as f64
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 16 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn wrap_pi(mut x: f64) -> f64 {
    let two_pi = 2.0 * PI_F64;
    let k = round_f64(x / two_pi);
    x -= k * two_pi;
    if x > PI_F64 {
        x -= two_pi;
    } else if x < -PI_F64 {
        x += two_pi;
    }
    x
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = wrap_pi(angle);
    let mut sign_c = 1.0;
    if x > 0.5 * PI_F64 {
        x = PI_F64 - x;
        sign_c = -1.0;
    } else if x < -0.5 * PI_F64 {
        x = -PI_F64 - x;
        sign_c = -1.0;
    }
    let x2 = x * x;
    let s = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362_880.0)))));
    let c_raw = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0 + x2 * (-1.0 / 720.0 + x2 * (1.0 / 40_320.0 - x2 / 3_628_800.0))));
    (s, c_raw * sign_c)
}

fn exp_f64(x: f64) -> f64 {
    let clamped = x.clamp(-60.0, 60.0);
    let k = round_f64(clamped / LN2_F64);
    let r = clamped - k * LN2_F64;
    let r2 = r * r;
    let p = 1.0
        + r
        + r2 * 0.5
        + r2 * r * (1.0 / 6.0)
        + r2 * r2 * (1.0 / 24.0)
        + r2 * r2 * r * (1.0 / 120.0)
        + r2 * r2 * r2 * (1.0 / 720.0)
        + r2 * r2 * r2 * r * (1.0 / 5040.0);
    let mut ki = k as i32;
    let mut scale = 1.0;
    if ki >= 0 {
        while ki > 0 {
            scale *= 2.0;
            ki -= 1;
        }
    } else {
        while ki < 0 {
            scale *= 0.5;
            ki += 1;
        }
    }
    p * scale
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -120.0;
    }
    let mut v = x;
    let mut k = 0i32;
    while v >= 2.0 {
        v *= 0.5;
        k += 1;
    }
    while v < 0.5 {
        v *= 2.0;
        k -= 1;
    }
    let t = (v - 1.0) / (v + 1.0);
    let t2 = t * t;
    let series = t
        * (1.0
            + t2 * (1.0 / 3.0
                + t2 * (1.0 / 5.0 + t2 * (1.0 / 7.0 + t2 * (1.0 / 9.0 + t2 / 11.0)))));
    2.0 * series + (k as f64) * LN2_F64
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    exp_f64((db as f64) * (LN10_F64 / 20.0)) as f32
}

pub fn linear_to_db(linear: f32) -> f32 {
    let mag = if linear.is_finite() {
        abs_f64(linear as f64)
    } else {
        0.0
    };
    if mag <= EPS_F32 as f64 {
        return -120.0;
    }
    (20.0 * ln_f64(mag) / LN10_F64) as f32
}

pub fn soft_tanh(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let xd = x as f64;
    if xd >= 8.0 {
        return 1.0;
    }
    if xd <= -8.0 {
        return -1.0;
    }
    let e = exp_f64(2.0 * xd);
    ((e - 1.0) / (e + 1.0)) as f32
}

#[derive(Debug, Clone, Copy, Default)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_lowpass(&mut self, sample_rate: f32, freq_hz: f32, q: f64) {
        let w0 = 2.0 * PI_F64 * (freq_hz as f64) / (sample_rate as f64);
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = 0.5 * (1.0 - cos_w0) * inv_a0;
        self.b1 = (1.0 - cos_w0) * inv_a0;
        self.b2 = 0.5 * (1.0 - cos_w0) * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_highpass(&mut self, sample_rate: f32, freq_hz: f32, q: f64) {
        let w0 = 2.0 * PI_F64 * (freq_hz as f64) / (sample_rate as f64);
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = 0.5 * (1.0 + cos_w0) * inv_a0;
        self.b1 = -(1.0 + cos_w0) * inv_a0;
        self.b2 = 0.5 * (1.0 + cos_w0) * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let xd = x as f64;
        let y = self.b0 * xd + self.z1;
        self.z1 = self.b1 * xd - self.a1 * y + self.z2;
        self.z2 = self.b2 * xd - self.a2 * y;
        if y.is_finite() { y as f32 } else { 0.0 }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct LrCrossover {
    lp1: Biquad,
    lp2: Biquad,
    hp1: Biquad,
    hp2: Biquad,
    order_24: bool,
}

impl LrCrossover {
    fn configure(&mut self, sample_rate: f32, freq_hz: f32, slope: CrossoverSlope) {
        match slope {
            CrossoverSlope::Lr12 => {
                self.order_24 = false;
                self.lp1.set_lowpass(sample_rate, freq_hz, 0.5);
                self.hp1.set_highpass(sample_rate, freq_hz, 0.5);
            }
            CrossoverSlope::Lr24 => {
                self.order_24 = true;
                let q = core::f64::consts::FRAC_1_SQRT_2;
                self.lp1.set_lowpass(sample_rate, freq_hz, q);
                self.lp2.set_lowpass(sample_rate, freq_hz, q);
                self.hp1.set_highpass(sample_rate, freq_hz, q);
                self.hp2.set_highpass(sample_rate, freq_hz, q);
            }
        }
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    fn split(&mut self, x: f32) -> (f32, f32) {
        let mut lo = self.lp1.process(x);
        let mut hi = self.hp1.process(x);
        if self.order_24 {
            lo = self.lp2.process(lo);
            hi = self.hp2.process(hi);
        }
        (lo, hi)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct DcBlocker {
    r: f64,
    x1: f64,
    y1: f64,
}

impl DcBlocker {
    fn configure(&mut self, sample_rate: f32) {
        let fc = 8.0_f64;
        self.r = exp_f64(-2.0 * PI_F64 * fc / (sample_rate as f64)).clamp(0.95, 0.9999);
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let xd = x as f64;
        let y = xd - self.x1 + self.r * self.y1;
        self.x1 = xd;
        self.y1 = y;
        if y.is_finite() { y as f32 } else { 0.0 }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct OnePoleSmoother {
    coeff: f64,
    current: f64,
    target: f64,
}

impl OnePoleSmoother {
    fn new(initial: f32) -> Self {
        Self {
            coeff: 1.0,
            current: initial as f64,
            target: initial as f64,
        }
    }

    fn configure(&mut self, sample_rate: f32, smoothing_ms: f32) {
        if smoothing_ms <= 0.0 {
            self.coeff = 1.0;
            return;
        }
        let samples = (smoothing_ms as f64) * 0.001 * (sample_rate as f64);
        self.coeff = (1.0 - exp_f64(-1.0 / samples.max(1.0))).clamp(0.0, 1.0);
    }

    fn set_target(&mut self, value: f32) {
        self.target = value as f64;
    }

    fn next(&mut self) -> f32 {
        self.current += self.coeff * (self.target - self.current);
        self.current as f32
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct SubOctaveDivider {
    prev_sample: f32,
    flip: f32,
    env: f32,
}

impl SubOctaveDivider {
    fn reset(&mut self) {
        self.prev_sample = 0.0;
        self.flip = 1.0;
        self.env = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        if self.prev_sample <= 0.0 && x > 0.0 {
            self.flip = -self.flip;
        }
        self.prev_sample = x;
        let abs_x = if x < 0.0 { -x } else { x };
        let attack = 0.08;
        let release = 0.002;
        if abs_x > self.env {
            self.env += attack * (abs_x - self.env);
        } else {
            self.env += release * (abs_x - self.env);
        }
        self.flip * self.env
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    crossover: LrCrossover,
    subsonic_hp: Biquad,
    harmonic_lp: Biquad,
    dc_blocker: DcBlocker,
    sub_divider: SubOctaveDivider,
}

impl Default for ChannelState {
    fn default() -> Self {
        Self {
            crossover: LrCrossover::default(),
            subsonic_hp: Biquad::default(),
            harmonic_lp: Biquad::default(),
            dc_blocker: DcBlocker::default(),
            sub_divider: SubOctaveDivider::default(),
        }
    }
}

impl ChannelState {
    fn configure(&mut self, cfg: &BassEnhancerConfig) {
        let q = core::f64::consts::FRAC_1_SQRT_2;
        self.crossover
            .configure(cfg.sample_rate, cfg.crossover_hz, cfg.slope);
        self.subsonic_hp
            .set_highpass(cfg.sample_rate, cfg.subsonic_hp_hz, q);
        self.harmonic_lp
            .set_lowpass(cfg.sample_rate, cfg.harmonic_lp_hz, q);
        self.dc_blocker.configure(cfg.sample_rate);
    }

    fn reset(&mut self) {
        self.crossover.reset();
        self.subsonic_hp.reset();
        self.harmonic_lp.reset();
        self.dc_blocker.reset();
        self.sub_divider.reset();
    }
}

#[derive(Debug, Clone)]
pub struct HarmonicBassEnhancer {
    config: BassEnhancerConfig,
    left: ChannelState,
    right: ChannelState,
    drive_smoother: OnePoleSmoother,
    mix_smoother: OnePoleSmoother,
    trim_smoother: OnePoleSmoother,
    sub_oct_smoother: OnePoleSmoother,
    telemetry: BassEnhancerTelemetry,
}

impl HarmonicBassEnhancer {
    pub fn new(config: BassEnhancerConfig) -> Result<Self, BassEnhancerError> {
        config.validate()?;
        let trim_lin = db_to_linear(config.output_trim_db);
        let mut enhancer = Self {
            config,
            left: ChannelState::default(),
            right: ChannelState::default(),
            drive_smoother: OnePoleSmoother::new(config.drive),
            mix_smoother: OnePoleSmoother::new(config.mix),
            trim_smoother: OnePoleSmoother::new(trim_lin),
            sub_oct_smoother: OnePoleSmoother::new(config.sub_octave_amount),
            telemetry: BassEnhancerTelemetry::default(),
        };
        enhancer.reconfigure();
        Ok(enhancer)
    }

    pub fn config(&self) -> &BassEnhancerConfig {
        &self.config
    }

    pub fn telemetry(&self) -> &BassEnhancerTelemetry {
        &self.telemetry
    }

    pub fn update_config(&mut self, config: BassEnhancerConfig) -> Result<(), BassEnhancerError> {
        config.validate()?;
        self.config = config;
        self.reconfigure();
        Ok(())
    }

    fn reconfigure(&mut self) {
        self.left.configure(&self.config);
        self.right.configure(&self.config);
        self.drive_smoother
            .configure(self.config.sample_rate, self.config.smoothing_ms);
        self.mix_smoother
            .configure(self.config.sample_rate, self.config.smoothing_ms);
        self.trim_smoother
            .configure(self.config.sample_rate, self.config.smoothing_ms);
        self.sub_oct_smoother
            .configure(self.config.sample_rate, self.config.smoothing_ms);

        self.drive_smoother.set_target(self.config.drive);
        self.mix_smoother.set_target(self.config.mix);
        self.trim_smoother
            .set_target(db_to_linear(self.config.output_trim_db));
        self.sub_oct_smoother
            .set_target(self.config.sub_octave_amount);
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.telemetry = BassEnhancerTelemetry::default();
    }

    fn synthesize_harmonics(
        &self,
        state: &mut ChannelState,
        sub_sample: f32,
        drive: f32,
        sub_oct_amt: f32,
    ) -> f32 {
        let gain = 1.0 + drive * 7.0;
        let driven = sub_sample * gain;
        let shaped = match self.config.mode {
            HarmonicMode::WarmEven => {
                let bias = 0.22 * drive;
                soft_tanh(driven + bias) - soft_tanh(bias)
            }
            HarmonicMode::TightOdd => soft_tanh(driven * 1.15),
            HarmonicMode::HybridPunch => {
                let odd = soft_tanh(driven);
                let bias = 0.18 * drive;
                let even = soft_tanh(driven + bias) - soft_tanh(bias);
                0.55 * odd + 0.45 * even
            }
            HarmonicMode::SubOctaveBlend => {
                let odd = soft_tanh(driven);
                let sub = state.sub_divider.process(sub_sample);
                (1.0 - 0.5 * sub_oct_amt) * odd + sub_oct_amt * sub
            }
        };
        let norm = if gain > 0.0 {
            shaped / (1.0 + drive * 1.2)
        } else {
            0.0
        };
        let no_dc = state.dc_blocker.process(norm);
        state.harmonic_lp.process(no_dc)
    }

    fn process_channel(
        &mut self,
        is_right: bool,
        input: f32,
        drive: f32,
        mix: f32,
        trim: f32,
        sub_oct_amt: f32,
    ) -> (f32, f32, f32, bool) {
        let clean_in = if input.is_finite() { input } else { 0.0 };
        if !self.config.enabled {
            return (clean_in * trim, 0.0, 0.0, false);
        }
        let state = if is_right {
            &mut self.right
        } else {
            &mut self.left
        };
        let (sub_raw, hi_band) = state.crossover.split(clean_in);
        let sub_protected = state.subsonic_hp.process(sub_raw);
        let mode = self.config.mode;
        let gain = 1.0 + drive * 7.0;
        let driven = sub_protected * gain;
        let shaped = match mode {
            HarmonicMode::WarmEven => {
                let bias = 0.22 * drive;
                soft_tanh(driven + bias) - soft_tanh(bias)
            }
            HarmonicMode::TightOdd => soft_tanh(driven * 1.15),
            HarmonicMode::HybridPunch => {
                let odd = soft_tanh(driven);
                let bias = 0.18 * drive;
                let even = soft_tanh(driven + bias) - soft_tanh(bias);
                0.55 * odd + 0.45 * even
            }
            HarmonicMode::SubOctaveBlend => {
                let odd = soft_tanh(driven);
                let sub = state.sub_divider.process(sub_protected);
                (1.0 - 0.5 * sub_oct_amt) * odd + sub_oct_amt * sub
            }
        };
        let norm = if gain > 0.0 {
            shaped / (1.0 + drive * 1.2)
        } else {
            0.0
        };
        let no_dc = state.dc_blocker.process(norm);
        let harmonics = state.harmonic_lp.process(no_dc);

        let mixed = match self.config.audition {
            AuditionMode::Main => hi_band + sub_protected + mix * harmonics,
            AuditionMode::HarmonicsOnly => harmonics,
            AuditionMode::SubBandOnly => sub_protected,
            AuditionMode::HighBandOnly => hi_band,
        };
        let raw_out = mixed * trim;
        let mut clamped = false;
        let out = if raw_out > 1.0 {
            clamped = true;
            1.0
        } else if raw_out < -1.0 {
            clamped = true;
            -1.0
        } else if raw_out.is_finite() {
            raw_out
        } else {
            clamped = true;
            0.0
        };
        (out, harmonics, sub_protected, clamped)
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let drive = self.drive_smoother.next();
        let mix = self.mix_smoother.next();
        let trim = self.trim_smoother.next();
        let sub_oct_amt = self.sub_oct_smoother.next();

        let (out_l, harm_l, sub_l, cl_l) =
            self.process_channel(false, left, drive, mix, trim, sub_oct_amt);
        let (out_r, harm_r, sub_r, cl_r) =
            self.process_channel(true, right, drive, mix, trim, sub_oct_amt);

        let in_peak = max_abs(left, right);
        let out_peak = max_abs(out_l, out_r);
        if in_peak > self.telemetry.input_peak {
            self.telemetry.input_peak = in_peak;
        }
        if out_peak > self.telemetry.output_peak {
            self.telemetry.output_peak = out_peak;
        }
        self.telemetry.harmonic_rms =
            sqrt_f64(0.5 * ((harm_l as f64) * (harm_l as f64) + (harm_r as f64) * (harm_r as f64)))
                as f32;
        self.telemetry.sub_band_rms =
            sqrt_f64(0.5 * ((sub_l as f64) * (sub_l as f64) + (sub_r as f64) * (sub_r as f64)))
                as f32;
        if cl_l {
            self.telemetry.protected_clamp_count += 1;
        }
        if cl_r {
            self.telemetry.protected_clamp_count += 1;
        }
        (out_l, out_r)
    }

    pub fn process_mono_frame(&mut self, sample: f32) -> f32 {
        let (out_l, _) = self.process_stereo_frame(sample, sample);
        out_l
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BassEnhancerError> {
        if left.len() != right.len() {
            return Err(BassEnhancerError::ChannelLengthMismatch);
        }
        let len = left.len();
        if len == 0 {
            return Ok(());
        }
        let mut harm_sum = 0.0_f64;
        let mut sub_sum = 0.0_f64;
        let mut max_in = 0.0_f32;
        let mut max_out = 0.0_f32;
        let mut clamps = 0_u64;

        let mut i = 0;
        while i < len {
            let drive = self.drive_smoother.next();
            let mix = self.mix_smoother.next();
            let trim = self.trim_smoother.next();
            let sub_oct_amt = self.sub_oct_smoother.next();

            let in_l = left[i];
            let in_r = right[i];
            let (out_l, harm_l, sub_l, cl_l) =
                self.process_channel(false, in_l, drive, mix, trim, sub_oct_amt);
            let (out_r, harm_r, sub_r, cl_r) =
                self.process_channel(true, in_r, drive, mix, trim, sub_oct_amt);
            left[i] = out_l;
            right[i] = out_r;

            let p_in = max_abs(in_l, in_r);
            if p_in > max_in {
                max_in = p_in;
            }
            let p_out = max_abs(out_l, out_r);
            if p_out > max_out {
                max_out = p_out;
            }
            harm_sum +=
                0.5 * ((harm_l as f64) * (harm_l as f64) + (harm_r as f64) * (harm_r as f64));
            sub_sum += 0.5 * ((sub_l as f64) * (sub_l as f64) + (sub_r as f64) * (sub_r as f64));
            if cl_l {
                clamps += 1;
            }
            if cl_r {
                clamps += 1;
            }
            i += 1;
        }
        self.telemetry.input_peak = max_in;
        self.telemetry.output_peak = max_out;
        self.telemetry.harmonic_rms = sqrt_f64(harm_sum / (len as f64)) as f32;
        self.telemetry.sub_band_rms = sqrt_f64(sub_sum / (len as f64)) as f32;
        self.telemetry.protected_clamp_count += clamps;
        Ok(())
    }

    pub fn process_mono_block(&mut self, samples: &mut [f32]) {
        let mut i = 0;
        while i < samples.len() {
            samples[i] = self.process_mono_frame(samples[i]);
            i += 1;
        }
    }

    pub fn preview_harmonic_sample(&mut self, sub_sample: f32) -> f32 {
        let mut scratch = self.left;
        let out = self.synthesize_harmonics(
            &mut scratch,
            sub_sample,
            self.config.drive,
            self.config.sub_octave_amount,
        );
        self.left = scratch;
        out
    }
}

fn max_abs(a: f32, b: f32) -> f32 {
    let aa = if a.is_finite() {
        if a < 0.0 { -a } else { a }
    } else {
        0.0
    };
    let bb = if b.is_finite() {
        if b < 0.0 { -b } else { b }
    } else {
        0.0
    };
    if aa > bb { aa } else { bb }
}

#[cfg(test)]
mod tests;
