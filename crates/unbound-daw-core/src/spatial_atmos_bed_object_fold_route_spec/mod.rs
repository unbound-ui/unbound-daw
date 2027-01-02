use std::collections::{BTreeMap, BTreeSet};

const MAX_ATMOS_CHANNELS: usize = 128;
const MAX_BED_712_CHANNELS: usize = 10;
const MIN_GAIN_LINEAR: f64 = 0.0;
const MAX_GAIN_LINEAR: f64 = 1.0;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const LFE_MINUS_10_DB: f64 = 0.316_227_766_016_837_94;
const FNV_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;

const STEREO_20_CHANNELS: &[BedChannelRole] = &[BedChannelRole::L, BedChannelRole::R];

const SURROUND_51_CHANNELS: &[BedChannelRole] = &[
    BedChannelRole::L,
    BedChannelRole::R,
    BedChannelRole::C,
    BedChannelRole::Lfe,
    BedChannelRole::Ls,
    BedChannelRole::Rs,
];

const ATMOS_712_CHANNELS: &[BedChannelRole] = &[
    BedChannelRole::L,
    BedChannelRole::R,
    BedChannelRole::C,
    BedChannelRole::Lfe,
    BedChannelRole::Ls,
    BedChannelRole::Rs,
    BedChannelRole::Lrs,
    BedChannelRole::Rrs,
    BedChannelRole::Ltm,
    BedChannelRole::Rtm,
];

const ATMOS_714_CHANNELS: &[BedChannelRole] = &[
    BedChannelRole::L,
    BedChannelRole::R,
    BedChannelRole::C,
    BedChannelRole::Lfe,
    BedChannelRole::Ls,
    BedChannelRole::Rs,
    BedChannelRole::Lrs,
    BedChannelRole::Rrs,
    BedChannelRole::Ltf,
    BedChannelRole::Rtf,
    BedChannelRole::Ltr,
    BedChannelRole::Rtr,
];

const ATMOS_914_CHANNELS: &[BedChannelRole] = &[
    BedChannelRole::L,
    BedChannelRole::R,
    BedChannelRole::C,
    BedChannelRole::Lfe,
    BedChannelRole::Ls,
    BedChannelRole::Rs,
    BedChannelRole::Lrs,
    BedChannelRole::Rrs,
    BedChannelRole::Lw,
    BedChannelRole::Rw,
    BedChannelRole::Ltf,
    BedChannelRole::Rtf,
    BedChannelRole::Ltr,
    BedChannelRole::Rtr,
];

const ATMOS_916_CHANNELS: &[BedChannelRole] = &[
    BedChannelRole::L,
    BedChannelRole::R,
    BedChannelRole::C,
    BedChannelRole::Lfe,
    BedChannelRole::Ls,
    BedChannelRole::Rs,
    BedChannelRole::Lrs,
    BedChannelRole::Rrs,
    BedChannelRole::Lw,
    BedChannelRole::Rw,
    BedChannelRole::Ltf,
    BedChannelRole::Rtf,
    BedChannelRole::Ltm,
    BedChannelRole::Rtm,
    BedChannelRole::Ltr,
    BedChannelRole::Rtr,
];

pub fn max_atmos_channels() -> usize {
    MAX_ATMOS_CHANNELS
}

pub fn max_bed_712_channels() -> usize {
    MAX_BED_712_CHANNELS
}

pub fn max_objects_for_bed(layout: BedLayoutKind) -> usize {
    layout.max_object_quota()
}

fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BedChannelRole {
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

impl BedChannelRole {
    pub fn channel_order(self) -> u8 {
        match self {
            Self::L => 0,
            Self::R => 1,
            Self::C => 2,
            Self::Lfe => 3,
            Self::Ls => 4,
            Self::Rs => 5,
            Self::Lrs => 6,
            Self::Rrs => 7,
            Self::Lw => 8,
            Self::Rw => 9,
            Self::Ltf => 10,
            Self::Rtf => 11,
            Self::Ltm => 12,
            Self::Rtm => 13,
            Self::Ltr => 14,
            Self::Rtr => 15,
        }
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::Ltf | Self::Rtf | Self::Ltm | Self::Rtm | Self::Ltr | Self::Rtr
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::L => "左声道",
            Self::R => "右声道",
            Self::C => "中置声道",
            Self::Lfe => "低频效果声道",
            Self::Ls => "左环绕",
            Self::Rs => "右环绕",
            Self::Lrs => "左后环绕",
            Self::Rrs => "右后环绕",
            Self::Lw => "左宽声道",
            Self::Rw => "右宽声道",
            Self::Ltf => "左前顶置",
            Self::Rtf => "右前顶置",
            Self::Ltm => "左中顶置",
            Self::Rtm => "右中顶置",
            Self::Ltr => "左后顶置",
            Self::Rtr => "右后顶置",
        }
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
    pub fn channels(self) -> &'static [BedChannelRole] {
        match self {
            Self::Stereo20 => STEREO_20_CHANNELS,
            Self::Surround51 => SURROUND_51_CHANNELS,
            Self::Atmos712 => ATMOS_712_CHANNELS,
            Self::Atmos714 => ATMOS_714_CHANNELS,
            Self::Atmos914 => ATMOS_914_CHANNELS,
            Self::Atmos916 => ATMOS_916_CHANNELS,
        }
    }

    pub fn channel_count(self) -> usize {
        self.channels().len()
    }

    pub fn max_object_quota(self) -> usize {
        MAX_ATMOS_CHANNELS.saturating_sub(self.channel_count())
    }

    pub fn layout_code(self) -> u8 {
        match self {
            Self::Stereo20 => 1,
            Self::Surround51 => 2,
            Self::Atmos712 => 3,
            Self::Atmos714 => 4,
            Self::Atmos914 => 5,
            Self::Atmos916 => 6,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "立体声 2.0",
            Self::Surround51 => "环绕声 5.1",
            Self::Atmos712 => "全景声 7.1.2 声床",
            Self::Atmos714 => "全景声 7.1.4 声床",
            Self::Atmos914 => "全景声 9.1.4 声床",
            Self::Atmos916 => "全景声 9.1.6 声床",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FoldDownTarget {
    Stereo20,
    Surround51,
    Atmos712,
    Binaural20,
}

impl FoldDownTarget {
    pub fn channel_count(self) -> usize {
        match self {
            Self::Stereo20 | Self::Binaural20 => 2,
            Self::Surround51 => 6,
            Self::Atmos712 => 10,
        }
    }

    pub fn target_code(self) -> u8 {
        match self {
            Self::Stereo20 => 1,
            Self::Surround51 => 2,
            Self::Atmos712 => 3,
            Self::Binaural20 => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "立体声 2.0 下混",
            Self::Surround51 => "环绕声 5.1 下混",
            Self::Atmos712 => "全景声 7.1.2 声床下混",
            Self::Binaural20 => "双耳监听 2.0 下混",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LfeRoutingPolicy {
    MuteInDownmix,
    AttenuateMinus10Db,
    PassThroughFiltered,
}

impl LfeRoutingPolicy {
    pub fn policy_code(self) -> u8 {
        match self {
            Self::MuteInDownmix => 1,
            Self::AttenuateMinus10Db => 2,
            Self::PassThroughFiltered => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MuteInDownmix => "下混时静音低频效果声道",
            Self::AttenuateMinus10Db => "低频效果声道衰减十份贝后下混",
            Self::PassThroughFiltered => "低频效果声道经低通滤波后直通",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BinauralRenderMode {
    Off,
    Near,
    Mid,
    Far,
}

impl BinauralRenderMode {
    pub fn reflection_mix(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Near => 0.15,
            Self::Mid => 0.35,
            Self::Far => 0.55,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭双耳距离渲染",
            Self::Near => "近场双耳渲染",
            Self::Mid => "中场双耳渲染",
            Self::Far => "远场双耳渲染",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoldRouteError {
    ChannelQuotaExceeded {
        requested: usize,
        max_allowed: usize,
    },
    DuplicateObjectId {
        object_id: u32,
    },
    BedObjectChannelCollision {
        channel_index: usize,
    },
    InvalidObjectChannelIndex {
        channel_index: usize,
    },
    InvalidObjectCoordinate {
        object_id: u32,
    },
    DuplicateFoldRoute {
        source: BedChannelRole,
        target: BedChannelRole,
    },
    NonFiniteGain {
        source: BedChannelRole,
        target: BedChannelRole,
    },
    GainOutOfRange {
        source: BedChannelRole,
        target: BedChannelRole,
    },
    InvalidDelayMs {
        source: BedChannelRole,
        target: BedChannelRole,
    },
    InvalidFoldTarget {
        source_layout: BedLayoutKind,
        target: FoldDownTarget,
    },
    LfeDirectFoldForbidden,
    EmptyFoldMatrix,
}

impl FoldRouteError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::ChannelQuotaExceeded { .. } => "音频对象数量超出当前声床布局允许的通道配额上限",
            Self::DuplicateObjectId { .. } => "音频对象编号重复，无法重复分配通道",
            Self::BedObjectChannelCollision { .. } => "音频对象通道索引与声床固定通道发生冲突",
            Self::InvalidObjectChannelIndex { .. } => {
                "音频对象通道索引超出全景声总通道范围（0 至 127）"
            }
            Self::InvalidObjectCoordinate { .. } => "音频对象空间坐标或扩散参数包含非法数值或越界",
            Self::DuplicateFoldRoute { .. } => "折叠下混矩阵中存在重复的源声道至目标声道映射",
            Self::NonFiniteGain { .. } => "折叠下混路由增益包含非有限数值",
            Self::GainOutOfRange { .. } => "折叠下混路由增益超出合法范围（0.0 至 1.0）",
            Self::InvalidDelayMs { .. } => "折叠下混路由延迟毫秒数非法或为负数",
            Self::InvalidFoldTarget { .. } => "当前声床布局不支持向上混音或非法下混目标",
            Self::LfeDirectFoldForbidden => "静音策略下禁止将低频效果声道直接折叠至目标声道",
            Self::EmptyFoldMatrix => "折叠下混路由矩阵不能为空",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectAllocation {
    pub object_id: u32,
    pub channel_index: usize,
    pub group_id: u16,
    pub binaural_mode: BinauralRenderMode,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub spread: f64,
    pub muted: bool,
}

impl ObjectAllocation {
    pub fn validate(&self) -> Result<(), FoldRouteError> {
        let valid_x = self.x.is_finite() && (-1.0..=1.0).contains(&self.x);
        let valid_y = self.y.is_finite() && (-1.0..=1.0).contains(&self.y);
        let valid_z = self.z.is_finite() && (0.0..=1.0).contains(&self.z);
        let valid_spread = self.spread.is_finite() && (0.0..=1.0).contains(&self.spread);
        if !valid_x || !valid_y || !valid_z || !valid_spread {
            return Err(FoldRouteError::InvalidObjectCoordinate {
                object_id: self.object_id,
            });
        }
        if self.channel_index >= MAX_ATMOS_CHANNELS {
            return Err(FoldRouteError::InvalidObjectChannelIndex {
                channel_index: self.channel_index,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BedObjectQuotaLedger {
    layout: BedLayoutKind,
    bed_reserved: BTreeSet<usize>,
    objects: BTreeMap<u32, ObjectAllocation>,
    used_object_channels: BTreeSet<usize>,
}

impl BedObjectQuotaLedger {
    pub fn new(layout: BedLayoutKind) -> Self {
        let bed_count = layout.channel_count();
        let bed_reserved = (0..bed_count).collect::<BTreeSet<usize>>();
        Self {
            layout,
            bed_reserved,
            objects: BTreeMap::new(),
            used_object_channels: BTreeSet::new(),
        }
    }

    pub fn layout(&self) -> BedLayoutKind {
        self.layout
    }

    pub fn bed_channel_count(&self) -> usize {
        self.bed_reserved.len()
    }

    pub fn object_count(&self) -> usize {
        self.objects.len()
    }

    pub fn remaining_object_quota(&self) -> usize {
        self.layout
            .max_object_quota()
            .saturating_sub(self.objects.len())
    }

    pub fn total_used_channels(&self) -> usize {
        self.bed_reserved.len() + self.objects.len()
    }

    pub fn occupancy_ratio(&self) -> f64 {
        sanitize_zero(self.total_used_channels() as f64 / MAX_ATMOS_CHANNELS as f64)
    }

    pub fn allocate_object(&mut self, allocation: ObjectAllocation) -> Result<(), FoldRouteError> {
        allocation.validate()?;
        if self.objects.contains_key(&allocation.object_id) {
            return Err(FoldRouteError::DuplicateObjectId {
                object_id: allocation.object_id,
            });
        }
        let max_objects = self.layout.max_object_quota();
        if self.objects.len() >= max_objects {
            return Err(FoldRouteError::ChannelQuotaExceeded {
                requested: self.objects.len() + 1,
                max_allowed: max_objects,
            });
        }
        if self.bed_reserved.contains(&allocation.channel_index)
            || self
                .used_object_channels
                .contains(&allocation.channel_index)
        {
            return Err(FoldRouteError::BedObjectChannelCollision {
                channel_index: allocation.channel_index,
            });
        }
        let normalized = ObjectAllocation {
            x: sanitize_zero(allocation.x),
            y: sanitize_zero(allocation.y),
            z: sanitize_zero(allocation.z),
            spread: sanitize_zero(allocation.spread),
            ..allocation
        };
        self.used_object_channels.insert(normalized.channel_index);
        self.objects.insert(normalized.object_id, normalized);
        Ok(())
    }

    pub fn remove_object(&mut self, object_id: u32) -> Option<ObjectAllocation> {
        let removed = self.objects.remove(&object_id)?;
        self.used_object_channels.remove(&removed.channel_index);
        Some(removed)
    }

    pub fn objects(&self) -> &BTreeMap<u32, ObjectAllocation> {
        &self.objects
    }

    pub fn active_group_counts(&self) -> BTreeMap<u16, usize> {
        let mut counts = BTreeMap::new();
        for allocation in self.objects.values() {
            if !allocation.muted {
                let entry = counts.entry(allocation.group_id).or_insert(0usize);
                *entry += 1;
            }
        }
        counts
    }

    pub fn validate_quota(&self) -> Result<(), FoldRouteError> {
        let max_objects = self.layout.max_object_quota();
        if self.objects.len() > max_objects {
            return Err(FoldRouteError::ChannelQuotaExceeded {
                requested: self.objects.len(),
                max_allowed: max_objects,
            });
        }
        for allocation in self.objects.values() {
            allocation.validate()?;
            if self.bed_reserved.contains(&allocation.channel_index) {
                return Err(FoldRouteError::BedObjectChannelCollision {
                    channel_index: allocation.channel_index,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoldRouteEdge {
    pub source: BedChannelRole,
    pub target: BedChannelRole,
    pub gain_linear: f64,
    pub delay_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoldDownMatrix {
    source_layout: BedLayoutKind,
    target: FoldDownTarget,
    lfe_policy: LfeRoutingPolicy,
    edges: Vec<FoldRouteEdge>,
}

impl FoldDownMatrix {
    pub fn from_edges(
        source_layout: BedLayoutKind,
        target: FoldDownTarget,
        lfe_policy: LfeRoutingPolicy,
        edges: Vec<FoldRouteEdge>,
    ) -> Result<Self, FoldRouteError> {
        let matrix = Self {
            source_layout,
            target,
            lfe_policy,
            edges,
        };
        matrix.validate()?;
        Ok(matrix)
    }

    pub fn build_standard(
        source_layout: BedLayoutKind,
        target: FoldDownTarget,
        lfe_policy: LfeRoutingPolicy,
    ) -> Result<Self, FoldRouteError> {
        if !matches!(target, FoldDownTarget::Binaural20)
            && source_layout.channel_count() < target.channel_count()
        {
            return Err(FoldRouteError::InvalidFoldTarget {
                source_layout,
                target,
            });
        }
        let mut edges = Vec::new();
        for &role in source_layout.channels() {
            match target {
                FoldDownTarget::Stereo20 => push_stereo_edges(role, lfe_policy, &mut edges),
                FoldDownTarget::Binaural20 => push_binaural_edges(role, lfe_policy, &mut edges),
                FoldDownTarget::Surround51 => push_surround_51_edges(role, lfe_policy, &mut edges),
                FoldDownTarget::Atmos712 => push_atmos_712_edges(role, lfe_policy, &mut edges),
            }
        }
        Self::from_edges(source_layout, target, lfe_policy, edges)
    }

    pub fn source_layout(&self) -> BedLayoutKind {
        self.source_layout
    }

    pub fn target(&self) -> FoldDownTarget {
        self.target
    }

    pub fn lfe_policy(&self) -> LfeRoutingPolicy {
        self.lfe_policy
    }

    pub fn edges(&self) -> &[FoldRouteEdge] {
        &self.edges
    }

    pub fn route_count(&self) -> usize {
        self.edges.len()
    }

    pub fn validate(&self) -> Result<(), FoldRouteError> {
        if self.edges.is_empty() {
            return Err(FoldRouteError::EmptyFoldMatrix);
        }
        let mut seen = BTreeSet::new();
        for edge in &self.edges {
            if !seen.insert((edge.source, edge.target)) {
                return Err(FoldRouteError::DuplicateFoldRoute {
                    source: edge.source,
                    target: edge.target,
                });
            }
            if !edge.gain_linear.is_finite() {
                return Err(FoldRouteError::NonFiniteGain {
                    source: edge.source,
                    target: edge.target,
                });
            }
            if !(MIN_GAIN_LINEAR..=MAX_GAIN_LINEAR).contains(&edge.gain_linear) {
                return Err(FoldRouteError::GainOutOfRange {
                    source: edge.source,
                    target: edge.target,
                });
            }
            if !edge.delay_ms.is_finite() || edge.delay_ms < 0.0 {
                return Err(FoldRouteError::InvalidDelayMs {
                    source: edge.source,
                    target: edge.target,
                });
            }
            if edge.source.is_lfe()
                && !edge.target.is_lfe()
                && matches!(self.lfe_policy, LfeRoutingPolicy::MuteInDownmix)
                && edge.gain_linear > 0.0
            {
                return Err(FoldRouteError::LfeDirectFoldForbidden);
            }
        }
        Ok(())
    }

    pub fn target_gain_sums(&self) -> BTreeMap<BedChannelRole, f64> {
        let mut sums = BTreeMap::new();
        for edge in &self.edges {
            let entry = sums.entry(edge.target).or_insert(0.0);
            *entry += edge.gain_linear;
        }
        sums
    }

    pub fn normalize_target_gains(&mut self) {
        let sums = self.target_gain_sums();
        for edge in &mut self.edges {
            if let Some(&sum) = sums.get(&edge.target)
                && sum > MAX_GAIN_LINEAR
                && sum.is_finite()
            {
                edge.gain_linear = sanitize_zero(edge.gain_linear / sum);
            }
        }
    }

    pub fn apply_frame(
        &self,
        input: &BTreeMap<BedChannelRole, f64>,
    ) -> Result<BTreeMap<BedChannelRole, f64>, FoldRouteError> {
        self.validate()?;
        let mut output = BTreeMap::new();
        for edge in &self.edges {
            let sample = input.get(&edge.source).copied().unwrap_or(0.0);
            let clean_sample = if sample.is_finite() { sample } else { 0.0 };
            let entry = output.entry(edge.target).or_insert(0.0);
            *entry = sanitize_zero(*entry + clean_sample * edge.gain_linear);
        }
        Ok(output)
    }

    pub fn deterministic_signature(&self) -> u64 {
        let mut ordered = BTreeMap::new();
        for edge in &self.edges {
            ordered.insert(
                (edge.source, edge.target),
                (edge.gain_linear, edge.delay_ms),
            );
        }
        let mut hash = FNV_OFFSET_BASIS;
        fnv1a_update(&mut hash, &[self.source_layout.layout_code()]);
        fnv1a_update(&mut hash, &[self.target.target_code()]);
        fnv1a_update(&mut hash, &[self.lfe_policy.policy_code()]);
        for ((src, dst), (gain, delay)) in ordered {
            fnv1a_update(&mut hash, &[src.channel_order(), dst.channel_order()]);
            fnv1a_update(&mut hash, &sanitize_zero(gain).to_le_bytes());
            fnv1a_update(&mut hash, &sanitize_zero(delay).to_le_bytes());
        }
        hash
    }
}

fn push_edge(
    edges: &mut Vec<FoldRouteEdge>,
    source: BedChannelRole,
    target: BedChannelRole,
    gain_linear: f64,
    delay_ms: f64,
) {
    edges.push(FoldRouteEdge {
        source,
        target,
        gain_linear: sanitize_zero(gain_linear),
        delay_ms: sanitize_zero(delay_ms),
    });
}

fn push_lfe_stereo_edges(policy: LfeRoutingPolicy, edges: &mut Vec<FoldRouteEdge>) {
    match policy {
        LfeRoutingPolicy::MuteInDownmix => {}
        LfeRoutingPolicy::AttenuateMinus10Db => {
            push_edge(
                edges,
                BedChannelRole::Lfe,
                BedChannelRole::L,
                LFE_MINUS_10_DB * INV_SQRT_2,
                0.0,
            );
            push_edge(
                edges,
                BedChannelRole::Lfe,
                BedChannelRole::R,
                LFE_MINUS_10_DB * INV_SQRT_2,
                0.0,
            );
        }
        LfeRoutingPolicy::PassThroughFiltered => {
            push_edge(
                edges,
                BedChannelRole::Lfe,
                BedChannelRole::L,
                INV_SQRT_2,
                0.0,
            );
            push_edge(
                edges,
                BedChannelRole::Lfe,
                BedChannelRole::R,
                INV_SQRT_2,
                0.0,
            );
        }
    }
}

fn push_stereo_edges(
    role: BedChannelRole,
    lfe_policy: LfeRoutingPolicy,
    edges: &mut Vec<FoldRouteEdge>,
) {
    match role {
        BedChannelRole::L => push_edge(edges, role, BedChannelRole::L, 1.0, 0.0),
        BedChannelRole::R => push_edge(edges, role, BedChannelRole::R, 1.0, 0.0),
        BedChannelRole::C => {
            push_edge(edges, role, BedChannelRole::L, INV_SQRT_2, 0.0);
            push_edge(edges, role, BedChannelRole::R, INV_SQRT_2, 0.0);
        }
        BedChannelRole::Lfe => push_lfe_stereo_edges(lfe_policy, edges),
        BedChannelRole::Ls
        | BedChannelRole::Lrs
        | BedChannelRole::Lw
        | BedChannelRole::Ltf
        | BedChannelRole::Ltm
        | BedChannelRole::Ltr => push_edge(edges, role, BedChannelRole::L, INV_SQRT_2, 0.0),
        BedChannelRole::Rs
        | BedChannelRole::Rrs
        | BedChannelRole::Rw
        | BedChannelRole::Rtf
        | BedChannelRole::Rtm
        | BedChannelRole::Rtr => push_edge(edges, role, BedChannelRole::R, INV_SQRT_2, 0.0),
    }
}

fn push_binaural_edges(
    role: BedChannelRole,
    lfe_policy: LfeRoutingPolicy,
    edges: &mut Vec<FoldRouteEdge>,
) {
    match role {
        BedChannelRole::L => push_edge(edges, role, BedChannelRole::L, 0.9, 0.0),
        BedChannelRole::R => push_edge(edges, role, BedChannelRole::R, 0.9, 0.0),
        BedChannelRole::C => {
            push_edge(edges, role, BedChannelRole::L, INV_SQRT_2, 0.0);
            push_edge(edges, role, BedChannelRole::R, INV_SQRT_2, 0.0);
        }
        BedChannelRole::Lfe => push_lfe_stereo_edges(lfe_policy, edges),
        BedChannelRole::Ls | BedChannelRole::Lrs | BedChannelRole::Lw => {
            push_edge(edges, role, BedChannelRole::L, 0.7, 0.35);
            push_edge(edges, role, BedChannelRole::R, 0.2, 0.75);
        }
        BedChannelRole::Rs | BedChannelRole::Rrs | BedChannelRole::Rw => {
            push_edge(edges, role, BedChannelRole::R, 0.7, 0.35);
            push_edge(edges, role, BedChannelRole::L, 0.2, 0.75);
        }
        BedChannelRole::Ltf | BedChannelRole::Ltm | BedChannelRole::Ltr => {
            push_edge(edges, role, BedChannelRole::L, 0.65, 0.2);
            push_edge(edges, role, BedChannelRole::R, 0.15, 0.6);
        }
        BedChannelRole::Rtf | BedChannelRole::Rtm | BedChannelRole::Rtr => {
            push_edge(edges, role, BedChannelRole::R, 0.65, 0.2);
            push_edge(edges, role, BedChannelRole::L, 0.15, 0.6);
        }
    }
}

fn push_surround_51_edges(
    role: BedChannelRole,
    _lfe_policy: LfeRoutingPolicy,
    edges: &mut Vec<FoldRouteEdge>,
) {
    match role {
        BedChannelRole::L
        | BedChannelRole::R
        | BedChannelRole::C
        | BedChannelRole::Lfe
        | BedChannelRole::Ls
        | BedChannelRole::Rs => push_edge(edges, role, role, 1.0, 0.0),
        BedChannelRole::Lrs => push_edge(edges, role, BedChannelRole::Ls, INV_SQRT_2, 0.0),
        BedChannelRole::Rrs => push_edge(edges, role, BedChannelRole::Rs, INV_SQRT_2, 0.0),
        BedChannelRole::Lw => push_edge(edges, role, BedChannelRole::L, INV_SQRT_2, 0.0),
        BedChannelRole::Rw => push_edge(edges, role, BedChannelRole::R, INV_SQRT_2, 0.0),
        BedChannelRole::Ltf | BedChannelRole::Ltm | BedChannelRole::Ltr => {
            push_edge(edges, role, BedChannelRole::L, INV_SQRT_2, 0.0)
        }
        BedChannelRole::Rtf | BedChannelRole::Rtm | BedChannelRole::Rtr => {
            push_edge(edges, role, BedChannelRole::R, INV_SQRT_2, 0.0)
        }
    }
}

fn push_atmos_712_edges(
    role: BedChannelRole,
    _lfe_policy: LfeRoutingPolicy,
    edges: &mut Vec<FoldRouteEdge>,
) {
    match role {
        BedChannelRole::L
        | BedChannelRole::R
        | BedChannelRole::C
        | BedChannelRole::Lfe
        | BedChannelRole::Ls
        | BedChannelRole::Rs
        | BedChannelRole::Lrs
        | BedChannelRole::Rrs
        | BedChannelRole::Ltm
        | BedChannelRole::Rtm => push_edge(edges, role, role, 1.0, 0.0),
        BedChannelRole::Lw => push_edge(edges, role, BedChannelRole::L, INV_SQRT_2, 0.0),
        BedChannelRole::Rw => push_edge(edges, role, BedChannelRole::R, INV_SQRT_2, 0.0),
        BedChannelRole::Ltf | BedChannelRole::Ltr => {
            push_edge(edges, role, BedChannelRole::Ltm, INV_SQRT_2, 0.0)
        }
        BedChannelRole::Rtf | BedChannelRole::Rtr => {
            push_edge(edges, role, BedChannelRole::Rtm, INV_SQRT_2, 0.0)
        }
    }
}

#[cfg(test)]
mod tests;
