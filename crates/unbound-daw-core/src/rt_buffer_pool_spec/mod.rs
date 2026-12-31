use std::error::Error;
use std::fmt;

pub const DEFAULT_SIMD_LANE_WIDTH: usize = 8;
pub const DEFAULT_CACHE_LINE_BYTES: usize = 64;
pub const MIN_BLOCK_FRAMES: usize = 16;
pub const MAX_BLOCK_FRAMES: usize = 4096;
pub const MAX_SUPPORTED_CHANNELS: usize = 64;
pub const MAX_POOL_SLOTS: usize = 4096;
pub const DENORMAL_FLOOR_F32: f32 = 1.0e-20;
pub const SUPPORTED_SAMPLE_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleFormat {
    F32,
    F64,
}

impl SampleFormat {
    pub fn sample_bytes(self) -> usize {
        match self {
            Self::F32 => 4,
            Self::F64 => 8,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::F32 => "32位浮点",
            Self::F64 => "64位浮点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelRole {
    Mono,
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
    TopFrontLeft,
    TopFrontRight,
    TopRearLeft,
    TopRearRight,
    Aux(u8),
}

impl ChannelRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Left => "左声道",
            Self::Right => "右声道",
            Self::Center => "中置声道",
            Self::Lfe => "低频效果声道",
            Self::LeftSurround => "左环绕声道",
            Self::RightSurround => "右环绕声道",
            Self::LeftRear => "左后环绕声道",
            Self::RightRear => "右后环绕声道",
            Self::TopFrontLeft => "顶前左声道",
            Self::TopFrontRight => "顶前右声道",
            Self::TopRearLeft => "顶后左声道",
            Self::TopRearRight => "顶后右声道",
            Self::Aux(_) => "辅助声道",
        }
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    Atmos714,
    Discrete(usize),
}

impl ChannelLayout {
    pub fn channel_count(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
            Self::Discrete(count) => count,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::Lcr => "左中右三声道",
            Self::Quad => "四声道环绕",
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
            Self::Atmos714 => "7.1.4 沉浸声",
            Self::Discrete(_) => "离散多声道",
        }
    }

    pub fn validate(self) -> Result<(), RtBufferPoolError> {
        let count = self.channel_count();
        if count == 0 || count > MAX_SUPPORTED_CHANNELS {
            return Err(RtBufferPoolError::InvalidChannelCount(count));
        }
        Ok(())
    }

    pub fn default_roles(self) -> Result<Vec<ChannelRole>, RtBufferPoolError> {
        self.validate()?;
        let roles = match self {
            Self::Mono => vec![ChannelRole::Mono],
            Self::Stereo => vec![ChannelRole::Left, ChannelRole::Right],
            Self::Lcr => vec![ChannelRole::Left, ChannelRole::Right, ChannelRole::Center],
            Self::Quad => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
            ],
            Self::Surround51 => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
            ],
            Self::Surround71 => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
                ChannelRole::LeftRear,
                ChannelRole::RightRear,
            ],
            Self::Atmos714 => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
                ChannelRole::LeftRear,
                ChannelRole::RightRear,
                ChannelRole::TopFrontLeft,
                ChannelRole::TopFrontRight,
                ChannelRole::TopRearLeft,
                ChannelRole::TopRearRight,
            ],
            Self::Discrete(count) => {
                let mut list = Vec::with_capacity(count);
                for idx in 0..count {
                    let aux_id = u8::try_from(idx)
                        .map_err(|_| RtBufferPoolError::InvalidChannelCount(count))?;
                    list.push(ChannelRole::Aux(aux_id));
                }
                list
            }
        };
        Ok(roles)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RtBufferPoolError {
    InvalidSampleRate(u32),
    InvalidBlockSize(usize),
    InvalidAlignment(usize),
    InvalidSimdLaneWidth(usize),
    InvalidChannelCount(usize),
    DuplicateChannelRole(ChannelRole),
    ChannelRoleMismatch {
        layout: ChannelLayout,
        expected: usize,
        actual: usize,
    },
    InvalidPoolCapacity {
        requested: usize,
        max: usize,
    },
    UnsupportedPoolFormat(SampleFormat),
    MemoryBudgetExceeded {
        required_bytes: usize,
        budget_bytes: usize,
    },
    PoolExhausted,
    SlotIndexOutOfBounds {
        index: usize,
        capacity: usize,
    },
    SlotNotLeased(usize),
    SlotEpochMismatch {
        index: usize,
        expected: u64,
        actual: u64,
    },
    DoubleRelease(usize),
    ChannelIndexOutOfBounds {
        channel: usize,
        channel_count: usize,
    },
    FrameRangeOutOfBounds {
        start: usize,
        len: usize,
        max_frames: usize,
    },
    InvalidRoutingEndpoint {
        endpoint: &'static str,
        index: usize,
        limit: usize,
    },
    InvalidRoutingGain,
    SelfLoopRouting {
        bus_index: usize,
    },
    BusCycleDetected {
        bus_index: usize,
    },
    ArithmeticOverflow,
}

