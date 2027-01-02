#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const GONIOMETER_RING_CAPACITY: usize = 128;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CORRELATION_WINDOW_MS: f32 = 5.0;
const MAX_CORRELATION_WINDOW_MS: f32 = 5_000.0;
const MIN_CROSSOVER_HZ: f32 = 40.0;
const MAX_CROSSOVER_HZ: f32 = 400.0;
const MIN_SILENCE_FLOOR_DBFS: f32 = -120.0;
const MAX_SILENCE_FLOOR_DBFS: f32 = -12.0;
const MIN_HOLD_MS: f32 = 1.0;
const MAX_HOLD_MS: f32 = 2_000.0;
const MIN_GONIOMETER_DECIMATION: u16 = 1;
const MAX_GONIOMETER_DECIMATION: u16 = 64;
const INV_SQRT_2: f64 = 0.7071067811865475;
const PI_F64: f64 = core::f64::consts::PI;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const LN_10_F64: f64 = core::f64::consts::LN_10;
const DENORMAL_FLOOR: f64 = 1.0e-20;
const RATIO_EPSILON: f64 = 1.0e-18;
const MAX_DISPLAY_DB_SPAN: f64 = 60.0;

pub fn goniometer_ring_capacity() -> usize {
    GONIOMETER_RING_CAPACITY
}

pub fn default_low_band_crossover_hz() -> f32 {
    150.0
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StereoPhaseMeterError {
    InvalidSampleRate {
        sample_rate_hz: f32,
    },
    InvalidCorrelationWindow {
        window_ms: f32,
    },
    InvalidLowBandCrossover {
        crossover_hz: f32,
        sample_rate_hz: f32,
    },
    InvalidSilenceFloor {
        silence_floor_dbfs: f32,
    },
    InvalidCancellationThresholds {
        warn_threshold: f32,
        critical_threshold: f32,
    },
    InvalidCancellationHold {
        hold_ms: f32,
    },
    InvalidGoniometerDecimation {
        decimation: u16,
    },
    ChannelLengthMismatch {
        left_len: usize,
        right_len: usize,
    },
    InterleavedLengthNotEven {
        len: usize,
    },
}

impl StereoPhaseMeterError {
    pub fn diagnostic_code(self) -> &'static str {
        match self {
            Self::InvalidSampleRate { .. } => "无效采样率",
            Self::InvalidCorrelationWindow { .. } => "无效相关度窗口",
            Self::InvalidLowBandCrossover { .. } => "无效低频分频点",
            Self::InvalidSilenceFloor { .. } => "无效静音底噪门限",
            Self::InvalidCancellationThresholds { .. } => "无效低频相消阈值",
            Self::InvalidCancellationHold { .. } => "无效相消保持时长",
            Self::InvalidGoniometerDecimation { .. } => "无效李萨如抽取倍率",
            Self::ChannelLengthMismatch { .. } => "左右声道长度不一致",
            Self::InterleavedLengthNotEven { .. } => "交错立体声缓冲区长度非偶数",
        }
    }
}

