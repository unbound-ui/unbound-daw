#![cfg_attr(not(test), no_std)]

use core::fmt;

const RING_SIZE: usize = 2048;
const RING_MASK: usize = RING_SIZE - 1;
const MIN_DELAY_SAMPLES: f32 = 2.0;
const MAX_DELAY_SAMPLES: f32 = (RING_SIZE - 4) as f32;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_LFO_RATE_HZ: f32 = 0.0;
const MAX_LFO_RATE_HZ: f32 = 20.0;
const MAX_FEEDBACK_ABS: f32 = 0.95;
const MAX_COMBINED_FEEDBACK: f32 = 0.96;
const DENORMAL_FLOOR: f32 = 1.0e-20;
const ZERO_CROSS_EPS_SAMPLES: f32 = 0.05;
const OUTPUT_CEILING: f32 = 4.0;
const TAU_F32: f32 = core::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlangerLfoWaveform {
    Sine,
    Triangle,
    LogSine,
}

impl FlangerLfoWaveform {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sine => "正弦波",
            Self::Triangle => "三角波",
            Self::LogSine => "对数正弦波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WetPolarityMode {
    Normal,
    Inverted,
}

impl WetPolarityMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "同相湿声",
            Self::Inverted => "反相湿声",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancellationProtectionMode {
    Off,
    NullFloorGuard,
    MonoCompatibilityGuard,
}

impl CancellationProtectionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭保护",
            Self::NullFloorGuard => "过零陷波底限保护",
            Self::MonoCompatibilityGuard => "单声道兼容反相保护",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombFlangerError {
    InvalidSampleRate,
    InvalidDelayRange,
    DelayExceedsBuffer,
    InvalidLfoConfig,
    InvalidFeedbackConfig,
    InvalidMixOrGain,
    InvalidProtectionConfig,
    BufferLengthMismatch,
}

impl CombFlangerError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 192000 赫兹之间",
            Self::InvalidDelayRange => {
                "中心延迟与调制深度配置无效，中心延迟必须大于调制深度并留出插值余量"
            }
            Self::DelayExceedsBuffer => "最大延迟采样数超出环形缓冲区容量上限",
            Self::InvalidLfoConfig => "低频振荡器频率或立体声相位偏移配置无效",
            Self::InvalidFeedbackConfig => "正负反馈、交叉反馈或阻尼截止频率配置无效",
            Self::InvalidMixOrGain => "干湿混合比或输出增益配置无效",
            Self::InvalidProtectionConfig => "反相抵消保护窗口、底限或单声道相关度阈值无效",
            Self::BufferLengthMismatch => "输入输出声道缓冲区为空或长度不一致",
        }
    }
}

impl fmt::Display for CombFlangerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CancellationProtectionConfig {
    pub mode: CancellationProtectionMode,
    pub guard_window_ms: f32,
    pub min_null_floor_linear: f32,
    pub min_mono_correlation: f32,
}

impl Default for CancellationProtectionConfig {
    fn default() -> Self {
        Self {
            mode: CancellationProtectionMode::NullFloorGuard,
            guard_window_ms: 0.35,
            min_null_floor_linear: 0.25,
            min_mono_correlation: -0.15,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombFlangerConfig {
    pub sample_rate_hz: f32,
    pub center_delay_ms: f32,
    pub depth_ms: f32,
    pub lfo_rate_hz: f32,
    pub lfo_waveform: FlangerLfoWaveform,
    pub stereo_phase_offset_deg: f32,
    pub feedback: f32,
    pub cross_feedback: f32,
    pub feedback_damping_hz: f32,
    pub wet_polarity: WetPolarityMode,
    pub dry_wet_mix: f32,
    pub output_gain: f32,
    pub protection: CancellationProtectionConfig,
}

impl Default for CombFlangerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            center_delay_ms: 2.5,
            depth_ms: 1.8,
            lfo_rate_hz: 0.45,
            lfo_waveform: FlangerLfoWaveform::Sine,
            stereo_phase_offset_deg: 90.0,
            feedback: 0.45,
            cross_feedback: 0.15,
            feedback_damping_hz: 8_000.0,
            wet_polarity: WetPolarityMode::Inverted,
            dry_wet_mix: 0.5,
            output_gain: 1.0,
            protection: CancellationProtectionConfig::default(),
        }
    }
}

