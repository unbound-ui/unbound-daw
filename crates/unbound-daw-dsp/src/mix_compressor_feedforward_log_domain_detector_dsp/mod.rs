#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_THRESHOLD_DB: f64 = -60.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 100.0;
const MIN_KNEE_WIDTH_DB: f64 = 0.0;
const MAX_KNEE_WIDTH_DB: f64 = 24.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 5_000.0;
const MIN_HOLD_MS: f64 = 0.0;
const MAX_HOLD_MS: f64 = 500.0;
const MIN_MAKEUP_DB: f64 = -24.0;
const MAX_MAKEUP_DB: f64 = 36.0;
const MIN_RMS_WINDOW_MS: f64 = 1.0;
const MAX_RMS_WINDOW_MS: f64 = 300.0;
const MIN_SC_HPF_HZ: f64 = 20.0;
const MAX_SC_HPF_HZ: f64 = 400.0;
const MIN_CEILING_DB: f64 = -12.0;
const MAX_CEILING_DB: f64 = 0.0;
const FLOOR_DB: f64 = -120.0;
const FLOOR_LINEAR: f64 = 1.0e-6;
const LN_2: f64 = core::f64::consts::LN_2;
const INV_LN_2: f64 = core::f64::consts::LOG2_E;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_10: f64 = core::f64::consts::LOG10_E;
const PI: f64 = core::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
    HybridPeakRms,
}

impl DetectorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Peak => "峰值检波",
            Self::Rms => "均方根检波",
            Self::HybridPeakRms => "混合峰均检波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    LinkedMax,
    LinkedAverage,
    LinkedRms,
    DualMono,
}

impl StereoLinkMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LinkedMax => "立体声最大值联动",
            Self::LinkedAverage => "立体声均值联动",
            Self::LinkedRms => "立体声能量联动",
            Self::DualMono => "双单声道独立",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressorPreset {
    VocalSmooth,
    DrumBusPunch,
    MasterGlue,
    BroadcastLeveler,
    BrickwallSafety,
}

