#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2 as HALF_PI_F64, LN_2, LN_10, TAU as TWO_PI_F64};
use core::fmt;

#[cfg(test)]
mod tests;

const MAX_NOTCH_SLOTS: usize = 16;
const DETECTOR_BAND_COUNT: usize = 48;
const AUTOCORR_WINDOW_LEN: usize = 128;
const GOERTZEL_BLOCK_SIZE: usize = 128;
const MIN_ALLOWED_FREQ_HZ: f64 = 20.0;
const MIN_NOTCH_Q: f64 = 1.0;
const MAX_NOTCH_Q: f64 = 120.0;
const MIN_ATTENUATION_DB: f64 = 1.0;
const MAX_ATTENUATION_DB: f64 = 48.0;
const MIN_THRESHOLD_DB: f64 = 3.0;
const MAX_THRESHOLD_DB: f64 = 42.0;
const EPSILON_ENERGY: f64 = 1.0e-18;
const EPSILON_LINEAR: f64 = 1.0e-12;

pub fn max_notch_slots() -> usize {
    MAX_NOTCH_SLOTS
}

pub fn detector_band_count() -> usize {
    DETECTOR_BAND_COUNT
}

pub fn goertzel_block_size() -> usize {
    GOERTZEL_BLOCK_SIZE
}

pub fn autocorr_window_len() -> usize {
    AUTOCORR_WINDOW_LEN
}

fn in_range(v: f64, lo: f64, hi: f64) -> bool {
    v.is_finite() && v >= lo && v <= hi
}

fn floor_i64(x: f64) -> i64 {
    let i = x as i64;
    if (i as f64) > x { i - 1 } else { i }
}

fn round_usize(x: f64) -> usize {
    if !x.is_finite() || x <= 0.0 {
        0
    } else {
        (x + 0.5) as usize
    }
}

pub fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let exp = ((x.to_bits() >> 52) & 0x7ff) as i64 - 1023;
    let half_exp = if exp >= 0 { exp / 2 } else { (exp - 1) / 2 };
    let mut y = f64::from_bits(((half_exp + 1023) as u64) << 52);
    if y <= 0.0 || !y.is_finite() {
        y = 1.0;
    }
    for _ in 0..7 {
        y = 0.5 * (y + x / y);
    }
    y
}

pub fn sin_cos_f64(rad: f64) -> (f64, f64) {
    if !rad.is_finite() {
        return (0.0, 1.0);
    }
    let q = floor_i64(rad / HALF_PI_F64 + 0.5);
    let r = rad - (q as f64) * HALF_PI_F64;
    let r2 = r * r;
    let s = r
        * (1.0
            - r2 * (1.0 / 6.0
                - r2 * (1.0 / 120.0
                    - r2 * (1.0 / 5_040.0 - r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))));
    let c = 1.0
        - r2 * (0.5
            - r2 * (1.0 / 24.0 - r2 * (1.0 / 720.0 - r2 * (1.0 / 40_320.0 - r2 / 3_628_800.0))));
    match q.rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() || x > 700.0 {
        return if x.is_sign_negative() { 0.0 } else { 1.0e300 };
    }
    if x < -700.0 {
        return 0.0;
    }
    let k = floor_i64(x / LN_2 + 0.5);
    let r = x - (k as f64) * LN_2;
    let (mut term, mut sum) = (1.0, 1.0);
    for n in 1..=14 {
        term *= r / (n as f64);
        sum += term;
    }
    let biased = k + 1023;
    if biased <= 0 {
        0.0
    } else if biased >= 2047 {
        1.0e300
    } else {
        sum * f64::from_bits((biased as u64) << 52)
    }
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52));
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        exp += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let (mut term, mut sum, mut k) = (y, y, 3usize);
    while k <= 19 {
        term *= y2;
        sum += term / (k as f64);
        k += 2;
    }
    2.0 * sum + (exp as f64) * LN_2
}

pub fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

pub fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

pub fn linear_to_db(linear: f64) -> f64 {
    20.0 * log10_f64(linear.abs().max(EPSILON_LINEAR))
}

pub fn power_ratio_to_db(ratio: f64) -> f64 {
    10.0 * log10_f64(ratio.max(EPSILON_ENERGY))
}

pub fn freq_distance_cents(a_hz: f64, b_hz: f64) -> f64 {
    if a_hz <= 0.0 || b_hz <= 0.0 || !a_hz.is_finite() || !b_hz.is_finite() {
        return 120_000.0;
    }
    (1200.0 * (ln_f64(a_hz / b_hz) / LN_2)).abs()
}

