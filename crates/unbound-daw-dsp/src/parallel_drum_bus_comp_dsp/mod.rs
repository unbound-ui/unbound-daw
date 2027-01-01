use core::f64::consts::PI;
use core::fmt;

const DENORMAL_FLOOR: f64 = 1.0e-24;
const MIN_DB: f64 = -120.0;
const EPS: f64 = 1.0e-12;
const LOG10_LN10: f64 = core::f64::consts::LN_10;
const LOG2_LN2: f64 = core::f64::consts::LN_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumBusCompError {
    InvalidSampleRate,
    InvalidSidechainFreq,
    InvalidThreshold,
    InvalidRatio,
    InvalidKnee,
    InvalidAttack,
    InvalidRelease,
    InvalidRmsWindow,
    InvalidHybridMix,
    InvalidStereoLink,
    InvalidDryWetMix,
    InvalidMakeupGain,
    InvalidCeiling,
    InvalidSmoothTime,
    BufferLengthMismatch,
}

impl DrumBusCompError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidSidechainFreq => "侧链高通截止频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidThreshold => "压缩阈值必须为有限值且处于 -60 dB 至 0 dB 之间",
            Self::InvalidRatio => "压缩比必须为有限值且处于 1.0 至 40.0 之间",
            Self::InvalidKnee => "软拐点宽度必须为有限值且处于 0 dB 至 24 dB 之间",
            Self::InvalidAttack => "启动时间必须为有限值且处于 0.05 ms 至 200 ms 之间",
            Self::InvalidRelease => "释放时间必须为有限值且处于 5 ms 至 2000 ms 之间",
            Self::InvalidRmsWindow => "均方根检测窗口必须为有限值且处于 0.5 ms 至 100 ms 之间",
            Self::InvalidHybridMix => "均方根与峰值混合权重必须处于 0.0 至 1.0 之间",
            Self::InvalidStereoLink => "立体声联动比例必须处于 0.0 至 1.0 之间",
            Self::InvalidDryWetMix => "干湿并联混合比例必须处于 0.0 至 1.0 之间",
            Self::InvalidMakeupGain => "输出增益补偿必须为有限值且处于 -24 dB 至 24 dB 之间",
            Self::InvalidCeiling => "软削波输出上限必须为有限值且处于 -12 dB 至 0 dB 之间",
            Self::InvalidSmoothTime => "参数平滑时间必须为有限值且处于 0 ms 至 200 ms 之间",
            Self::BufferLengthMismatch => "左右声道输入与输出缓冲区长度必须完全一致",
        }
    }
}

impl fmt::Display for DrumBusCompError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl core::error::Error for DrumBusCompError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumBusCompConfig {
    pub sample_rate: f64,
    pub sidechain_hpf_hz: f64,
    pub sidechain_hpf_enabled: bool,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub rms_window_ms: f64,
    pub hybrid_peak_weight: f64,
    pub detector_mode: DetectorMode,
    pub stereo_link: f64,
    pub dry_wet_mix: f64,
    pub makeup_gain_db: f64,
    pub soft_clip_enabled: bool,
    pub ceiling_db: f64,
    pub smooth_ms: f64,
    pub bypass: bool,
}

impl Default for DrumBusCompConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            sidechain_hpf_hz: 90.0,
            sidechain_hpf_enabled: true,
            threshold_db: -18.0,
            ratio: 6.0,
            knee_db: 6.0,
            attack_ms: 1.5,
            release_ms: 120.0,
            rms_window_ms: 10.0,
            hybrid_peak_weight: 0.45,
            detector_mode: DetectorMode::Hybrid,
            stereo_link: 0.85,
            dry_wet_mix: 0.35,
            makeup_gain_db: 6.0,
            soft_clip_enabled: true,
            ceiling_db: -0.3,
            smooth_ms: 5.0,
            bypass: false,
        }
    }
}