impl fmt::Display for RtBufferPoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率 {rate} Hz 不受支持，须为标准实时音频采样率")
            }
            Self::InvalidBlockSize(frames) => write!(
                f,
                "块帧数 {frames} 无效，须介于 {MIN_BLOCK_FRAMES} 与 {MAX_BLOCK_FRAMES} 之间且为 2 的幂次"
            ),
            Self::InvalidAlignment(bytes) => {
                write!(
                    f,
                    "对齐字节数 {bytes} 无效，须为非零 2 的幂次且不小于样本字节宽"
                )
            }
            Self::InvalidSimdLaneWidth(width) => {
                write!(f, "SIMD 通道宽度 {width} 无效，须为非零 2 的幂次")
            }
            Self::InvalidChannelCount(count) => write!(
                f,
                "通道数 {count} 无效，须介于 1 与 {MAX_SUPPORTED_CHANNELS} 之间"
            ),
            Self::DuplicateChannelRole(role) => {
                write!(f, "通道拓扑中存在重复声道角色：{}", role.label_zh())
            }
            Self::ChannelRoleMismatch {
                layout,
                expected,
                actual,
            } => write!(
                f,
                "通道布局 {} 需要 {expected} 个声道角色，实际提供 {actual} 个",
                layout.label_zh()
            ),
            Self::InvalidPoolCapacity { requested, max } => {
                write!(f, "缓冲池容量 {requested} 无效，须介于 1 与 {max} 之间")
            }
            Self::UnsupportedPoolFormat(format) => {
                write!(
                    f,
                    "当前实时缓冲池仅支持 32位浮点样本，收到 {}",
                    format.label_zh()
                )
            }
            Self::MemoryBudgetExceeded {
                required_bytes,
                budget_bytes,
            } => write!(
                f,
                "缓冲池预分配需求 {required_bytes} 字节超出预算 {budget_bytes} 字节"
            ),
            Self::PoolExhausted => write!(f, "实时音频缓冲池槽位已耗尽"),
            Self::SlotIndexOutOfBounds { index, capacity } => {
                write!(f, "缓冲池槽位索引 {index} 越界，总容量为 {capacity}")
            }
            Self::SlotNotLeased(index) => write!(f, "缓冲池槽位 {index} 当前未被租借"),
            Self::SlotEpochMismatch {
                index,
                expected,
                actual,
            } => write!(
                f,
                "缓冲池槽位 {index} 租约纪元不匹配：预期 {expected}，实际 {actual}"
            ),
            Self::DoubleRelease(index) => write!(f, "检测到对缓冲池槽位 {index} 的重复归还"),
            Self::ChannelIndexOutOfBounds {
                channel,
                channel_count,
            } => write!(f, "通道索引 {channel} 越界，总通道数为 {channel_count}"),
            Self::FrameRangeOutOfBounds {
                start,
                len,
                max_frames,
            } => write!(
                f,
                "帧区间 [{start}, {} ) 越界，最大帧数为 {max_frames}",
                start.saturating_add(*len)
            ),
            Self::InvalidRoutingEndpoint {
                endpoint,
                index,
                limit,
            } => write!(f, "路由端点 {endpoint} 索引 {index} 越界，上限为 {limit}"),
            Self::InvalidRoutingGain => write!(f, "路由增益须为有限数值"),
            Self::SelfLoopRouting { bus_index } => {
                write!(f, "检测到总线 {bus_index} 的自环路由")
            }
            Self::BusCycleDetected { bus_index } => {
                write!(f, "检测到涉及总线 {bus_index} 的环状依赖")
            }
            Self::ArithmeticOverflow => write!(f, "缓冲池容量或字节计算发生算术溢出"),
        }
    }
}

impl Error for RtBufferPoolError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelTopologySpec {
    layout: ChannelLayout,
    roles: Vec<ChannelRole>,
    is_planar: bool,
}

impl ChannelTopologySpec {
    pub fn from_layout(layout: ChannelLayout, is_planar: bool) -> Result<Self, RtBufferPoolError> {
        let roles = layout.default_roles()?;
        Ok(Self {
            layout,
            roles,
            is_planar,
        })
    }

    pub fn custom(
        layout: ChannelLayout,
        roles: Vec<ChannelRole>,
        is_planar: bool,
    ) -> Result<Self, RtBufferPoolError> {
        layout.validate()?;
        let expected = layout.channel_count();
        if roles.len() != expected {
            return Err(RtBufferPoolError::ChannelRoleMismatch {
                layout,
                expected,
                actual: roles.len(),
            });
        }
        for (idx, role) in roles.iter().enumerate() {
            if roles[..idx].contains(role) {
                return Err(RtBufferPoolError::DuplicateChannelRole(*role));
            }
        }
        Ok(Self {
            layout,
            roles,
            is_planar,
        })
    }

