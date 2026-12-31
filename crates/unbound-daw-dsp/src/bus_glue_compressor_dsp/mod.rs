use core::f32::consts::PI;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_THRESHOLD_DB: f32 = -40.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 20.0;
const MIN_ATTACK_MS: f32 = 0.1;
const MAX_ATTACK_MS: f32 = 100.0;
const MIN_RELEASE_MS: f32 = 10.0;
const MAX_RELEASE_MS: f32 = 2_000.0;
const MIN_KNEE_WIDTH_DB: f32 = 0.5;
const MAX_KNEE_WIDTH_DB: f32 = 24.0;
const MIN_MAKEUP_DB: f32 = -12.0;
const MAX_MAKEUP_DB: f32 = 24.0;
const MIN_SIDECHAIN_HPF_HZ: f32 = 20.0;
const MAX_SIDECHAIN_HPF_HZ: f32 = 500.0;
const DENORMAL_FLOOR: f32 = 1.0e-20;
const MIN_LINEAR_LEVEL: f32 = 1.0e-12;
const MAX_ABS_SAMPLE: f32 = 16.0;
const AUTO_SLOW_ATTACK_MS: f32 = 50.0;
const AUTO_FAST_RELEASE_MS: f32 = 100.0;
const AUTO_SLOW_RELEASE_MS: f32 = 1_200.0;
const AUTO_STAGE_THRESHOLD_DB: f32 = 12.0;
const AUTO_MAKEUP_REFERENCE_DB: f32 = -18.0;
const MAX_AUTO_MAKEUP_DB: f32 = 24.0;
const MAX_GAIN_REDUCTION_DB: f32 = -60.0;
const DEFAULT_SIDECHAIN_HPF_HZ: f32 = 90.0;
const BUTTERWORTH_Q: f32 = 0.707_106_77;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusGlueError {
    InvalidSampleRate,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidKneeWidthDb,
    InvalidMakeupGainDb,
    InvalidSidechainHpfHz,
    InvalidDryWet,
    InvalidStereoLink,
    ChannelLengthMismatch,
    OddInterleavedLength,
}

impl BusGlueError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是有限数值且位于 8000 Hz 至 384000 Hz 范围内",
            Self::InvalidThresholdDb => "压缩阈值必须是有限数值且位于 -40 dB 至 0 dB 范围内",
            Self::InvalidRatio => "压缩比率必须是有限数值且位于 1.0 至 20.0 范围内",
            Self::InvalidAttackMs => "起音时间必须是有限数值且位于 0.1 ms 至 100.0 ms 范围内",
            Self::InvalidReleaseMs => "释放时间必须是有限数值且位于 10.0 ms 至 2000.0 ms 范围内",
            Self::InvalidKneeWidthDb => "软拐点宽度必须是有限数值且位于 0.5 dB 至 24.0 dB 范围内",
            Self::InvalidMakeupGainDb => "补偿增益必须是有限数值且位于 -12.0 dB 至 24.0 dB 范围内",
            Self::InvalidSidechainHpfHz => {
                "侧链高通截止频率必须是有限数值且位于 20.0 Hz 至 500.0 Hz 范围内"
            }
            Self::InvalidDryWet => "干湿混合比例必须是有限数值且位于 0.0 至 1.0 范围内",
            Self::InvalidStereoLink => "立体声联动系数必须是有限数值且位于 0.0 至 1.0 范围内",
            Self::ChannelLengthMismatch => "输入与侧链声道缓冲长度必须一致",
            Self::OddInterleavedLength => "交错立体声缓冲长度必须为偶数",
        }
    }
}

