use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CENTER_FREQ_HZ: f32 = 20.0;
const MAX_CENTER_FREQ_RATIO: f32 = 0.45;
const MIN_Q: f32 = 0.1;
const MAX_Q: f32 = 20.0;
const MIN_THRESHOLD_DB: f32 = -96.0;
const MAX_THRESHOLD_DB: f32 = 12.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 100.0;
const MIN_KNEE_DB: f32 = 0.0;
const MAX_KNEE_DB: f32 = 36.0;
const MIN_MAX_REDUCTION_DB: f32 = 0.0;
const MAX_MAX_REDUCTION_DB: f32 = 60.0;
const MIN_ATTACK_MS: f32 = 0.05;
const MAX_ATTACK_MS: f32 = 500.0;
const MIN_RELEASE_MS: f32 = 1.0;
const MAX_RELEASE_MS: f32 = 5_000.0;
const MIN_RMS_WINDOW_MS: f32 = 0.1;
const MAX_RMS_WINDOW_MS: f32 = 500.0;
const MIN_STEREO_LINK: f32 = 0.0;
const MAX_STEREO_LINK: f32 = 1.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const FLOOR_LINEAR: f32 = 1.0e-6;
const FLOOR_DB: f32 = -120.0;
const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const LN2: f32 = core::f32::consts::LN_2;
const LN10: f32 = core::f32::consts::LN_10;
const INV_LN10: f32 = 0.434_294_5;
const INV_LN2: f32 = 1.442_695;
const HALF_LN2: f32 = 0.346_573_6;
const INV_SQRT2: f32 = core::f32::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorError {
    InvalidSampleRate,
    InvalidCenterFreq,
    InvalidQ,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidMaxReductionDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidRmsWindowMs,
    InvalidStereoLink,
    SidechainLengthMismatch,
    OutputLengthMismatch,
}

impl DetectorError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是 8000 至 384000 Hz 之间的有限正数",
            Self::InvalidCenterFreq => "中心频率必须是 20 Hz 至 0.45 倍采样率之间的有限数值",
            Self::InvalidQ => "品质因数 Q 必须是 0.1 至 20.0 之间的有限数值",
            Self::InvalidThresholdDb => "阈值必须是 -96.0 至 12.0 dB 之间的有限数值",
            Self::InvalidRatio => "压缩比率必须是 1.0 至 100.0 之间的有限数值",
            Self::InvalidKneeDb => "膝点宽度必须是 0.0 至 36.0 dB 之间的有限数值",
            Self::InvalidMaxReductionDb => "最大衰减量必须是 0.0 至 60.0 dB 之间的有限数值",
            Self::InvalidAttackMs => "起音时间必须是 0.05 至 500.0 毫秒之间的有限数值",
            Self::InvalidReleaseMs => "释放时间必须是 1.0 至 5000.0 毫秒之间的有限数值",
            Self::InvalidRmsWindowMs => "均方根窗口长度必须是 0.1 至 500.0 毫秒之间的有限数值",
            Self::InvalidStereoLink => "立体声联动权重必须是 0.0 至 1.0 之间的有限数值",
            Self::SidechainLengthMismatch => "左右侧链缓冲长度不一致",
            Self::OutputLengthMismatch => "输出增益缓冲长度与输入侧链长度不一致",
        }
    }
}

impl fmt::Display for DetectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for DetectorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    LinkedMax,
    LinkedRms,
    Independent,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectorConfig {
    pub sample_rate: f32,
    pub center_freq_hz: f32,
    pub q: f32,
    pub envelope_mode: EnvelopeMode,
    pub threshold_db: f32,
    pub ratio: f32,
    pub knee_db: f32,
    pub max_reduction_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub rms_window_ms: f32,
    pub stereo_link_mode: StereoLinkMode,
    pub stereo_link: f32,
    pub bypassed: bool,
}

impl Default for DetectorConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            center_freq_hz: 1_000.0,
            q: 1.414_213_5,
            envelope_mode: EnvelopeMode::Rms,
            threshold_db: -18.0,
            ratio: 4.0,
            knee_db: 6.0,
            max_reduction_db: 18.0,
            attack_ms: 5.0,
            release_ms: 80.0,
            rms_window_ms: 10.0,
            stereo_link_mode: StereoLinkMode::LinkedRms,
            stereo_link: 1.0,
            bypassed: false,
        }
    }
}

