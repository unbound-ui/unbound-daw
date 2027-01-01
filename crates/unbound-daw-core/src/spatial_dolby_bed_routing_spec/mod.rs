use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MAX_ATMOS_TOTAL_CHANNELS: usize = 128;
const MAX_SPEAKER_CHANNELS: usize = 16;
const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
const MIN_GAIN_DB: f64 = -96.0;
const MAX_GAIN_DB: f64 = 12.0;
const ENERGY_EPSILON: f64 = 1e-6;

const CHANNELS_20: [BedChannelId; 2] = [BedChannelId::L, BedChannelId::R];
const CHANNELS_51: [BedChannelId; 6] = [
    BedChannelId::L,
    BedChannelId::R,
    BedChannelId::C,
    BedChannelId::Lfe,
    BedChannelId::Ls,
    BedChannelId::Rs,
];
const CHANNELS_712: [BedChannelId; 10] = [
    BedChannelId::L,
    BedChannelId::R,
    BedChannelId::C,
    BedChannelId::Lfe,
    BedChannelId::Ls,
    BedChannelId::Rs,
    BedChannelId::Lrs,
    BedChannelId::Rrs,
    BedChannelId::Ltm,
    BedChannelId::Rtm,
];
const CHANNELS_714: [BedChannelId; 12] = [
    BedChannelId::L,
    BedChannelId::R,
    BedChannelId::C,
    BedChannelId::Lfe,
    BedChannelId::Ls,
    BedChannelId::Rs,
    BedChannelId::Lrs,
    BedChannelId::Rrs,
    BedChannelId::Ltf,
    BedChannelId::Rtf,
    BedChannelId::Ltr,
    BedChannelId::Rtr,
];
const CHANNELS_914: [BedChannelId; 14] = [
    BedChannelId::L,
    BedChannelId::R,
    BedChannelId::C,
    BedChannelId::Lfe,
    BedChannelId::Ls,
    BedChannelId::Rs,
    BedChannelId::Lrs,
    BedChannelId::Rrs,
    BedChannelId::Lw,
    BedChannelId::Rw,
    BedChannelId::Ltf,
    BedChannelId::Rtf,
    BedChannelId::Ltr,
    BedChannelId::Rtr,
];
const CHANNELS_916: [BedChannelId; 16] = [
    BedChannelId::L,
    BedChannelId::R,
    BedChannelId::C,
    BedChannelId::Lfe,
    BedChannelId::Ls,
    BedChannelId::Rs,
    BedChannelId::Lrs,
    BedChannelId::Rrs,
    BedChannelId::Lw,
    BedChannelId::Rw,
    BedChannelId::Ltf,
    BedChannelId::Rtf,
    BedChannelId::Ltm,
    BedChannelId::Rtm,
    BedChannelId::Ltr,
    BedChannelId::Rtr,
];

pub fn max_total_channels() -> usize {
    MAX_ATMOS_TOTAL_CHANNELS
}

pub fn max_speaker_channels() -> usize {
    MAX_SPEAKER_CHANNELS
}

