use core::error::Error;
use core::f64::consts::{FRAC_1_SQRT_2, PI};
use core::fmt;

pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MIN_WINDOW_MS: u32 = 10;
pub const MAX_WINDOW_MS: u32 = 10_000;
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_WINDOW_MS: u32 = 300;
pub const DEFAULT_LOW_CROSSOVER_HZ: f64 = 120.0;
pub const DEFAULT_HIGH_CROSSOVER_HZ: f64 = 2_000.0;
pub const DENORMAL_FLUSH_THRESHOLD_F32: f32 = 1.0e-30;
pub const DENORMAL_FLUSH_THRESHOLD_F64: f64 = 1.0e-300;
pub const MIN_DB_FLOOR: f64 = -120.0;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
pub const MAX_BANDS: usize = 3;
pub const MAX_ALERTS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PhaseMonoError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidWindowMs {
        window_ms: u32,
    },
    InvalidCrossoverFreq {
        low_hz: f64,
        high_hz: f64,
        nyquist_hz: f64,
    },
    InvalidCorrelationThreshold {
        value: f64,
    },
    InvalidSideRatioThreshold {
        value: f64,
    },
    InvalidBalanceThreshold {
        value: f64,
    },
    InvalidEnergyFloorDb {
        value: f64,
    },
    ChannelLengthMismatch {
        left_len: usize,
        right_len: usize,
    },
    OddInterleavedLength {
        len: usize,
    },
}

impl fmt::Display for PhaseMonoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { rate_hz } => write!(
                f,
                "采样率无效：{rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz"
            ),
            Self::InvalidWindowMs { window_ms } => write!(
                f,
                "统计窗口时长无效：{window_ms} ms，允许范围为 {MIN_WINDOW_MS} 至 {MAX_WINDOW_MS} ms"
            ),
            Self::InvalidCrossoverFreq {
                low_hz,
                high_hz,
                nyquist_hz,
            } => write!(
                f,
                "分频点无效：低频={low_hz:.2} Hz，高频={high_hz:.2} Hz，须满足 20 Hz <= 低频 < 高频 < 奈奎斯特频率({nyquist_hz:.2} Hz)"
            ),
            Self::InvalidCorrelationThreshold { value } => {
                write!(
                    f,
                    "相位相关性阈值无效：{value:.4}，须为 [-1.0, 1.0] 内的有限值"
                )
            }
            Self::InvalidSideRatioThreshold { value } => {
                write!(
                    f,
                    "侧声场能量比阈值无效：{value:.4}，须为 [0.0, 1.0] 内的有限值"
                )
            }
            Self::InvalidBalanceThreshold { value } => {
                write!(
                    f,
                    "左右声道失衡阈值无效：{value:.4}，须为 (0.0, 1.0] 内的有限值"
                )
            }
            Self::InvalidEnergyFloorDb { value } => {
                write!(
                    f,
                    "有效能量门限无效：{value:.2} dB，须为 [-120.0, 0.0] 内的有限值"
                )
            }
            Self::ChannelLengthMismatch {
                left_len,
                right_len,
            } => write!(
                f,
                "左右声道缓冲长度不一致：左声道 {left_len} 采样，右声道 {right_len} 采样"
            ),
            Self::OddInterleavedLength { len } => {
                write!(f, "交错立体声缓冲长度必须为偶数，当前长度为 {len}")
            }
        }
    }
}

impl Error for PhaseMonoError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BandId {
    Low = 0,
    Mid = 1,
    High = 2,
}