impl DrumBusCompConfig {
    pub fn preset_punchy(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            sidechain_hpf_hz: 110.0,
            sidechain_hpf_enabled: true,
            threshold_db: -16.0,
            ratio: 4.0,
            knee_db: 4.0,
            attack_ms: 3.0,
            release_ms: 95.0,
            rms_window_ms: 8.0,
            hybrid_peak_weight: 0.6,
            detector_mode: DetectorMode::Hybrid,
            stereo_link: 0.8,
            dry_wet_mix: 0.4,
            makeup_gain_db: 4.5,
            soft_clip_enabled: true,
            ceiling_db: -0.5,
            smooth_ms: 5.0,
            bypass: false,
        }
    }

    pub fn preset_smash(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            sidechain_hpf_hz: 140.0,
            sidechain_hpf_enabled: true,
            threshold_db: -28.0,
            ratio: 12.0,
            knee_db: 8.0,
            attack_ms: 0.8,
            release_ms: 180.0,
            rms_window_ms: 15.0,
            hybrid_peak_weight: 0.35,
            detector_mode: DetectorMode::Hybrid,
            stereo_link: 1.0,
            dry_wet_mix: 0.3,
            makeup_gain_db: 12.0,
            soft_clip_enabled: true,
            ceiling_db: -0.2,
            smooth_ms: 6.0,
            bypass: false,
        }
    }

    pub fn preset_glue(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            sidechain_hpf_hz: 80.0,
            sidechain_hpf_enabled: true,
            threshold_db: -12.0,
            ratio: 2.5,
            knee_db: 10.0,
            attack_ms: 10.0,
            release_ms: 160.0,
            rms_window_ms: 20.0,
            hybrid_peak_weight: 0.2,
            detector_mode: DetectorMode::Rms,
            stereo_link: 0.9,
            dry_wet_mix: 0.5,
            makeup_gain_db: 2.5,
            soft_clip_enabled: false,
            ceiling_db: 0.0,
            smooth_ms: 8.0,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), DrumBusCompError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < 8_000.0
            || self.sample_rate > 384_000.0
        {
            return Err(DrumBusCompError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate * 0.45;
        if !self.sidechain_hpf_hz.is_finite()
            || self.sidechain_hpf_hz < 10.0
            || self.sidechain_hpf_hz >= nyquist
        {
            return Err(DrumBusCompError::InvalidSidechainFreq);
        }
        if !self.threshold_db.is_finite() || self.threshold_db < -60.0 || self.threshold_db > 0.0 {
            return Err(DrumBusCompError::InvalidThreshold);
        }
        if !self.ratio.is_finite() || self.ratio < 1.0 || self.ratio > 40.0 {
            return Err(DrumBusCompError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < 0.0 || self.knee_db > 24.0 {
            return Err(DrumBusCompError::InvalidKnee);
        }
        if !self.attack_ms.is_finite() || self.attack_ms < 0.05 || self.attack_ms > 200.0 {
            return Err(DrumBusCompError::InvalidAttack);
        }
        if !self.release_ms.is_finite() || self.release_ms < 5.0 || self.release_ms > 2_000.0 {
            return Err(DrumBusCompError::InvalidRelease);
        }
        if !self.rms_window_ms.is_finite() || self.rms_window_ms < 0.5 || self.rms_window_ms > 100.0
        {
            return Err(DrumBusCompError::InvalidRmsWindow);
        }
        if !self.hybrid_peak_weight.is_finite()
            || self.hybrid_peak_weight < 0.0
            || self.hybrid_peak_weight > 1.0
        {
            return Err(DrumBusCompError::InvalidHybridMix);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(DrumBusCompError::InvalidStereoLink);
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(DrumBusCompError::InvalidDryWetMix);
        }
        if !self.makeup_gain_db.is_finite()
            || self.makeup_gain_db < -24.0
            || self.makeup_gain_db > 24.0
        {
            return Err(DrumBusCompError::InvalidMakeupGain);
        }
        if !self.ceiling_db.is_finite() || self.ceiling_db < -12.0 || self.ceiling_db > 0.0 {
            return Err(DrumBusCompError::InvalidCeiling);
        }
        if !self.smooth_ms.is_finite() || self.smooth_ms < 0.0 || self.smooth_ms > 200.0 {
            return Err(DrumBusCompError::InvalidSmoothTime);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumBusTelemetry {
    pub gain_reduction_left_db: f64,
    pub gain_reduction_right_db: f64,
    pub detector_left_db: f64,
    pub detector_right_db: f64,
    pub output_peak_db: f64,
    pub sanitized_samples: u64,
}

impl Default for DrumBusTelemetry {
    fn default() -> Self {
        Self {
            gain_reduction_left_db: 0.0,
            gain_reduction_right_db: 0.0,
            detector_left_db: MIN_DB,
            detector_right_db: MIN_DB,
            output_peak_db: MIN_DB,
            sanitized_samples: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadHpf {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadHpf {
    fn new() -> Self {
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

    fn set_freq(&mut self, sample_rate: f64, cutoff_hz: f64) {
        let clamped_hz = cutoff_hz.clamp(10.0, sample_rate * 0.45);
        let omega = 2.0 * PI * clamped_hz / sample_rate;
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        let q = core::f64::consts::FRAC_1_SQRT_2;
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);

        self.b0 = ((1.0 + cos_w) * 0.5) * inv_a0;
        self.b1 = -(1.0 + cos_w) * inv_a0;
        self.b2 = ((1.0 + cos_w) * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        flush_denormal(y)
    }
}

#[derive(Debug, Clone)]
pub struct ParallelDrumBusComp {
    config: DrumBusCompConfig,
    sc_hpf_l: BiquadHpf,
    sc_hpf_r: BiquadHpf,
    rms_sq_l: f64,
    rms_sq_r: f64,
    env_db_l: f64,
    env_db_r: f64,
    rms_coeff: f64,
    attack_coeff: f64,
    release_coeff: f64,
    smooth_coeff: f64,
    current_mix: f64,
    target_mix: f64,
    current_makeup_lin: f64,
    target_makeup_lin: f64,
    ceiling_lin: f64,
    last_gr_l: f64,
    last_gr_r: f64,
    last_det_l: f64,
    last_det_r: f64,
    last_out_peak: f64,
    sanitized_count: u64,
}

impl ParallelDrumBusComp {
    pub fn new(config: DrumBusCompConfig) -> Result<Self, DrumBusCompError> {
        config.validate()?;
        let mut proc = Self {
            config,
            sc_hpf_l: BiquadHpf::new(),
            sc_hpf_r: BiquadHpf::new(),
            rms_sq_l: 0.0,
            rms_sq_r: 0.0,
            env_db_l: 0.0,
            env_db_r: 0.0,
            rms_coeff: 0.0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            smooth_coeff: 0.0,
            current_mix: config.dry_wet_mix,
            target_mix: config.dry_wet_mix,
            current_makeup_lin: db_to_lin(config.makeup_gain_db),
            target_makeup_lin: db_to_lin(config.makeup_gain_db),
            ceiling_lin: db_to_lin(config.ceiling_db),
            last_gr_l: 0.0,
            last_gr_r: 0.0,
            last_det_l: MIN_DB,
            last_det_r: MIN_DB,
            last_out_peak: MIN_DB,
            sanitized_count: 0,
        };
        proc.recompute_coeffs();
        Ok(proc)
    }

    pub fn config(&self) -> DrumBusCompConfig {
        self.config
    }

    pub fn set_config(&mut self, config: DrumBusCompConfig) -> Result<(), DrumBusCompError> {
        config.validate()?;
        self.config = config;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn set_dry_wet_mix(&mut self, mix: f64) -> Result<(), DrumBusCompError> {
        if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
            return Err(DrumBusCompError::InvalidDryWetMix);
        }
        self.config.dry_wet_mix = mix;
        self.target_mix = mix;
        Ok(())
    }

    pub fn set_makeup_gain_db(&mut self, gain_db: f64) -> Result<(), DrumBusCompError> {
        if !gain_db.is_finite() || !(-24.0..=24.0).contains(&gain_db) {
            return Err(DrumBusCompError::InvalidMakeupGain);
        }
        self.config.makeup_gain_db = gain_db;
        self.target_makeup_lin = db_to_lin(gain_db);
        Ok(())
    }

    pub fn set_release_ms(&mut self, release_ms: f64) -> Result<(), DrumBusCompError> {
        if !release_ms.is_finite() || !(5.0..=2_000.0).contains(&release_ms) {
            return Err(DrumBusCompError::InvalidRelease);
        }
        self.config.release_ms = release_ms;
        self.release_coeff = time_coeff(release_ms, self.config.sample_rate);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.sc_hpf_l.reset();
        self.sc_hpf_r.reset();
        self.rms_sq_l = 0.0;
        self.rms_sq_r = 0.0;
        self.env_db_l = 0.0;
        self.env_db_r = 0.0;
        self.current_mix = self.target_mix;
        self.current_makeup_lin = self.target_makeup_lin;
        self.last_gr_l = 0.0;
        self.last_gr_r = 0.0;
        self.last_det_l = MIN_DB;
        self.last_det_r = MIN_DB;
        self.last_out_peak = MIN_DB;
        self.sanitized_count = 0;
    }

    pub fn telemetry(&self) -> DrumBusTelemetry {
        DrumBusTelemetry {
            gain_reduction_left_db: self.last_gr_l,
            gain_reduction_right_db: self.last_gr_r,
            detector_left_db: self.last_det_l,
            detector_right_db: self.last_det_r,
            output_peak_db: self.last_out_peak,
            sanitized_samples: self.sanitized_count,
        }
    }

    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dry_l = self.sanitize(left);
        let dry_r = self.sanitize(right);

        if self.config.bypass {
            let peak = abs_max(dry_l, dry_r);
            self.last_gr_l = 0.0;
            self.last_gr_r = 0.0;
            self.last_det_l = lin_to_db(peak);
            self.last_det_r = lin_to_db(peak);
            self.last_out_peak = lin_to_db(peak);
            return (dry_l, dry_r);
        }

        let sc_l = if self.config.sidechain_hpf_enabled {
            self.sc_hpf_l.process(dry_l)
        } else {
            dry_l
        };
        let sc_r = if self.config.sidechain_hpf_enabled {
            self.sc_hpf_r.process(dry_r)
        } else {
            dry_r
        };

        let peak_l = sc_l.abs();
        let peak_r = sc_r.abs();

        self.rms_sq_l =
            flush_denormal(self.rms_coeff * self.rms_sq_l + (1.0 - self.rms_coeff) * sc_l * sc_l);
        self.rms_sq_r =
            flush_denormal(self.rms_coeff * self.rms_sq_r + (1.0 - self.rms_coeff) * sc_r * sc_r);

        let rms_l = sqrt_f64(self.rms_sq_l);
        let rms_r = sqrt_f64(self.rms_sq_r);

        let raw_det_l = match self.config.detector_mode {
            DetectorMode::Peak => peak_l,
            DetectorMode::Rms => rms_l,
            DetectorMode::Hybrid => {
                let w = self.config.hybrid_peak_weight;
                w * peak_l + (1.0 - w) * rms_l
            }
        };
        let raw_det_r = match self.config.detector_mode {
            DetectorMode::Peak => peak_r,
            DetectorMode::Rms => rms_r,
            DetectorMode::Hybrid => {
                let w = self.config.hybrid_peak_weight;
                w * peak_r + (1.0 - w) * rms_r
            }
        };

        let linked_max = raw_det_l.max(raw_det_r);
        let det_l =
            self.config.stereo_link * linked_max + (1.0 - self.config.stereo_link) * raw_det_l;
        let det_r =
            self.config.stereo_link * linked_max + (1.0 - self.config.stereo_link) * raw_det_r;

        let det_db_l = lin_to_db(det_l);
        let det_db_r = lin_to_db(det_r);

        let target_gr_l = compute_gain_reduction_db(
            det_db_l,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_db,
        );
        let target_gr_r = compute_gain_reduction_db(
            det_db_r,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_db,
        );

        let coeff_l = if target_gr_l < self.env_db_l {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let coeff_r = if target_gr_r < self.env_db_r {
            self.attack_coeff
        } else {
            self.release_coeff
        };

        self.env_db_l = flush_denormal(coeff_l * self.env_db_l + (1.0 - coeff_l) * target_gr_l);
        self.env_db_r = flush_denormal(coeff_r * self.env_db_r + (1.0 - coeff_r) * target_gr_r);

        self.current_mix += (self.target_mix - self.current_mix) * self.smooth_coeff;
        self.current_makeup_lin +=
            (self.target_makeup_lin - self.current_makeup_lin) * self.smooth_coeff;

        let gain_l = db_to_lin(self.env_db_l) * self.current_makeup_lin;
        let gain_r = db_to_lin(self.env_db_r) * self.current_makeup_lin;

        let wet_l = dry_l * gain_l;
        let wet_r = dry_r * gain_r;

        let mix = self.current_mix.clamp(0.0, 1.0);
        let mut out_l = (1.0 - mix) * dry_l + mix * wet_l;
        let mut out_r = (1.0 - mix) * dry_r + mix * wet_r;

        if self.config.soft_clip_enabled {
            out_l = soft_clip(out_l, self.ceiling_lin);
            out_r = soft_clip(out_r, self.ceiling_lin);
        }

        out_l = flush_denormal(self.sanitize(out_l));
        out_r = flush_denormal(self.sanitize(out_r));

        self.last_gr_l = self.env_db_l;
        self.last_gr_r = self.env_db_r;
        self.last_det_l = det_db_l;
        self.last_det_r = det_db_r;
        self.last_out_peak = lin_to_db(abs_max(out_l, out_r));

        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), DrumBusCompError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(DrumBusCompError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (l, r) = self.process_sample(in_left[i] as f64, in_right[i] as f64);
            out_left[i] = l as f32;
            out_right[i] = r as f32;
        }
        Ok(())
    }

    fn recompute_coeffs(&mut self) {
        self.sc_hpf_l
            .set_freq(self.config.sample_rate, self.config.sidechain_hpf_hz);
        self.sc_hpf_r
            .set_freq(self.config.sample_rate, self.config.sidechain_hpf_hz);
        self.rms_coeff = time_coeff(self.config.rms_window_ms, self.config.sample_rate);
        self.attack_coeff = time_coeff(self.config.attack_ms, self.config.sample_rate);
        self.release_coeff = time_coeff(self.config.release_ms, self.config.sample_rate);
        self.smooth_coeff = if self.config.smooth_ms <= EPS {
            1.0
        } else {
            1.0 - time_coeff(self.config.smooth_ms, self.config.sample_rate)
        };
        self.target_mix = self.config.dry_wet_mix;
        self.target_makeup_lin = db_to_lin(self.config.makeup_gain_db);
        self.ceiling_lin = db_to_lin(self.config.ceiling_db);
    }

    fn sanitize(&mut self, value: f64) -> f64 {
        if !value.is_finite() {
            self.sanitized_count = self.sanitized_count.saturating_add(1);
            return 0.0;
        }
        let flushed = flush_denormal(value);
        if flushed == 0.0 && value != 0.0 {
            self.sanitized_count = self.sanitized_count.saturating_add(1);
        }
        flushed
    }
}

fn flush_denormal(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

fn abs_max(a: f64, b: f64) -> f64 {
    a.abs().max(b.abs())
}

fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        (x + 0.5) as i64 as f64
    } else {
        (x - 0.5) as i64 as f64
    }
}

fn time_coeff(ms: f64, sample_rate: f64) -> f64 {
    let samples = (ms * 0.001 * sample_rate).max(1.0);
    exp_f64(-1.0 / samples)
}

fn compute_gain_reduction_db(input_db: f64, threshold_db: f64, ratio: f64, knee_db: f64) -> f64 {
    let slope = 1.0 - 1.0 / ratio;
    if knee_db <= EPS {
        if input_db <= threshold_db {
            0.0
        } else {
            -slope * (input_db - threshold_db)
        }
    } else {
        let half_knee = knee_db * 0.5;
        let diff = input_db - threshold_db;
        if diff <= -half_knee {
            0.0
        } else if diff >= half_knee {
            -slope * diff
        } else {
            let x = diff + half_knee;
            -slope * (x * x) / (2.0 * knee_db)
        }
    }
}

fn soft_clip(x: f64, ceiling: f64) -> f64 {
    let c = ceiling.max(EPS);
    let norm = x / c;
    let clipped = tanh_f64(norm);
    clipped * c
}

fn db_to_lin(db: f64) -> f64 {
    if db <= MIN_DB {
        0.0
    } else {
        exp_f64(db * (LOG10_LN10 / 20.0))
    }
}

fn lin_to_db(lin: f64) -> f64 {
    let v = lin.abs();
    if v <= 1.0e-6 {
        MIN_DB
    } else {
        (20.0 * ln_f64(v) / LOG10_LN10).max(MIN_DB)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = if x > 1.0 { x } else { 1.0 };
    let bits = x.to_bits();
    let half_bits = ((bits >> 1) + 0x1ff8_0000_0000_0000) & 0x7fff_ffff_ffff_ffff;
    let init = f64::from_bits(half_bits);
    if init.is_finite() && init > 0.0 {
        g = init;
    }
    for _ in 0..6 {
        g = 0.5 * (g + x / g);
    }
    g
}

fn exp_f64(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::MAX;
    }
    let k_f = round_f64(x / LOG2_LN2);
    let k = k_f as i64;
    let r = x - k_f * LOG2_LN2;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * (0.5
            + r * (1.0 / 6.0
                + r * (1.0 / 24.0
                    + r * (1.0 / 120.0
                        + r * (1.0 / 720.0 + r * (1.0 / 5040.0 + r * (1.0 / 40320.0)))))));
    ldexp_f64(poly, k)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return MIN_DB;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let exp = raw_exp - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let m = f64::from_bits(mant_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    for n in 1..12 {
        term *= y2;
        sum += term / ((2 * n + 1) as f64);
    }
    2.0 * sum + (exp as f64) * LOG2_LN2
}

fn ldexp_f64(x: f64, exp: i64) -> f64 {
    let clamped = exp.clamp(-1022, 1023);
    let scale = f64::from_bits(((clamped + 1023) as u64) << 52);
    x * scale
}

fn sin_f64(x: f64) -> f64 {
    let tau = 2.0 * PI;
    let mut r = x - round_f64(x / tau) * tau;
    if r > PI * 0.5 {
        r = PI - r;
    } else if r < -PI * 0.5 {
        r = -PI - r;
    }
    let r2 = r * r;
    r * (1.0
        - r2 * (1.0 / 6.0
            - r2 * (1.0 / 120.0
                - r2 * (1.0 / 5040.0 - r2 * (1.0 / 362880.0 - r2 * (1.0 / 39916800.0))))))
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + PI * 0.5)
}

fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}