pub fn normalize_signed_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn db_to_linear(gain_db: f64) -> f64 {
    if gain_db <= MIN_GAIN_DB {
        0.0
    } else {
        10.0_f64.powf(gain_db / 20.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BedLayoutKind {
    Stereo20,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

impl BedLayoutKind {
    pub fn channels(self) -> &'static [BedChannelId] {
        match self {
            Self::Stereo20 => &CHANNELS_20,
            Self::Surround51 => &CHANNELS_51,
            Self::Atmos712 => &CHANNELS_712,
            Self::Atmos714 => &CHANNELS_714,
            Self::Atmos914 => &CHANNELS_914,
            Self::Atmos916 => &CHANNELS_916,
        }
    }

    pub fn channel_count(self) -> usize {
        self.channels().len()
    }

    pub fn max_object_count(self) -> usize {
        MAX_ATMOS_TOTAL_CHANNELS.saturating_sub(self.channel_count())
    }

    pub fn contains_channel(self, channel: BedChannelId) -> bool {
        self.channels().contains(&channel)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "2.0 立体声",
            Self::Surround51 => "5.1 环绕声",
            Self::Atmos712 => "7.1.2 全景声床",
            Self::Atmos714 => "7.1.4 全景声床",
            Self::Atmos914 => "9.1.4 全景声床",
            Self::Atmos916 => "9.1.6 全景声床",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BedChannelId {
    L,
    R,
    C,
    Lfe,
    Ls,
    Rs,
    Lrs,
    Rrs,
    Lw,
    Rw,
    Ltf,
    Rtf,
    Ltm,
    Rtm,
    Ltr,
    Rtr,
}

impl BedChannelId {
    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::Ltf | Self::Rtf | Self::Ltm | Self::Rtm | Self::Ltr | Self::Rtr
        )
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::R => "R",
            Self::C => "C",
            Self::Lfe => "LFE",
            Self::Ls => "Ls",
            Self::Rs => "Rs",
            Self::Lrs => "Lrs",
            Self::Rrs => "Rrs",
            Self::Lw => "Lw",
            Self::Rw => "Rw",
            Self::Ltf => "Ltf",
            Self::Rtf => "Rtf",
            Self::Ltm => "Ltm",
            Self::Rtm => "Rtm",
            Self::Ltr => "Ltr",
            Self::Rtr => "Rtr",
        }
    }

    pub fn nominal_position(self) -> NormalizedPosition {
        let (x, y, z) = match self {
            Self::L => (-0.5, 1.0, 0.0),
            Self::R => (0.5, 1.0, 0.0),
            Self::C => (0.0, 1.0, 0.0),
            Self::Lfe => (0.0, 0.85, 0.0),
            Self::Ls => (-1.0, 0.0, 0.0),
            Self::Rs => (1.0, 0.0, 0.0),
            Self::Lrs => (-0.7, -1.0, 0.0),
            Self::Rrs => (0.7, -1.0, 0.0),
            Self::Lw => (-0.866, 0.5, 0.0),
            Self::Rw => (0.866, 0.5, 0.0),
            Self::Ltf => (-0.7, 0.7, 1.0),
            Self::Rtf => (0.7, 0.7, 1.0),
            Self::Ltm => (-1.0, 0.0, 1.0),
            Self::Rtm => (1.0, 0.0, 1.0),
            Self::Ltr => (-0.7, -0.7, 1.0),
            Self::Rtr => (0.7, -0.7, 1.0),
        };
        NormalizedPosition { x, y, z }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BinauralDistanceMode {
    Off,
    Near,
    Mid,
    Far,
}

impl BinauralDistanceMode {
    pub fn early_reflection_send(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Near => 0.2,
            Self::Mid => 0.5,
            Self::Far => 0.85,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Near => "近场",
            Self::Mid => "中场",
            Self::Far => "远场",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoutingTargetKind {
    BedDirect,
    ObjectDynamic,
    ObjectFoldDownToBed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizedPosition {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl NormalizedPosition {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, BusRoutingSpecError> {
        if !x.is_finite() {
            return Err(BusRoutingSpecError::NonFiniteValue { field: "x" });
        }
        if !y.is_finite() {
            return Err(BusRoutingSpecError::NonFiniteValue { field: "y" });
        }
        if !z.is_finite() {
            return Err(BusRoutingSpecError::NonFiniteValue { field: "z" });
        }
        if !(-1.0..=1.0).contains(&x) {
            return Err(BusRoutingSpecError::CoordinateOutOfRange {
                field: "x",
                value: x,
                min: -1.0,
                max: 1.0,
            });
        }
        if !(-1.0..=1.0).contains(&y) {
            return Err(BusRoutingSpecError::CoordinateOutOfRange {
                field: "y",
                value: y,
                min: -1.0,
                max: 1.0,
            });
        }
        if !(0.0..=1.0).contains(&z) {
            return Err(BusRoutingSpecError::CoordinateOutOfRange {
                field: "z",
                value: z,
                min: 0.0,
                max: 1.0,
            });
        }
        Ok(Self {
            x: normalize_signed_zero(x),
            y: normalize_signed_zero(y),
            z: normalize_signed_zero(z),
        })
    }

    pub fn distance_squared(&self, other: &Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        dx * dx + dy * dy + dz * dz
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BedChannelRoute {
    pub channel: BedChannelId,
    pub bus_index: usize,
    pub gain_db: f64,
    pub binaural_mode: BinauralDistanceMode,
    pub muted: bool,
}

impl BedChannelRoute {
    pub fn validate(&self, layout: BedLayoutKind) -> Result<(), BusRoutingSpecError> {
        if !layout.contains_channel(self.channel) {
            return Err(BusRoutingSpecError::ChannelNotInLayout {
                layout,
                channel: self.channel,
            });
        }
        if self.bus_index >= layout.channel_count() {
            return Err(BusRoutingSpecError::BusIndexOutOfRange {
                bus_index: self.bus_index,
                max_exclusive: layout.channel_count(),
            });
        }
        validate_gain_db(self.gain_db)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicObjectSpec {
    pub object_id: u32,
    pub position: NormalizedPosition,
    pub spread: f64,
    pub gain_db: f64,
    pub lfe_send: f64,
    pub binaural_mode: BinauralDistanceMode,
    pub allow_lfe_route: bool,
    pub muted: bool,
}

impl DynamicObjectSpec {
    pub fn validate(&self) -> Result<(), BusRoutingSpecError> {
        let _ = NormalizedPosition::new(self.position.x, self.position.y, self.position.z)?;
        if !self.spread.is_finite() {
            return Err(BusRoutingSpecError::NonFiniteValue { field: "spread" });
        }
        if !(0.0..=1.0).contains(&self.spread) {
            return Err(BusRoutingSpecError::SpreadOutOfRange { value: self.spread });
        }
        validate_gain_db(self.gain_db)?;
        if !self.lfe_send.is_finite() {
            return Err(BusRoutingSpecError::NonFiniteValue { field: "lfe_send" });
        }
        if !(0.0..=1.0).contains(&self.lfe_send) {
            return Err(BusRoutingSpecError::InvalidLfeSend {
                value: self.lfe_send,
            });
        }
        if self.lfe_send > 0.0 && !self.allow_lfe_route {
            return Err(BusRoutingSpecError::LfeDynamicRoutingForbidden {
                object_id: self.object_id,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoldDownWeight {
    pub channel: BedChannelId,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectFoldDownPlan {
    pub object_id: u32,
    pub target_kind: RoutingTargetKind,
    pub weights: Vec<FoldDownWeight>,
    pub energy_norm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HybridRoutingSummary {
    pub layout: BedLayoutKind,
    pub sample_rate_hz: u32,
    pub bed_channel_count: usize,
    pub object_count: usize,
    pub active_object_count: usize,
    pub max_object_capacity: usize,
    pub remaining_capacity: usize,
    pub total_channels_used: usize,
    pub total_channel_limit: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HybridBusRoutingSpec {
    pub layout: BedLayoutKind,
    pub sample_rate_hz: u32,
    pub bed_routes: BTreeMap<BedChannelId, BedChannelRoute>,
    pub objects: BTreeMap<u32, DynamicObjectSpec>,
}

impl HybridBusRoutingSpec {
    pub fn new(layout: BedLayoutKind, sample_rate_hz: u32) -> Result<Self, BusRoutingSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        let mut bed_routes = BTreeMap::new();
        for (idx, &channel) in layout.channels().iter().enumerate() {
            bed_routes.insert(
                channel,
                BedChannelRoute {
                    channel,
                    bus_index: idx,
                    gain_db: 0.0,
                    binaural_mode: if channel.is_lfe() {
                        BinauralDistanceMode::Off
                    } else {
                        BinauralDistanceMode::Mid
                    },
                    muted: false,
                },
            );
        }
        Ok(Self {
            layout,
            sample_rate_hz,
            bed_routes,
            objects: BTreeMap::new(),
        })
    }

    pub fn max_object_capacity(&self) -> usize {
        self.layout.max_object_count()
    }

    pub fn total_assigned_channels(&self) -> usize {
        self.layout
            .channel_count()
            .saturating_add(self.objects.len())
    }

    pub fn assign_bed_route(&mut self, route: BedChannelRoute) -> Result<(), BusRoutingSpecError> {
        route.validate(self.layout)?;
        if self.bed_routes.values().any(|existing| {
            existing.channel != route.channel && existing.bus_index == route.bus_index
        }) {
            return Err(BusRoutingSpecError::DuplicateBusIndex {
                bus_index: route.bus_index,
            });
        }
        self.bed_routes.insert(route.channel, route);
        Ok(())
    }

    pub fn register_object(&mut self, spec: DynamicObjectSpec) -> Result<(), BusRoutingSpecError> {
        spec.validate()?;
        if self.objects.contains_key(&spec.object_id) {
            return Err(BusRoutingSpecError::DuplicateObjectId {
                object_id: spec.object_id,
            });
        }
        let requested_objects = self.objects.len().saturating_add(1);
        let bed_channels = self.layout.channel_count();
        if bed_channels.saturating_add(requested_objects) > MAX_ATMOS_TOTAL_CHANNELS {
            return Err(BusRoutingSpecError::ChannelBudgetExceeded {
                bed_channels,
                requested_objects,
                max_total: MAX_ATMOS_TOTAL_CHANNELS,
            });
        }
        self.objects.insert(spec.object_id, spec);
        Ok(())
    }

    pub fn remove_object(
        &mut self,
        object_id: u32,
    ) -> Result<DynamicObjectSpec, BusRoutingSpecError> {
        self.objects
            .remove(&object_id)
            .ok_or(BusRoutingSpecError::ObjectNotFound { object_id })
    }

    pub fn validate(&self) -> Result<(), BusRoutingSpecError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if self.bed_routes.is_empty() {
            return Err(BusRoutingSpecError::EmptyRouteMatrix);
        }
        let mut used_indices = BTreeMap::new();
        for route in self.bed_routes.values() {
            route.validate(self.layout)?;
            if used_indices
                .insert(route.bus_index, route.channel)
                .is_some()
            {
                return Err(BusRoutingSpecError::DuplicateBusIndex {
                    bus_index: route.bus_index,
                });
            }
        }
        let bed_channels = self.layout.channel_count();
        let requested_objects = self.objects.len();
        if bed_channels.saturating_add(requested_objects) > MAX_ATMOS_TOTAL_CHANNELS {
            return Err(BusRoutingSpecError::ChannelBudgetExceeded {
                bed_channels,
                requested_objects,
                max_total: MAX_ATMOS_TOTAL_CHANNELS,
            });
        }
        for spec in self.objects.values() {
            spec.validate()?;
        }
        Ok(())
    }

    pub fn compute_object_fold_down(
        &self,
        object_id: u32,
    ) -> Result<ObjectFoldDownPlan, BusRoutingSpecError> {
        let spec = self
            .objects
            .get(&object_id)
            .ok_or(BusRoutingSpecError::ObjectNotFound { object_id })?;
        spec.validate()?;
        let spread_bias = 0.05 + spec.spread * 0.65;
        let mut raw_weights: Vec<(BedChannelId, f64)> = Vec::new();
        let mut energy_sum = 0.0;
        for &channel in self.layout.channels() {
            if channel.is_lfe() {
                continue;
            }
            let pos = channel.nominal_position();
            let dist_sq = spec.position.distance_squared(&pos);
            let w = 1.0 / (dist_sq + spread_bias);
            energy_sum += w * w;
            raw_weights.push((channel, w));
        }
        let norm = if energy_sum > 0.0 {
            energy_sum.sqrt()
        } else {
            return Err(BusRoutingSpecError::EmptyRouteMatrix);
        };
        let gain_linear = if spec.muted {
            0.0
        } else {
            db_to_linear(spec.gain_db)
        };
        let mut weights = Vec::with_capacity(raw_weights.len());
        let mut check_energy = 0.0;
        for (channel, w) in raw_weights {
            let normalized = normalize_signed_zero(w / norm);
            check_energy += normalized * normalized;
            weights.push(FoldDownWeight {
                channel,
                weight: normalized * gain_linear,
            });
        }
        if (check_energy - 1.0).abs() > ENERGY_EPSILON {
            return Err(BusRoutingSpecError::InvalidPanningWeightSum { sum: check_energy });
        }
        Ok(ObjectFoldDownPlan {
            object_id,
            target_kind: RoutingTargetKind::ObjectFoldDownToBed,
            weights,
            energy_norm: check_energy,
        })
    }

    pub fn build_routing_summary(&self) -> HybridRoutingSummary {
        let bed_channel_count = self.layout.channel_count();
        let object_count = self.objects.len();
        let active_object_count = self.objects.values().filter(|item| !item.muted).count();
        let max_object_capacity = self.layout.max_object_count();
        let remaining_capacity = max_object_capacity.saturating_sub(object_count);
        let total_channels_used = bed_channel_count.saturating_add(object_count);
        HybridRoutingSummary {
            layout: self.layout,
            sample_rate_hz: self.sample_rate_hz,
            bed_channel_count,
            object_count,
            active_object_count,
            max_object_capacity,
            remaining_capacity,
            total_channels_used,
            total_channel_limit: MAX_ATMOS_TOTAL_CHANNELS,
        }
    }

    pub fn deterministic_fingerprint_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let prime: u64 = 0x0100_0000_01b3;
        let mut mix = |bytes: &[u8]| {
            for &b in bytes {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(prime);
            }
        };
        mix(self.layout.label_zh().as_bytes());
        mix(&self.sample_rate_hz.to_le_bytes());
        for route in self.bed_routes.values() {
            mix(route.channel.code().as_bytes());
            mix(&(route.bus_index as u64).to_le_bytes());
            mix(&normalize_signed_zero(route.gain_db).to_bits().to_le_bytes());
            mix(route.binaural_mode.label_zh().as_bytes());
            mix(&[u8::from(route.muted)]);
        }
        for spec in self.objects.values() {
            mix(&spec.object_id.to_le_bytes());
            mix(&normalize_signed_zero(spec.position.x)
                .to_bits()
                .to_le_bytes());
            mix(&normalize_signed_zero(spec.position.y)
                .to_bits()
                .to_le_bytes());
            mix(&normalize_signed_zero(spec.position.z)
                .to_bits()
                .to_le_bytes());
            mix(&normalize_signed_zero(spec.spread).to_bits().to_le_bytes());
            mix(&normalize_signed_zero(spec.gain_db).to_bits().to_le_bytes());
            mix(&normalize_signed_zero(spec.lfe_send).to_bits().to_le_bytes());
            mix(spec.binaural_mode.label_zh().as_bytes());
            mix(&[u8::from(spec.allow_lfe_route), u8::from(spec.muted)]);
        }
        hash
    }
}

pub fn validate_energy_preserved(
    weights: &[FoldDownWeight],
    tolerance: f64,
) -> Result<f64, BusRoutingSpecError> {
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(BusRoutingSpecError::NonFiniteValue { field: "tolerance" });
    }
    if weights.is_empty() {
        return Err(BusRoutingSpecError::EmptyRouteMatrix);
    }
    let mut sum = 0.0;
    for entry in weights {
        if !entry.weight.is_finite() {
            return Err(BusRoutingSpecError::NonFiniteValue { field: "weight" });
        }
        sum += entry.weight * entry.weight;
    }
    if (sum - 1.0).abs() > tolerance {
        return Err(BusRoutingSpecError::InvalidPanningWeightSum { sum });
    }
    Ok(sum)
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), BusRoutingSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(BusRoutingSpecError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_gain_db(gain_db: f64) -> Result<(), BusRoutingSpecError> {
    if !gain_db.is_finite() {
        return Err(BusRoutingSpecError::NonFiniteValue { field: "gain_db" });
    }
    if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
        return Err(BusRoutingSpecError::GainDbOutOfRange { value_db: gain_db });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub enum BusRoutingSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    ChannelBudgetExceeded {
        bed_channels: usize,
        requested_objects: usize,
        max_total: usize,
    },
    DuplicateObjectId {
        object_id: u32,
    },
    ObjectNotFound {
        object_id: u32,
    },
    DuplicateBusIndex {
        bus_index: usize,
    },
    BusIndexOutOfRange {
        bus_index: usize,
        max_exclusive: usize,
    },
    ChannelNotInLayout {
        layout: BedLayoutKind,
        channel: BedChannelId,
    },
    NonFiniteValue {
        field: &'static str,
    },
    CoordinateOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    SpreadOutOfRange {
        value: f64,
    },
    GainDbOutOfRange {
        value_db: f64,
    },
    InvalidLfeSend {
        value: f64,
    },
    LfeDynamicRoutingForbidden {
        object_id: u32,
    },
    InvalidPanningWeightSum {
        sum: f64,
    },
    EmptyRouteMatrix,
}

impl BusRoutingSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate { .. } => "采样率超出支持范围（44100 Hz 至 192000 Hz）",
            Self::ChannelBudgetExceeded { .. } => "床声道与动态对象总数超出 128 通道总线预算",
            Self::DuplicateObjectId { .. } => "检测到重复的动态对象编号",
            Self::ObjectNotFound { .. } => "未找到指定的动态对象",
            Self::DuplicateBusIndex { .. } => "检测到重复的床声道总线索引",
            Self::BusIndexOutOfRange { .. } => "床声道总线索引超出当前布局范围",
            Self::ChannelNotInLayout { .. } => "指定床声道不属于当前扬声器布局",
            Self::NonFiniteValue { .. } => "参数包含非法数值（非有限浮点数）",
            Self::CoordinateOutOfRange { .. } => "空间坐标超出归一化范围",
            Self::SpreadOutOfRange { .. } => "对象扩散度超出有效范围（0.0 至 1.0）",
            Self::GainDbOutOfRange { .. } => "增益值超出有效范围（-96.0 dB 至 12.0 dB）",
            Self::InvalidLfeSend { .. } => "低频效果声道发送量超出有效范围（0.0 至 1.0）",
            Self::LfeDynamicRoutingForbidden { .. } => "当前动态对象未允许向低频效果声道路由",
            Self::InvalidPanningWeightSum { .. } => "声像下混权重能量和未满足归一化要求",
            Self::EmptyRouteMatrix => "路由矩阵为空，无法执行校验或下混计算",
        }
    }
}

impl fmt::Display for BusRoutingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {} Hz 超出允许范围（44100 至 192000 Hz）",
                    sample_rate_hz
                )
            }
            Self::ChannelBudgetExceeded {
                bed_channels,
                requested_objects,
                max_total,
            } => write!(
                f,
                "通道预算超限：床声道 {} + 动态对象 {} 超过上限 {}",
                bed_channels, requested_objects, max_total
            ),
            Self::DuplicateObjectId { object_id } => {
                write!(f, "动态对象编号 {} 已存在，禁止重复注册", object_id)
            }
            Self::ObjectNotFound { object_id } => {
                write!(f, "未找到编号为 {} 的动态对象", object_id)
            }
            Self::DuplicateBusIndex { bus_index } => {
                write!(f, "床声道总线索引 {} 已被占用", bus_index)
            }
            Self::BusIndexOutOfRange {
                bus_index,
                max_exclusive,
            } => write!(
                f,
                "床声道总线索引 {} 超出范围（应小于 {}）",
                bus_index, max_exclusive
            ),
            Self::ChannelNotInLayout { layout, channel } => {
                write!(
                    f,
                    "声道 {} 不属于当前布局 {}",
                    channel.code(),
                    layout.label_zh()
                )
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {} 包含非法非有限数值", field)
            }
            Self::CoordinateOutOfRange {
                field,
                value,
                min,
                max,
            } => write!(
                f,
                "坐标字段 {} 数值 {} 超出范围 [{}, {}]",
                field, value, min, max
            ),
            Self::SpreadOutOfRange { value } => {
                write!(f, "扩散度 {} 超出有效范围 [0.0, 1.0]", value)
            }
            Self::GainDbOutOfRange { value_db } => {
                write!(f, "增益 {} dB 超出有效范围 [-96.0, 12.0]", value_db)
            }
            Self::InvalidLfeSend { value } => {
                write!(f, "低频效果发送量 {} 超出有效范围 [0.0, 1.0]", value)
            }
            Self::LfeDynamicRoutingForbidden { object_id } => {
                write!(f, "动态对象 {} 未启用低频效果声道发送权限", object_id)
            }
            Self::InvalidPanningWeightSum { sum } => {
                write!(f, "下混权重能量和 {} 偏离归一化基准 1.0", sum)
            }
            Self::EmptyRouteMatrix => write!(f, "路由矩阵为空，无法执行校验或下混计算"),
        }
    }
}

impl Error for BusRoutingSpecError {}

#[cfg(test)]
mod tests;
