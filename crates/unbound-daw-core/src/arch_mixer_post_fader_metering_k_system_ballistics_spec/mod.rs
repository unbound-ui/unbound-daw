use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FLOOR_DBFS: f64 = -72.0;
const MAX_FADER_DB: f64 = 24.0;
const MIN_FADER_DB: f64 = -96.0;
const MIN_DECAY_DB_PER_SEC: f64 = 1.0;
const MAX_DECAY_DB_PER_SEC: f64 = 120.0;
const MAX_HOLD_MS: f64 = 30_000.0;
const MAX_RMS_WINDOW_MS: f64 = 10_000.0;
const MAX_ATTACK_MS: f64 = 500.0;
const DEFAULT_AMBER_THRESHOLD_K: f64 = 0.0;
const DEFAULT_RED_THRESHOLD_K: f64 = 4.0;
const DEFAULT_K_DECAY_DB_PER_SEC: f64 = 26.0 / 3.0;
const DEFAULT_RMS_WINDOW_MS: f64 = 600.0;
const DEFAULT_PEAK_HOLD_MS: f64 = 1500.0;
const DEFAULT_CLIP_THRESHOLD_DBFS: f64 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KSystemScale {
    K12,
    K14,
    K20,
}

impl KSystemScale {
    pub fn reference_dbfs(self) -> f64 {
        match self {
            Self::K12 => -12.0,
            Self::K14 => -14.0,
            Self::K20 => -20.0,
        }
    }

    pub fn headroom_db(self) -> f64 {
        -self.reference_dbfs()
    }

    pub fn dbfs_to_k(self, dbfs: f64) -> f64 {
        if dbfs <= FLOOR_DBFS {
            return FLOOR_DBFS - self.reference_dbfs();
        }
        dbfs - self.reference_dbfs()
    }