fn one_pole_alpha(time_ms: f64, step_rate_hz: f64) -> f64 {
    if !time_ms.is_finite() || time_ms <= 0.0 || step_rate_hz <= 0.0 {
        return 1.0;
    }
    (1.0 - exp_f64(-1.0 / (time_ms * 0.001 * step_rate_hz))).clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuppressorError {
    InvalidSampleRate,
    InvalidFrequencyRange,
    InvalidSlotBudget,
    InvalidNotchQ,
    InvalidMaxAttenuationDb,
    InvalidEnvelopeTime,
    InvalidThresholdDb,
    InvalidHarmonicGuard,
    SlotIndexOutOfBounds,
    SlotFrequencyOutOfRange,
    SlotLockedByFixedMode,
    NoAvailableSlot,
    InvalidBufferLength,
}

impl fmt::Display for SuppressorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidSampleRate => "采样率无效：须为 8000 至 384000 Hz 有限值",
            Self::InvalidFrequencyRange => {
                "检测频段无效：下限须不低于 20 Hz 且低于上限与奈奎斯特频率"
            }
            Self::InvalidSlotBudget => "槽位配置无效：锁定与游走槽位总数须位于 1 至 16 之间",
            Self::InvalidNotchQ => "陷波品质因数 Q 无效：须为 1.0 至 120.0 有限值",
            Self::InvalidMaxAttenuationDb => "衰减深度无效：须为 1.0 dB 至 48.0 dB 有限值",
            Self::InvalidEnvelopeTime => "包络时间无效：起音、保持与释放须为 0 至 30000 毫秒有限值",
            Self::InvalidThresholdDb => "啸叫检测阈值无效：须位于 3.0 dB 至 42.0 dB 之间",
            Self::InvalidHarmonicGuard => "音乐谐波保护参数无效：谐波比、阶数或波峰因数超出范围",
            Self::SlotIndexOutOfBounds => "陷波槽位索引越界：超出当前已配置的槽位总数",
            Self::SlotFrequencyOutOfRange => "槽位中心频率无效：须位于 20 Hz 至奈奎斯特频率之间",
            Self::SlotLockedByFixedMode => "目标槽位处于锁定模式：不允许按游走策略覆盖",
            Self::NoAvailableSlot => "无可用陷波槽位：当前所有锁定与游走槽位均已被占用",
            Self::InvalidBufferLength => "立体声输入缓冲区长度不一致：左右声道长度必须相同",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotAllocationMode {
    Fixed,
    Live,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SlotLifecycleState {
    #[default]
    Inactive,
    Attacking,
    Holding,
    Releasing,
    Locked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorSensitivity {
    Conservative,
    Balanced,
    Aggressive,
}

impl DetectorSensitivity {
    pub fn threshold_offset_db(self) -> f64 {
        match self {
            Self::Conservative => 3.5,
            Self::Balanced => 0.0,
            Self::Aggressive => -3.0,
        }
    }

    pub fn confirmation_bonus_frames(self) -> u8 {
        match self {
            Self::Conservative => 1,
            Self::Balanced | Self::Aggressive => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEnvelopeConfig {
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub fixed_floor_attenuation_db: f64,
    pub max_attenuation_db: f64,
    pub step_attenuation_db: f64,
}

impl Default for DynamicEnvelopeConfig {
    fn default() -> Self {
        Self {
            attack_ms: 12.0,
            hold_ms: 280.0,
            release_ms: 900.0,
            fixed_floor_attenuation_db: 6.0,
            max_attenuation_db: 24.0,
            step_attenuation_db: 6.0,
        }
    }
}

impl DynamicEnvelopeConfig {
    pub fn validate(&self) -> Result<(), SuppressorError> {
        let max_ms = 30_000.0;
        if !in_range(self.attack_ms, 0.0, max_ms)
            || !in_range(self.hold_ms, 0.0, max_ms)
            || !in_range(self.release_ms, 0.0, max_ms)
        {
            return Err(SuppressorError::InvalidEnvelopeTime);
        }
        let max_db = self.max_attenuation_db;
        if !in_range(max_db, MIN_ATTENUATION_DB, MAX_ATTENUATION_DB)
            || !in_range(self.step_attenuation_db, EPSILON_LINEAR, max_db)
            || !in_range(self.fixed_floor_attenuation_db, 0.0, max_db)
        {
            return Err(SuppressorError::InvalidMaxAttenuationDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicGuardConfig {
    pub enabled: bool,
    pub harmonic_ratio_threshold: f64,
    pub min_matching_harmonics: u8,
    pub min_autocorr_periodicity: f64,
    pub max_crest_factor_db: f64,
}

impl Default for HarmonicGuardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            harmonic_ratio_threshold: 0.16,
            min_matching_harmonics: 2,
            min_autocorr_periodicity: 0.62,
            max_crest_factor_db: 12.0,
        }
    }
}

impl HarmonicGuardConfig {
    pub fn validate(&self) -> Result<(), SuppressorError> {
        if !self.harmonic_ratio_threshold.is_finite()
            || self.harmonic_ratio_threshold <= 0.0
            || self.harmonic_ratio_threshold > 2.0
            || !(1..=4).contains(&self.min_matching_harmonics)
            || !in_range(self.min_autocorr_periodicity, 0.0, 0.99)
            || !in_range(self.max_crest_factor_db, 3.0, 36.0)
        {
            return Err(SuppressorError::InvalidHarmonicGuard);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeedbackSuppressorConfig {
    pub sample_rate_hz: f64,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub fixed_slot_count: usize,
    pub live_slot_count: usize,
    pub notch_q: f64,
    pub peak_to_median_threshold_db: f64,
    pub bandpass_ratio_threshold: f64,
    pub confirmation_frames: u8,
    pub min_slot_separation_cents: f64,
    pub auto_assign_fixed_slots: bool,
    pub envelope: DynamicEnvelopeConfig,
    pub harmonic_guard: HarmonicGuardConfig,
    pub sensitivity: DetectorSensitivity,
    pub bypass: bool,
}

impl Default for FeedbackSuppressorConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            min_freq_hz: 120.0,
            max_freq_hz: 12_000.0,
            fixed_slot_count: 4,
            live_slot_count: 4,
            notch_q: 24.0,
            peak_to_median_threshold_db: 12.0,
            bandpass_ratio_threshold: 0.14,
            confirmation_frames: 2,
            min_slot_separation_cents: 65.0,
            auto_assign_fixed_slots: false,
            envelope: DynamicEnvelopeConfig::default(),
            harmonic_guard: HarmonicGuardConfig::default(),
            sensitivity: DetectorSensitivity::Balanced,
            bypass: false,
        }
    }
}

impl FeedbackSuppressorConfig {
    pub fn total_slots(&self) -> usize {
        self.fixed_slot_count.saturating_add(self.live_slot_count)
    }

    pub fn validate(&self) -> Result<(), SuppressorError> {
        if !in_range(self.sample_rate_hz, 8_000.0, 384_000.0) {
            return Err(SuppressorError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.48;
        if !in_range(self.min_freq_hz, MIN_ALLOWED_FREQ_HZ, nyquist)
            || !self.max_freq_hz.is_finite()
            || self.max_freq_hz <= self.min_freq_hz
            || self.max_freq_hz >= nyquist
        {
            return Err(SuppressorError::InvalidFrequencyRange);
        }
        if self.total_slots() == 0 || self.total_slots() > MAX_NOTCH_SLOTS {
            return Err(SuppressorError::InvalidSlotBudget);
        }
        if !in_range(self.notch_q, MIN_NOTCH_Q, MAX_NOTCH_Q) {
            return Err(SuppressorError::InvalidNotchQ);
        }
        if !in_range(
            self.peak_to_median_threshold_db,
            MIN_THRESHOLD_DB,
            MAX_THRESHOLD_DB,
        ) || !in_range(
            self.bandpass_ratio_threshold,
            EPSILON_LINEAR,
            1.0 - EPSILON_LINEAR,
        ) || self.confirmation_frames == 0
            || !in_range(self.min_slot_separation_cents, 5.0, 1200.0)
        {
            return Err(SuppressorError::InvalidThresholdDb);
        }
        self.envelope.validate()?;
        self.harmonic_guard.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NotchBiquadCore {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1_l: f64,
    z2_l: f64,
    z1_r: f64,
    z2_r: f64,
}

impl NotchBiquadCore {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            ..Self::default()
        }
    }

    pub fn reset_state(&mut self) {
        (self.z1_l, self.z2_l, self.z1_r, self.z2_r) = (0.0, 0.0, 0.0, 0.0);
    }

    pub fn update_peaking_cut(
        &mut self,
        sample_rate_hz: f64,
        center_freq_hz: f64,
        q: f64,
        attenuation_db: f64,
    ) {
        let cut = attenuation_db.clamp(0.0, MAX_ATTENUATION_DB);
        if cut <= 1.0e-4 || sample_rate_hz <= 0.0 {
            (self.b0, self.b1, self.b2, self.a1, self.a2) = (1.0, 0.0, 0.0, 0.0, 0.0);
            return;
        }
        let freq = center_freq_hz.clamp(MIN_ALLOWED_FREQ_HZ, sample_rate_hz * 0.48);
        let q_clamped = q.clamp(MIN_NOTCH_Q, MAX_NOTCH_Q);
        let (sin_w, cos_w) = sin_cos_f64(TWO_PI_F64 * freq / sample_rate_hz);
        let alpha = sin_w / (2.0 * q_clamped);
        let safe_a = pow10_f64(-cut / 40.0).max(1.0e-4);
        let inv_a0 = 1.0 / (1.0 + alpha / safe_a);
        self.b0 = (1.0 + alpha * safe_a) * inv_a0;
        self.b1 = (-2.0 * cos_w) * inv_a0;
        self.b2 = (1.0 - alpha * safe_a) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha / safe_a) * inv_a0;
    }

    pub fn process_mono(&mut self, input: f64) -> f64 {
        let x = if input.is_finite() { input } else { 0.0 };
        let y = self.b0 * x + self.z1_l;
        self.z1_l = self.b1 * x - self.a1 * y + self.z2_l;
        self.z2_l = self.b2 * x - self.a2 * y;
        y
    }

    pub fn process_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let xl = if left.is_finite() { left } else { 0.0 };
        let yl = self.b0 * xl + self.z1_l;
        self.z1_l = self.b1 * xl - self.a1 * yl + self.z2_l;
        self.z2_l = self.b2 * xl - self.a2 * yl;
        let xr = if right.is_finite() { right } else { 0.0 };
        let yr = self.b0 * xr + self.z1_r;
        self.z1_r = self.b1 * xr - self.a1 * yr + self.z2_r;
        self.z2_r = self.b2 * xr - self.a2 * yr;
        (yl, yr)
    }

    pub fn magnitude_response_linear(&self, sample_rate_hz: f64, probe_freq_hz: f64) -> f64 {
        if sample_rate_hz <= 0.0 || probe_freq_hz < 0.0 {
            return 1.0;
        }
        let omega = TWO_PI_F64 * probe_freq_hz / sample_rate_hz;
        let ((s1, c1), (s2, c2)) = (sin_cos_f64(omega), sin_cos_f64(2.0 * omega));
        let (nr, ni) = (
            self.b0 + self.b1 * c1 + self.b2 * c2,
            -(self.b1 * s1 + self.b2 * s2),
        );
        let (dr, di) = (
            1.0 + self.a1 * c1 + self.a2 * c2,
            -(self.a1 * s1 + self.a2 * s2),
        );
        sqrt_f64((nr * nr + ni * ni) / (dr * dr + di * di).max(EPSILON_ENERGY))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct SlotDepthEnvelope {
    current_depth_db: f64,
    target_depth_db: f64,
    hold_remaining_samples: u64,
    state: SlotLifecycleState,
}

impl SlotDepthEnvelope {
    fn trigger_feedback(
        &mut self,
        mode: SlotAllocationMode,
        env_cfg: &DynamicEnvelopeConfig,
        sr: f64,
    ) {
        use SlotLifecycleState::{Attacking, Holding, Locked};
        let next = (self.target_depth_db.max(self.current_depth_db) + env_cfg.step_attenuation_db)
            .min(env_cfg.max_attenuation_db);
        let is_fixed = mode == SlotAllocationMode::Fixed;
        self.target_depth_db = if is_fixed {
            next.max(env_cfg.fixed_floor_attenuation_db)
        } else {
            next
        };
        self.hold_remaining_samples = round_usize(env_cfg.hold_ms * 0.001 * sr) as u64;
        self.state = if self.current_depth_db + 0.05 < self.target_depth_db {
            Attacking
        } else if is_fixed {
            Locked
        } else {
            Holding
        };
    }

    fn lock_immediately(&mut self, depth_db: f64, max_depth_db: f64) {
        let clamped = depth_db.clamp(0.0, max_depth_db);
        (
            self.current_depth_db,
            self.target_depth_db,
            self.hold_remaining_samples,
        ) = (clamped, clamped, 0);
        self.state = if clamped > 0.01 {
            SlotLifecycleState::Locked
        } else {
            SlotLifecycleState::Inactive
        };
    }

    fn step_block(
        &mut self,
        n: usize,
        mode: SlotAllocationMode,
        cfg: &DynamicEnvelopeConfig,
        sr: f64,
    ) -> bool {
        use SlotLifecycleState::{Attacking, Holding, Inactive, Locked, Releasing};
        if self.state == Inactive {
            return false;
        }
        let prev = self.current_depth_db;
        let rate = sr / (n as f64).max(1.0);
        let is_fixed = mode == SlotAllocationMode::Fixed;
        match self.state {
            Attacking => {
                self.current_depth_db += one_pole_alpha(cfg.attack_ms, rate)
                    * (self.target_depth_db - self.current_depth_db);
                if (self.target_depth_db - self.current_depth_db).abs() <= 0.15 {
                    self.current_depth_db = self.target_depth_db;
                    self.state = if is_fixed {
                        Locked
                    } else if self.hold_remaining_samples > 0 {
                        Holding
                    } else {
                        Releasing
                    };
                }
            }
            Holding => {
                self.hold_remaining_samples = self.hold_remaining_samples.saturating_sub(n as u64);
                if self.hold_remaining_samples == 0 {
                    self.state = if is_fixed { Locked } else { Releasing };
                }
            }
            Releasing => {
                let floor = if is_fixed {
                    cfg.fixed_floor_attenuation_db
                } else {
                    0.0
                };
                self.current_depth_db +=
                    one_pole_alpha(cfg.release_ms, rate) * (floor - self.current_depth_db);
                self.target_depth_db = floor;
                if self.current_depth_db <= floor + 0.08 {
                    self.current_depth_db = floor;
                    self.state = if is_fixed && floor > 0.01 {
                        Locked
                    } else {
                        Inactive
                    };
                }
            }
            Locked => {
                let floor = self.target_depth_db.max(cfg.fixed_floor_attenuation_db);
                self.current_depth_db +=
                    one_pole_alpha(cfg.attack_ms, rate) * (floor - self.current_depth_db);
            }
            Inactive => {}
        }
        (self.current_depth_db - prev).abs() > 0.01
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct NotchFilterSlot {
    mode: SlotAllocationMode,
    active: bool,
    center_freq_hz: f64,
    q: f64,
    biquad: NotchBiquadCore,
    envelope: SlotDepthEnvelope,
    last_triggered_frame: u64,
    trigger_count: u32,
    peak_dominance_db: f64,
}

impl NotchFilterSlot {
    fn empty(mode: SlotAllocationMode, default_q: f64) -> Self {
        Self {
            mode,
            active: false,
            center_freq_hz: 1_000.0,
            q: default_q,
            biquad: NotchBiquadCore::identity(),
            envelope: SlotDepthEnvelope::default(),
            last_triggered_frame: 0,
            trigger_count: 0,
            peak_dominance_db: 0.0,
        }
    }

    fn clear(&mut self) {
        *self = Self::empty(self.mode, self.q);
    }

    fn sync_biquad(&mut self, sample_rate_hz: f64) {
        self.biquad.update_peaking_cut(
            sample_rate_hz,
            self.center_freq_hz,
            self.q,
            self.envelope.current_depth_db,
        );
    }

    fn snapshot(&self, slot_index: usize) -> NotchSlotSnapshot {
        NotchSlotSnapshot {
            slot_index,
            mode: self.mode,
            state: self.envelope.state,
            active: self.active,
            center_freq_hz: self.center_freq_hz,
            q: self.q,
            current_attenuation_db: self.envelope.current_depth_db,
            target_attenuation_db: self.envelope.target_depth_db,
            trigger_count: self.trigger_count,
            last_triggered_frame: self.last_triggered_frame,
            peak_dominance_db: self.peak_dominance_db,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotchSlotSnapshot {
    pub slot_index: usize,
    pub mode: SlotAllocationMode,
    pub state: SlotLifecycleState,
    pub active: bool,
    pub center_freq_hz: f64,
    pub q: f64,
    pub current_attenuation_db: f64,
    pub target_attenuation_db: f64,
    pub trigger_count: u32,
    pub last_triggered_frame: u64,
    pub peak_dominance_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralPeakDetection {
    pub estimated_freq_hz: f64,
    pub dominance_db: f64,
    pub bandpass_energy_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct GoertzelProbeBank {
    freqs: [f64; DETECTOR_BAND_COUNT],
    coeffs: [f64; DETECTOR_BAND_COUNT],
    s1: [f64; DETECTOR_BAND_COUNT],
    s2: [f64; DETECTOR_BAND_COUNT],
    sample_rate_hz: f64,
}

impl GoertzelProbeBank {
    fn new(sample_rate_hz: f64, min_freq_hz: f64, max_freq_hz: f64) -> Self {
        let (mut freqs, mut coeffs) = ([0.0; DETECTOR_BAND_COUNT], [0.0; DETECTOR_BAND_COUNT]);
        let log_min = ln_f64(min_freq_hz);
        let span = ln_f64(max_freq_hz) - log_min;
        let denom = (DETECTOR_BAND_COUNT - 1) as f64;
        for idx in 0..DETECTOR_BAND_COUNT {
            let f = exp_f64(log_min + ((idx as f64) / denom) * span);
            freqs[idx] = f;
            coeffs[idx] = 2.0 * sin_cos_f64(TWO_PI_F64 * f / sample_rate_hz).1;
        }
        Self {
            freqs,
            coeffs,
            s1: [0.0; DETECTOR_BAND_COUNT],
            s2: [0.0; DETECTOR_BAND_COUNT],
            sample_rate_hz,
        }
    }

    fn reset(&mut self) {
        self.s1 = [0.0; DETECTOR_BAND_COUNT];
        self.s2 = [0.0; DETECTOR_BAND_COUNT];
    }

    fn push_sample(&mut self, sample: f64) {
        for i in 0..DETECTOR_BAND_COUNT {
            let s0 = sample + self.coeffs[i] * self.s1[i] - self.s2[i];
            self.s2[i] = self.s1[i];
            self.s1[i] = s0;
        }
    }

    fn evaluate_and_reset(&mut self, block_len: usize, mean_sq: f64) -> SpectralPeakDetection {
        let mut powers = [0.0f64; DETECTOR_BAND_COUNT];
        let (mut peak_idx, mut peak_val) = (0usize, -1.0f64);
        let norm = 2.0 / ((block_len as f64).max(1.0) * (block_len as f64).max(1.0));
        for i in 0..DETECTOR_BAND_COUNT {
            let raw = self.s1[i] * self.s1[i] + self.s2[i] * self.s2[i]
                - self.coeffs[i] * self.s1[i] * self.s2[i];
            let p = (raw * norm).max(0.0);
            powers[i] = p;
            if p > peak_val {
                (peak_val, peak_idx) = (p, i);
            }
            (self.s1[i], self.s2[i]) = (0.0, 0.0);
        }
        let mut sorted = powers;
        sorted.sort_unstable_by(f64::total_cmp);
        let median = 0.5 * (sorted[DETECTOR_BAND_COUNT / 2 - 1] + sorted[DETECTOR_BAND_COUNT / 2]);
        SpectralPeakDetection {
            estimated_freq_hz: self.refine_peak_frequency(peak_idx, &powers),
            dominance_db: power_ratio_to_db(peak_val / median.max(EPSILON_ENERGY)),
            bandpass_energy_ratio: (peak_val / mean_sq.max(EPSILON_ENERGY)).clamp(0.0, 2.0),
        }
    }

    fn refine_peak_frequency(&self, peak_idx: usize, powers: &[f64; DETECTOR_BAND_COUNT]) -> f64 {
        let center = self.freqs[peak_idx];
        if peak_idx == 0 || peak_idx + 1 >= DETECTOR_BAND_COUNT {
            return center;
        }
        let p_left = ln_f64(powers[peak_idx - 1].max(EPSILON_ENERGY));
        let p_mid = ln_f64(powers[peak_idx].max(EPSILON_ENERGY));
        let p_right = ln_f64(powers[peak_idx + 1].max(EPSILON_ENERGY));
        let denom = p_left - 2.0 * p_mid + p_right;
        if denom.abs() < 1.0e-9 {
            return center;
        }
        let delta = (0.5 * (p_left - p_right) / denom).clamp(-0.5, 0.5);
        let neighbor = self.freqs[if delta >= 0.0 {
            peak_idx + 1
        } else {
            peak_idx - 1
        }];
        let log_center = ln_f64(center);
        exp_f64(log_center + delta.abs() * (ln_f64(neighbor) - log_center))
            .clamp(MIN_ALLOWED_FREQ_HZ, self.sample_rate_hz * 0.48)
    }
}

pub fn goertzel_slice_power(samples: &[f64], target_freq_hz: f64, sample_rate_hz: f64) -> f64 {
    if samples.is_empty() || sample_rate_hz <= 0.0 || target_freq_hz <= 0.0 {
        return 0.0;
    }
    let coeff = 2.0 * sin_cos_f64(TWO_PI_F64 * target_freq_hz / sample_rate_hz).1;
    let (mut s1, mut s2) = (0.0f64, 0.0f64);
    let len_f = samples.len() as f64;
    for (idx, &sample) in samples.iter().enumerate() {
        let win = 0.5 - 0.5 * sin_cos_f64(TWO_PI_F64 * (idx as f64) / len_f).1;
        let s0 = sample * win + coeff * s1 - s2;
        (s2, s1) = (s1, s0);
    }
    let raw = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    (8.0 * raw / (len_f * len_f)).max(0.0)
}

pub fn normalized_autocorrelation_at_lag(samples: &[f64], lag: usize) -> f64 {
    if lag == 0 || lag >= samples.len() {
        return 0.0;
    }
    let (mut num, mut e_a, mut e_b) = (0.0f64, 0.0f64, 0.0f64);
    for i in 0..(samples.len() - lag) {
        let (a, b) = (samples[i], samples[i + lag]);
        num += a * b;
        e_a += a * a;
        e_b += b * b;
    }
    let denom = sqrt_f64(e_a * e_b);
    if denom <= EPSILON_LINEAR {
        0.0
    } else {
        (num / denom).clamp(-1.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HarmonicGuardVerdict {
    pub is_musical_protected: bool,
    pub harmonic_to_fundamental_ratio: f64,
    pub matched_harmonics: u8,
    pub autocorr_full_period: f64,
    pub autocorr_half_period: f64,
    pub crest_factor_db: f64,
    pub fundamental_power: f64,
}

pub fn evaluate_harmonic_guard(
    ordered_window: &[f64; AUTOCORR_WINDOW_LEN],
    candidate_freq_hz: f64,
    sample_rate_hz: f64,
    block_rms: f64,
    block_peak: f64,
    cfg: &HarmonicGuardConfig,
) -> HarmonicGuardVerdict {
    let fundamental_power = goertzel_slice_power(ordered_window, candidate_freq_hz, sample_rate_hz);
    let safe_f0 = fundamental_power.max(EPSILON_ENERGY);
    let nyquist = sample_rate_hz * 0.48;
    let (mut harmonic_sum, mut matched) = (0.0f64, 0u8);
    let per_harmonic_floor = cfg.harmonic_ratio_threshold * 0.35;
    for mult in 2..=5 {
        let hf = candidate_freq_hz * (mult as f64);
        if hf < nyquist {
            let hp = goertzel_slice_power(ordered_window, hf, sample_rate_hz);
            harmonic_sum += hp;
            if hp / safe_f0 >= per_harmonic_floor {
                matched = matched.saturating_add(1);
            }
        }
    }
    let harmonic_ratio = harmonic_sum / safe_f0;
    let period_lag = round_usize(sample_rate_hz / candidate_freq_hz.max(MIN_ALLOWED_FREQ_HZ));
    let (autocorr_full, autocorr_half) = if (2..(AUTOCORR_WINDOW_LEN - 4)).contains(&period_lag) {
        (
            normalized_autocorrelation_at_lag(ordered_window, period_lag),
            normalized_autocorrelation_at_lag(ordered_window, period_lag / 2),
        )
    } else {
        (1.0, -1.0)
    };
    let crest_factor_db = if block_rms > EPSILON_LINEAR {
        linear_to_db(block_peak / block_rms)
    } else {
        0.0
    };
    let is_musical_protected = cfg.enabled
        && ((harmonic_ratio >= cfg.harmonic_ratio_threshold
            && matched >= cfg.min_matching_harmonics)
            || autocorr_full < cfg.min_autocorr_periodicity
            || crest_factor_db > cfg.max_crest_factor_db);
    HarmonicGuardVerdict {
        is_musical_protected,
        harmonic_to_fundamental_ratio: harmonic_ratio,
        matched_harmonics: matched,
        autocorr_full_period: autocorr_full,
        autocorr_half_period: autocorr_half,
        crest_factor_db,
        fundamental_power,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SuppressorTelemetry {
    pub frames_analyzed: u64,
    pub feedback_detections: u64,
    pub harmonic_guard_rejections: u64,
    pub live_slot_reassignments: u64,
    pub last_peak_freq_hz: f64,
    pub last_dominance_db: f64,
    pub last_bandpass_ratio: f64,
    pub max_active_attenuation_db: f64,
    pub last_verdict: HarmonicGuardVerdict,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicResonantNotchSuppressor {
    config: FeedbackSuppressorConfig,
    slots: [NotchFilterSlot; MAX_NOTCH_SLOTS],
    goertzel: GoertzelProbeBank,
    ring_buf: [f64; AUTOCORR_WINDOW_LEN],
    ring_write_pos: usize,
    block_sample_count: usize,
    block_energy_acc: f64,
    block_peak_acc: f64,
    candidate_freq_hz: f64,
    candidate_streak: u8,
    telemetry: SuppressorTelemetry,
}

impl DynamicResonantNotchSuppressor {
    pub fn new(config: FeedbackSuppressorConfig) -> Result<Self, SuppressorError> {
        config.validate()?;
        let mut slots =
            [NotchFilterSlot::empty(SlotAllocationMode::Live, config.notch_q); MAX_NOTCH_SLOTS];
        for slot in slots.iter_mut().take(config.fixed_slot_count) {
            *slot = NotchFilterSlot::empty(SlotAllocationMode::Fixed, config.notch_q);
        }
        let goertzel = GoertzelProbeBank::new(
            config.sample_rate_hz,
            config.min_freq_hz,
            config.max_freq_hz,
        );
        Ok(Self {
            config,
            slots,
            goertzel,
            ring_buf: [0.0; AUTOCORR_WINDOW_LEN],
            ring_write_pos: 0,
            block_sample_count: 0,
            block_energy_acc: 0.0,
            block_peak_acc: 0.0,
            candidate_freq_hz: 0.0,
            candidate_streak: 0,
            telemetry: SuppressorTelemetry::default(),
        })
    }

    pub fn config(&self) -> &FeedbackSuppressorConfig {
        &self.config
    }

    pub fn telemetry(&self) -> SuppressorTelemetry {
        self.telemetry
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn set_sensitivity(&mut self, sensitivity: DetectorSensitivity) {
        self.config.sensitivity = sensitivity;
    }

    pub fn set_auto_assign_fixed_slots(&mut self, enabled: bool) {
        self.config.auto_assign_fixed_slots = enabled;
    }

    pub fn set_harmonic_guard_enabled(&mut self, enabled: bool) {
        self.config.harmonic_guard.enabled = enabled;
    }

    pub fn reset_filter_states(&mut self) {
        for slot in self.slots.iter_mut().take(self.config.total_slots()) {
            slot.biquad.reset_state();
        }
        self.goertzel.reset();
        self.ring_buf = [0.0; AUTOCORR_WINDOW_LEN];
        self.ring_write_pos = 0;
        self.block_sample_count = 0;
        self.block_energy_acc = 0.0;
        self.block_peak_acc = 0.0;
        self.candidate_freq_hz = 0.0;
        self.candidate_streak = 0;
    }

    pub fn reset_live_slots(&mut self) {
        let total = self.config.total_slots();
        for slot in &mut self.slots[self.config.fixed_slot_count..total] {
            slot.clear();
        }
        self.refresh_max_attenuation_telemetry();
    }

    pub fn reset_all_slots(&mut self) {
        for slot in self.slots.iter_mut().take(self.config.total_slots()) {
            slot.clear();
        }
        self.reset_filter_states();
        self.telemetry = SuppressorTelemetry::default();
    }

    pub fn lock_fixed_slot(
        &mut self,
        slot_index: usize,
        freq_hz: f64,
        q: f64,
        attenuation_db: f64,
    ) -> Result<(), SuppressorError> {
        let cfg = self.config;
        if slot_index >= cfg.total_slots() {
            return Err(SuppressorError::SlotIndexOutOfBounds);
        }
        if !in_range(
            freq_hz,
            MIN_ALLOWED_FREQ_HZ,
            cfg.sample_rate_hz * 0.48 - 1.0e-6,
        ) {
            return Err(SuppressorError::SlotFrequencyOutOfRange);
        }
        if !in_range(q, MIN_NOTCH_Q, MAX_NOTCH_Q) {
            return Err(SuppressorError::InvalidNotchQ);
        }
        if !in_range(
            attenuation_db,
            MIN_ATTENUATION_DB,
            cfg.envelope.max_attenuation_db,
        ) {
            return Err(SuppressorError::InvalidMaxAttenuationDb);
        }
        let slot = &mut self.slots[slot_index];
        slot.mode = SlotAllocationMode::Fixed;
        slot.active = true;
        slot.center_freq_hz = freq_hz;
        slot.q = q;
        slot.envelope
            .lock_immediately(attenuation_db, cfg.envelope.max_attenuation_db);
        slot.sync_biquad(cfg.sample_rate_hz);
        slot.last_triggered_frame = self.telemetry.frames_analyzed;
        slot.trigger_count = slot.trigger_count.saturating_add(1);
        self.refresh_max_attenuation_telemetry();
        Ok(())
    }

    pub fn release_slot(&mut self, slot_index: usize) -> Result<(), SuppressorError> {
        if slot_index >= self.config.total_slots() {
            return Err(SuppressorError::SlotIndexOutOfBounds);
        }
        let slot = &mut self.slots[slot_index];
        slot.clear();
        slot.mode = if slot_index < self.config.fixed_slot_count {
            SlotAllocationMode::Fixed
        } else {
            SlotAllocationMode::Live
        };
        self.refresh_max_attenuation_telemetry();
        Ok(())
    }

    pub fn promote_live_slot_to_fixed(&mut self, slot_index: usize) -> Result<(), SuppressorError> {
        let cfg = self.config;
        if slot_index >= cfg.total_slots() {
            return Err(SuppressorError::SlotIndexOutOfBounds);
        }
        if !self.slots[slot_index].active {
            return Err(SuppressorError::NoAvailableSlot);
        }
        let slot = &mut self.slots[slot_index];
        slot.mode = SlotAllocationMode::Fixed;
        let floor = slot
            .envelope
            .current_depth_db
            .max(cfg.envelope.fixed_floor_attenuation_db);
        slot.envelope
            .lock_immediately(floor, cfg.envelope.max_attenuation_db);
        slot.sync_biquad(cfg.sample_rate_hz);
        self.refresh_max_attenuation_telemetry();
        Ok(())
    }

    pub fn slot_snapshot(&self, slot_index: usize) -> Result<NotchSlotSnapshot, SuppressorError> {
        if slot_index >= self.config.total_slots() {
            return Err(SuppressorError::SlotIndexOutOfBounds);
        }
        Ok(self.slots[slot_index].snapshot(slot_index))
    }

    pub fn active_slot_count(&self) -> usize {
        self.slots[..self.config.total_slots()]
            .iter()
            .filter(|s| s.active)
            .count()
    }

    pub fn fixed_active_count(&self) -> usize {
        self.slots[..self.config.total_slots()]
            .iter()
            .filter(|s| s.active && s.mode == SlotAllocationMode::Fixed)
            .count()
    }

    pub fn live_active_count(&self) -> usize {
        self.slots[..self.config.total_slots()]
            .iter()
            .filter(|s| s.active && s.mode == SlotAllocationMode::Live)
            .count()
    }

    pub fn combined_magnitude_db(&self, probe_freq_hz: f64) -> f64 {
        let mut gain = 1.0f64;
        for slot in self.slots.iter().take(self.config.total_slots()) {
            if slot.active && slot.envelope.current_depth_db > 0.01 {
                gain *= slot
                    .biquad
                    .magnitude_response_linear(self.config.sample_rate_hz, probe_freq_hz);
            }
        }
        linear_to_db(gain)
    }

    pub fn process_sample_mono(&mut self, input: f64) -> f64 {
        let clean = if input.is_finite() { input } else { 0.0 };
        if self.config.bypass {
            return clean;
        }
        self.push_detector_sample(clean);
        let mut sig = clean;
        for slot in self.slots.iter_mut().take(self.config.total_slots()) {
            if slot.active && slot.envelope.current_depth_db > 0.01 {
                sig = slot.biquad.process_mono(sig);
            }
        }
        sig
    }

    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (cl, cr) = (
            if left.is_finite() { left } else { 0.0 },
            if right.is_finite() { right } else { 0.0 },
        );
        if self.config.bypass {
            return (cl, cr);
        }
        self.push_detector_sample(0.5 * (cl + cr));
        let (mut sl, mut sr) = (cl, cr);
        for slot in self.slots.iter_mut().take(self.config.total_slots()) {
            if slot.active && slot.envelope.current_depth_db > 0.01 {
                (sl, sr) = slot.biquad.process_stereo(sl, sr);
            }
        }
        (sl, sr)
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), SuppressorError> {
        if left.len() != right.len() {
            return Err(SuppressorError::InvalidBufferLength);
        }
        for i in 0..left.len() {
            (left[i], right[i]) = self.process_sample_stereo(left[i], right[i]);
        }
        Ok(())
    }

    fn push_detector_sample(&mut self, sample: f64) {
        self.goertzel.push_sample(sample);
        self.ring_buf[self.ring_write_pos] = sample;
        self.ring_write_pos = (self.ring_write_pos + 1) % AUTOCORR_WINDOW_LEN;
        self.block_energy_acc += sample * sample;
        self.block_peak_acc = self.block_peak_acc.max(sample.abs());
        self.block_sample_count += 1;
        if self.block_sample_count >= GOERTZEL_BLOCK_SIZE {
            self.analyze_completed_block();
        }
    }

    fn ordered_autocorr_window(&self) -> [f64; AUTOCORR_WINDOW_LEN] {
        let mut ordered = [0.0f64; AUTOCORR_WINDOW_LEN];
        for (i, dst) in ordered.iter_mut().enumerate() {
            *dst = self.ring_buf[(self.ring_write_pos + i) % AUTOCORR_WINDOW_LEN];
        }
        ordered
    }

    fn analyze_completed_block(&mut self) {
        let block_len = self.block_sample_count;
        let mean_sq = self.block_energy_acc / (block_len as f64).max(1.0);
        let (rms, peak_amp) = (sqrt_f64(mean_sq), self.block_peak_acc);
        self.block_sample_count = 0;
        self.block_energy_acc = 0.0;
        self.block_peak_acc = 0.0;

        let cfg = self.config;
        let peak = self.goertzel.evaluate_and_reset(block_len, mean_sq);
        let t = &mut self.telemetry;
        t.frames_analyzed = t.frames_analyzed.saturating_add(1);
        t.last_peak_freq_hz = peak.estimated_freq_hz;
        t.last_dominance_db = peak.dominance_db;
        t.last_bandpass_ratio = peak.bandpass_energy_ratio;

        let eff_thr = (cfg.peak_to_median_threshold_db + cfg.sensitivity.threshold_offset_db())
            .clamp(MIN_THRESHOLD_DB, MAX_THRESHOLD_DB);
        let req = cfg
            .confirmation_frames
            .saturating_add(cfg.sensitivity.confirmation_bonus_frames());

        if mean_sq > 1.0e-10
            && peak.dominance_db >= eff_thr
            && peak.bandpass_energy_ratio >= cfg.bandpass_ratio_threshold
        {
            let ordered = self.ordered_autocorr_window();
            let refined = self.fine_tune_frequency(&ordered, peak.estimated_freq_hz);
            let verdict = evaluate_harmonic_guard(
                &ordered,
                refined,
                cfg.sample_rate_hz,
                rms,
                peak_amp,
                &cfg.harmonic_guard,
            );
            self.telemetry.last_verdict = verdict;
            if verdict.is_musical_protected {
                self.telemetry.harmonic_guard_rejections =
                    self.telemetry.harmonic_guard_rejections.saturating_add(1);
                self.candidate_streak = 0;
            } else {
                if self.candidate_streak > 0
                    && freq_distance_cents(self.candidate_freq_hz, refined)
                        <= cfg.min_slot_separation_cents
                {
                    self.candidate_freq_hz = 0.5 * (self.candidate_freq_hz + refined);
                    self.candidate_streak = self.candidate_streak.saturating_add(1);
                } else {
                    (self.candidate_freq_hz, self.candidate_streak) = (refined, 1);
                }
                if self.candidate_streak >= req {
                    self.telemetry.feedback_detections =
                        self.telemetry.feedback_detections.saturating_add(1);
                    self.allocate_or_deepen_slot(self.candidate_freq_hz, peak.dominance_db);
                }
            }
        } else {
            self.candidate_streak = 0;
        }
        self.advance_slot_envelopes(block_len);
    }

    fn fine_tune_frequency(
        &self,
        ordered: &[f64; AUTOCORR_WINDOW_LEN],
        coarse_freq_hz: f64,
    ) -> f64 {
        let nyquist = self.config.sample_rate_hz * 0.48;
        let mut best_freq = coarse_freq_hz.clamp(MIN_ALLOWED_FREQ_HZ, nyquist);
        let mut best_power = goertzel_slice_power(ordered, best_freq, self.config.sample_rate_hz);
        let mut step = 0.045f64;
        for _ in 0..3 {
            for candidate in [
                (best_freq * (1.0 - step)).clamp(MIN_ALLOWED_FREQ_HZ, nyquist),
                (best_freq * (1.0 + step)).clamp(MIN_ALLOWED_FREQ_HZ, nyquist),
            ] {
                let p = goertzel_slice_power(ordered, candidate, self.config.sample_rate_hz);
                if p > best_power {
                    (best_power, best_freq) = (p, candidate);
                }
            }
            step *= 0.45;
        }
        best_freq
    }

    fn allocate_or_deepen_slot(&mut self, freq_hz: f64, dominance_db: f64) {
        let cfg = self.config;
        let total = cfg.total_slots();
        let mut best_existing: Option<(usize, f64)> = None;
        for (i, s) in self.slots[..total].iter().enumerate() {
            if s.active {
                let d = freq_distance_cents(s.center_freq_hz, freq_hz);
                if d <= cfg.min_slot_separation_cents && best_existing.is_none_or(|(_, bd)| d < bd)
                {
                    best_existing = Some((i, d));
                }
            }
        }
        if let Some((idx, _)) = best_existing {
            let slot = &mut self.slots[idx];
            if slot.mode == SlotAllocationMode::Live {
                slot.center_freq_hz = 0.75 * slot.center_freq_hz + 0.25 * freq_hz;
            }
            slot.peak_dominance_db = dominance_db;
            slot.last_triggered_frame = self.telemetry.frames_analyzed;
            slot.trigger_count = slot.trigger_count.saturating_add(1);
            slot.envelope
                .trigger_feedback(slot.mode, &cfg.envelope, cfg.sample_rate_hz);
            slot.sync_biquad(cfg.sample_rate_hz);
            return;
        }
        let live_start = cfg.fixed_slot_count;
        let target = if cfg.auto_assign_fixed_slots
            && let Some(idx) = self.slots[..live_start].iter().position(|s| !s.active)
        {
            Some((idx, SlotAllocationMode::Fixed, false))
        } else if let Some(rel) = self.slots[live_start..total].iter().position(|s| !s.active) {
            Some((live_start + rel, SlotAllocationMode::Live, false))
        } else {
            self.slots[live_start..total]
                .iter()
                .enumerate()
                .filter(|(_, s)| s.mode == SlotAllocationMode::Live)
                .min_by(|(_, a), (_, b)| {
                    a.last_triggered_frame
                        .cmp(&b.last_triggered_frame)
                        .then_with(|| {
                            a.envelope
                                .current_depth_db
                                .total_cmp(&b.envelope.current_depth_db)
                        })
                })
                .map(|(rel, _)| (live_start + rel, SlotAllocationMode::Live, true))
        };
        if let Some((idx, mode, evicted)) = target {
            if evicted {
                self.telemetry.live_slot_reassignments =
                    self.telemetry.live_slot_reassignments.saturating_add(1);
            }
            let slot = &mut self.slots[idx];
            slot.clear();
            slot.mode = mode;
            slot.active = true;
            slot.center_freq_hz = freq_hz;
            slot.q = cfg.notch_q;
            slot.peak_dominance_db = dominance_db;
            slot.last_triggered_frame = self.telemetry.frames_analyzed;
            slot.trigger_count = 1;
            slot.envelope
                .trigger_feedback(mode, &cfg.envelope, cfg.sample_rate_hz);
            slot.sync_biquad(cfg.sample_rate_hz);
        }
    }

    fn advance_slot_envelopes(&mut self, block_samples: usize) {
        let cfg = self.config;
        let mut max_depth = 0.0f64;
        for slot in self.slots.iter_mut().take(cfg.total_slots()) {
            if slot.active {
                let changed = slot.envelope.step_block(
                    block_samples,
                    slot.mode,
                    &cfg.envelope,
                    cfg.sample_rate_hz,
                );
                if slot.envelope.state == SlotLifecycleState::Inactive {
                    slot.clear();
                } else {
                    if changed {
                        slot.sync_biquad(cfg.sample_rate_hz);
                    }
                    max_depth = max_depth.max(slot.envelope.current_depth_db);
                }
            }
        }
        self.telemetry.max_active_attenuation_db = max_depth;
    }

    fn refresh_max_attenuation_telemetry(&mut self) {
        let total = self.config.total_slots();
        self.telemetry.max_active_attenuation_db = self.slots[..total]
            .iter()
            .filter(|s| s.active)
            .fold(0.0f64, |acc, s| acc.max(s.envelope.current_depth_db));
    }
}
