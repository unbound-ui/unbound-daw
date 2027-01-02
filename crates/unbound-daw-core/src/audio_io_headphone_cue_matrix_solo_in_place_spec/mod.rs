use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_4;
use std::fmt;

const MIN_LEVEL_DB: f64 = -120.0;
const MAX_LEVEL_DB: f64 = 12.0;
const MIN_HEARING_CEILING_DBFS: f64 = -36.0;
const MAX_HEARING_CEILING_DBFS: f64 = -0.1;
const DEFAULT_ARTIST_CEILING_DBFS: f64 = -6.0;
const DEFAULT_MAIN_CEILING_DBFS: f64 = -1.0;
const MAX_CUE_BUSES: usize = 16;
const MAX_CHANNELS: usize = 128;
const MIN_PAN: f64 = -1.0;
const MAX_PAN: f64 = 1.0;
const MIN_DIM_DB: f64 = -60.0;
const SILENCE_THRESHOLD_DB: f64 = -119.5;
const DEFAULT_HEADROOM_WARN_MARGIN_DB: f64 = 3.0;
const DEFAULT_ESTIMATED_SPL_AT_0DBFS: f64 = 108.0;
const SAFE_SPL_WARNING_DB: f64 = 85.0;
const SAFE_SPL_LIMIT_DB: f64 = 100.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueMatrixError {
    InvalidBusId,
    InvalidChannelId,
    DuplicateBus {
        id: String,
    },
    DuplicateChannel {
        id: String,
    },
    BusNotFound {
        id: String,
    },
    ChannelNotFound {
        id: String,
    },
    MaxBusesExceeded {
        limit: usize,
    },
    MaxChannelsExceeded {
        limit: usize,
    },
    LevelOutOfRange {
        value_db: String,
        min_db: String,
        max_db: String,
    },
    PanOutOfRange {
        value: String,
    },
    NonFiniteValue {
        field: &'static str,
    },
    HearingLimitOutOfRange {
        value_db: String,
        min_db: String,
        max_db: String,
    },
    InvalidDimAttenuation {
        value_db: String,
    },
    EmptyLabel {
        field: &'static str,
    },
    BusLockedForHearingProtection {
        id: String,
    },
    InvalidSampleRate {
        hz: u32,
    },
    BoostOutOfRange {
        value_db: String,
    },
}

impl fmt::Display for CueMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBusId => write!(f, "耳机返听母线编号无效或为空"),
            Self::InvalidChannelId => write!(f, "输入通道编号无效或为空"),
            Self::DuplicateBus { id } => write!(f, "耳机返听母线已存在：{id}"),
            Self::DuplicateChannel { id } => write!(f, "输入通道已存在：{id}"),
            Self::BusNotFound { id } => write!(f, "未找到耳机返听母线：{id}"),
            Self::ChannelNotFound { id } => write!(f, "未找到输入通道：{id}"),
            Self::MaxBusesExceeded { limit } => {
                write!(f, "耳机返听母线数量超过上限：{limit}")
            }
            Self::MaxChannelsExceeded { limit } => {
                write!(f, "输入通道数量超过上限：{limit}")
            }
            Self::LevelOutOfRange {
                value_db,
                min_db,
                max_db,
            } => write!(
                f,
                "电平值 {value_db} dB 超出允许范围 [{min_db}, {max_db}] dB"
            ),
            Self::PanOutOfRange { value } => {
                write!(f, "声像值 {value} 超出 [-1.0, 1.0] 范围")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {field} 包含非有限浮点值")
            }
            Self::HearingLimitOutOfRange {
                value_db,
                min_db,
                max_db,
            } => write!(
                f,
                "听力保护上限 {value_db} dB 超出允许范围 [{min_db}, {max_db}] dB"
            ),
            Self::InvalidDimAttenuation { value_db } => {
                write!(
                    f,
                    "衰减值 {value_db} dB 无效，必须为非正有限值且不低于 -60.0 dB"
                )
            }
            Self::EmptyLabel { field } => write!(f, "字段 {field} 不能为空"),
            Self::BusLockedForHearingProtection { id } => {
                write!(f, "耳机返听母线 {id} 已锁定听力保护上限，禁止提升")
            }
            Self::InvalidSampleRate { hz } => {
                write!(f, "采样率 {hz} Hz 无效，必须在 8000 到 384000 Hz 之间")
            }
            Self::BoostOutOfRange { value_db } => {
                write!(f, "艺人增益提升值 {value_db} dB 超出 [-24.0, 12.0] 范围")
            }
        }
    }
}