impl CompressorPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::VocalSmooth => "人声平滑压缩",
            Self::DrumBusPunch => "鼓组冲击压缩",
            Self::MasterGlue => "母带黏合压缩",
            Self::BroadcastLeveler => "广播响度均衡",
            Self::BrickwallSafety => "安全限幅保护",
        }
    }

    pub fn to_config(self, sample_rate_hz: f64) -> CompressorConfig {
        let mut cfg = CompressorConfig::default_for_sample_rate(sample_rate_hz);
        match self {
            Self::VocalSmooth => {
                cfg.threshold_db = -18.0;
                cfg.ratio = 3.0;
                cfg.knee_width_db = 8.0;
                cfg.attack_ms = 6.0;
                cfg.release_ms = 140.0;
                cfg.hold_ms = 8.0;
                cfg.auto_makeup = true;
                cfg.auto_makeup_strength = 0.7;
                cfg.detector_mode = DetectorMode::HybridPeakRms;
                cfg.sc_hpf_enabled = true;
                cfg.sc_hpf_hz = 110.0;
            }
            Self::DrumBusPunch => {
                cfg.threshold_db = -14.0;
                cfg.ratio = 4.0;
                cfg.knee_width_db = 4.0;
                cfg.attack_ms = 18.0;
                cfg.release_ms = 90.0;
                cfg.hold_ms = 0.0;
                cfg.auto_makeup = true;
                cfg.auto_makeup_strength = 0.6;
                cfg.dry_wet_mix = 0.75;
                cfg.detector_mode = DetectorMode::Peak;
                cfg.sc_hpf_enabled = true;
                cfg.sc_hpf_hz = 90.0;
            }
            Self::MasterGlue => {
                cfg.threshold_db = -12.0;
                cfg.ratio = 2.0;
                cfg.knee_width_db = 10.0;
                cfg.attack_ms = 24.0;
                cfg.release_ms = 220.0;
                cfg.hold_ms = 0.0;
                cfg.auto_makeup = true;
                cfg.auto_makeup_strength = 0.55;
                cfg.detector_mode = DetectorMode::Rms;
                cfg.rms_window_ms = 25.0;
                cfg.stereo_link_mode = StereoLinkMode::LinkedRms;
                cfg.stereo_link_amount = 1.0;
                cfg.sc_hpf_enabled = true;
                cfg.sc_hpf_hz = 80.0;
            }
            Self::BroadcastLeveler => {
                cfg.threshold_db = -22.0;
                cfg.ratio = 6.0;
                cfg.knee_width_db = 12.0;
                cfg.attack_ms = 3.0;
                cfg.release_ms = 320.0;
                cfg.hold_ms = 25.0;
                cfg.auto_makeup = true;
                cfg.auto_makeup_strength = 0.85;
                cfg.detector_mode = DetectorMode::Rms;
                cfg.rms_window_ms = 40.0;
                cfg.sc_hpf_enabled = true;
                cfg.sc_hpf_hz = 120.0;
            }
            Self::BrickwallSafety => {
                cfg.threshold_db = -6.0;
                cfg.ratio = 20.0;
                cfg.knee_width_db = 1.0;
                cfg.attack_ms = 0.25;
                cfg.release_ms = 80.0;
                cfg.hold_ms = 5.0;
                cfg.auto_makeup = false;
                cfg.makeup_gain_db = 0.0;
                cfg.detector_mode = DetectorMode::Peak;
                cfg.sc_hpf_enabled = false;
                cfg.output_limiter_ceiling_db = -0.5;
            }
        }
        cfg
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressorError {
    InvalidSampleRate,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeWidthDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidHoldMs,
    InvalidMakeupGainDb,
    InvalidAutoMakeupStrength,
    InvalidDryWetMix,
    InvalidRmsWindowMs,
    InvalidStereoLinkAmount,
    InvalidSidechainHpfHz,
    InvalidCeilingDb,
    BufferLengthMismatch,
}

impl CompressorError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，允许范围为 8000 至 384000 Hz",
            Self::InvalidThresholdDb => "压缩阈值无效，允许范围为 -60.0 至 0.0 dB",
            Self::InvalidRatio => "压缩比无效，允许范围为 1.0 至 100.0",
            Self::InvalidKneeWidthDb => "软拐点宽度无效，允许范围为 0.0 至 24.0 dB",
            Self::InvalidAttackMs => "启动时间无效，允许范围为 0.05 至 500.0 ms",
            Self::InvalidReleaseMs => "释放时间无效，允许范围为 1.0 至 5000.0 ms",
            Self::InvalidHoldMs => "保持时间无效，允许范围为 0.0 至 500.0 ms",
            Self::InvalidMakeupGainDb => "手动补偿增益无效，允许范围为 -24.0 至 36.0 dB",
            Self::InvalidAutoMakeupStrength => "自动补偿强度无效，允许范围为 0.0 至 1.0",
            Self::InvalidDryWetMix => "干湿混合比无效，允许范围为 0.0 至 1.0",
            Self::InvalidRmsWindowMs => "均方根窗口时间无效，允许范围为 1.0 至 300.0 ms",
            Self::InvalidStereoLinkAmount => "立体声联动比例无效，允许范围为 0.0 至 1.0",
            Self::InvalidSidechainHpfHz => "侧链高通频率无效，允许范围为 20.0 至 400.0 Hz",
            Self::InvalidCeilingDb => "输出安全上限无效，允许范围为 -12.0 至 0.0 dB",
            Self::BufferLengthMismatch => "左右声道或侧链缓冲区长度不一致",
        }
    }
}

impl fmt::Display for CompressorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressorConfig {
    pub sample_rate_hz: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_width_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub hold_ms: f64,
    pub makeup_gain_db: f64,
    pub auto_makeup: bool,
    pub auto_makeup_strength: f64,
    pub dry_wet_mix: f64,
    pub detector_mode: DetectorMode,
    pub rms_window_ms: f64,
    pub stereo_link_mode: StereoLinkMode,
    pub stereo_link_amount: f64,
    pub sc_hpf_enabled: bool,
    pub sc_hpf_hz: f64,
    pub output_limiter_ceiling_db: f64,
    pub bypass: bool,
}