impl fmt::Display for StereoPhaseMeterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} 赫兹超出允许范围（8000 至 384000 赫兹）"
                )
            }
            Self::InvalidCorrelationWindow { window_ms } => {
                write!(
                    f,
                    "相关度滑动窗口时长 {window_ms} 毫秒超出允许范围（5 至 5000 毫秒）"
                )
            }
            Self::InvalidLowBandCrossover {
                crossover_hz,
                sample_rate_hz,
            } => {
                write!(
                    f,
                    "低频分频点 {crossover_hz} 赫兹无效（采样率 {sample_rate_hz} 赫兹，允许范围 40 至 400 赫兹且低于奈奎斯特上限）"
                )
            }
            Self::InvalidSilenceFloor { silence_floor_dbfs } => {
                write!(
                    f,
                    "静音底噪门限 {silence_floor_dbfs} 分贝超出允许范围（-120 至 -12 分贝满刻度）"
                )
            }
            Self::InvalidCancellationThresholds {
                warn_threshold,
                critical_threshold,
            } => {
                write!(
                    f,
                    "低频相消告警阈值无效：警告阈值 {warn_threshold} 必须高于严重阈值 {critical_threshold} 且位于合理区间"
                )
            }
            Self::InvalidCancellationHold { hold_ms } => {
                write!(
                    f,
                    "低频相消保持时长 {hold_ms} 毫秒超出允许范围（1 至 2000 毫秒）"
                )
            }
            Self::InvalidGoniometerDecimation { decimation } => {
                write!(f, "李萨如采样抽取倍率 {decimation} 超出允许范围（1 至 64）")
            }
            Self::ChannelLengthMismatch {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "左右声道切片长度不一致：左声道 {left_len} 采样，右声道 {right_len} 采样"
                )
            }
            Self::InterleavedLengthNotEven { len } => {
                write!(f, "交错立体声缓冲区长度 {len} 必须为偶数")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseCancellationRisk {
    Safe,
    Caution,
    Critical,
}

impl PhaseCancellationRisk {
    pub fn diagnostic_label(self) -> &'static str {
        match self {
            Self::Safe => "安全：低频相位稳定，单声道兼容性良好",
            Self::Caution => "注意：低频存在相位偏移，建议检查立体声宽度",
            Self::Critical => "严重：低频存在明显反相，单声道折叠将发生严重相消",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoPhaseMeterConfig {
    pub sample_rate_hz: f32,
    pub correlation_window_ms: f32,
    pub low_band_crossover_hz: f32,
    pub silence_floor_dbfs: f32,
    pub low_phase_warn_threshold: f32,
    pub low_phase_critical_threshold: f32,
    pub cancellation_hold_ms: f32,
    pub goniometer_decimation: u16,
}

impl Default for StereoPhaseMeterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            correlation_window_ms: 300.0,
            low_band_crossover_hz: 150.0,
            silence_floor_dbfs: -60.0,
            low_phase_warn_threshold: 0.25,
            low_phase_critical_threshold: 0.0,
            cancellation_hold_ms: 80.0,
            goniometer_decimation: 4,
        }
    }
}