impl DetectorConfig {
    pub fn default_vocal_deess(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            center_freq_hz: 6_500.0,
            q: 3.0,
            envelope_mode: EnvelopeMode::Peak,
            threshold_db: -24.0,
            ratio: 6.0,
            knee_db: 4.0,
            max_reduction_db: 12.0,
            attack_ms: 1.0,
            release_ms: 40.0,
            rms_window_ms: 3.0,
            stereo_link_mode: StereoLinkMode::LinkedMax,
            stereo_link: 1.0,
            bypassed: false,
        }
    }

    pub fn default_mud_control(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            center_freq_hz: 280.0,
            q: 1.2,
            envelope_mode: EnvelopeMode::Rms,
            threshold_db: -20.0,
            ratio: 3.0,
            knee_db: 8.0,
            max_reduction_db: 9.0,
            attack_ms: 12.0,
            release_ms: 140.0,
            rms_window_ms: 18.0,
            stereo_link_mode: StereoLinkMode::LinkedRms,
            stereo_link: 0.85,
            bypassed: false,
        }
    }

    pub fn default_master_tamer(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            center_freq_hz: 3_200.0,
            q: 1.8,
            envelope_mode: EnvelopeMode::Rms,
            threshold_db: -16.0,
            ratio: 2.5,
            knee_db: 6.0,
            max_reduction_db: 6.0,
            attack_ms: 8.0,
            release_ms: 110.0,
            rms_window_ms: 12.0,
            stereo_link_mode: StereoLinkMode::LinkedMax,
            stereo_link: 1.0,
            bypassed: false,
        }
    }

    pub fn validate(&self) -> Result<(), DetectorError> {
        if !in_range(self.sample_rate, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(DetectorError::InvalidSampleRate);
        }
        let max_center = self.sample_rate * MAX_CENTER_FREQ_RATIO;
        if !in_range(self.center_freq_hz, MIN_CENTER_FREQ_HZ, max_center) {
            return Err(DetectorError::InvalidCenterFreq);
        }
        if !in_range(self.q, MIN_Q, MAX_Q) {
            return Err(DetectorError::InvalidQ);
        }
        if !in_range(self.threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB) {
            return Err(DetectorError::InvalidThresholdDb);
        }
        if !in_range(self.ratio, MIN_RATIO, MAX_RATIO) {
            return Err(DetectorError::InvalidRatio);
        }
        if !in_range(self.knee_db, MIN_KNEE_DB, MAX_KNEE_DB) {
            return Err(DetectorError::InvalidKneeDb);
        }
        if !in_range(
            self.max_reduction_db,
            MIN_MAX_REDUCTION_DB,
            MAX_MAX_REDUCTION_DB,
        ) {
            return Err(DetectorError::InvalidMaxReductionDb);
        }
        if !in_range(self.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS) {
            return Err(DetectorError::InvalidAttackMs);
        }
        if !in_range(self.release_ms, MIN_RELEASE_MS, MAX_RELEASE_MS) {
            return Err(DetectorError::InvalidReleaseMs);
        }
        if !in_range(self.rms_window_ms, MIN_RMS_WINDOW_MS, MAX_RMS_WINDOW_MS) {
            return Err(DetectorError::InvalidRmsWindowMs);
        }
        if !in_range(self.stereo_link, MIN_STEREO_LINK, MAX_STEREO_LINK) {
            return Err(DetectorError::InvalidStereoLink);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadBandpass {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadBandpass {
    pub fn new(sample_rate: f32, center_freq_hz: f32, q: f32) -> Self {
        let mut filter = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        filter.set_params(sample_rate, center_freq_hz, q);
        filter
    }

    pub fn set_params(&mut self, sample_rate: f32, center_freq_hz: f32, q: f32) {
        let omega = TAU * center_freq_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f32(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        self.b0 = alpha * inv_a0;
        self.b1 = 0.0;
        self.b2 = -alpha * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    pub fn process(&mut self, input: f32) -> f32 {
        let out = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * out + self.z2;
        let next_z2 = self.b2 * input - self.a2 * out;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(out)
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn magnitude_response_at(&self, freq_hz: f32, sample_rate: f32) -> f32 {
        let omega = TAU * freq_hz / sample_rate;
        let (sin_1, cos_1) = sin_cos_f32(omega);
        let (sin_2, cos_2) = sin_cos_f32(2.0 * omega);
        let num_re = self.b0 + self.b1 * cos_1 + self.b2 * cos_2;
        let num_im = -(self.b1 * sin_1 + self.b2 * sin_2);
        let den_re = 1.0 + self.a1 * cos_1 + self.a2 * cos_2;
        let den_im = -(self.a1 * sin_1 + self.a2 * sin_2);
        let num_mag_sq = num_re * num_re + num_im * num_im;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= DENORMAL_THRESHOLD {
            0.0
        } else {
            sqrt_f32(num_mag_sq / den_mag_sq)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectorFrame {
    pub sidechain_level_db: f32,
    pub target_reduction_db: f32,
    pub applied_reduction_db: f32,
    pub gain_linear: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoDetectorFrame {
    pub left: DetectorFrame,
    pub right: DetectorFrame,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectorTelemetry {
    pub processed_frames: u64,
    pub peak_sidechain_db: f32,
    pub max_reduction_db: f32,
    pub non_finite_count: u64,
    pub denormal_flushed_count: u64,
}

impl Default for DetectorTelemetry {
    fn default() -> Self {
        Self {
            processed_frames: 0,
            peak_sidechain_db: FLOOR_DB,
            max_reduction_db: 0.0,
            non_finite_count: 0,
            denormal_flushed_count: 0,
        }
    }
}

impl DetectorTelemetry {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone)]
pub struct DynamicEqBandDetector {
    config: DetectorConfig,
    bp_left: BiquadBandpass,
    bp_right: BiquadBandpass,
    rms_sq_left: f32,
    rms_sq_right: f32,
    env_left: f32,
    env_right: f32,
    gr_db_left: f32,
    gr_db_right: f32,
    attack_coeff: f32,
    release_coeff: f32,
    rms_coeff: f32,
    telemetry: DetectorTelemetry,
}

impl DynamicEqBandDetector {
    pub fn new(config: DetectorConfig) -> Result<Self, DetectorError> {
        config.validate()?;
        let bp_left = BiquadBandpass::new(config.sample_rate, config.center_freq_hz, config.q);
        let bp_right = BiquadBandpass::new(config.sample_rate, config.center_freq_hz, config.q);
        let attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate);
        let release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate);
        let rms_coeff = time_ms_to_coeff(config.rms_window_ms, config.sample_rate);
        Ok(Self {
            config,
            bp_left,
            bp_right,
            rms_sq_left: 0.0,
            rms_sq_right: 0.0,
            env_left: 0.0,
            env_right: 0.0,
            gr_db_left: 0.0,
            gr_db_right: 0.0,
            attack_coeff,
            release_coeff,
            rms_coeff,
            telemetry: DetectorTelemetry::default(),
        })
    }

    pub fn config(&self) -> &DetectorConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: DetectorConfig) -> Result<(), DetectorError> {
        config.validate()?;
        self.bp_left
            .set_params(config.sample_rate, config.center_freq_hz, config.q);
        self.bp_right
            .set_params(config.sample_rate, config.center_freq_hz, config.q);
        self.attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate);
        self.release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate);
        self.rms_coeff = time_ms_to_coeff(config.rms_window_ms, config.sample_rate);
        self.config = config;
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
    }

    pub fn reset(&mut self) {
        self.bp_left.reset();
        self.bp_right.reset();
        self.rms_sq_left = 0.0;
        self.rms_sq_right = 0.0;
        self.env_left = 0.0;
        self.env_right = 0.0;
        self.gr_db_left = 0.0;
        self.gr_db_right = 0.0;
        self.telemetry.reset();
    }

    pub fn compute_target_reduction_db(&self, input_db: f32) -> f32 {
        if !input_db.is_finite() || self.config.ratio <= 1.0 || self.config.max_reduction_db <= 0.0
        {
            return 0.0;
        }
        let threshold = self.config.threshold_db;
        let knee = self.config.knee_db;
        let slope = 1.0 - 1.0 / self.config.ratio;
        let over = input_db - threshold;
        let raw_reduction = if knee <= 0.0 {
            if over > 0.0 { over * slope } else { 0.0 }
        } else {
            let half_knee = 0.5 * knee;
            if over <= -half_knee {
                0.0
            } else if over >= half_knee {
                over * slope
            } else {
                let x = over + half_knee;
                (x * x * slope) / (2.0 * knee)
            }
        };
        clamp_f32(raw_reduction, 0.0, self.config.max_reduction_db)
    }

    pub fn process_mono_sample(&mut self, sample: f32) -> DetectorFrame {
        let clean = self.sanitize_input(sample);
        if self.config.bypassed {
            self.telemetry.processed_frames += 1;
            return DetectorFrame {
                sidechain_level_db: FLOOR_DB,
                target_reduction_db: 0.0,
                applied_reduction_db: 0.0,
                gain_linear: 1.0,
            };
        }
        let filtered = self.bp_left.process(clean);
        let env = self.update_envelope_left(filtered);
        let level_db = linear_to_db(env);
        let target_gr = self.compute_target_reduction_db(level_db);
        let coeff = if target_gr > self.gr_db_left {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.gr_db_left = flush_denormal(target_gr + coeff * (self.gr_db_left - target_gr));
        let applied_gr = clamp_f32(self.gr_db_left, 0.0, self.config.max_reduction_db);
        let gain_linear = db_to_linear(-applied_gr);
        self.telemetry.processed_frames += 1;
        if level_db > self.telemetry.peak_sidechain_db {
            self.telemetry.peak_sidechain_db = level_db;
        }
        if applied_gr > self.telemetry.max_reduction_db {
            self.telemetry.max_reduction_db = applied_gr;
        }
        DetectorFrame {
            sidechain_level_db: level_db,
            target_reduction_db: target_gr,
            applied_reduction_db: applied_gr,
            gain_linear,
        }
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> StereoDetectorFrame {
        let clean_l = self.sanitize_input(left);
        let clean_r = self.sanitize_input(right);
        if self.config.bypassed {
            self.telemetry.processed_frames += 1;
            let frame = DetectorFrame {
                sidechain_level_db: FLOOR_DB,
                target_reduction_db: 0.0,
                applied_reduction_db: 0.0,
                gain_linear: 1.0,
            };
            return StereoDetectorFrame {
                left: frame,
                right: frame,
            };
        }
        let filtered_l = self.bp_left.process(clean_l);
        let filtered_r = self.bp_right.process(clean_r);
        let env_l = self.update_envelope_left(filtered_l);
        let env_r = self.update_envelope_right(filtered_r);
        let (det_l, det_r) = self.link_envelopes(env_l, env_r);
        let db_l = linear_to_db(det_l);
        let db_r = linear_to_db(det_r);
        let target_l = self.compute_target_reduction_db(db_l);
        let target_r = self.compute_target_reduction_db(db_r);
        let coeff_l = if target_l > self.gr_db_left {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let coeff_r = if target_r > self.gr_db_right {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.gr_db_left = flush_denormal(target_l + coeff_l * (self.gr_db_left - target_l));
        self.gr_db_right = flush_denormal(target_r + coeff_r * (self.gr_db_right - target_r));
        let applied_l = clamp_f32(self.gr_db_left, 0.0, self.config.max_reduction_db);
        let applied_r = clamp_f32(self.gr_db_right, 0.0, self.config.max_reduction_db);
        let gain_l = db_to_linear(-applied_l);
        let gain_r = db_to_linear(-applied_r);
        let peak_db = if db_l >= db_r { db_l } else { db_r };
        let peak_gr = if applied_l >= applied_r {
            applied_l
        } else {
            applied_r
        };
        self.telemetry.processed_frames += 1;
        if peak_db > self.telemetry.peak_sidechain_db {
            self.telemetry.peak_sidechain_db = peak_db;
        }
        if peak_gr > self.telemetry.max_reduction_db {
            self.telemetry.max_reduction_db = peak_gr;
        }
        StereoDetectorFrame {
            left: DetectorFrame {
                sidechain_level_db: db_l,
                target_reduction_db: target_l,
                applied_reduction_db: applied_l,
                gain_linear: gain_l,
            },
            right: DetectorFrame {
                sidechain_level_db: db_r,
                target_reduction_db: target_r,
                applied_reduction_db: applied_r,
                gain_linear: gain_r,
            },
        }
    }

    pub fn process_mono_block(
        &mut self,
        sidechain: &[f32],
        out_gain: &mut [f32],
    ) -> Result<(), DetectorError> {
        if out_gain.len() != sidechain.len() {
            return Err(DetectorError::OutputLengthMismatch);
        }
        for (sample, out) in sidechain.iter().zip(out_gain.iter_mut()) {
            let frame = self.process_mono_sample(*sample);
            *out = frame.gain_linear;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        sidechain_left: &[f32],
        sidechain_right: &[f32],
        out_gain_left: &mut [f32],
        out_gain_right: &mut [f32],
    ) -> Result<(), DetectorError> {
        if sidechain_left.len() != sidechain_right.len() {
            return Err(DetectorError::SidechainLengthMismatch);
        }
        if out_gain_left.len() != sidechain_left.len()
            || out_gain_right.len() != sidechain_right.len()
        {
            return Err(DetectorError::OutputLengthMismatch);
        }
        for i in 0..sidechain_left.len() {
            let frame = self.process_stereo_sample(sidechain_left[i], sidechain_right[i]);
            out_gain_left[i] = frame.left.gain_linear;
            out_gain_right[i] = frame.right.gain_linear;
        }
        Ok(())
    }

    pub fn current_reduction_db(&self) -> (f32, f32) {
        (self.gr_db_left, self.gr_db_right)
    }

    pub fn current_envelope_db(&self) -> (f32, f32) {
        (linear_to_db(self.env_left), linear_to_db(self.env_right))
    }

    pub fn bandpass_magnitude_at(&self, freq_hz: f32) -> f32 {
        self.bp_left
            .magnitude_response_at(freq_hz, self.config.sample_rate)
    }

    pub fn telemetry(&self) -> &DetectorTelemetry {
        &self.telemetry
    }

    fn sanitize_input(&mut self, sample: f32) -> f32 {
        if !sample.is_finite() {
            self.telemetry.non_finite_count += 1;
            return 0.0;
        }
        if sample != 0.0 && abs_f32(sample) < DENORMAL_THRESHOLD {
            self.telemetry.denormal_flushed_count += 1;
            return 0.0;
        }
        sample
    }

    fn update_envelope_left(&mut self, filtered: f32) -> f32 {
        match self.config.envelope_mode {
            EnvelopeMode::Peak => {
                let abs_val = abs_f32(filtered);
                let coeff = if abs_val > self.env_left {
                    self.attack_coeff
                } else {
                    self.release_coeff
                };
                self.env_left = flush_denormal(abs_val + coeff * (self.env_left - abs_val));
                self.env_left
            }
            EnvelopeMode::Rms => {
                let sq = filtered * filtered;
                self.rms_sq_left = flush_denormal(sq + self.rms_coeff * (self.rms_sq_left - sq));
                let rms = sqrt_f32(if self.rms_sq_left > 0.0 {
                    self.rms_sq_left
                } else {
                    0.0
                });
                self.env_left = flush_denormal(rms);
                self.env_left
            }
        }
    }

    fn update_envelope_right(&mut self, filtered: f32) -> f32 {
        match self.config.envelope_mode {
            EnvelopeMode::Peak => {
                let abs_val = abs_f32(filtered);
                let coeff = if abs_val > self.env_right {
                    self.attack_coeff
                } else {
                    self.release_coeff
                };
                self.env_right = flush_denormal(abs_val + coeff * (self.env_right - abs_val));
                self.env_right
            }
            EnvelopeMode::Rms => {
                let sq = filtered * filtered;
                self.rms_sq_right = flush_denormal(sq + self.rms_coeff * (self.rms_sq_right - sq));
                let rms = sqrt_f32(if self.rms_sq_right > 0.0 {
                    self.rms_sq_right
                } else {
                    0.0
                });
                self.env_right = flush_denormal(rms);
                self.env_right
            }
        }
    }

    fn link_envelopes(&self, env_l: f32, env_r: f32) -> (f32, f32) {
        let link = self.config.stereo_link;
        match self.config.stereo_link_mode {
            StereoLinkMode::Independent => (env_l, env_r),
            StereoLinkMode::LinkedMax => {
                let linked = if env_l >= env_r { env_l } else { env_r };
                (
                    env_l + link * (linked - env_l),
                    env_r + link * (linked - env_r),
                )
            }
            StereoLinkMode::LinkedRms => {
                let linked = sqrt_f32(0.5 * (env_l * env_l + env_r * env_r));
                (
                    env_l + link * (linked - env_l),
                    env_r + link * (linked - env_r),
                )
            }
        }
    }
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    pow10_f32(db * 0.05)
}

pub fn linear_to_db(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= FLOOR_LINEAR {
        return FLOOR_DB;
    }
    20.0 * log10_f32(linear)
}

fn in_range(val: f32, min_val: f32, max_val: f32) -> bool {
    val.is_finite() && val >= min_val && val <= max_val
}

fn clamp_f32(val: f32, min_val: f32, max_val: f32) -> f32 {
    if val < min_val {
        min_val
    } else if val > max_val {
        max_val
    } else {
        val
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn time_ms_to_coeff(time_ms: f32, sample_rate: f32) -> f32 {
    let time_sec = time_ms * 0.001;
    let exponent = -1.0 / (time_sec * sample_rate);
    clamp_f32(exp_f32(exponent), 0.0, 0.999_999)
}

fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    guess = 0.5 * (guess + x / guess);
    guess = 0.5 * (guess + x / guess);
    guess = 0.5 * (guess + x / guess);
    guess = 0.5 * (guess + x / guess);
    guess
}

fn exp_f32(x: f32) -> f32 {
    if x < -87.0 {
        return 0.0;
    }
    if x > 88.0 {
        return f32::MAX;
    }
    let k_f = (x * INV_LN2 + if x >= 0.0 { 0.5 } else { -0.5 }) as i32;
    let k = k_f as f32;
    let mut r = x - k * LN2;
    if r > HALF_LN2 {
        r -= LN2;
        return exp_f32_poly(r) * pow2_i32(k_f + 1);
    }
    if r < -HALF_LN2 {
        r += LN2;
        return exp_f32_poly(r) * pow2_i32(k_f - 1);
    }
    exp_f32_poly(r) * pow2_i32(k_f)
}

fn exp_f32_poly(r: f32) -> f32 {
    let mut term = 1.0;
    let mut sum = 1.0;
    term *= r;
    sum += term;
    term *= r * 0.5;
    sum += term;
    term *= r * (1.0 / 3.0);
    sum += term;
    term *= r * 0.25;
    sum += term;
    term *= r * 0.2;
    sum += term;
    term *= r * (1.0 / 6.0);
    sum += term;
    term *= r * (1.0 / 7.0);
    sum += term;
    sum
}

fn pow2_i32(exp: i32) -> f32 {
    let clamped = if exp < -126 {
        -126
    } else if exp > 127 {
        127
    } else {
        exp
    };
    let bits = ((clamped + 127) as u32) << 23;
    f32::from_bits(bits)
}

fn ln_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return -87.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 23) as i32) - 127;
    let mant_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let mut m = f32::from_bits(mant_bits);
    let mut k = exp;
    if m > 1.0 / INV_SQRT2 {
        m *= 0.5;
        k += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut u_pow = u;
    let mut sum = u_pow;
    u_pow *= u2;
    sum += u_pow * (1.0 / 3.0);
    u_pow *= u2;
    sum += u_pow * 0.2;
    u_pow *= u2;
    sum += u_pow * (1.0 / 7.0);
    u_pow *= u2;
    sum += u_pow * (1.0 / 9.0);
    u_pow *= u2;
    sum += u_pow * (1.0 / 11.0);
    2.0 * sum + (k as f32) * LN2
}

fn log10_f32(x: f32) -> f32 {
    ln_f32(x) * INV_LN10
}

fn pow10_f32(x: f32) -> f32 {
    exp_f32(x * LN10)
}

fn sin_cos_f32(angle: f32) -> (f32, f32) {
    let mut x = angle;
    let turns = (x / TAU + if x >= 0.0 { 0.5 } else { -0.5 }) as i32;
    x -= (turns as f32) * TAU;
    let mut sign_cos = 1.0;
    if x > 0.5 * PI {
        x = PI - x;
        sign_cos = -1.0;
    } else if x < -0.5 * PI {
        x = -PI - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let sin_val = x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5_040.0))));
    let cos_val = sign_cos * (1.0 - x2 * (0.5 - x2 * (1.0 / 24.0 - x2 * (1.0 / 720.0))));
    (sin_val, cos_val)
}

#[cfg(test)]
mod tests;
