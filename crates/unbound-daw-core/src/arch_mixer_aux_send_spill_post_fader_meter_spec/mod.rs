use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_DEFAULT_BUSES: usize = 64;
const MAX_DEFAULT_CHANNELS: usize = 512;
const MAX_DEFAULT_SENDS_PER_CHANNEL: usize = 32;
const MIN_ALLOWED_DB: f64 = -144.0;
const MAX_ALLOWED_DB: f64 = 24.0;
const MIN_RMS_WINDOW_MS: u32 = 10;
const MAX_RMS_WINDOW_MS: u32 = 2000;
const MIN_SAMPLE_RATE_HZ: u32 = 8000;
const MAX_SAMPLE_RATE_HZ: u32 = 384000;
const EPSILON_LINEAR: f64 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SendTapPoint {
    PreInsert,
    PreFader,
    PostFader,
    PostPan,
}

impl SendTapPoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreInsert => "插入前",
            Self::PreFader => "推前",
            Self::PostFader => "推后",
            Self::PostPan => "声像后",
        }
    }

    pub fn follows_fader(self) -> bool {
        matches!(self, Self::PostFader | Self::PostPan)
    }

    pub fn follows_pan(self) -> bool {
        matches!(self, Self::PostPan)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillSortOrder {
    ChannelIndex,
    SendLevelDesc,
    PostFaderPeakDesc,
    BusContributionDesc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillVisibilityFilter {
    AllActiveSends,
    UnmutedOnly,
    AudibleAboveThreshold,
    PostFaderOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterBallisticsMode {
    Peak,
    Rms,
    PeakAndRms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MeterClipState {
    Nominal,
    Caution,
    Over,
}

impl MeterClipState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nominal => "正常",
            Self::Caution => "预警",
            Self::Over => "削波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillLinkageMode {
    Manual,
    FollowSelectedBus,
    FollowSoloedBus,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AuxSendSpillError {
    EmptyChannelId,
    EmptyBusId,
    DuplicateChannelId(String),
    DuplicateBusId(String),
    UnknownBusId(String),
    UnknownChannelId(String),
    InvalidFaderDb { value_db: f64 },
    InvalidSendDb { value_db: f64 },
    InvalidPan { value: f64 },
    InvalidMeterDb { value_db: f64 },
    InvalidThresholdDb { value_db: f64 },
    InvalidWindowMs { value_ms: u32 },
    InvalidClipThresholdDb { value_db: f64 },
    InvalidSampleRateHz { sample_rate_hz: u32 },
    InvalidStereoWidth { value: f64 },
    CapacityExceeded { kind: String, limit: usize },
    SpillNotOpen,
    InvalidRevisionOrder { min_revision: u64, got: u64 },
    MismatchedBusComparison { prev_bus: String, next_bus: String },
}

impl fmt::Display for AuxSendSpillError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChannelId => write!(f, "通道标识不能为空"),
            Self::EmptyBusId => write!(f, "辅助总线标识不能为空"),
            Self::DuplicateChannelId(id) => write!(f, "通道标识重复：{}", id),
            Self::DuplicateBusId(id) => write!(f, "辅助总线标识重复：{}", id),
            Self::UnknownBusId(id) => write!(f, "未找到辅助总线：{}", id),
            Self::UnknownChannelId(id) => write!(f, "未找到通道：{}", id),
            Self::InvalidFaderDb { value_db } => {
                write!(f, "推子增益超出有效范围：{} dB", value_db)
            }
            Self::InvalidSendDb { value_db } => {
                write!(f, "发送增益超出有效范围：{} dB", value_db)
            }
            Self::InvalidPan { value } => {
                write!(f, "声像位置超出 [-1.0, 1.0] 范围：{}", value)
            }
            Self::InvalidMeterDb { value_db } => {
                write!(f, "电平表读数超出有效范围：{} dB", value_db)
            }
            Self::InvalidThresholdDb { value_db } => {
                write!(f, "阈值设定无效：{} dB", value_db)
            }
            Self::InvalidWindowMs { value_ms } => {
                write!(
                    f,
                    "RMS 积分窗口超出 [{}, {}] 毫秒范围：{} ms",
                    MIN_RMS_WINDOW_MS, MAX_RMS_WINDOW_MS, value_ms
                )
            }
            Self::InvalidClipThresholdDb { value_db } => {
                write!(f, "削波阈值无效或低于预警阈值：{} dB", value_db)
            }
            Self::InvalidSampleRateHz { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出 [{}, {}] Hz 范围：{} Hz",
                    MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ, sample_rate_hz
                )
            }
            Self::InvalidStereoWidth { value } => {
                write!(f, "立体声宽度超出 [0.0, 2.0] 范围：{}", value)
            }
            Self::CapacityExceeded { kind, limit } => {
                write!(f, "{}数量超过上限：{}", kind, limit)
            }
            Self::SpillNotOpen => write!(f, "当前未打开任何辅助发送展开视图"),
            Self::InvalidRevisionOrder { min_revision, got } => {
                write!(
                    f,
                    "快照版本顺序无效：要求不小于 {}，实际为 {}",
                    min_revision, got
                )
            }
            Self::MismatchedBusComparison { prev_bus, next_bus } => {
                write!(
                    f,
                    "无法对比不同辅助总线的展开快照：{} 与 {}",
                    prev_bus, next_bus
                )
            }
        }
    }
}

