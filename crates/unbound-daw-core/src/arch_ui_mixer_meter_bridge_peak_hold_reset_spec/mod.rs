use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_MIN_DB: f64 = -60.0;
const DEFAULT_MAX_DB: f64 = 6.0;
const DEFAULT_CLIP_THRESHOLD_DB: f64 = 0.0;
const DEFAULT_HOLD_DURATION_MS: u64 = 1500;
const DEFAULT_DECAY_RATE_DB_PER_SEC: f64 = 18.0;
const DEFAULT_BALLISTIC_FALL_DB_PER_SEC: f64 = 24.0;
const EPSILON_DB: f64 = 1e-6;
const MIN_COLUMN_WIDTH_PX: f32 = 16.0;
const MIN_VIEWPORT_HEIGHT_PX: f32 = 40.0;
const MAX_CHANNELS_PER_BANK: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub enum MeterBridgeError {
    EmptyBridgeName,
    InvalidChannelId,
    DuplicateChannelId(String),
    ChannelNotFound(String),
    InvalidGroupId,
    EmptyColumnLayout,
    InvalidBankSize(usize),
    InvalidViewportGeometry(String),
    InvalidScaleRange(f64, f64),
    InvalidHoldDuration(u64),
    InvalidDecayRate(f64),
    InvalidLevelReading(String),
    InvalidTimestampOrder { previous_ms: u64, current_ms: u64 },
    InvalidChannelCount(usize),
    InvalidTickPosition(f64),
}

impl fmt::Display for MeterBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBridgeName => write!(f, "表桥视图名称不能为空"),
            Self::InvalidChannelId => write!(f, "通道标识不能为空或仅包含空白字符"),
            Self::DuplicateChannelId(id) => write!(f, "通道标识重复：{id}"),
            Self::ChannelNotFound(id) => write!(f, "未找到指定通道：{id}"),
            Self::InvalidGroupId => write!(f, "分栏组标识不能为空或仅包含空白字符"),
            Self::EmptyColumnLayout => write!(f, "电平表桥分栏布局不能为空"),
            Self::InvalidBankSize(size) => {
                write!(
                    f,
                    "单页通道数必须介于 1 到 {MAX_CHANNELS_PER_BANK} 之间，当前为 {size}"
                )
            }
            Self::InvalidViewportGeometry(detail) => write!(f, "视图几何尺寸无效：{detail}"),
            Self::InvalidScaleRange(min_db, max_db) => {
                write!(
                    f,
                    "刻度范围无效：最小值 {min_db} dB 必须小于最大值 {max_db} dB"
                )
            }
            Self::InvalidHoldDuration(ms) => write!(f, "峰值保持时长必须大于 0 毫秒，当前为 {ms}"),
            Self::InvalidDecayRate(rate) => write!(f, "衰落速率必须为正有限数值，当前为 {rate}"),
            Self::InvalidLevelReading(detail) => write!(f, "电平采样读数无效：{detail}"),
            Self::InvalidTimestampOrder {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "时间戳顺序错误：当前 {current_ms} 毫秒早于上一次 {previous_ms} 毫秒"
            ),
            Self::InvalidChannelCount(count) => {
                write!(f, "子声道数量必须介于 1 到 16 之间，当前为 {count}")
            }
            Self::InvalidTickPosition(pos) => write!(f, "刻度位置无效：{pos} dB"),
        }
    }
}

impl std::error::Error for MeterBridgeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelRole {
    Audio,
    Instrument,
    Bus,
    FxReturn,
    Vca,
    Master,
}

