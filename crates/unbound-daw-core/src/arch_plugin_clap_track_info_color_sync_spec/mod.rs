use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FLAG_HAS_TRACK_NAME: u64 = 1 << 0;
const FLAG_HAS_TRACK_COLOR: u64 = 1 << 1;
const FLAG_HAS_AUDIO_CHANNEL: u64 = 1 << 2;
const FLAG_IS_FOR_RETURN_TRACK: u64 = 1 << 3;
const FLAG_IS_FOR_BUS: u64 = 1 << 4;
const FLAG_IS_FOR_MASTER: u64 = 1 << 5;
const FLAG_KNOWN_MASK: u64 = FLAG_HAS_TRACK_NAME
    | FLAG_HAS_TRACK_COLOR
    | FLAG_HAS_AUDIO_CHANNEL
    | FLAG_IS_FOR_RETURN_TRACK
    | FLAG_IS_FOR_BUS
    | FLAG_IS_FOR_MASTER;

const MAX_TRACK_NAME_BYTES: usize = 256;
const MAX_CHANNEL_COUNT: u32 = 64;
const MAX_CHANNEL_NAME_BYTES: usize = 64;
const DEFAULT_MAX_TRACKS: usize = 4096;
const DEFAULT_MAX_QUEUE_PER_PLUGIN: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct TrackInfoFlags {
    bits: u64,
}

impl TrackInfoFlags {
    pub fn empty() -> Self {
        Self { bits: 0 }
    }

    pub fn from_bits(bits: u64) -> Result<Self, TrackInfoSyncError> {
        if bits & !FLAG_KNOWN_MASK != 0 {
            return Err(TrackInfoSyncError::UnknownFlagBits {
                bits: bits & !FLAG_KNOWN_MASK,
            });
        }
        let flags = Self { bits };
        flags.validate_role_exclusivity()?;
        Ok(flags)
    }

    pub fn bits(self) -> u64 {
        self.bits
    }

    pub fn with_track_name(self) -> Self {
        Self {
            bits: self.bits | FLAG_HAS_TRACK_NAME,
        }
    }

    pub fn with_track_color(self) -> Self {
        Self {
            bits: self.bits | FLAG_HAS_TRACK_COLOR,
        }
    }

    pub fn with_audio_channel(self) -> Self {
        Self {
            bits: self.bits | FLAG_HAS_AUDIO_CHANNEL,
        }
    }

    pub fn with_return_track(self) -> Self {
        Self {
            bits: self.bits | FLAG_IS_FOR_RETURN_TRACK,
        }
    }

    pub fn with_bus(self) -> Self {
        Self {
            bits: self.bits | FLAG_IS_FOR_BUS,
        }
    }

    pub fn with_master(self) -> Self {
        Self {
            bits: self.bits | FLAG_IS_FOR_MASTER,
        }
    }

    pub fn has_track_name(self) -> bool {
        self.bits & FLAG_HAS_TRACK_NAME != 0
    }

    pub fn has_track_color(self) -> bool {
        self.bits & FLAG_HAS_TRACK_COLOR != 0
    }

    pub fn has_audio_channel(self) -> bool {
        self.bits & FLAG_HAS_AUDIO_CHANNEL != 0
    }

    pub fn is_for_return_track(self) -> bool {
        self.bits & FLAG_IS_FOR_RETURN_TRACK != 0
    }

    pub fn is_for_bus(self) -> bool {
        self.bits & FLAG_IS_FOR_BUS != 0
    }

    pub fn is_for_master(self) -> bool {
        self.bits & FLAG_IS_FOR_MASTER != 0
    }

    pub fn role_mask(self) -> u64 {
        self.bits & (FLAG_IS_FOR_RETURN_TRACK | FLAG_IS_FOR_BUS | FLAG_IS_FOR_MASTER)
    }

