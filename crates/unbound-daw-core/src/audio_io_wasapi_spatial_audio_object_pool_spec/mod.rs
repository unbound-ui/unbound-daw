use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpatialAudioFormat {
    WindowsSonicForHeadphones,
    DolbyAtmosForHeadphones,
    DolbyAtmosForHomeTheater,
    DtsHeadphoneX,
    DtsXForHomeTheater,
    StereoFallback,
}

impl SpatialAudioFormat {
    pub fn max_static_bed_channels(&self) -> u32 {
        match self {
            Self::WindowsSonicForHeadphones => 8,
            Self::DolbyAtmosForHeadphones => 12,
            Self::DolbyAtmosForHomeTheater => 12,
            Self::DtsHeadphoneX => 8,
            Self::DtsXForHomeTheater => 12,
            Self::StereoFallback => 2,
        }
    }

    pub fn default_dynamic_object_limit(&self) -> u32 {
        match self {
            Self::WindowsSonicForHeadphones => 128,
            Self::DolbyAtmosForHeadphones => 118,
            Self::DolbyAtmosForHomeTheater => 118,
            Self::DtsHeadphoneX => 64,
            Self::DtsXForHomeTheater => 118,
            Self::StereoFallback => 0,
        }
    }

    pub fn supports_height_bed(&self) -> bool {
        matches!(
            self,
            Self::DolbyAtmosForHeadphones
                | Self::DolbyAtmosForHomeTheater
                | Self::DtsXForHomeTheater
        )
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::WindowsSonicForHeadphones => "Windows Sonic 耳机版",
            Self::DolbyAtmosForHeadphones => "Dolby Atmos 耳机版",
            Self::DolbyAtmosForHomeTheater => "Dolby Atmos 家庭影院版",
            Self::DtsHeadphoneX => "DTS Headphone:X",
            Self::DtsXForHomeTheater => "DTS:X 家庭影院版",
            Self::StereoFallback => "立体声回退模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StaticBedChannel {
    FrontLeft,
    FrontRight,
    FrontCenter,
    LowFrequency,
    BackLeft,
    BackRight,
    SideLeft,
    SideRight,
    TopFrontLeft,
    TopFrontRight,
    TopBackLeft,
    TopBackRight,
}

impl StaticBedChannel {
    pub fn bit_mask(&self) -> u32 {
        match self {
            Self::FrontLeft => 0x0000_0002,
            Self::FrontRight => 0x0000_0004,
            Self::FrontCenter => 0x0000_0008,
            Self::LowFrequency => 0x0000_0010,
            Self::BackLeft => 0x0000_0020,
            Self::BackRight => 0x0000_0040,
            Self::SideLeft => 0x0000_0080,
            Self::SideRight => 0x0000_0100,
            Self::TopFrontLeft => 0x0000_0200,
            Self::TopFrontRight => 0x0000_0400,
            Self::TopBackLeft => 0x0000_0800,
            Self::TopBackRight => 0x0000_1000,
        }
    }

    pub fn is_height_channel(&self) -> bool {
        matches!(
            self,
            Self::TopFrontLeft | Self::TopFrontRight | Self::TopBackLeft | Self::TopBackRight
        )
    }

    pub fn all_channels() -> [Self; 12] {
        [
            Self::FrontLeft,
            Self::FrontRight,
            Self::FrontCenter,
            Self::LowFrequency,
            Self::BackLeft,
            Self::BackRight,
            Self::SideLeft,
            Self::SideRight,
            Self::TopFrontLeft,
            Self::TopFrontRight,
            Self::TopBackLeft,
            Self::TopBackRight,
        ]
    }

    pub fn known_mask() -> u32 {
        let mut mask = 0_u32;
        for channel in Self::all_channels() {
            mask |= channel.bit_mask();
        }
        mask
    }