impl BandId {
    pub const ALL: [Self; MAX_BANDS] = [Self::Low, Self::Mid, Self::High];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低频段(<120Hz)",
            Self::Mid => "中频段",
            Self::High => "高频段",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompatVerdict {
    Pass = 0,
    Warn = 1,
    Fail = 2,
}

impl CompatVerdict {
    pub const fn is_blocking(self) -> bool {
        matches!(self, Self::Fail)
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => "通过",
            Self::Warn => "警告",
            Self::Fail => "阻断",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompatAlertKind {
    LowBandPhaseWarning = 0,
    LowBandMonoCancellation = 1,
    MidBandPhaseWarning = 2,
    HighBandPhaseWarning = 3,
    WideStereoImbalance = 4,
    GlobalAntiPhase = 5,
}

impl CompatAlertKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::LowBandPhaseWarning => "低频相位相关性偏低预警",
            Self::LowBandMonoCancellation => "低频单声道折叠严重抵消",
            Self::MidBandPhaseWarning => "中频相位相关性偏低预警",
            Self::HighBandPhaseWarning => "高频相位相关性偏低预警",
            Self::WideStereoImbalance => "宽声场能量失衡",
            Self::GlobalAntiPhase => "全频反相抵消告警",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseMonoConfig {
    pub sample_rate_hz: u32,
    pub window_ms: u32,
    pub low_crossover_hz: f64,
    pub high_crossover_hz: f64,
    pub global_warn_corr: f64,
    pub global_fail_corr: f64,
    pub low_band_warn_corr: f64,
    pub low_band_fail_corr: f64,
    pub side_ratio_warn: f64,
    pub lr_balance_warn: f64,
    pub energy_floor_db: f64,
}

impl Default for PhaseMonoConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            window_ms: DEFAULT_WINDOW_MS,
            low_crossover_hz: DEFAULT_LOW_CROSSOVER_HZ,
            high_crossover_hz: DEFAULT_HIGH_CROSSOVER_HZ,
            global_warn_corr: 0.25,
            global_fail_corr: -0.1,
            low_band_warn_corr: 0.3,
            low_band_fail_corr: 0.0,
            side_ratio_warn: 0.65,
            lr_balance_warn: 0.5,
            energy_floor_db: -60.0,
        }
    }
}

