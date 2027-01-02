use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_TRANSITION_DURATION_MS: f64 = 60_000.0;
const MAX_TRANSITION_DELAY_MS: f64 = 30_000.0;
const MAX_HYSTERESIS_BAND: f64 = 0.25;
const DEFAULT_EPSILON: f64 = 1e-6;
const MAX_SNAPSHOTS_IN_BANK: usize = 512;
const MAX_PARAMETERS_PER_SNAPSHOT: usize = 16_384;
const MAX_TRAJECTORY_STEPS: usize = 4_096;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const ALL_CATEGORIES_MASK: u32 = (1_u32 << 10) - 1;

#[derive(Debug, Clone, PartialEq)]
pub enum SnapshotRecallError {
    EmptyIdentifier(&'static str),
    InvalidFiniteValue(&'static str),
    OutOfRange(&'static str, f64, f64, f64),
    EmptyRecallScope,
    DuplicateSnapshotId(String),
    SnapshotNotFound(String),
    TrackNotFound(String),
    ParameterTypeMismatch(String, &'static str, &'static str),
    InvalidTransitionDuration(f64),
    InvalidTransitionDelay(f64),
    InvalidSwitchThreshold(f64),
    InvalidMorphPosition(f64),
    MorphLocked,
    IncompatibleMorphPair(String, String, String),
    RecallSafeConflict(String, String),
    CapacityExceeded(&'static str, usize, usize),
    InvalidStepCount(usize),
    PresetNotFound(String),
}

impl fmt::Display for SnapshotRecallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(field) => write!(f, "标识符「{}」不能为空或空白", field),
            Self::InvalidFiniteValue(field) => write!(f, "数值字段「{}」必须为有限浮点数", field),
            Self::OutOfRange(field, min, max, actual) => {
                write!(
                    f,
                    "字段「{}」超出范围 [{:.4}, {:.4}]，当前值 {:.4}",
                    field, min, max, actual
                )
            }
            Self::EmptyRecallScope => write!(f, "召回作用域掩码为空，未选中任何参数类别或参数键"),
            Self::DuplicateSnapshotId(id) => write!(f, "快照标识「{}」已存在，禁止重复注册", id),
            Self::SnapshotNotFound(id) => write!(f, "未在快照库中找到快照「{}」", id),
            Self::TrackNotFound(id) => write!(f, "快照中未注册目标轨道「{}」", id),
            Self::ParameterTypeMismatch(key, want, got) => {
                write!(f, "参数「{}」类型不匹配：期望{}，实际为{}", key, want, got)
            }
            Self::InvalidTransitionDuration(ms) => {
                write!(
                    f,
                    "平滑淡入时长 {:.2} 毫秒无效，合法范围 0.00–{:.2} 毫秒",
                    ms, MAX_TRANSITION_DURATION_MS
                )
            }
            Self::InvalidTransitionDelay(ms) => {
                write!(
                    f,
                    "过渡延迟时长 {:.2} 毫秒无效，合法范围 0.00–{:.2} 毫秒",
                    ms, MAX_TRANSITION_DELAY_MS
                )
            }
            Self::InvalidSwitchThreshold(th) => {
                write!(f, "离散开关跳变阈值 {:.4} 无效，必须位于 [0.0, 1.0]", th)
            }
            Self::InvalidMorphPosition(pos) => {
                write!(f, "A/B 变体插值位置 {:.4} 无效，必须位于 [0.0, 1.0]", pos)
            }
            Self::MorphLocked => write!(f, "当前 A/B 变体插值已锁定，请先解除锁定"),
            Self::IncompatibleMorphPair(a, b, reason) => {
                write!(
                    f,
                    "快照「{}」与「{}」无法组成有效 A/B 插值对：{}",
                    a, b, reason
                )
            }
            Self::RecallSafeConflict(track, reason) => {
                write!(
                    f,
                    "轨道「{}」的 Recall Safe 保护规则冲突：{}",
                    track, reason
                )
            }
            Self::CapacityExceeded(kind, limit, actual) => {
                write!(f, "集合「{}」数量 {} 超出规范上限 {}", kind, actual, limit)
            }
            Self::InvalidStepCount(steps) => {
                write!(
                    f,
                    "轨迹采样步数 {} 无效，必须在 2 至 {} 之间",
                    steps, MAX_TRAJECTORY_STEPS
                )
            }
            Self::PresetNotFound(name) => write!(f, "未找到召回作用域预设「{}」", name),
        }
    }
}

impl std::error::Error for SnapshotRecallError {}

fn require_non_empty(value: &str, field: &'static str) -> Result<(), SnapshotRecallError> {
    if value.trim().is_empty() {
        return Err(SnapshotRecallError::EmptyIdentifier(field));
    }
    Ok(())
}

fn require_finite_in_range(
    value: f64,
    min: f64,
    max: f64,
    field: &'static str,
) -> Result<(), SnapshotRecallError> {
    if !value.is_finite() {
        return Err(SnapshotRecallError::InvalidFiniteValue(field));
    }
    if value < min || value > max {
        return Err(SnapshotRecallError::OutOfRange(field, min, max, value));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ParameterCategory {
    Fader,
    Pan,
    SendLevel,
    SendEnable,
    PluginParam,
    PluginBypass,
    Mute,
    Solo,
    PhaseInvert,
    Routing,
}

impl ParameterCategory {
    pub fn bit_mask(self) -> u32 {
        match self {
            Self::Fader => 1_u32 << 0,
            Self::Pan => 1_u32 << 1,
            Self::SendLevel => 1_u32 << 2,
            Self::SendEnable => 1_u32 << 3,
            Self::PluginParam => 1_u32 << 4,
            Self::PluginBypass => 1_u32 << 5,
            Self::Mute => 1_u32 << 6,
            Self::Solo => 1_u32 << 7,
            Self::PhaseInvert => 1_u32 << 8,
            Self::Routing => 1_u32 << 9,
        }
    }

    pub fn is_continuous(self) -> bool {
        matches!(
            self,
            Self::Fader | Self::Pan | Self::SendLevel | Self::PluginParam
        )
    }

    pub fn is_discrete(self) -> bool {
        !self.is_continuous()
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Fader => "推子电平",
            Self::Pan => "声像定位",
            Self::SendLevel => "发送电平",
            Self::SendEnable => "发送开关",
            Self::PluginParam => "插件连续参数",
            Self::PluginBypass => "插件旁通开关",
            Self::Mute => "静音开关",
            Self::Solo => "独奏开关",
            Self::PhaseInvert => "极性反转开关",
            Self::Routing => "母线路由选择",
        }
    }

    pub fn all() -> [ParameterCategory; 10] {
        [
            Self::Fader,
            Self::Pan,
            Self::SendLevel,
            Self::SendEnable,
            Self::PluginParam,
            Self::PluginBypass,
            Self::Mute,
            Self::Solo,
            Self::PhaseInvert,
            Self::Routing,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RecallCategoryMask {
    bits: u32,
}

impl RecallCategoryMask {
    pub fn empty() -> Self {
        Self { bits: 0 }
    }

    pub fn all() -> Self {
        Self {
            bits: ALL_CATEGORIES_MASK,
        }
    }

    pub fn from_bits(bits: u32) -> Self {
        Self {
            bits: bits & ALL_CATEGORIES_MASK,
        }
    }

    pub fn bits(self) -> u32 {
        self.bits
    }

    pub fn from_categories(categories: &[ParameterCategory]) -> Self {
        let bits = categories.iter().fold(0_u32, |acc, c| acc | c.bit_mask());
        Self {
            bits: bits & ALL_CATEGORIES_MASK,
        }
    }

    pub fn contains(self, category: ParameterCategory) -> bool {
        (self.bits & category.bit_mask()) != 0
    }

    pub fn insert(&mut self, category: ParameterCategory) {
        self.bits |= category.bit_mask();
    }

    pub fn remove(&mut self, category: ParameterCategory) {
        self.bits &= !category.bit_mask();
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            bits: (self.bits | other.bits) & ALL_CATEGORIES_MASK,
        }
    }

    pub fn intersection(self, other: Self) -> Self {
        Self {
            bits: self.bits & other.bits,
        }
    }

    pub fn difference(self, other: Self) -> Self {
        Self {
            bits: self.bits & !other.bits,
        }
    }

    pub fn is_empty(self) -> bool {
        self.bits == 0
    }

    pub fn count(self) -> usize {
        self.bits.count_ones() as usize
    }

    pub fn categories(self) -> Vec<ParameterCategory> {
        ParameterCategory::all()
            .into_iter()
            .filter(|c| self.contains(*c))
            .collect()
    }

    pub fn continuous_only() -> Self {
        Self::from_categories(&[
            ParameterCategory::Fader,
            ParameterCategory::Pan,
            ParameterCategory::SendLevel,
            ParameterCategory::PluginParam,
        ])
    }

    pub fn discrete_only() -> Self {
        Self::all().difference(Self::continuous_only())
    }

    pub fn levels_and_pan() -> Self {
        Self::from_categories(&[ParameterCategory::Fader, ParameterCategory::Pan])
    }

    pub fn sends_and_plugins() -> Self {
        Self::from_categories(&[
            ParameterCategory::SendLevel,
            ParameterCategory::SendEnable,
            ParameterCategory::PluginParam,
            ParameterCategory::PluginBypass,
        ])
    }

    pub fn mutes_and_routing() -> Self {
        Self::from_categories(&[
            ParameterCategory::Mute,
            ParameterCategory::Solo,
            ParameterCategory::PhaseInvert,
            ParameterCategory::Routing,
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterKey {
    pub track_id: String,
    pub category: ParameterCategory,
    pub slot_index: u16,
    pub param_id: String,
}

impl ParameterKey {
    pub fn new(
        track_id: impl Into<String>,
        category: ParameterCategory,
        slot_index: u16,
        param_id: impl Into<String>,
    ) -> Result<Self, SnapshotRecallError> {
        let key = Self {
            track_id: track_id.into(),
            category,
            slot_index,
            param_id: param_id.into(),
        };
        key.validate()?;
        Ok(key)
    }

    pub fn validate(&self) -> Result<(), SnapshotRecallError> {
        require_non_empty(&self.track_id, "轨道标识")?;
        require_non_empty(&self.param_id, "参数标识")
    }

    pub fn canonical_id(&self) -> String {
        format!(
            "{}::{:?}::{}::{}",
            self.track_id, self.category, self.slot_index, self.param_id
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParameterValue {
    Continuous(f64),
    DiscreteBool(bool),
    DiscreteIndex(u32),
}

impl ParameterValue {
    pub fn kind_name_zh(&self) -> &'static str {
        match self {
            Self::Continuous(_) => "连续浮点参数",
            Self::DiscreteBool(_) => "离散布尔开关",
            Self::DiscreteIndex(_) => "离散索引选项",
        }
    }

    pub fn is_continuous(&self) -> bool {
        matches!(self, Self::Continuous(_))
    }

    pub fn same_variant_as(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Self::Continuous(_), Self::Continuous(_))
                | (Self::DiscreteBool(_), Self::DiscreteBool(_))
                | (Self::DiscreteIndex(_), Self::DiscreteIndex(_))
        )
    }

    pub fn approx_eq(&self, other: &Self, epsilon: f64) -> bool {
        match (self, other) {
            (Self::Continuous(a), Self::Continuous(b)) => (a - b).abs() <= epsilon,
            (Self::DiscreteBool(a), Self::DiscreteBool(b)) => a == b,
            (Self::DiscreteIndex(a), Self::DiscreteIndex(b)) => a == b,
            _ => false,
        }
    }

    pub fn as_continuous(&self) -> Option<f64> {
        match self {
            Self::Continuous(v) => Some(*v),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterDomain {
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub is_decibel_scale: bool,
    pub step_epsilon: f64,
}

impl ParameterDomain {
    fn build(
        min_value: f64,
        max_value: f64,
        default_value: f64,
        is_decibel_scale: bool,
        step_epsilon: f64,
    ) -> Self {
        Self {
            min_value,
            max_value,
            default_value,
            is_decibel_scale,
            step_epsilon,
        }
    }

    pub fn normalized() -> Self {
        Self::build(0.0, 1.0, 0.0, false, DEFAULT_EPSILON)
    }

    pub fn fader_db() -> Self {
        Self::build(-96.0, 12.0, 0.0, true, 1e-4)
    }

    pub fn pan_bipolar() -> Self {
        Self::build(-1.0, 1.0, 0.0, false, 1e-4)
    }

    pub fn discrete_flag() -> Self {
        Self::build(0.0, 1.0, 0.0, false, 0.0)
    }

    pub fn discrete_selector(max_index: u32) -> Self {
        Self::build(0.0, max_index as f64, 0.0, false, 0.0)
    }

    pub fn validate(&self) -> Result<(), SnapshotRecallError> {
        if !self.min_value.is_finite() {
            return Err(SnapshotRecallError::InvalidFiniteValue("参数值域下限"));
        }
        if !self.max_value.is_finite() {
            return Err(SnapshotRecallError::InvalidFiniteValue("参数值域上限"));
        }
        if self.min_value > self.max_value {
            return Err(SnapshotRecallError::OutOfRange(
                "参数值域下限",
                f64::NEG_INFINITY,
                self.max_value,
                self.min_value,
            ));
        }
        require_finite_in_range(
            self.default_value,
            self.min_value,
            self.max_value,
            "参数默认值",
        )?;
        require_finite_in_range(self.step_epsilon, 0.0, 1.0, "参数容差阈值")
    }

    pub fn clamp(&self, value: f64) -> f64 {
        value.clamp(self.min_value, self.max_value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterEntry {
    pub key: ParameterKey,
    pub value: ParameterValue,
    pub domain: ParameterDomain,
}

impl ParameterEntry {
    pub fn new(
        key: ParameterKey,
        value: ParameterValue,
        domain: ParameterDomain,
    ) -> Result<Self, SnapshotRecallError> {
        let entry = Self { key, value, domain };
        entry.validate()?;
        Ok(entry)
    }

    pub fn validate(&self) -> Result<(), SnapshotRecallError> {
        self.key.validate()?;
        self.domain.validate()?;
        if self.key.category.is_continuous() != self.value.is_continuous() {
            let want = if self.key.category.is_continuous() {
                "连续浮点参数"
            } else {
                "离散开关或索引参数"
            };
            return Err(SnapshotRecallError::ParameterTypeMismatch(
                self.key.canonical_id(),
                want,
                self.value.kind_name_zh(),
            ));
        }
        match self.value {
            ParameterValue::Continuous(v) => require_finite_in_range(
                v,
                self.domain.min_value,
                self.domain.max_value,
                "连续参数数值",
            ),
            ParameterValue::DiscreteIndex(idx) => require_finite_in_range(
                idx as f64,
                self.domain.min_value,
                self.domain.max_value,
                "离散索引数值",
            ),
            ParameterValue::DiscreteBool(_) => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackKind {
    Audio,
    Instrument,
    AuxBus,
    VcaGroup,
    MasterBus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackDescriptor {
    pub track_id: String,
    pub display_name: String,
    pub kind: TrackKind,
    pub group_tag: Option<String>,
}

impl TrackDescriptor {
    pub fn new(
        track_id: impl Into<String>,
        display_name: impl Into<String>,
        kind: TrackKind,
        group_tag: Option<String>,
    ) -> Result<Self, SnapshotRecallError> {
        let desc = Self {
            track_id: track_id.into(),
            display_name: display_name.into(),
            kind,
            group_tag,
        };
        desc.validate()?;
        Ok(desc)
    }

    pub fn validate(&self) -> Result<(), SnapshotRecallError> {
        require_non_empty(&self.track_id, "轨道标识")?;
        require_non_empty(&self.display_name, "轨道名称")?;
        if let Some(tag) = &self.group_tag {
            require_non_empty(tag, "轨道分组标签")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerSnapshot {
    pub snapshot_id: String,
    pub name: String,
    pub scene_order: u32,
    pub tracks: BTreeMap<String, TrackDescriptor>,
    pub parameters: BTreeMap<ParameterKey, ParameterEntry>,
}

impl MixerSnapshot {
    pub fn new(
        snapshot_id: impl Into<String>,
        name: impl Into<String>,
        scene_order: u32,
    ) -> Result<Self, SnapshotRecallError> {
        let snap = Self {
            snapshot_id: snapshot_id.into(),
            name: name.into(),
            scene_order,
            tracks: BTreeMap::new(),
            parameters: BTreeMap::new(),
        };
        snap.validate()?;
        Ok(snap)
    }

    pub fn register_track(&mut self, track: TrackDescriptor) -> Result<(), SnapshotRecallError> {
        track.validate()?;
        self.tracks.insert(track.track_id.clone(), track);
        Ok(())
    }

    pub fn upsert_parameter(&mut self, entry: ParameterEntry) -> Result<(), SnapshotRecallError> {
        entry.validate()?;
        if !self.tracks.contains_key(&entry.key.track_id) {
            return Err(SnapshotRecallError::TrackNotFound(entry.key.track_id));
        }
        if !self.parameters.contains_key(&entry.key)
            && self.parameters.len() >= MAX_PARAMETERS_PER_SNAPSHOT
        {
            return Err(SnapshotRecallError::CapacityExceeded(
                "快照参数表",
                MAX_PARAMETERS_PER_SNAPSHOT,
                self.parameters.len() + 1,
            ));
        }
        self.parameters.insert(entry.key.clone(), entry);
        Ok(())
    }

    pub fn get_parameter(&self, key: &ParameterKey) -> Option<&ParameterEntry> {
        self.parameters.get(key)
    }

    pub fn track_parameter_count(&self, track_id: &str) -> usize {
        self.parameters
            .keys()
            .filter(|k| k.track_id == track_id)
            .count()
    }

    pub fn validate(&self) -> Result<(), SnapshotRecallError> {
        require_non_empty(&self.snapshot_id, "快照标识")?;
        require_non_empty(&self.name, "快照名称")?;
        if self.parameters.len() > MAX_PARAMETERS_PER_SNAPSHOT {
            return Err(SnapshotRecallError::CapacityExceeded(
                "快照参数表",
                MAX_PARAMETERS_PER_SNAPSHOT,
                self.parameters.len(),
            ));
        }
        for track in self.tracks.values() {
            track.validate()?;
        }
        for (key, entry) in &self.parameters {
            entry.validate()?;
            if key != &entry.key {
                return Err(SnapshotRecallError::EmptyIdentifier("参数键值一致性"));
            }
            if !self.tracks.contains_key(&key.track_id) {
                return Err(SnapshotRecallError::TrackNotFound(key.track_id.clone()));
            }
        }
        Ok(())
    }

    pub fn fingerprint_fnv1a(&self) -> u64 {
        let mut hash = fnv1a_update_str(FNV_OFFSET_BASIS, &self.snapshot_id);
        hash = fnv1a_update_str(hash, &self.name);
        hash = fnv1a_update_u64(hash, u64::from(self.scene_order));
        for (key, entry) in &self.parameters {
            hash = fnv1a_update_str(hash, &key.canonical_id());
            hash = fnv1a_update_value(hash, &entry.value);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackFilterMode {
    AllTracks,
    IncludeOnly(BTreeSet<String>),
    ExcludeTracks(BTreeSet<String>),
    ByTrackKinds(BTreeSet<TrackKind>),
    ByGroupTags(BTreeSet<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecallScopeFilter {
    pub global_categories: RecallCategoryMask,
    pub track_mode: TrackFilterMode,
    pub track_category_overrides: BTreeMap<String, RecallCategoryMask>,
    pub explicit_include_keys: BTreeSet<ParameterKey>,
    pub explicit_exclude_keys: BTreeSet<ParameterKey>,
}

impl RecallScopeFilter {
    fn with_mask(global_categories: RecallCategoryMask) -> Self {
        Self {
            global_categories,
            track_mode: TrackFilterMode::AllTracks,
            track_category_overrides: BTreeMap::new(),
            explicit_include_keys: BTreeSet::new(),
            explicit_exclude_keys: BTreeSet::new(),
        }
    }

    pub fn full_mix() -> Self {
        Self::with_mask(RecallCategoryMask::all())
    }

    pub fn levels_and_pan_only() -> Self {
        Self::with_mask(RecallCategoryMask::levels_and_pan())
    }

    pub fn sends_and_plugins_only() -> Self {
        Self::with_mask(RecallCategoryMask::sends_and_plugins())
    }

    pub fn mutes_and_routing_only() -> Self {
        Self::with_mask(RecallCategoryMask::mutes_and_routing())
    }

    pub fn set_track_category_override(
        &mut self,
        track_id: impl Into<String>,
        mask: RecallCategoryMask,
    ) -> Result<(), SnapshotRecallError> {
        let id = track_id.into();
        require_non_empty(&id, "轨道标识")?;
        self.track_category_overrides.insert(id, mask);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), SnapshotRecallError> {
        let has_override = self
            .track_category_overrides
            .values()
            .any(|m| !m.is_empty());
        if self.global_categories.is_empty()
            && !has_override
            && self.explicit_include_keys.is_empty()
        {
            return Err(SnapshotRecallError::EmptyRecallScope);
        }
        for key in self
            .explicit_include_keys
            .iter()
            .chain(self.explicit_exclude_keys.iter())
        {
            key.validate()?;
        }
        for track_id in self.track_category_overrides.keys() {
            require_non_empty(track_id, "轨道标识")?;
        }
        Ok(())
    }

    pub fn allows_track(&self, track_id: &str, track: Option<&TrackDescriptor>) -> bool {
        match &self.track_mode {
            TrackFilterMode::AllTracks => true,
            TrackFilterMode::IncludeOnly(ids) => ids.contains(track_id),
            TrackFilterMode::ExcludeTracks(ids) => !ids.contains(track_id),
            TrackFilterMode::ByTrackKinds(kinds) => track.is_some_and(|d| kinds.contains(&d.kind)),
            TrackFilterMode::ByGroupTags(tags) => track
                .and_then(|d| d.group_tag.as_ref())
                .is_some_and(|t| tags.contains(t)),
        }
    }

    pub fn allows_parameter(&self, key: &ParameterKey, track: Option<&TrackDescriptor>) -> bool {
        if self.explicit_exclude_keys.contains(key) {
            return false;
        }
        if self.explicit_include_keys.contains(key) {
            return true;
        }
        if !self.allows_track(&key.track_id, track) {
            return false;
        }
        self.track_category_overrides
            .get(&key.track_id)
            .copied()
            .map_or(self.global_categories, |m| m)
            .contains(key.category)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecallSafePolicy {
    StrictProtect,
    AllowForceOverride,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecallSafeMatchReason {
    ProtectedTrack,
    ProtectedTrackCategory,
    GlobalProtectedCategory,
    ProtectedParameterKey,
}

impl RecallSafeMatchReason {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::ProtectedTrack => "整轨 Recall Safe 保护",
            Self::ProtectedTrackCategory => "轨道类别 Recall Safe 保护",
            Self::GlobalProtectedCategory => "全局类别 Recall Safe 保护",
            Self::ProtectedParameterKey => "单参数 Recall Safe 保护",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecallSafeWhitelist {
    pub enabled: bool,
    pub policy: RecallSafePolicy,
    pub protected_tracks: BTreeSet<String>,
    pub protected_track_categories: BTreeMap<String, RecallCategoryMask>,
    pub global_protected_categories: RecallCategoryMask,
    pub protected_keys: BTreeSet<ParameterKey>,
}

impl RecallSafeWhitelist {
    pub fn new(policy: RecallSafePolicy) -> Self {
        Self {
            enabled: true,
            policy,
            protected_tracks: BTreeSet::new(),
            protected_track_categories: BTreeMap::new(),
            global_protected_categories: RecallCategoryMask::empty(),
            protected_keys: BTreeSet::new(),
        }
    }

    pub fn live_vocal_and_master_preset(
        vocal_track_id: impl Into<String>,
        master_track_id: impl Into<String>,
    ) -> Result<Self, SnapshotRecallError> {
        let mut safe = Self::new(RecallSafePolicy::StrictProtect);
        safe.protect_track(master_track_id)?;
        safe.protect_track_categories(
            vocal_track_id,
            RecallCategoryMask::from_categories(&[
                ParameterCategory::Mute,
                ParameterCategory::Solo,
            ]),
        )?;
        safe.protect_global_categories(RecallCategoryMask::from_categories(&[
            ParameterCategory::Solo,
            ParameterCategory::PhaseInvert,
        ]));
        Ok(safe)
    }

    pub fn protect_track(
        &mut self,
        track_id: impl Into<String>,
    ) -> Result<(), SnapshotRecallError> {
        let id = track_id.into();
        require_non_empty(&id, "轨道标识")?;
        self.protected_tracks.insert(id);
        Ok(())
    }

    pub fn unprotect_track(&mut self, track_id: &str) -> bool {
        self.protected_tracks.remove(track_id)
    }

    pub fn protect_track_categories(
        &mut self,
        track_id: impl Into<String>,
        mask: RecallCategoryMask,
    ) -> Result<(), SnapshotRecallError> {
        let id = track_id.into();
        require_non_empty(&id, "轨道标识")?;
        if mask.is_empty() {
            return Err(SnapshotRecallError::RecallSafeConflict(
                id,
                "保护类别掩码不能为空".to_string(),
            ));
        }
        let merged = self
            .protected_track_categories
            .get(&id)
            .map_or(mask, |m| m.union(mask));
        self.protected_track_categories.insert(id, merged);
        Ok(())
    }

    pub fn protect_global_categories(&mut self, mask: RecallCategoryMask) {
        self.global_protected_categories = self.global_protected_categories.union(mask);
    }

    pub fn protect_key(&mut self, key: ParameterKey) -> Result<(), SnapshotRecallError> {
        key.validate()?;
        self.protected_keys.insert(key);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), SnapshotRecallError> {
        for track_id in &self.protected_tracks {
            require_non_empty(track_id, "轨道标识")?;
        }
        for (track_id, mask) in &self.protected_track_categories {
            require_non_empty(track_id, "轨道标识")?;
            if mask.is_empty() {
                return Err(SnapshotRecallError::RecallSafeConflict(
                    track_id.clone(),
                    "轨道级 Recall Safe 掩码不能为空".to_string(),
                ));
            }
        }
        for key in &self.protected_keys {
            key.validate()?;
        }
        Ok(())
    }

    pub fn protection_reason(
        &self,
        key: &ParameterKey,
        force_override: bool,
    ) -> Option<RecallSafeMatchReason> {
        if !self.enabled || (force_override && self.policy == RecallSafePolicy::AllowForceOverride)
        {
            return None;
        }
        if self.protected_tracks.contains(&key.track_id) {
            return Some(RecallSafeMatchReason::ProtectedTrack);
        }
        if self.protected_keys.contains(key) {
            return Some(RecallSafeMatchReason::ProtectedParameterKey);
        }
        if self
            .protected_track_categories
            .get(&key.track_id)
            .is_some_and(|m| m.contains(key.category))
        {
            return Some(RecallSafeMatchReason::ProtectedTrackCategory);
        }
        if self.global_protected_categories.contains(key.category) {
            return Some(RecallSafeMatchReason::GlobalProtectedCategory);
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    Smoothstep,
    ExponentialIn,
    ExponentialOut,
    SCurve,
    LogarithmicFader,
}

impl CrossfadeCurve {
    pub fn evaluate(self, raw_progress: f64) -> f64 {
        let t = raw_progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EqualPower => (t * core::f64::consts::FRAC_PI_2).sin(),
            Self::Smoothstep => t * t * (3.0 - 2.0 * t),
            Self::ExponentialIn => t.powf(2.5),
            Self::ExponentialOut => 1.0 - (1.0 - t).powf(2.5),
            Self::SCurve => 0.5 * (1.0 - (core::f64::consts::PI * t).cos()),
            Self::LogarithmicFader => (1.0 + 9.0 * t).ln() / 10.0_f64.ln(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DiscreteSwitchTiming {
    AtStart,
    AtMidpoint,
    AtEnd,
    AtThreshold(f64),
    HoldSource,
}

impl DiscreteSwitchTiming {
    pub fn validate(self) -> Result<(), SnapshotRecallError> {
        if let Self::AtThreshold(th) = self
            && (!th.is_finite() || !(0.0..=1.0).contains(&th))
        {
            return Err(SnapshotRecallError::InvalidSwitchThreshold(th));
        }
        Ok(())
    }

    pub fn switch_point_ratio(self) -> Option<f64> {
        match self {
            Self::AtStart => Some(0.0),
            Self::AtMidpoint => Some(0.5),
            Self::AtEnd => Some(1.0),
            Self::AtThreshold(th) => Some(th.clamp(0.0, 1.0)),
            Self::HoldSource => None,
        }
    }

    pub fn should_switch(self, progress: f64) -> bool {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::AtStart => true,
            Self::AtMidpoint => t >= 0.5,
            Self::AtEnd => t >= 1.0,
            Self::AtThreshold(th) => t >= th,
            Self::HoldSource => false,
        }
    }

    pub fn should_switch_with_hysteresis(
        self,
        progress: f64,
        currently_target: bool,
        hysteresis: f64,
    ) -> bool {
        let t = progress.clamp(0.0, 1.0);
        let half = (hysteresis * 0.5).clamp(0.0, MAX_HYSTERESIS_BAND * 0.5);
        match self {
            Self::AtStart => t > 0.0 || currently_target,
            Self::AtEnd => t >= 1.0,
            Self::HoldSource => false,
            Self::AtMidpoint => {
                if currently_target {
                    t >= (0.5 - half).max(0.0)
                } else {
                    t >= (0.5 + half).min(1.0)
                }
            }
            Self::AtThreshold(th) => {
                if currently_target {
                    t >= (th - half).max(0.0)
                } else {
                    t >= (th + half).min(1.0)
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CategoryTransitionOverride {
    pub duration_ms: f64,
    pub delay_ms: f64,
    pub curve: CrossfadeCurve,
    pub discrete_timing: Option<DiscreteSwitchTiming>,
}

impl CategoryTransitionOverride {
    pub fn validate(&self) -> Result<(), SnapshotRecallError> {
        if !self.duration_ms.is_finite()
            || !(0.0..=MAX_TRANSITION_DURATION_MS).contains(&self.duration_ms)
        {
            return Err(SnapshotRecallError::InvalidTransitionDuration(
                self.duration_ms,
            ));
        }
        if !self.delay_ms.is_finite() || !(0.0..=MAX_TRANSITION_DELAY_MS).contains(&self.delay_ms) {
            return Err(SnapshotRecallError::InvalidTransitionDelay(self.delay_ms));
        }
        if let Some(timing) = self.discrete_timing {
            timing.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionConfig {
    pub default_duration_ms: f64,
    pub default_curve: CrossfadeCurve,
    pub default_discrete_timing: DiscreteSwitchTiming,
    pub category_overrides: BTreeMap<ParameterCategory, CategoryTransitionOverride>,
    pub force_override_recall_safe: bool,
    pub epsilon: f64,
}

impl TransitionConfig {
    pub fn instant() -> Self {
        Self {
            default_duration_ms: 0.0,
            default_curve: CrossfadeCurve::Linear,
            default_discrete_timing: DiscreteSwitchTiming::AtStart,
            category_overrides: BTreeMap::new(),
            force_override_recall_safe: false,
            epsilon: DEFAULT_EPSILON,
        }
    }

    pub fn smooth_default(duration_ms: f64) -> Result<Self, SnapshotRecallError> {
        let cfg = Self {
            default_duration_ms: duration_ms,
            default_curve: CrossfadeCurve::Smoothstep,
            default_discrete_timing: DiscreteSwitchTiming::AtMidpoint,
            category_overrides: BTreeMap::new(),
            force_override_recall_safe: false,
            epsilon: DEFAULT_EPSILON,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn set_category_override(
        &mut self,
        category: ParameterCategory,
        override_cfg: CategoryTransitionOverride,
    ) -> Result<(), SnapshotRecallError> {
        override_cfg.validate()?;
        self.category_overrides.insert(category, override_cfg);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), SnapshotRecallError> {
        if !self.default_duration_ms.is_finite()
            || !(0.0..=MAX_TRANSITION_DURATION_MS).contains(&self.default_duration_ms)
        {
            return Err(SnapshotRecallError::InvalidTransitionDuration(
                self.default_duration_ms,
            ));
        }
        self.default_discrete_timing.validate()?;
        require_finite_in_range(self.epsilon, 0.0, 1.0, "比较容差")?;
        for ov in self.category_overrides.values() {
            ov.validate()?;
        }
        Ok(())
    }

    pub fn effective_duration_ms(&self, category: ParameterCategory) -> f64 {
        self.category_overrides
            .get(&category)
            .map_or(self.default_duration_ms, |o| o.duration_ms)
    }

    pub fn effective_delay_ms(&self, category: ParameterCategory) -> f64 {
        self.category_overrides
            .get(&category)
            .map_or(0.0, |o| o.delay_ms)
    }

    pub fn effective_curve(&self, category: ParameterCategory) -> CrossfadeCurve {
        self.category_overrides
            .get(&category)
            .map_or(self.default_curve, |o| o.curve)
    }

    pub fn effective_discrete_timing(&self, category: ParameterCategory) -> DiscreteSwitchTiming {
        self.category_overrides
            .get(&category)
            .and_then(|o| o.discrete_timing)
            .map_or(self.default_discrete_timing, |t| t)
    }

    pub fn total_transition_span_ms(&self) -> f64 {
        self.category_overrides
            .values()
            .fold(self.default_duration_ms, |acc, o| {
                acc.max(o.delay_ms + o.duration_ms)
            })
    }

    pub fn normalized_progress_at(&self, category: ParameterCategory, elapsed_ms: f64) -> f64 {
        let delay = self.effective_delay_ms(category);
        let duration = self.effective_duration_ms(category);
        if elapsed_ms < delay {
            0.0
        } else if duration <= 0.0 {
            1.0
        } else {
            ((elapsed_ms - delay) / duration).clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffEntryStatus {
    WillApplyContinuous,
    WillApplyDiscrete,
    BlockedByScope,
    ProtectedByRecallSafe(RecallSafeMatchReason),
    Unchanged,
    MissingInTarget,
    MissingInSource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterDiffEntry {
    pub key: ParameterKey,
    pub source_value: Option<ParameterValue>,
    pub target_value: Option<ParameterValue>,
    pub status: DiffEntryStatus,
    pub continuous_delta: Option<f64>,
    pub effective_duration_ms: f64,
    pub effective_delay_ms: f64,
    pub discrete_switch_at_ms: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackDiffSummary {
    pub track_id: String,
    pub will_apply_count: usize,
    pub blocked_by_scope_count: usize,
    pub protected_safe_count: usize,
    pub unchanged_count: usize,
    pub max_continuous_delta: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotDiffPreview {
    pub source_snapshot_id: String,
    pub target_snapshot_id: String,
    pub entries: Vec<ParameterDiffEntry>,
    pub track_summaries: BTreeMap<String, TrackDiffSummary>,
    pub total_will_apply: usize,
    pub total_blocked_by_scope: usize,
    pub total_protected_by_safe: usize,
    pub total_unchanged: usize,
    pub total_missing_in_target: usize,
    pub total_missing_in_source: usize,
    pub estimated_total_duration_ms: f64,
    pub preview_digest: u64,
}

pub fn compute_snapshot_diff_preview(
    source: &MixerSnapshot,
    target: &MixerSnapshot,
    scope: &RecallScopeFilter,
    safe_whitelist: &RecallSafeWhitelist,
    transition: &TransitionConfig,
) -> Result<SnapshotDiffPreview, SnapshotRecallError> {
    source.validate()?;
    target.validate()?;
    scope.validate()?;
    safe_whitelist.validate()?;
    transition.validate()?;

    let mut all_keys = BTreeSet::new();
    for key in source.parameters.keys().chain(target.parameters.keys()) {
        all_keys.insert(key.clone());
    }

    let mut entries = Vec::with_capacity(all_keys.len());
    let mut track_summaries: BTreeMap<String, TrackDiffSummary> = BTreeMap::new();
    let mut total_will_apply = 0_usize;
    let mut total_blocked_by_scope = 0_usize;
    let mut total_protected_by_safe = 0_usize;
    let mut total_unchanged = 0_usize;
    let mut total_missing_in_target = 0_usize;
    let mut total_missing_in_source = 0_usize;
    let mut estimated_total_duration_ms = 0.0_f64;
    let mut digest = fnv1a_update_str(
        fnv1a_update_str(FNV_OFFSET_BASIS, &source.snapshot_id),
        &target.snapshot_id,
    );

    for key in all_keys {
        let src_entry = source.parameters.get(&key);
        let dst_entry = target.parameters.get(&key);
        let track_desc = target
            .tracks
            .get(&key.track_id)
            .or_else(|| source.tracks.get(&key.track_id));
        let duration_ms = transition.effective_duration_ms(key.category);
        let delay_ms = transition.effective_delay_ms(key.category);

        let (status, continuous_delta, discrete_switch_at_ms) = match (src_entry, dst_entry) {
            (Some(s), Some(t)) => {
                if !s.value.same_variant_as(&t.value) {
                    return Err(SnapshotRecallError::ParameterTypeMismatch(
                        key.canonical_id(),
                        s.value.kind_name_zh(),
                        t.value.kind_name_zh(),
                    ));
                }
                let eps = transition.epsilon.max(s.domain.step_epsilon);
                let delta = match (&s.value, &t.value) {
                    (ParameterValue::Continuous(a), ParameterValue::Continuous(b)) => Some(b - a),
                    _ => None,
                };
                if s.value.approx_eq(&t.value, eps) {
                    total_unchanged += 1;
                    (DiffEntryStatus::Unchanged, delta, None)
                } else if !scope.allows_parameter(&key, track_desc) {
                    total_blocked_by_scope += 1;
                    (DiffEntryStatus::BlockedByScope, delta, None)
                } else if let Some(reason) =
                    safe_whitelist.protection_reason(&key, transition.force_override_recall_safe)
                {
                    total_protected_by_safe += 1;
                    (DiffEntryStatus::ProtectedByRecallSafe(reason), delta, None)
                } else {
                    total_will_apply += 1;
                    estimated_total_duration_ms =
                        estimated_total_duration_ms.max(delay_ms + duration_ms);
                    if key.category.is_continuous() {
                        (DiffEntryStatus::WillApplyContinuous, delta, None)
                    } else {
                        let switch_ms = transition
                            .effective_discrete_timing(key.category)
                            .switch_point_ratio()
                            .map(|r| delay_ms + duration_ms * r);
                        (DiffEntryStatus::WillApplyDiscrete, delta, switch_ms)
                    }
                }
            }
            (Some(_), None) => {
                total_missing_in_target += 1;
                (DiffEntryStatus::MissingInTarget, None, None)
            }
            (None, Some(_)) => {
                total_missing_in_source += 1;
                (DiffEntryStatus::MissingInSource, None, None)
            }
            (None, None) => continue,
        };

        let summary = track_summaries
            .entry(key.track_id.clone())
            .or_insert_with(|| TrackDiffSummary {
                track_id: key.track_id.clone(),
                will_apply_count: 0,
                blocked_by_scope_count: 0,
                protected_safe_count: 0,
                unchanged_count: 0,
                max_continuous_delta: 0.0,
            });
        match status {
            DiffEntryStatus::WillApplyContinuous | DiffEntryStatus::WillApplyDiscrete => {
                summary.will_apply_count += 1;
                if let Some(d) = continuous_delta {
                    summary.max_continuous_delta = summary.max_continuous_delta.max(d.abs());
                }
            }
            DiffEntryStatus::BlockedByScope => summary.blocked_by_scope_count += 1,
            DiffEntryStatus::ProtectedByRecallSafe(_) => summary.protected_safe_count += 1,
            DiffEntryStatus::Unchanged => summary.unchanged_count += 1,
            DiffEntryStatus::MissingInTarget | DiffEntryStatus::MissingInSource => {}
        }

        digest = fnv1a_update_u64(
            fnv1a_update_str(digest, &key.canonical_id()),
            diff_status_code(status),
        );
        entries.push(ParameterDiffEntry {
            key,
            source_value: src_entry.map(|e| e.value.clone()),
            target_value: dst_entry.map(|e| e.value.clone()),
            status,
            continuous_delta,
            effective_duration_ms: duration_ms,
            effective_delay_ms: delay_ms,
            discrete_switch_at_ms,
        });
    }

    Ok(SnapshotDiffPreview {
        source_snapshot_id: source.snapshot_id.clone(),
        target_snapshot_id: target.snapshot_id.clone(),
        entries,
        track_summaries,
        total_will_apply,
        total_blocked_by_scope,
        total_protected_by_safe,
        total_unchanged,
        total_missing_in_target,
        total_missing_in_source,
        estimated_total_duration_ms,
        preview_digest: digest,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecallTimelineSample {
    pub elapsed_ms: f64,
    pub overall_progress: f64,
    pub is_complete: bool,
    pub values: BTreeMap<ParameterKey, ParameterValue>,
    pub switched_discrete_keys: BTreeSet<ParameterKey>,
    pub skipped_safe_keys: BTreeSet<ParameterKey>,
    pub skipped_scope_keys: BTreeSet<ParameterKey>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecallSession {
    source: MixerSnapshot,
    target: MixerSnapshot,
    scope: RecallScopeFilter,
    safe_whitelist: RecallSafeWhitelist,
    transition: TransitionConfig,
    elapsed_ms: f64,
    completed: bool,
}

impl RecallSession {
    pub fn new(
        source: MixerSnapshot,
        target: MixerSnapshot,
        scope: RecallScopeFilter,
        safe_whitelist: RecallSafeWhitelist,
        transition: TransitionConfig,
    ) -> Result<Self, SnapshotRecallError> {
        let _ =
            compute_snapshot_diff_preview(&source, &target, &scope, &safe_whitelist, &transition)?;
        Ok(Self {
            source,
            target,
            scope,
            safe_whitelist,
            transition,
            elapsed_ms: 0.0,
            completed: false,
        })
    }

    pub fn elapsed_ms(&self) -> f64 {
        self.elapsed_ms
    }

    pub fn is_completed(&self) -> bool {
        self.completed
    }

    pub fn diff_preview(&self) -> Result<SnapshotDiffPreview, SnapshotRecallError> {
        compute_snapshot_diff_preview(
            &self.source,
            &self.target,
            &self.scope,
            &self.safe_whitelist,
            &self.transition,
        )
    }

    pub fn evaluate_at_ms(
        &self,
        elapsed_ms: f64,
    ) -> Result<RecallTimelineSample, SnapshotRecallError> {
        require_finite_in_range(
            elapsed_ms,
            0.0,
            MAX_TRANSITION_DURATION_MS + MAX_TRANSITION_DELAY_MS,
            "已流逝时间(毫秒)",
        )?;
        let total_span = self.transition.total_transition_span_ms();
        let overall_progress = if total_span <= 0.0 {
            1.0
        } else {
            (elapsed_ms / total_span).clamp(0.0, 1.0)
        };
        let is_complete = elapsed_ms >= total_span;

        let mut values = BTreeMap::new();
        let mut switched_discrete_keys = BTreeSet::new();
        let mut skipped_safe_keys = BTreeSet::new();
        let mut skipped_scope_keys = BTreeSet::new();

        for (key, src_entry) in &self.source.parameters {
            let track_desc = self
                .target
                .tracks
                .get(&key.track_id)
                .or_else(|| self.source.tracks.get(&key.track_id));
            let Some(dst_entry) = self.target.parameters.get(key) else {
                values.insert(key.clone(), src_entry.value.clone());
                continue;
            };
            if !self.scope.allows_parameter(key, track_desc) {
                skipped_scope_keys.insert(key.clone());
                values.insert(key.clone(), src_entry.value.clone());
                continue;
            }
            if self
                .safe_whitelist
                .protection_reason(key, self.transition.force_override_recall_safe)
                .is_some()
            {
                skipped_safe_keys.insert(key.clone());
                values.insert(key.clone(), src_entry.value.clone());
                continue;
            }

            let raw_progress = self
                .transition
                .normalized_progress_at(key.category, elapsed_ms);
            match (&src_entry.value, &dst_entry.value) {
                (ParameterValue::Continuous(a), ParameterValue::Continuous(b)) => {
                    let shaped = self
                        .transition
                        .effective_curve(key.category)
                        .evaluate(raw_progress);
                    values.insert(
                        key.clone(),
                        ParameterValue::Continuous(dst_entry.domain.clamp(a + (b - a) * shaped)),
                    );
                }
                (src_val, dst_val) => {
                    if self
                        .transition
                        .effective_discrete_timing(key.category)
                        .should_switch(raw_progress)
                    {
                        if src_val != dst_val {
                            switched_discrete_keys.insert(key.clone());
                        }
                        values.insert(key.clone(), dst_val.clone());
                    } else {
                        values.insert(key.clone(), src_val.clone());
                    }
                }
            }
        }

        Ok(RecallTimelineSample {
            elapsed_ms,
            overall_progress,
            is_complete,
            values,
            switched_discrete_keys,
            skipped_safe_keys,
            skipped_scope_keys,
        })
    }

    pub fn advance_ms(
        &mut self,
        delta_ms: f64,
    ) -> Result<RecallTimelineSample, SnapshotRecallError> {
        require_finite_in_range(
            delta_ms,
            0.0,
            MAX_TRANSITION_DURATION_MS,
            "步进时间增量(毫秒)",
        )?;
        self.elapsed_ms += delta_ms;
        let sample = self.evaluate_at_ms(self.elapsed_ms)?;
        if sample.is_complete {
            self.completed = true;
        }
        Ok(sample)
    }

    pub fn sample_trajectory(
        &self,
        steps: usize,
    ) -> Result<Vec<RecallTimelineSample>, SnapshotRecallError> {
        if !(2..=MAX_TRAJECTORY_STEPS).contains(&steps) {
            return Err(SnapshotRecallError::InvalidStepCount(steps));
        }
        let total_span = self.transition.total_transition_span_ms();
        let denom = (steps - 1) as f64;
        (0..steps)
            .map(|i| self.evaluate_at_ms(total_span * (i as f64 / denom)))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AbMorphSlot {
    SlotA,
    SlotB,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AbMorphConfig {
    pub curve: CrossfadeCurve,
    pub discrete_timing: DiscreteSwitchTiming,
    pub discrete_hysteresis: f64,
    pub respect_recall_scope: bool,
    pub respect_recall_safe: bool,
    pub force_override_recall_safe: bool,
    pub track_morph_weights: BTreeMap<String, f64>,
}

impl AbMorphConfig {
    pub fn default_config() -> Self {
        Self {
            curve: CrossfadeCurve::Smoothstep,
            discrete_timing: DiscreteSwitchTiming::AtMidpoint,
            discrete_hysteresis: 0.06,
            respect_recall_scope: true,
            respect_recall_safe: true,
            force_override_recall_safe: false,
            track_morph_weights: BTreeMap::new(),
        }
    }

    pub fn set_track_weight(
        &mut self,
        track_id: impl Into<String>,
        weight: f64,
    ) -> Result<(), SnapshotRecallError> {
        let id = track_id.into();
        require_non_empty(&id, "轨道标识")?;
        require_finite_in_range(weight, 0.0, 1.0, "轨道插值权重")?;
        self.track_morph_weights.insert(id, weight);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), SnapshotRecallError> {
        self.discrete_timing.validate()?;
        require_finite_in_range(
            self.discrete_hysteresis,
            0.0,
            MAX_HYSTERESIS_BAND,
            "离散开关滞回带宽",
        )?;
        for (track_id, weight) in &self.track_morph_weights {
            require_non_empty(track_id, "轨道标识")?;
            require_finite_in_range(*weight, 0.0, 1.0, "轨道插值权重")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AbMorphEvaluation {
    pub position: f64,
    pub shaped_factor: f64,
    pub values: BTreeMap<ParameterKey, ParameterValue>,
    pub morphed_continuous_count: usize,
    pub active_b_discrete_count: usize,
    pub protected_safe_count: usize,
    pub blocked_scope_count: usize,
    pub digest: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AbMorphState {
    snapshot_a: MixerSnapshot,
    snapshot_b: MixerSnapshot,
    baseline: MixerSnapshot,
    scope: RecallScopeFilter,
    safe_whitelist: RecallSafeWhitelist,
    config: AbMorphConfig,
    position: f64,
    locked: bool,
    last_discrete_from_b: BTreeMap<ParameterKey, bool>,
}

impl AbMorphState {
    pub fn new(
        snapshot_a: MixerSnapshot,
        snapshot_b: MixerSnapshot,
        baseline: MixerSnapshot,
        scope: RecallScopeFilter,
        safe_whitelist: RecallSafeWhitelist,
        config: AbMorphConfig,
    ) -> Result<Self, SnapshotRecallError> {
        snapshot_a.validate()?;
        snapshot_b.validate()?;
        baseline.validate()?;
        scope.validate()?;
        safe_whitelist.validate()?;
        config.validate()?;

        let mut shared_count = 0_usize;
        for (key, ea) in &snapshot_a.parameters {
            if let Some(eb) = snapshot_b.parameters.get(key) {
                if !ea.value.same_variant_as(&eb.value) {
                    return Err(SnapshotRecallError::IncompatibleMorphPair(
                        snapshot_a.snapshot_id.clone(),
                        snapshot_b.snapshot_id.clone(),
                        format!("参数「{}」值类型不一致", key.canonical_id()),
                    ));
                }
                shared_count += 1;
            }
        }
        if shared_count == 0 {
            return Err(SnapshotRecallError::IncompatibleMorphPair(
                snapshot_a.snapshot_id.clone(),
                snapshot_b.snapshot_id.clone(),
                "两个快照之间不存在公共参数键".to_string(),
            ));
        }
        Ok(Self {
            snapshot_a,
            snapshot_b,
            baseline,
            scope,
            safe_whitelist,
            config,
            position: 0.0,
            locked: false,
            last_discrete_from_b: BTreeMap::new(),
        })
    }

    pub fn position(&self) -> f64 {
        self.position
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn slot_snapshot(&self, slot: AbMorphSlot) -> &MixerSnapshot {
        match slot {
            AbMorphSlot::SlotA => &self.snapshot_a,
            AbMorphSlot::SlotB => &self.snapshot_b,
        }
    }

    pub fn set_position(
        &mut self,
        position: f64,
    ) -> Result<AbMorphEvaluation, SnapshotRecallError> {
        if self.locked {
            return Err(SnapshotRecallError::MorphLocked);
        }
        if !position.is_finite() || !(0.0..=1.0).contains(&position) {
            return Err(SnapshotRecallError::InvalidMorphPosition(position));
        }
        self.position = position;
        self.evaluate_internal(true)
    }

    pub fn evaluate(&self) -> Result<AbMorphEvaluation, SnapshotRecallError> {
        let mut temp = self.clone();
        temp.evaluate_internal(false)
    }

    pub fn swap_a_b(&mut self) -> Result<AbMorphEvaluation, SnapshotRecallError> {
        if self.locked {
            return Err(SnapshotRecallError::MorphLocked);
        }
        core::mem::swap(&mut self.snapshot_a, &mut self.snapshot_b);
        self.position = 1.0 - self.position;
        for flag in self.last_discrete_from_b.values_mut() {
            *flag = !*flag;
        }
        self.evaluate_internal(true)
    }

    pub fn copy_slot(
        &mut self,
        from: AbMorphSlot,
        to: AbMorphSlot,
    ) -> Result<(), SnapshotRecallError> {
        if self.locked {
            return Err(SnapshotRecallError::MorphLocked);
        }
        match (from, to) {
            (AbMorphSlot::SlotA, AbMorphSlot::SlotB) => self.snapshot_b = self.snapshot_a.clone(),
            (AbMorphSlot::SlotB, AbMorphSlot::SlotA) => self.snapshot_a = self.snapshot_b.clone(),
            _ => {}
        }
        Ok(())
    }

    pub fn preview_a_to_b_diff(&self) -> Result<SnapshotDiffPreview, SnapshotRecallError> {
        let transition = TransitionConfig {
            default_duration_ms: 0.0,
            default_curve: self.config.curve,
            default_discrete_timing: self.config.discrete_timing,
            category_overrides: BTreeMap::new(),
            force_override_recall_safe: self.config.force_override_recall_safe,
            epsilon: DEFAULT_EPSILON,
        };
        compute_snapshot_diff_preview(
            &self.snapshot_a,
            &self.snapshot_b,
            &self.scope,
            &self.safe_whitelist,
            &transition,
        )
    }

    pub fn capture_morphed_snapshot(
        &self,
        new_id: impl Into<String>,
        new_name: impl Into<String>,
        scene_order: u32,
    ) -> Result<MixerSnapshot, SnapshotRecallError> {
        let eval = self.evaluate()?;
        let mut captured = MixerSnapshot::new(new_id, new_name, scene_order)?;
        for track in self
            .baseline
            .tracks
            .values()
            .chain(self.snapshot_a.tracks.values())
            .chain(self.snapshot_b.tracks.values())
        {
            captured.register_track(track.clone())?;
        }
        for (key, value) in eval.values {
            let domain = match self
                .snapshot_b
                .parameters
                .get(&key)
                .or_else(|| self.snapshot_a.parameters.get(&key))
                .or_else(|| self.baseline.parameters.get(&key))
            {
                Some(entry) => entry.domain.clone(),
                None => ParameterDomain::normalized(),
            };
            captured.upsert_parameter(ParameterEntry::new(key, value, domain)?)?;
        }
        Ok(captured)
    }

    fn evaluate_internal(
        &mut self,
        commit_hysteresis: bool,
    ) -> Result<AbMorphEvaluation, SnapshotRecallError> {
        let shaped_factor = self.config.curve.evaluate(self.position);
        let mut all_keys = BTreeSet::new();
        for key in self
            .baseline
            .parameters
            .keys()
            .chain(self.snapshot_a.parameters.keys())
            .chain(self.snapshot_b.parameters.keys())
        {
            all_keys.insert(key.clone());
        }

        let mut values = BTreeMap::new();
        let mut morphed_continuous_count = 0_usize;
        let mut active_b_discrete_count = 0_usize;
        let mut protected_safe_count = 0_usize;
        let mut blocked_scope_count = 0_usize;
        let mut digest = fnv1a_update_u64(FNV_OFFSET_BASIS, self.position.to_bits());

        for key in all_keys {
            let track_desc = self
                .snapshot_b
                .tracks
                .get(&key.track_id)
                .or_else(|| self.snapshot_a.tracks.get(&key.track_id))
                .or_else(|| self.baseline.tracks.get(&key.track_id));

            if self.config.respect_recall_scope && !self.scope.allows_parameter(&key, track_desc) {
                blocked_scope_count += 1;
                if let Some(base) = self.baseline.parameters.get(&key) {
                    values.insert(key, base.value.clone());
                }
                continue;
            }
            if self.config.respect_recall_safe
                && self
                    .safe_whitelist
                    .protection_reason(&key, self.config.force_override_recall_safe)
                    .is_some()
            {
                protected_safe_count += 1;
                if let Some(base) = self.baseline.parameters.get(&key) {
                    values.insert(key, base.value.clone());
                }
                continue;
            }

            let weight = self
                .config
                .track_morph_weights
                .get(&key.track_id)
                .copied()
                .map_or(1.0, |w| w);
            let effective_pos = (self.position * weight).clamp(0.0, 1.0);
            let effective_shaped = self.config.curve.evaluate(effective_pos);

            let chosen = match (
                self.snapshot_a.parameters.get(&key),
                self.snapshot_b.parameters.get(&key),
            ) {
                (Some(ea), Some(eb)) => match (&ea.value, &eb.value) {
                    (ParameterValue::Continuous(a), ParameterValue::Continuous(b)) => {
                        morphed_continuous_count += 1;
                        ParameterValue::Continuous(eb.domain.clamp(a + (b - a) * effective_shaped))
                    }
                    (va, vb) => {
                        let prev_b = self
                            .last_discrete_from_b
                            .get(&key)
                            .copied()
                            .map_or(false, |v| v);
                        let use_b = self.config.discrete_timing.should_switch_with_hysteresis(
                            effective_pos,
                            prev_b,
                            self.config.discrete_hysteresis,
                        );
                        if commit_hysteresis {
                            self.last_discrete_from_b.insert(key.clone(), use_b);
                        }
                        if use_b {
                            active_b_discrete_count += 1;
                            vb.clone()
                        } else {
                            va.clone()
                        }
                    }
                },
                (Some(ea), None) => ea.value.clone(),
                (None, Some(eb)) => eb.value.clone(),
                (None, None) => continue,
            };
            digest = fnv1a_update_value(fnv1a_update_str(digest, &key.canonical_id()), &chosen);
            values.insert(key, chosen);
        }

        Ok(AbMorphEvaluation {
            position: self.position,
            shaped_factor,
            values,
            morphed_continuous_count,
            active_b_discrete_count,
            protected_safe_count,
            blocked_scope_count,
            digest,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotBank {
    snapshots: BTreeMap<String, MixerSnapshot>,
    scope_presets: BTreeMap<String, RecallScopeFilter>,
    active_safe_whitelist: RecallSafeWhitelist,
}

impl SnapshotBank {
    pub fn new(active_safe_whitelist: RecallSafeWhitelist) -> Result<Self, SnapshotRecallError> {
        active_safe_whitelist.validate()?;
        let mut scope_presets = BTreeMap::new();
        scope_presets.insert("全混音召回".to_string(), RecallScopeFilter::full_mix());
        scope_presets.insert(
            "仅推子与声像".to_string(),
            RecallScopeFilter::levels_and_pan_only(),
        );
        scope_presets.insert(
            "仅发送与插件".to_string(),
            RecallScopeFilter::sends_and_plugins_only(),
        );
        scope_presets.insert(
            "仅静音与路由".to_string(),
            RecallScopeFilter::mutes_and_routing_only(),
        );
        Ok(Self {
            snapshots: BTreeMap::new(),
            scope_presets,
            active_safe_whitelist,
        })
    }

    pub fn register_snapshot(
        &mut self,
        snapshot: MixerSnapshot,
    ) -> Result<(), SnapshotRecallError> {
        snapshot.validate()?;
        if self.snapshots.contains_key(&snapshot.snapshot_id) {
            return Err(SnapshotRecallError::DuplicateSnapshotId(
                snapshot.snapshot_id,
            ));
        }
        if self.snapshots.len() >= MAX_SNAPSHOTS_IN_BANK {
            return Err(SnapshotRecallError::CapacityExceeded(
                "快照库容量",
                MAX_SNAPSHOTS_IN_BANK,
                self.snapshots.len() + 1,
            ));
        }
        self.snapshots
            .insert(snapshot.snapshot_id.clone(), snapshot);
        Ok(())
    }

    pub fn remove_snapshot(
        &mut self,
        snapshot_id: &str,
    ) -> Result<MixerSnapshot, SnapshotRecallError> {
        self.snapshots
            .remove(snapshot_id)
            .ok_or_else(|| SnapshotRecallError::SnapshotNotFound(snapshot_id.to_string()))
    }

    pub fn get_snapshot(&self, snapshot_id: &str) -> Result<&MixerSnapshot, SnapshotRecallError> {
        self.snapshots
            .get(snapshot_id)
            .ok_or_else(|| SnapshotRecallError::SnapshotNotFound(snapshot_id.to_string()))
    }

    pub fn ordered_snapshot_ids(&self) -> Vec<String> {
        let mut ordered: Vec<(u32, &String)> = self
            .snapshots
            .iter()
            .map(|(id, s)| (s.scene_order, id))
            .collect();
        ordered.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
        ordered.into_iter().map(|(_, id)| id.clone()).collect()
    }

    pub fn register_scope_preset(
        &mut self,
        name: impl Into<String>,
        scope: RecallScopeFilter,
    ) -> Result<(), SnapshotRecallError> {
        let preset_name = name.into();
        require_non_empty(&preset_name, "预设名称")?;
        scope.validate()?;
        self.scope_presets.insert(preset_name, scope);
        Ok(())
    }

    pub fn get_scope_preset(&self, name: &str) -> Result<&RecallScopeFilter, SnapshotRecallError> {
        self.scope_presets
            .get(name)
            .ok_or_else(|| SnapshotRecallError::PresetNotFound(name.to_string()))
    }

    pub fn active_safe_whitelist(&self) -> &RecallSafeWhitelist {
        &self.active_safe_whitelist
    }

    pub fn preview_recall(
        &self,
        source_id: &str,
        target_id: &str,
        preset_name: &str,
        transition: &TransitionConfig,
    ) -> Result<SnapshotDiffPreview, SnapshotRecallError> {
        compute_snapshot_diff_preview(
            self.get_snapshot(source_id)?,
            self.get_snapshot(target_id)?,
            self.get_scope_preset(preset_name)?,
            &self.active_safe_whitelist,
            transition,
        )
    }

    pub fn create_recall_session(
        &self,
        source_id: &str,
        target_id: &str,
        preset_name: &str,
        transition: TransitionConfig,
    ) -> Result<RecallSession, SnapshotRecallError> {
        RecallSession::new(
            self.get_snapshot(source_id)?.clone(),
            self.get_snapshot(target_id)?.clone(),
            self.get_scope_preset(preset_name)?.clone(),
            self.active_safe_whitelist.clone(),
            transition,
        )
    }

    pub fn create_ab_morph(
        &self,
        snapshot_a_id: &str,
        snapshot_b_id: &str,
        baseline_id: &str,
        preset_name: &str,
        config: AbMorphConfig,
    ) -> Result<AbMorphState, SnapshotRecallError> {
        AbMorphState::new(
            self.get_snapshot(snapshot_a_id)?.clone(),
            self.get_snapshot(snapshot_b_id)?.clone(),
            self.get_snapshot(baseline_id)?.clone(),
            self.get_scope_preset(preset_name)?.clone(),
            self.active_safe_whitelist.clone(),
            config,
        )
    }
}

fn diff_status_code(status: DiffEntryStatus) -> u64 {
    match status {
        DiffEntryStatus::WillApplyContinuous => 1,
        DiffEntryStatus::WillApplyDiscrete => 2,
        DiffEntryStatus::BlockedByScope => 3,
        DiffEntryStatus::ProtectedByRecallSafe(RecallSafeMatchReason::ProtectedTrack) => 4,
        DiffEntryStatus::ProtectedByRecallSafe(RecallSafeMatchReason::ProtectedTrackCategory) => 5,
        DiffEntryStatus::ProtectedByRecallSafe(RecallSafeMatchReason::GlobalProtectedCategory) => 6,
        DiffEntryStatus::ProtectedByRecallSafe(RecallSafeMatchReason::ProtectedParameterKey) => 7,
        DiffEntryStatus::Unchanged => 8,
        DiffEntryStatus::MissingInTarget => 9,
        DiffEntryStatus::MissingInSource => 10,
    }
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_update_str(hash: u64, text: &str) -> u64 {
    fnv1a_update_bytes(fnv1a_update_bytes(hash, text.as_bytes()), &[0xff])
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_update_value(hash: u64, value: &ParameterValue) -> u64 {
    match value {
        ParameterValue::Continuous(v) => {
            let norm = if *v == 0.0 { 0.0_f64 } else { *v };
            fnv1a_update_u64(fnv1a_update_u64(hash, 1), norm.to_bits())
        }
        ParameterValue::DiscreteBool(flag) => {
            fnv1a_update_u64(fnv1a_update_u64(hash, 2), u64::from(*flag))
        }
        ParameterValue::DiscreteIndex(idx) => {
            fnv1a_update_u64(fnv1a_update_u64(hash, 3), u64::from(*idx))
        }
    }
}

#[cfg(test)]
mod tests;