    pub fn height_mask() -> u32 {
        Self::TopFrontLeft.bit_mask()
            | Self::TopFrontRight.bit_mask()
            | Self::TopBackLeft.bit_mask()
            | Self::TopBackRight.bit_mask()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaticBedLayout {
    Stereo,
    Quad,
    Surround51,
    Surround71,
    Surround714,
}

impl StaticBedLayout {
    pub fn bed_channels(&self) -> Vec<StaticBedChannel> {
        match self {
            Self::Stereo => vec![StaticBedChannel::FrontLeft, StaticBedChannel::FrontRight],
            Self::Quad => vec![
                StaticBedChannel::FrontLeft,
                StaticBedChannel::FrontRight,
                StaticBedChannel::BackLeft,
                StaticBedChannel::BackRight,
            ],
            Self::Surround51 => vec![
                StaticBedChannel::FrontLeft,
                StaticBedChannel::FrontRight,
                StaticBedChannel::FrontCenter,
                StaticBedChannel::LowFrequency,
                StaticBedChannel::BackLeft,
                StaticBedChannel::BackRight,
            ],
            Self::Surround71 => vec![
                StaticBedChannel::FrontLeft,
                StaticBedChannel::FrontRight,
                StaticBedChannel::FrontCenter,
                StaticBedChannel::LowFrequency,
                StaticBedChannel::BackLeft,
                StaticBedChannel::BackRight,
                StaticBedChannel::SideLeft,
                StaticBedChannel::SideRight,
            ],
            Self::Surround714 => vec![
                StaticBedChannel::FrontLeft,
                StaticBedChannel::FrontRight,
                StaticBedChannel::FrontCenter,
                StaticBedChannel::LowFrequency,
                StaticBedChannel::BackLeft,
                StaticBedChannel::BackRight,
                StaticBedChannel::SideLeft,
                StaticBedChannel::SideRight,
                StaticBedChannel::TopFrontLeft,
                StaticBedChannel::TopFrontRight,
                StaticBedChannel::TopBackLeft,
                StaticBedChannel::TopBackRight,
            ],
        }
    }

    pub fn bed_mask(&self) -> u32 {
        let mut mask = 0_u32;
        for channel in self.bed_channels() {
            mask |= channel.bit_mask();
        }
        mask
    }

    pub fn channel_count(&self) -> u32 {
        self.bed_mask().count_ones()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObjectPriority {
    Ambient,
    Low,
    Normal,
    High,
    Critical,
}

impl ObjectPriority {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Ambient => "环境",
            Self::Low => "低",
            Self::Normal => "普通",
            Self::High => "高",
            Self::Critical => "关键",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialPosition {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl SpatialPosition {
    pub fn origin() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicObjectSpec {
    pub object_id: u32,
    pub label: String,
    pub priority: ObjectPriority,
    pub position: SpatialPosition,
    pub gain: f32,
    pub active: bool,
}

impl DynamicObjectSpec {
    pub fn new(object_id: u32, label: String, priority: ObjectPriority) -> Self {
        Self {
            object_id,
            label,
            priority,
            position: SpatialPosition::origin(),
            gain: 1.0,
            active: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpatialPoolConfig {
    pub format: SpatialAudioFormat,
    pub static_bed_mask: u32,
    pub max_dynamic_objects: u32,
    pub reserved_critical_slots: u32,
    pub allow_priority_stealing: bool,
    pub sample_rate_hz: u32,
    pub max_frame_count: u32,
}

impl SpatialPoolConfig {
    pub fn from_layout(format: SpatialAudioFormat, layout: StaticBedLayout) -> Self {
        Self {
            format,
            static_bed_mask: layout.bed_mask(),
            max_dynamic_objects: format.default_dynamic_object_limit(),
            reserved_critical_slots: if format.default_dynamic_object_limit() >= 8 {
                4
            } else {
                0
            },
            allow_priority_stealing: true,
            sample_rate_hz: 48_000,
            max_frame_count: 480,
        }
    }

    pub fn validate(&self) -> Result<(), SpatialPoolError> {
        match self.sample_rate_hz {
            44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000 => {}
            other => return Err(SpatialPoolError::InvalidSampleRate(other)),
        }

        if !(32..=4096).contains(&self.max_frame_count) {
            return Err(SpatialPoolError::InvalidFrameCount(self.max_frame_count));
        }

        let unknown_bits = self.static_bed_mask & !StaticBedChannel::known_mask();
        if unknown_bits != 0 {
            return Err(SpatialPoolError::UnknownStaticBedBit(unknown_bits));
        }

        if (self.static_bed_mask & StaticBedChannel::height_mask()) != 0
            && !self.format.supports_height_bed()
        {
            return Err(SpatialPoolError::FormatDoesNotSupportHeightBed(self.format));
        }

        let bed_count = self.static_bed_mask.count_ones();
        let max_bed = self.format.max_static_bed_channels();
        if bed_count > max_bed {
            return Err(SpatialPoolError::BedChannelLimitExceeded {
                requested: bed_count,
                max_allowed: max_bed,
            });
        }

        let max_dyn_allowed = self.format.default_dynamic_object_limit();
        if self.max_dynamic_objects > max_dyn_allowed {
            return Err(SpatialPoolError::DynamicObjectLimitExceeded {
                requested: self.max_dynamic_objects,
                max_allowed: max_dyn_allowed,
            });
        }

        if self.reserved_critical_slots > self.max_dynamic_objects {
            return Err(SpatialPoolError::ReservedSlotsExceedLimit {
                reserved: self.reserved_critical_slots,
                max_dynamic: self.max_dynamic_objects,
            });
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpatialPoolError {
    InvalidSampleRate(u32),
    InvalidFrameCount(u32),
    UnknownStaticBedBit(u32),
    FormatDoesNotSupportHeightBed(SpatialAudioFormat),
    BedChannelLimitExceeded {
        requested: u32,
        max_allowed: u32,
    },
    DynamicObjectLimitExceeded {
        requested: u32,
        max_allowed: u32,
    },
    ReservedSlotsExceedLimit {
        reserved: u32,
        max_dynamic: u32,
    },
    InvalidLabel(u32),
    InvalidPosition(u32),
    InvalidGain(u32),
    DuplicateObjectId(u32),
    ObjectNotFound(u32),
    ReservedSlotProtected {
        requested_id: u32,
        priority: ObjectPriority,
    },
    PoolExhausted {
        requested_id: u32,
        active_count: u32,
        max_dynamic: u32,
    },
}

impl fmt::Display for SpatialPoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => write!(f, "不支持的空间音频采样率：{rate} Hz"),
            Self::InvalidFrameCount(frames) => {
                write!(f, "单次处理帧数超出允许范围（32..=4096）：{frames}")
            }
            Self::UnknownStaticBedBit(mask) => {
                write!(f, "静态床声道掩码包含未知位：0x{mask:08x}")
            }
            Self::FormatDoesNotSupportHeightBed(format) => {
                write!(f, "当前格式不支持顶置高度床声道：{}", format.display_name())
            }
            Self::BedChannelLimitExceeded {
                requested,
                max_allowed,
            } => write!(
                f,
                "静态床声道数超出格式上限：请求 {requested}，上限 {max_allowed}"
            ),
            Self::DynamicObjectLimitExceeded {
                requested,
                max_allowed,
            } => write!(
                f,
                "动态对象配额超出格式上限：请求 {requested}，上限 {max_allowed}"
            ),
            Self::ReservedSlotsExceedLimit {
                reserved,
                max_dynamic,
            } => write!(
                f,
                "关键对象预留槽位超出动态对象总数：预留 {reserved}，总数 {max_dynamic}"
            ),
            Self::InvalidLabel(object_id) => {
                write!(f, "动态对象 {object_id} 的标签为空或长度超过 64 字符")
            }
            Self::InvalidPosition(object_id) => {
                write!(f, "动态对象 {object_id} 的三维坐标包含非有限数值")
            }
            Self::InvalidGain(object_id) => {
                write!(f, "动态对象 {object_id} 的增益超出有效范围（0.0..=2.0）")
            }
            Self::DuplicateObjectId(object_id) => {
                write!(f, "动态对象标识已存在：{object_id}")
            }
            Self::ObjectNotFound(object_id) => {
                write!(f, "未找到指定的动态对象：{object_id}")
            }
            Self::ReservedSlotProtected {
                requested_id,
                priority,
            } => write!(
                f,
                "动态对象 {requested_id}（优先级：{}）无法占用关键对象预留槽位",
                priority.display_name()
            ),
            Self::PoolExhausted {
                requested_id,
                active_count,
                max_dynamic,
            } => write!(
                f,
                "动态对象池已耗尽，无法分配对象 {requested_id}（已用 {active_count}/{max_dynamic}）"
            ),
        }
    }
}

impl Error for SpatialPoolError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllocationOutcome {
    pub object_id: u32,
    pub slot_index: u32,
    pub evicted_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialPoolSnapshot {
    pub format: SpatialAudioFormat,
    pub static_bed_channels: u32,
    pub active_dynamic_objects: u32,
    pub max_dynamic_objects: u32,
    pub available_dynamic_slots: u32,
    pub reserved_critical_slots: u32,
    pub total_evictions: u64,
    pub last_evicted_id: Option<u32>,
    pub utilization_percent: f32,
    pub active_by_priority: BTreeMap<ObjectPriority, u32>,
}

#[derive(Debug, Clone)]
struct AllocatedDynamicObject {
    slot_index: u32,
    spec: DynamicObjectSpec,
    allocation_seq: u64,
}

#[derive(Debug, Clone)]
pub struct SpatialAudioObjectPool {
    config: SpatialPoolConfig,
    allocated: BTreeMap<u32, AllocatedDynamicObject>,
    free_slots: BTreeSet<u32>,
    next_seq: u64,
    total_evictions: u64,
    last_evicted_id: Option<u32>,
}

impl SpatialAudioObjectPool {
    pub fn new(config: SpatialPoolConfig) -> Result<Self, SpatialPoolError> {
        config.validate()?;
        let free_slots: BTreeSet<u32> = (0..config.max_dynamic_objects).collect();
        Ok(Self {
            config,
            allocated: BTreeMap::new(),
            free_slots,
            next_seq: 1,
            total_evictions: 0,
            last_evicted_id: None,
        })
    }

    pub fn config(&self) -> &SpatialPoolConfig {
        &self.config
    }

    pub fn static_bed_channels(&self) -> Vec<StaticBedChannel> {
        StaticBedChannel::all_channels()
            .into_iter()
            .filter(|channel| (self.config.static_bed_mask & channel.bit_mask()) != 0)
            .collect()
    }

    pub fn total_channel_budget(&self) -> u32 {
        self.config.static_bed_mask.count_ones() + self.config.max_dynamic_objects
    }

    pub fn active_total_objects(&self) -> u32 {
        self.config.static_bed_mask.count_ones() + self.allocated.len() as u32
    }

    pub fn allocate_dynamic(
        &mut self,
        spec: DynamicObjectSpec,
    ) -> Result<AllocationOutcome, SpatialPoolError> {
        Self::validate_spec(&spec)?;

        if self.allocated.contains_key(&spec.object_id) {
            return Err(SpatialPoolError::DuplicateObjectId(spec.object_id));
        }

        if self.config.max_dynamic_objects == 0 {
            return Err(SpatialPoolError::PoolExhausted {
                requested_id: spec.object_id,
                active_count: 0,
                max_dynamic: 0,
            });
        }

        let critical_count = self
            .allocated
            .values()
            .filter(|entry| entry.spec.priority == ObjectPriority::Critical)
            .count() as u32;
        let unfilled_reserve = self
            .config
            .reserved_critical_slots
            .saturating_sub(critical_count);

        let can_use_free_slot = if spec.priority == ObjectPriority::Critical {
            !self.free_slots.is_empty()
        } else {
            self.free_slots.len() as u32 > unfilled_reserve
        };

        if can_use_free_slot && let Some(slot_index) = self.free_slots.pop_first() {
            let seq = self.next_seq;
            self.next_seq += 1;
            let object_id = spec.object_id;
            self.allocated.insert(
                object_id,
                AllocatedDynamicObject {
                    slot_index,
                    spec,
                    allocation_seq: seq,
                },
            );
            return Ok(AllocationOutcome {
                object_id,
                slot_index,
                evicted_id: None,
            });
        }

        if self.config.allow_priority_stealing
            && let Some(victim_id) = self.find_eviction_victim(spec.priority)
            && let Some(victim) = self.allocated.remove(&victim_id)
        {
            let slot_index = victim.slot_index;
            let seq = self.next_seq;
            self.next_seq += 1;
            self.total_evictions += 1;
            self.last_evicted_id = Some(victim_id);
            let object_id = spec.object_id;
            self.allocated.insert(
                object_id,
                AllocatedDynamicObject {
                    slot_index,
                    spec,
                    allocation_seq: seq,
                },
            );
            return Ok(AllocationOutcome {
                object_id,
                slot_index,
                evicted_id: Some(victim_id),
            });
        }

        if !self.free_slots.is_empty() && spec.priority != ObjectPriority::Critical {
            return Err(SpatialPoolError::ReservedSlotProtected {
                requested_id: spec.object_id,
                priority: spec.priority,
            });
        }

        Err(SpatialPoolError::PoolExhausted {
            requested_id: spec.object_id,
            active_count: self.allocated.len() as u32,
            max_dynamic: self.config.max_dynamic_objects,
        })
    }

    pub fn release_dynamic(
        &mut self,
        object_id: u32,
    ) -> Result<DynamicObjectSpec, SpatialPoolError> {
        let removed = self
            .allocated
            .remove(&object_id)
            .ok_or(SpatialPoolError::ObjectNotFound(object_id))?;
        self.free_slots.insert(removed.slot_index);
        Ok(removed.spec)
    }

    pub fn update_position(
        &mut self,
        object_id: u32,
        position: SpatialPosition,
    ) -> Result<(), SpatialPoolError> {
        if !position.is_valid() {
            return Err(SpatialPoolError::InvalidPosition(object_id));
        }
        let entry = self
            .allocated
            .get_mut(&object_id)
            .ok_or(SpatialPoolError::ObjectNotFound(object_id))?;
        entry.spec.position = position;
        Ok(())
    }

    pub fn update_gain(&mut self, object_id: u32, gain: f32) -> Result<(), SpatialPoolError> {
        if !gain.is_finite() || !(0.0..=2.0).contains(&gain) {
            return Err(SpatialPoolError::InvalidGain(object_id));
        }
        let entry = self
            .allocated
            .get_mut(&object_id)
            .ok_or(SpatialPoolError::ObjectNotFound(object_id))?;
        entry.spec.gain = gain;
        Ok(())
    }

    pub fn update_priority(
        &mut self,
        object_id: u32,
        priority: ObjectPriority,
    ) -> Result<(), SpatialPoolError> {
        let entry = self
            .allocated
            .get_mut(&object_id)
            .ok_or(SpatialPoolError::ObjectNotFound(object_id))?;
        entry.spec.priority = priority;
        Ok(())
    }

    pub fn set_active(&mut self, object_id: u32, active: bool) -> Result<(), SpatialPoolError> {
        let entry = self
            .allocated
            .get_mut(&object_id)
            .ok_or(SpatialPoolError::ObjectNotFound(object_id))?;
        entry.spec.active = active;
        Ok(())
    }

    pub fn reconfigure(
        &mut self,
        new_config: SpatialPoolConfig,
    ) -> Result<Vec<u32>, SpatialPoolError> {
        new_config.validate()?;
        let mut evicted = Vec::new();
        while self.allocated.len() as u32 > new_config.max_dynamic_objects {
            let victim = self
                .allocated
                .iter()
                .min_by_key(|(_, entry)| (entry.spec.priority, entry.allocation_seq))
                .map(|(id, _)| *id);
            if let Some(victim_id) = victim {
                self.allocated.remove(&victim_id);
                evicted.push(victim_id);
                self.total_evictions += 1;
                self.last_evicted_id = Some(victim_id);
            } else {
                break;
            }
        }

        let mut remaining_ids: Vec<u32> = self.allocated.keys().copied().collect();
        remaining_ids.sort_unstable();
        let mut free_slots: BTreeSet<u32> = (0..new_config.max_dynamic_objects).collect();
        let mut reassigned = Vec::new();

        for id in &remaining_ids {
            if let Some(entry) = self.allocated.get_mut(id) {
                if free_slots.remove(&entry.slot_index) {
                    continue;
                }
                reassigned.push(*id);
            }
        }
        for id in reassigned {
            if let Some(entry) = self.allocated.get_mut(&id)
                && let Some(new_slot) = free_slots.pop_first()
            {
                entry.slot_index = new_slot;
            }
        }

        self.free_slots = free_slots;
        self.config = new_config;
        Ok(evicted)
    }

    pub fn get_dynamic(&self, object_id: u32) -> Option<&DynamicObjectSpec> {
        self.allocated.get(&object_id).map(|entry| &entry.spec)
    }

    pub fn slot_of(&self, object_id: u32) -> Option<u32> {
        self.allocated.get(&object_id).map(|entry| entry.slot_index)
    }

    pub fn active_object_ids(&self) -> BTreeSet<u32> {
        self.allocated.keys().copied().collect()
    }

    pub fn clear_dynamic(&mut self) {
        self.allocated.clear();
        self.free_slots = (0..self.config.max_dynamic_objects).collect();
    }

    pub fn snapshot(&self) -> SpatialPoolSnapshot {
        let mut active_by_priority = BTreeMap::new();
        for entry in self.allocated.values() {
            *active_by_priority.entry(entry.spec.priority).or_insert(0) += 1;
        }
        let active_dynamic_objects = self.allocated.len() as u32;
        let max_dynamic_objects = self.config.max_dynamic_objects;
        let utilization_percent = if max_dynamic_objects == 0 {
            0.0
        } else {
            (active_dynamic_objects as f32 / max_dynamic_objects as f32) * 100.0
        };
        SpatialPoolSnapshot {
            format: self.config.format,
            static_bed_channels: self.config.static_bed_mask.count_ones(),
            active_dynamic_objects,
            max_dynamic_objects,
            available_dynamic_slots: self.free_slots.len() as u32,
            reserved_critical_slots: self.config.reserved_critical_slots,
            total_evictions: self.total_evictions,
            last_evicted_id: self.last_evicted_id,
            utilization_percent,
            active_by_priority,
        }
    }

    fn validate_spec(spec: &DynamicObjectSpec) -> Result<(), SpatialPoolError> {
        let trimmed_len = spec.label.trim().chars().count();
        if trimmed_len == 0 || trimmed_len > 64 {
            return Err(SpatialPoolError::InvalidLabel(spec.object_id));
        }
        if !spec.position.is_valid() {
            return Err(SpatialPoolError::InvalidPosition(spec.object_id));
        }
        if !spec.gain.is_finite() || !(0.0..=2.0).contains(&spec.gain) {
            return Err(SpatialPoolError::InvalidGain(spec.object_id));
        }
        Ok(())
    }

    fn find_eviction_victim(&self, incoming_priority: ObjectPriority) -> Option<u32> {
        self.allocated
            .iter()
            .filter(|(_, entry)| entry.spec.priority < incoming_priority)
            .min_by_key(|(_, entry)| (entry.spec.priority, entry.allocation_seq))
            .map(|(id, _)| *id)
    }
}

#[cfg(test)]
mod tests;