impl std::error::Error for AuxSendSpillError {}

#[derive(Debug, Clone, PartialEq)]
pub struct MeterLinkageConfig {
    pub ballistics: MeterBallisticsMode,
    pub rms_window_ms: u32,
    pub caution_threshold_db: f64,
    pub clip_threshold_db: f64,
    pub noise_floor_db: f64,
    pub audible_threshold_db: f64,
    pub sample_rate_hz: u32,
    pub auto_collapse_when_empty: bool,
    pub max_buses: usize,
    pub max_channels: usize,
    pub max_sends_per_channel: usize,
}

impl Default for MeterLinkageConfig {
    fn default() -> Self {
        Self {
            ballistics: MeterBallisticsMode::PeakAndRms,
            rms_window_ms: 300,
            caution_threshold_db: -6.0,
            clip_threshold_db: 0.0,
            noise_floor_db: -96.0,
            audible_threshold_db: -60.0,
            sample_rate_hz: 48000,
            auto_collapse_when_empty: true,
            max_buses: MAX_DEFAULT_BUSES,
            max_channels: MAX_DEFAULT_CHANNELS,
            max_sends_per_channel: MAX_DEFAULT_SENDS_PER_CHANNEL,
        }
    }
}

impl MeterLinkageConfig {
    pub fn validate(&self) -> Result<(), AuxSendSpillError> {
        if !(MIN_RMS_WINDOW_MS..=MAX_RMS_WINDOW_MS).contains(&self.rms_window_ms) {
            return Err(AuxSendSpillError::InvalidWindowMs {
                value_ms: self.rms_window_ms,
            });
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(AuxSendSpillError::InvalidSampleRateHz {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !is_valid_db(self.noise_floor_db) {
            return Err(AuxSendSpillError::InvalidThresholdDb {
                value_db: self.noise_floor_db,
            });
        }
        if !is_valid_db(self.audible_threshold_db)
            || self.audible_threshold_db < self.noise_floor_db
        {
            return Err(AuxSendSpillError::InvalidThresholdDb {
                value_db: self.audible_threshold_db,
            });
        }
        if !is_valid_db(self.caution_threshold_db)
            || self.caution_threshold_db <= self.audible_threshold_db
        {
            return Err(AuxSendSpillError::InvalidThresholdDb {
                value_db: self.caution_threshold_db,
            });
        }
        if !is_valid_db(self.clip_threshold_db)
            || self.clip_threshold_db <= self.caution_threshold_db
        {
            return Err(AuxSendSpillError::InvalidClipThresholdDb {
                value_db: self.clip_threshold_db,
            });
        }
        if self.max_buses == 0 {
            return Err(AuxSendSpillError::CapacityExceeded {
                kind: String::from("辅助总线"),
                limit: 0,
            });
        }
        if self.max_channels == 0 {
            return Err(AuxSendSpillError::CapacityExceeded {
                kind: String::from("通道"),
                limit: 0,
            });
        }
        if self.max_sends_per_channel == 0 {
            return Err(AuxSendSpillError::CapacityExceeded {
                kind: String::from("单通道发送"),
                limit: 0,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuxBusSpec {
    pub bus_id: String,
    pub display_name: String,
    pub return_fader_db: f64,
    pub return_muted: bool,
    pub return_soloed: bool,
    pub stereo_width: f64,
    pub slot_order: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuxSendSlot {
    pub bus_id: String,
    pub tap_point: SendTapPoint,
    pub level_db: f64,
    pub pan: f64,
    pub muted: bool,
    pub invert_phase: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PostFaderMeterFrame {
    pub pre_fader_peak_db: f64,
    pub post_fader_peak_db: f64,
    pub post_fader_rms_db: f64,
    pub clipped: bool,
    pub sample_frame: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStripState {
    pub channel_id: String,
    pub display_name: String,
    pub channel_index: u32,
    pub fader_db: f64,
    pub pan: f64,
    pub muted: bool,
    pub soloed: bool,
    pub sends: BTreeMap<String, AuxSendSlot>,
    pub meter: PostFaderMeterFrame,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpillChannelEntry {
    pub channel_id: String,
    pub display_name: String,
    pub channel_index: u32,
    pub bus_id: String,
    pub tap_point: SendTapPoint,
    pub send_level_db: f64,
    pub effective_send_peak_db: f64,
    pub channel_post_fader_peak_db: f64,
    pub channel_post_fader_rms_db: f64,
    pub effective_bus_contribution_db: f64,
    pub meter_clip_state: MeterClipState,
    pub channel_muted: bool,
    pub send_muted: bool,
    pub audible: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuxSpillSummary {
    pub bus_id: String,
    pub entry_count: usize,
    pub audible_count: usize,
    pub post_fader_count: usize,
    pub pre_fader_count: usize,
    pub clip_count: usize,
    pub caution_count: usize,
    pub summed_contribution_db: f64,
    pub bus_headroom_db: f64,
    pub peak_contributor_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuxSpillSnapshot {
    pub revision: u64,
    pub bus_id: String,
    pub linkage_mode: SpillLinkageMode,
    pub sort_order: SpillSortOrder,
    pub visibility_filter: SpillVisibilityFilter,
    pub entries: Vec<SpillChannelEntry>,
    pub summary: AuxSpillSummary,
    pub collapsed: bool,
    pub diagnostic_notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeterLinkageDiff {
    pub added_channels: BTreeSet<String>,
    pub removed_channels: BTreeSet<String>,
    pub clip_state_changed: BTreeMap<String, (MeterClipState, MeterClipState)>,
    pub peak_delta_db: BTreeMap<String, f64>,
    pub summary_headroom_delta_db: f64,
}

pub struct AuxSendSpillController {
    config: MeterLinkageConfig,
    buses: BTreeMap<String, AuxBusSpec>,
    channels: BTreeMap<String, ChannelStripState>,
    active_bus_id: Option<String>,
    linkage_mode: SpillLinkageMode,
    sort_order: SpillSortOrder,
    visibility_filter: SpillVisibilityFilter,
    revision: u64,
}

impl AuxSendSpillController {
    pub fn new(config: MeterLinkageConfig) -> Result<Self, AuxSendSpillError> {
        config.validate()?;
        Ok(Self {
            config,
            buses: BTreeMap::new(),
            channels: BTreeMap::new(),
            active_bus_id: None,
            linkage_mode: SpillLinkageMode::Manual,
            sort_order: SpillSortOrder::ChannelIndex,
            visibility_filter: SpillVisibilityFilter::AllActiveSends,
            revision: 0,
        })
    }

    pub fn config(&self) -> &MeterLinkageConfig {
        &self.config
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn active_bus_id(&self) -> Option<&str> {
        self.active_bus_id.as_deref()
    }

    pub fn bus_count(&self) -> usize {
        self.buses.len()
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn register_bus(&mut self, bus: AuxBusSpec) -> Result<(), AuxSendSpillError> {
        if bus.bus_id.trim().is_empty() {
            return Err(AuxSendSpillError::EmptyBusId);
        }
        if self.buses.contains_key(&bus.bus_id) {
            return Err(AuxSendSpillError::DuplicateBusId(bus.bus_id));
        }
        if self.buses.len() >= self.config.max_buses {
            return Err(AuxSendSpillError::CapacityExceeded {
                kind: String::from("辅助总线"),
                limit: self.config.max_buses,
            });
        }
        validate_fader_db(bus.return_fader_db)?;
        validate_stereo_width(bus.stereo_width)?;
        self.buses.insert(bus.bus_id.clone(), bus);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn register_channel(
        &mut self,
        channel: ChannelStripState,
    ) -> Result<(), AuxSendSpillError> {
        if channel.channel_id.trim().is_empty() {
            return Err(AuxSendSpillError::EmptyChannelId);
        }
        if self.channels.contains_key(&channel.channel_id) {
            return Err(AuxSendSpillError::DuplicateChannelId(channel.channel_id));
        }
        if self.channels.len() >= self.config.max_channels {
            return Err(AuxSendSpillError::CapacityExceeded {
                kind: String::from("通道"),
                limit: self.config.max_channels,
            });
        }
        validate_fader_db(channel.fader_db)?;
        validate_pan(channel.pan)?;
        validate_meter_frame(&channel.meter)?;
        if channel.sends.len() > self.config.max_sends_per_channel {
            return Err(AuxSendSpillError::CapacityExceeded {
                kind: String::from("单通道发送"),
                limit: self.config.max_sends_per_channel,
            });
        }
        for (bus_key, send) in &channel.sends {
            if !self.buses.contains_key(bus_key) || !self.buses.contains_key(&send.bus_id) {
                return Err(AuxSendSpillError::UnknownBusId(send.bus_id.clone()));
            }
            validate_send_db(send.level_db)?;
            validate_pan(send.pan)?;
        }
        self.channels.insert(channel.channel_id.clone(), channel);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn upsert_send(
        &mut self,
        channel_id: &str,
        send: AuxSendSlot,
    ) -> Result<(), AuxSendSpillError> {
        if !self.buses.contains_key(&send.bus_id) {
            return Err(AuxSendSpillError::UnknownBusId(send.bus_id));
        }
        validate_send_db(send.level_db)?;
        validate_pan(send.pan)?;
        let channel = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| AuxSendSpillError::UnknownChannelId(String::from(channel_id)))?;
        let is_new = !channel.sends.contains_key(&send.bus_id);
        if is_new && channel.sends.len() >= self.config.max_sends_per_channel {
            return Err(AuxSendSpillError::CapacityExceeded {
                kind: String::from("单通道发送"),
                limit: self.config.max_sends_per_channel,
            });
        }
        channel.sends.insert(send.bus_id.clone(), send);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_channel_fader_and_meter(
        &mut self,
        channel_id: &str,
        fader_db: f64,
        meter: PostFaderMeterFrame,
    ) -> Result<(), AuxSendSpillError> {
        validate_fader_db(fader_db)?;
        validate_meter_frame(&meter)?;
        let channel = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| AuxSendSpillError::UnknownChannelId(String::from(channel_id)))?;
        channel.fader_db = fader_db;
        channel.meter = meter;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_channel_mute(
        &mut self,
        channel_id: &str,
        muted: bool,
    ) -> Result<(), AuxSendSpillError> {
        let channel = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| AuxSendSpillError::UnknownChannelId(String::from(channel_id)))?;
        channel.muted = muted;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_bus_return_state(
        &mut self,
        bus_id: &str,
        return_fader_db: f64,
        muted: bool,
        soloed: bool,
    ) -> Result<(), AuxSendSpillError> {
        validate_fader_db(return_fader_db)?;
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| AuxSendSpillError::UnknownBusId(String::from(bus_id)))?;
        bus.return_fader_db = return_fader_db;
        bus.return_muted = muted;
        bus.return_soloed = soloed;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_sort_order(&mut self, sort_order: SpillSortOrder) {
        self.sort_order = sort_order;
        self.revision = self.revision.saturating_add(1);
    }

    pub fn set_visibility_filter(&mut self, visibility_filter: SpillVisibilityFilter) {
        self.visibility_filter = visibility_filter;
        self.revision = self.revision.saturating_add(1);
    }

    pub fn open_spill(
        &mut self,
        bus_id: &str,
        linkage_mode: SpillLinkageMode,
    ) -> Result<AuxSpillSnapshot, AuxSendSpillError> {
        if !self.buses.contains_key(bus_id) {
            return Err(AuxSendSpillError::UnknownBusId(String::from(bus_id)));
        }
        self.active_bus_id = Some(String::from(bus_id));
        self.linkage_mode = linkage_mode;
        self.revision = self.revision.saturating_add(1);
        self.build_snapshot()
    }

    pub fn close_spill(&mut self) -> Result<(), AuxSendSpillError> {
        if self.active_bus_id.is_none() {
            return Err(AuxSendSpillError::SpillNotOpen);
        }
        self.active_bus_id = None;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn sync_follow_bus(
        &mut self,
        selected_bus_id: Option<&str>,
        soloed_bus_ids: &[String],
    ) -> Result<Option<AuxSpillSnapshot>, AuxSendSpillError> {
        let target = match self.linkage_mode {
            SpillLinkageMode::Manual => self.active_bus_id.clone(),
            SpillLinkageMode::FollowSelectedBus => {
                if let Some(bus_id) = selected_bus_id {
                    if !self.buses.contains_key(bus_id) {
                        return Err(AuxSendSpillError::UnknownBusId(String::from(bus_id)));
                    }
                    Some(String::from(bus_id))
                } else {
                    None
                }
            }
            SpillLinkageMode::FollowSoloedBus => {
                let mut picked = None;
                for bus_id in soloed_bus_ids {
                    if !self.buses.contains_key(bus_id) {
                        return Err(AuxSendSpillError::UnknownBusId(bus_id.clone()));
                    }
                    picked = Some(bus_id.clone());
                    break;
                }
                picked
            }
        };

        if target != self.active_bus_id {
            self.active_bus_id = target;
            self.revision = self.revision.saturating_add(1);
        }

        if self.active_bus_id.is_some() {
            Ok(Some(self.build_snapshot()?))
        } else {
            Ok(None)
        }
    }

    pub fn build_snapshot(&self) -> Result<AuxSpillSnapshot, AuxSendSpillError> {
        let bus_id = self
            .active_bus_id
            .as_deref()
            .ok_or(AuxSendSpillError::SpillNotOpen)?;
        let bus = self
            .buses
            .get(bus_id)
            .ok_or_else(|| AuxSendSpillError::UnknownBusId(String::from(bus_id)))?;

        let any_channel_soloed = self.channels.values().any(|ch| ch.soloed);
        let mut entries = Vec::new();
        let mut diagnostic_notes = Vec::new();

        for ch in self.channels.values() {
            let Some(send) = ch.sends.get(bus_id) else {
                continue;
            };
            let effective_send_peak_db =
                compute_effective_send_db(ch, send, self.config.noise_floor_db);
            let effective_bus_contribution_db = if bus.return_muted {
                self.config.noise_floor_db
            } else {
                clamp_db(
                    effective_send_peak_db + bus.return_fader_db,
                    self.config.noise_floor_db,
                )
            };
            let meter_ref_db = match self.config.ballistics {
                MeterBallisticsMode::Peak => ch.meter.post_fader_peak_db,
                MeterBallisticsMode::Rms => ch.meter.post_fader_rms_db,
                MeterBallisticsMode::PeakAndRms => {
                    ch.meter.post_fader_peak_db.max(ch.meter.post_fader_rms_db)
                }
            };
            let meter_clip_state = if ch.meter.clipped {
                MeterClipState::Over
            } else {
                classify_clip_state(meter_ref_db, &self.config)
            };
            let solo_blocks = any_channel_soloed && !ch.soloed && !send.tap_point.follows_fader();
            let audible = !send.muted
                && !bus.return_muted
                && !solo_blocks
                && (!ch.muted || !send.tap_point.follows_fader())
                && effective_bus_contribution_db >= self.config.audible_threshold_db;

            let keep = match self.visibility_filter {
                SpillVisibilityFilter::AllActiveSends => true,
                SpillVisibilityFilter::UnmutedOnly => !send.muted && !ch.muted,
                SpillVisibilityFilter::AudibleAboveThreshold => audible,
                SpillVisibilityFilter::PostFaderOnly => send.tap_point.follows_fader(),
            };

            if keep {
                entries.push(SpillChannelEntry {
                    channel_id: ch.channel_id.clone(),
                    display_name: ch.display_name.clone(),
                    channel_index: ch.channel_index,
                    bus_id: String::from(bus_id),
                    tap_point: send.tap_point,
                    send_level_db: send.level_db,
                    effective_send_peak_db,
                    channel_post_fader_peak_db: ch.meter.post_fader_peak_db,
                    channel_post_fader_rms_db: ch.meter.post_fader_rms_db,
                    effective_bus_contribution_db,
                    meter_clip_state,
                    channel_muted: ch.muted,
                    send_muted: send.muted,
                    audible,
                });
            }
        }

        sort_entries(&mut entries, self.sort_order);

        let mut audible_count = 0usize;
        let mut post_fader_count = 0usize;
        let mut pre_fader_count = 0usize;
        let mut clip_count = 0usize;
        let mut caution_count = 0usize;
        let mut linear_sum = 0.0f64;
        let mut peak_contributor_id: Option<String> = None;
        let mut max_contribution = self.config.noise_floor_db;

        for entry in &entries {
            if entry.tap_point.follows_fader() {
                post_fader_count += 1;
            } else {
                pre_fader_count += 1;
            }
            if entry.meter_clip_state == MeterClipState::Over {
                clip_count += 1;
            } else if entry.meter_clip_state == MeterClipState::Caution {
                caution_count += 1;
            }
            if entry.audible {
                audible_count += 1;
                linear_sum += db_to_linear(entry.effective_bus_contribution_db);
                if peak_contributor_id.is_none()
                    || entry.effective_bus_contribution_db > max_contribution
                {
                    max_contribution = entry.effective_bus_contribution_db;
                    peak_contributor_id = Some(entry.channel_id.clone());
                }
            }
        }

        let summed_contribution_db = if linear_sum > 0.0 {
            linear_to_db(linear_sum, self.config.noise_floor_db)
        } else {
            self.config.noise_floor_db
        };
        let bus_headroom_db = self.config.clip_threshold_db - summed_contribution_db;

        if bus.return_muted {
            diagnostic_notes.push(String::from("辅助返回已静音，总贡献已归零至底噪"));
        }
        if clip_count > 0 {
            diagnostic_notes.push(format!("检测到 {} 个推后电平削波通道", clip_count));
        }
        if bus_headroom_db < 0.0 {
            diagnostic_notes.push(format!("辅助总线叠加余量不足：{:.2} dB", bus_headroom_db));
        }

        let collapsed = self.config.auto_collapse_when_empty && entries.is_empty();
        if collapsed {
            diagnostic_notes.push(String::from("无匹配发送通道，已自动折叠展开视图"));
        }

        let summary = AuxSpillSummary {
            bus_id: String::from(bus_id),
            entry_count: entries.len(),
            audible_count,
            post_fader_count,
            pre_fader_count,
            clip_count,
            caution_count,
            summed_contribution_db,
            bus_headroom_db,
            peak_contributor_id,
        };

        Ok(AuxSpillSnapshot {
            revision: self.revision,
            bus_id: String::from(bus_id),
            linkage_mode: self.linkage_mode,
            sort_order: self.sort_order,
            visibility_filter: self.visibility_filter,
            entries,
            summary,
            collapsed,
            diagnostic_notes,
        })
    }
}

pub fn diff_snapshots(
    prev: &AuxSpillSnapshot,
    next: &AuxSpillSnapshot,
) -> Result<MeterLinkageDiff, AuxSendSpillError> {
    if prev.bus_id != next.bus_id {
        return Err(AuxSendSpillError::MismatchedBusComparison {
            prev_bus: prev.bus_id.clone(),
            next_bus: next.bus_id.clone(),
        });
    }
    if next.revision < prev.revision {
        return Err(AuxSendSpillError::InvalidRevisionOrder {
            min_revision: prev.revision,
            got: next.revision,
        });
    }

    let mut prev_map: BTreeMap<&str, &SpillChannelEntry> = BTreeMap::new();
    let mut next_map: BTreeMap<&str, &SpillChannelEntry> = BTreeMap::new();
    for entry in &prev.entries {
        prev_map.insert(entry.channel_id.as_str(), entry);
    }
    for entry in &next.entries {
        next_map.insert(entry.channel_id.as_str(), entry);
    }

    let mut added_channels = BTreeSet::new();
    let mut removed_channels = BTreeSet::new();
    let mut clip_state_changed = BTreeMap::new();
    let mut peak_delta_db = BTreeMap::new();

    for id in next_map.keys() {
        if !prev_map.contains_key(id) {
            added_channels.insert(String::from(*id));
        }
    }
    for id in prev_map.keys() {
        if !next_map.contains_key(id) {
            removed_channels.insert(String::from(*id));
        }
    }
    for (id, next_entry) in &next_map {
        if let Some(prev_entry) = prev_map.get(id) {
            if prev_entry.meter_clip_state != next_entry.meter_clip_state {
                clip_state_changed.insert(
                    String::from(*id),
                    (prev_entry.meter_clip_state, next_entry.meter_clip_state),
                );
            }
            let delta =
                next_entry.channel_post_fader_peak_db - prev_entry.channel_post_fader_peak_db;
            if delta.abs() > 1.0e-6 {
                peak_delta_db.insert(String::from(*id), delta);
            }
        }
    }

    let summary_headroom_delta_db = next.summary.bus_headroom_db - prev.summary.bus_headroom_db;

    Ok(MeterLinkageDiff {
        added_channels,
        removed_channels,
        clip_state_changed,
        peak_delta_db,
        summary_headroom_delta_db,
    })
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_ALLOWED_DB {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64, floor_db: f64) -> f64 {
    if !linear.is_finite() || linear <= EPSILON_LINEAR {
        return floor_db;
    }
    (20.0 * linear.log10()).max(floor_db)
}

pub fn classify_clip_state(peak_db: f64, config: &MeterLinkageConfig) -> MeterClipState {
    if peak_db >= config.clip_threshold_db {
        MeterClipState::Over
    } else if peak_db >= config.caution_threshold_db {
        MeterClipState::Caution
    } else {
        MeterClipState::Nominal
    }
}

pub fn compute_effective_send_db(
    channel: &ChannelStripState,
    send: &AuxSendSlot,
    floor_db: f64,
) -> f64 {
    if send.muted {
        return floor_db;
    }
    let base_db = if send.tap_point.follows_fader() {
        if channel.muted {
            return floor_db;
        }
        channel.meter.post_fader_peak_db
    } else {
        channel.meter.pre_fader_peak_db
    };
    let pan_bias_db = if send.tap_point.follows_pan() {
        let combined = (channel.pan + send.pan).clamp(-1.0, 1.0);
        -1.5 * combined.abs()
    } else {
        0.0
    };
    clamp_db(base_db + send.level_db + pan_bias_db, floor_db)
}

fn sort_entries(entries: &mut [SpillChannelEntry], sort_order: SpillSortOrder) {
    match sort_order {
        SpillSortOrder::ChannelIndex => {
            entries.sort_by(|a, b| {
                a.channel_index
                    .cmp(&b.channel_index)
                    .then_with(|| a.channel_id.cmp(&b.channel_id))
            });
        }
        SpillSortOrder::SendLevelDesc => {
            entries.sort_by(|a, b| {
                b.send_level_db
                    .total_cmp(&a.send_level_db)
                    .then_with(|| a.channel_index.cmp(&b.channel_index))
            });
        }
        SpillSortOrder::PostFaderPeakDesc => {
            entries.sort_by(|a, b| {
                b.channel_post_fader_peak_db
                    .total_cmp(&a.channel_post_fader_peak_db)
                    .then_with(|| a.channel_index.cmp(&b.channel_index))
            });
        }
        SpillSortOrder::BusContributionDesc => {
            entries.sort_by(|a, b| {
                b.effective_bus_contribution_db
                    .total_cmp(&a.effective_bus_contribution_db)
                    .then_with(|| a.channel_index.cmp(&b.channel_index))
            });
        }
    }
}

fn is_valid_db(value_db: f64) -> bool {
    value_db.is_finite() && (MIN_ALLOWED_DB..=MAX_ALLOWED_DB).contains(&value_db)
}

fn clamp_db(value_db: f64, floor_db: f64) -> f64 {
    if !value_db.is_finite() {
        floor_db
    } else {
        value_db.clamp(floor_db, MAX_ALLOWED_DB)
    }
}

fn validate_fader_db(value_db: f64) -> Result<(), AuxSendSpillError> {
    if is_valid_db(value_db) {
        Ok(())
    } else {
        Err(AuxSendSpillError::InvalidFaderDb { value_db })
    }
}

fn validate_send_db(value_db: f64) -> Result<(), AuxSendSpillError> {
    if is_valid_db(value_db) {
        Ok(())
    } else {
        Err(AuxSendSpillError::InvalidSendDb { value_db })
    }
}

fn validate_pan(value: f64) -> Result<(), AuxSendSpillError> {
    if value.is_finite() && (-1.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(AuxSendSpillError::InvalidPan { value })
    }
}

fn validate_stereo_width(value: f64) -> Result<(), AuxSendSpillError> {
    if value.is_finite() && (0.0..=2.0).contains(&value) {
        Ok(())
    } else {
        Err(AuxSendSpillError::InvalidStereoWidth { value })
    }
}

fn validate_meter_frame(frame: &PostFaderMeterFrame) -> Result<(), AuxSendSpillError> {
    if !is_valid_db(frame.pre_fader_peak_db) {
        return Err(AuxSendSpillError::InvalidMeterDb {
            value_db: frame.pre_fader_peak_db,
        });
    }
    if !is_valid_db(frame.post_fader_peak_db) {
        return Err(AuxSendSpillError::InvalidMeterDb {
            value_db: frame.post_fader_peak_db,
        });
    }
    if !is_valid_db(frame.post_fader_rms_db) {
        return Err(AuxSendSpillError::InvalidMeterDb {
            value_db: frame.post_fader_rms_db,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
