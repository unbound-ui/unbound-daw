use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MeterScale {
    PpmTypeI,
    PpmTypeIIa,
    PpmNordic,
    Vu,
    K12,
    K14,
    K20,
}

impl MeterScale {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PpmTypeI => "PPM Type I (DIN)",
            Self::PpmTypeIIa => "PPM Type IIa (BBC)",
            Self::PpmNordic => "PPM Nordic (N9)",
            Self::Vu => "VU (ANSI C16.5)",
            Self::K12 => "K-12",
            Self::K14 => "K-14",
            Self::K20 => "K-20",
        }
    }

    pub fn is_k_system(self) -> bool {
        matches!(self, Self::K12 | Self::K14 | Self::K20)
    }

    pub fn is_ppm(self) -> bool {
        matches!(self, Self::PpmTypeI | Self::PpmTypeIIa | Self::PpmNordic)
    }

    pub fn uses_rms_ballistics(self) -> bool {
        matches!(self, Self::Vu | Self::K12 | Self::K14 | Self::K20)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MeterZone {
    Green,
    Amber,
    Red,
}

impl MeterZone {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Green => "绿色安全区",
            Self::Amber => "琥珀预警区",
            Self::Red => "红色过载区",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BallisticsProfile {
    pub scale: MeterScale,
    pub reference_dbfs: f64,
    pub attack_time_ms: f64,
    pub release_time_ms: f64,
    pub release_span_db: f64,
    pub display_min_db: f64,
    pub display_max_db: f64,
    pub green_zone_max_db: f64,
    pub amber_zone_max_db: f64,
    pub peak_hold_ms: u32,
    pub peak_decay_db_per_sec: f64,
    pub overshoot_limit_db: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BallisticsError {
    InvalidSampleRate(u32),
    InvalidBlockSize(usize),
    NonFiniteSample(usize),
    NonFiniteLevel(f64),
    InvalidTimeConstant {
        name: &'static str,
        value_ms: f64,
    },
    InvalidRange {
        min_db: f64,
        max_db: f64,
    },
    InvalidReleaseSpan(f64),
    InvalidZoneThresholds {
        green_max_db: f64,
        amber_max_db: f64,
    },
    InvalidPeakHold(u32),
    InvalidPeakDecay(f64),
    InvalidOvershootLimit(f64),
    InvalidReferenceLevel(f64),
    ChannelNotFound(String),
    DuplicateChannel(String),
    EmptyChannelId,
}

impl fmt::Display for BallisticsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "无效采样率：{rate} Hz，必须位于 8000..=384000 范围内")
            }
            Self::InvalidBlockSize(size) => {
                write!(f, "无效采样块大小：{size}，不能为空")
            }
            Self::NonFiniteSample(index) => {
                write!(f, "采样索引 {index} 包含非有限数值（NaN 或无穷大）")
            }
            Self::NonFiniteLevel(value) => {
                write!(f, "电平值非有限：{value}")
            }
            Self::InvalidTimeConstant { name, value_ms } => {
                write!(f, "时间常数 {name} 无效：{value_ms} ms，必须为正的有限数值")
            }
            Self::InvalidRange { min_db, max_db } => {
                write!(
                    f,
                    "显示范围无效：最小值 {min_db} dB 必须小于最大值 {max_db} dB"
                )
            }
            Self::InvalidReleaseSpan(span) => {
                write!(f, "回落跨度无效：{span} dB，必须为正的有限数值")
            }
            Self::InvalidZoneThresholds {
                green_max_db,
                amber_max_db,
            } => {
                write!(
                    f,
                    "分区阈值无效：绿区上限 {green_max_db} dB 必须小于琥珀区上限 {amber_max_db} dB"
                )
            }
            Self::InvalidPeakHold(hold_ms) => {
                write!(f, "峰值保持时长无效：{hold_ms} ms，不得超过 60000 ms")
            }
            Self::InvalidPeakDecay(decay) => {
                write!(f, "峰值衰减速率无效：{decay} dB/s，必须为正的有限数值")
            }
            Self::InvalidOvershootLimit(limit) => {
                write!(f, "过冲容差无效：{limit} dB，必须为非负有限数值")
            }
            Self::InvalidReferenceLevel(ref_db) => {
                write!(
                    f,
                    "参考电平无效：{ref_db} dBFS，必须为有限且不高于 0.0 dBFS"
                )
            }
            Self::ChannelNotFound(id) => {
                write!(f, "未找到电平表通道：{id}")
            }
            Self::DuplicateChannel(id) => {
                write!(f, "电平表通道已存在：{id}")
            }
            Self::EmptyChannelId => write!(f, "电平表通道标识不能为空"),
        }
    }
}