    pub fn k_to_dbfs(self, k_db: f64) -> f64 {
        (k_db + self.reference_dbfs()).max(FLOOR_DBFS)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::K12 => "K-12",
            Self::K14 => "K-14",
            Self::K20 => "K-20",
        }
    }

    pub fn classify_zone(self, dbfs: f64, clip_threshold_dbfs: f64) -> MeterZone {
        if dbfs >= clip_threshold_dbfs {
            return MeterZone::Over;
        }
        let k_db = self.dbfs_to_k(dbfs);
        if k_db > DEFAULT_RED_THRESHOLD_K {
            MeterZone::Red
        } else if k_db > DEFAULT_AMBER_THRESHOLD_K {
            MeterZone::Amber
        } else {
            MeterZone::Green
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MeterZone {
    Green,
    Amber,
    Red,
    Over,
}

impl MeterZone {
    pub fn label(self) -> &'static str {
        match self {
            Self::Green => "绿色安全区",
            Self::Amber => "琥珀预警区",
            Self::Red => "红色峰值区",
            Self::Over => "削波过载区",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MeterTapPoint {
    PreFader,
    PostFader,
}

impl MeterTapPoint {
    pub fn label(self) -> &'static str {
        match self {
            Self::PreFader => "推子前",
            Self::PostFader => "推子后",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TapSwitchPolicy {
    PreservePeakHold,
    ClearPeakHold,
    ReleasePeakHold,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BallisticsProfile {
    pub peak_attack_ms: f64,
    pub peak_decay_db_per_sec: f64,
    pub peak_hold_ms: f64,
    pub rms_window_ms: f64,
    pub clip_threshold_dbfs: f64,
}

impl Default for BallisticsProfile {
    fn default() -> Self {
        Self::k_system_default()
    }
}

impl BallisticsProfile {
    pub fn k_system_default() -> Self {
        Self {
            peak_attack_ms: 0.0,
            peak_decay_db_per_sec: DEFAULT_K_DECAY_DB_PER_SEC,
            peak_hold_ms: DEFAULT_PEAK_HOLD_MS,
            rms_window_ms: DEFAULT_RMS_WINDOW_MS,
            clip_threshold_dbfs: DEFAULT_CLIP_THRESHOLD_DBFS,
        }
    }

    pub fn validate(&self) -> Result<(), MeterSpecError> {
        if !self.peak_attack_ms.is_finite()
            || self.peak_attack_ms < 0.0
            || self.peak_attack_ms > MAX_ATTACK_MS
        {
            return Err(MeterSpecError::InvalidParameter {
                field: "峰值起振时间",
                detail: "必须位于 0.0 到 500.0 毫秒之间",
            });
        }
        if !self.peak_decay_db_per_sec.is_finite()
            || self.peak_decay_db_per_sec < MIN_DECAY_DB_PER_SEC
            || self.peak_decay_db_per_sec > MAX_DECAY_DB_PER_SEC
        {
            return Err(MeterSpecError::InvalidParameter {
                field: "峰值衰减速率",
                detail: "必须位于 1.0 到 120.0 dB/秒 之间",
            });
        }
        if !self.peak_hold_ms.is_finite()
            || self.peak_hold_ms < 0.0
            || self.peak_hold_ms > MAX_HOLD_MS
        {
            return Err(MeterSpecError::InvalidParameter {
                field: "峰值保持时长",
                detail: "必须位于 0.0 到 30000.0 毫秒之间",
            });
        }
        if !self.rms_window_ms.is_finite()
            || self.rms_window_ms <= 0.0
            || self.rms_window_ms > MAX_RMS_WINDOW_MS
        {
            return Err(MeterSpecError::InvalidParameter {
                field: "RMS 积分窗口",
                detail: "必须大于 0.0 且不超过 10000.0 毫秒",
            });
        }
        if !self.clip_threshold_dbfs.is_finite()
            || self.clip_threshold_dbfs < -12.0
            || self.clip_threshold_dbfs > 6.0
        {
            return Err(MeterSpecError::InvalidParameter {
                field: "削波门限",
                detail: "必须位于 -12.0 到 6.0 dBFS 之间",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MeterSpecError {
    EmptyChannelId,
    DuplicateChannelId(String),
    ChannelNotFound(String),
    InvalidParameter {
        field: &'static str,
        detail: &'static str,
    },
    InvalidSample {
        detail: &'static str,
    },
    EmptyBank,
}

impl fmt::Display for MeterSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChannelId => write!(f, "通道标识不能为空"),
            Self::DuplicateChannelId(id) => write!(f, "通道标识已存在: {id}"),
            Self::ChannelNotFound(id) => write!(f, "未找到指定通道: {id}"),
            Self::InvalidParameter { field, detail } => write!(f, "参数 {field} 无效: {detail}"),
            Self::InvalidSample { detail } => write!(f, "采样数据无效: {detail}"),
            Self::EmptyBank => write!(f, "表头组中没有任何已注册通道"),
        }
    }
}

impl std::error::Error for MeterSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMeterConfig {
    pub channel_id: String,
    pub scale: KSystemScale,
    pub tap_point: MeterTapPoint,
    pub switch_policy: TapSwitchPolicy,
    pub ballistics: BallisticsProfile,
    pub fader_gain_db: f64,
    pub muted: bool,
}

impl ChannelMeterConfig {
    pub fn new(channel_id: impl Into<String>, scale: KSystemScale) -> Self {
        Self {
            channel_id: channel_id.into(),
            scale,
            tap_point: MeterTapPoint::PostFader,
            switch_policy: TapSwitchPolicy::ClearPeakHold,
            ballistics: BallisticsProfile::k_system_default(),
            fader_gain_db: 0.0,
            muted: false,
        }
    }

    pub fn validate(&self) -> Result<(), MeterSpecError> {
        if self.channel_id.trim().is_empty() {
            return Err(MeterSpecError::EmptyChannelId);
        }
        validate_fader_gain_db(self.fader_gain_db)?;
        self.ballistics.validate()
    }
}

fn validate_fader_gain_db(gain_db: f64) -> Result<(), MeterSpecError> {
    if !gain_db.is_finite() || !(MIN_FADER_DB..=MAX_FADER_DB).contains(&gain_db) {
        return Err(MeterSpecError::InvalidParameter {
            field: "推子增益",
            detail: "必须位于 -96.0 到 24.0 dB 之间",
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelMeterSample {
    pub pre_fader_peak_dbfs: f64,
    pub pre_fader_rms_dbfs: f64,
    pub dt_ms: f64,
}

impl ChannelMeterSample {
    pub fn validate(&self) -> Result<(), MeterSpecError> {
        if !self.pre_fader_peak_dbfs.is_finite() || !self.pre_fader_rms_dbfs.is_finite() {
            return Err(MeterSpecError::InvalidSample {
                detail: "峰值与 RMS 电平必须为有限浮点数",
            });
        }
        if !self.dt_ms.is_finite() || self.dt_ms <= 0.0 {
            return Err(MeterSpecError::InvalidSample {
                detail: "帧间隔时间必须为大于 0.0 的有限值",
            });
        }
        if self.pre_fader_rms_dbfs > self.pre_fader_peak_dbfs + 1e-6 {
            return Err(MeterSpecError::InvalidSample {
                detail: "RMS 电平不能高于瞬时峰值电平",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeterFrame {
    pub channel_id: String,
    pub tap_point: MeterTapPoint,
    pub scale: KSystemScale,
    pub instant_peak_dbfs: f64,
    pub instant_peak_k: f64,
    pub ballistic_peak_dbfs: f64,
    pub ballistic_peak_k: f64,
    pub rms_dbfs: f64,
    pub rms_k: f64,
    pub peak_hold_dbfs: f64,
    pub peak_hold_k: f64,
    pub hold_remaining_ms: f64,
    pub clip_latched: bool,
    pub zone: MeterZone,
    pub crest_factor_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMeterState {
    config: ChannelMeterConfig,
    instant_peak_dbfs: f64,
    ballistic_peak_dbfs: f64,
    rms_dbfs: f64,
    peak_hold_dbfs: f64,
    hold_remaining_ms: f64,
    clip_latched: bool,
}

impl ChannelMeterState {
    pub fn new(config: ChannelMeterConfig) -> Result<Self, MeterSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            instant_peak_dbfs: FLOOR_DBFS,
            ballistic_peak_dbfs: FLOOR_DBFS,
            rms_dbfs: FLOOR_DBFS,
            peak_hold_dbfs: FLOOR_DBFS,
            hold_remaining_ms: 0.0,
            clip_latched: false,
        })
    }

    pub fn config(&self) -> &ChannelMeterConfig {
        &self.config
    }

    pub fn effective_level(&self, pre_fader_dbfs: f64) -> f64 {
        let clamped = pre_fader_dbfs.max(FLOOR_DBFS);
        match self.config.tap_point {
            MeterTapPoint::PreFader => clamped,
            MeterTapPoint::PostFader => {
                if self.config.muted || self.config.fader_gain_db <= MIN_FADER_DB {
                    FLOOR_DBFS
                } else {
                    (clamped + self.config.fader_gain_db).max(FLOOR_DBFS)
                }
            }
        }
    }

    pub fn apply_sample(
        &mut self,
        sample: &ChannelMeterSample,
    ) -> Result<MeterFrame, MeterSpecError> {
        sample.validate()?;
        let dt_sec = sample.dt_ms / 1000.0;
        let target_peak = self.effective_level(sample.pre_fader_peak_dbfs);
        let target_rms = self.effective_level(sample.pre_fader_rms_dbfs);
        self.instant_peak_dbfs = target_peak;

        if target_peak >= self.ballistic_peak_dbfs {
            if self.config.ballistics.peak_attack_ms <= 0.0 {
                self.ballistic_peak_dbfs = target_peak;
            } else {
                let coeff = 1.0 - (-sample.dt_ms / self.config.ballistics.peak_attack_ms).exp();
                self.ballistic_peak_dbfs += (target_peak - self.ballistic_peak_dbfs) * coeff;
            }
        } else {
            let decay_db = self.config.ballistics.peak_decay_db_per_sec * dt_sec;
            self.ballistic_peak_dbfs = (self.ballistic_peak_dbfs - decay_db)
                .max(target_peak)
                .max(FLOOR_DBFS);
        }

        let rms_coeff = 1.0 - (-sample.dt_ms / self.config.ballistics.rms_window_ms).exp();
        self.rms_dbfs = (self.rms_dbfs + (target_rms - self.rms_dbfs) * rms_coeff).max(FLOOR_DBFS);

        if target_peak >= self.peak_hold_dbfs {
            self.peak_hold_dbfs = target_peak;
            self.hold_remaining_ms = self.config.ballistics.peak_hold_ms;
        } else if self.hold_remaining_ms > 0.0 {
            self.hold_remaining_ms = (self.hold_remaining_ms - sample.dt_ms).max(0.0);
        } else {
            let decay_db = self.config.ballistics.peak_decay_db_per_sec * dt_sec;
            self.peak_hold_dbfs = (self.peak_hold_dbfs - decay_db)
                .max(target_peak)
                .max(FLOOR_DBFS);
        }

        if target_peak >= self.config.ballistics.clip_threshold_dbfs {
            self.clip_latched = true;
        }

        Ok(self.snapshot())
    }

    pub fn switch_tap_point(&mut self, target: MeterTapPoint) -> bool {
        if self.config.tap_point == target {
            return false;
        }
        self.config.tap_point = target;
        match self.config.switch_policy {
            TapSwitchPolicy::PreservePeakHold => {}
            TapSwitchPolicy::ClearPeakHold => {
                self.peak_hold_dbfs = FLOOR_DBFS;
                self.hold_remaining_ms = 0.0;
                self.ballistic_peak_dbfs = FLOOR_DBFS;
                self.rms_dbfs = FLOOR_DBFS;
            }
            TapSwitchPolicy::ReleasePeakHold => {
                self.hold_remaining_ms = 0.0;
            }
        }
        true
    }

    pub fn set_scale(&mut self, scale: KSystemScale) {
        self.config.scale = scale;
    }

    pub fn set_switch_policy(&mut self, policy: TapSwitchPolicy) {
        self.config.switch_policy = policy;
    }

    pub fn set_fader_gain_db(&mut self, gain_db: f64) -> Result<(), MeterSpecError> {
        validate_fader_gain_db(gain_db)?;
        self.config.fader_gain_db = gain_db;
        Ok(())
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.config.muted = muted;
    }

    pub fn reset_peak_hold(&mut self) {
        self.peak_hold_dbfs = self.ballistic_peak_dbfs;
        self.hold_remaining_ms = 0.0;
    }

    pub fn clear_clip_latch(&mut self) {
        self.clip_latched = false;
    }

    pub fn snapshot(&self) -> MeterFrame {
        let scale = self.config.scale;
        let zone = scale.classify_zone(
            self.peak_hold_dbfs.max(self.instant_peak_dbfs),
            self.config.ballistics.clip_threshold_dbfs,
        );
        let crest_factor_db = (self.instant_peak_dbfs - self.rms_dbfs).max(0.0);
        MeterFrame {
            channel_id: self.config.channel_id.clone(),
            tap_point: self.config.tap_point,
            scale,
            instant_peak_dbfs: self.instant_peak_dbfs,
            instant_peak_k: scale.dbfs_to_k(self.instant_peak_dbfs),
            ballistic_peak_dbfs: self.ballistic_peak_dbfs,
            ballistic_peak_k: scale.dbfs_to_k(self.ballistic_peak_dbfs),
            rms_dbfs: self.rms_dbfs,
            rms_k: scale.dbfs_to_k(self.rms_dbfs),
            peak_hold_dbfs: self.peak_hold_dbfs,
            peak_hold_k: scale.dbfs_to_k(self.peak_hold_dbfs),
            hold_remaining_ms: self.hold_remaining_ms,
            clip_latched: self.clip_latched,
            zone,
            crest_factor_db,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BankMeterSummary {
    pub channel_count: usize,
    pub pre_fader_count: usize,
    pub post_fader_count: usize,
    pub clipped_channels: BTreeSet<String>,
    pub loudest_channel_id: String,
    pub loudest_peak_dbfs: f64,
}

#[derive(Debug, Default, Clone)]
pub struct ConsoleMeterBank {
    channels: BTreeMap<String, ChannelMeterState>,
}

impl ConsoleMeterBank {
    pub fn new() -> Self {
        Self {
            channels: BTreeMap::new(),
        }
    }

    pub fn register_channel(&mut self, config: ChannelMeterConfig) -> Result<(), MeterSpecError> {
        let id = config.channel_id.clone();
        if self.channels.contains_key(&id) {
            return Err(MeterSpecError::DuplicateChannelId(id));
        }
        let state = ChannelMeterState::new(config)?;
        self.channels.insert(id, state);
        Ok(())
    }

    pub fn remove_channel(
        &mut self,
        channel_id: &str,
    ) -> Result<ChannelMeterState, MeterSpecError> {
        self.channels
            .remove(channel_id)
            .ok_or_else(|| MeterSpecError::ChannelNotFound(channel_id.to_owned()))
    }

    pub fn channel(&self, channel_id: &str) -> Option<&ChannelMeterState> {
        self.channels.get(channel_id)
    }

    pub fn switch_channel_tap(
        &mut self,
        channel_id: &str,
        target: MeterTapPoint,
    ) -> Result<bool, MeterSpecError> {
        let state = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| MeterSpecError::ChannelNotFound(channel_id.to_owned()))?;
        Ok(state.switch_tap_point(target))
    }

    pub fn switch_all_taps(&mut self, target: MeterTapPoint) -> usize {
        let mut changed = 0usize;
        for state in self.channels.values_mut() {
            if state.switch_tap_point(target) {
                changed += 1;
            }
        }
        changed
    }

    pub fn set_global_scale(&mut self, scale: KSystemScale) {
        for state in self.channels.values_mut() {
            state.set_scale(scale);
        }
    }

    pub fn process_frame(
        &mut self,
        samples: &BTreeMap<String, ChannelMeterSample>,
    ) -> Result<BTreeMap<String, MeterFrame>, MeterSpecError> {
        let mut frames = BTreeMap::new();
        for (id, sample) in samples {
            let state = self
                .channels
                .get_mut(id)
                .ok_or_else(|| MeterSpecError::ChannelNotFound(id.clone()))?;
            let frame = state.apply_sample(sample)?;
            frames.insert(id.clone(), frame);
        }
        Ok(frames)
    }

    pub fn clear_all_clips(&mut self) {
        for state in self.channels.values_mut() {
            state.clear_clip_latch();
        }
    }

    pub fn clipped_channels(&self) -> BTreeSet<String> {
        self.channels
            .iter()
            .filter(|(_, state)| state.clip_latched)
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn channels_in_zone(&self, zone: MeterZone) -> BTreeSet<String> {
        self.channels
            .iter()
            .filter(|(_, state)| state.snapshot().zone == zone)
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn summary(&self) -> Result<BankMeterSummary, MeterSpecError> {
        if self.channels.is_empty() {
            return Err(MeterSpecError::EmptyBank);
        }
        let mut pre_fader_count = 0usize;
        let mut post_fader_count = 0usize;
        let mut clipped_channels = BTreeSet::new();
        let mut loudest_channel_id = String::new();
        let mut loudest_peak_dbfs = f64::NEG_INFINITY;

        for (id, state) in &self.channels {
            match state.config.tap_point {
                MeterTapPoint::PreFader => pre_fader_count += 1,
                MeterTapPoint::PostFader => post_fader_count += 1,
            }
            if state.clip_latched {
                clipped_channels.insert(id.clone());
            }
            let peak = state.peak_hold_dbfs.max(state.instant_peak_dbfs);
            if peak > loudest_peak_dbfs {
                loudest_peak_dbfs = peak;
                loudest_channel_id = id.clone();
            }
        }

        Ok(BankMeterSummary {
            channel_count: self.channels.len(),
            pre_fader_count,
            post_fader_count,
            clipped_channels,
            loudest_channel_id,
            loudest_peak_dbfs,
        })
    }
}

#[cfg(test)]
mod tests;