impl CombFlangerConfig {
    pub fn min_sample_rate_hz() -> f32 {
        MIN_SAMPLE_RATE_HZ
    }

    pub fn max_sample_rate_hz() -> f32 {
        MAX_SAMPLE_RATE_HZ
    }

    pub fn ring_buffer_capacity() -> usize {
        RING_SIZE
    }

    pub fn validate(&self) -> Result<(), CombFlangerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CombFlangerError::InvalidSampleRate);
        }
        if !self.center_delay_ms.is_finite()
            || !self.depth_ms.is_finite()
            || self.center_delay_ms <= 0.0
            || self.depth_ms < 0.0
        {
            return Err(CombFlangerError::InvalidDelayRange);
        }
        let center_samples = self.center_delay_ms * 0.001 * self.sample_rate_hz;
        let depth_samples = self.depth_ms * 0.001 * self.sample_rate_hz;
        if center_samples - depth_samples < MIN_DELAY_SAMPLES {
            return Err(CombFlangerError::InvalidDelayRange);
        }
        if center_samples + depth_samples > MAX_DELAY_SAMPLES {
            return Err(CombFlangerError::DelayExceedsBuffer);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < MIN_LFO_RATE_HZ
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
            || !self.stereo_phase_offset_deg.is_finite()
            || self.stereo_phase_offset_deg < 0.0
            || self.stereo_phase_offset_deg > 180.0
        {
            return Err(CombFlangerError::InvalidLfoConfig);
        }
        let nyquist = self.sample_rate_hz * 0.49;
        if !self.feedback.is_finite()
            || self.feedback.abs() > MAX_FEEDBACK_ABS
            || !self.cross_feedback.is_finite()
            || self.cross_feedback.abs() > MAX_FEEDBACK_ABS
            || !self.feedback_damping_hz.is_finite()
            || self.feedback_damping_hz < 100.0
            || self.feedback_damping_hz > nyquist
        {
            return Err(CombFlangerError::InvalidFeedbackConfig);
        }
        if !self.dry_wet_mix.is_finite()
            || self.dry_wet_mix < 0.0
            || self.dry_wet_mix > 1.0
            || !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > 2.0
        {
            return Err(CombFlangerError::InvalidMixOrGain);
        }
        if !self.protection.guard_window_ms.is_finite()
            || self.protection.guard_window_ms <= 0.0
            || self.protection.guard_window_ms > 5.0
            || !self.protection.min_null_floor_linear.is_finite()
            || self.protection.min_null_floor_linear < 0.0
            || self.protection.min_null_floor_linear > 0.85
            || !self.protection.min_mono_correlation.is_finite()
            || self.protection.min_mono_correlation < -1.0
            || self.protection.min_mono_correlation > 0.8
        {
            return Err(CombFlangerError::InvalidProtectionConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombFlangerTelemetry {
    pub processed_frames: u64,
    pub sanitized_samples: u64,
    pub zero_crossing_count_l: u64,
    pub zero_crossing_count_r: u64,
    pub current_delay_offset_samples_l: f32,
    pub current_delay_offset_samples_r: f32,
    pub min_abs_offset_samples_l: f32,
    pub min_abs_offset_samples_r: f32,
    pub cancellation_guard_active: bool,
    pub cancellation_guard_depth: f32,
    pub stereo_correlation: f32,
    pub peak_out_l: f32,
    pub peak_out_r: f32,
}

impl CombFlangerTelemetry {
    pub fn diagnostic_status_zh(&self) -> &'static str {
        if self.sanitized_samples > 0 {
            "已净化异常浮点样本并保持过零点镶边稳定运行"
        } else if self.cancellation_guard_active {
            "反相抵消保护已介入，已抑制过零点深度陷波与单声道塌陷"
        } else if self.zero_crossing_count_l > 0 || self.zero_crossing_count_r > 0 {
            "过零点立体声镶边扫频正常，相位穿越稳定"
        } else {
            "立体声镶边处理器待机或稳态运行正常"
        }
    }
}

#[derive(Debug, Clone)]
struct DelayRing {
    buffer: [f32; RING_SIZE],
    write_idx: usize,
}

impl DelayRing {
    fn new() -> Self {
        Self {
            buffer: [0.0; RING_SIZE],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        let mut idx = 0_usize;
        while idx < RING_SIZE {
            self.buffer[idx] = 0.0;
            idx += 1;
        }
        self.write_idx = 0;
    }

    fn write_and_advance(&mut self, sample: f32) {
        self.buffer[self.write_idx] = flush_denormal(sample);
        self.write_idx = (self.write_idx + 1) & RING_MASK;
    }

    fn read_hermite(&self, delay_samples: f32) -> f32 {
        let clamped = delay_samples.clamp(MIN_DELAY_SAMPLES, MAX_DELAY_SAMPLES);
        let int_delay = floor_i32(clamped) as usize;
        let frac = clamped - (int_delay as f32);
        let latest = (self.write_idx + RING_SIZE - 1) & RING_MASK;
        let idx_m1 = (latest + RING_SIZE - int_delay + 1) & RING_MASK;
        let idx_0 = (latest + RING_SIZE - int_delay) & RING_MASK;
        let idx_1 = (latest + RING_SIZE - int_delay - 1) & RING_MASK;
        let idx_2 = (latest + RING_SIZE - int_delay - 2) & RING_MASK;

        let xm1 = self.buffer[idx_m1];
        let x0 = self.buffer[idx_0];
        let x1 = self.buffer[idx_1];
        let x2 = self.buffer[idx_2];

        let c0 = x0;
        let c1 = 0.5 * (x1 - xm1);
        let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
        let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
        flush_denormal(((c3 * frac + c2) * frac + c1) * frac + c0)
    }
}

#[derive(Debug, Clone, Copy)]
struct FeedbackConditioner {
    lp_state: f32,
    dc_prev_in: f32,
    dc_prev_out: f32,
}

impl FeedbackConditioner {
    const fn new() -> Self {
        Self {
            lp_state: 0.0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.lp_state = 0.0;
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
    }

    fn process(&mut self, input: f32, lp_alpha: f32, dc_r: f32) -> f32 {
        self.lp_state = flush_denormal(self.lp_state + lp_alpha * (input - self.lp_state));
        let dc_out = flush_denormal(self.lp_state - self.dc_prev_in + dc_r * self.dc_prev_out);
        self.dc_prev_in = self.lp_state;
        self.dc_prev_out = dc_out;
        soft_clip_feedback(dc_out)
    }
}

#[derive(Debug, Clone)]
pub struct CombFlangerThroughZeroDsp {
    config: CombFlangerConfig,
    ref_line_l: DelayRing,
    ref_line_r: DelayRing,
    mod_line_l: DelayRing,
    mod_line_r: DelayRing,
    fb_cond_l: FeedbackConditioner,
    fb_cond_r: FeedbackConditioner,
    lfo_phase_l: f32,
    prev_offset_l: f32,
    prev_offset_r: f32,
    has_prev_offset: bool,
    guard_env: f32,
    corr_cov_lr: f32,
    corr_var_l: f32,
    corr_var_r: f32,
    processed_frames: u64,
    sanitized_samples: u64,
    zero_crossing_count_l: u64,
    zero_crossing_count_r: u64,
    last_telemetry: CombFlangerTelemetry,
}

impl CombFlangerThroughZeroDsp {
    pub fn new(config: CombFlangerConfig) -> Result<Self, CombFlangerError> {
        config.validate()?;
        let initial_tel = CombFlangerTelemetry {
            processed_frames: 0,
            sanitized_samples: 0,
            zero_crossing_count_l: 0,
            zero_crossing_count_r: 0,
            current_delay_offset_samples_l: 0.0,
            current_delay_offset_samples_r: 0.0,
            min_abs_offset_samples_l: f32::MAX,
            min_abs_offset_samples_r: f32::MAX,
            cancellation_guard_active: false,
            cancellation_guard_depth: 0.0,
            stereo_correlation: 1.0,
            peak_out_l: 0.0,
            peak_out_r: 0.0,
        };
        Ok(Self {
            config,
            ref_line_l: DelayRing::new(),
            ref_line_r: DelayRing::new(),
            mod_line_l: DelayRing::new(),
            mod_line_r: DelayRing::new(),
            fb_cond_l: FeedbackConditioner::new(),
            fb_cond_r: FeedbackConditioner::new(),
            lfo_phase_l: 0.0,
            prev_offset_l: 0.0,
            prev_offset_r: 0.0,
            has_prev_offset: false,
            guard_env: 0.0,
            corr_cov_lr: 0.0,
            corr_var_l: 0.0,
            corr_var_r: 0.0,
            processed_frames: 0,
            sanitized_samples: 0,
            zero_crossing_count_l: 0,
            zero_crossing_count_r: 0,
            last_telemetry: initial_tel,
        })
    }

    pub fn config(&self) -> CombFlangerConfig {
        self.config
    }

    pub fn update_config(&mut self, config: CombFlangerConfig) -> Result<(), CombFlangerError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.ref_line_l.reset();
        self.ref_line_r.reset();
        self.mod_line_l.reset();
        self.mod_line_r.reset();
        self.fb_cond_l.reset();
        self.fb_cond_r.reset();
        self.lfo_phase_l = 0.0;
        self.prev_offset_l = 0.0;
        self.prev_offset_r = 0.0;
        self.has_prev_offset = false;
        self.guard_env = 0.0;
        self.corr_cov_lr = 0.0;
        self.corr_var_l = 0.0;
        self.corr_var_r = 0.0;
        self.processed_frames = 0;
        self.sanitized_samples = 0;
        self.zero_crossing_count_l = 0;
        self.zero_crossing_count_r = 0;
        self.last_telemetry = CombFlangerTelemetry {
            processed_frames: 0,
            sanitized_samples: 0,
            zero_crossing_count_l: 0,
            zero_crossing_count_r: 0,
            current_delay_offset_samples_l: 0.0,
            current_delay_offset_samples_r: 0.0,
            min_abs_offset_samples_l: f32::MAX,
            min_abs_offset_samples_r: f32::MAX,
            cancellation_guard_active: false,
            cancellation_guard_depth: 0.0,
            stereo_correlation: 1.0,
            peak_out_l: 0.0,
            peak_out_r: 0.0,
        };
    }

    pub fn telemetry(&self) -> CombFlangerTelemetry {
        self.last_telemetry
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<CombFlangerTelemetry, CombFlangerError> {
        let len = in_l.len();
        if len == 0 || in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(CombFlangerError::BufferLengthMismatch);
        }

        let sr = self.config.sample_rate_hz;
        let center_samples = self.config.center_delay_ms * 0.001 * sr;
        let depth_samples = self.config.depth_ms * 0.001 * sr;
        let phase_inc = self.config.lfo_rate_hz / sr;
        let phase_offset_turns = self.config.stereo_phase_offset_deg / 360.0;

        let fb_sum = self.config.feedback.abs() + self.config.cross_feedback.abs();
        let fb_scale = if fb_sum > MAX_COMBINED_FEEDBACK {
            MAX_COMBINED_FEEDBACK / fb_sum
        } else {
            1.0
        };
        let fb_self = self.config.feedback * fb_scale;
        let fb_cross = self.config.cross_feedback * fb_scale;

        let lp_alpha = one_pole_alpha(self.config.feedback_damping_hz, sr);
        let dc_r = 1.0 - one_pole_alpha(20.0, sr);
        let corr_alpha = one_pole_alpha(15.0, sr);
        let guard_attack = one_pole_alpha(250.0, sr);
        let guard_release = one_pole_alpha(20.0, sr);
        let guard_window_samples = (self.config.protection.guard_window_ms * 0.001 * sr).max(1.0);
        let base_polarity = match self.config.wet_polarity {
            WetPolarityMode::Normal => 1.0_f32,
            WetPolarityMode::Inverted => -1.0_f32,
        };
        let dry_mix = 1.0 - self.config.dry_wet_mix;
        let wet_mix = self.config.dry_wet_mix;
        let out_gain = self.config.output_gain;

        let mut min_abs_l = f32::MAX;
        let mut min_abs_r = f32::MAX;
        let mut peak_l = 0.0_f32;
        let mut peak_r = 0.0_f32;
        let mut max_guard_depth = 0.0_f32;
        let mut cur_offset_l = 0.0_f32;
        let mut cur_offset_r = 0.0_f32;
        let mut last_corr = 1.0_f32;

        let mut idx = 0_usize;
        while idx < len {
            let x_l = sanitize_sample(in_l[idx], &mut self.sanitized_samples);
            let x_r = sanitize_sample(in_r[idx], &mut self.sanitized_samples);

            let phase_l = self.lfo_phase_l;
            let phase_r = wrap_unit_phase(phase_l + phase_offset_turns);
            let mod_l = eval_lfo(self.config.lfo_waveform, phase_l);
            let mod_r = eval_lfo(self.config.lfo_waveform, phase_r);

            cur_offset_l = mod_l * depth_samples;
            cur_offset_r = mod_r * depth_samples;

            if self.has_prev_offset {
                if crossed_zero(self.prev_offset_l, cur_offset_l) {
                    self.zero_crossing_count_l += 1;
                }
                if crossed_zero(self.prev_offset_r, cur_offset_r) {
                    self.zero_crossing_count_r += 1;
                }
            }
            self.prev_offset_l = cur_offset_l;
            self.prev_offset_r = cur_offset_r;
            self.has_prev_offset = true;

            let abs_off_l = cur_offset_l.abs();
            let abs_off_r = cur_offset_r.abs();
            if abs_off_l < min_abs_l {
                min_abs_l = abs_off_l;
            }
            if abs_off_r < min_abs_r {
                min_abs_r = abs_off_r;
            }

            let ref_l = self.ref_line_l.read_hermite(center_samples);
            let ref_r = self.ref_line_r.read_hermite(center_samples);
            let wet_raw_l = self.mod_line_l.read_hermite(center_samples + cur_offset_l);
            let wet_raw_r = self.mod_line_r.read_hermite(center_samples + cur_offset_r);

            let fb_in_l = wet_raw_l * fb_self + wet_raw_r * fb_cross;
            let fb_in_r = wet_raw_r * fb_self + wet_raw_l * fb_cross;
            let fb_out_l = self.fb_cond_l.process(fb_in_l, lp_alpha, dc_r);
            let fb_out_r = self.fb_cond_r.process(fb_in_r, lp_alpha, dc_r);

            self.ref_line_l.write_and_advance(x_l);
            self.ref_line_r.write_and_advance(x_r);
            self.mod_line_l.write_and_advance(x_l + fb_out_l);
            self.mod_line_r.write_and_advance(x_r + fb_out_r);

            let unguarded_l = dry_mix * ref_l + base_polarity * wet_mix * wet_raw_l;
            let unguarded_r = dry_mix * ref_r + base_polarity * wet_mix * wet_raw_r;

            self.corr_cov_lr = flush_denormal(
                self.corr_cov_lr + corr_alpha * (unguarded_l * unguarded_r - self.corr_cov_lr),
            );
            self.corr_var_l = flush_denormal(
                self.corr_var_l + corr_alpha * (unguarded_l * unguarded_l - self.corr_var_l),
            );
            self.corr_var_r = flush_denormal(
                self.corr_var_r + corr_alpha * (unguarded_r * unguarded_r - self.corr_var_r),
            );
            let denom = sqrt_approx(self.corr_var_l * self.corr_var_r);
            last_corr = if denom > 1.0e-12 {
                (self.corr_cov_lr / denom).clamp(-1.0, 1.0)
            } else {
                1.0
            };

            let guard_target = compute_guard_target(
                self.config,
                abs_off_l,
                abs_off_r,
                guard_window_samples,
                last_corr,
            );
            let env_coeff = if guard_target > self.guard_env {
                guard_attack
            } else {
                guard_release
            };
            self.guard_env =
                flush_denormal(self.guard_env + env_coeff * (guard_target - self.guard_env));
            if self.guard_env > max_guard_depth {
                max_guard_depth = self.guard_env;
            }

            let (y_l, y_r) = apply_cancellation_guard(
                self.config,
                ref_l,
                ref_r,
                wet_raw_l,
                wet_raw_r,
                base_polarity,
                dry_mix,
                wet_mix,
                self.guard_env,
            );

            let final_l = flush_denormal((y_l * out_gain).clamp(-OUTPUT_CEILING, OUTPUT_CEILING));
            let final_r = flush_denormal((y_r * out_gain).clamp(-OUTPUT_CEILING, OUTPUT_CEILING));
            out_l[idx] = final_l;
            out_r[idx] = final_r;

            let al = final_l.abs();
            let ar = final_r.abs();
            if al > peak_l {
                peak_l = al;
            }
            if ar > peak_r {
                peak_r = ar;
            }

            self.lfo_phase_l = wrap_unit_phase(self.lfo_phase_l + phase_inc);
            self.processed_frames += 1;
            idx += 1;
        }

        let tel = CombFlangerTelemetry {
            processed_frames: self.processed_frames,
            sanitized_samples: self.sanitized_samples,
            zero_crossing_count_l: self.zero_crossing_count_l,
            zero_crossing_count_r: self.zero_crossing_count_r,
            current_delay_offset_samples_l: cur_offset_l,
            current_delay_offset_samples_r: cur_offset_r,
            min_abs_offset_samples_l: min_abs_l,
            min_abs_offset_samples_r: min_abs_r,
            cancellation_guard_active: max_guard_depth > 0.02,
            cancellation_guard_depth: max_guard_depth,
            stereo_correlation: last_corr,
            peak_out_l: peak_l,
            peak_out_r: peak_r,
        };
        self.last_telemetry = tel;
        Ok(tel)
    }
}

fn compute_guard_target(
    config: CombFlangerConfig,
    abs_off_l: f32,
    abs_off_r: f32,
    guard_window_samples: f32,
    stereo_corr: f32,
) -> f32 {
    match config.protection.mode {
        CancellationProtectionMode::Off => 0.0,
        CancellationProtectionMode::NullFloorGuard => {
            if config.wet_polarity == WetPolarityMode::Normal && config.feedback >= 0.0 {
                return 0.0;
            }
            let ratio_l = abs_off_l / guard_window_samples;
            let ratio_r = abs_off_r / guard_window_samples;
            let prox_l = 1.0 / (1.0 + ratio_l * ratio_l);
            let prox_r = 1.0 / (1.0 + ratio_r * ratio_r);
            let prox = if prox_l > prox_r { prox_l } else { prox_r };
            if config.wet_polarity == WetPolarityMode::Inverted {
                prox
            } else {
                prox * config.feedback.abs()
            }
        }
        CancellationProtectionMode::MonoCompatibilityGuard => {
            let ratio_l = abs_off_l / guard_window_samples;
            let ratio_r = abs_off_r / guard_window_samples;
            let prox_l = 1.0 / (1.0 + ratio_l * ratio_l);
            let prox_r = 1.0 / (1.0 + ratio_r * ratio_r);
            let prox = if config.wet_polarity == WetPolarityMode::Inverted || config.feedback < 0.0
            {
                if prox_l > prox_r { prox_l } else { prox_r }
            } else {
                0.0
            };
            let min_corr = config.protection.min_mono_correlation;
            let corr_deficit = if stereo_corr < min_corr {
                let span = (min_corr + 1.0).max(0.1);
                ((min_corr - stereo_corr) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if prox > corr_deficit {
                prox
            } else {
                corr_deficit
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_cancellation_guard(
    config: CombFlangerConfig,
    ref_l: f32,
    ref_r: f32,
    wet_raw_l: f32,
    wet_raw_r: f32,
    base_polarity: f32,
    dry_mix: f32,
    wet_mix: f32,
    guard_env: f32,
) -> (f32, f32) {
    let floor = config.protection.min_null_floor_linear;
    let eff_guard = (guard_env * floor).clamp(0.0, 0.85);
    match config.protection.mode {
        CancellationProtectionMode::Off => (
            dry_mix * ref_l + base_polarity * wet_mix * wet_raw_l,
            dry_mix * ref_r + base_polarity * wet_mix * wet_raw_r,
        ),
        CancellationProtectionMode::NullFloorGuard => {
            let wet_scale = 1.0 - eff_guard;
            let dry_boost = eff_guard * wet_mix;
            let y_l =
                (dry_mix + dry_boost) * ref_l + base_polarity * wet_mix * wet_scale * wet_raw_l;
            let y_r =
                (dry_mix + dry_boost) * ref_r + base_polarity * wet_mix * wet_scale * wet_raw_r;
            (y_l, y_r)
        }
        CancellationProtectionMode::MonoCompatibilityGuard => {
            let wet_scale = 1.0 - eff_guard;
            let mid_ref = 0.5 * (ref_l + ref_r);
            let mono_blend = eff_guard * 0.5;
            let y_l = dry_mix * ref_l
                + base_polarity * wet_mix * wet_scale * wet_raw_l
                + mono_blend * mid_ref;
            let y_r = dry_mix * ref_r
                + base_polarity * wet_mix * wet_scale * wet_raw_r
                + mono_blend * mid_ref;
            (y_l, y_r)
        }
    }
}

fn eval_lfo(waveform: FlangerLfoWaveform, phase_turns: f32) -> f32 {
    match waveform {
        FlangerLfoWaveform::Sine => sin_turns(phase_turns),
        FlangerLfoWaveform::Triangle => {
            let shifted = wrap_unit_phase(phase_turns + 0.25);
            1.0 - 4.0 * (shifted - 0.5).abs()
        }
        FlangerLfoWaveform::LogSine => {
            let s = sin_turns(phase_turns);
            s * (0.65 + 0.35 * s.abs())
        }
    }
}

fn crossed_zero(prev: f32, curr: f32) -> bool {
    (prev < 0.0 && curr >= 0.0)
        || (prev > 0.0 && curr <= 0.0)
        || (prev.abs() > ZERO_CROSS_EPS_SAMPLES && curr.abs() <= ZERO_CROSS_EPS_SAMPLES)
}

fn sanitize_sample(sample: f32, sanitized_count: &mut u64) -> f32 {
    if !sample.is_finite() {
        *sanitized_count += 1;
        return 0.0;
    }
    if sample != 0.0 && sample.abs() < DENORMAL_FLOOR {
        *sanitized_count += 1;
        return 0.0;
    }
    sample
}

fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn floor_i32(x: f32) -> i32 {
    let i = x as i32;
    if (i as f32) > x { i - 1 } else { i }
}

fn wrap_unit_phase(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase - (floor_i32(phase) as f32);
    if wrapped >= 1.0 {
        wrapped - 1.0
    } else if wrapped < 0.0 {
        wrapped + 1.0
    } else {
        wrapped
    }
}

fn sin_turns(turns: f32) -> f32 {
    let t = wrap_unit_phase(turns);
    let x = if t <= 0.25 {
        t * TAU_F32
    } else if t <= 0.75 {
        (0.5 - t) * TAU_F32
    } else {
        (t - 1.0) * TAU_F32
    };
    let x2 = x * x;
    x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5040.0 - x2 * (1.0 / 362_880.0)))))
}

fn sqrt_approx(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

fn soft_clip_feedback(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-3.0, 3.0);
    let c2 = clamped * clamped;
    flush_denormal(clamped * (27.0 + c2) / (27.0 + 9.0 * c2))
}

fn one_pole_alpha(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let w = TAU_F32 * cutoff_hz / sample_rate_hz;
    (w / (1.0 + w)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests;