impl std::error::Error for BallisticsError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BallisticsCoefficients {
    pub sample_rate_hz: u32,
    pub dt_seconds: f64,
    pub attack_coeff: f64,
    pub release_coeff: f64,
    pub peak_decay_per_sample_db: f64,
    pub peak_hold_samples: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeterSnapshot {
    pub scale: MeterScale,
    pub level_dbfs: f64,
    pub level_scale_db: f64,
    pub peak_hold_dbfs: f64,
    pub peak_hold_scale_db: f64,
    pub zone: MeterZone,
    pub clip_latched: bool,
    pub clip_count: u64,
    pub is_holding_peak: bool,
    pub normalized_level: f64,
    pub normalized_peak_hold: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeterChannelState {
    profile: BallisticsProfile,
    coeffs: BallisticsCoefficients,
    level_dbfs: f64,
    envelope_linear: f64,
    peak_hold_dbfs: f64,
    peak_hold_remaining_samples: u64,
    clip_latched: bool,
    clip_count: u64,
    processed_samples: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeterBankSummary {
    pub total_channels: usize,
    pub clipping_channels: usize,
    pub holding_peak_channels: usize,
    pub loudest_channel_id: Option<String>,
    pub loudest_scale_db: Option<f64>,
    pub scale_counts: BTreeMap<MeterScale, usize>,
}

#[derive(Clone, Debug, Default)]
pub struct MeterBank {
    channels: BTreeMap<String, MeterChannelState>,
}

pub fn all_supported_scales() -> Vec<MeterScale> {
    vec![
        MeterScale::PpmTypeI,
        MeterScale::PpmTypeIIa,
        MeterScale::PpmNordic,
        MeterScale::Vu,
        MeterScale::K12,
        MeterScale::K14,
        MeterScale::K20,
    ]
}

pub fn default_profile(scale: MeterScale) -> BallisticsProfile {
    match scale {
        MeterScale::PpmTypeI => BallisticsProfile {
            scale,
            reference_dbfs: -9.0,
            attack_time_ms: 5.0,
            release_time_ms: 1700.0,
            release_span_db: 20.0,
            display_min_db: -50.0,
            display_max_db: 9.0,
            green_zone_max_db: 0.0,
            amber_zone_max_db: 6.0,
            peak_hold_ms: 1500,
            peak_decay_db_per_sec: 12.0,
            overshoot_limit_db: 0.5,
        },
        MeterScale::PpmTypeIIa => BallisticsProfile {
            scale,
            reference_dbfs: -18.0,
            attack_time_ms: 10.0,
            release_time_ms: 2800.0,
            release_span_db: 24.0,
            display_min_db: -36.0,
            display_max_db: 12.0,
            green_zone_max_db: 4.0,
            amber_zone_max_db: 8.0,
            peak_hold_ms: 2000,
            peak_decay_db_per_sec: 10.0,
            overshoot_limit_db: 0.5,
        },
        MeterScale::PpmNordic => BallisticsProfile {
            scale,
            reference_dbfs: -18.0,
            attack_time_ms: 5.0,
            release_time_ms: 1700.0,
            release_span_db: 20.0,
            display_min_db: -42.0,
            display_max_db: 12.0,
            green_zone_max_db: 0.0,
            amber_zone_max_db: 9.0,
            peak_hold_ms: 1500,
            peak_decay_db_per_sec: 12.0,
            overshoot_limit_db: 0.5,
        },
        MeterScale::Vu => BallisticsProfile {
            scale,
            reference_dbfs: -18.0,
            attack_time_ms: 300.0,
            release_time_ms: 300.0,
            release_span_db: 20.0,
            display_min_db: -20.0,
            display_max_db: 3.0,
            green_zone_max_db: 0.0,
            amber_zone_max_db: 2.0,
            peak_hold_ms: 1000,
            peak_decay_db_per_sec: 16.0,
            overshoot_limit_db: 1.5,
        },
        MeterScale::K12 => BallisticsProfile {
            scale,
            reference_dbfs: -12.0,
            attack_time_ms: 600.0,
            release_time_ms: 1700.0,
            release_span_db: 26.0,
            display_min_db: -60.0,
            display_max_db: 12.0,
            green_zone_max_db: 0.0,
            amber_zone_max_db: 4.0,
            peak_hold_ms: 1500,
            peak_decay_db_per_sec: 20.0,
            overshoot_limit_db: 0.25,
        },
        MeterScale::K14 => BallisticsProfile {
            scale,
            reference_dbfs: -14.0,
            attack_time_ms: 600.0,
            release_time_ms: 1700.0,
            release_span_db: 26.0,
            display_min_db: -60.0,
            display_max_db: 14.0,
            green_zone_max_db: 0.0,
            amber_zone_max_db: 4.0,
            peak_hold_ms: 1500,
            peak_decay_db_per_sec: 20.0,
            overshoot_limit_db: 0.25,
        },
        MeterScale::K20 => BallisticsProfile {
            scale,
            reference_dbfs: -20.0,
            attack_time_ms: 600.0,
            release_time_ms: 1700.0,
            release_span_db: 26.0,
            display_min_db: -60.0,
            display_max_db: 20.0,
            green_zone_max_db: 0.0,
            amber_zone_max_db: 4.0,
            peak_hold_ms: 1500,
            peak_decay_db_per_sec: 20.0,
            overshoot_limit_db: 0.25,
        },
    }
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), BallisticsError> {
    if !(8_000..=384_000).contains(&sample_rate_hz) {
        return Err(BallisticsError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

pub fn validate_profile(profile: &BallisticsProfile) -> Result<(), BallisticsError> {
    if !profile.reference_dbfs.is_finite() || profile.reference_dbfs > 0.0 {
        return Err(BallisticsError::InvalidReferenceLevel(
            profile.reference_dbfs,
        ));
    }
    if !profile.attack_time_ms.is_finite() || profile.attack_time_ms <= 0.0 {
        return Err(BallisticsError::InvalidTimeConstant {
            name: "起音时间",
            value_ms: profile.attack_time_ms,
        });
    }
    if !profile.release_time_ms.is_finite() || profile.release_time_ms <= 0.0 {
        return Err(BallisticsError::InvalidTimeConstant {
            name: "回落时间",
            value_ms: profile.release_time_ms,
        });
    }
    if !profile.release_span_db.is_finite() || profile.release_span_db <= 0.0 {
        return Err(BallisticsError::InvalidReleaseSpan(profile.release_span_db));
    }
    if !profile.display_min_db.is_finite()
        || !profile.display_max_db.is_finite()
        || profile.display_min_db >= profile.display_max_db
    {
        return Err(BallisticsError::InvalidRange {
            min_db: profile.display_min_db,
            max_db: profile.display_max_db,
        });
    }
    if !profile.green_zone_max_db.is_finite()
        || !profile.amber_zone_max_db.is_finite()
        || profile.green_zone_max_db >= profile.amber_zone_max_db
    {
        return Err(BallisticsError::InvalidZoneThresholds {
            green_max_db: profile.green_zone_max_db,
            amber_max_db: profile.amber_zone_max_db,
        });
    }
    if profile.peak_hold_ms > 60_000 {
        return Err(BallisticsError::InvalidPeakHold(profile.peak_hold_ms));
    }
    if !profile.peak_decay_db_per_sec.is_finite() || profile.peak_decay_db_per_sec <= 0.0 {
        return Err(BallisticsError::InvalidPeakDecay(
            profile.peak_decay_db_per_sec,
        ));
    }
    if !profile.overshoot_limit_db.is_finite() || profile.overshoot_limit_db < 0.0 {
        return Err(BallisticsError::InvalidOvershootLimit(
            profile.overshoot_limit_db,
        ));
    }
    Ok(())
}

pub fn compute_time_constant_coeff(
    name: &'static str,
    time_ms: f64,
    dt_seconds: f64,
) -> Result<f64, BallisticsError> {
    if !time_ms.is_finite() || time_ms <= 0.0 {
        return Err(BallisticsError::InvalidTimeConstant {
            name,
            value_ms: time_ms,
        });
    }
    if !dt_seconds.is_finite() || dt_seconds <= 0.0 {
        return Err(BallisticsError::InvalidTimeConstant {
            name: "采样周期",
            value_ms: dt_seconds * 1000.0,
        });
    }
    let tau_seconds = time_ms / 1000.0;
    Ok((-dt_seconds / tau_seconds).exp())
}

pub fn compute_coefficients(
    profile: &BallisticsProfile,
    sample_rate_hz: u32,
) -> Result<BallisticsCoefficients, BallisticsError> {
    validate_sample_rate(sample_rate_hz)?;
    validate_profile(profile)?;
    let dt_seconds = 1.0 / f64::from(sample_rate_hz);
    let attack_coeff = compute_time_constant_coeff("起音时间", profile.attack_time_ms, dt_seconds)?;
    let release_coeff =
        compute_time_constant_coeff("回落时间", profile.release_time_ms, dt_seconds)?;
    let peak_decay_per_sample_db = profile.peak_decay_db_per_sec * dt_seconds;
    let hold_samples_f64 = (f64::from(profile.peak_hold_ms) / 1000.0) * f64::from(sample_rate_hz);
    let peak_hold_samples = hold_samples_f64.round().max(0.0) as u64;
    Ok(BallisticsCoefficients {
        sample_rate_hz,
        dt_seconds,
        attack_coeff,
        release_coeff,
        peak_decay_per_sample_db,
        peak_hold_samples,
    })
}

pub fn linear_to_dbfs(amplitude: f64, floor_db: f64) -> f64 {
    let abs_amp = amplitude.abs();
    if !abs_amp.is_finite() || abs_amp <= 0.0 {
        return floor_db;
    }
    let db = 20.0 * abs_amp.log10();
    db.max(floor_db)
}

pub fn dbfs_to_linear(dbfs: f64) -> f64 {
    if !dbfs.is_finite() {
        return 0.0;
    }
    10.0_f64.powf(dbfs / 20.0)
}

pub fn dbfs_to_scale_db(dbfs: f64, reference_dbfs: f64) -> f64 {
    dbfs - reference_dbfs
}

pub fn scale_db_to_dbfs(scale_db: f64, reference_dbfs: f64) -> f64 {
    scale_db + reference_dbfs
}

pub fn normalize_scale_db(scale_db: f64, profile: &BallisticsProfile) -> f64 {
    let span = profile.display_max_db - profile.display_min_db;
    if !scale_db.is_finite() || !span.is_finite() || span <= 0.0 {
        return 0.0;
    }
    ((scale_db - profile.display_min_db) / span).clamp(0.0, 1.0)
}

pub fn classify_meter_zone(scale_db: f64, profile: &BallisticsProfile) -> MeterZone {
    if scale_db <= profile.green_zone_max_db {
        MeterZone::Green
    } else if scale_db <= profile.amber_zone_max_db {
        MeterZone::Amber
    } else {
        MeterZone::Red
    }
}

pub fn release_decay_db_per_sec(profile: &BallisticsProfile) -> Result<f64, BallisticsError> {
    validate_profile(profile)?;
    Ok(profile.release_span_db / (profile.release_time_ms / 1000.0))
}

impl MeterChannelState {
    pub fn new(profile: BallisticsProfile, sample_rate_hz: u32) -> Result<Self, BallisticsError> {
        let coeffs = compute_coefficients(&profile, sample_rate_hz)?;
        let floor_dbfs = scale_db_to_dbfs(profile.display_min_db, profile.reference_dbfs);
        Ok(Self {
            profile,
            coeffs,
            level_dbfs: floor_dbfs,
            envelope_linear: 0.0,
            peak_hold_dbfs: floor_dbfs,
            peak_hold_remaining_samples: 0,
            clip_latched: false,
            clip_count: 0,
            processed_samples: 0,
        })
    }

    pub fn profile(&self) -> &BallisticsProfile {
        &self.profile
    }

    pub fn coefficients(&self) -> BallisticsCoefficients {
        self.coeffs
    }

    pub fn processed_samples(&self) -> u64 {
        self.processed_samples
    }

    pub fn set_profile(&mut self, profile: BallisticsProfile) -> Result<(), BallisticsError> {
        let coeffs = compute_coefficients(&profile, self.coeffs.sample_rate_hz)?;
        let floor_dbfs = scale_db_to_dbfs(profile.display_min_db, profile.reference_dbfs);
        self.profile = profile;
        self.coeffs = coeffs;
        if self.level_dbfs < floor_dbfs {
            self.level_dbfs = floor_dbfs;
        }
        if self.peak_hold_dbfs < floor_dbfs {
            self.peak_hold_dbfs = floor_dbfs;
            self.peak_hold_remaining_samples = 0;
        }
        Ok(())
    }

    pub fn process_sample(&mut self, sample: f64) -> Result<MeterSnapshot, BallisticsError> {
        if !sample.is_finite() {
            return Err(BallisticsError::NonFiniteSample(0));
        }
        self.apply_single_sample(sample);
        Ok(self.snapshot())
    }

    pub fn process_block(&mut self, samples: &[f64]) -> Result<MeterSnapshot, BallisticsError> {
        if samples.is_empty() {
            return Err(BallisticsError::InvalidBlockSize(0));
        }
        for (idx, sample) in samples.iter().enumerate() {
            if !sample.is_finite() {
                return Err(BallisticsError::NonFiniteSample(idx));
            }
        }
        for sample in samples {
            self.apply_single_sample(*sample);
        }
        Ok(self.snapshot())
    }

    fn apply_single_sample(&mut self, sample: f64) {
        let floor_dbfs = scale_db_to_dbfs(self.profile.display_min_db, self.profile.reference_dbfs);
        let detector_linear = if self.profile.scale.uses_rms_ballistics() {
            sample * sample
        } else {
            sample.abs()
        };

        let coeff = if detector_linear > self.envelope_linear {
            self.coeffs.attack_coeff
        } else {
            self.coeffs.release_coeff
        };
        self.envelope_linear = coeff * self.envelope_linear + (1.0 - coeff) * detector_linear;

        let linear_for_db = if self.profile.scale.uses_rms_ballistics() {
            self.envelope_linear.max(0.0).sqrt()
        } else {
            self.envelope_linear.max(0.0)
        };
        self.level_dbfs = linear_to_dbfs(linear_for_db, floor_dbfs);

        let instant_abs = sample.abs();
        let instant_dbfs = linear_to_dbfs(instant_abs, floor_dbfs);
        if instant_abs >= 1.0 {
            self.clip_latched = true;
            self.clip_count = self.clip_count.saturating_add(1);
        }

        if instant_dbfs >= self.peak_hold_dbfs {
            self.peak_hold_dbfs = instant_dbfs;
            self.peak_hold_remaining_samples = self.coeffs.peak_hold_samples;
        } else if self.peak_hold_remaining_samples > 0 {
            self.peak_hold_remaining_samples = self.peak_hold_remaining_samples.saturating_sub(1);
        } else {
            self.peak_hold_dbfs =
                (self.peak_hold_dbfs - self.coeffs.peak_decay_per_sample_db).max(floor_dbfs);
        }

        self.processed_samples = self.processed_samples.saturating_add(1);
    }

    pub fn snapshot(&self) -> MeterSnapshot {
        let level_scale_db = dbfs_to_scale_db(self.level_dbfs, self.profile.reference_dbfs);
        let peak_hold_scale_db = dbfs_to_scale_db(self.peak_hold_dbfs, self.profile.reference_dbfs);
        let zone = classify_meter_zone(level_scale_db, &self.profile);
        MeterSnapshot {
            scale: self.profile.scale,
            level_dbfs: self.level_dbfs,
            level_scale_db,
            peak_hold_dbfs: self.peak_hold_dbfs,
            peak_hold_scale_db,
            zone,
            clip_latched: self.clip_latched,
            clip_count: self.clip_count,
            is_holding_peak: self.peak_hold_remaining_samples > 0,
            normalized_level: normalize_scale_db(level_scale_db, &self.profile),
            normalized_peak_hold: normalize_scale_db(peak_hold_scale_db, &self.profile),
        }
    }

    pub fn reset_peak_hold(&mut self) {
        let floor_dbfs = scale_db_to_dbfs(self.profile.display_min_db, self.profile.reference_dbfs);
        self.peak_hold_dbfs = floor_dbfs;
        self.peak_hold_remaining_samples = 0;
    }

    pub fn clear_clip(&mut self) {
        self.clip_latched = false;
        self.clip_count = 0;
    }

    pub fn reset(&mut self) {
        let floor_dbfs = scale_db_to_dbfs(self.profile.display_min_db, self.profile.reference_dbfs);
        self.level_dbfs = floor_dbfs;
        self.envelope_linear = 0.0;
        self.peak_hold_dbfs = floor_dbfs;
        self.peak_hold_remaining_samples = 0;
        self.clip_latched = false;
        self.clip_count = 0;
        self.processed_samples = 0;
    }
}

impl MeterBank {
    pub fn new() -> Self {
        Self {
            channels: BTreeMap::new(),
        }
    }

    pub fn register_channel(
        &mut self,
        channel_id: impl Into<String>,
        profile: BallisticsProfile,
        sample_rate_hz: u32,
    ) -> Result<(), BallisticsError> {
        let id = channel_id.into();
        if id.trim().is_empty() {
            return Err(BallisticsError::EmptyChannelId);
        }
        if self.channels.contains_key(&id) {
            return Err(BallisticsError::DuplicateChannel(id));
        }
        let state = MeterChannelState::new(profile, sample_rate_hz)?;
        self.channels.insert(id, state);
        Ok(())
    }

    pub fn remove_channel(&mut self, channel_id: &str) -> Result<(), BallisticsError> {
        if self.channels.remove(channel_id).is_none() {
            return Err(BallisticsError::ChannelNotFound(channel_id.to_string()));
        }
        Ok(())
    }

    pub fn set_channel_profile(
        &mut self,
        channel_id: &str,
        profile: BallisticsProfile,
    ) -> Result<(), BallisticsError> {
        let Some(state) = self.channels.get_mut(channel_id) else {
            return Err(BallisticsError::ChannelNotFound(channel_id.to_string()));
        };
        state.set_profile(profile)
    }

    pub fn process_channel_block(
        &mut self,
        channel_id: &str,
        samples: &[f64],
    ) -> Result<MeterSnapshot, BallisticsError> {
        let Some(state) = self.channels.get_mut(channel_id) else {
            return Err(BallisticsError::ChannelNotFound(channel_id.to_string()));
        };
        state.process_block(samples)
    }

    pub fn snapshot_channel(&self, channel_id: &str) -> Result<MeterSnapshot, BallisticsError> {
        let Some(state) = self.channels.get(channel_id) else {
            return Err(BallisticsError::ChannelNotFound(channel_id.to_string()));
        };
        Ok(state.snapshot())
    }

    pub fn snapshot_all(&self) -> BTreeMap<String, MeterSnapshot> {
        let mut out = BTreeMap::new();
        for (id, state) in &self.channels {
            out.insert(id.clone(), state.snapshot());
        }
        out
    }

    pub fn active_clip_channels(&self) -> BTreeSet<String> {
        let mut clipped = BTreeSet::new();
        for (id, state) in &self.channels {
            if state.clip_latched {
                clipped.insert(id.clone());
            }
        }
        clipped
    }

    pub fn clear_all_clips(&mut self) {
        for state in self.channels.values_mut() {
            state.clear_clip();
        }
    }

    pub fn reset_all_peak_holds(&mut self) {
        for state in self.channels.values_mut() {
            state.reset_peak_hold();
        }
    }

    pub fn summary(&self) -> MeterBankSummary {
        let mut clipping_channels = 0usize;
        let mut holding_peak_channels = 0usize;
        let mut loudest_channel_id: Option<String> = None;
        let mut loudest_scale_db: Option<f64> = None;
        let mut scale_counts: BTreeMap<MeterScale, usize> = BTreeMap::new();

        for (id, state) in &self.channels {
            let snap = state.snapshot();
            if snap.clip_latched {
                clipping_channels = clipping_channels.saturating_add(1);
            }
            if snap.is_holding_peak {
                holding_peak_channels = holding_peak_channels.saturating_add(1);
            }
            *scale_counts.entry(snap.scale).or_insert(0) += 1;
            let replace_loudest = match loudest_scale_db {
                None => true,
                Some(best) => snap.level_scale_db > best,
            };
            if replace_loudest {
                loudest_scale_db = Some(snap.level_scale_db);
                loudest_channel_id = Some(id.clone());
            }
        }

        MeterBankSummary {
            total_channels: self.channels.len(),
            clipping_channels,
            holding_peak_channels,
            loudest_channel_id,
            loudest_scale_db,
            scale_counts,
        }
    }
}

#[cfg(test)]
mod tests;