impl Error for CueMatrixError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TapPoint {
    PreFader,
    PostFader,
    PreMute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloMode {
    SoloInPlace,
    PreFaderListen,
    AfterFaderListen,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueRouteSource {
    MainMix,
    CueBus(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanLaw {
    EqualPower,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelRole {
    Vocals,
    Instrument,
    ClickGuide,
    Talkback,
    EffectsReturn,
    PlaybackStem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HearingAlertLevel {
    Normal,
    Caution,
    Clamped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StereoMode {
    Stereo,
    MonoSum,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HearingProtectionPolicy {
    pub ceiling_dbfs: f64,
    pub locked: bool,
    pub estimated_spl_at_0dbfs: f64,
    pub warn_margin_db: f64,
    pub soft_knee_enabled: bool,
}

impl HearingProtectionPolicy {
    pub fn new(
        ceiling_dbfs: f64,
        locked: bool,
        estimated_spl_at_0dbfs: f64,
        warn_margin_db: f64,
        soft_knee_enabled: bool,
    ) -> Result<Self, CueMatrixError> {
        let valid_ceiling = validate_ceiling_db(ceiling_dbfs)?;
        if !estimated_spl_at_0dbfs.is_finite() || !(60.0..=140.0).contains(&estimated_spl_at_0dbfs)
        {
            return Err(CueMatrixError::NonFiniteValue {
                field: "estimated_spl_at_0dbfs",
            });
        }
        if !warn_margin_db.is_finite() || !(0.0..=24.0).contains(&warn_margin_db) {
            return Err(CueMatrixError::NonFiniteValue {
                field: "warn_margin_db",
            });
        }
        Ok(Self {
            ceiling_dbfs: valid_ceiling,
            locked,
            estimated_spl_at_0dbfs,
            warn_margin_db,
            soft_knee_enabled,
        })
    }

    pub fn default_artist() -> Self {
        Self {
            ceiling_dbfs: DEFAULT_ARTIST_CEILING_DBFS,
            locked: false,
            estimated_spl_at_0dbfs: DEFAULT_ESTIMATED_SPL_AT_0DBFS,
            warn_margin_db: DEFAULT_HEADROOM_WARN_MARGIN_DB,
            soft_knee_enabled: true,
        }
    }

    pub fn default_control_room() -> Self {
        Self {
            ceiling_dbfs: DEFAULT_MAIN_CEILING_DBFS,
            locked: false,
            estimated_spl_at_0dbfs: DEFAULT_ESTIMATED_SPL_AT_0DBFS,
            warn_margin_db: DEFAULT_HEADROOM_WARN_MARGIN_DB,
            soft_knee_enabled: true,
        }
    }

    pub fn set_ceiling(
        &mut self,
        bus_id: &str,
        new_ceiling_dbfs: f64,
    ) -> Result<(), CueMatrixError> {
        let valid = validate_ceiling_db(new_ceiling_dbfs)?;
        if self.locked && valid > self.ceiling_dbfs {
            return Err(CueMatrixError::BusLockedForHearingProtection {
                id: bus_id.to_string(),
            });
        }
        self.ceiling_dbfs = valid;
        Ok(())
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn estimated_spl_dba(&self, level_dbfs: f64) -> f64 {
        if level_dbfs <= SILENCE_THRESHOLD_DB {
            return 0.0;
        }
        (self.estimated_spl_at_0dbfs + level_dbfs).max(0.0)
    }

    pub fn protect_peak_dbfs(&self, raw_peak_dbfs: f64) -> (f64, f64, HearingAlertLevel) {
        if raw_peak_dbfs <= SILENCE_THRESHOLD_DB {
            return (MIN_LEVEL_DB, 0.0, HearingAlertLevel::Normal);
        }
        let mut protected = raw_peak_dbfs;
        let mut alert = HearingAlertLevel::Normal;
        if self.soft_knee_enabled {
            let knee_start = self.ceiling_dbfs - self.warn_margin_db;
            if raw_peak_dbfs > knee_start && raw_peak_dbfs <= self.ceiling_dbfs {
                alert = HearingAlertLevel::Caution;
            }
        }
        if raw_peak_dbfs > self.ceiling_dbfs {
            protected = self.ceiling_dbfs;
            alert = HearingAlertLevel::Clamped;
        } else if self.estimated_spl_dba(protected) >= SAFE_SPL_LIMIT_DB {
            let max_dbfs_by_spl = SAFE_SPL_LIMIT_DB - self.estimated_spl_at_0dbfs;
            if protected > max_dbfs_by_spl {
                protected = max_dbfs_by_spl;
                alert = HearingAlertLevel::Clamped;
            }
        } else if self.estimated_spl_dba(protected) >= SAFE_SPL_WARNING_DB
            && alert == HearingAlertLevel::Normal
        {
            alert = HearingAlertLevel::Caution;
        }
        let reduction = (raw_peak_dbfs - protected).max(0.0);
        (protected, reduction, alert)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStrip {
    pub id: String,
    pub label: String,
    pub role: ChannelRole,
    pub fader_db: f64,
    pub pan: f64,
    pub muted: bool,
    pub solo: bool,
    pub solo_safe: bool,
    pub cue_follow_main: bool,
}

impl ChannelStrip {
    pub fn new(id: &str, label: &str, role: ChannelRole) -> Result<Self, CueMatrixError> {
        let valid_id = validate_id(id).map_err(|_| CueMatrixError::InvalidChannelId)?;
        let valid_label = validate_non_empty(label, "channel.label")?;
        let auto_safe = matches!(
            role,
            ChannelRole::ClickGuide | ChannelRole::Talkback | ChannelRole::EffectsReturn
        );
        Ok(Self {
            id: valid_id,
            label: valid_label,
            role,
            fader_db: 0.0,
            pan: 0.0,
            muted: false,
            solo: false,
            solo_safe: auto_safe,
            cue_follow_main: true,
        })
    }

    pub fn set_fader_db(&mut self, fader_db: f64) -> Result<(), CueMatrixError> {
        self.fader_db = validate_db(fader_db, "channel.fader_db")?;
        Ok(())
    }

    pub fn set_pan(&mut self, pan: f64) -> Result<(), CueMatrixError> {
        self.pan = validate_pan(pan)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueSendOverride {
    pub enabled: bool,
    pub tap_point: TapPoint,
    pub level_db: f64,
    pub pan_override: Option<f64>,
    pub follow_main_fader: bool,
    pub follow_main_pan: bool,
    pub ignore_main_mute: bool,
    pub solo_safe_override: Option<bool>,
}

impl CueSendOverride {
    pub fn new(
        tap_point: TapPoint,
        level_db: f64,
        pan_override: Option<f64>,
        follow_main_fader: bool,
        follow_main_pan: bool,
        ignore_main_mute: bool,
        solo_safe_override: Option<bool>,
    ) -> Result<Self, CueMatrixError> {
        let valid_level = validate_db(level_db, "send.level_db")?;
        let valid_pan = match pan_override {
            Some(p) => Some(validate_pan(p)?),
            None => None,
        };
        Ok(Self {
            enabled: true,
            tap_point,
            level_db: valid_level,
            pan_override: valid_pan,
            follow_main_fader,
            follow_main_pan,
            ignore_main_mute,
            solo_safe_override,
        })
    }

    pub fn default_pre_fader(level_db: f64) -> Result<Self, CueMatrixError> {
        Self::new(TapPoint::PreFader, level_db, None, false, false, true, None)
    }

    pub fn default_post_fader(level_db: f64) -> Result<Self, CueMatrixError> {
        Self::new(TapPoint::PostFader, level_db, None, true, true, false, None)
    }

    pub fn effective_level_db(&self, channel: &ChannelStrip) -> f64 {
        let base = match self.tap_point {
            TapPoint::PreFader => {
                if self.follow_main_fader {
                    self.level_db + channel.fader_db
                } else {
                    self.level_db
                }
            }
            TapPoint::PostFader => self.level_db + channel.fader_db,
            TapPoint::PreMute => self.level_db + channel.fader_db,
        };
        base.clamp(MIN_LEVEL_DB, MAX_LEVEL_DB)
    }

    pub fn effective_pan(&self, channel: &ChannelStrip) -> f64 {
        if let Some(pan) = self.pan_override {
            return pan.clamp(MIN_PAN, MAX_PAN);
        }
        if self.follow_main_pan {
            channel.pan.clamp(MIN_PAN, MAX_PAN)
        } else {
            0.0
        }
    }

    pub fn is_effectively_solo_safe(&self, channel: &ChannelStrip) -> bool {
        self.solo_safe_override.unwrap_or(channel.solo_safe)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueBusConfig {
    pub id: String,
    pub label: String,
    pub artist_name: String,
    pub master_level_db: f64,
    pub master_pan: f64,
    pub muted: bool,
    pub stereo_mode: StereoMode,
    pub pan_law: PanLaw,
    pub solo_mode: SoloMode,
    pub hearing_policy: HearingProtectionPolicy,
    pub solo_overrides: BTreeSet<String>,
    pub sends: BTreeMap<String, CueSendOverride>,
}

impl CueBusConfig {
    pub fn new(id: &str, label: &str, artist_name: &str) -> Result<Self, CueMatrixError> {
        let valid_id = validate_id(id).map_err(|_| CueMatrixError::InvalidBusId)?;
        let valid_label = validate_non_empty(label, "bus.label")?;
        let valid_artist = validate_non_empty(artist_name, "bus.artist_name")?;
        Ok(Self {
            id: valid_id,
            label: valid_label,
            artist_name: valid_artist,
            master_level_db: 0.0,
            master_pan: 0.0,
            muted: false,
            stereo_mode: StereoMode::Stereo,
            pan_law: PanLaw::EqualPower,
            solo_mode: SoloMode::SoloInPlace,
            hearing_policy: HearingProtectionPolicy::default_artist(),
            solo_overrides: BTreeSet::new(),
            sends: BTreeMap::new(),
        })
    }

    pub fn set_master_level_db(&mut self, level_db: f64) -> Result<(), CueMatrixError> {
        self.master_level_db = validate_db(level_db, "bus.master_level_db")?;
        Ok(())
    }

    pub fn set_master_pan(&mut self, pan: f64) -> Result<(), CueMatrixError> {
        self.master_pan = validate_pan(pan)?;
        Ok(())
    }

    pub fn set_hearing_ceiling(&mut self, ceiling_dbfs: f64) -> Result<(), CueMatrixError> {
        self.hearing_policy.set_ceiling(&self.id, ceiling_dbfs)
    }

    pub fn set_send(
        &mut self,
        channel_id: &str,
        send: CueSendOverride,
    ) -> Result<(), CueMatrixError> {
        let valid_id = validate_id(channel_id).map_err(|_| CueMatrixError::InvalidChannelId)?;
        self.sends.insert(valid_id, send);
        Ok(())
    }

    pub fn remove_send(&mut self, channel_id: &str) -> Option<CueSendOverride> {
        self.sends.remove(channel_id)
    }

    pub fn set_bus_solo(&mut self, channel_id: &str, solo: bool) -> Result<(), CueMatrixError> {
        let valid_id = validate_id(channel_id).map_err(|_| CueMatrixError::InvalidChannelId)?;
        if solo {
            self.solo_overrides.insert(valid_id);
        } else {
            self.solo_overrides.remove(&valid_id);
        }
        Ok(())
    }

    pub fn clear_bus_solos(&mut self) {
        self.solo_overrides.clear();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MainMonitorController {
    pub active_source: CueRouteSource,
    pub previous_source: Option<CueRouteSource>,
    pub level_db: f64,
    pub dim_enabled: bool,
    pub dim_attenuation_db: f64,
    pub muted: bool,
    pub mono_sum: bool,
    pub hearing_policy: HearingProtectionPolicy,
}

impl Default for MainMonitorController {
    fn default() -> Self {
        Self::new()
    }
}

impl MainMonitorController {
    pub fn new() -> Self {
        Self {
            active_source: CueRouteSource::MainMix,
            previous_source: None,
            level_db: 0.0,
            dim_enabled: false,
            dim_attenuation_db: -20.0,
            muted: false,
            mono_sum: false,
            hearing_policy: HearingProtectionPolicy::default_control_room(),
        }
    }

    pub fn audition_cue(&mut self, bus_id: &str) -> Result<(), CueMatrixError> {
        let valid_id = validate_id(bus_id).map_err(|_| CueMatrixError::InvalidBusId)?;
        let target = CueRouteSource::CueBus(valid_id);
        if self.active_source != target {
            self.previous_source = Some(self.active_source.clone());
            self.active_source = target;
        }
        Ok(())
    }

    pub fn return_to_main(&mut self) {
        self.previous_source = Some(self.active_source.clone());
        self.active_source = CueRouteSource::MainMix;
    }

    pub fn toggle_cue_audition(&mut self, bus_id: &str) -> Result<CueRouteSource, CueMatrixError> {
        let valid_id = validate_id(bus_id).map_err(|_| CueMatrixError::InvalidBusId)?;
        let target = CueRouteSource::CueBus(valid_id);
        if self.active_source == target {
            self.return_to_main();
        } else {
            self.previous_source = Some(self.active_source.clone());
            self.active_source = target;
        }
        Ok(self.active_source.clone())
    }

    pub fn set_level_db(&mut self, level_db: f64) -> Result<(), CueMatrixError> {
        self.level_db = validate_db(level_db, "monitor.level_db")?;
        Ok(())
    }

    pub fn set_dim(&mut self, enabled: bool) {
        self.dim_enabled = enabled;
    }

    pub fn set_dim_attenuation_db(&mut self, attenuation_db: f64) -> Result<(), CueMatrixError> {
        if !attenuation_db.is_finite() || attenuation_db > 0.0 || attenuation_db < MIN_DIM_DB {
            return Err(CueMatrixError::InvalidDimAttenuation {
                value_db: format!("{attenuation_db:.2}"),
            });
        }
        self.dim_attenuation_db = attenuation_db;
        Ok(())
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    pub fn set_mono_sum(&mut self, mono_sum: bool) {
        self.mono_sum = mono_sum;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelContribution {
    pub channel_id: String,
    pub bus_id: String,
    pub tap_point: TapPoint,
    pub active: bool,
    pub muted_by_channel: bool,
    pub muted_by_solo: bool,
    pub solo_safe_protected: bool,
    pub effective_level_db: f64,
    pub effective_pan: f64,
    pub left_gain: f64,
    pub right_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusMixSnapshot {
    pub bus_id: String,
    pub artist_name: String,
    pub any_solo_active: bool,
    pub raw_peak_dbfs: f64,
    pub protected_peak_dbfs: f64,
    pub gain_reduction_db: f64,
    pub alert_level: HearingAlertLevel,
    pub estimated_spl_dba: f64,
    pub muted: bool,
    pub mono_sum: bool,
    pub contributions: BTreeMap<String, ChannelContribution>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlRoomMonitorSnapshot {
    pub source: CueRouteSource,
    pub dim_enabled: bool,
    pub muted: bool,
    pub mono_sum: bool,
    pub raw_peak_dbfs: f64,
    pub protected_peak_dbfs: f64,
    pub gain_reduction_db: f64,
    pub alert_level: HearingAlertLevel,
    pub estimated_spl_dba: f64,
    pub active_bus_snapshot: Option<BusMixSnapshot>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixDiagnostic {
    pub bus_count: usize,
    pub channel_count: usize,
    pub solo_active_channels: BTreeSet<String>,
    pub solo_safe_channels: BTreeSet<String>,
    pub clamped_buses: BTreeSet<String>,
    pub caution_buses: BTreeSet<String>,
    pub max_estimated_spl_dba: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadphoneCueMatrix {
    pub sample_rate_hz: u32,
    pub main_solo_mode: SoloMode,
    channels: BTreeMap<String, ChannelStrip>,
    buses: BTreeMap<String, CueBusConfig>,
    pub monitor: MainMonitorController,
}

impl HeadphoneCueMatrix {
    pub fn new(sample_rate_hz: u32) -> Result<Self, CueMatrixError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(CueMatrixError::InvalidSampleRate { hz: sample_rate_hz });
        }
        Ok(Self {
            sample_rate_hz,
            main_solo_mode: SoloMode::SoloInPlace,
            channels: BTreeMap::new(),
            buses: BTreeMap::new(),
            monitor: MainMonitorController::new(),
        })
    }

    pub fn add_channel(&mut self, channel: ChannelStrip) -> Result<(), CueMatrixError> {
        if self.channels.contains_key(&channel.id) {
            return Err(CueMatrixError::DuplicateChannel { id: channel.id });
        }
        if self.channels.len() >= MAX_CHANNELS {
            return Err(CueMatrixError::MaxChannelsExceeded {
                limit: MAX_CHANNELS,
            });
        }
        self.channels.insert(channel.id.clone(), channel);
        Ok(())
    }

    pub fn remove_channel(&mut self, channel_id: &str) -> Result<ChannelStrip, CueMatrixError> {
        let removed =
            self.channels
                .remove(channel_id)
                .ok_or_else(|| CueMatrixError::ChannelNotFound {
                    id: channel_id.to_string(),
                })?;
        for bus in self.buses.values_mut() {
            bus.sends.remove(channel_id);
            bus.solo_overrides.remove(channel_id);
        }
        Ok(removed)
    }

    pub fn channel(&self, channel_id: &str) -> Option<&ChannelStrip> {
        self.channels.get(channel_id)
    }

    pub fn channel_mut(&mut self, channel_id: &str) -> Option<&mut ChannelStrip> {
        self.channels.get_mut(channel_id)
    }

    pub fn add_cue_bus(&mut self, bus: CueBusConfig) -> Result<(), CueMatrixError> {
        if self.buses.contains_key(&bus.id) {
            return Err(CueMatrixError::DuplicateBus { id: bus.id });
        }
        if self.buses.len() >= MAX_CUE_BUSES {
            return Err(CueMatrixError::MaxBusesExceeded {
                limit: MAX_CUE_BUSES,
            });
        }
        self.buses.insert(bus.id.clone(), bus);
        Ok(())
    }

    pub fn remove_cue_bus(&mut self, bus_id: &str) -> Result<CueBusConfig, CueMatrixError> {
        let removed = self
            .buses
            .remove(bus_id)
            .ok_or_else(|| CueMatrixError::BusNotFound {
                id: bus_id.to_string(),
            })?;
        if let CueRouteSource::CueBus(ref active_id) = self.monitor.active_source
            && active_id == bus_id
        {
            self.monitor.return_to_main();
        }
        Ok(removed)
    }

    pub fn cue_bus(&self, bus_id: &str) -> Option<&CueBusConfig> {
        self.buses.get(bus_id)
    }

    pub fn cue_bus_mut(&mut self, bus_id: &str) -> Option<&mut CueBusConfig> {
        self.buses.get_mut(bus_id)
    }

    pub fn set_channel_fader(
        &mut self,
        channel_id: &str,
        fader_db: f64,
    ) -> Result<(), CueMatrixError> {
        let channel =
            self.channels
                .get_mut(channel_id)
                .ok_or_else(|| CueMatrixError::ChannelNotFound {
                    id: channel_id.to_string(),
                })?;
        channel.set_fader_db(fader_db)
    }

    pub fn set_channel_pan(&mut self, channel_id: &str, pan: f64) -> Result<(), CueMatrixError> {
        let channel =
            self.channels
                .get_mut(channel_id)
                .ok_or_else(|| CueMatrixError::ChannelNotFound {
                    id: channel_id.to_string(),
                })?;
        channel.set_pan(pan)
    }

    pub fn set_channel_mute(
        &mut self,
        channel_id: &str,
        muted: bool,
    ) -> Result<(), CueMatrixError> {
        let channel =
            self.channels
                .get_mut(channel_id)
                .ok_or_else(|| CueMatrixError::ChannelNotFound {
                    id: channel_id.to_string(),
                })?;
        channel.muted = muted;
        Ok(())
    }

    pub fn set_channel_solo(&mut self, channel_id: &str, solo: bool) -> Result<(), CueMatrixError> {
        let channel =
            self.channels
                .get_mut(channel_id)
                .ok_or_else(|| CueMatrixError::ChannelNotFound {
                    id: channel_id.to_string(),
                })?;
        channel.solo = solo;
        Ok(())
    }

    pub fn set_channel_solo_safe(
        &mut self,
        channel_id: &str,
        solo_safe: bool,
    ) -> Result<(), CueMatrixError> {
        let channel =
            self.channels
                .get_mut(channel_id)
                .ok_or_else(|| CueMatrixError::ChannelNotFound {
                    id: channel_id.to_string(),
                })?;
        channel.solo_safe = solo_safe;
        Ok(())
    }

    pub fn set_send_override(
        &mut self,
        bus_id: &str,
        channel_id: &str,
        send: CueSendOverride,
    ) -> Result<(), CueMatrixError> {
        if !self.channels.contains_key(channel_id) {
            return Err(CueMatrixError::ChannelNotFound {
                id: channel_id.to_string(),
            });
        }
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| CueMatrixError::BusNotFound {
                id: bus_id.to_string(),
            })?;
        bus.set_send(channel_id, send)
    }

    pub fn clear_send_override(
        &mut self,
        bus_id: &str,
        channel_id: &str,
    ) -> Result<Option<CueSendOverride>, CueMatrixError> {
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| CueMatrixError::BusNotFound {
                id: bus_id.to_string(),
            })?;
        Ok(bus.remove_send(channel_id))
    }

    pub fn set_bus_solo_override(
        &mut self,
        bus_id: &str,
        channel_id: &str,
        solo: bool,
    ) -> Result<(), CueMatrixError> {
        if !self.channels.contains_key(channel_id) {
            return Err(CueMatrixError::ChannelNotFound {
                id: channel_id.to_string(),
            });
        }
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| CueMatrixError::BusNotFound {
                id: bus_id.to_string(),
            })?;
        bus.set_bus_solo(channel_id, solo)
    }

    pub fn audition_cue_on_main(&mut self, bus_id: &str) -> Result<(), CueMatrixError> {
        if !self.buses.contains_key(bus_id) {
            return Err(CueMatrixError::BusNotFound {
                id: bus_id.to_string(),
            });
        }
        self.monitor.audition_cue(bus_id)
    }

    pub fn return_main_monitor(&mut self) {
        self.monitor.return_to_main();
    }

    pub fn toggle_cue_audition(&mut self, bus_id: &str) -> Result<CueRouteSource, CueMatrixError> {
        if !self.buses.contains_key(bus_id) {
            return Err(CueMatrixError::BusNotFound {
                id: bus_id.to_string(),
            });
        }
        self.monitor.toggle_cue_audition(bus_id)
    }

    pub fn set_bus_hearing_ceiling(
        &mut self,
        bus_id: &str,
        ceiling_dbfs: f64,
    ) -> Result<(), CueMatrixError> {
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| CueMatrixError::BusNotFound {
                id: bus_id.to_string(),
            })?;
        bus.set_hearing_ceiling(ceiling_dbfs)
    }

    pub fn lock_bus_hearing_ceiling(
        &mut self,
        bus_id: &str,
        locked: bool,
    ) -> Result<(), CueMatrixError> {
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| CueMatrixError::BusNotFound {
                id: bus_id.to_string(),
            })?;
        bus.hearing_policy.set_locked(locked);
        Ok(())
    }

    pub fn apply_artist_more_me_boost(
        &mut self,
        bus_id: &str,
        channel_id: &str,
        boost_db: f64,
    ) -> Result<f64, CueMatrixError> {
        if !boost_db.is_finite() || !(-24.0..=12.0).contains(&boost_db) {
            return Err(CueMatrixError::BoostOutOfRange {
                value_db: format!("{boost_db:.2}"),
            });
        }
        if !self.channels.contains_key(channel_id) {
            return Err(CueMatrixError::ChannelNotFound {
                id: channel_id.to_string(),
            });
        }
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| CueMatrixError::BusNotFound {
                id: bus_id.to_string(),
            })?;
        let current = bus.sends.get(channel_id).map_or(0.0, |s| s.level_db);
        let next = (current + boost_db).clamp(MIN_LEVEL_DB, MAX_LEVEL_DB);
        if let Some(existing) = bus.sends.get_mut(channel_id) {
            existing.level_db = next;
        } else {
            bus.sends.insert(
                channel_id.to_string(),
                CueSendOverride::default_pre_fader(next)?,
            );
        }
        Ok(next)
    }

    pub fn reset_all_solos(&mut self) {
        for channel in self.channels.values_mut() {
            channel.solo = false;
        }
        for bus in self.buses.values_mut() {
            bus.clear_bus_solos();
        }
    }

    pub fn evaluate_bus_mix(&self, bus_id: &str) -> Result<BusMixSnapshot, CueMatrixError> {
        let bus = self
            .buses
            .get(bus_id)
            .ok_or_else(|| CueMatrixError::BusNotFound {
                id: bus_id.to_string(),
            })?;
        let any_solo_active = match bus.solo_mode {
            SoloMode::SoloInPlace => {
                !bus.solo_overrides.is_empty() || self.channels.values().any(|ch| ch.solo)
            }
            SoloMode::PreFaderListen | SoloMode::AfterFaderListen => !bus.solo_overrides.is_empty(),
        };

        let mut contributions = BTreeMap::new();
        let mut sum_left_sq = 0.0_f64;
        let mut sum_right_sq = 0.0_f64;

        for (channel_id, channel) in &self.channels {
            let (tap_point, send_enabled, eff_level_db, eff_pan, ignore_mute, solo_safe_protected) =
                if let Some(send) = bus.sends.get(channel_id) {
                    (
                        send.tap_point,
                        send.enabled,
                        send.effective_level_db(channel),
                        send.effective_pan(channel),
                        send.ignore_main_mute || matches!(send.tap_point, TapPoint::PreMute),
                        send.is_effectively_solo_safe(channel),
                    )
                } else {
                    (
                        TapPoint::PostFader,
                        channel.cue_follow_main,
                        channel.fader_db,
                        channel.pan,
                        false,
                        channel.solo_safe,
                    )
                };

            let is_soloed_here = match bus.solo_mode {
                SoloMode::SoloInPlace => channel.solo || bus.solo_overrides.contains(channel_id),
                SoloMode::PreFaderListen | SoloMode::AfterFaderListen => {
                    bus.solo_overrides.contains(channel_id)
                }
            };

            let muted_by_channel = channel.muted && !ignore_mute;
            let muted_by_solo = any_solo_active && !is_soloed_here && !solo_safe_protected;
            let active = send_enabled && !bus.muted && !muted_by_channel && !muted_by_solo;

            let (mut left_gain, mut right_gain) = if active {
                let lin = db_to_linear(eff_level_db) * db_to_linear(bus.master_level_db);
                let (pl, pr) = pan_gains(eff_pan, bus.pan_law);
                let (ml, mr) = pan_gains(bus.master_pan, bus.pan_law);
                (lin * pl * ml, lin * pr * mr)
            } else {
                (0.0, 0.0)
            };

            if bus.stereo_mode == StereoMode::MonoSum {
                let mono = 0.5 * (left_gain + right_gain);
                left_gain = mono;
                right_gain = mono;
            }

            if active {
                sum_left_sq += left_gain * left_gain;
                sum_right_sq += right_gain * right_gain;
            }

            contributions.insert(
                channel_id.clone(),
                ChannelContribution {
                    channel_id: channel_id.clone(),
                    bus_id: bus.id.clone(),
                    tap_point,
                    active,
                    muted_by_channel,
                    muted_by_solo,
                    solo_safe_protected,
                    effective_level_db: eff_level_db,
                    effective_pan: eff_pan,
                    left_gain,
                    right_gain,
                },
            );
        }

        let peak_lin = sum_left_sq.sqrt().max(sum_right_sq.sqrt());
        let raw_peak_dbfs = if bus.muted || peak_lin <= 0.0 {
            MIN_LEVEL_DB
        } else {
            linear_to_db(peak_lin)
        };
        let (protected_peak_dbfs, gain_reduction_db, alert_level) =
            bus.hearing_policy.protect_peak_dbfs(raw_peak_dbfs);
        let estimated_spl_dba = bus.hearing_policy.estimated_spl_dba(protected_peak_dbfs);

        Ok(BusMixSnapshot {
            bus_id: bus.id.clone(),
            artist_name: bus.artist_name.clone(),
            any_solo_active,
            raw_peak_dbfs,
            protected_peak_dbfs,
            gain_reduction_db,
            alert_level,
            estimated_spl_dba,
            muted: bus.muted,
            mono_sum: bus.stereo_mode == StereoMode::MonoSum,
            contributions,
        })
    }

    pub fn evaluate_main_monitor(&self) -> Result<ControlRoomMonitorSnapshot, CueMatrixError> {
        let dim_db = if self.monitor.dim_enabled {
            self.monitor.dim_attenuation_db
        } else {
            0.0
        };
        match &self.monitor.active_source {
            CueRouteSource::CueBus(bus_id) => {
                let bus_snapshot = self.evaluate_bus_mix(bus_id)?;
                let raw_peak_dbfs = if self.monitor.muted || bus_snapshot.muted {
                    MIN_LEVEL_DB
                } else {
                    (bus_snapshot.protected_peak_dbfs + self.monitor.level_db + dim_db)
                        .clamp(MIN_LEVEL_DB, MAX_LEVEL_DB)
                };
                let (protected_peak_dbfs, gain_reduction_db, alert_level) =
                    self.monitor.hearing_policy.protect_peak_dbfs(raw_peak_dbfs);
                let estimated_spl_dba = self
                    .monitor
                    .hearing_policy
                    .estimated_spl_dba(protected_peak_dbfs);
                Ok(ControlRoomMonitorSnapshot {
                    source: CueRouteSource::CueBus(bus_id.clone()),
                    dim_enabled: self.monitor.dim_enabled,
                    muted: self.monitor.muted,
                    mono_sum: self.monitor.mono_sum || bus_snapshot.mono_sum,
                    raw_peak_dbfs,
                    protected_peak_dbfs,
                    gain_reduction_db,
                    alert_level,
                    estimated_spl_dba,
                    active_bus_snapshot: Some(bus_snapshot),
                })
            }
            CueRouteSource::MainMix => {
                let any_solo_active = self.channels.values().any(|ch| ch.solo);
                let mut sum_left_sq = 0.0_f64;
                let mut sum_right_sq = 0.0_f64;
                for channel in self.channels.values() {
                    let muted_by_solo = any_solo_active && !channel.solo && !channel.solo_safe;
                    if self.monitor.muted || channel.muted || muted_by_solo {
                        continue;
                    }
                    let lin = db_to_linear(channel.fader_db + self.monitor.level_db + dim_db);
                    let (pl, pr) = pan_gains(channel.pan, PanLaw::EqualPower);
                    let (l, r) = if self.monitor.mono_sum {
                        let m = 0.5 * lin * (pl + pr);
                        (m, m)
                    } else {
                        (lin * pl, lin * pr)
                    };
                    sum_left_sq += l * l;
                    sum_right_sq += r * r;
                }
                let peak_lin = sum_left_sq.sqrt().max(sum_right_sq.sqrt());
                let raw_peak_dbfs = if self.monitor.muted || peak_lin <= 0.0 {
                    MIN_LEVEL_DB
                } else {
                    linear_to_db(peak_lin)
                };
                let (protected_peak_dbfs, gain_reduction_db, alert_level) =
                    self.monitor.hearing_policy.protect_peak_dbfs(raw_peak_dbfs);
                let estimated_spl_dba = self
                    .monitor
                    .hearing_policy
                    .estimated_spl_dba(protected_peak_dbfs);
                Ok(ControlRoomMonitorSnapshot {
                    source: CueRouteSource::MainMix,
                    dim_enabled: self.monitor.dim_enabled,
                    muted: self.monitor.muted,
                    mono_sum: self.monitor.mono_sum,
                    raw_peak_dbfs,
                    protected_peak_dbfs,
                    gain_reduction_db,
                    alert_level,
                    estimated_spl_dba,
                    active_bus_snapshot: None,
                })
            }
        }
    }

    pub fn evaluate_all_buses(&self) -> BTreeMap<String, BusMixSnapshot> {
        let mut results = BTreeMap::new();
        for bus_id in self.buses.keys() {
            if let Ok(snap) = self.evaluate_bus_mix(bus_id) {
                results.insert(bus_id.clone(), snap);
            }
        }
        results
    }

    pub fn active_channel_count_for_bus(&self, bus_id: &str) -> Result<usize, CueMatrixError> {
        let snap = self.evaluate_bus_mix(bus_id)?;
        Ok(snap.contributions.values().filter(|c| c.active).count())
    }

    pub fn diagnostics(&self) -> MatrixDiagnostic {
        let mut solo_active_channels = BTreeSet::new();
        let mut solo_safe_channels = BTreeSet::new();
        for ch in self.channels.values() {
            if ch.solo {
                solo_active_channels.insert(ch.id.clone());
            }
            if ch.solo_safe {
                solo_safe_channels.insert(ch.id.clone());
            }
        }
        let mut clamped_buses = BTreeSet::new();
        let mut caution_buses = BTreeSet::new();
        let mut max_estimated_spl_dba = 0.0_f64;
        for snap in self.evaluate_all_buses().values() {
            match snap.alert_level {
                HearingAlertLevel::Clamped => {
                    clamped_buses.insert(snap.bus_id.clone());
                }
                HearingAlertLevel::Caution => {
                    caution_buses.insert(snap.bus_id.clone());
                }
                HearingAlertLevel::Normal => {}
            }
            if snap.estimated_spl_dba > max_estimated_spl_dba {
                max_estimated_spl_dba = snap.estimated_spl_dba;
            }
        }
        MatrixDiagnostic {
            bus_count: self.buses.len(),
            channel_count: self.channels.len(),
            solo_active_channels,
            solo_safe_channels,
            clamped_buses,
            caution_buses,
            max_estimated_spl_dba,
        }
    }
}

fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= SILENCE_THRESHOLD_DB {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        return MIN_LEVEL_DB;
    }
    (20.0 * linear.log10()).max(MIN_LEVEL_DB)
}

fn pan_gains(pan: f64, law: PanLaw) -> (f64, f64) {
    let clamped = pan.clamp(MIN_PAN, MAX_PAN);
    match law {
        PanLaw::EqualPower => {
            let theta = (clamped + 1.0) * FRAC_PI_4;
            (theta.cos(), theta.sin())
        }
        PanLaw::Linear => {
            let right = 0.5 * (clamped + 1.0);
            let left = 1.0 - right;
            (left, right)
        }
    }
}

fn validate_id(raw: &str) -> Result<String, CueMatrixError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(CueMatrixError::InvalidBusId);
    }
    Ok(trimmed.to_string())
}

fn validate_non_empty(raw: &str, field: &'static str) -> Result<String, CueMatrixError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CueMatrixError::EmptyLabel { field });
    }
    Ok(trimmed.to_string())
}

fn validate_db(value: f64, field: &'static str) -> Result<f64, CueMatrixError> {
    if !value.is_finite() {
        return Err(CueMatrixError::NonFiniteValue { field });
    }
    if !(MIN_LEVEL_DB..=MAX_LEVEL_DB).contains(&value) {
        return Err(CueMatrixError::LevelOutOfRange {
            value_db: format!("{value:.2}"),
            min_db: format!("{MIN_LEVEL_DB:.1}"),
            max_db: format!("{MAX_LEVEL_DB:.1}"),
        });
    }
    Ok(value)
}

fn validate_pan(value: f64) -> Result<f64, CueMatrixError> {
    if !value.is_finite() {
        return Err(CueMatrixError::NonFiniteValue { field: "pan" });
    }
    if !(MIN_PAN..=MAX_PAN).contains(&value) {
        return Err(CueMatrixError::PanOutOfRange {
            value: format!("{value:.3}"),
        });
    }
    Ok(value)
}

fn validate_ceiling_db(value: f64) -> Result<f64, CueMatrixError> {
    if !value.is_finite() {
        return Err(CueMatrixError::NonFiniteValue {
            field: "hearing_policy.ceiling_dbfs",
        });
    }
    if !(MIN_HEARING_CEILING_DBFS..=MAX_HEARING_CEILING_DBFS).contains(&value) {
        return Err(CueMatrixError::HearingLimitOutOfRange {
            value_db: format!("{value:.2}"),
            min_db: format!("{MIN_HEARING_CEILING_DBFS:.1}"),
            max_db: format!("{MAX_HEARING_CEILING_DBFS:.1}"),
        });
    }
    Ok(value)
}

#[cfg(test)]
mod tests;