    pub fn validate_role_exclusivity(self) -> Result<(), TrackInfoSyncError> {
        let role_count = u32::from(self.is_for_return_track())
            + u32::from(self.is_for_bus())
            + u32::from(self.is_for_master());
        if self.is_for_master() && (self.is_for_return_track() || self.is_for_bus()) {
            return Err(TrackInfoSyncError::ConflictingTrackRoleFlags { bits: self.bits });
        }
        if role_count > 1 && self.is_for_return_track() && self.is_for_bus() {
            return Err(TrackInfoSyncError::ConflictingTrackRoleFlags { bits: self.bits });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackColorRgba {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

impl TrackColorRgba {
    pub fn new(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    pub fn from_argb_u32(packed: u32) -> Self {
        Self {
            alpha: ((packed >> 24) & 0xFF) as u8,
            red: ((packed >> 16) & 0xFF) as u8,
            green: ((packed >> 8) & 0xFF) as u8,
            blue: (packed & 0xFF) as u8,
        }
    }

    pub fn to_argb_u32(self) -> u32 {
        (u32::from(self.alpha) << 24)
            | (u32::from(self.red) << 16)
            | (u32::from(self.green) << 8)
            | u32::from(self.blue)
    }

    pub fn to_hex_argb(self) -> String {
        format!(
            "#{:02X}{:02X}{:02X}{:02X}",
            self.alpha, self.red, self.green, self.blue
        )
    }

    pub fn from_hex_argb(raw: &str) -> Result<Self, TrackInfoSyncError> {
        let stripped = raw.strip_prefix('#').unwrap_or(raw);
        if stripped.len() != 8 || !stripped.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(TrackInfoSyncError::InvalidHexColor {
                value: raw.to_string(),
            });
        }
        let parsed =
            u32::from_str_radix(stripped, 16).map_err(|_| TrackInfoSyncError::InvalidHexColor {
                value: raw.to_string(),
            })?;
        Ok(Self::from_argb_u32(parsed))
    }

    pub fn relative_luminance_milli(self) -> u32 {
        (2126 * u32::from(self.red) + 7152 * u32::from(self.green) + 722 * u32::from(self.blue))
            / 2550
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelPortType {
    Mono,
    Stereo,
    Surround51,
    Surround71,
    Ambisonics,
    Custom(String),
}

impl ChannelPortType {
    pub fn expected_channel_count(&self) -> Option<u32> {
        match self {
            Self::Mono => Some(1),
            Self::Stereo => Some(2),
            Self::Surround51 => Some(6),
            Self::Surround71 => Some(8),
            Self::Ambisonics | Self::Custom(_) => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackChannelTopology {
    pub audio_channel_count: u32,
    pub audio_port_type: ChannelPortType,
    pub has_sidechain: bool,
    pub aux_send_count: u32,
    pub channel_names: Vec<String>,
}

impl TrackChannelTopology {
    pub fn validate(&self) -> Result<(), TrackInfoSyncError> {
        if self.audio_channel_count == 0 || self.audio_channel_count > MAX_CHANNEL_COUNT {
            return Err(TrackInfoSyncError::InvalidChannelCount {
                count: self.audio_channel_count,
                max: MAX_CHANNEL_COUNT,
            });
        }
        if let Some(expected) = self.audio_port_type.expected_channel_count() {
            if self.audio_channel_count != expected {
                return Err(TrackInfoSyncError::ChannelCountMismatch {
                    expected,
                    actual: self.audio_channel_count,
                });
            }
        }
        if let ChannelPortType::Custom(label) = &self.audio_port_type {
            if label.trim().is_empty() || label.len() > MAX_CHANNEL_NAME_BYTES {
                return Err(TrackInfoSyncError::InvalidChannelName {
                    name: label.clone(),
                });
            }
        }
        if !self.channel_names.is_empty()
            && self.channel_names.len() != self.audio_channel_count as usize
        {
            return Err(TrackInfoSyncError::ChannelNameCountMismatch {
                expected: self.audio_channel_count as usize,
                actual: self.channel_names.len(),
            });
        }
        for name in &self.channel_names {
            if name.trim().is_empty()
                || name.len() > MAX_CHANNEL_NAME_BYTES
                || name.chars().any(char::is_control)
            {
                return Err(TrackInfoSyncError::InvalidChannelName { name: name.clone() });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackInfoSnapshot {
    pub track_id: u64,
    pub flags: TrackInfoFlags,
    pub name: Option<String>,
    pub color: Option<TrackColorRgba>,
    pub topology: Option<TrackChannelTopology>,
    pub revision: u64,
    pub is_selected: bool,
    pub is_muted: bool,
    pub is_soloed: bool,
}

impl TrackInfoSnapshot {
    pub fn validate(&self) -> Result<(), TrackInfoSyncError> {
        self.flags.validate_role_exclusivity()?;
        if self.flags.has_track_name() != self.name.is_some() {
            return Err(TrackInfoSyncError::FlagPayloadMismatch {
                field: "音轨名称"
            });
        }
        if let Some(name) = &self.name {
            if name.trim().is_empty() {
                return Err(TrackInfoSyncError::EmptyTrackName);
            }
            if name.len() > MAX_TRACK_NAME_BYTES {
                return Err(TrackInfoSyncError::TrackNameTooLong {
                    length: name.len(),
                    max: MAX_TRACK_NAME_BYTES,
                });
            }
            if name.chars().any(char::is_control) {
                return Err(TrackInfoSyncError::InvalidTrackNameCharacter);
            }
        }
        if self.flags.has_track_color() != self.color.is_some() {
            return Err(TrackInfoSyncError::FlagPayloadMismatch {
                field: "音轨主题色",
            });
        }
        if self.flags.has_audio_channel() != self.topology.is_some() {
            return Err(TrackInfoSyncError::FlagPayloadMismatch {
                field: "通道拓扑"
            });
        }
        if let Some(topology) = &self.topology {
            topology.validate()?;
        }
        Ok(())
    }

    pub fn diff_mask(&self, next: &Self) -> TrackInfoChangeMask {
        TrackInfoChangeMask {
            name_changed: self.name != next.name,
            color_changed: self.color != next.color,
            topology_changed: self.topology != next.topology,
            role_changed: self.flags.role_mask() != next.flags.role_mask(),
            selection_changed: self.is_selected != next.is_selected,
            mute_solo_changed: self.is_muted != next.is_muted || self.is_soloed != next.is_soloed,
            removed: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct TrackInfoChangeMask {
    pub name_changed: bool,
    pub color_changed: bool,
    pub topology_changed: bool,
    pub role_changed: bool,
    pub selection_changed: bool,
    pub mute_solo_changed: bool,
    pub removed: bool,
}

impl TrackInfoChangeMask {
    pub fn full_snapshot() -> Self {
        Self {
            name_changed: true,
            color_changed: true,
            topology_changed: true,
            role_changed: true,
            selection_changed: true,
            mute_solo_changed: true,
            removed: false,
        }
    }

    pub fn removal() -> Self {
        Self {
            removed: true,
            ..Self::default()
        }
    }

    pub fn is_empty(self) -> bool {
        !self.name_changed
            && !self.color_changed
            && !self.topology_changed
            && !self.role_changed
            && !self.selection_changed
            && !self.mute_solo_changed
            && !self.removed
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            name_changed: self.name_changed || other.name_changed,
            color_changed: self.color_changed || other.color_changed,
            topology_changed: self.topology_changed || other.topology_changed,
            role_changed: self.role_changed || other.role_changed,
            selection_changed: self.selection_changed || other.selection_changed,
            mute_solo_changed: self.mute_solo_changed || other.mute_solo_changed,
            removed: self.removed || other.removed,
        }
    }

    pub fn intersects(self, filter: Self) -> bool {
        (self.name_changed && filter.name_changed)
            || (self.color_changed && filter.color_changed)
            || (self.topology_changed && filter.topology_changed)
            || (self.role_changed && filter.role_changed)
            || (self.selection_changed && filter.selection_changed)
            || (self.mute_solo_changed && filter.mute_solo_changed)
            || (self.removed && filter.removed)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackInfoChangeEvent {
    pub track_id: u64,
    pub previous_revision: Option<u64>,
    pub new_revision: u64,
    pub change_mask: TrackInfoChangeMask,
    pub snapshot: Option<TrackInfoSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginSubscription {
    pub plugin_id: String,
    pub track_id: u64,
    pub interest_mask: TrackInfoChangeMask,
    pub coalesce_pending: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackRoleFilter {
    Standard,
    ReturnTrack,
    Bus,
    Master,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrackInfoSyncError {
    EmptyTrackName,
    TrackNameTooLong {
        length: usize,
        max: usize,
    },
    InvalidTrackNameCharacter,
    FlagPayloadMismatch {
        field: &'static str,
    },
    ConflictingTrackRoleFlags {
        bits: u64,
    },
    UnknownFlagBits {
        bits: u64,
    },
    InvalidChannelCount {
        count: u32,
        max: u32,
    },
    ChannelCountMismatch {
        expected: u32,
        actual: u32,
    },
    ChannelNameCountMismatch {
        expected: usize,
        actual: usize,
    },
    InvalidChannelName {
        name: String,
    },
    RevisionRegression {
        track_id: u64,
        current: u64,
        incoming: u64,
    },
    TrackNotFound {
        track_id: u64,
    },
    DuplicateTrackId {
        track_id: u64,
    },
    CapacityExceeded {
        limit: usize,
    },
    InvalidHexColor {
        value: String,
    },
    InvalidPluginId,
    NotificationQueueFull {
        plugin_id: String,
        limit: usize,
    },
    PluginNotSubscribed {
        plugin_id: String,
    },
}

impl fmt::Display for TrackInfoSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackName => write!(f, "音轨名称不能为空"),
            Self::TrackNameTooLong { length, max } => {
                write!(f, "音轨名称长度 {length} 字节超过上限 {max} 字节")
            }
            Self::InvalidTrackNameCharacter => write!(f, "音轨名称包含非法控制字符"),
            Self::FlagPayloadMismatch { field } => {
                write!(f, "标志位与{field}载荷不一致")
            }
            Self::ConflictingTrackRoleFlags { bits } => {
                write!(f, "音轨角色标志位存在互斥冲突（位掩码 0x{bits:X}）")
            }
            Self::UnknownFlagBits { bits } => {
                write!(f, "包含未定义的标志位（位掩码 0x{bits:X}）")
            }
            Self::InvalidChannelCount { count, max } => {
                write!(f, "音频通道数 {count} 非法，允许范围为 1 至 {max}")
            }
            Self::ChannelCountMismatch { expected, actual } => {
                write!(
                    f,
                    "通道拓扑数量与端口类型不匹配，期望 {expected}，实际 {actual}"
                )
            }
            Self::ChannelNameCountMismatch { expected, actual } => {
                write!(f, "通道名称列表长度不匹配，期望 {expected}，实际 {actual}")
            }
            Self::InvalidChannelName { name } => {
                write!(f, "通道名称或自定义端口类型非法：{name}")
            }
            Self::RevisionRegression {
                track_id,
                current,
                incoming,
            } => {
                write!(
                    f,
                    "音轨 {track_id} 修订号回退，当前为 {current}，收到 {incoming}"
                )
            }
            Self::TrackNotFound { track_id } => write!(f, "未找到音轨 {track_id}"),
            Self::DuplicateTrackId { track_id } => write!(f, "音轨编号 {track_id} 已存在"),
            Self::CapacityExceeded { limit } => write!(f, "音轨注册表已达上限 {limit}"),
            Self::InvalidHexColor { value } => {
                write!(f, "十六进制主题色格式非法：{value}")
            }
            Self::InvalidPluginId => write!(f, "插件标识不能为空或包含控制字符"),
            Self::NotificationQueueFull { plugin_id, limit } => {
                write!(f, "插件 {plugin_id} 通知队列已满（上限 {limit}）")
            }
            Self::PluginNotSubscribed { plugin_id } => {
                write!(f, "插件 {plugin_id} 未订阅音轨信息")
            }
        }
    }
}

impl std::error::Error for TrackInfoSyncError {}

#[derive(Clone, Debug)]
pub struct TrackInfoHostRegistry {
    tracks: BTreeMap<u64, TrackInfoSnapshot>,
    subscriptions: BTreeMap<String, PluginSubscription>,
    track_subscribers: BTreeMap<u64, BTreeSet<String>>,
    pending_events: BTreeMap<String, Vec<TrackInfoChangeEvent>>,
    max_tracks: usize,
    max_queue_per_plugin: usize,
}

impl Default for TrackInfoHostRegistry {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_TRACKS, DEFAULT_MAX_QUEUE_PER_PLUGIN)
    }
}

impl TrackInfoHostRegistry {
    pub fn new(max_tracks: usize, max_queue_per_plugin: usize) -> Self {
        Self {
            tracks: BTreeMap::new(),
            subscriptions: BTreeMap::new(),
            track_subscribers: BTreeMap::new(),
            pending_events: BTreeMap::new(),
            max_tracks: max_tracks.max(1),
            max_queue_per_plugin: max_queue_per_plugin.max(1),
        }
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn subscription_count(&self) -> usize {
        self.subscriptions.len()
    }

    pub fn get_track(&self, track_id: u64) -> Option<&TrackInfoSnapshot> {
        self.tracks.get(&track_id)
    }

    pub fn register_track(
        &mut self,
        snapshot: TrackInfoSnapshot,
    ) -> Result<(), TrackInfoSyncError> {
        snapshot.validate()?;
        if self.tracks.contains_key(&snapshot.track_id) {
            return Err(TrackInfoSyncError::DuplicateTrackId {
                track_id: snapshot.track_id,
            });
        }
        if self.tracks.len() >= self.max_tracks {
            return Err(TrackInfoSyncError::CapacityExceeded {
                limit: self.max_tracks,
            });
        }
        let track_id = snapshot.track_id;
        self.tracks.insert(track_id, snapshot);
        Ok(())
    }

    pub fn subscribe_plugin(
        &mut self,
        subscription: PluginSubscription,
        send_initial_snapshot: bool,
    ) -> Result<(), TrackInfoSyncError> {
        if subscription.plugin_id.trim().is_empty()
            || subscription.plugin_id.chars().any(char::is_control)
        {
            return Err(TrackInfoSyncError::InvalidPluginId);
        }
        let snapshot = self.tracks.get(&subscription.track_id).cloned().ok_or(
            TrackInfoSyncError::TrackNotFound {
                track_id: subscription.track_id,
            },
        )?;
        if let Some(old_sub) = self.subscriptions.remove(&subscription.plugin_id) {
            if let Some(set) = self.track_subscribers.get_mut(&old_sub.track_id) {
                set.remove(&old_sub.plugin_id);
                if set.is_empty() {
                    self.track_subscribers.remove(&old_sub.track_id);
                }
            }
        }
        let plugin_id = subscription.plugin_id.clone();
        let track_id = subscription.track_id;
        self.track_subscribers
            .entry(track_id)
            .or_default()
            .insert(plugin_id.clone());
        self.subscriptions.insert(plugin_id.clone(), subscription);
        if send_initial_snapshot {
            let event = TrackInfoChangeEvent {
                track_id,
                previous_revision: None,
                new_revision: snapshot.revision,
                change_mask: TrackInfoChangeMask::full_snapshot(),
                snapshot: Some(snapshot),
            };
            self.enqueue_for_plugin(&plugin_id, event, true)?;
        }
        Ok(())
    }

    pub fn unsubscribe_plugin(&mut self, plugin_id: &str) -> Result<(), TrackInfoSyncError> {
        let removed = self.subscriptions.remove(plugin_id).ok_or_else(|| {
            TrackInfoSyncError::PluginNotSubscribed {
                plugin_id: plugin_id.to_string(),
            }
        })?;
        if let Some(set) = self.track_subscribers.get_mut(&removed.track_id) {
            set.remove(plugin_id);
            if set.is_empty() {
                self.track_subscribers.remove(&removed.track_id);
            }
        }
        self.pending_events.remove(plugin_id);
        Ok(())
    }

    pub fn update_track(
        &mut self,
        incoming: TrackInfoSnapshot,
    ) -> Result<TrackInfoChangeMask, TrackInfoSyncError> {
        incoming.validate()?;
        let track_id = incoming.track_id;
        let current = self
            .tracks
            .get(&track_id)
            .ok_or(TrackInfoSyncError::TrackNotFound { track_id })?;
        if incoming.revision < current.revision {
            return Err(TrackInfoSyncError::RevisionRegression {
                track_id,
                current: current.revision,
                incoming: incoming.revision,
            });
        }
        let mask = current.diff_mask(&incoming);
        let prev_rev = current.revision;
        let new_rev = incoming.revision;
        if mask.is_empty() && new_rev == prev_rev {
            return Ok(mask);
        }
        self.tracks.insert(track_id, incoming.clone());
        if !mask.is_empty() {
            let targets: Vec<String> = self
                .track_subscribers
                .get(&track_id)
                .map(|set| set.iter().cloned().collect())
                .unwrap_or_default();
            for plugin_id in targets {
                let (interest, coalesce) = match self.subscriptions.get(&plugin_id) {
                    Some(sub) => (sub.interest_mask, sub.coalesce_pending),
                    None => continue,
                };
                if !mask.intersects(interest) {
                    continue;
                }
                let event = TrackInfoChangeEvent {
                    track_id,
                    previous_revision: Some(prev_rev),
                    new_revision: new_rev,
                    change_mask: mask,
                    snapshot: Some(incoming.clone()),
                };
                self.enqueue_for_plugin(&plugin_id, event, coalesce)?;
            }
        }
        Ok(mask)
    }

    pub fn remove_track(&mut self, track_id: u64) -> Result<TrackInfoSnapshot, TrackInfoSyncError> {
        let removed = self
            .tracks
            .remove(&track_id)
            .ok_or(TrackInfoSyncError::TrackNotFound { track_id })?;
        let targets: Vec<String> = self
            .track_subscribers
            .remove(&track_id)
            .map(|set| set.into_iter().collect())
            .unwrap_or_default();
        for plugin_id in targets {
            let (interest, coalesce) = match self.subscriptions.get(&plugin_id) {
                Some(sub) => (sub.interest_mask, sub.coalesce_pending),
                None => continue,
            };
            let mask = TrackInfoChangeMask::removal();
            if mask.intersects(interest) {
                let event = TrackInfoChangeEvent {
                    track_id,
                    previous_revision: Some(removed.revision),
                    new_revision: removed.revision.saturating_add(1),
                    change_mask: mask,
                    snapshot: None,
                };
                self.enqueue_for_plugin(&plugin_id, event, coalesce)?;
            }
        }
        Ok(removed)
    }

    pub fn resync_plugin(&mut self, plugin_id: &str) -> Result<(), TrackInfoSyncError> {
        let sub = self.subscriptions.get(plugin_id).ok_or_else(|| {
            TrackInfoSyncError::PluginNotSubscribed {
                plugin_id: plugin_id.to_string(),
            }
        })?;
        let track_id = sub.track_id;
        let snapshot = self
            .tracks
            .get(&track_id)
            .cloned()
            .ok_or(TrackInfoSyncError::TrackNotFound { track_id })?;
        let event = TrackInfoChangeEvent {
            track_id,
            previous_revision: None,
            new_revision: snapshot.revision,
            change_mask: TrackInfoChangeMask::full_snapshot(),
            snapshot: Some(snapshot),
        };
        self.enqueue_for_plugin(plugin_id, event, true)
    }

    pub fn drain_notifications(&mut self, plugin_id: &str) -> Vec<TrackInfoChangeEvent> {
        self.pending_events.remove(plugin_id).unwrap_or_default()
    }

    pub fn pending_count(&self, plugin_id: &str) -> usize {
        self.pending_events.get(plugin_id).map_or(0, Vec::len)
    }

    pub fn clear_notifications(&mut self, plugin_id: &str) {
        self.pending_events.remove(plugin_id);
    }

    pub fn query_by_role(&self, role: TrackRoleFilter) -> Vec<&TrackInfoSnapshot> {
        self.tracks
            .values()
            .filter(|track| match role {
                TrackRoleFilter::Master => track.flags.is_for_master(),
                TrackRoleFilter::ReturnTrack => track.flags.is_for_return_track(),
                TrackRoleFilter::Bus => track.flags.is_for_bus(),
                TrackRoleFilter::Standard => {
                    !track.flags.is_for_master()
                        && !track.flags.is_for_return_track()
                        && !track.flags.is_for_bus()
                }
            })
            .collect()
    }

    pub fn list_plugin_subscriptions(&self) -> Vec<&PluginSubscription> {
        self.subscriptions.values().collect()
    }

    fn enqueue_for_plugin(
        &mut self,
        plugin_id: &str,
        event: TrackInfoChangeEvent,
        coalesce: bool,
    ) -> Result<(), TrackInfoSyncError> {
        let queue = self
            .pending_events
            .entry(plugin_id.to_string())
            .or_default();
        if coalesce {
            if let Some(existing) = queue
                .iter_mut()
                .find(|item| item.track_id == event.track_id)
            {
                existing.change_mask = existing.change_mask.union(event.change_mask);
                existing.new_revision = event.new_revision;
                existing.snapshot = event.snapshot;
                return Ok(());
            }
        }
        if queue.len() >= self.max_queue_per_plugin {
            return Err(TrackInfoSyncError::NotificationQueueFull {
                plugin_id: plugin_id.to_string(),
                limit: self.max_queue_per_plugin,
            });
        }
        queue.push(event);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
