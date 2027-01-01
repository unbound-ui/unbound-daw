use core::fmt;

const DENORMAL_FLOOR: f32 = 1.0e-24_f32;
const SHELF_Q: f32 = 0.707_106_77_f32;
const SOFT_CLIP_KNEE: f32 = 0.92_f32;
const SOFT_CLIP_CEILING: f32 = 1.0_f32;
const LOG2_10: f32 = 3.321_928_1_f32;
const LN_10: f32 = 2.302_585_1_f32;
const LN_2: f32 = 0.693_147_2_f32;
const INV_LN_2: f32 = 1.442_695_0_f32;
const PI_F32: f32 = core::f32::consts::PI;
const TWO_PI_F32: f32 = PI_F32 * 2.0_f32;
const HALF_PI_F32: f32 = core::f32::consts::FRAC_PI_2;
const MAX_TAN_ARG: f32 = 1.54_f32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelNycError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidSidechainHpfHz,
    InvalidMakeupDb,
    InvalidLowShelfFreqHz,
    InvalidLowShelfGainDb,
    InvalidHighShelfFreqHz,
    InvalidHighShelfGainDb,
    InvalidBlend,
    InvalidOutputGainDb,
    NyquistExceeded,
    MismatchedBufferLength,
}

impl ParallelNycError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidDriveDb => "输入激励增益必须为有限值且位于 -18 dB 至 24 dB 之间",
            Self::InvalidThresholdDb => "压缩阈值必须为有限值且位于 -60 dB 至 0 dB 之间",
            Self::InvalidRatio => "压缩比率必须为有限值且位于 1.5 至 40.0 之间",
            Self::InvalidKneeDb => "软拐点宽度必须为有限值且位于 0 dB 至 24 dB 之间",
            Self::InvalidAttackMs => "起音时间必须为有限值且位于 0.1 ms 至 80 ms 之间",
            Self::InvalidReleaseMs => "释放时间必须为有限值且位于 10 ms 至 1000 ms 之间",
            Self::InvalidSidechainHpfHz => "侧链高通频率必须为有限值且位于 20 Hz 至 400 Hz 之间",
            Self::InvalidMakeupDb => "补偿增益必须为有限值且位于 0 dB 至 36 dB 之间",
            Self::InvalidLowShelfFreqHz => "低频搁架频率必须为有限值且位于 30 Hz 至 400 Hz 之间",
            Self::InvalidLowShelfGainDb => "低频搁架增益必须为有限值且位于 -12 dB 至 18 dB 之间",
            Self::InvalidHighShelfFreqHz => {
                "高频搁架频率必须为有限值且位于 2000 Hz 至 18000 Hz 之间"
            }
            Self::InvalidHighShelfGainDb => "高频搁架增益必须为有限值且位于 -12 dB 至 18 dB 之间",
            Self::InvalidBlend => "并联混合比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputGainDb => "输出增益必须为有限值且位于 -24 dB 至 18 dB 之间",
            Self::NyquistExceeded => "滤波器截止频率必须严格低于奈奎斯特频率的 0.45 倍",
            Self::MismatchedBufferLength => "左右声道缓冲区长度必须一致且交错缓冲区长度为偶数",
        }
    }
}

impl fmt::Display for ParallelNycError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParallelNycConfig {
    pub sample_rate_hz: f32,
    pub drive_db: f32,
    pub threshold_db: f32,
    pub ratio: f32,
    pub knee_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub sidechain_hpf_hz: f32,
    pub makeup_db: f32,
    pub low_shelf_freq_hz: f32,
    pub low_shelf_gain_db: f32,
    pub high_shelf_freq_hz: f32,
    pub high_shelf_gain_db: f32,
    pub blend: f32,
    pub output_gain_db: f32,
    pub wet_solo: bool,
    pub smiley_eq_enabled: bool,
}