impl CompressorConfig {
    pub fn default_for_sample_rate(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            threshold_db: -18.0,
            ratio: 4.0,
            knee_width_db: 6.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            hold_ms: 0.0,
            makeup_gain_db: 0.0,
            auto_makeup: true,
            auto_makeup_strength: 0.7,
            dry_wet_mix: 1.0,
            detector_mode: DetectorMode::Peak,
            rms_window_ms: 20.0,
            stereo_link_mode: StereoLinkMode::LinkedMax,
            stereo_link_amount: 1.0,
            sc_hpf_enabled: false,
            sc_hpf_hz: 80.0,
            output_limiter_ceiling_db: -0.3,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), CompressorError> {
        if !in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(CompressorError::InvalidSampleRate);
        }
        if !in_range(self.threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB) {
            return Err(CompressorError::InvalidThresholdDb);
        }
        if !in_range(self.ratio, MIN_RATIO, MAX_RATIO) {
            return Err(CompressorError::InvalidRatio);
        }
        if !in_range(self.knee_width_db, MIN_KNEE_WIDTH_DB, MAX_KNEE_WIDTH_DB) {
            return Err(CompressorError::InvalidKneeWidthDb);
        }
        if !in_range(self.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS) {
            return Err(CompressorError::InvalidAttackMs);
        }
        if !in_range(self.release_ms, MIN_RELEASE_MS, MAX_RELEASE_MS) {
            return Err(CompressorError::InvalidReleaseMs);
        }
        if !in_range(self.hold_ms, MIN_HOLD_MS, MAX_HOLD_MS) {
            return Err(CompressorError::InvalidHoldMs);
        }
        if !in_range(self.makeup_gain_db, MIN_MAKEUP_DB, MAX_MAKEUP_DB) {
            return Err(CompressorError::InvalidMakeupGainDb);
        }
        if !in_range(self.auto_makeup_strength, 0.0, 1.0) {
            return Err(CompressorError::InvalidAutoMakeupStrength);
        }
        if !in_range(self.dry_wet_mix, 0.0, 1.0) {
            return Err(CompressorError::InvalidDryWetMix);
        }
        if !in_range(self.rms_window_ms, MIN_RMS_WINDOW_MS, MAX_RMS_WINDOW_MS) {
            return Err(CompressorError::InvalidRmsWindowMs);
        }
        if !in_range(self.stereo_link_amount, 0.0, 1.0) {
            return Err(CompressorError::InvalidStereoLinkAmount);
        }
        if !in_range(self.sc_hpf_hz, MIN_SC_HPF_HZ, MAX_SC_HPF_HZ) {
            return Err(CompressorError::InvalidSidechainHpfHz);
        }
        if !in_range(
            self.output_limiter_ceiling_db,
            MIN_CEILING_DB,
            MAX_CEILING_DB,
        ) {
            return Err(CompressorError::InvalidCeilingDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressorTelemetry {
    pub input_level_db: f64,
    pub detector_level_db: f64,
    pub target_gain_reduction_db: f64,
    pub smoothed_gain_reduction_db: f64,
    pub auto_makeup_db: f64,
    pub effective_makeup_db: f64,
    pub applied_gain_linear: f64,
    pub output_peak_db: f64,
    pub gain_reduction_peak_db: f64,
    pub in_knee_region: bool,
    pub hold_active: bool,
    pub processed_frames: u64,
}

impl CompressorTelemetry {
    fn initial() -> Self {
        Self {
            input_level_db: FLOOR_DB,
            detector_level_db: FLOOR_DB,
            target_gain_reduction_db: 0.0,
            smoothed_gain_reduction_db: 0.0,
            auto_makeup_db: 0.0,
            effective_makeup_db: 0.0,
            applied_gain_linear: 1.0,
            output_peak_db: FLOOR_DB,
            gain_reduction_peak_db: 0.0,
            in_knee_region: false,
            hold_active: false,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHighPass {
    coeff: f64,
    prev_in: f64,
    prev_out: f64,
}

impl OnePoleHighPass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let coeff = exp_f64(-2.0 * PI * cutoff_hz / sample_rate_hz);
        Self {
            coeff,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn update_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.coeff = clamp_f64(exp_f64(-2.0 * PI * cutoff_hz / sample_rate_hz), 0.0, 0.9999);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.coeff * (self.prev_out + x - self.prev_in);
        self.prev_in = x;
        self.prev_out = sanitize_f64(y, 0.0);
        self.prev_out
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelBallistics {
    rms_energy: f64,
    env_gr_db: f64,
    hold_counter: u64,
    hpf: OnePoleHighPass,
}

impl ChannelBallistics {
    fn new(sc_hpf_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            rms_energy: 0.0,
            env_gr_db: 0.0,
            hold_counter: 0,
            hpf: OnePoleHighPass::new(sc_hpf_hz, sample_rate_hz),
        }
    }

    fn reset(&mut self) {
        self.rms_energy = 0.0;
        self.env_gr_db = 0.0;
        self.hold_counter = 0;
        self.hpf.reset();
    }

    fn update_hpf(&mut self, sc_hpf_hz: f64, sample_rate_hz: f64) {
        self.hpf.update_cutoff(sc_hpf_hz, sample_rate_hz);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FeedforwardLogCompressor {
    config: CompressorConfig,
    attack_coeff: f64,
    release_coeff: f64,
    rms_coeff: f64,
    hold_samples: u64,
    auto_makeup_db: f64,
    ceiling_linear: f64,
    left: ChannelBallistics,
    right: ChannelBallistics,
    telemetry: CompressorTelemetry,
}

impl FeedforwardLogCompressor {
    pub fn new(config: CompressorConfig) -> Result<Self, CompressorError> {
        config.validate()?;
        let mut comp = Self {
            config,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            rms_coeff: 0.0,
            hold_samples: 0,
            auto_makeup_db: 0.0,
            ceiling_linear: 1.0,
            left: ChannelBallistics::new(config.sc_hpf_hz, config.sample_rate_hz),
            right: ChannelBallistics::new(config.sc_hpf_hz, config.sample_rate_hz),
            telemetry: CompressorTelemetry::initial(),
        };
        comp.recompute_coefficients();
        Ok(comp)
    }

    pub fn from_preset(
        preset: CompressorPreset,
        sample_rate_hz: f64,
    ) -> Result<Self, CompressorError> {
        Self::new(preset.to_config(sample_rate_hz))
    }

    pub fn config(&self) -> &CompressorConfig {
        &self.config
    }

    pub fn telemetry(&self) -> &CompressorTelemetry {
        &self.telemetry
    }

    pub fn set_config(&mut self, config: CompressorConfig) -> Result<(), CompressorError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.telemetry = CompressorTelemetry::initial();
        self.telemetry.auto_makeup_db = self.auto_makeup_db;
        self.telemetry.effective_makeup_db = self.effective_makeup_db();
    }

    pub fn reset_peak_meters(&mut self) {
        self.telemetry.output_peak_db = FLOOR_DB;
        self.telemetry.gain_reduction_peak_db = 0.0;
    }

    pub fn compute_static_gain_reduction_db(&self, input_db: f64) -> (f64, bool) {
        static_curve_gain_reduction_db(
            input_db,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_width_db,
        )
    }

    pub fn process_mono_sample(&mut self, input: f64) -> f64 {
        let (out_l, _) = self.process_stereo_sidechain_sample(input, input, input, input);
        out_l
    }

    pub fn process_stereo_sample(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        self.process_stereo_sidechain_sample(left_in, right_in, left_in, right_in)
    }

    pub fn process_stereo_sidechain_sample(
        &mut self,
        left_in: f64,
        right_in: f64,
        sc_left_in: f64,
        sc_right_in: f64,
    ) -> (f64, f64) {
        let in_l = sanitize_f64(left_in, 0.0);
        let in_r = sanitize_f64(right_in, 0.0);
        let sc_raw_l = sanitize_f64(sc_left_in, 0.0);
        let sc_raw_r = sanitize_f64(sc_right_in, 0.0);

        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        let input_peak = max_f64(abs_f64(in_l), abs_f64(in_r));
        self.telemetry.input_level_db = linear_to_db(input_peak);

        if self.config.bypass {
            let out_peak_db = linear_to_db(input_peak);
            if out_peak_db > self.telemetry.output_peak_db {
                self.telemetry.output_peak_db = out_peak_db;
            }
            self.telemetry.detector_level_db = self.telemetry.input_level_db;
            self.telemetry.target_gain_reduction_db = 0.0;
            self.telemetry.smoothed_gain_reduction_db = 0.0;
            self.telemetry.applied_gain_linear = 1.0;
            self.telemetry.in_knee_region = false;
            self.telemetry.hold_active = false;
            return (in_l, in_r);
        }

        let sc_l = if self.config.sc_hpf_enabled {
            self.left.hpf.process(sc_raw_l)
        } else {
            sc_raw_l
        };
        let sc_r = if self.config.sc_hpf_enabled {
            self.right.hpf.process(sc_raw_r)
        } else {
            sc_raw_r
        };

        let det_lin_l = detect_channel_level(
            sc_l,
            &mut self.left.rms_energy,
            self.rms_coeff,
            self.config.detector_mode,
        );
        let det_lin_r = detect_channel_level(
            sc_r,
            &mut self.right.rms_energy,
            self.rms_coeff,
            self.config.detector_mode,
        );

        let (eff_det_l, eff_det_r) = apply_stereo_link(
            det_lin_l,
            det_lin_r,
            self.config.stereo_link_mode,
            self.config.stereo_link_amount,
        );

        let det_db_l = linear_to_db(eff_det_l);
        let det_db_r = linear_to_db(eff_det_r);

        let (target_gr_l, in_knee_l) = static_curve_gain_reduction_db(
            det_db_l,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_width_db,
        );
        let (target_gr_r, in_knee_r) = static_curve_gain_reduction_db(
            det_db_r,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_width_db,
        );

        let (gr_l, hold_l) = smooth_db_ballistics(
            target_gr_l,
            &mut self.left.env_gr_db,
            &mut self.left.hold_counter,
            self.attack_coeff,
            self.release_coeff,
            self.hold_samples,
        );
        let (gr_r, hold_r) = smooth_db_ballistics(
            target_gr_r,
            &mut self.right.env_gr_db,
            &mut self.right.hold_counter,
            self.attack_coeff,
            self.release_coeff,
            self.hold_samples,
        );

        let makeup_db = self.effective_makeup_db();
        let gain_l = db_to_linear(-gr_l + makeup_db);
        let gain_r = db_to_linear(-gr_r + makeup_db);

        let wet_l = in_l * gain_l;
        let wet_r = in_r * gain_r;
        let mix = self.config.dry_wet_mix;
        let dry_mix = 1.0 - mix;

        let out_l = clamp_f64(
            dry_mix * in_l + mix * wet_l,
            -self.ceiling_linear,
            self.ceiling_linear,
        );
        let out_r = clamp_f64(
            dry_mix * in_r + mix * wet_r,
            -self.ceiling_linear,
            self.ceiling_linear,
        );

        let rep_det_db = max_f64(det_db_l, det_db_r);
        let rep_target_gr = max_f64(target_gr_l, target_gr_r);
        let rep_gr = max_f64(gr_l, gr_r);
        let rep_gain_lin = min_f64(gain_l, gain_r);
        let out_peak_db = linear_to_db(max_f64(abs_f64(out_l), abs_f64(out_r)));

        self.telemetry.detector_level_db = rep_det_db;
        self.telemetry.target_gain_reduction_db = rep_target_gr;
        self.telemetry.smoothed_gain_reduction_db = rep_gr;
        self.telemetry.auto_makeup_db = self.auto_makeup_db;
        self.telemetry.effective_makeup_db = makeup_db;
        self.telemetry.applied_gain_linear = rep_gain_lin;
        self.telemetry.in_knee_region = in_knee_l || in_knee_r;
        self.telemetry.hold_active = hold_l || hold_r;
        if out_peak_db > self.telemetry.output_peak_db {
            self.telemetry.output_peak_db = out_peak_db;
        }
        if rep_gr > self.telemetry.gain_reduction_peak_db {
            self.telemetry.gain_reduction_peak_db = rep_gr;
        }

        (out_l, out_r)
    }

    pub fn process_mono_block(&mut self, samples: &mut [f64]) {
        for s in samples.iter_mut() {
            *s = self.process_mono_sample(*s);
        }
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), CompressorError> {
        if left.len() != right.len() {
            return Err(CompressorError::BufferLengthMismatch);
        }
        let len = left.len();
        for i in 0..len {
            let (out_l, out_r) = self.process_stereo_sample(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
        }
        Ok(())
    }

    pub fn process_stereo_sidechain_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        sc_left: &[f64],
        sc_right: &[f64],
    ) -> Result<(), CompressorError> {
        if left.len() != right.len() || left.len() != sc_left.len() || left.len() != sc_right.len()
        {
            return Err(CompressorError::BufferLengthMismatch);
        }
        let len = left.len();
        for i in 0..len {
            let (out_l, out_r) =
                self.process_stereo_sidechain_sample(left[i], right[i], sc_left[i], sc_right[i]);
            left[i] = out_l;
            right[i] = out_r;
        }
        Ok(())
    }

    fn effective_makeup_db(&self) -> f64 {
        let base = if self.config.auto_makeup {
            self.config.makeup_gain_db + self.auto_makeup_db
        } else {
            self.config.makeup_gain_db
        };
        clamp_f64(base, MIN_MAKEUP_DB, MAX_MAKEUP_DB)
    }

    fn recompute_coefficients(&mut self) {
        let sr = self.config.sample_rate_hz;
        self.attack_coeff = time_ms_to_coeff(self.config.attack_ms, sr);
        self.release_coeff = time_ms_to_coeff(self.config.release_ms, sr);
        self.rms_coeff = time_ms_to_coeff(self.config.rms_window_ms, sr);
        let hold_f = self.config.hold_ms * 0.001 * sr;
        self.hold_samples = if hold_f <= 0.0 { 0 } else { hold_f as u64 };
        self.auto_makeup_db = compute_auto_makeup_db(
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_width_db,
            self.config.auto_makeup_strength,
        );
        self.ceiling_linear = db_to_linear(self.config.output_limiter_ceiling_db);
        self.left.update_hpf(self.config.sc_hpf_hz, sr);
        self.right.update_hpf(self.config.sc_hpf_hz, sr);
        self.telemetry.auto_makeup_db = self.auto_makeup_db;
        self.telemetry.effective_makeup_db = self.effective_makeup_db();
    }
}

pub fn compute_auto_makeup_db(
    threshold_db: f64,
    ratio: f64,
    knee_width_db: f64,
    strength: f64,
) -> f64 {
    if ratio <= 1.0 || strength <= 0.0 {
        return 0.0;
    }
    let (gr_at_zero, _) = static_curve_gain_reduction_db(0.0, threshold_db, ratio, knee_width_db);
    let clamped_strength = clamp_f64(strength, 0.0, 1.0);
    clamp_f64(gr_at_zero * clamped_strength * 0.5, 0.0, 24.0)
}

pub fn static_curve_gain_reduction_db(
    input_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_width_db: f64,
) -> (f64, bool) {
    if !input_db.is_finite() || ratio <= 1.0 {
        return (0.0, false);
    }
    let slope = 1.0 - 1.0 / ratio;
    let half_knee = max_f64(knee_width_db, 0.0) * 0.5;
    let overshoot = input_db - threshold_db;

    if half_knee <= 1.0e-9 {
        if overshoot <= 0.0 {
            return (0.0, false);
        }
        return (max_f64(overshoot * slope, 0.0), false);
    }

    if overshoot <= -half_knee {
        (0.0, false)
    } else if overshoot >= half_knee {
        (max_f64(overshoot * slope, 0.0), false)
    } else {
        let delta = overshoot + half_knee;
        let gr = slope * (delta * delta) / (2.0 * knee_width_db);
        (max_f64(gr, 0.0), true)
    }
}

fn detect_channel_level(
    sample: f64,
    rms_energy: &mut f64,
    rms_coeff: f64,
    mode: DetectorMode,
) -> f64 {
    let peak = abs_f64(sample);
    let sq = peak * peak;
    *rms_energy = rms_coeff * *rms_energy + (1.0 - rms_coeff) * sq;
    if *rms_energy < 0.0 || !rms_energy.is_finite() {
        *rms_energy = 0.0;
    }
    match mode {
        DetectorMode::Peak => peak,
        DetectorMode::Rms => sqrt_f64(*rms_energy),
        DetectorMode::HybridPeakRms => {
            let rms = sqrt_f64(*rms_energy);
            0.5 * (peak + rms)
        }
    }
}

fn apply_stereo_link(left: f64, right: f64, mode: StereoLinkMode, link_amount: f64) -> (f64, f64) {
    if matches!(mode, StereoLinkMode::DualMono) || link_amount <= 0.0 {
        return (left, right);
    }
    let linked = match mode {
        StereoLinkMode::LinkedMax => max_f64(left, right),
        StereoLinkMode::LinkedAverage => 0.5 * (left + right),
        StereoLinkMode::LinkedRms => sqrt_f64(0.5 * (left * left + right * right)),
        StereoLinkMode::DualMono => 0.0,
    };
    let a = clamp_f64(link_amount, 0.0, 1.0);
    let inv_a = 1.0 - a;
    (inv_a * left + a * linked, inv_a * right + a * linked)
}

fn smooth_db_ballistics(
    target_gr_db: f64,
    env_gr_db: &mut f64,
    hold_counter: &mut u64,
    attack_coeff: f64,
    release_coeff: f64,
    hold_samples: u64,
) -> (f64, bool) {
    if target_gr_db > *env_gr_db {
        *env_gr_db = attack_coeff * *env_gr_db + (1.0 - attack_coeff) * target_gr_db;
        *hold_counter = hold_samples;
        (*env_gr_db, false)
    } else if *hold_counter > 0 {
        *hold_counter -= 1;
        (*env_gr_db, true)
    } else {
        *env_gr_db = release_coeff * *env_gr_db + (1.0 - release_coeff) * target_gr_db;
        if *env_gr_db < 1.0e-12 {
            *env_gr_db = 0.0;
        }
        (*env_gr_db, false)
    }
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let tau_sec = max_f64(time_ms * 0.001, 1.0e-6);
    clamp_f64(exp_f64(-1.0 / (tau_sec * sample_rate_hz)), 0.0, 0.999999)
}

pub fn linear_to_db(linear: f64) -> f64 {
    let mag = abs_f64(sanitize_f64(linear, 0.0));
    if mag <= FLOOR_LINEAR {
        return FLOOR_DB;
    }
    max_f64(20.0 * ln_f64(mag) * INV_LN_10, FLOOR_DB)
}

pub fn db_to_linear(db: f64) -> f64 {
    let clean = sanitize_f64(db, FLOOR_DB);
    if clean <= FLOOR_DB {
        return 0.0;
    }
    exp_f64(clean * 0.05 * LN_10)
}

fn in_range(v: f64, lo: f64, hi: f64) -> bool {
    v.is_finite() && v >= lo && v <= hi
}

fn sanitize_f64(x: f64, fallback: f64) -> f64 {
    if x.is_finite() { x } else { fallback }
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

fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let init = f64::from_bits(approx_bits);
    if init.is_finite() && init > 0.0 {
        guess = init;
    }
    for _ in 0..5 {
        guess = 0.5 * (guess + x / guess);
    }
    guess
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return FLOOR_DB * LN_10 * 0.05;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i64;
    let mut mant_bits = bits & 0x000f_ffff_ffff_ffff;
    let mut k = exp_bits - 1023;
    mant_bits |= 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    for n in 1..12 {
        term *= y2;
        sum += term / (2 * n + 1) as f64;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 700.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_f = x * INV_LN_2;
    let k = if k_f >= 0.0 {
        (k_f + 0.5) as i64
    } else {
        (k_f - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for n in 1..15 {
        term *= r / (n as f64);
        sum += term;
    }
    let exp_biased = k + 1023;
    if exp_biased <= 0 {
        return 0.0;
    }
    if exp_biased >= 2047 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    let scale = f64::from_bits((exp_biased as u64) << 52);
    sum * scale
}

#[cfg(test)]
mod tests;