    pub fn layout(&self) -> ChannelLayout {
        self.layout
    }

    pub fn roles(&self) -> &[ChannelRole] {
        &self.roles
    }

    pub fn channel_count(&self) -> usize {
        self.roles.len()
    }

    pub fn is_planar(&self) -> bool {
        self.is_planar
    }

    pub fn role_of(&self, channel: usize) -> Result<ChannelRole, RtBufferPoolError> {
        self.roles
            .get(channel)
            .copied()
            .ok_or(RtBufferPoolError::ChannelIndexOutOfBounds {
                channel,
                channel_count: self.roles.len(),
            })
    }

    pub fn find_role(&self, role: ChannelRole) -> Option<usize> {
        self.roles.iter().position(|item| *item == role)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelRouteEdge {
    pub input_channel: usize,
    pub output_channel: usize,
    pub gain: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMapSpec {
    pub input_channels: usize,
    pub output_channels: usize,
    gains: Vec<f32>,
}

impl ChannelMapSpec {
    pub fn from_edges(
        input_layout: ChannelLayout,
        output_layout: ChannelLayout,
        edges: &[ChannelRouteEdge],
    ) -> Result<Self, RtBufferPoolError> {
        input_layout.validate()?;
        output_layout.validate()?;
        let input_channels = input_layout.channel_count();
        let output_channels = output_layout.channel_count();
        let matrix_len = input_channels
            .checked_mul(output_channels)
            .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
        let mut gains = vec![0.0_f32; matrix_len];
        for edge in edges {
            if edge.input_channel >= input_channels {
                return Err(RtBufferPoolError::InvalidRoutingEndpoint {
                    endpoint: "输入声道",
                    index: edge.input_channel,
                    limit: input_channels,
                });
            }
            if edge.output_channel >= output_channels {
                return Err(RtBufferPoolError::InvalidRoutingEndpoint {
                    endpoint: "输出声道",
                    index: edge.output_channel,
                    limit: output_channels,
                });
            }
            if !edge.gain.is_finite() {
                return Err(RtBufferPoolError::InvalidRoutingGain);
            }
            let offset = edge
                .output_channel
                .checked_mul(input_channels)
                .and_then(|base| base.checked_add(edge.input_channel))
                .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
            let slot = gains
                .get_mut(offset)
                .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
            *slot = flush_denormal_f32(*slot + edge.gain);
        }
        Ok(Self {
            input_channels,
            output_channels,
            gains,
        })
    }

    pub fn gain(
        &self,
        input_channel: usize,
        output_channel: usize,
    ) -> Result<f32, RtBufferPoolError> {
        if input_channel >= self.input_channels {
            return Err(RtBufferPoolError::InvalidRoutingEndpoint {
                endpoint: "输入声道",
                index: input_channel,
                limit: self.input_channels,
            });
        }
        if output_channel >= self.output_channels {
            return Err(RtBufferPoolError::InvalidRoutingEndpoint {
                endpoint: "输出声道",
                index: output_channel,
                limit: self.output_channels,
            });
        }
        let offset = output_channel
            .checked_mul(self.input_channels)
            .and_then(|base| base.checked_add(input_channel))
            .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
        self.gains
            .get(offset)
            .copied()
            .ok_or(RtBufferPoolError::ArithmeticOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusTopologyEdge {
    pub source_bus: usize,
    pub target_bus: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusTopologySummary {
    pub bus_count: usize,
    pub topo_order: Vec<usize>,
    pub max_depth: usize,
}

pub fn validate_bus_topology(
    bus_count: usize,
    edges: &[BusTopologyEdge],
) -> Result<BusTopologySummary, RtBufferPoolError> {
    if bus_count == 0 || bus_count > MAX_SUPPORTED_CHANNELS {
        return Err(RtBufferPoolError::InvalidChannelCount(bus_count));
    }
    let mut in_degree = vec![0_usize; bus_count];
    let mut adjacency = vec![Vec::<usize>::new(); bus_count];
    for edge in edges {
        if edge.source_bus >= bus_count {
            return Err(RtBufferPoolError::InvalidRoutingEndpoint {
                endpoint: "源总线",
                index: edge.source_bus,
                limit: bus_count,
            });
        }
        if edge.target_bus >= bus_count {
            return Err(RtBufferPoolError::InvalidRoutingEndpoint {
                endpoint: "目标总线",
                index: edge.target_bus,
                limit: bus_count,
            });
        }
        if edge.source_bus == edge.target_bus {
            return Err(RtBufferPoolError::SelfLoopRouting {
                bus_index: edge.source_bus,
            });
        }
        if let Some(targets) = adjacency.get_mut(edge.source_bus) {
            if !targets.contains(&edge.target_bus) {
                targets.push(edge.target_bus);
                if let Some(deg) = in_degree.get_mut(edge.target_bus) {
                    *deg = deg.saturating_add(1);
                }
            }
        }
    }

    let mut queue = Vec::with_capacity(bus_count);
    let mut depths = vec![0_usize; bus_count];
    for (bus, deg) in in_degree.iter().enumerate() {
        if *deg == 0 {
            queue.push(bus);
        }
    }

    let mut head = 0_usize;
    let mut topo_order = Vec::with_capacity(bus_count);
    let mut max_depth = 0_usize;

    while let Some(&node) = queue.get(head) {
        head = head.saturating_add(1);
        topo_order.push(node);
        let node_depth = depths.get(node).copied().unwrap_or(0);
        if node_depth > max_depth {
            max_depth = node_depth;
        }
        if let Some(targets) = adjacency.get(node) {
            for &next in targets {
                if let Some(next_depth) = depths.get_mut(next) {
                    let candidate = node_depth.saturating_add(1);
                    if candidate > *next_depth {
                        *next_depth = candidate;
                    }
                }
                if let Some(deg) = in_degree.get_mut(next) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        queue.push(next);
                    }
                }
            }
        }
    }

    if topo_order.len() != bus_count {
        let cycle_bus = in_degree.iter().position(|deg| *deg > 0).unwrap_or(0);
        return Err(RtBufferPoolError::BusCycleDetected {
            bus_index: cycle_bus,
        });
    }

    Ok(BusTopologySummary {
        bus_count,
        topo_order,
        max_depth,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtBudgetTier {
    pub sample_rate: u32,
    pub block_frames: usize,
    pub deadline_us: u32,
    pub rtf_32_track_limit: f64,
    pub rtf_64_track_limit: f64,
    pub p99_64_track_us: u32,
    pub max_64_track_us: u32,
}

pub const COMMERCIAL_RT_BUDGET_TIERS: [RtBudgetTier; 6] = [
    RtBudgetTier {
        sample_rate: 44_100,
        block_frames: 128,
        deadline_us: 2_902,
        rtf_32_track_limit: 0.25,
        rtf_64_track_limit: 0.45,
        p99_64_track_us: 1_350,
        max_64_track_us: 1_900,
    },
    RtBudgetTier {
        sample_rate: 48_000,
        block_frames: 128,
        deadline_us: 2_667,
        rtf_32_track_limit: 0.28,
        rtf_64_track_limit: 0.48,
        p99_64_track_us: 1_300,
        max_64_track_us: 1_800,
    },
    RtBudgetTier {
        sample_rate: 48_000,
        block_frames: 64,
        deadline_us: 1_333,
        rtf_32_track_limit: 0.32,
        rtf_64_track_limit: 0.55,
        p99_64_track_us: 780,
        max_64_track_us: 1_000,
    },
    RtBudgetTier {
        sample_rate: 96_000,
        block_frames: 256,
        deadline_us: 2_667,
        rtf_32_track_limit: 0.42,
        rtf_64_track_limit: 0.68,
        p99_64_track_us: 1_850,
        max_64_track_us: 2_200,
    },
    RtBudgetTier {
        sample_rate: 96_000,
        block_frames: 128,
        deadline_us: 1_333,
        rtf_32_track_limit: 0.45,
        rtf_64_track_limit: 0.72,
        p99_64_track_us: 960,
        max_64_track_us: 1_120,
    },
    RtBudgetTier {
        sample_rate: 96_000,
        block_frames: 64,
        deadline_us: 667,
        rtf_32_track_limit: 0.55,
        rtf_64_track_limit: 0.80,
        p99_64_track_us: 520,
        max_64_track_us: 580,
    },
];

pub fn lookup_rt_budget_tier(sample_rate: u32, block_frames: usize) -> Option<RtBudgetTier> {
    COMMERCIAL_RT_BUDGET_TIERS
        .iter()
        .copied()
        .find(|tier| tier.sample_rate == sample_rate && tier.block_frames == block_frames)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferLayoutSpec {
    sample_rate: u32,
    block_frames: usize,
    channel_count: usize,
    sample_format: SampleFormat,
    simd_lane_width: usize,
    alignment_bytes: usize,
    is_planar: bool,
}

impl BufferLayoutSpec {
    pub fn new(
        sample_rate: u32,
        block_frames: usize,
        channel_count: usize,
        sample_format: SampleFormat,
        simd_lane_width: usize,
        alignment_bytes: usize,
        is_planar: bool,
    ) -> Result<Self, RtBufferPoolError> {
        if !SUPPORTED_SAMPLE_RATES.contains(&sample_rate) {
            return Err(RtBufferPoolError::InvalidSampleRate(sample_rate));
        }
        if block_frames < MIN_BLOCK_FRAMES
            || block_frames > MAX_BLOCK_FRAMES
            || !block_frames.is_power_of_two()
        {
            return Err(RtBufferPoolError::InvalidBlockSize(block_frames));
        }
        if channel_count == 0 || channel_count > MAX_SUPPORTED_CHANNELS {
            return Err(RtBufferPoolError::InvalidChannelCount(channel_count));
        }
        if simd_lane_width == 0 || !simd_lane_width.is_power_of_two() {
            return Err(RtBufferPoolError::InvalidSimdLaneWidth(simd_lane_width));
        }
        let sample_bytes = sample_format.sample_bytes();
        if alignment_bytes == 0
            || !alignment_bytes.is_power_of_two()
            || alignment_bytes < sample_bytes
        {
            return Err(RtBufferPoolError::InvalidAlignment(alignment_bytes));
        }
        Ok(Self {
            sample_rate,
            block_frames,
            channel_count,
            sample_format,
            simd_lane_width,
            alignment_bytes,
            is_planar,
        })
    }

    pub fn commercial_default(
        sample_rate: u32,
        block_frames: usize,
        layout: ChannelLayout,
    ) -> Result<Self, RtBufferPoolError> {
        layout.validate()?;
        Self::new(
            sample_rate,
            block_frames,
            layout.channel_count(),
            SampleFormat::F32,
            DEFAULT_SIMD_LANE_WIDTH,
            DEFAULT_CACHE_LINE_BYTES,
            true,
        )
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn block_frames(&self) -> usize {
        self.block_frames
    }

    pub fn channel_count(&self) -> usize {
        self.channel_count
    }

    pub fn sample_format(&self) -> SampleFormat {
        self.sample_format
    }

    pub fn simd_lane_width(&self) -> usize {
        self.simd_lane_width
    }

    pub fn alignment_bytes(&self) -> usize {
        self.alignment_bytes
    }

    pub fn is_planar(&self) -> bool {
        self.is_planar
    }

    pub fn align_samples(&self) -> usize {
        let byte_align_samples = self.alignment_bytes / self.sample_format.sample_bytes();
        self.simd_lane_width.max(byte_align_samples)
    }

    pub fn padded_frames(&self) -> Result<usize, RtBufferPoolError> {
        align_up(self.block_frames, self.align_samples())
    }

    pub fn channel_stride_samples(&self) -> Result<usize, RtBufferPoolError> {
        if self.is_planar {
            self.padded_frames()
        } else {
            self.block_frames
                .checked_mul(self.channel_count)
                .ok_or(RtBufferPoolError::ArithmeticOverflow)
                .and_then(|total| align_up(total, self.align_samples()))
        }
    }

    pub fn slot_samples(&self) -> Result<usize, RtBufferPoolError> {
        if self.is_planar {
            let stride = self.padded_frames()?;
            stride
                .checked_mul(self.channel_count)
                .ok_or(RtBufferPoolError::ArithmeticOverflow)
        } else {
            self.channel_stride_samples()
        }
    }

    pub fn channel_stride_bytes(&self) -> Result<usize, RtBufferPoolError> {
        self.channel_stride_samples()?
            .checked_mul(self.sample_format.sample_bytes())
            .ok_or(RtBufferPoolError::ArithmeticOverflow)
    }

    pub fn slot_bytes(&self) -> Result<usize, RtBufferPoolError> {
        self.slot_samples()?
            .checked_mul(self.sample_format.sample_bytes())
            .ok_or(RtBufferPoolError::ArithmeticOverflow)
    }

    pub fn block_duration_us(&self) -> f64 {
        (self.block_frames as f64) * 1_000_000.0 / f64::from(self.sample_rate)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolBudgetEstimate {
    pub slot_count: usize,
    pub slot_bytes: usize,
    pub total_data_bytes: usize,
    pub metadata_bytes: usize,
    pub total_bytes: usize,
    pub within_budget: bool,
}

pub fn estimate_pool_budget(
    layout: &BufferLayoutSpec,
    slot_count: usize,
    budget_bytes: usize,
) -> Result<PoolBudgetEstimate, RtBufferPoolError> {
    if slot_count == 0 || slot_count > MAX_POOL_SLOTS {
        return Err(RtBufferPoolError::InvalidPoolCapacity {
            requested: slot_count,
            max: MAX_POOL_SLOTS,
        });
    }
    let slot_bytes = layout.slot_bytes()?;
    let total_data_bytes = slot_bytes
        .checked_mul(slot_count)
        .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
    let per_slot_meta = size_of::<usize>()
        .checked_add(size_of::<u64>())
        .and_then(|v| v.checked_add(size_of::<bool>()))
        .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
    let metadata_bytes = per_slot_meta
        .checked_mul(slot_count)
        .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
    let total_bytes = total_data_bytes
        .checked_add(metadata_bytes)
        .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
    Ok(PoolBudgetEstimate {
        slot_count,
        slot_bytes,
        total_data_bytes,
        metadata_bytes,
        total_bytes,
        within_budget: total_bytes <= budget_bytes,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolSlotHandle {
    index: usize,
    epoch: u64,
}

impl PoolSlotHandle {
    pub fn index(self) -> usize {
        self.index
    }

    pub fn epoch(self) -> u64 {
        self.epoch
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolTelemetrySnapshot {
    pub capacity: usize,
    pub leased: usize,
    pub free: usize,
    pub peak_leased: usize,
    pub total_acquires: u64,
    pub total_releases: u64,
    pub exhaustion_count: u64,
    pub invalid_release_count: u64,
    pub bytes_reserved: usize,
}

#[derive(Debug, Clone)]
pub struct RtAudioBufferPool {
    layout: BufferLayoutSpec,
    capacity: usize,
    slot_samples: usize,
    channel_stride: usize,
    bytes_reserved: usize,
    samples: Vec<f32>,
    free_stack: Vec<usize>,
    leased: Vec<bool>,
    epochs: Vec<u64>,
    peak_leased: usize,
    total_acquires: u64,
    total_releases: u64,
    exhaustion_count: u64,
    invalid_release_count: u64,
}

impl RtAudioBufferPool {
    pub fn new(
        layout: BufferLayoutSpec,
        capacity: usize,
        budget_bytes: usize,
    ) -> Result<Self, RtBufferPoolError> {
        if layout.sample_format() != SampleFormat::F32 {
            return Err(RtBufferPoolError::UnsupportedPoolFormat(
                layout.sample_format(),
            ));
        }
        let estimate = estimate_pool_budget(&layout, capacity, budget_bytes)?;
        if !estimate.within_budget {
            return Err(RtBufferPoolError::MemoryBudgetExceeded {
                required_bytes: estimate.total_bytes,
                budget_bytes,
            });
        }
        let slot_samples = layout.slot_samples()?;
        let channel_stride = layout.channel_stride_samples()?;
        let total_samples = slot_samples
            .checked_mul(capacity)
            .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
        let samples = vec![0.0_f32; total_samples];
        let mut free_stack = Vec::with_capacity(capacity);
        for index in (0..capacity).rev() {
            free_stack.push(index);
        }
        Ok(Self {
            layout,
            capacity,
            slot_samples,
            channel_stride,
            bytes_reserved: estimate.total_bytes,
            samples,
            free_stack,
            leased: vec![false; capacity],
            epochs: vec![0_u64; capacity],
            peak_leased: 0,
            total_acquires: 0,
            total_releases: 0,
            exhaustion_count: 0,
            invalid_release_count: 0,
        })
    }

    pub fn layout(&self) -> BufferLayoutSpec {
        self.layout
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn free_count(&self) -> usize {
        self.free_stack.len()
    }

    pub fn leased_count(&self) -> usize {
        self.capacity.saturating_sub(self.free_stack.len())
    }

    pub fn acquire(&mut self) -> Result<PoolSlotHandle, RtBufferPoolError> {
        let Some(index) = self.free_stack.pop() else {
            self.exhaustion_count = self.exhaustion_count.saturating_add(1);
            return Err(RtBufferPoolError::PoolExhausted);
        };
        let leased_flag =
            self.leased
                .get_mut(index)
                .ok_or(RtBufferPoolError::SlotIndexOutOfBounds {
                    index,
                    capacity: self.capacity,
                })?;
        *leased_flag = true;
        let epoch_slot =
            self.epochs
                .get_mut(index)
                .ok_or(RtBufferPoolError::SlotIndexOutOfBounds {
                    index,
                    capacity: self.capacity,
                })?;
        *epoch_slot = epoch_slot.wrapping_add(1);
        let epoch = *epoch_slot;
        self.total_acquires = self.total_acquires.saturating_add(1);
        let current_leased = self.leased_count();
        if current_leased > self.peak_leased {
            self.peak_leased = current_leased;
        }
        Ok(PoolSlotHandle { index, epoch })
    }

    pub fn acquire_cleared(&mut self) -> Result<PoolSlotHandle, RtBufferPoolError> {
        let handle = self.acquire()?;
        self.clear_slot(handle)?;
        Ok(handle)
    }

    pub fn release(&mut self, handle: PoolSlotHandle) -> Result<(), RtBufferPoolError> {
        let index = handle.index;
        let Some(leased_flag) = self.leased.get_mut(index) else {
            self.invalid_release_count = self.invalid_release_count.saturating_add(1);
            return Err(RtBufferPoolError::SlotIndexOutOfBounds {
                index,
                capacity: self.capacity,
            });
        };
        let current_epoch = self.epochs.get(index).copied().unwrap_or(0);
        if !*leased_flag {
            self.invalid_release_count = self.invalid_release_count.saturating_add(1);
            if current_epoch == handle.epoch && handle.epoch > 0 {
                return Err(RtBufferPoolError::DoubleRelease(index));
            }
            return Err(RtBufferPoolError::SlotNotLeased(index));
        }
        if current_epoch != handle.epoch {
            self.invalid_release_count = self.invalid_release_count.saturating_add(1);
            return Err(RtBufferPoolError::SlotEpochMismatch {
                index,
                expected: current_epoch,
                actual: handle.epoch,
            });
        }
        *leased_flag = false;
        self.free_stack.push(index);
        self.total_releases = self.total_releases.saturating_add(1);
        Ok(())
    }

    pub fn reset_all(&mut self) {
        self.samples.fill(0.0_f32);
        self.free_stack.clear();
        for index in (0..self.capacity).rev() {
            self.free_stack.push(index);
        }
        self.leased.fill(false);
        for epoch in &mut self.epochs {
            *epoch = epoch.wrapping_add(1);
        }
    }

    pub fn clear_slot(&mut self, handle: PoolSlotHandle) -> Result<(), RtBufferPoolError> {
        let range = self.slot_sample_range(handle)?;
        let slice = self
            .samples
            .get_mut(range)
            .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
        slice.fill(0.0_f32);
        Ok(())
    }

    pub fn channel_slice(
        &self,
        handle: PoolSlotHandle,
        channel: usize,
    ) -> Result<&[f32], RtBufferPoolError> {
        let range = self.channel_sample_range(handle, channel)?;
        self.samples
            .get(range)
            .ok_or(RtBufferPoolError::ArithmeticOverflow)
    }

    pub fn channel_slice_mut(
        &mut self,
        handle: PoolSlotHandle,
        channel: usize,
    ) -> Result<&mut [f32], RtBufferPoolError> {
        let range = self.channel_sample_range(handle, channel)?;
        self.samples
            .get_mut(range)
            .ok_or(RtBufferPoolError::ArithmeticOverflow)
    }

    pub fn slot_slice(&self, handle: PoolSlotHandle) -> Result<&[f32], RtBufferPoolError> {
        let range = self.slot_sample_range(handle)?;
        self.samples
            .get(range)
            .ok_or(RtBufferPoolError::ArithmeticOverflow)
    }

    pub fn slot_slice_mut(
        &mut self,
        handle: PoolSlotHandle,
    ) -> Result<&mut [f32], RtBufferPoolError> {
        let range = self.slot_sample_range(handle)?;
        self.samples
            .get_mut(range)
            .ok_or(RtBufferPoolError::ArithmeticOverflow)
    }

    pub fn copy_slot_into(
        &mut self,
        src: PoolSlotHandle,
        dst: PoolSlotHandle,
    ) -> Result<(), RtBufferPoolError> {
        if src.index == dst.index {
            let _ = self.slot_sample_range(src)?;
            let _ = self.slot_sample_range(dst)?;
            return Ok(());
        }
        let src_range = self.slot_sample_range(src)?;
        let dst_range = self.slot_sample_range(dst)?;
        if src_range.start < dst_range.start {
            let (left, right) = self.samples.split_at_mut(dst_range.start);
            let src_slice = left
                .get(src_range)
                .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
            let dst_len = dst_range.end.saturating_sub(dst_range.start);
            let dst_slice = right
                .get_mut(..dst_len)
                .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
            dst_slice.copy_from_slice(src_slice);
        } else {
            let (left, right) = self.samples.split_at_mut(src_range.start);
            let dst_slice = left
                .get_mut(dst_range)
                .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
            let src_len = src_range.end.saturating_sub(src_range.start);
            let src_slice = right
                .get(..src_len)
                .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
            dst_slice.copy_from_slice(src_slice);
        }
        Ok(())
    }

    pub fn mix_add_slot(
        &mut self,
        dst: PoolSlotHandle,
        src: PoolSlotHandle,
        gain: f32,
    ) -> Result<(), RtBufferPoolError> {
        if !gain.is_finite() {
            return Err(RtBufferPoolError::InvalidRoutingGain);
        }
        if dst.index == src.index {
            let range = self.slot_sample_range(dst)?;
            let slice = self
                .samples
                .get_mut(range)
                .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
            for sample in slice.iter_mut() {
                *sample = flush_denormal_f32(*sample + *sample * gain);
            }
            return Ok(());
        }
        let src_range = self.slot_sample_range(src)?;
        let dst_range = self.slot_sample_range(dst)?;
        if src_range.start < dst_range.start {
            let (left, right) = self.samples.split_at_mut(dst_range.start);
            let src_slice = left
                .get(src_range)
                .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
            let dst_len = dst_range.end.saturating_sub(dst_range.start);
            let dst_slice = right
                .get_mut(..dst_len)
                .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
            mix_add_chunked_f32(dst_slice, src_slice, gain);
        } else {
            let (left, right) = self.samples.split_at_mut(src_range.start);
            let dst_slice = left
                .get_mut(dst_range)
                .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
            let src_len = src_range.end.saturating_sub(src_range.start);
            let src_slice = right
                .get(..src_len)
                .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
            mix_add_chunked_f32(dst_slice, src_slice, gain);
        }
        Ok(())
    }

    pub fn telemetry(&self) -> PoolTelemetrySnapshot {
        PoolTelemetrySnapshot {
            capacity: self.capacity,
            leased: self.leased_count(),
            free: self.free_count(),
            peak_leased: self.peak_leased,
            total_acquires: self.total_acquires,
            total_releases: self.total_releases,
            exhaustion_count: self.exhaustion_count,
            invalid_release_count: self.invalid_release_count,
            bytes_reserved: self.bytes_reserved,
        }
    }

    pub fn validate_invariants(&self) -> Result<(), RtBufferPoolError> {
        let leased_flags = self.leased.iter().filter(|flag| **flag).count();
        if leased_flags.saturating_add(self.free_stack.len()) != self.capacity {
            return Err(RtBufferPoolError::ArithmeticOverflow);
        }
        let mut seen = vec![false; self.capacity];
        for &idx in &self.free_stack {
            if idx >= self.capacity {
                return Err(RtBufferPoolError::SlotIndexOutOfBounds {
                    index: idx,
                    capacity: self.capacity,
                });
            }
            if *self.leased.get(idx).unwrap_or(&true) {
                return Err(RtBufferPoolError::SlotNotLeased(idx));
            }
            if *seen.get(idx).unwrap_or(&true) {
                return Err(RtBufferPoolError::DoubleRelease(idx));
            }
            if let Some(mark) = seen.get_mut(idx) {
                *mark = true;
            }
        }
        Ok(())
    }

    fn verify_handle(&self, handle: PoolSlotHandle) -> Result<(), RtBufferPoolError> {
        let Some(&is_leased) = self.leased.get(handle.index) else {
            return Err(RtBufferPoolError::SlotIndexOutOfBounds {
                index: handle.index,
                capacity: self.capacity,
            });
        };
        if !is_leased {
            return Err(RtBufferPoolError::SlotNotLeased(handle.index));
        }
        let expected_epoch = self.epochs.get(handle.index).copied().unwrap_or(0);
        if expected_epoch != handle.epoch {
            return Err(RtBufferPoolError::SlotEpochMismatch {
                index: handle.index,
                expected: expected_epoch,
                actual: handle.epoch,
            });
        }
        Ok(())
    }

    fn slot_sample_range(
        &self,
        handle: PoolSlotHandle,
    ) -> Result<std::ops::Range<usize>, RtBufferPoolError> {
        self.verify_handle(handle)?;
        let start = handle
            .index
            .checked_mul(self.slot_samples)
            .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
        let end = start
            .checked_add(self.slot_samples)
            .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
        Ok(start..end)
    }

    fn channel_sample_range(
        &self,
        handle: PoolSlotHandle,
        channel: usize,
    ) -> Result<std::ops::Range<usize>, RtBufferPoolError> {
        let slot_range = self.slot_sample_range(handle)?;
        if !self.layout.is_planar() {
            return Err(RtBufferPoolError::InvalidAlignment(
                self.layout.alignment_bytes(),
            ));
        }
        if channel >= self.layout.channel_count() {
            return Err(RtBufferPoolError::ChannelIndexOutOfBounds {
                channel,
                channel_count: self.layout.channel_count(),
            });
        }
        let offset = channel
            .checked_mul(self.channel_stride)
            .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
        let start = slot_range
            .start
            .checked_add(offset)
            .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
        let end = start
            .checked_add(self.layout.block_frames())
            .ok_or(RtBufferPoolError::ArithmeticOverflow)?;
        Ok(start..end)
    }
}

pub fn align_up(value: usize, align: usize) -> Result<usize, RtBufferPoolError> {
    if align == 0 || !align.is_power_of_two() {
        return Err(RtBufferPoolError::InvalidAlignment(align));
    }
    let mask = align.saturating_sub(1);
    value
        .checked_add(mask)
        .map(|sum| sum & !mask)
        .ok_or(RtBufferPoolError::ArithmeticOverflow)
}

pub fn flush_denormal_f32(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < DENORMAL_FLOOR_F32 {
        0.0
    } else {
        sample
    }
}

fn mix_add_chunked_f32(dst: &mut [f32], src: &[f32], gain: f32) {
    let (dst_chunks, dst_rem) = dst.as_chunks_mut::<8>();
    let (src_chunks, src_rem) = src.as_chunks::<8>();
    for (d_chunk, s_chunk) in dst_chunks.iter_mut().zip(src_chunks.iter()) {
        for lane in 0..8 {
            d_chunk[lane] = flush_denormal_f32(d_chunk[lane] + s_chunk[lane] * gain);
        }
    }
    for (d_val, s_val) in dst_rem.iter_mut().zip(src_rem.iter()) {
        *d_val = flush_denormal_f32(*d_val + *s_val * gain);
    }
}

pub fn validate_frame_range(
    start: usize,
    len: usize,
    max_frames: usize,
) -> Result<(), RtBufferPoolError> {
    let end = start
        .checked_add(len)
        .ok_or(RtBufferPoolError::FrameRangeOutOfBounds {
            start,
            len,
            max_frames,
        })?;
    if end > max_frames {
        return Err(RtBufferPoolError::FrameRangeOutOfBounds {
            start,
            len,
            max_frames,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