impl StereoPhaseMeterConfig {
    pub fn validate(&self) -> Result<(), StereoPhaseMeterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(StereoPhaseMeterError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.correlation_window_ms.is_finite()
            || self.correlation_window_ms < MIN_CORRELATION_WINDOW_MS
            || self.correlation_window_ms > MAX_CORRELATION_WINDOW_MS
        {
            return Err(StereoPhaseMeterError::InvalidCorrelationWindow {
                window_ms: self.correlation_window_ms,
            });
        }
        let max_safe_crossover = self.sample_rate_hz * 0.4;
        if !self.low_band_crossover_hz.is_finite()
            || self.low_band_crossover_hz < MIN_CROSSOVER_HZ
            || self.low_band_crossover_hz > MAX_CROSSOVER_HZ
            || self.low_band_crossover_hz >= max_safe_crossover
        {
            return Err(StereoPhaseMeterError::InvalidLowBandCrossover {
                crossover_hz: self.low_band_crossover_hz,
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.silence_floor_dbfs.is_finite()
            || self.silence_floor_dbfs < MIN_SILENCE_FLOOR_DBFS
            || self.silence_floor_dbfs > MAX_SILENCE_FLOOR_DBFS
        {
            return Err(StereoPhaseMeterError::InvalidSilenceFloor {
                silence_floor_dbfs: self.silence_floor_dbfs,
            });
        }
        if !self.low_phase_warn_threshold.is_finite()
            || !self.low_phase_critical_threshold.is_finite()
            || self.low_phase_warn_threshold < -0.9
            || self.low_phase_warn_threshold > 0.95
            || self.low_phase_critical_threshold < -1.0
            || self.low_phase_critical_threshold > 0.85
            || self.low_phase_critical_threshold >= self.low_phase_warn_threshold
        {
            return Err(StereoPhaseMeterError::InvalidCancellationThresholds {
                warn_threshold: self.low_phase_warn_threshold,
                critical_threshold: self.low_phase_critical_threshold,
            });
        }
        if !self.cancellation_hold_ms.is_finite()
            || self.cancellation_hold_ms < MIN_HOLD_MS
            || self.cancellation_hold_ms > MAX_HOLD_MS
        {
            return Err(StereoPhaseMeterError::InvalidCancellationHold {
                hold_ms: self.cancellation_hold_ms,
            });
        }
        if self.goniometer_decimation < MIN_GONIOMETER_DECIMATION
            || self.goniometer_decimation > MAX_GONIOMETER_DECIMATION
        {
            return Err(StereoPhaseMeterError::InvalidGoniometerDecimation {
                decimation: self.goniometer_decimation,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GoniometerPoint {
    pub side_x: f32,
    pub mid_y: f32,
    pub magnitude: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoPhaseTelemetrySnapshot {
    pub full_band_correlation: f32,
    pub low_band_correlation: f32,
    pub high_band_correlation: f32,
    pub min_full_band_correlation: f32,
    pub min_low_band_correlation: f32,
    pub lr_balance: f32,
    pub lr_balance_db: f32,
    pub ms_width_ratio: f32,
    pub ms_side_to_mid_db: f32,
    pub low_band_ms_width_ratio: f32,
    pub low_band_mono_loss_db: f32,
    pub full_band_level_dbfs: f32,
    pub low_band_level_dbfs: f32,
    pub is_silence_gated: bool,
    pub is_low_band_silence_gated: bool,
    pub low_band_risk: PhaseCancellationRisk,
    pub low_band_cancellation_events: u64,
    pub processed_frames: u64,
    pub goniometer_valid_points: u16,
}

impl StereoPhaseTelemetrySnapshot {
    pub fn diagnostic_summary(&self) -> &'static str {
        if self.is_silence_gated {
            return "静音门限保护中：当前信号低于底噪阈值，相位与平衡读数保持稳定";
        }
        if self.low_band_risk == PhaseCancellationRisk::Critical {
            return "严重告警：低频段存在严重反相，单声道折叠将引发明显能量相消";
        }
        if self.full_band_correlation < 0.0 {
            return "警告：全频段相位相关度为负值，立体声存在反相抵消风险";
        }
        if self.low_band_risk == PhaseCancellationRisk::Caution {
            return "提示：低频段立体声偏宽，建议适当收窄低频单声道聚焦度";
        }
        "正常：全频段与低频段相位一致，立体声场与单声道兼容性良好"
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * PI_F64 * cutoff_hz / sample_rate_hz;
        let (cos_w, sin_w) = cos_sin_f64(omega);
        let alpha = sin_w / (2.0 * INV_SQRT_2);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (0.5 * one_minus_cos) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (0.5 * one_minus_cos) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn butterworth_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * PI_F64 * cutoff_hz / sample_rate_hz;
        let (cos_w, sin_w) = cos_sin_f64(omega);
        let alpha = sin_w / (2.0 * INV_SQRT_2);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (0.5 * one_plus_cos) * inv_a0,
            b1: -one_plus_cos * inv_a0,
            b2: (0.5 * one_plus_cos) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, coeffs: &BiquadCoeffs) -> f64 {
        let out = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * out + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * out;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4StereoCrossover {
    lp_coeffs: BiquadCoeffs,
    hp_coeffs: BiquadCoeffs,
    lp_left_stage1: BiquadState,
    lp_left_stage2: BiquadState,
    lp_right_stage1: BiquadState,
    lp_right_stage2: BiquadState,
    hp_left_stage1: BiquadState,
    hp_left_stage2: BiquadState,
    hp_right_stage1: BiquadState,
    hp_right_stage2: BiquadState,
}

impl Lr4StereoCrossover {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            lp_coeffs: BiquadCoeffs::butterworth_lowpass(cutoff_hz, sample_rate_hz),
            hp_coeffs: BiquadCoeffs::butterworth_highpass(cutoff_hz, sample_rate_hz),
            lp_left_stage1: BiquadState::default(),
            lp_left_stage2: BiquadState::default(),
            lp_right_stage1: BiquadState::default(),
            lp_right_stage2: BiquadState::default(),
            hp_left_stage1: BiquadState::default(),
            hp_left_stage2: BiquadState::default(),
            hp_right_stage1: BiquadState::default(),
            hp_right_stage2: BiquadState::default(),
        }
    }

    fn reset(&mut self) {
        self.lp_left_stage1.reset();
        self.lp_left_stage2.reset();
        self.lp_right_stage1.reset();
        self.lp_right_stage2.reset();
        self.hp_left_stage1.reset();
        self.hp_left_stage2.reset();
        self.hp_right_stage1.reset();
        self.hp_right_stage2.reset();
    }

    fn split(&mut self, left: f64, right: f64) -> ((f64, f64), (f64, f64)) {
        let low_l_1 = self.lp_left_stage1.process(left, &self.lp_coeffs);
        let low_l = self.lp_left_stage2.process(low_l_1, &self.lp_coeffs);
        let low_r_1 = self.lp_right_stage1.process(right, &self.lp_coeffs);
        let low_r = self.lp_right_stage2.process(low_r_1, &self.lp_coeffs);

        let high_l_1 = self.hp_left_stage1.process(left, &self.hp_coeffs);
        let high_l = self.hp_left_stage2.process(high_l_1, &self.hp_coeffs);
        let high_r_1 = self.hp_right_stage1.process(right, &self.hp_coeffs);
        let high_r = self.hp_right_stage2.process(high_r_1, &self.hp_coeffs);

        ((low_l, low_r), (high_l, high_r))
    }
}

#[derive(Debug, Clone, Copy)]
struct BandCorrelationAccumulator {
    alpha: f64,
    one_minus_alpha: f64,
    silence_power_threshold: f64,
    silence_floor_dbfs: f64,
    energy_ll: f64,
    energy_rr: f64,
    cross_lr: f64,
    energy_mid: f64,
    energy_side: f64,
    held_correlation: f32,
    held_lr_balance: f32,
    held_lr_balance_db: f32,
    held_ms_width_ratio: f32,
    held_ms_side_to_mid_db: f32,
    held_mono_loss_db: f32,
    min_correlation: f32,
    has_active_reading: bool,
    is_silence_gated: bool,
    level_dbfs: f32,
}

impl BandCorrelationAccumulator {
    fn new(window_ms: f64, sample_rate_hz: f64, silence_floor_dbfs: f64) -> Self {
        let tau_samples = (window_ms * 0.001) * sample_rate_hz;
        let alpha = if tau_samples > 1.0 {
            exp_f64(-1.0 / tau_samples)
        } else {
            0.0
        };
        let silence_power_threshold = pow10_f64(silence_floor_dbfs / 10.0);
        Self {
            alpha,
            one_minus_alpha: 1.0 - alpha,
            silence_power_threshold,
            silence_floor_dbfs,
            energy_ll: 0.0,
            energy_rr: 0.0,
            cross_lr: 0.0,
            energy_mid: 0.0,
            energy_side: 0.0,
            held_correlation: 0.0,
            held_lr_balance: 0.0,
            held_lr_balance_db: 0.0,
            held_ms_width_ratio: 0.0,
            held_ms_side_to_mid_db: -MAX_DISPLAY_DB_SPAN as f32,
            held_mono_loss_db: 0.0,
            min_correlation: 1.0,
            has_active_reading: false,
            is_silence_gated: true,
            level_dbfs: silence_floor_dbfs as f32,
        }
    }

    fn reset(&mut self) {
        self.energy_ll = 0.0;
        self.energy_rr = 0.0;
        self.cross_lr = 0.0;
        self.energy_mid = 0.0;
        self.energy_side = 0.0;
        self.held_correlation = 0.0;
        self.held_lr_balance = 0.0;
        self.held_lr_balance_db = 0.0;
        self.held_ms_width_ratio = 0.0;
        self.held_ms_side_to_mid_db = -MAX_DISPLAY_DB_SPAN as f32;
        self.held_mono_loss_db = 0.0;
        self.min_correlation = 1.0;
        self.has_active_reading = false;
        self.is_silence_gated = true;
        self.level_dbfs = self.silence_floor_dbfs as f32;
    }

    fn reset_peak_hold(&mut self) {
        self.min_correlation = if self.has_active_reading {
            self.held_correlation
        } else {
            1.0
        };
    }

    fn update(&mut self, left: f64, right: f64) {
        let mid = 0.5 * (left + right);
        let side = 0.5 * (left - right);

        self.energy_ll =
            flush_denormal(self.alpha * self.energy_ll + self.one_minus_alpha * (left * left));
        self.energy_rr =
            flush_denormal(self.alpha * self.energy_rr + self.one_minus_alpha * (right * right));
        self.cross_lr =
            flush_denormal(self.alpha * self.cross_lr + self.one_minus_alpha * (left * right));
        self.energy_mid =
            flush_denormal(self.alpha * self.energy_mid + self.one_minus_alpha * (mid * mid));
        self.energy_side =
            flush_denormal(self.alpha * self.energy_side + self.one_minus_alpha * (side * side));

        let stereo_power = 0.5 * (self.energy_ll + self.energy_rr);
        self.level_dbfs = power_to_dbfs(stereo_power, self.silence_floor_dbfs);

        if stereo_power < self.silence_power_threshold {
            self.is_silence_gated = true;
            return;
        }

        self.is_silence_gated = false;
        self.has_active_reading = true;

        let denom_sq = self.energy_ll * self.energy_rr;
        let single_side_floor =
            self.silence_power_threshold * self.silence_power_threshold * 1.0e-4;
        let correlation = if denom_sq > single_side_floor {
            let denom = sqrt_f64(denom_sq);
            clamp_f64(self.cross_lr / denom, -1.0, 1.0)
        } else {
            0.0
        };
        let corr_f32 = correlation as f32;
        self.held_correlation = corr_f32;
        if corr_f32 < self.min_correlation {
            self.min_correlation = corr_f32;
        }

        let total_lr = self.energy_ll + self.energy_rr;
        let balance = if total_lr > RATIO_EPSILON {
            clamp_f64((self.energy_rr - self.energy_ll) / total_lr, -1.0, 1.0)
        } else {
            0.0
        };
        self.held_lr_balance = balance as f32;
        self.held_lr_balance_db = ratio_to_clamped_db(self.energy_rr, self.energy_ll);

        let total_ms = self.energy_mid + self.energy_side;
        let width_ratio = if total_ms > RATIO_EPSILON {
            clamp_f64(self.energy_side / total_ms, 0.0, 1.0)
        } else {
            0.0
        };
        self.held_ms_width_ratio = width_ratio as f32;
        self.held_ms_side_to_mid_db = ratio_to_clamped_db(self.energy_side, self.energy_mid);

        let mono_retention = if total_ms > RATIO_EPSILON {
            clamp_f64(self.energy_mid / total_ms, 1.0e-6, 1.0)
        } else {
            1.0
        };
        let mono_loss = clamp_f64(-10.0 * log10_f64(mono_retention), 0.0, MAX_DISPLAY_DB_SPAN);
        self.held_mono_loss_db = mono_loss as f32;
    }
}

#[derive(Debug, Clone)]
pub struct StereoPhaseMeterDsp {
    config: StereoPhaseMeterConfig,
    crossover: Lr4StereoCrossover,
    full_band: BandCorrelationAccumulator,
    low_band: BandCorrelationAccumulator,
    high_band: BandCorrelationAccumulator,
    hold_target_frames: u64,
    caution_streak_frames: u64,
    critical_streak_frames: u64,
    low_band_risk: PhaseCancellationRisk,
    low_band_cancellation_events: u64,
    processed_frames: u64,
    decimation_counter: u16,
    goniometer_ring: [GoniometerPoint; GONIOMETER_RING_CAPACITY],
    goniometer_write_index: usize,
    goniometer_valid_points: u16,
}

impl StereoPhaseMeterDsp {
    pub fn new(config: StereoPhaseMeterConfig) -> Result<Self, StereoPhaseMeterError> {
        config.validate()?;
        let sample_rate = config.sample_rate_hz as f64;
        let window_ms = config.correlation_window_ms as f64;
        let silence_floor_dbfs = config.silence_floor_dbfs as f64;
        let crossover_hz = config.low_band_crossover_hz as f64;
        let hold_frames_f64 = (config.cancellation_hold_ms as f64 * 0.001) * sample_rate;
        let hold_target_frames = if hold_frames_f64 < 1.0 {
            1
        } else {
            hold_frames_f64 as u64
        };

        Ok(Self {
            config,
            crossover: Lr4StereoCrossover::new(crossover_hz, sample_rate),
            full_band: BandCorrelationAccumulator::new(window_ms, sample_rate, silence_floor_dbfs),
            low_band: BandCorrelationAccumulator::new(window_ms, sample_rate, silence_floor_dbfs),
            high_band: BandCorrelationAccumulator::new(window_ms, sample_rate, silence_floor_dbfs),
            hold_target_frames,
            caution_streak_frames: 0,
            critical_streak_frames: 0,
            low_band_risk: PhaseCancellationRisk::Safe,
            low_band_cancellation_events: 0,
            processed_frames: 0,
            decimation_counter: 0,
            goniometer_ring: [GoniometerPoint::default(); GONIOMETER_RING_CAPACITY],
            goniometer_write_index: 0,
            goniometer_valid_points: 0,
        })
    }

    pub fn config(&self) -> StereoPhaseMeterConfig {
        self.config
    }

    pub fn reconfigure(
        &mut self,
        config: StereoPhaseMeterConfig,
    ) -> Result<(), StereoPhaseMeterError> {
        let fresh = Self::new(config)?;
        *self = fresh;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        self.full_band.reset();
        self.low_band.reset();
        self.high_band.reset();
        self.caution_streak_frames = 0;
        self.critical_streak_frames = 0;
        self.low_band_risk = PhaseCancellationRisk::Safe;
        self.low_band_cancellation_events = 0;
        self.processed_frames = 0;
        self.decimation_counter = 0;
        self.goniometer_ring = [GoniometerPoint::default(); GONIOMETER_RING_CAPACITY];
        self.goniometer_write_index = 0;
        self.goniometer_valid_points = 0;
    }

    pub fn reset_peak_holds(&mut self) {
        self.full_band.reset_peak_hold();
        self.low_band.reset_peak_hold();
        self.high_band.reset_peak_hold();
    }

    pub fn process_frame(&mut self, left: f32, right: f32) {
        let l = sanitize_sample(left);
        let r = sanitize_sample(right);

        self.full_band.update(l, r);
        let ((low_l, low_r), (high_l, high_r)) = self.crossover.split(l, r);
        self.low_band.update(low_l, low_r);
        self.high_band.update(high_l, high_r);

        self.update_low_band_cancellation_risk();
        self.push_goniometer_sample(l, r);
        self.processed_frames = self.processed_frames.saturating_add(1);
    }

    pub fn process_stereo_block(
        &mut self,
        left: &[f32],
        right: &[f32],
    ) -> Result<StereoPhaseTelemetrySnapshot, StereoPhaseMeterError> {
        if left.len() != right.len() {
            return Err(StereoPhaseMeterError::ChannelLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        let mut idx = 0;
        while idx < left.len() {
            self.process_frame(left[idx], right[idx]);
            idx += 1;
        }
        Ok(self.snapshot())
    }

    pub fn process_interleaved_block(
        &mut self,
        interleaved: &[f32],
    ) -> Result<StereoPhaseTelemetrySnapshot, StereoPhaseMeterError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(StereoPhaseMeterError::InterleavedLengthNotEven {
                len: interleaved.len(),
            });
        }
        let mut idx = 0;
        while idx < interleaved.len() {
            self.process_frame(interleaved[idx], interleaved[idx + 1]);
            idx += 2;
        }
        Ok(self.snapshot())
    }

    pub fn snapshot(&self) -> StereoPhaseTelemetrySnapshot {
        StereoPhaseTelemetrySnapshot {
            full_band_correlation: self.full_band.held_correlation,
            low_band_correlation: self.low_band.held_correlation,
            high_band_correlation: self.high_band.held_correlation,
            min_full_band_correlation: if self.full_band.has_active_reading {
                self.full_band.min_correlation
            } else {
                0.0
            },
            min_low_band_correlation: if self.low_band.has_active_reading {
                self.low_band.min_correlation
            } else {
                0.0
            },
            lr_balance: self.full_band.held_lr_balance,
            lr_balance_db: self.full_band.held_lr_balance_db,
            ms_width_ratio: self.full_band.held_ms_width_ratio,
            ms_side_to_mid_db: self.full_band.held_ms_side_to_mid_db,
            low_band_ms_width_ratio: self.low_band.held_ms_width_ratio,
            low_band_mono_loss_db: self.low_band.held_mono_loss_db,
            full_band_level_dbfs: self.full_band.level_dbfs,
            low_band_level_dbfs: self.low_band.level_dbfs,
            is_silence_gated: self.full_band.is_silence_gated,
            is_low_band_silence_gated: self.low_band.is_silence_gated,
            low_band_risk: self.low_band_risk,
            low_band_cancellation_events: self.low_band_cancellation_events,
            processed_frames: self.processed_frames,
            goniometer_valid_points: self.goniometer_valid_points,
        }
    }

    pub fn copy_goniometer_points(&self, out: &mut [GoniometerPoint]) -> usize {
        let valid = self.goniometer_valid_points as usize;
        let count = if out.len() < valid { out.len() } else { valid };
        if count == 0 {
            return 0;
        }
        let start_offset = if valid == GONIOMETER_RING_CAPACITY {
            (self.goniometer_write_index + (valid - count)) % GONIOMETER_RING_CAPACITY
        } else {
            valid - count
        };
        let mut i = 0;
        while i < count {
            let ring_idx = (start_offset + i) % GONIOMETER_RING_CAPACITY;
            out[i] = self.goniometer_ring[ring_idx];
            i += 1;
        }
        count
    }

    fn update_low_band_cancellation_risk(&mut self) {
        if self.low_band.is_silence_gated {
            self.caution_streak_frames = 0;
            self.critical_streak_frames = 0;
            self.low_band_risk = PhaseCancellationRisk::Safe;
            return;
        }

        let corr = self.low_band.held_correlation;
        let prev_risk = self.low_band_risk;

        if corr <= self.config.low_phase_critical_threshold {
            self.critical_streak_frames = self.critical_streak_frames.saturating_add(1);
            self.caution_streak_frames = self.caution_streak_frames.saturating_add(1);
            if self.critical_streak_frames >= self.hold_target_frames {
                self.low_band_risk = PhaseCancellationRisk::Critical;
                if prev_risk != PhaseCancellationRisk::Critical {
                    self.low_band_cancellation_events =
                        self.low_band_cancellation_events.saturating_add(1);
                }
            } else if self.caution_streak_frames >= self.hold_target_frames
                && self.low_band_risk == PhaseCancellationRisk::Safe
            {
                self.low_band_risk = PhaseCancellationRisk::Caution;
            }
        } else if corr <= self.config.low_phase_warn_threshold {
            self.critical_streak_frames = 0;
            self.caution_streak_frames = self.caution_streak_frames.saturating_add(1);
            if self.caution_streak_frames >= self.hold_target_frames {
                self.low_band_risk = PhaseCancellationRisk::Caution;
            }
        } else {
            self.critical_streak_frames = 0;
            self.caution_streak_frames = 0;
            self.low_band_risk = PhaseCancellationRisk::Safe;
        }
    }

    fn push_goniometer_sample(&mut self, left: f64, right: f64) {
        if self.decimation_counter == 0 {
            let side_x = ((left - right) * INV_SQRT_2) as f32;
            let mid_y = ((left + right) * INV_SQRT_2) as f32;
            let magnitude = sqrt_f64(left * left + right * right) as f32;
            self.goniometer_ring[self.goniometer_write_index] = GoniometerPoint {
                side_x,
                mid_y,
                magnitude,
            };
            self.goniometer_write_index =
                (self.goniometer_write_index + 1) % GONIOMETER_RING_CAPACITY;
            if (self.goniometer_valid_points as usize) < GONIOMETER_RING_CAPACITY {
                self.goniometer_valid_points += 1;
            }
        }
        self.decimation_counter += 1;
        if self.decimation_counter >= self.config.goniometer_decimation {
            self.decimation_counter = 0;
        }
    }
}

fn sanitize_sample(sample: f32) -> f64 {
    if !sample.is_finite() {
        return 0.0;
    }
    let val = sample as f64;
    if abs_f64(val) < DENORMAL_FLOOR {
        0.0
    } else {
        val
    }
}

fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || abs_f64(value) < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn abs_f64(value: f64) -> f64 {
    f64::from_bits(value.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + (1023_u64 << 51);
    let mut guess = f64::from_bits(approx_bits);
    let mut iter = 0;
    while iter < 6 {
        guess = 0.5 * (guess + x / guess);
        iter += 1;
    }
    guess
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { 0.0 } else { f64::MAX };
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let scaled = x / LN_2_F64;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((1023_i64 + k) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let mut exponent = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52);
    let mut m = f64::from_bits(mantissa_bits);
    if m > 1.4142135623730951 {
        m *= 0.5;
        exponent += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = 0.0;
    let mut denom = 1.0;
    let mut i = 0;
    while i < 9 {
        sum += power / denom;
        power *= t2;
        denom += 2.0;
        i += 1;
    }
    2.0 * sum + (exponent as f64) * LN_2_F64
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10_F64
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10_F64)
}

fn cos_sin_f64(angle: f64) -> (f64, f64) {
    let two_pi = 2.0 * PI_F64;
    let turns = (angle / two_pi) as i64;
    let mut x = angle - (turns as f64) * two_pi;
    while x > PI_F64 {
        x -= two_pi;
    }
    while x < -PI_F64 {
        x += two_pi;
    }
    let x2 = x * x;
    let mut cos_term = 1.0;
    let mut cos_sum = 1.0;
    let mut sin_term = x;
    let mut sin_sum = x;
    let mut n = 1;
    while n <= 8 {
        let k2 = (2 * n) as f64;
        cos_term = -cos_term * x2 / ((k2 - 1.0) * k2);
        cos_sum += cos_term;
        sin_term = -sin_term * x2 / (k2 * (k2 + 1.0));
        sin_sum += sin_term;
        n += 1;
    }
    (cos_sum, sin_sum)
}

fn power_to_dbfs(power: f64, floor_db: f64) -> f32 {
    if power <= RATIO_EPSILON {
        return floor_db as f32;
    }
    let db = 10.0 * log10_f64(power);
    clamp_f64(db, floor_db, 12.0) as f32
}

fn ratio_to_clamped_db(num: f64, den: f64) -> f32 {
    if num <= RATIO_EPSILON && den <= RATIO_EPSILON {
        return 0.0;
    }
    if num <= RATIO_EPSILON {
        return -MAX_DISPLAY_DB_SPAN as f32;
    }
    if den <= RATIO_EPSILON {
        return MAX_DISPLAY_DB_SPAN as f32;
    }
    let db = 10.0 * log10_f64(num / den);
    clamp_f64(db, -MAX_DISPLAY_DB_SPAN, MAX_DISPLAY_DB_SPAN) as f32
}