impl Default for ParallelNycConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0_f32,
            drive_db: 0.0_f32,
            threshold_db: -26.0_f32,
            ratio: 10.0_f32,
            knee_db: 6.0_f32,
            attack_ms: 2.5_f32,
            release_ms: 95.0_f32,
            sidechain_hpf_hz: 90.0_f32,
            makeup_db: 10.0_f32,
            low_shelf_freq_hz: 100.0_f32,
            low_shelf_gain_db: 6.0_f32,
            high_shelf_freq_hz: 8_000.0_f32,
            high_shelf_gain_db: 5.0_f32,
            blend: 0.38_f32,
            output_gain_db: 0.0_f32,
            wet_solo: false,
            smiley_eq_enabled: true,
        }
    }
}

impl ParallelNycConfig {
    pub fn validate(&self) -> Result<(), ParallelNycError> {
        if !in_range(self.sample_rate_hz, 8_000.0_f32, 384_000.0_f32) {
            return Err(ParallelNycError::InvalidSampleRate);
        }
        if !in_range(self.drive_db, -18.0_f32, 24.0_f32) {
            return Err(ParallelNycError::InvalidDriveDb);
        }
        if !in_range(self.threshold_db, -60.0_f32, 0.0_f32) {
            return Err(ParallelNycError::InvalidThresholdDb);
        }
        if !in_range(self.ratio, 1.5_f32, 40.0_f32) {
            return Err(ParallelNycError::InvalidRatio);
        }
        if !in_range(self.knee_db, 0.0_f32, 24.0_f32) {
            return Err(ParallelNycError::InvalidKneeDb);
        }
        if !in_range(self.attack_ms, 0.1_f32, 80.0_f32) {
            return Err(ParallelNycError::InvalidAttackMs);
        }
        if !in_range(self.release_ms, 10.0_f32, 1_000.0_f32) {
            return Err(ParallelNycError::InvalidReleaseMs);
        }
        if !in_range(self.sidechain_hpf_hz, 20.0_f32, 400.0_f32) {
            return Err(ParallelNycError::InvalidSidechainHpfHz);
        }
        if !in_range(self.makeup_db, 0.0_f32, 36.0_f32) {
            return Err(ParallelNycError::InvalidMakeupDb);
        }
        if !in_range(self.low_shelf_freq_hz, 30.0_f32, 400.0_f32) {
            return Err(ParallelNycError::InvalidLowShelfFreqHz);
        }
        if !in_range(self.low_shelf_gain_db, -12.0_f32, 18.0_f32) {
            return Err(ParallelNycError::InvalidLowShelfGainDb);
        }
        if !in_range(self.high_shelf_freq_hz, 2_000.0_f32, 18_000.0_f32) {
            return Err(ParallelNycError::InvalidHighShelfFreqHz);
        }
        if !in_range(self.high_shelf_gain_db, -12.0_f32, 18.0_f32) {
            return Err(ParallelNycError::InvalidHighShelfGainDb);
        }
        if !in_range(self.blend, 0.0_f32, 1.0_f32) {
            return Err(ParallelNycError::InvalidBlend);
        }
        if !in_range(self.output_gain_db, -24.0_f32, 18.0_f32) {
            return Err(ParallelNycError::InvalidOutputGainDb);
        }
        let max_freq = self.sample_rate_hz * 0.45_f32;
        if self.sidechain_hpf_hz >= max_freq
            || self.low_shelf_freq_hz >= max_freq
            || self.high_shelf_freq_hz >= max_freq
        {
            return Err(ParallelNycError::NyquistExceeded);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ParallelNycMetrics {
    pub gain_reduction_db: f32,
    pub max_gain_reduction_db: f32,
    pub dry_peak_linear: f32,
    pub wet_peak_linear: f32,
    pub output_peak_linear: f32,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHpf {
    coeff: f32,
    prev_x: f32,
    prev_y: f32,
}

impl OnePoleHpf {
    fn from_cutoff(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let coeff = exp_f32(-TWO_PI_F32 * cutoff_hz / sample_rate_hz).clamp(0.0_f32, 0.999_9_f32);
        Self {
            coeff,
            prev_x: 0.0_f32,
            prev_y: 0.0_f32,
        }
    }

    fn update_cutoff(&mut self, sample_rate_hz: f32, cutoff_hz: f32) {
        self.coeff = exp_f32(-TWO_PI_F32 * cutoff_hz / sample_rate_hz).clamp(0.0_f32, 0.999_9_f32);
    }

    fn reset(&mut self) {
        self.prev_x = 0.0_f32;
        self.prev_y = 0.0_f32;
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = self.coeff * (self.prev_y + x - self.prev_x);
        self.prev_x = x;
        self.prev_y = zap_denormal(y);
        self.prev_y
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl BiquadCoeffs {
    fn identity() -> Self {
        Self {
            b0: 1.0_f32,
            b1: 0.0_f32,
            b2: 0.0_f32,
            a1: 0.0_f32,
            a2: 0.0_f32,
        }
    }

    fn low_shelf(sample_rate_hz: f32, freq_hz: f32, gain_db: f32, q: f32) -> Self {
        if abs_f32(gain_db) < 1.0e-4_f32 {
            return Self::identity();
        }
        let a = pow10_f32(gain_db * 0.025_f32);
        let omega = TWO_PI_F32 * freq_hz / sample_rate_hz;
        let sin_w = sin_f32(omega);
        let cos_w = cos_f32(omega);
        let sqrt_a = sqrt_f32(a);
        let alpha = sin_w / (2.0_f32 * q);
        let two_sqrt_a_alpha = 2.0_f32 * sqrt_a * alpha;

        let a_plus_1 = a + 1.0_f32;
        let a_minus_1 = a - 1.0_f32;
        let b0 = a * (a_plus_1 - a_minus_1 * cos_w + two_sqrt_a_alpha);
        let b1 = 2.0_f32 * a * (a_minus_1 - a_plus_1 * cos_w);
        let b2 = a * (a_plus_1 - a_minus_1 * cos_w - two_sqrt_a_alpha);
        let a0 = a_plus_1 + a_minus_1 * cos_w + two_sqrt_a_alpha;
        let a1 = -2.0_f32 * (a_minus_1 + a_plus_1 * cos_w);
        let a2 = a_plus_1 + a_minus_1 * cos_w - two_sqrt_a_alpha;

        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    fn high_shelf(sample_rate_hz: f32, freq_hz: f32, gain_db: f32, q: f32) -> Self {
        if abs_f32(gain_db) < 1.0e-4_f32 {
            return Self::identity();
        }
        let a = pow10_f32(gain_db * 0.025_f32);
        let omega = TWO_PI_F32 * freq_hz / sample_rate_hz;
        let sin_w = sin_f32(omega);
        let cos_w = cos_f32(omega);
        let sqrt_a = sqrt_f32(a);
        let alpha = sin_w / (2.0_f32 * q);
        let two_sqrt_a_alpha = 2.0_f32 * sqrt_a * alpha;

        let a_plus_1 = a + 1.0_f32;
        let a_minus_1 = a - 1.0_f32;
        let b0 = a * (a_plus_1 + a_minus_1 * cos_w + two_sqrt_a_alpha);
        let b1 = -2.0_f32 * a * (a_minus_1 + a_plus_1 * cos_w);
        let b2 = a * (a_plus_1 + a_minus_1 * cos_w - two_sqrt_a_alpha);
        let a0 = a_plus_1 - a_minus_1 * cos_w + two_sqrt_a_alpha;
        let a1 = 2.0_f32 * (a_minus_1 - a_plus_1 * cos_w);
        let a2 = a_plus_1 - a_minus_1 * cos_w - two_sqrt_a_alpha;

        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    fn normalize(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Self {
        if !a0.is_finite() || abs_f32(a0) < 1.0e-12_f32 {
            return Self::identity();
        }
        let inv_a0 = 1.0_f32 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct StereoBiquad {
    coeffs: BiquadCoeffs,
    z1_l: f32,
    z2_l: f32,
    z1_r: f32,
    z2_r: f32,
}

impl StereoBiquad {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1_l: 0.0_f32,
            z2_l: 0.0_f32,
            z1_r: 0.0_f32,
            z2_r: 0.0_f32,
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    fn reset(&mut self) {
        self.z1_l = 0.0_f32;
        self.z2_l = 0.0_f32;
        self.z1_r = 0.0_f32;
        self.z2_r = 0.0_f32;
    }

    fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        let c = self.coeffs;
        let out_l = c.b0 * l + self.z1_l;
        self.z1_l = zap_denormal(c.b1 * l - c.a1 * out_l + self.z2_l);
        self.z2_l = zap_denormal(c.b2 * l - c.a2 * out_l);

        let out_r = c.b0 * r + self.z1_r;
        self.z1_r = zap_denormal(c.b1 * r - c.a1 * out_r + self.z2_r);
        self.z2_r = zap_denormal(c.b2 * r - c.a2 * out_r);
        (out_l, out_r)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ParallelNycSmashBusDsp {
    config: ParallelNycConfig,
    drive_gain: f32,
    makeup_gain: f32,
    output_gain: f32,
    attack_coeff: f32,
    release_coeff: f32,
    env_db: f32,
    current_gr_db: f32,
    sc_hpf_l: OnePoleHpf,
    sc_hpf_r: OnePoleHpf,
    low_shelf: StereoBiquad,
    high_shelf: StereoBiquad,
    metrics: ParallelNycMetrics,
}

impl ParallelNycSmashBusDsp {
    pub fn new(config: ParallelNycConfig) -> Result<Self, ParallelNycError> {
        config.validate()?;
        let drive_gain = db_to_lin(config.drive_db);
        let makeup_gain = db_to_lin(config.makeup_db);
        let output_gain = db_to_lin(config.output_gain_db);
        let attack_coeff = time_coeff_ms(config.sample_rate_hz, config.attack_ms);
        let release_coeff = time_coeff_ms(config.sample_rate_hz, config.release_ms);
        let sc_hpf_l = OnePoleHpf::from_cutoff(config.sample_rate_hz, config.sidechain_hpf_hz);
        let sc_hpf_r = OnePoleHpf::from_cutoff(config.sample_rate_hz, config.sidechain_hpf_hz);
        let low_shelf = StereoBiquad::new(BiquadCoeffs::low_shelf(
            config.sample_rate_hz,
            config.low_shelf_freq_hz,
            config.low_shelf_gain_db,
            SHELF_Q,
        ));
        let high_shelf = StereoBiquad::new(BiquadCoeffs::high_shelf(
            config.sample_rate_hz,
            config.high_shelf_freq_hz,
            config.high_shelf_gain_db,
            SHELF_Q,
        ));
        Ok(Self {
            config,
            drive_gain,
            makeup_gain,
            output_gain,
            attack_coeff,
            release_coeff,
            env_db: -120.0_f32,
            current_gr_db: 0.0_f32,
            sc_hpf_l,
            sc_hpf_r,
            low_shelf,
            high_shelf,
            metrics: ParallelNycMetrics::default(),
        })
    }

    pub fn update_config(&mut self, config: ParallelNycConfig) -> Result<(), ParallelNycError> {
        config.validate()?;
        self.drive_gain = db_to_lin(config.drive_db);
        self.makeup_gain = db_to_lin(config.makeup_db);
        self.output_gain = db_to_lin(config.output_gain_db);
        self.attack_coeff = time_coeff_ms(config.sample_rate_hz, config.attack_ms);
        self.release_coeff = time_coeff_ms(config.sample_rate_hz, config.release_ms);
        self.sc_hpf_l
            .update_cutoff(config.sample_rate_hz, config.sidechain_hpf_hz);
        self.sc_hpf_r
            .update_cutoff(config.sample_rate_hz, config.sidechain_hpf_hz);
        self.low_shelf.set_coeffs(BiquadCoeffs::low_shelf(
            config.sample_rate_hz,
            config.low_shelf_freq_hz,
            config.low_shelf_gain_db,
            SHELF_Q,
        ));
        self.high_shelf.set_coeffs(BiquadCoeffs::high_shelf(
            config.sample_rate_hz,
            config.high_shelf_freq_hz,
            config.high_shelf_gain_db,
            SHELF_Q,
        ));
        self.config = config;
        Ok(())
    }

    pub fn config(&self) -> ParallelNycConfig {
        self.config
    }

    pub fn metrics(&self) -> ParallelNycMetrics {
        self.metrics
    }

    pub fn reset(&mut self) {
        self.env_db = -120.0_f32;
        self.current_gr_db = 0.0_f32;
        self.sc_hpf_l.reset();
        self.sc_hpf_r.reset();
        self.low_shelf.reset();
        self.high_shelf.reset();
        self.metrics = ParallelNycMetrics::default();
    }

    pub fn reset_peak_meters(&mut self) {
        self.metrics.max_gain_reduction_db = 0.0_f32;
        self.metrics.dry_peak_linear = 0.0_f32;
        self.metrics.wet_peak_linear = 0.0_f32;
        self.metrics.output_peak_linear = 0.0_f32;
    }

    pub fn compute_curve_gain_db(&self, input_db: f32) -> f32 {
        let clamped_in = sanitize_f32(input_db).clamp(-120.0_f32, 36.0_f32);
        let threshold = self.config.threshold_db;
        let knee = self.config.knee_db;
        let half_knee = knee * 0.5_f32;
        let slope = 1.0_f32 - (1.0_f32 / self.config.ratio);
        let diff = clamped_in - threshold;

        if knee > 0.0_f32 && diff > -half_knee && diff < half_knee {
            let x = diff + half_knee;
            -slope * (x * x) / (2.0_f32 * knee)
        } else if diff >= half_knee {
            -slope * diff
        } else {
            0.0_f32
        }
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = zap_denormal(sanitize_f32(left));
        let dry_r = zap_denormal(sanitize_f32(right));

        let dry_peak = max_f32(abs_f32(dry_l), abs_f32(dry_r));
        if dry_peak > self.metrics.dry_peak_linear {
            self.metrics.dry_peak_linear = dry_peak;
        }

        let in_l = dry_l * self.drive_gain;
        let in_r = dry_r * self.drive_gain;

        let sc_l = self.sc_hpf_l.process(in_l);
        let sc_r = self.sc_hpf_r.process(in_r);
        let det_lin = max_f32(abs_f32(sc_l), abs_f32(sc_r));
        let det_db = lin_to_db(det_lin);

        let coeff = if det_db > self.env_db {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env_db = coeff * self.env_db + (1.0_f32 - coeff) * det_db;
        if !self.env_db.is_finite() {
            self.env_db = -120.0_f32;
        }

        let gr_db = self.compute_curve_gain_db(self.env_db);
        self.current_gr_db = gr_db;
        self.metrics.gain_reduction_db = gr_db;
        if gr_db < self.metrics.max_gain_reduction_db {
            self.metrics.max_gain_reduction_db = gr_db;
        }

        let comp_gain = db_to_lin(gr_db) * self.makeup_gain;
        let mut wet_l = in_l * comp_gain;
        let mut wet_r = in_r * comp_gain;

        if self.config.smiley_eq_enabled {
            let (ls_l, ls_r) = self.low_shelf.process(wet_l, wet_r);
            let (hs_l, hs_r) = self.high_shelf.process(ls_l, ls_r);
            wet_l = hs_l;
            wet_r = hs_r;
        }

        let wet_peak = max_f32(abs_f32(wet_l), abs_f32(wet_r));
        if wet_peak > self.metrics.wet_peak_linear {
            self.metrics.wet_peak_linear = wet_peak;
        }

        let (mixed_l, mixed_r) = if self.config.wet_solo {
            (wet_l, wet_r)
        } else {
            let wet_mix = self.config.blend;
            let dry_mix = 1.0_f32 - wet_mix;
            (
                dry_l * dry_mix + wet_l * wet_mix,
                dry_r * dry_mix + wet_r * wet_mix,
            )
        };

        let out_l = soft_limit(sanitize_f32(mixed_l * self.output_gain));
        let out_r = soft_limit(sanitize_f32(mixed_r * self.output_gain));

        let out_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        if out_peak > self.metrics.output_peak_linear {
            self.metrics.output_peak_linear = out_peak;
        }
        self.metrics.processed_frames = self.metrics.processed_frames.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<ParallelNycMetrics, ParallelNycError> {
        if left.len() != right.len() {
            return Err(ParallelNycError::MismatchedBufferLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(self.metrics)
    }

    pub fn process_interleaved_in_place(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<ParallelNycMetrics, ParallelNycError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(ParallelNycError::MismatchedBufferLength);
        }
        let mut idx = 0_usize;
        while idx < interleaved.len() {
            let l = interleaved[idx];
            let r = interleaved[idx + 1];
            let (out_l, out_r) = self.process_frame(l, r);
            interleaved[idx] = out_l;
            interleaved[idx + 1] = out_r;
            idx += 2;
        }
        Ok(self.metrics)
    }

    pub fn preview_smiley_gain_db(&self, freq_hz: f32) -> f32 {
        if !self.config.smiley_eq_enabled {
            return 0.0_f32;
        }
        let f = sanitize_f32(freq_hz).clamp(10.0_f32, self.config.sample_rate_hz * 0.49_f32);
        let low_mag = biquad_magnitude_db(
            BiquadCoeffs::low_shelf(
                self.config.sample_rate_hz,
                self.config.low_shelf_freq_hz,
                self.config.low_shelf_gain_db,
                SHELF_Q,
            ),
            self.config.sample_rate_hz,
            f,
        );
        let high_mag = biquad_magnitude_db(
            BiquadCoeffs::high_shelf(
                self.config.sample_rate_hz,
                self.config.high_shelf_freq_hz,
                self.config.high_shelf_gain_db,
                SHELF_Q,
            ),
            self.config.sample_rate_hz,
            f,
        );
        low_mag + high_mag
    }
}

fn biquad_magnitude_db(c: BiquadCoeffs, sample_rate_hz: f32, freq_hz: f32) -> f32 {
    let w = TWO_PI_F32 * freq_hz / sample_rate_hz;
    let cw = cos_f32(w);
    let sw = sin_f32(w);
    let c2w = cos_f32(2.0_f32 * w);
    let s2w = sin_f32(2.0_f32 * w);

    let num_re = c.b0 + c.b1 * cw + c.b2 * c2w;
    let num_im = -(c.b1 * sw + c.b2 * s2w);
    let den_re = 1.0_f32 + c.a1 * cw + c.a2 * c2w;
    let den_im = -(c.a1 * sw + c.a2 * s2w);

    let num_sq = num_re * num_re + num_im * num_im;
    let den_sq = den_re * den_re + den_im * den_im;
    if den_sq <= 1.0e-18_f32 {
        return 0.0_f32;
    }
    lin_to_db(sqrt_f32(num_sq / den_sq))
}

fn in_range(v: f32, min_v: f32, max_v: f32) -> bool {
    v.is_finite() && v >= min_v && v <= max_v
}

fn sanitize_f32(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0_f32 }
}

fn zap_denormal(v: f32) -> f32 {
    if abs_f32(v) < DENORMAL_FLOOR {
        0.0_f32
    } else {
        v
    }
}

fn abs_f32(v: f32) -> f32 {
    if v < 0.0_f32 { -v } else { v }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn soft_limit(x: f32) -> f32 {
    let ax = abs_f32(x);
    if ax <= SOFT_CLIP_KNEE {
        return x;
    }
    let span = SOFT_CLIP_CEILING - SOFT_CLIP_KNEE;
    let excess = ax - SOFT_CLIP_KNEE;
    let compressed = SOFT_CLIP_KNEE + span * (excess / (excess + span));
    if x < 0.0_f32 { -compressed } else { compressed }
}

fn time_coeff_ms(sample_rate_hz: f32, ms: f32) -> f32 {
    let samples = (ms * 0.001_f32) * sample_rate_hz;
    if samples <= 1.0_f32 {
        0.0_f32
    } else {
        exp_f32(-1.0_f32 / samples).clamp(0.0_f32, 0.999_99_f32)
    }
}

fn db_to_lin(db: f32) -> f32 {
    pow10_f32(db * 0.05_f32)
}

fn lin_to_db(lin: f32) -> f32 {
    if lin <= 1.0e-6_f32 {
        -120.0_f32
    } else {
        20.0_f32 * ln_f32(lin) / LN_10
    }
}

fn pow10_f32(x: f32) -> f32 {
    exp_f32(x * LN_10)
}

fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0_f32 || !x.is_finite() {
        return 0.0_f32;
    }
    let mut g = if x >= 1.0_f32 { x * 0.5_f32 } else { 1.0_f32 };
    let mut bits = x.to_bits();
    bits = 0x1fbd_1df5_u32.wrapping_add(bits >> 1);
    let init = f32::from_bits(bits);
    if init.is_finite() && init > 0.0_f32 {
        g = init;
    }
    g = 0.5_f32 * (g + x / g);
    g = 0.5_f32 * (g + x / g);
    g = 0.5_f32 * (g + x / g);
    g
}

fn exp_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return if x.is_sign_negative() {
            0.0_f32
        } else {
            1.0e20_f32
        };
    }
    let xc = x.clamp(-88.0_f32, 88.0_f32);
    let k_f = floor_f32(xc * INV_LN_2 + 0.5_f32);
    let k = k_f as i32;
    let r = xc - k_f * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let poly = 1.0_f32
        + r
        + r2 * 0.5_f32
        + r3 * (1.0_f32 / 6.0_f32)
        + r4 * (1.0_f32 / 24.0_f32)
        + r5 * (1.0_f32 / 120.0_f32);
    let exp_bits = ((k + 127).clamp(1, 254) as u32) << 23;
    poly * f32::from_bits(exp_bits)
}

fn ln_f32(x: f32) -> f32 {
    if x <= 0.0_f32 || !x.is_finite() {
        return -120.0_f32;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 23) as i32) - 127;
    let mant_bits = (bits & 0x007f_ffff_u32) | 0x3f80_0000_u32;
    let mut m = f32::from_bits(mant_bits);
    let mut e = exp as f32;
    if m > 1.414_213_5_f32 {
        m *= 0.5_f32;
        e += 1.0_f32;
    }
    let t = (m - 1.0_f32) / (m + 1.0_f32);
    let t2 = t * t;
    let series = t * (1.0_f32 + t2 * (1.0_f32 / 3.0_f32 + t2 * (1.0_f32 / 5.0_f32 + t2 / 7.0_f32)));
    let _ = LOG2_10;
    2.0_f32 * series + e * LN_2
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if x < f { f - 1.0_f32 } else { f }
}

fn wrap_pi(x: f32) -> f32 {
    let k = floor_f32((x + PI_F32) / TWO_PI_F32);
    x - k * TWO_PI_F32
}

fn sin_f32(x: f32) -> f32 {
    let mut w = wrap_pi(x);
    if w > HALF_PI_F32 {
        w = PI_F32 - w;
    } else if w < -HALF_PI_F32 {
        w = -PI_F32 - w;
    }
    let w2 = w * w;
    w * (1.0_f32
        + w2 * (-1.0_f32 / 6.0_f32 + w2 * (1.0_f32 / 120.0_f32 + w2 * (-1.0_f32 / 5_040.0_f32))))
}

fn cos_f32(x: f32) -> f32 {
    let _ = MAX_TAN_ARG;
    sin_f32(x + HALF_PI_F32)
}

#[cfg(test)]
mod tests;