impl PhaseMonoConfig {
    pub fn with_sample_rate(sample_rate_hz: u32) -> Result<Self, PhaseMonoError> {
        let cfg = Self {
            sample_rate_hz,
            ..Self::default()
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), PhaseMonoError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(PhaseMonoError::InvalidSampleRate {
                rate_hz: self.sample_rate_hz,
            });
        }
        if self.window_ms < MIN_WINDOW_MS || self.window_ms > MAX_WINDOW_MS {
            return Err(PhaseMonoError::InvalidWindowMs {
                window_ms: self.window_ms,
            });
        }
        let nyquist_hz = f64::from(self.sample_rate_hz) * 0.5;
        if !self.low_crossover_hz.is_finite()
            || !self.high_crossover_hz.is_finite()
            || self.low_crossover_hz < 20.0
            || self.low_crossover_hz >= self.high_crossover_hz
            || self.high_crossover_hz >= nyquist_hz
        {
            return Err(PhaseMonoError::InvalidCrossoverFreq {
                low_hz: self.low_crossover_hz,
                high_hz: self.high_crossover_hz,
                nyquist_hz,
            });
        }
        for corr in [
            self.global_warn_corr,
            self.global_fail_corr,
            self.low_band_warn_corr,
            self.low_band_fail_corr,
        ] {
            if !corr.is_finite() || !(-1.0..=1.0).contains(&corr) {
                return Err(PhaseMonoError::InvalidCorrelationThreshold { value: corr });
            }
        }
        if !self.side_ratio_warn.is_finite() || !(0.0..=1.0).contains(&self.side_ratio_warn) {
            return Err(PhaseMonoError::InvalidSideRatioThreshold {
                value: self.side_ratio_warn,
            });
        }
        if !self.lr_balance_warn.is_finite()
            || self.lr_balance_warn <= 0.0
            || self.lr_balance_warn > 1.0
        {
            return Err(PhaseMonoError::InvalidBalanceThreshold {
                value: self.lr_balance_warn,
            });
        }
        if !self.energy_floor_db.is_finite()
            || !(MIN_DB_FLOOR..=0.0).contains(&self.energy_floor_db)
        {
            return Err(PhaseMonoError::InvalidEnergyFloorDb {
                value: self.energy_floor_db,
            });
        }
        Ok(())
    }

    pub fn window_frames(&self) -> u64 {
        let frames = (u64::from(self.sample_rate_hz) * u64::from(self.window_ms) + 500) / 1_000;
        if frames == 0 { 1 } else { frames }
    }

    pub fn energy_floor_linear(&self) -> f64 {
        10.0_f64.powf(self.energy_floor_db * 0.1)
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut h = FNV1A_64_OFFSET_BASIS;
        h = fnv1a_update_u32(h, self.sample_rate_hz);
        h = fnv1a_update_u32(h, self.window_ms);
        h = fnv1a_update_f64(h, self.low_crossover_hz);
        h = fnv1a_update_f64(h, self.high_crossover_hz);
        h = fnv1a_update_f64(h, self.global_warn_corr);
        h = fnv1a_update_f64(h, self.global_fail_corr);
        h = fnv1a_update_f64(h, self.low_band_warn_corr);
        h = fnv1a_update_f64(h, self.low_band_fail_corr);
        h = fnv1a_update_f64(h, self.side_ratio_warn);
        h = fnv1a_update_f64(h, self.lr_balance_warn);
        fnv1a_update_f64(h, self.energy_floor_db)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SanitizeStats {
    pub nan_count: u64,
    pub inf_count: u64,
    pub denormal_count: u64,
}

impl SanitizeStats {
    pub const fn total_events(self) -> u64 {
        self.nan_count + self.inf_count + self.denormal_count
    }

    fn digest_into(self, mut h: u64) -> u64 {
        h = fnv1a_update_u64(h, self.nan_count);
        h = fnv1a_update_u64(h, self.inf_count);
        fnv1a_update_u64(h, self.denormal_count)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandMetrics {
    pub band: BandId,
    pub frames: u64,
    pub active: bool,
    pub correlation: f64,
    pub mid_energy: f64,
    pub side_energy: f64,
    pub side_ratio: f64,
    pub lr_balance: f64,
    pub mono_loss_db: f64,
    pub cancellation_ratio: f64,
    pub verdict: CompatVerdict,
}

impl BandMetrics {
    fn digest_into(self, mut h: u64) -> u64 {
        h = fnv1a_update_u8(h, self.band as u8);
        h = fnv1a_update_u64(h, self.frames);
        h = fnv1a_update_u8(h, u8::from(self.active));
        h = fnv1a_update_f64(h, self.correlation);
        h = fnv1a_update_f64(h, self.mid_energy);
        h = fnv1a_update_f64(h, self.side_energy);
        h = fnv1a_update_f64(h, self.side_ratio);
        h = fnv1a_update_f64(h, self.lr_balance);
        h = fnv1a_update_f64(h, self.mono_loss_db);
        h = fnv1a_update_f64(h, self.cancellation_ratio);
        fnv1a_update_u8(h, self.verdict as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowSnapshot {
    pub window_index: u64,
    pub frames: u64,
    pub active: bool,
    pub correlation: f64,
    pub mid_energy: f64,
    pub side_energy: f64,
    pub side_ratio: f64,
    pub lr_balance: f64,
    pub mono_loss_db: f64,
    pub cancellation_ratio: f64,
    pub low_band_correlation: f64,
    pub low_band_mono_loss_db: f64,
    pub low_band_phase_warning: bool,
    pub wide_stereo_imbalance: bool,
    pub verdict: CompatVerdict,
    pub bands: [BandMetrics; MAX_BANDS],
}

impl WindowSnapshot {
    pub fn digest_fnv1a64(&self) -> u64 {
        let mut h = FNV1A_64_OFFSET_BASIS;
        h = fnv1a_update_u64(h, self.window_index);
        h = fnv1a_update_u64(h, self.frames);
        h = fnv1a_update_u8(h, u8::from(self.active));
        h = fnv1a_update_f64(h, self.correlation);
        h = fnv1a_update_f64(h, self.mid_energy);
        h = fnv1a_update_f64(h, self.side_energy);
        h = fnv1a_update_f64(h, self.side_ratio);
        h = fnv1a_update_f64(h, self.lr_balance);
        h = fnv1a_update_f64(h, self.mono_loss_db);
        h = fnv1a_update_f64(h, self.cancellation_ratio);
        h = fnv1a_update_f64(h, self.low_band_correlation);
        h = fnv1a_update_f64(h, self.low_band_mono_loss_db);
        h = fnv1a_update_u8(h, u8::from(self.low_band_phase_warning));
        h = fnv1a_update_u8(h, u8::from(self.wide_stereo_imbalance));
        h = fnv1a_update_u8(h, self.verdict as u8);
        for band in self.bands {
            h = band.digest_into(h);
        }
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlertList {
    pub items: [Option<CompatAlertKind>; MAX_ALERTS],
    pub count: usize,
}

impl AlertList {
    pub const fn empty() -> Self {
        Self {
            items: [None; MAX_ALERTS],
            count: 0,
        }
    }

    pub fn push(&mut self, kind: CompatAlertKind) {
        if self.contains(kind) {
            return;
        }
        if self.count < MAX_ALERTS {
            self.items[self.count] = Some(kind);
            self.count += 1;
        }
    }

    pub fn contains(&self, kind: CompatAlertKind) -> bool {
        let mut idx = 0;
        while idx < self.count {
            if self.items[idx] == Some(kind) {
                return true;
            }
            idx += 1;
        }
        false
    }

    fn digest_into(&self, mut h: u64) -> u64 {
        h = fnv1a_update_u64(h, self.count as u64);
        let mut idx = 0;
        while idx < self.count {
            if let Some(kind) = self.items[idx] {
                h = fnv1a_update_u8(h, kind as u8);
            }
            idx += 1;
        }
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompatibilityReport {
    pub sample_rate_hz: u32,
    pub window_frames: u64,
    pub total_frames: u64,
    pub completed_windows: u64,
    pub warning_windows: u64,
    pub failing_windows: u64,
    pub correlation: f64,
    pub min_window_correlation: f64,
    pub mid_energy: f64,
    pub side_energy: f64,
    pub side_ratio: f64,
    pub side_to_mid_db: f64,
    pub lr_balance: f64,
    pub mono_loss_db: f64,
    pub worst_mono_loss_db: f64,
    pub cancellation_ratio: f64,
    pub low_band_phase_warning: bool,
    pub wide_stereo_imbalance: bool,
    pub anti_phase_detected: bool,
    pub verdict: CompatVerdict,
    pub bands: [BandMetrics; MAX_BANDS],
    pub alerts: AlertList,
    pub sanitize: SanitizeStats,
    pub fnv1a64_digest: u64,
}

impl CompatibilityReport {
    pub fn compute_digest(&self) -> u64 {
        let mut h = FNV1A_64_OFFSET_BASIS;
        h = fnv1a_update_u32(h, self.sample_rate_hz);
        h = fnv1a_update_u64(h, self.window_frames);
        h = fnv1a_update_u64(h, self.total_frames);
        h = fnv1a_update_u64(h, self.completed_windows);
        h = fnv1a_update_u64(h, self.warning_windows);
        h = fnv1a_update_u64(h, self.failing_windows);
        h = fnv1a_update_f64(h, self.correlation);
        h = fnv1a_update_f64(h, self.min_window_correlation);
        h = fnv1a_update_f64(h, self.mid_energy);
        h = fnv1a_update_f64(h, self.side_energy);
        h = fnv1a_update_f64(h, self.side_ratio);
        h = fnv1a_update_f64(h, self.side_to_mid_db);
        h = fnv1a_update_f64(h, self.lr_balance);
        h = fnv1a_update_f64(h, self.mono_loss_db);
        h = fnv1a_update_f64(h, self.worst_mono_loss_db);
        h = fnv1a_update_f64(h, self.cancellation_ratio);
        h = fnv1a_update_u8(h, u8::from(self.low_band_phase_warning));
        h = fnv1a_update_u8(h, u8::from(self.wide_stereo_imbalance));
        h = fnv1a_update_u8(h, u8::from(self.anti_phase_detected));
        h = fnv1a_update_u8(h, self.verdict as u8);
        for band in self.bands {
            h = band.digest_into(h);
        }
        h = self.alerts.digest_into(h);
        self.sanitize.digest_into(h)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct EnergyAccum {
    frames: u64,
    sum_ll: f64,
    sum_rr: f64,
    sum_lr: f64,
    sum_mm: f64,
    sum_ss: f64,
}

impl EnergyAccum {
    #[inline]
    fn push(&mut self, left: f64, right: f64) {
        self.frames += 1;
        self.sum_ll += left * left;
        self.sum_rr += right * right;
        self.sum_lr += left * right;
        let mid = (left + right) * FRAC_1_SQRT_2;
        let side = (left - right) * FRAC_1_SQRT_2;
        self.sum_mm += mid * mid;
        self.sum_ss += side * side;
    }

    #[inline]
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn metrics(self, band: BandId, cfg: &PhaseMonoConfig) -> BandMetrics {
        if self.frames == 0 {
            return BandMetrics {
                band,
                frames: 0,
                active: false,
                correlation: 0.0,
                mid_energy: 0.0,
                side_energy: 0.0,
                side_ratio: 0.0,
                lr_balance: 0.0,
                mono_loss_db: 0.0,
                cancellation_ratio: 0.0,
                verdict: CompatVerdict::Pass,
            };
        }
        let inv_n = 1.0 / (self.frames as f64);
        let mean_ll = flush_f64(self.sum_ll * inv_n);
        let mean_rr = flush_f64(self.sum_rr * inv_n);
        let mean_lr = flush_f64(self.sum_lr * inv_n);
        let mid_energy = flush_f64(self.sum_mm * inv_n);
        let side_energy = flush_f64(self.sum_ss * inv_n);
        let total_lr = flush_f64(mean_ll + mean_rr);
        let total_ms = flush_f64(mid_energy + side_energy);
        let floor = cfg.energy_floor_linear();
        let active = total_lr >= floor;
        if !active {
            return BandMetrics {
                band,
                frames: self.frames,
                active: false,
                correlation: 0.0,
                mid_energy,
                side_energy,
                side_ratio: 0.0,
                lr_balance: 0.0,
                mono_loss_db: 0.0,
                cancellation_ratio: 0.0,
                verdict: CompatVerdict::Pass,
            };
        }
        let correlation = compute_correlation(mean_ll, mean_rr, mean_lr);
        let side_ratio = if total_ms > 0.0 {
            clamp01(side_energy / total_ms)
        } else {
            0.0
        };
        let lr_balance = if total_lr > 0.0 {
            clamp_unit((mean_rr - mean_ll) / total_lr)
        } else {
            0.0
        };
        let mono_retention = if total_lr > 0.0 {
            clamp01(mid_energy / total_lr)
        } else {
            1.0
        };
        let cancellation_ratio = clamp01(1.0 - mono_retention);
        let mono_loss_db = ratio_to_db_clamped(mono_retention);
        let verdict = evaluate_band_verdict(band, correlation, cfg);
        BandMetrics {
            band,
            frames: self.frames,
            active: true,
            correlation,
            mid_energy,
            side_energy,
            side_ratio,
            lr_balance,
            mono_loss_db,
            cancellation_ratio,
            verdict,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn butterworth_lowpass(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let omega = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1 = (1.0 - cos_w) * inv_a0;
        let b0 = b1 * 0.5;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn butterworth_highpass(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let omega = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = (1.0 + cos_w) * 0.5 * inv_a0;
        Self {
            b0,
            b1: -(1.0 + cos_w) * inv_a0,
            b2: b0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, x: f64, c: BiquadCoeffs) -> f64 {
        let y = flush_f64(c.b0 * x + self.z1);
        self.z1 = flush_f64(c.b1 * x - c.a1 * y + self.z2);
        self.z2 = flush_f64(c.b2 * x - c.a2 * y);
        y
    }

    #[inline]
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Lr4Stage {
    s1: BiquadState,
    s2: BiquadState,
}

impl Lr4Stage {
    #[inline]
    fn process(&mut self, x: f64, c: BiquadCoeffs) -> f64 {
        let mid = self.s1.process(x, c);
        self.s2.process(mid, c)
    }

    #[inline]
    fn reset(&mut self) {
        self.s1.reset();
        self.s2.reset();
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct StereoThreeBandCrossover {
    low_lp: BiquadCoeffs,
    low_hp: BiquadCoeffs,
    high_lp: BiquadCoeffs,
    high_hp: BiquadCoeffs,
    low_l: Lr4Stage,
    low_r: Lr4Stage,
    low_hp_l: Lr4Stage,
    low_hp_r: Lr4Stage,
    mid_l: Lr4Stage,
    mid_r: Lr4Stage,
    high_l: Lr4Stage,
    high_r: Lr4Stage,
}

impl StereoThreeBandCrossover {
    fn new(cfg: &PhaseMonoConfig) -> Self {
        let sr = f64::from(cfg.sample_rate_hz);
        Self {
            low_lp: BiquadCoeffs::butterworth_lowpass(sr, cfg.low_crossover_hz),
            low_hp: BiquadCoeffs::butterworth_highpass(sr, cfg.low_crossover_hz),
            high_lp: BiquadCoeffs::butterworth_lowpass(sr, cfg.high_crossover_hz),
            high_hp: BiquadCoeffs::butterworth_highpass(sr, cfg.high_crossover_hz),
            low_l: Lr4Stage::default(),
            low_r: Lr4Stage::default(),
            low_hp_l: Lr4Stage::default(),
            low_hp_r: Lr4Stage::default(),
            mid_l: Lr4Stage::default(),
            mid_r: Lr4Stage::default(),
            high_l: Lr4Stage::default(),
            high_r: Lr4Stage::default(),
        }
    }

    #[inline]
    fn split(&mut self, left: f64, right: f64) -> [(f64, f64); MAX_BANDS] {
        let l_low = self.low_l.process(left, self.low_lp);
        let r_low = self.low_r.process(right, self.low_lp);
        let l_rem = self.low_hp_l.process(left, self.low_hp);
        let r_rem = self.low_hp_r.process(right, self.low_hp);
        let l_mid = self.mid_l.process(l_rem, self.high_lp);
        let r_mid = self.mid_r.process(r_rem, self.high_lp);
        let l_high = self.high_l.process(l_rem, self.high_hp);
        let r_high = self.high_r.process(r_rem, self.high_hp);
        [(l_low, r_low), (l_mid, r_mid), (l_high, r_high)]
    }

    fn reset(&mut self) {
        self.low_l.reset();
        self.low_r.reset();
        self.low_hp_l.reset();
        self.low_hp_r.reset();
        self.mid_l.reset();
        self.mid_r.reset();
        self.high_l.reset();
        self.high_r.reset();
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseMonoDetector {
    config: PhaseMonoConfig,
    window_frames: u64,
    crossover: StereoThreeBandCrossover,
    full_window: EnergyAccum,
    band_window: [EnergyAccum; MAX_BANDS],
    full_total: EnergyAccum,
    band_total: [EnergyAccum; MAX_BANDS],
    completed_windows: u64,
    warning_windows: u64,
    failing_windows: u64,
    min_window_correlation: f64,
    worst_mono_loss_db: f64,
    has_active_window: bool,
    last_window: Option<WindowSnapshot>,
    sanitize: SanitizeStats,
}

impl PhaseMonoDetector {
    pub fn new(config: PhaseMonoConfig) -> Result<Self, PhaseMonoError> {
        config.validate()?;
        let window_frames = config.window_frames();
        Ok(Self {
            crossover: StereoThreeBandCrossover::new(&config),
            config,
            window_frames,
            full_window: EnergyAccum::default(),
            band_window: [EnergyAccum::default(); MAX_BANDS],
            full_total: EnergyAccum::default(),
            band_total: [EnergyAccum::default(); MAX_BANDS],
            completed_windows: 0,
            warning_windows: 0,
            failing_windows: 0,
            min_window_correlation: 1.0,
            worst_mono_loss_db: 0.0,
            has_active_window: false,
            last_window: None,
            sanitize: SanitizeStats::default(),
        })
    }

    pub const fn config(&self) -> &PhaseMonoConfig {
        &self.config
    }

    pub const fn window_frames(&self) -> u64 {
        self.window_frames
    }

    pub const fn last_window(&self) -> Option<WindowSnapshot> {
        self.last_window
    }

    pub const fn sanitize_stats(&self) -> SanitizeStats {
        self.sanitize
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        self.full_window.reset();
        for band in &mut self.band_window {
            band.reset();
        }
        self.full_total.reset();
        for band in &mut self.band_total {
            band.reset();
        }
        self.completed_windows = 0;
        self.warning_windows = 0;
        self.failing_windows = 0;
        self.min_window_correlation = 1.0;
        self.worst_mono_loss_db = 0.0;
        self.has_active_window = false;
        self.last_window = None;
        self.sanitize = SanitizeStats::default();
    }

    #[inline]
    pub fn push_frame(&mut self, left: f32, right: f32) -> Option<WindowSnapshot> {
        let l = sanitize_f32(left, &mut self.sanitize);
        let r = sanitize_f32(right, &mut self.sanitize);
        self.full_window.push(l, r);
        self.full_total.push(l, r);
        let bands = self.crossover.split(l, r);
        let mut idx = 0;
        while idx < MAX_BANDS {
            let (bl, br) = bands[idx];
            self.band_window[idx].push(bl, br);
            self.band_total[idx].push(bl, br);
            idx += 1;
        }
        if self.full_window.frames >= self.window_frames {
            Some(self.finalize_window())
        } else {
            None
        }
    }

    pub fn process_planar(&mut self, left: &[f32], right: &[f32]) -> Result<u64, PhaseMonoError> {
        if left.len() != right.len() {
            return Err(PhaseMonoError::ChannelLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        let mut closed = 0u64;
        let mut idx = 0;
        while idx < left.len() {
            if self.push_frame(left[idx], right[idx]).is_some() {
                closed += 1;
            }
            idx += 1;
        }
        Ok(closed)
    }

    pub fn process_interleaved(&mut self, stereo: &[f32]) -> Result<u64, PhaseMonoError> {
        if !stereo.len().is_multiple_of(2) {
            return Err(PhaseMonoError::OddInterleavedLength { len: stereo.len() });
        }
        let mut closed = 0u64;
        let mut idx = 0;
        while idx < stereo.len() {
            if self.push_frame(stereo[idx], stereo[idx + 1]).is_some() {
                closed += 1;
            }
            idx += 2;
        }
        Ok(closed)
    }

    pub fn finalize_window(&mut self) -> WindowSnapshot {
        let full = self.full_window.metrics(BandId::Mid, &self.config);
        let low_m = self.band_window[BandId::Low.index()].metrics(BandId::Low, &self.config);
        let mid_m = self.band_window[BandId::Mid.index()].metrics(BandId::Mid, &self.config);
        let high_m = self.band_window[BandId::High.index()].metrics(BandId::High, &self.config);
        let bands = [low_m, mid_m, high_m];

        let low_band_phase_warning =
            low_m.active && low_m.correlation < self.config.low_band_warn_corr;
        let wide_stereo_imbalance = full.active
            && (full.side_ratio > self.config.side_ratio_warn
                || full.lr_balance.abs() > self.config.lr_balance_warn);
        let global_verdict = evaluate_global_verdict(full.active, full.correlation, &self.config);
        let mut verdict = max_verdict(global_verdict, low_m.verdict);
        verdict = max_verdict(verdict, mid_m.verdict);
        verdict = max_verdict(verdict, high_m.verdict);
        if wide_stereo_imbalance {
            verdict = max_verdict(verdict, CompatVerdict::Warn);
        }

        let snapshot = WindowSnapshot {
            window_index: self.completed_windows,
            frames: self.full_window.frames,
            active: full.active,
            correlation: full.correlation,
            mid_energy: full.mid_energy,
            side_energy: full.side_energy,
            side_ratio: full.side_ratio,
            lr_balance: full.lr_balance,
            mono_loss_db: full.mono_loss_db,
            cancellation_ratio: full.cancellation_ratio,
            low_band_correlation: low_m.correlation,
            low_band_mono_loss_db: low_m.mono_loss_db,
            low_band_phase_warning,
            wide_stereo_imbalance,
            verdict,
            bands,
        };

        self.completed_windows += 1;
        if verdict == CompatVerdict::Warn {
            self.warning_windows += 1;
        } else if verdict == CompatVerdict::Fail {
            self.failing_windows += 1;
        }
        if full.active {
            if !self.has_active_window || full.correlation < self.min_window_correlation {
                self.min_window_correlation = full.correlation;
            }
            if !self.has_active_window || full.mono_loss_db < self.worst_mono_loss_db {
                self.worst_mono_loss_db = full.mono_loss_db;
            }
            self.has_active_window = true;
        }

        self.last_window = Some(snapshot);
        self.full_window.reset();
        for band in &mut self.band_window {
            band.reset();
        }
        snapshot
    }

    pub fn report(&self) -> CompatibilityReport {
        let full = self.full_total.metrics(BandId::Mid, &self.config);
        let low_m = self.band_total[BandId::Low.index()].metrics(BandId::Low, &self.config);
        let mid_m = self.band_total[BandId::Mid.index()].metrics(BandId::Mid, &self.config);
        let high_m = self.band_total[BandId::High.index()].metrics(BandId::High, &self.config);
        let bands = [low_m, mid_m, high_m];

        let mut alerts = AlertList::empty();
        let low_band_phase_warning =
            low_m.active && low_m.correlation < self.config.low_band_warn_corr;
        if low_band_phase_warning {
            alerts.push(CompatAlertKind::LowBandPhaseWarning);
        }
        if low_m.active && low_m.correlation < self.config.low_band_fail_corr {
            alerts.push(CompatAlertKind::LowBandMonoCancellation);
        }
        if mid_m.active && mid_m.correlation < self.config.global_warn_corr {
            alerts.push(CompatAlertKind::MidBandPhaseWarning);
        }
        if high_m.active && high_m.correlation < self.config.global_warn_corr {
            alerts.push(CompatAlertKind::HighBandPhaseWarning);
        }
        let wide_stereo_imbalance = full.active
            && (full.side_ratio > self.config.side_ratio_warn
                || full.lr_balance.abs() > self.config.lr_balance_warn);
        if wide_stereo_imbalance {
            alerts.push(CompatAlertKind::WideStereoImbalance);
        }
        let anti_phase_detected = full.active && full.correlation < self.config.global_fail_corr;
        if anti_phase_detected {
            alerts.push(CompatAlertKind::GlobalAntiPhase);
        }

        let mut verdict = evaluate_global_verdict(full.active, full.correlation, &self.config);
        verdict = max_verdict(verdict, low_m.verdict);
        verdict = max_verdict(verdict, mid_m.verdict);
        verdict = max_verdict(verdict, high_m.verdict);
        if wide_stereo_imbalance {
            verdict = max_verdict(verdict, CompatVerdict::Warn);
        }

        let side_to_mid_db = if !full.active {
            0.0
        } else if full.mid_energy > 0.0 && full.side_energy > 0.0 {
            (10.0 * (full.side_energy / full.mid_energy).log10()).clamp(MIN_DB_FLOOR, -MIN_DB_FLOOR)
        } else if full.side_energy > 0.0 {
            -MIN_DB_FLOOR
        } else {
            MIN_DB_FLOOR
        };

        let min_window_correlation = if self.has_active_window {
            self.min_window_correlation
        } else {
            full.correlation
        };
        let worst_mono_loss_db = if self.has_active_window {
            self.worst_mono_loss_db
        } else {
            full.mono_loss_db
        };

        let mut report = CompatibilityReport {
            sample_rate_hz: self.config.sample_rate_hz,
            window_frames: self.window_frames,
            total_frames: self.full_total.frames,
            completed_windows: self.completed_windows,
            warning_windows: self.warning_windows,
            failing_windows: self.failing_windows,
            correlation: full.correlation,
            min_window_correlation,
            mid_energy: full.mid_energy,
            side_energy: full.side_energy,
            side_ratio: full.side_ratio,
            side_to_mid_db,
            lr_balance: full.lr_balance,
            mono_loss_db: full.mono_loss_db,
            worst_mono_loss_db,
            cancellation_ratio: full.cancellation_ratio,
            low_band_phase_warning,
            wide_stereo_imbalance,
            anti_phase_detected,
            verdict,
            bands,
            alerts,
            sanitize: self.sanitize,
            fnv1a64_digest: 0,
        };
        report.fnv1a64_digest = report.compute_digest();
        report
    }
}

#[inline]
pub fn sanitize_f32(value: f32, stats: &mut SanitizeStats) -> f64 {
    if value.is_nan() {
        stats.nan_count += 1;
        return 0.0;
    }
    if value.is_infinite() {
        stats.inf_count += 1;
        return 0.0;
    }
    if value.abs() < DENORMAL_FLUSH_THRESHOLD_F32 {
        if value != 0.0 {
            stats.denormal_count += 1;
        }
        return 0.0;
    }
    f64::from(value)
}

#[inline]
fn flush_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLUSH_THRESHOLD_F64 {
        0.0
    } else {
        value
    }
}

#[inline]
fn clamp_unit(value: f64) -> f64 {
    if !value.is_finite() {
        0.0
    } else {
        flush_f64(value.clamp(-1.0, 1.0))
    }
}

#[inline]
fn clamp01(value: f64) -> f64 {
    if !value.is_finite() {
        0.0
    } else {
        flush_f64(value.clamp(0.0, 1.0))
    }
}

#[inline]
fn compute_correlation(mean_ll: f64, mean_rr: f64, mean_lr: f64) -> f64 {
    let denom = (mean_ll * mean_rr).sqrt();
    if denom <= 0.0 || !denom.is_finite() {
        0.0
    } else {
        clamp_unit(mean_lr / denom)
    }
}

#[inline]
fn ratio_to_db_clamped(ratio: f64) -> f64 {
    if ratio <= 0.0 {
        MIN_DB_FLOOR
    } else if ratio >= 1.0 {
        0.0
    } else {
        flush_f64((10.0 * ratio.log10()).clamp(MIN_DB_FLOOR, 0.0))
    }
}

#[inline]
fn evaluate_global_verdict(active: bool, corr: f64, cfg: &PhaseMonoConfig) -> CompatVerdict {
    if !active {
        CompatVerdict::Pass
    } else if corr < cfg.global_fail_corr {
        CompatVerdict::Fail
    } else if corr < cfg.global_warn_corr {
        CompatVerdict::Warn
    } else {
        CompatVerdict::Pass
    }
}

#[inline]
fn evaluate_band_verdict(band: BandId, corr: f64, cfg: &PhaseMonoConfig) -> CompatVerdict {
    match band {
        BandId::Low => {
            if corr < cfg.low_band_fail_corr {
                CompatVerdict::Fail
            } else if corr < cfg.low_band_warn_corr {
                CompatVerdict::Warn
            } else {
                CompatVerdict::Pass
            }
        }
        BandId::Mid | BandId::High => {
            if corr < cfg.global_fail_corr {
                CompatVerdict::Fail
            } else if corr < cfg.global_warn_corr {
                CompatVerdict::Warn
            } else {
                CompatVerdict::Pass
            }
        }
    }
}

#[inline]
const fn max_verdict(a: CompatVerdict, b: CompatVerdict) -> CompatVerdict {
    if (a as u8) >= (b as u8) { a } else { b }
}

#[inline]
fn fnv1a_update_u8(mut h: u64, byte: u8) -> u64 {
    h ^= u64::from(byte);
    h.wrapping_mul(FNV1A_64_PRIME)
}

#[inline]
fn fnv1a_update_u32(mut h: u64, value: u32) -> u64 {
    for b in value.to_le_bytes() {
        h = fnv1a_update_u8(h, b);
    }
    h
}

#[inline]
fn fnv1a_update_u64(mut h: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        h = fnv1a_update_u8(h, b);
    }
    h
}

#[inline]
fn fnv1a_update_f64(h: u64, value: f64) -> u64 {
    let canonical = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_u64(h, canonical.to_bits())
}

#[cfg(test)]
mod tests;