impl ChannelRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Instrument => "乐器轨",
            Self::Bus => "编组总线",
            Self::FxReturn => "效果返回",
            Self::Vca => "控制编组",
            Self::Master => "主输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PeakHoldMode {
    Timed,
    Infinite,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipSeverity {
    SampleClip,
    TruePeakOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResetScope {
    PeakOnly,
    ClipOnly,
    PeakAndClip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MeterScaleStandard {
    DigitalPeak,
    K14,
    K20,
    BroadcastEbu,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MeterZoneColor {
    Silent,
    SafeGreen,
    NominalYellow,
    HeadroomOrange,
    DangerRed,
    ClipAlert,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl MeterRect {
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.y + self.height
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeakHoldConfig {
    pub mode: PeakHoldMode,
    pub hold_duration_ms: u64,
    pub decay_rate_db_per_sec: f64,
    pub ballistic_fall_db_per_sec: f64,
    pub clip_threshold_db: f64,
    pub true_peak_alert_enabled: bool,
}

impl PeakHoldConfig {
    pub fn default_studio() -> Self {
        Self {
            mode: PeakHoldMode::Timed,
            hold_duration_ms: DEFAULT_HOLD_DURATION_MS,
            decay_rate_db_per_sec: DEFAULT_DECAY_RATE_DB_PER_SEC,
            ballistic_fall_db_per_sec: DEFAULT_BALLISTIC_FALL_DB_PER_SEC,
            clip_threshold_db: DEFAULT_CLIP_THRESHOLD_DB,
            true_peak_alert_enabled: true,
        }
    }

    pub fn infinite_mastering() -> Self {
        Self {
            mode: PeakHoldMode::Infinite,
            hold_duration_ms: DEFAULT_HOLD_DURATION_MS,
            decay_rate_db_per_sec: DEFAULT_DECAY_RATE_DB_PER_SEC,
            ballistic_fall_db_per_sec: DEFAULT_BALLISTIC_FALL_DB_PER_SEC,
            clip_threshold_db: DEFAULT_CLIP_THRESHOLD_DB,
            true_peak_alert_enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), MeterBridgeError> {
        if self.mode == PeakHoldMode::Timed && self.hold_duration_ms == 0 {
            return Err(MeterBridgeError::InvalidHoldDuration(self.hold_duration_ms));
        }
        if !self.decay_rate_db_per_sec.is_finite() || self.decay_rate_db_per_sec <= 0.0 {
            return Err(MeterBridgeError::InvalidDecayRate(
                self.decay_rate_db_per_sec,
            ));
        }
        if !self.ballistic_fall_db_per_sec.is_finite() || self.ballistic_fall_db_per_sec <= 0.0 {
            return Err(MeterBridgeError::InvalidDecayRate(
                self.ballistic_fall_db_per_sec,
            ));
        }
        if !self.clip_threshold_db.is_finite() {
            return Err(MeterBridgeError::InvalidLevelReading(
                "削波阈值必须为有限数值".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeterScaleSpec {
    pub standard: MeterScaleStandard,
    pub min_db: f64,
    pub max_db: f64,
    pub warn_yellow_db: f64,
    pub warn_orange_db: f64,
    pub danger_red_db: f64,
    pub clip_db: f64,
    pub tick_marks_db: Vec<f64>,
}

impl MeterScaleSpec {
    pub fn for_standard(standard: MeterScaleStandard) -> Self {
        match standard {
            MeterScaleStandard::DigitalPeak => Self {
                standard,
                min_db: DEFAULT_MIN_DB,
                max_db: DEFAULT_MAX_DB,
                warn_yellow_db: -18.0,
                warn_orange_db: -6.0,
                danger_red_db: -1.0,
                clip_db: 0.0,
                tick_marks_db: vec![
                    -60.0, -48.0, -36.0, -24.0, -18.0, -12.0, -6.0, -3.0, 0.0, 3.0, 6.0,
                ],
            },
            MeterScaleStandard::K14 => Self {
                standard,
                min_db: -54.0,
                max_db: 4.0,
                warn_yellow_db: -14.0,
                warn_orange_db: -10.0,
                danger_red_db: -4.0,
                clip_db: 0.0,
                tick_marks_db: vec![-54.0, -36.0, -24.0, -18.0, -14.0, -10.0, -6.0, 0.0, 4.0],
            },
            MeterScaleStandard::K20 => Self {
                standard,
                min_db: -60.0,
                max_db: 4.0,
                warn_yellow_db: -20.0,
                warn_orange_db: -16.0,
                danger_red_db: -4.0,
                clip_db: 0.0,
                tick_marks_db: vec![
                    -60.0, -48.0, -36.0, -24.0, -20.0, -16.0, -10.0, -4.0, 0.0, 4.0,
                ],
            },
            MeterScaleStandard::BroadcastEbu => Self {
                standard,
                min_db: -50.0,
                max_db: 3.0,
                warn_yellow_db: -18.0,
                warn_orange_db: -9.0,
                danger_red_db: -3.0,
                clip_db: 0.0,
                tick_marks_db: vec![
                    -50.0, -36.0, -24.0, -18.0, -12.0, -9.0, -6.0, -3.0, 0.0, 3.0,
                ],
            },
            MeterScaleStandard::Linear => Self {
                standard,
                min_db: DEFAULT_MIN_DB,
                max_db: 0.0,
                warn_yellow_db: -12.0,
                warn_orange_db: -6.0,
                danger_red_db: -1.5,
                clip_db: 0.0,
                tick_marks_db: vec![-60.0, -24.0, -12.0, -6.0, -3.0, 0.0],
            },
        }
    }

    pub fn validate(&self) -> Result<(), MeterBridgeError> {
        if !self.min_db.is_finite() || !self.max_db.is_finite() || self.min_db >= self.max_db {
            return Err(MeterBridgeError::InvalidScaleRange(
                self.min_db,
                self.max_db,
            ));
        }
        for &tick in &self.tick_marks_db {
            if !tick.is_finite()
                || tick < self.min_db - EPSILON_DB
                || tick > self.max_db + EPSILON_DB
            {
                return Err(MeterBridgeError::InvalidTickPosition(tick));
            }
        }
        Ok(())
    }

    pub fn db_to_normalized(&self, db: f64) -> f64 {
        if !db.is_finite() {
            if db.is_sign_positive() {
                return 1.0;
            }
            return 0.0;
        }
        let clamped = db.clamp(self.min_db, self.max_db);
        match self.standard {
            MeterScaleStandard::Linear => {
                let amp = 10.0_f64.powf(clamped / 20.0);
                let min_amp = 10.0_f64.powf(self.min_db / 20.0);
                let max_amp = 10.0_f64.powf(self.max_db / 20.0);
                let span = (max_amp - min_amp).max(EPSILON_DB);
                ((amp - min_amp) / span).clamp(0.0, 1.0)
            }
            MeterScaleStandard::DigitalPeak
            | MeterScaleStandard::K14
            | MeterScaleStandard::K20
            | MeterScaleStandard::BroadcastEbu => {
                let span = (self.max_db - self.min_db).max(EPSILON_DB);
                let linear_norm = ((clamped - self.min_db) / span).clamp(0.0, 1.0);
                if matches!(self.standard, MeterScaleStandard::DigitalPeak) {
                    iec_curve_map(clamped, self.min_db, self.max_db)
                } else {
                    linear_norm
                }
            }
        }
    }

    pub fn normalized_to_db(&self, normalized: f64) -> f64 {
        let n = normalized.clamp(0.0, 1.0);
        match self.standard {
            MeterScaleStandard::Linear => {
                let min_amp = 10.0_f64.powf(self.min_db / 20.0);
                let max_amp = 10.0_f64.powf(self.max_db / 20.0);
                let amp = min_amp + (max_amp - min_amp) * n;
                20.0 * amp.max(1e-9).log10()
            }
            MeterScaleStandard::DigitalPeak => iec_curve_inverse(n, self.min_db, self.max_db),
            MeterScaleStandard::K14
            | MeterScaleStandard::K20
            | MeterScaleStandard::BroadcastEbu => self.min_db + (self.max_db - self.min_db) * n,
        }
    }

    pub fn db_to_pixel_y(&self, db: f64, rect: MeterRect) -> f32 {
        let norm = self.db_to_normalized(db) as f32;
        rect.bottom() - norm * rect.height
    }

    pub fn classify_zone(&self, db: f64, clip_latched: bool) -> MeterZoneColor {
        if clip_latched || db >= self.clip_db - EPSILON_DB {
            MeterZoneColor::ClipAlert
        } else if db >= self.danger_red_db {
            MeterZoneColor::DangerRed
        } else if db >= self.warn_orange_db {
            MeterZoneColor::HeadroomOrange
        } else if db >= self.warn_yellow_db {
            MeterZoneColor::NominalYellow
        } else if db > self.min_db + EPSILON_DB {
            MeterZoneColor::SafeGreen
        } else {
            MeterZoneColor::Silent
        }
    }

    pub fn build_ruler_ticks(&self, rect: MeterRect) -> Vec<RulerTickProjection> {
        self.tick_marks_db
            .iter()
            .map(|&db| {
                let normalized = self.db_to_normalized(db);
                let pixel_y = self.db_to_pixel_y(db, rect);
                let is_major = (db.abs() < EPSILON_DB) || ((db % 12.0).abs() < EPSILON_DB);
                let label = if db > EPSILON_DB {
                    format!("+{db:.0}")
                } else {
                    format!("{db:.0}")
                };
                RulerTickProjection {
                    db,
                    normalized,
                    pixel_y,
                    is_major,
                    label,
                }
            })
            .collect()
    }
}

fn iec_curve_map(db: f64, min_db: f64, max_db: f64) -> f64 {
    let clamped = db.clamp(min_db, max_db);
    if clamped >= 0.0 {
        let top_span = max_db.max(EPSILON_DB);
        0.90 + 0.10 * (clamped / top_span)
    } else if clamped >= -24.0 {
        0.42 + 0.48 * ((clamped + 24.0) / 24.0)
    } else {
        let lower_span = (-24.0 - min_db).max(EPSILON_DB);
        0.42 * ((clamped - min_db) / lower_span).clamp(0.0, 1.0)
    }
}

fn iec_curve_inverse(norm: f64, min_db: f64, max_db: f64) -> f64 {
    let n = norm.clamp(0.0, 1.0);
    if n >= 0.90 {
        let top_span = max_db.max(EPSILON_DB);
        ((n - 0.90) / 0.10) * top_span
    } else if n >= 0.42 {
        -24.0 + ((n - 0.42) / 0.48) * 24.0
    } else {
        let lower_span = (-24.0 - min_db).max(EPSILON_DB);
        min_db + (n / 0.42) * lower_span
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RulerTickProjection {
    pub db: f64,
    pub normalized: f64,
    pub pixel_y: f32,
    pub is_major: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeterReading {
    pub timestamp_ms: u64,
    pub instant_db: f64,
    pub rms_db: f64,
    pub true_peak_db: f64,
    pub sample_clip_count: u64,
}

impl MeterReading {
    pub fn validate(&self) -> Result<(), MeterBridgeError> {
        if !self.instant_db.is_finite()
            || !self.rms_db.is_finite()
            || !self.true_peak_db.is_finite()
        {
            return Err(MeterBridgeError::InvalidLevelReading(
                "瞬时电平、有效值与真峰值必须为有限数值".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipLatchState {
    pub latched: bool,
    pub severity: Option<ClipSeverity>,
    pub first_clip_ms: Option<u64>,
    pub last_clip_ms: Option<u64>,
    pub max_over_db: Option<f64>,
    pub event_count: u64,
}

impl ClipLatchState {
    pub fn clear() -> Self {
        Self {
            latched: false,
            severity: None,
            first_clip_ms: None,
            last_clip_ms: None,
            max_over_db: None,
            event_count: 0,
        }
    }

    fn record_clip(
        &mut self,
        timestamp_ms: u64,
        level_db: f64,
        severity: ClipSeverity,
        added_events: u64,
    ) {
        self.latched = true;
        if self.first_clip_ms.is_none() {
            self.first_clip_ms = Some(timestamp_ms);
        }
        self.last_clip_ms = Some(timestamp_ms);
        self.severity = match (self.severity, severity) {
            (Some(ClipSeverity::SampleClip), _) | (_, ClipSeverity::SampleClip) => {
                Some(ClipSeverity::SampleClip)
            }
            _ => Some(ClipSeverity::TruePeakOver),
        };
        self.max_over_db = match self.max_over_db {
            Some(prev) => Some(prev.max(level_db)),
            None => Some(level_db),
        };
        self.event_count = self.event_count.saturating_add(added_events.max(1));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMeterState {
    pub channel_id: String,
    pub display_name: String,
    pub role: ChannelRole,
    pub group_id: String,
    pub sub_channels: usize,
    pub muted: bool,
    pub soloed: bool,
    pub instant_db: f64,
    pub rms_db: f64,
    pub true_peak_db: f64,
    pub peak_hold_db: f64,
    pub peak_hold_remaining_ms: u64,
    pub peak_hold_locked_infinite: bool,
    pub clip_latch: ClipLatchState,
    pub last_timestamp_ms: u64,
}

impl ChannelMeterState {
    pub fn new(
        channel_id: impl Into<String>,
        display_name: impl Into<String>,
        role: ChannelRole,
        group_id: impl Into<String>,
        sub_channels: usize,
        min_db: f64,
    ) -> Result<Self, MeterBridgeError> {
        let id = channel_id.into();
        if id.trim().is_empty() {
            return Err(MeterBridgeError::InvalidChannelId);
        }
        let group = group_id.into();
        if group.trim().is_empty() {
            return Err(MeterBridgeError::InvalidGroupId);
        }
        if sub_channels == 0 || sub_channels > 16 {
            return Err(MeterBridgeError::InvalidChannelCount(sub_channels));
        }
        let name = display_name.into();
        let final_name = if name.trim().is_empty() {
            id.clone()
        } else {
            name
        };
        Ok(Self {
            channel_id: id,
            display_name: final_name,
            role,
            group_id: group,
            sub_channels,
            muted: false,
            soloed: false,
            instant_db: min_db,
            rms_db: min_db,
            true_peak_db: min_db,
            peak_hold_db: min_db,
            peak_hold_remaining_ms: 0,
            peak_hold_locked_infinite: false,
            clip_latch: ClipLatchState::clear(),
            last_timestamp_ms: 0,
        })
    }

    pub fn apply_reading(
        &mut self,
        reading: &MeterReading,
        config: &PeakHoldConfig,
        scale: &MeterScaleSpec,
    ) -> Result<(), MeterBridgeError> {
        reading.validate()?;
        if reading.timestamp_ms < self.last_timestamp_ms {
            return Err(MeterBridgeError::InvalidTimestampOrder {
                previous_ms: self.last_timestamp_ms,
                current_ms: reading.timestamp_ms,
            });
        }
        let elapsed_ms = reading.timestamp_ms.saturating_sub(self.last_timestamp_ms);
        let elapsed_sec = elapsed_ms as f64 / 1000.0;
        self.last_timestamp_ms = reading.timestamp_ms;

        let fell_instant = self.instant_db - config.ballistic_fall_db_per_sec * elapsed_sec;
        let next_instant = reading.instant_db.max(fell_instant).max(scale.min_db);
        self.instant_db = next_instant;
        self.rms_db = reading.rms_db.max(scale.min_db);
        self.true_peak_db = reading.true_peak_db.max(scale.min_db);

        let candidate_peak = reading.instant_db.max(reading.true_peak_db);
        match config.mode {
            PeakHoldMode::Off => {
                self.peak_hold_db = self.instant_db;
                self.peak_hold_remaining_ms = 0;
                self.peak_hold_locked_infinite = false;
            }
            PeakHoldMode::Infinite => {
                self.peak_hold_locked_infinite = true;
                self.peak_hold_remaining_ms = 0;
                if candidate_peak >= self.peak_hold_db - EPSILON_DB {
                    self.peak_hold_db = candidate_peak.max(scale.min_db);
                }
            }
            PeakHoldMode::Timed => {
                self.peak_hold_locked_infinite = false;
                if candidate_peak >= self.peak_hold_db - EPSILON_DB {
                    self.peak_hold_db = candidate_peak.max(scale.min_db);
                    self.peak_hold_remaining_ms = config.hold_duration_ms;
                } else if self.peak_hold_remaining_ms > 0 {
                    if elapsed_ms >= self.peak_hold_remaining_ms {
                        let decay_ms = elapsed_ms - self.peak_hold_remaining_ms;
                        self.peak_hold_remaining_ms = 0;
                        let drop_db = config.decay_rate_db_per_sec * (decay_ms as f64 / 1000.0);
                        self.peak_hold_db = (self.peak_hold_db - drop_db)
                            .max(self.instant_db)
                            .max(scale.min_db);
                    } else {
                        self.peak_hold_remaining_ms -= elapsed_ms;
                    }
                } else {
                    let drop_db = config.decay_rate_db_per_sec * elapsed_sec;
                    self.peak_hold_db = (self.peak_hold_db - drop_db)
                        .max(self.instant_db)
                        .max(scale.min_db);
                }
            }
        }

        if reading.sample_clip_count > 0
            || reading.instant_db >= config.clip_threshold_db - EPSILON_DB
        {
            self.clip_latch.record_clip(
                reading.timestamp_ms,
                reading.instant_db,
                ClipSeverity::SampleClip,
                reading.sample_clip_count,
            );
        } else if config.true_peak_alert_enabled
            && reading.true_peak_db >= config.clip_threshold_db - EPSILON_DB
        {
            self.clip_latch.record_clip(
                reading.timestamp_ms,
                reading.true_peak_db,
                ClipSeverity::TruePeakOver,
                1,
            );
        }

        Ok(())
    }

    pub fn advance_idle(
        &mut self,
        timestamp_ms: u64,
        config: &PeakHoldConfig,
        scale: &MeterScaleSpec,
    ) -> Result<(), MeterBridgeError> {
        let idle = MeterReading {
            timestamp_ms,
            instant_db: scale.min_db,
            rms_db: scale.min_db,
            true_peak_db: scale.min_db,
            sample_clip_count: 0,
        };
        self.apply_reading(&idle, config, scale)
    }

    pub fn reset(&mut self, scope: ResetScope, min_db: f64) {
        match scope {
            ResetScope::PeakOnly => {
                self.peak_hold_db = min_db;
                self.peak_hold_remaining_ms = 0;
                self.peak_hold_locked_infinite = false;
            }
            ResetScope::ClipOnly => {
                self.clip_latch = ClipLatchState::clear();
            }
            ResetScope::PeakAndClip => {
                self.peak_hold_db = min_db;
                self.peak_hold_remaining_ms = 0;
                self.peak_hold_locked_infinite = false;
                self.clip_latch = ClipLatchState::clear();
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeColumnLayout {
    pub group_id: String,
    pub title_zh: String,
    pub ordered_roles: Vec<ChannelRole>,
    pub column_width_px: f32,
    pub column_gap_px: f32,
    pub show_ruler_left: bool,
    pub show_ruler_right: bool,
}

impl BridgeColumnLayout {
    pub fn validate(&self) -> Result<(), MeterBridgeError> {
        if self.group_id.trim().is_empty() {
            return Err(MeterBridgeError::InvalidGroupId);
        }
        if !self.column_width_px.is_finite() || self.column_width_px < MIN_COLUMN_WIDTH_PX {
            return Err(MeterBridgeError::InvalidViewportGeometry(
                "通道列宽低于最小允许像素".to_string(),
            ));
        }
        if !self.column_gap_px.is_finite() || self.column_gap_px < 0.0 {
            return Err(MeterBridgeError::InvalidViewportGeometry(
                "通道列间距不能为负数".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeterBridgeViewport {
    pub total_width_px: f32,
    pub total_height_px: f32,
    pub ruler_width_px: f32,
    pub group_gap_px: f32,
    pub bank_size: usize,
    pub active_bank_index: usize,
}

impl MeterBridgeViewport {
    pub fn default_desktop(bank_size: usize) -> Result<Self, MeterBridgeError> {
        let viewport = Self {
            total_width_px: 1280.0,
            total_height_px: 220.0,
            ruler_width_px: 36.0,
            group_gap_px: 12.0,
            bank_size,
            active_bank_index: 0,
        };
        viewport.validate()?;
        Ok(viewport)
    }

    pub fn validate(&self) -> Result<(), MeterBridgeError> {
        if !self.total_width_px.is_finite() || self.total_width_px <= 0.0 {
            return Err(MeterBridgeError::InvalidViewportGeometry(
                "表桥总宽度必须大于 0".to_string(),
            ));
        }
        if !self.total_height_px.is_finite() || self.total_height_px < MIN_VIEWPORT_HEIGHT_PX {
            return Err(MeterBridgeError::InvalidViewportGeometry(
                "表桥总高度低于最小可视高度".to_string(),
            ));
        }
        if !self.ruler_width_px.is_finite() || self.ruler_width_px < 0.0 {
            return Err(MeterBridgeError::InvalidViewportGeometry(
                "刻度标尺宽度不能为负数".to_string(),
            ));
        }
        if !self.group_gap_px.is_finite() || self.group_gap_px < 0.0 {
            return Err(MeterBridgeError::InvalidViewportGeometry(
                "分栏组间距不能为负数".to_string(),
            ));
        }
        if self.bank_size == 0 || self.bank_size > MAX_CHANNELS_PER_BANK {
            return Err(MeterBridgeError::InvalidBankSize(self.bank_size));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelRenderSlot {
    pub channel_id: String,
    pub group_id: String,
    pub bar_rect: MeterRect,
    pub instant_y: f32,
    pub rms_y: f32,
    pub peak_hold_y: f32,
    pub zone_color: MeterZoneColor,
    pub clip_latched: bool,
    pub peak_hold_locked_infinite: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupRenderColumn {
    pub group_id: String,
    pub title_zh: String,
    pub group_rect: MeterRect,
    pub slots: Vec<ChannelRenderSlot>,
    pub left_ruler_ticks: Vec<RulerTickProjection>,
    pub right_ruler_ticks: Vec<RulerTickProjection>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeAlarmSummary {
    pub total_channels: usize,
    pub active_clip_channels: BTreeSet<String>,
    pub sample_clip_channels: BTreeSet<String>,
    pub true_peak_channels: BTreeSet<String>,
    pub highest_peak_hold_db: Option<f64>,
    pub highest_peak_channel_id: Option<String>,
    pub total_clip_events: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeterBridgeSnapshot {
    pub bridge_name: String,
    pub revision: u64,
    pub scale_standard: MeterScaleStandard,
    pub peak_hold_mode: PeakHoldMode,
    pub active_bank_index: usize,
    pub total_banks: usize,
    pub columns: Vec<GroupRenderColumn>,
    pub alarm_summary: BridgeAlarmSummary,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResetAuditEntry {
    pub revision: u64,
    pub scope: ResetScope,
    pub target_group: Option<String>,
    pub affected_channels: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct MeterBridgeSpec {
    bridge_name: String,
    peak_config: PeakHoldConfig,
    scale_spec: MeterScaleSpec,
    viewport: MeterBridgeViewport,
    columns: Vec<BridgeColumnLayout>,
    channels: BTreeMap<String, ChannelMeterState>,
    channel_order: Vec<String>,
    revision: u64,
    reset_log: Vec<ResetAuditEntry>,
}

impl MeterBridgeSpec {
    pub fn new(
        bridge_name: impl Into<String>,
        peak_config: PeakHoldConfig,
        scale_spec: MeterScaleSpec,
        viewport: MeterBridgeViewport,
        columns: Vec<BridgeColumnLayout>,
    ) -> Result<Self, MeterBridgeError> {
        let name = bridge_name.into();
        if name.trim().is_empty() {
            return Err(MeterBridgeError::EmptyBridgeName);
        }
        peak_config.validate()?;
        scale_spec.validate()?;
        viewport.validate()?;
        if columns.is_empty() {
            return Err(MeterBridgeError::EmptyColumnLayout);
        }
        let mut seen_groups = BTreeSet::new();
        for col in &columns {
            col.validate()?;
            if !seen_groups.insert(col.group_id.clone()) {
                return Err(MeterBridgeError::InvalidViewportGeometry(format!(
                    "分栏组标识重复：{}",
                    col.group_id
                )));
            }
        }
        Ok(Self {
            bridge_name: name,
            peak_config,
            scale_spec,
            viewport,
            columns,
            channels: BTreeMap::new(),
            channel_order: Vec::new(),
            revision: 0,
            reset_log: Vec::new(),
        })
    }

    pub fn add_channel(&mut self, channel: ChannelMeterState) -> Result<(), MeterBridgeError> {
        if self.channels.contains_key(&channel.channel_id) {
            return Err(MeterBridgeError::DuplicateChannelId(channel.channel_id));
        }
        if !self.columns.iter().any(|c| c.group_id == channel.group_id) {
            return Err(MeterBridgeError::InvalidGroupId);
        }
        let id = channel.channel_id.clone();
        self.channels.insert(id.clone(), channel);
        self.channel_order.push(id);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_peak_hold_mode(&mut self, mode: PeakHoldMode) -> Result<(), MeterBridgeError> {
        let mut next = self.peak_config.clone();
        next.mode = mode;
        next.validate()?;
        self.peak_config = next;
        for ch in self.channels.values_mut() {
            ch.peak_hold_locked_infinite = mode == PeakHoldMode::Infinite;
            if mode == PeakHoldMode::Off {
                ch.peak_hold_remaining_ms = 0;
                ch.peak_hold_db = ch.instant_db;
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_scale_standard(
        &mut self,
        standard: MeterScaleStandard,
    ) -> Result<(), MeterBridgeError> {
        let next = MeterScaleSpec::for_standard(standard);
        next.validate()?;
        self.scale_spec = next;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_active_bank(&mut self, bank_index: usize) -> Result<(), MeterBridgeError> {
        let total = self.total_banks();
        let bounded = if total == 0 {
            0
        } else {
            bank_index.min(total - 1)
        };
        self.viewport.active_bank_index = bounded;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn total_banks(&self) -> usize {
        if self.channel_order.is_empty() {
            0
        } else {
            self.channel_order.len().div_ceil(self.viewport.bank_size)
        }
    }

    pub fn push_reading(
        &mut self,
        channel_id: &str,
        reading: &MeterReading,
    ) -> Result<(), MeterBridgeError> {
        let ch = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| MeterBridgeError::ChannelNotFound(channel_id.to_string()))?;
        ch.apply_reading(reading, &self.peak_config, &self.scale_spec)?;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn advance_all_idle(&mut self, timestamp_ms: u64) -> Result<(), MeterBridgeError> {
        for ch in self.channels.values_mut() {
            ch.advance_idle(timestamp_ms, &self.peak_config, &self.scale_spec)?;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn reset_channel(
        &mut self,
        channel_id: &str,
        scope: ResetScope,
    ) -> Result<(), MeterBridgeError> {
        let ch = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| MeterBridgeError::ChannelNotFound(channel_id.to_string()))?;
        ch.reset(scope, self.scale_spec.min_db);
        self.revision = self.revision.saturating_add(1);
        self.reset_log.push(ResetAuditEntry {
            revision: self.revision,
            scope,
            target_group: None,
            affected_channels: vec![channel_id.to_string()],
        });
        Ok(())
    }

    pub fn reset_group(
        &mut self,
        group_id: &str,
        scope: ResetScope,
    ) -> Result<usize, MeterBridgeError> {
        if group_id.trim().is_empty() || !self.columns.iter().any(|c| c.group_id == group_id) {
            return Err(MeterBridgeError::InvalidGroupId);
        }
        let mut affected = Vec::new();
        for id in &self.channel_order {
            if let Some(ch) = self.channels.get_mut(id)
                && ch.group_id == group_id
            {
                ch.reset(scope, self.scale_spec.min_db);
                affected.push(id.clone());
            }
        }
        let count = affected.len();
        self.revision = self.revision.saturating_add(1);
        self.reset_log.push(ResetAuditEntry {
            revision: self.revision,
            scope,
            target_group: Some(group_id.to_string()),
            affected_channels: affected,
        });
        Ok(count)
    }

    pub fn reset_all(&mut self, scope: ResetScope) -> usize {
        let mut affected = Vec::new();
        for id in &self.channel_order {
            if let Some(ch) = self.channels.get_mut(id) {
                ch.reset(scope, self.scale_spec.min_db);
                affected.push(id.clone());
            }
        }
        let count = affected.len();
        self.revision = self.revision.saturating_add(1);
        self.reset_log.push(ResetAuditEntry {
            revision: self.revision,
            scope,
            target_group: None,
            affected_channels: affected,
        });
        count
    }

    pub fn channel(&self, channel_id: &str) -> Option<&ChannelMeterState> {
        self.channels.get(channel_id)
    }

    pub fn reset_log(&self) -> &[ResetAuditEntry] {
        &self.reset_log
    }

    pub fn peak_config(&self) -> &PeakHoldConfig {
        &self.peak_config
    }

    pub fn scale_spec(&self) -> &MeterScaleSpec {
        &self.scale_spec
    }

    pub fn alarm_summary(&self) -> BridgeAlarmSummary {
        let mut active_clip_channels = BTreeSet::new();
        let mut sample_clip_channels = BTreeSet::new();
        let mut true_peak_channels = BTreeSet::new();
        let mut highest_peak_hold_db: Option<f64> = None;
        let mut highest_peak_channel_id: Option<String> = None;
        let mut total_clip_events: u64 = 0;

        for ch in self.channels.values() {
            if ch.clip_latch.latched {
                active_clip_channels.insert(ch.channel_id.clone());
                match ch.clip_latch.severity {
                    Some(ClipSeverity::SampleClip) => {
                        sample_clip_channels.insert(ch.channel_id.clone());
                    }
                    Some(ClipSeverity::TruePeakOver) => {
                        true_peak_channels.insert(ch.channel_id.clone());
                    }
                    None => {}
                }
                total_clip_events = total_clip_events.saturating_add(ch.clip_latch.event_count);
            }
            let replace_max = match highest_peak_hold_db {
                Some(prev) => ch.peak_hold_db > prev + EPSILON_DB,
                None => true,
            };
            if replace_max {
                highest_peak_hold_db = Some(ch.peak_hold_db);
                highest_peak_channel_id = Some(ch.channel_id.clone());
            }
        }

        BridgeAlarmSummary {
            total_channels: self.channels.len(),
            active_clip_channels,
            sample_clip_channels,
            true_peak_channels,
            highest_peak_hold_db,
            highest_peak_channel_id,
            total_clip_events,
        }
    }

    pub fn build_snapshot(&self) -> MeterBridgeSnapshot {
        let start_idx = self.viewport.active_bank_index * self.viewport.bank_size;
        let end_idx = (start_idx + self.viewport.bank_size).min(self.channel_order.len());
        let visible_ids: BTreeSet<&str> = if start_idx < end_idx {
            self.channel_order[start_idx..end_idx]
                .iter()
                .map(|s| s.as_str())
                .collect()
        } else {
            BTreeSet::new()
        };

        let mut cursor_x = 0.0_f32;
        let mut rendered_columns = Vec::new();

        for layout in &self.columns {
            let group_channels: Vec<&ChannelMeterState> = self
                .channel_order
                .iter()
                .filter(|id| visible_ids.contains(id.as_str()))
                .filter_map(|id| self.channels.get(id))
                .filter(|ch| ch.group_id == layout.group_id)
                .collect();

            if group_channels.is_empty() {
                continue;
            }

            let left_ruler_width = if layout.show_ruler_left {
                self.viewport.ruler_width_px
            } else {
                0.0
            };
            let right_ruler_width = if layout.show_ruler_right {
                self.viewport.ruler_width_px
            } else {
                0.0
            };

            let slots_start_x = cursor_x + left_ruler_width;
            let mut slot_x = slots_start_x;
            let mut slots = Vec::with_capacity(group_channels.len());

            for (idx, ch) in group_channels.iter().enumerate() {
                let width = layout.column_width_px * (ch.sub_channels.min(4) as f32).max(1.0);
                let bar_rect = MeterRect {
                    x: slot_x,
                    y: 0.0,
                    width,
                    height: self.viewport.total_height_px,
                };
                let instant_y = self.scale_spec.db_to_pixel_y(ch.instant_db, bar_rect);
                let rms_y = self.scale_spec.db_to_pixel_y(ch.rms_db, bar_rect);
                let peak_hold_y = self.scale_spec.db_to_pixel_y(ch.peak_hold_db, bar_rect);
                let zone_color = self
                    .scale_spec
                    .classify_zone(ch.instant_db, ch.clip_latch.latched);

                slots.push(ChannelRenderSlot {
                    channel_id: ch.channel_id.clone(),
                    group_id: ch.group_id.clone(),
                    bar_rect,
                    instant_y,
                    rms_y,
                    peak_hold_y,
                    zone_color,
                    clip_latched: ch.clip_latch.latched,
                    peak_hold_locked_infinite: ch.peak_hold_locked_infinite,
                });

                slot_x += width;
                if idx + 1 < group_channels.len() {
                    slot_x += layout.column_gap_px;
                }
            }

            let group_width = (slot_x - cursor_x) + right_ruler_width;
            let group_rect = MeterRect {
                x: cursor_x,
                y: 0.0,
                width: group_width,
                height: self.viewport.total_height_px,
            };

            let left_ruler_ticks = if layout.show_ruler_left {
                self.scale_spec.build_ruler_ticks(MeterRect {
                    x: cursor_x,
                    y: 0.0,
                    width: left_ruler_width,
                    height: self.viewport.total_height_px,
                })
            } else {
                Vec::new()
            };
            let right_ruler_ticks = if layout.show_ruler_right {
                self.scale_spec.build_ruler_ticks(MeterRect {
                    x: slot_x,
                    y: 0.0,
                    width: right_ruler_width,
                    height: self.viewport.total_height_px,
                })
            } else {
                Vec::new()
            };

            rendered_columns.push(GroupRenderColumn {
                group_id: layout.group_id.clone(),
                title_zh: layout.title_zh.clone(),
                group_rect,
                slots,
                left_ruler_ticks,
                right_ruler_ticks,
            });

            cursor_x += group_width + self.viewport.group_gap_px;
        }

        MeterBridgeSnapshot {
            bridge_name: self.bridge_name.clone(),
            revision: self.revision,
            scale_standard: self.scale_spec.standard,
            peak_hold_mode: self.peak_config.mode,
            active_bank_index: self.viewport.active_bank_index,
            total_banks: self.total_banks(),
            columns: rendered_columns,
            alarm_summary: self.alarm_summary(),
        }
    }
}

#[cfg(test)]
mod tests;