impl fmt::Display for BusGlueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl std::error::Error for BusGlueError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReleaseMode {
    FixedMs(f32),
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KneeMode {
    Hard,
    Soft { width_db: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MakeupGainMode {
    ManualDb(f32),
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BusGlueConfig {
    pub sample_rate_hz: f32,
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_mode: ReleaseMode,
    pub knee_mode: KneeMode,
    pub makeup_mode: MakeupGainMode,
    pub sidechain_hpf_enabled: bool,
    pub sidechain_hpf_hz: f32,
    pub dry_wet: f32,
    pub stereo_link: f32,
    pub bypass: bool,
}

impl Default for BusGlueConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            threshold_db: -12.0,
            ratio: 4.0,
            attack_ms: 10.0,
            release_mode: ReleaseMode::Auto,
            knee_mode: KneeMode::Soft { width_db: 6.0 },
            makeup_mode: MakeupGainMode::Auto,
            sidechain_hpf_enabled: true,
            sidechain_hpf_hz: DEFAULT_SIDECHAIN_HPF_HZ,
            dry_wet: 1.0,
            stereo_link: 1.0,
            bypass: false,
        }
    }
}

impl BusGlueConfig {
    pub fn validate(&self) -> Result<(), BusGlueError> {
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(BusGlueError::InvalidSampleRate);
        }
        if !self.threshold_db.is_finite()
            || !(MIN_THRESHOLD_DB..=MAX_THRESHOLD_DB).contains(&self.threshold_db)
        {
            return Err(BusGlueError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || !(MIN_RATIO..=MAX_RATIO).contains(&self.ratio) {
            return Err(BusGlueError::InvalidRatio);
        }
        if !self.attack_ms.is_finite() || !(MIN_ATTACK_MS..=MAX_ATTACK_MS).contains(&self.attack_ms)
        {
            return Err(BusGlueError::InvalidAttackMs);
        }
        if let ReleaseMode::FixedMs(release_ms) = self.release_mode
            && (!release_ms.is_finite() || !(MIN_RELEASE_MS..=MAX_RELEASE_MS).contains(&release_ms))
        {
            return Err(BusGlueError::InvalidReleaseMs);
        }
        if let KneeMode::Soft { width_db } = self.knee_mode
            && (!width_db.is_finite()
                || !(MIN_KNEE_WIDTH_DB..=MAX_KNEE_WIDTH_DB).contains(&width_db))
        {
            return Err(BusGlueError::InvalidKneeWidthDb);
        }
        if let MakeupGainMode::ManualDb(makeup_db) = self.makeup_mode
            && (!makeup_db.is_finite() || !(MIN_MAKEUP_DB..=MAX_MAKEUP_DB).contains(&makeup_db))
        {
            return Err(BusGlueError::InvalidMakeupGainDb);
        }
        if !self.sidechain_hpf_hz.is_finite()
            || !(MIN_SIDECHAIN_HPF_HZ..=MAX_SIDECHAIN_HPF_HZ).contains(&self.sidechain_hpf_hz)
        {
            return Err(BusGlueError::InvalidSidechainHpfHz);
        }
        if !self.dry_wet.is_finite() || !(0.0..=1.0).contains(&self.dry_wet) {
            return Err(BusGlueError::InvalidDryWet);
        }
        if !self.stereo_link.is_finite() || !(0.0..=1.0).contains(&self.stereo_link) {
            return Err(BusGlueError::InvalidStereoLink);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BusGlueBlockMetrics {
    pub frames_processed: usize,
    pub max_gain_reduction_db: f32,
    pub final_gain_reduction_db: f32,
    pub applied_makeup_db: f32,
    pub input_peak_lin: f32,
    pub output_peak_lin: f32,
    pub effective_release_ms: f32,
    pub sanitized_sample_count: u64,
}

#[derive(Debug, Clone, Copy)]
struct BiquadHighPass {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadHighPass {
    const fn identity() -> Self {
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

    fn update_coefficients(&mut self, sample_rate_hz: f32, cutoff_hz: f32) {
        let max_cutoff = (sample_rate_hz * 0.45).max(MIN_SIDECHAIN_HPF_HZ);
        let clamped_hz = cutoff_hz.clamp(MIN_SIDECHAIN_HPF_HZ, max_cutoff);
        let omega = 2.0 * PI * clamped_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let norm = 1.0 / (1.0 + alpha);

        self.b0 = ((1.0 + cos_w) * 0.5) * norm;
        self.b1 = (-(1.0 + cos_w)) * norm;
        self.b2 = ((1.0 + cos_w) * 0.5) * norm;
        self.a1 = (-2.0 * cos_w) * norm;
        self.a2 = (1.0 - alpha) * norm;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        let next_z1 = self.b1 * x - self.a1 * y + self.z2;
        let next_z2 = self.b2 * x - self.a2 * y;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        if y.is_finite() {
            flush_denormal(y)
        } else {
            self.reset();
            0.0
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeDetector {
    fast_gr_db: f32,
    slow_gr_db: f32,
    current_gr_db: f32,
    effective_release_ms: f32,
}

impl EnvelopeDetector {
    const fn new() -> Self {
        Self {
            fast_gr_db: 0.0,
            slow_gr_db: 0.0,
            current_gr_db: 0.0,
            effective_release_ms: AUTO_FAST_RELEASE_MS,
        }
    }

    fn reset(&mut self) {
        self.fast_gr_db = 0.0;
        self.slow_gr_db = 0.0;
        self.current_gr_db = 0.0;
        self.effective_release_ms = AUTO_FAST_RELEASE_MS;
    }

    fn step(
        &mut self,
        target_gr_db: f32,
        attack_coeff: f32,
        release_mode: ReleaseMode,
        fixed_release_coeff: f32,
        auto_fast_coeff: f32,
        auto_slow_attack_coeff: f32,
        auto_slow_coeff: f32,
    ) -> f32 {
        let clamped_target = target_gr_db.clamp(MAX_GAIN_REDUCTION_DB, 0.0);

        match release_mode {
            ReleaseMode::FixedMs(release_ms) => {
                let coeff = if clamped_target < self.current_gr_db {
                    attack_coeff
                } else {
                    fixed_release_coeff
                };
                let next = clamped_target + coeff * (self.current_gr_db - clamped_target);
                self.current_gr_db = sanitize_gr_db(next);
                self.fast_gr_db = self.current_gr_db;
                self.slow_gr_db = self.current_gr_db;
                self.effective_release_ms = release_ms;
            }
            ReleaseMode::Auto => {
                let fast_coeff = if clamped_target < self.fast_gr_db {
                    attack_coeff
                } else {
                    auto_fast_coeff
                };
                let slow_coeff = if clamped_target < self.slow_gr_db {
                    attack_coeff.max(auto_slow_attack_coeff)
                } else {
                    auto_slow_coeff
                };
                self.fast_gr_db = sanitize_gr_db(
                    clamped_target + fast_coeff * (self.fast_gr_db - clamped_target),
                );
                self.slow_gr_db = sanitize_gr_db(
                    clamped_target + slow_coeff * (self.slow_gr_db - clamped_target),
                );
                let slow_weight = ((-self.slow_gr_db) / AUTO_STAGE_THRESHOLD_DB).clamp(0.0, 1.0);
                let fast_weight = 1.0 - slow_weight;
                self.current_gr_db =
                    sanitize_gr_db(fast_weight * self.fast_gr_db + slow_weight * self.slow_gr_db);
                self.effective_release_ms =
                    fast_weight * AUTO_FAST_RELEASE_MS + slow_weight * AUTO_SLOW_RELEASE_MS;
            }
        }

        self.current_gr_db
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BusGlueCompressor {
    config: BusGlueConfig,
    sc_hpf_left: BiquadHighPass,
    sc_hpf_right: BiquadHighPass,
    env_left: EnvelopeDetector,
    env_right: EnvelopeDetector,
    attack_coeff: f32,
    fixed_release_coeff: f32,
    auto_fast_coeff: f32,
    auto_slow_attack_coeff: f32,
    auto_slow_coeff: f32,
    applied_makeup_db: f32,
    applied_makeup_lin: f32,
    last_gr_db: f32,
    last_effective_release_ms: f32,
}

impl BusGlueCompressor {
    pub fn new(config: BusGlueConfig) -> Result<Self, BusGlueError> {
        config.validate()?;
        let mut comp = Self {
            config,
            sc_hpf_left: BiquadHighPass::identity(),
            sc_hpf_right: BiquadHighPass::identity(),
            env_left: EnvelopeDetector::new(),
            env_right: EnvelopeDetector::new(),
            attack_coeff: 0.0,
            fixed_release_coeff: 0.0,
            auto_fast_coeff: 0.0,
            auto_slow_attack_coeff: 0.0,
            auto_slow_coeff: 0.0,
            applied_makeup_db: 0.0,
            applied_makeup_lin: 1.0,
            last_gr_db: 0.0,
            last_effective_release_ms: AUTO_FAST_RELEASE_MS,
        };
        comp.recompute_derived();
        Ok(comp)
    }

    pub const fn config(&self) -> BusGlueConfig {
        self.config
    }

    pub fn update_config(&mut self, config: BusGlueConfig) -> Result<(), BusGlueError> {
        config.validate()?;
        let sample_rate_changed =
            (config.sample_rate_hz - self.config.sample_rate_hz).abs() > f32::EPSILON;
        self.config = config;
        self.recompute_derived();
        if sample_rate_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.sc_hpf_left.reset();
        self.sc_hpf_right.reset();
        self.env_left.reset();
        self.env_right.reset();
        self.last_gr_db = 0.0;
        self.last_effective_release_ms = match self.config.release_mode {
            ReleaseMode::FixedMs(ms) => ms,
            ReleaseMode::Auto => AUTO_FAST_RELEASE_MS,
        };
    }

    pub const fn current_gain_reduction_db(&self) -> f32 {
        self.last_gr_db
    }

    pub const fn applied_makeup_db(&self) -> f32 {
        self.applied_makeup_db
    }

    pub const fn effective_release_ms(&self) -> f32 {
        self.last_effective_release_ms
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r, _) = self.process_sample_with_sc(left, right, left, right);
        (out_l, out_r)
    }

    pub fn process_stereo_slice(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<BusGlueBlockMetrics, BusGlueError> {
        if left.len() != right.len() {
            return Err(BusGlueError::ChannelLengthMismatch);
        }
        let mut metrics = BusGlueBlockMetrics {
            frames_processed: left.len(),
            applied_makeup_db: self.applied_makeup_db,
            ..BusGlueBlockMetrics::default()
        };

        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let in_l = *l;
            let in_r = *r;
            let (out_l, out_r, sanitized) = self.process_sample_with_sc(in_l, in_r, in_l, in_r);
            *l = out_l;
            *r = out_r;
            metrics.sanitized_sample_count += u64::from(sanitized);
            let in_peak = in_l.abs().max(in_r.abs());
            if in_peak.is_finite() && in_peak > metrics.input_peak_lin {
                metrics.input_peak_lin = in_peak;
            }
            let out_peak = out_l.abs().max(out_r.abs());
            if out_peak > metrics.output_peak_lin {
                metrics.output_peak_lin = out_peak;
            }
            if self.last_gr_db < metrics.max_gain_reduction_db {
                metrics.max_gain_reduction_db = self.last_gr_db;
            }
        }

        metrics.final_gain_reduction_db = self.last_gr_db;
        metrics.effective_release_ms = self.last_effective_release_ms;
        Ok(metrics)
    }

    pub fn process_with_external_sidechain(
        &mut self,
        main_l: &mut [f32],
        main_r: &mut [f32],
        sc_l: &[f32],
        sc_r: &[f32],
    ) -> Result<BusGlueBlockMetrics, BusGlueError> {
        let len = main_l.len();
        if main_r.len() != len || sc_l.len() != len || sc_r.len() != len {
            return Err(BusGlueError::ChannelLengthMismatch);
        }
        let mut metrics = BusGlueBlockMetrics {
            frames_processed: len,
            applied_makeup_db: self.applied_makeup_db,
            ..BusGlueBlockMetrics::default()
        };

        for i in 0..len {
            let in_l = main_l[i];
            let in_r = main_r[i];
            let (out_l, out_r, sanitized) =
                self.process_sample_with_sc(in_l, in_r, sc_l[i], sc_r[i]);
            main_l[i] = out_l;
            main_r[i] = out_r;
            metrics.sanitized_sample_count += u64::from(sanitized);
            let in_peak = in_l.abs().max(in_r.abs());
            if in_peak.is_finite() && in_peak > metrics.input_peak_lin {
                metrics.input_peak_lin = in_peak;
            }
            let out_peak = out_l.abs().max(out_r.abs());
            if out_peak > metrics.output_peak_lin {
                metrics.output_peak_lin = out_peak;
            }
            if self.last_gr_db < metrics.max_gain_reduction_db {
                metrics.max_gain_reduction_db = self.last_gr_db;
            }
        }

        metrics.final_gain_reduction_db = self.last_gr_db;
        metrics.effective_release_ms = self.last_effective_release_ms;
        Ok(metrics)
    }

    pub fn process_interleaved(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<BusGlueBlockMetrics, BusGlueError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(BusGlueError::OddInterleavedLength);
        }
        let frames = interleaved.len() / 2;
        let mut metrics = BusGlueBlockMetrics {
            frames_processed: frames,
            applied_makeup_db: self.applied_makeup_db,
            ..BusGlueBlockMetrics::default()
        };

        for pair in interleaved.chunks_exact_mut(2) {
            let in_l = pair[0];
            let in_r = pair[1];
            let (out_l, out_r, sanitized) = self.process_sample_with_sc(in_l, in_r, in_l, in_r);
            pair[0] = out_l;
            pair[1] = out_r;
            metrics.sanitized_sample_count += u64::from(sanitized);
            let in_peak = in_l.abs().max(in_r.abs());
            if in_peak.is_finite() && in_peak > metrics.input_peak_lin {
                metrics.input_peak_lin = in_peak;
            }
            let out_peak = out_l.abs().max(out_r.abs());
            if out_peak > metrics.output_peak_lin {
                metrics.output_peak_lin = out_peak;
            }
            if self.last_gr_db < metrics.max_gain_reduction_db {
                metrics.max_gain_reduction_db = self.last_gr_db;
            }
        }

        metrics.final_gain_reduction_db = self.last_gr_db;
        metrics.effective_release_ms = self.last_effective_release_ms;
        Ok(metrics)
    }

    fn process_sample_with_sc(
        &mut self,
        main_l: f32,
        main_r: f32,
        sc_l: f32,
        sc_r: f32,
    ) -> (f32, f32, u8) {
        let (dry_l, bad_l) = sanitize_sample(main_l);
        let (dry_r, bad_r) = sanitize_sample(main_r);
        let (det_l_raw, bad_sl) = sanitize_sample(sc_l);
        let (det_r_raw, bad_sr) = sanitize_sample(sc_r);
        let sanitized = bad_l + bad_r + bad_sl + bad_sr;

        if self.config.bypass {
            self.last_gr_db = 0.0;
            return (dry_l, dry_r, sanitized);
        }

        let det_l = if self.config.sidechain_hpf_enabled {
            self.sc_hpf_left.process(det_l_raw)
        } else {
            det_l_raw
        };
        let det_r = if self.config.sidechain_hpf_enabled {
            self.sc_hpf_right.process(det_r_raw)
        } else {
            det_r_raw
        };

        let peak_l = det_l.abs();
        let peak_r = det_r.abs();
        let peak_max = peak_l.max(peak_r);
        let link = self.config.stereo_link;
        let sc_level_l = peak_l * (1.0 - link) + peak_max * link;
        let sc_level_r = peak_r * (1.0 - link) + peak_max * link;

        let level_db_l = linear_to_db(sc_level_l);
        let level_db_r = linear_to_db(sc_level_r);
        let target_gr_l = compute_gain_reduction_db(
            level_db_l,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_mode,
        );
        let target_gr_r = compute_gain_reduction_db(
            level_db_r,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_mode,
        );

        let gr_db_l = self.env_left.step(
            target_gr_l,
            self.attack_coeff,
            self.config.release_mode,
            self.fixed_release_coeff,
            self.auto_fast_coeff,
            self.auto_slow_attack_coeff,
            self.auto_slow_coeff,
        );
        let gr_db_r = self.env_right.step(
            target_gr_r,
            self.attack_coeff,
            self.config.release_mode,
            self.fixed_release_coeff,
            self.auto_fast_coeff,
            self.auto_slow_attack_coeff,
            self.auto_slow_coeff,
        );

        self.last_gr_db = gr_db_l.min(gr_db_r);
        self.last_effective_release_ms = self
            .env_left
            .effective_release_ms
            .max(self.env_right.effective_release_ms);

        let gain_l = db_to_linear(gr_db_l) * self.applied_makeup_lin;
        let gain_r = db_to_linear(gr_db_r) * self.applied_makeup_lin;
        let wet_l = dry_l * gain_l;
        let wet_r = dry_r * gain_r;

        let mix = self.config.dry_wet;
        let out_l = flush_denormal(dry_l * (1.0 - mix) + wet_l * mix);
        let out_r = flush_denormal(dry_r * (1.0 - mix) + wet_r * mix);

        let safe_l = if out_l.is_finite() { out_l } else { 0.0 };
        let safe_r = if out_r.is_finite() { out_r } else { 0.0 };
        (safe_l, safe_r, sanitized)
    }

    fn recompute_derived(&mut self) {
        self.sc_hpf_left
            .update_coefficients(self.config.sample_rate_hz, self.config.sidechain_hpf_hz);
        self.sc_hpf_right
            .update_coefficients(self.config.sample_rate_hz, self.config.sidechain_hpf_hz);

        self.attack_coeff = time_ms_to_coeff(self.config.attack_ms, self.config.sample_rate_hz);
        self.fixed_release_coeff = match self.config.release_mode {
            ReleaseMode::FixedMs(ms) => time_ms_to_coeff(ms, self.config.sample_rate_hz),
            ReleaseMode::Auto => time_ms_to_coeff(AUTO_FAST_RELEASE_MS, self.config.sample_rate_hz),
        };
        self.auto_fast_coeff = time_ms_to_coeff(AUTO_FAST_RELEASE_MS, self.config.sample_rate_hz);
        self.auto_slow_attack_coeff =
            time_ms_to_coeff(AUTO_SLOW_ATTACK_MS, self.config.sample_rate_hz);
        self.auto_slow_coeff = time_ms_to_coeff(AUTO_SLOW_RELEASE_MS, self.config.sample_rate_hz);

        self.applied_makeup_db = match self.config.makeup_mode {
            MakeupGainMode::ManualDb(db) => db,
            MakeupGainMode::Auto => compute_auto_makeup_db(
                self.config.threshold_db,
                self.config.ratio,
                self.config.knee_mode,
            ),
        };
        self.applied_makeup_lin = db_to_linear(self.applied_makeup_db);
    }
}

pub fn compute_gain_reduction_db(
    input_db: f32,
    threshold_db: f32,
    ratio: f32,
    knee_mode: KneeMode,
) -> f32 {
    if ratio <= 1.0 + f32::EPSILON || !input_db.is_finite() {
        return 0.0;
    }
    let slope = (1.0 / ratio) - 1.0;
    let delta = input_db - threshold_db;

    let gr = match knee_mode {
        KneeMode::Hard => {
            if delta <= 0.0 {
                0.0
            } else {
                slope * delta
            }
        }
        KneeMode::Soft { width_db } => {
            let half_w = width_db * 0.5;
            if delta <= -half_w {
                0.0
            } else if delta >= half_w {
                slope * delta
            } else {
                let x = delta + half_w;
                slope * (x * x) / (2.0 * width_db)
            }
        }
    };

    sanitize_gr_db(gr)
}

pub fn compute_auto_makeup_db(threshold_db: f32, ratio: f32, knee_mode: KneeMode) -> f32 {
    let ref_gr_db = compute_gain_reduction_db(
        AUTO_MAKEUP_REFERENCE_DB.max(threshold_db * 0.5),
        threshold_db,
        ratio,
        knee_mode,
    );
    let slope_factor = 1.0 - (1.0 / ratio.max(1.0));
    let nominal_db = (-threshold_db) * slope_factor * 0.35 + (-ref_gr_db) * 0.5;
    nominal_db.clamp(0.0, MAX_AUTO_MAKEUP_DB)
}

fn time_ms_to_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let tau_s = (time_ms * 0.001).max(1.0e-5);
    (-1.0 / (tau_s * sample_rate_hz)).exp().clamp(0.0, 0.999_99)
}

fn linear_to_db(level: f32) -> f32 {
    20.0 * level.max(MIN_LINEAR_LEVEL).log10()
}

fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db.clamp(-120.0, 48.0) / 20.0)
}

fn flush_denormal(value: f32) -> f32 {
    if value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn sanitize_gr_db(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let clamped = value.clamp(MAX_GAIN_REDUCTION_DB, 0.0);
    if clamped.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        clamped
    }
}

fn sanitize_sample(sample: f32) -> (f32, u8) {
    if !sample.is_finite() {
        return (0.0, 1);
    }
    if sample.abs() < DENORMAL_FLOOR {
        return (0.0, 0);
    }
    if sample.abs() > MAX_ABS_SAMPLE {
        return (sample.clamp(-MAX_ABS_SAMPLE, MAX_ABS_SAMPLE), 1);
    }
    (sample, 0)
}

#[cfg(test)]
mod tests;
