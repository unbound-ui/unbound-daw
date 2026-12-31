use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

pub const MAX_SNAPSHOT_SLOTS: usize = 16;
pub const MAX_CHANNELS: usize = 64;
pub const MAX_PARAMS_PER_CHANNEL: usize = 32;
pub const MAX_HISTORY_ENTRIES: usize = 64;
pub const MAX_HISTORY_LIMIT: usize = 256;
pub const DEFAULT_DIFF_EPSILON: f64 = 1e-6;
pub const SCHEMA_VERSION: u32 = 1;
const MAX_JSON_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub enum MixSnapshotError {
    InvalidSlotIndex { index: usize, max: usize },
    EmptySlot { index: usize },
    EmptyName { field: &'static str },
    InvalidChannelId { channel_id: String },
    InvalidParamKey { key: String },
    NonFiniteValue { channel_id: String, key: String },
    InvalidPan { channel_id: String, pan: f64 },
    InvalidTimestamp { timestamp_ms: i64 },
    InvalidEpsilon { epsilon: f64 },
    InvalidMorphFactor { factor: f64 },
    CapacityExceeded { kind: &'static str, max: usize },
    HistoryEmpty,
    HistorySequenceNotFound { sequence: u64 },
    HistoryLimitInvalid { limit: usize },
    DuplicateSnapshotId { snapshot_id: u64 },
    JsonParseError { message: String },
}

impl fmt::Display for MixSnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSlotIndex { index, max } => {
                write!(f, "快照槽位索引 {index} 越界，有效范围为 0..{max}")
            }
            Self::EmptySlot { index } => {
                write!(f, "快照槽位 {index} 为空，无法执行该操作")
            }
            Self::EmptyName { field } => {
                write!(f, "字段 {field} 不能为空或仅包含空白字符")
            }
            Self::InvalidChannelId { channel_id } => {
                write!(f, "通道标识无效：{channel_id}")
            }
            Self::InvalidParamKey { key } => {
                write!(f, "参数键无效：{key}")
            }
            Self::NonFiniteValue { channel_id, key } => {
                write!(f, "参数值必须为有限数值（通道 {channel_id}，参数 {key}）")
            }
            Self::InvalidPan { channel_id, pan } => {
                write!(
                    f,
                    "声像值无效（通道 {channel_id}：{pan}），必须位于 -1.0..=1.0 且为有限数值"
                )
            }
            Self::InvalidTimestamp { timestamp_ms } => {
                write!(f, "时间戳无效：{timestamp_ms}，不能为负数")
            }
            Self::InvalidEpsilon { epsilon } => {
                write!(f, "差量阈值无效：{epsilon}，必须为非负有限数值")
            }
            Self::InvalidMorphFactor { factor } => {
                write!(f, "插值系数无效：{factor}，必须位于 0.0..=1.0 且为有限数值")
            }
            Self::CapacityExceeded { kind, max } => {
                write!(f, "{kind}数量超过上限 {max}")
            }
            Self::HistoryEmpty => write!(f, "回滚历史为空，无法执行回滚"),
            Self::HistorySequenceNotFound { sequence } => {
                write!(f, "未找到序号为 {sequence} 的回滚历史记录")
            }
            Self::HistoryLimitInvalid { limit } => {
                write!(
                    f,
                    "回滚历史容量 {limit} 无效，必须位于 1..={MAX_HISTORY_LIMIT} 之间"
                )
            }
            Self::DuplicateSnapshotId { snapshot_id } => {
                write!(f, "快照编号重复：{snapshot_id}")
            }
            Self::JsonParseError { message } => {
                write!(f, "JSON 解析失败：{message}")
            }
        }
    }
}

impl Error for MixSnapshotError {}

fn normalize_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn validate_slot_index(index: usize) -> Result<(), MixSnapshotError> {
    if index >= MAX_SNAPSHOT_SLOTS {
        return Err(MixSnapshotError::InvalidSlotIndex {
            index,
            max: MAX_SNAPSHOT_SLOTS,
        });
    }
    Ok(())
}

fn validate_timestamp(timestamp_ms: i64) -> Result<(), MixSnapshotError> {
    if timestamp_ms < 0 {
        return Err(MixSnapshotError::InvalidTimestamp { timestamp_ms });
    }
    Ok(())
}

fn validate_epsilon(epsilon: f64) -> Result<f64, MixSnapshotError> {
    if !epsilon.is_finite() || epsilon < 0.0 {
        return Err(MixSnapshotError::InvalidEpsilon { epsilon });
    }
    Ok(normalize_f64(epsilon))
}

fn validate_morph_factor(factor: f64) -> Result<f64, MixSnapshotError> {
    if !factor.is_finite() || !(0.0..=1.0).contains(&factor) {
        return Err(MixSnapshotError::InvalidMorphFactor { factor });
    }
    Ok(normalize_f64(factor))
}

fn validate_identifier(id: &str) -> bool {
    if id.is_empty() || id.len() > 128 {
        return false;
    }
    id.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.' || b == b':')
}

fn validate_non_empty_text(text: &str, field: &'static str) -> Result<(), MixSnapshotError> {
    if text.trim().is_empty() {
        return Err(MixSnapshotError::EmptyName { field });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParamValue {
    Float(f64),
    Int(i64),
    Bool(bool),
    Text(String),
}

impl ParamValue {
    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::Float(_) => "浮点",
            Self::Int(_) => "整数",
            Self::Bool(_) => "布尔",
            Self::Text(_) => "文本",
        }
    }

    pub fn validate(&self, channel_id: &str, key: &str) -> Result<(), MixSnapshotError> {
        if let Self::Float(v) = self
            && !v.is_finite()
        {
            return Err(MixSnapshotError::NonFiniteValue {
                channel_id: channel_id.to_owned(),
                key: key.to_owned(),
            });
        }
        Ok(())
    }

    pub fn canonicalize(&mut self) {
        if let Self::Float(v) = self {
            *v = normalize_f64(*v);
        }
    }

    pub fn is_equivalent(&self, other: &Self, epsilon: f64) -> bool {
        match (self, other) {
            (Self::Float(a), Self::Float(b)) => (a - b).abs() <= epsilon,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Text(a), Self::Text(b)) => a == b,
            _ => false,
        }
    }

    pub fn numeric_delta(&self, other: &Self) -> Option<f64> {
        match (self, other) {
            (Self::Float(a), Self::Float(b)) => Some(normalize_f64(b - a)),
            (Self::Int(a), Self::Int(b)) => Some(normalize_f64((*b as f64) - (*a as f64))),
            _ => None,
        }
    }

    pub fn interpolate(&self, target: &Self, factor: f64) -> Self {
        match (self, target) {
            (Self::Float(a), Self::Float(b)) => Self::Float(normalize_f64(a + (b - a) * factor)),
            (Self::Int(a), Self::Int(b)) => {
                let interpolated = (*a as f64) + ((*b as f64) - (*a as f64)) * factor;
                Self::Int(interpolated.round() as i64)
            }
            (a, b) => {
                if factor >= 0.5 {
                    b.clone()
                } else {
                    a.clone()
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelSnapshot {
    pub channel_id: String,
    pub display_name: String,
    pub gain_db: f64,
    pub pan: f64,
    pub mute: bool,
    pub solo: bool,
    pub params: BTreeMap<String, ParamValue>,
}

impl ChannelSnapshot {
    pub fn new(
        channel_id: impl Into<String>,
        display_name: impl Into<String>,
        gain_db: f64,
        pan: f64,
        mute: bool,
        solo: bool,
    ) -> Result<Self, MixSnapshotError> {
        let mut channel = Self {
            channel_id: channel_id.into(),
            display_name: display_name.into(),
            gain_db,
            pan,
            mute,
            solo,
            params: BTreeMap::new(),
        };
        channel.validate()?;
        channel.canonicalize();
        Ok(channel)
    }

    pub fn set_param(
        &mut self,
        key: impl Into<String>,
        mut value: ParamValue,
    ) -> Result<(), MixSnapshotError> {
        let key = key.into();
        if !validate_identifier(&key) {
            return Err(MixSnapshotError::InvalidParamKey { key });
        }
        if !self.params.contains_key(&key) && self.params.len() >= MAX_PARAMS_PER_CHANNEL {
            return Err(MixSnapshotError::CapacityExceeded {
                kind: "通道参数",
                max: MAX_PARAMS_PER_CHANNEL,
            });
        }
        value.validate(&self.channel_id, &key)?;
        value.canonicalize();
        self.params.insert(key, value);
        Ok(())
    }

    pub fn get_param(&self, key: &str) -> Option<&ParamValue> {
        self.params.get(key)
    }

    pub fn remove_param(&mut self, key: &str) -> Option<ParamValue> {
        self.params.remove(key)
    }

    pub fn validate(&self) -> Result<(), MixSnapshotError> {
        if !validate_identifier(&self.channel_id) {
            return Err(MixSnapshotError::InvalidChannelId {
                channel_id: self.channel_id.clone(),
            });
        }
        validate_non_empty_text(&self.display_name, "通道显示名称")?;
        if !self.gain_db.is_finite() {
            return Err(MixSnapshotError::NonFiniteValue {
                channel_id: self.channel_id.clone(),
                key: "gain_db".to_owned(),
            });
        }
        if !self.pan.is_finite() || !(-1.0..=1.0).contains(&self.pan) {
            return Err(MixSnapshotError::InvalidPan {
                channel_id: self.channel_id.clone(),
                pan: self.pan,
            });
        }
        if self.params.len() > MAX_PARAMS_PER_CHANNEL {
            return Err(MixSnapshotError::CapacityExceeded {
                kind: "通道参数",
                max: MAX_PARAMS_PER_CHANNEL,
            });
        }
        for (key, value) in &self.params {
            if !validate_identifier(key) {
                return Err(MixSnapshotError::InvalidParamKey { key: key.clone() });
            }
            value.validate(&self.channel_id, key)?;
        }
        Ok(())
    }

    pub fn canonicalize(&mut self) {
        self.gain_db = normalize_f64(self.gain_db);
        self.pan = normalize_f64(self.pan);
        for value in self.params.values_mut() {
            value.canonicalize();
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MixState {
    pub channels: BTreeMap<String, ChannelSnapshot>,
}

impl MixState {
    pub fn new() -> Self {
        Self {
            channels: BTreeMap::new(),
        }
    }

    pub fn insert_channel(&mut self, mut channel: ChannelSnapshot) -> Result<(), MixSnapshotError> {
        channel.validate()?;
        channel.canonicalize();
        if !self.channels.contains_key(&channel.channel_id) && self.channels.len() >= MAX_CHANNELS {
            return Err(MixSnapshotError::CapacityExceeded {
                kind: "混音通道",
                max: MAX_CHANNELS,
            });
        }
        let id = channel.channel_id.clone();
        self.channels.insert(id, channel);
        Ok(())
    }

    pub fn get_channel(&self, channel_id: &str) -> Option<&ChannelSnapshot> {
        self.channels.get(channel_id)
    }

    pub fn get_channel_mut(&mut self, channel_id: &str) -> Option<&mut ChannelSnapshot> {
        self.channels.get_mut(channel_id)
    }

    pub fn remove_channel(&mut self, channel_id: &str) -> Option<ChannelSnapshot> {
        self.channels.remove(channel_id)
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn total_param_count(&self) -> usize {
        self.channels.values().map(|c| c.params.len()).sum()
    }

    pub fn validate(&self) -> Result<(), MixSnapshotError> {
        if self.channels.len() > MAX_CHANNELS {
            return Err(MixSnapshotError::CapacityExceeded {
                kind: "混音通道",
                max: MAX_CHANNELS,
            });
        }
        for (key, channel) in &self.channels {
            if key != &channel.channel_id {
                return Err(MixSnapshotError::InvalidChannelId {
                    channel_id: key.clone(),
                });
            }
            channel.validate()?;
        }
        Ok(())
    }

    pub fn canonicalize(&mut self) {
        for channel in self.channels.values_mut() {
            channel.canonicalize();
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixSnapshot {
    pub id: u64,
    pub label: String,
    pub tags: BTreeSet<String>,
    pub created_at_ms: i64,
    pub state: MixState,
}

impl MixSnapshot {
    pub fn new(
        id: u64,
        label: impl Into<String>,
        tags: impl IntoIterator<Item = String>,
        created_at_ms: i64,
        mut state: MixState,
    ) -> Result<Self, MixSnapshotError> {
        let label = label.into();
        validate_non_empty_text(&label, "快照名称")?;
        validate_timestamp(created_at_ms)?;
        state.validate()?;
        state.canonicalize();
        let cleaned_tags = tags
            .into_iter()
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
            .collect();
        Ok(Self {
            id,
            label,
            tags: cleaned_tags,
            created_at_ms,
            state,
        })
    }

    pub fn validate(&self) -> Result<(), MixSnapshotError> {
        validate_non_empty_text(&self.label, "快照名称")?;
        validate_timestamp(self.created_at_ms)?;
        self.state.validate()
    }

    pub fn canonicalize(&mut self) {
        self.state.canonicalize();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamChangeKind {
    Added,
    Removed,
    Modified,
}

impl ParamChangeKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Added => "新增",
            Self::Removed => "移除",
            Self::Modified => "变更",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamDelta {
    pub channel_id: String,
    pub param_key: String,
    pub kind: ParamChangeKind,
    pub before: Option<ParamValue>,
    pub after: Option<ParamValue>,
    pub numeric_delta: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelDelta {
    pub channel_id: String,
    pub kind: ParamChangeKind,
    pub display_name_after: Option<String>,
    pub gain_db_after: Option<f64>,
    pub gain_db_delta: Option<f64>,
    pub pan_after: Option<f64>,
    pub pan_delta: Option<f64>,
    pub mute_changed: Option<(bool, bool)>,
    pub solo_changed: Option<(bool, bool)>,
    pub full_channel_after: Option<ChannelSnapshot>,
    pub param_deltas: Vec<ParamDelta>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotDiff {
    pub source_id: Option<u64>,
    pub target_id: Option<u64>,
    pub epsilon: f64,
    pub channel_deltas: Vec<ChannelDelta>,
    pub added_channels: usize,
    pub removed_channels: usize,
    pub modified_channels: usize,
    pub total_param_changes: usize,
}

impl SnapshotDiff {
    pub fn is_empty(&self) -> bool {
        self.channel_deltas.is_empty()
    }
}

pub fn compute_diff(
    before: &MixState,
    after: &MixState,
    source_id: Option<u64>,
    target_id: Option<u64>,
    epsilon: f64,
) -> Result<SnapshotDiff, MixSnapshotError> {
    let eps = validate_epsilon(epsilon)?;
    before.validate()?;
    after.validate()?;

    let mut all_ids = BTreeSet::new();
    for id in before.channels.keys() {
        all_ids.insert(id.clone());
    }
    for id in after.channels.keys() {
        all_ids.insert(id.clone());
    }

    let mut channel_deltas = Vec::new();
    let mut added_channels = 0usize;
    let mut removed_channels = 0usize;
    let mut modified_channels = 0usize;
    let mut total_param_changes = 0usize;

    for id in all_ids {
        match (before.channels.get(&id), after.channels.get(&id)) {
            (None, Some(ch_after)) => {
                added_channels += 1;
                let mut param_deltas = Vec::new();
                for (k, v) in &ch_after.params {
                    param_deltas.push(ParamDelta {
                        channel_id: id.clone(),
                        param_key: k.clone(),
                        kind: ParamChangeKind::Added,
                        before: None,
                        after: Some(v.clone()),
                        numeric_delta: None,
                    });
                }
                total_param_changes += param_deltas.len();
                channel_deltas.push(ChannelDelta {
                    channel_id: id,
                    kind: ParamChangeKind::Added,
                    display_name_after: Some(ch_after.display_name.clone()),
                    gain_db_after: Some(normalize_f64(ch_after.gain_db)),
                    gain_db_delta: None,
                    pan_after: Some(normalize_f64(ch_after.pan)),
                    pan_delta: None,
                    mute_changed: None,
                    solo_changed: None,
                    full_channel_after: Some(ch_after.clone()),
                    param_deltas,
                });
            }
            (Some(ch_before), None) => {
                removed_channels += 1;
                let mut param_deltas = Vec::new();
                for (k, v) in &ch_before.params {
                    param_deltas.push(ParamDelta {
                        channel_id: id.clone(),
                        param_key: k.clone(),
                        kind: ParamChangeKind::Removed,
                        before: Some(v.clone()),
                        after: None,
                        numeric_delta: None,
                    });
                }
                total_param_changes += param_deltas.len();
                channel_deltas.push(ChannelDelta {
                    channel_id: id,
                    kind: ParamChangeKind::Removed,
                    display_name_after: None,
                    gain_db_after: None,
                    gain_db_delta: None,
                    pan_after: None,
                    pan_delta: None,
                    mute_changed: None,
                    solo_changed: None,
                    full_channel_after: None,
                    param_deltas,
                });
            }
            (Some(ch_before), Some(ch_after)) => {
                let display_name_after = if ch_before.display_name != ch_after.display_name {
                    Some(ch_after.display_name.clone())
                } else {
                    None
                };
                let (gain_db_after, gain_db_delta) =
                    if (ch_after.gain_db - ch_before.gain_db).abs() > eps {
                        (
                            Some(normalize_f64(ch_after.gain_db)),
                            Some(normalize_f64(ch_after.gain_db - ch_before.gain_db)),
                        )
                    } else {
                        (None, None)
                    };
                let (pan_after, pan_delta) = if (ch_after.pan - ch_before.pan).abs() > eps {
                    (
                        Some(normalize_f64(ch_after.pan)),
                        Some(normalize_f64(ch_after.pan - ch_before.pan)),
                    )
                } else {
                    (None, None)
                };
                let mute_changed = if ch_before.mute != ch_after.mute {
                    Some((ch_before.mute, ch_after.mute))
                } else {
                    None
                };
                let solo_changed = if ch_before.solo != ch_after.solo {
                    Some((ch_before.solo, ch_after.solo))
                } else {
                    None
                };

                let mut param_keys = BTreeSet::new();
                for k in ch_before.params.keys() {
                    param_keys.insert(k.clone());
                }
                for k in ch_after.params.keys() {
                    param_keys.insert(k.clone());
                }

                let mut param_deltas = Vec::new();
                for k in param_keys {
                    match (ch_before.params.get(&k), ch_after.params.get(&k)) {
                        (None, Some(v_after)) => {
                            param_deltas.push(ParamDelta {
                                channel_id: id.clone(),
                                param_key: k,
                                kind: ParamChangeKind::Added,
                                before: None,
                                after: Some(v_after.clone()),
                                numeric_delta: None,
                            });
                        }
                        (Some(v_before), None) => {
                            param_deltas.push(ParamDelta {
                                channel_id: id.clone(),
                                param_key: k,
                                kind: ParamChangeKind::Removed,
                                before: Some(v_before.clone()),
                                after: None,
                                numeric_delta: None,
                            });
                        }
                        (Some(v_before), Some(v_after)) => {
                            if !v_before.is_equivalent(v_after, eps) {
                                param_deltas.push(ParamDelta {
                                    channel_id: id.clone(),
                                    param_key: k,
                                    kind: ParamChangeKind::Modified,
                                    before: Some(v_before.clone()),
                                    after: Some(v_after.clone()),
                                    numeric_delta: v_before.numeric_delta(v_after),
                                });
                            }
                        }
                        (None, None) => {}
                    }
                }

                let has_change = display_name_after.is_some()
                    || gain_db_after.is_some()
                    || pan_after.is_some()
                    || mute_changed.is_some()
                    || solo_changed.is_some()
                    || !param_deltas.is_empty();

                if has_change {
                    modified_channels += 1;
                    total_param_changes += param_deltas.len();
                    channel_deltas.push(ChannelDelta {
                        channel_id: id,
                        kind: ParamChangeKind::Modified,
                        display_name_after,
                        gain_db_after,
                        gain_db_delta,
                        pan_after,
                        pan_delta,
                        mute_changed,
                        solo_changed,
                        full_channel_after: None,
                        param_deltas,
                    });
                }
            }
            (None, None) => {}
        }
    }

    Ok(SnapshotDiff {
        source_id,
        target_id,
        epsilon: eps,
        channel_deltas,
        added_channels,
        removed_channels,
        modified_channels,
        total_param_changes,
    })
}

pub fn apply_diff(base: &MixState, diff: &SnapshotDiff) -> Result<MixState, MixSnapshotError> {
    let mut next = base.clone();
    next.validate()?;

    for ch_delta in &diff.channel_deltas {
        match ch_delta.kind {
            ParamChangeKind::Added => {
                if let Some(ch) = &ch_delta.full_channel_after {
                    next.insert_channel(ch.clone())?;
                }
            }
            ParamChangeKind::Removed => {
                next.remove_channel(&ch_delta.channel_id);
            }
            ParamChangeKind::Modified => {
                if let Some(ch) = next.get_channel_mut(&ch_delta.channel_id) {
                    if let Some(name) = &ch_delta.display_name_after {
                        ch.display_name = name.clone();
                    }
                    if let Some(gain) = ch_delta.gain_db_after {
                        ch.gain_db = normalize_f64(gain);
                    }
                    if let Some(pan) = ch_delta.pan_after {
                        ch.pan = normalize_f64(pan);
                    }
                    if let Some((_, mute_after)) = ch_delta.mute_changed {
                        ch.mute = mute_after;
                    }
                    if let Some((_, solo_after)) = ch_delta.solo_changed {
                        ch.solo = solo_after;
                    }
                    for pd in &ch_delta.param_deltas {
                        match pd.kind {
                            ParamChangeKind::Added | ParamChangeKind::Modified => {
                                if let Some(val) = &pd.after {
                                    ch.set_param(pd.param_key.clone(), val.clone())?;
                                }
                            }
                            ParamChangeKind::Removed => {
                                ch.remove_param(&pd.param_key);
                            }
                        }
                    }
                }
            }
        }
    }

    next.validate()?;
    next.canonicalize();
    Ok(next)
}

pub fn morph_states(
    from: &MixState,
    to: &MixState,
    factor: f64,
) -> Result<MixState, MixSnapshotError> {
    let t = validate_morph_factor(factor)?;
    from.validate()?;
    to.validate()?;

    let mut result = MixState::new();
    let mut all_ids = BTreeSet::new();
    for id in from.channels.keys() {
        all_ids.insert(id.clone());
    }
    for id in to.channels.keys() {
        all_ids.insert(id.clone());
    }

    for id in all_ids {
        match (from.channels.get(&id), to.channels.get(&id)) {
            (Some(a), Some(b)) => {
                let mut merged = ChannelSnapshot::new(
                    id.clone(),
                    if t >= 0.5 {
                        b.display_name.clone()
                    } else {
                        a.display_name.clone()
                    },
                    normalize_f64(a.gain_db + (b.gain_db - a.gain_db) * t),
                    normalize_f64(a.pan + (b.pan - a.pan) * t),
                    if t >= 0.5 { b.mute } else { a.mute },
                    if t >= 0.5 { b.solo } else { a.solo },
                )?;
                let mut param_keys = BTreeSet::new();
                for k in a.params.keys() {
                    param_keys.insert(k.clone());
                }
                for k in b.params.keys() {
                    param_keys.insert(k.clone());
                }
                for k in param_keys {
                    let val = match (a.params.get(&k), b.params.get(&k)) {
                        (Some(va), Some(vb)) => va.interpolate(vb, t),
                        (Some(va), None) => {
                            if t >= 0.5 {
                                continue;
                            }
                            va.clone()
                        }
                        (None, Some(vb)) => {
                            if t >= 0.5 {
                                vb.clone()
                            } else {
                                continue;
                            }
                        }
                        (None, None) => continue,
                    };
                    merged.set_param(k, val)?;
                }
                result.insert_channel(merged)?;
            }
            (Some(a), None) => {
                if t < 0.5 {
                    result.insert_channel(a.clone())?;
                }
            }
            (None, Some(b)) => {
                if t >= 0.5 {
                    result.insert_channel(b.clone())?;
                }
            }
            (None, None) => {}
        }
    }

    result.canonicalize();
    Ok(result)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryAction {
    StoreSlot,
    ClearSlot,
    RecallSlot,
    ApplyDiff,
    MorphSlot,
    SwapSlots,
    ImportState,
}

impl HistoryAction {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::StoreSlot => "store_slot",
            Self::ClearSlot => "clear_slot",
            Self::RecallSlot => "recall_slot",
            Self::ApplyDiff => "apply_diff",
            Self::MorphSlot => "morph_slot",
            Self::SwapSlots => "swap_slots",
            Self::ImportState => "import_state",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, MixSnapshotError> {
        match code {
            "store_slot" => Ok(Self::StoreSlot),
            "clear_slot" => Ok(Self::ClearSlot),
            "recall_slot" => Ok(Self::RecallSlot),
            "apply_diff" => Ok(Self::ApplyDiff),
            "morph_slot" => Ok(Self::MorphSlot),
            "swap_slots" => Ok(Self::SwapSlots),
            "import_state" => Ok(Self::ImportState),
            other => Err(MixSnapshotError::JsonParseError {
                message: format!("未知历史操作类型：{other}"),
            }),
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::StoreSlot => "写入快照槽位",
            Self::ClearSlot => "清空快照槽位",
            Self::RecallSlot => "召回快照槽位",
            Self::ApplyDiff => "应用参数差量",
            Self::MorphSlot => "快照插值过渡",
            Self::SwapSlots => "交换快照槽位",
            Self::ImportState => "导入混音状态",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    pub sequence: u64,
    pub timestamp_ms: i64,
    pub action: HistoryAction,
    pub slot_index: Option<usize>,
    pub description: String,
    pub previous_state: MixState,
    pub previous_active_slot: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixSnapshotMatrix {
    slots: [Option<MixSnapshot>; MAX_SNAPSHOT_SLOTS],
    active_slot: Option<usize>,
    current_state: MixState,
    next_snapshot_id: u64,
    next_history_seq: u64,
    history_limit: usize,
    history: VecDeque<HistoryEntry>,
}

impl Default for MixSnapshotMatrix {
    fn default() -> Self {
        Self::new()
    }
}

impl MixSnapshotMatrix {
    pub fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| None),
            active_slot: None,
            current_state: MixState::new(),
            next_snapshot_id: 1,
            next_history_seq: 1,
            history_limit: MAX_HISTORY_ENTRIES,
            history: VecDeque::new(),
        }
    }

    pub fn with_history_limit(limit: usize) -> Result<Self, MixSnapshotError> {
        if limit == 0 || limit > MAX_HISTORY_LIMIT {
            return Err(MixSnapshotError::HistoryLimitInvalid { limit });
        }
        let mut matrix = Self::new();
        matrix.history_limit = limit;
        Ok(matrix)
    }

    pub fn slots(&self) -> &[Option<MixSnapshot>; MAX_SNAPSHOT_SLOTS] {
        &self.slots
    }

    pub fn slot(&self, index: usize) -> Result<Option<&MixSnapshot>, MixSnapshotError> {
        validate_slot_index(index)?;
        Ok(self.slots[index].as_ref())
    }

    pub fn active_slot(&self) -> Option<usize> {
        self.active_slot
    }

    pub fn current_state(&self) -> &MixState {
        &self.current_state
    }

    pub fn set_current_state(
        &mut self,
        mut state: MixState,
        timestamp_ms: i64,
        description: impl Into<String>,
    ) -> Result<(), MixSnapshotError> {
        validate_timestamp(timestamp_ms)?;
        state.validate()?;
        state.canonicalize();
        let desc = description.into();
        self.push_history(timestamp_ms, HistoryAction::ImportState, None, desc);
        self.current_state = state;
        self.active_slot = None;
        Ok(())
    }

    pub fn occupied_slot_count(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    pub fn history(&self) -> &VecDeque<HistoryEntry> {
        &self.history
    }

    pub fn history_limit(&self) -> usize {
        self.history_limit
    }

    fn push_history(
        &mut self,
        timestamp_ms: i64,
        action: HistoryAction,
        slot_index: Option<usize>,
        description: String,
    ) {
        let entry = HistoryEntry {
            sequence: self.next_history_seq,
            timestamp_ms,
            action,
            slot_index,
            description,
            previous_state: self.current_state.clone(),
            previous_active_slot: self.active_slot,
        };
        self.next_history_seq = self.next_history_seq.saturating_add(1);
        if self.history.len() >= self.history_limit {
            self.history.pop_front();
        }
        self.history.push_back(entry);
    }

    pub fn store_slot(
        &mut self,
        index: usize,
        label: impl Into<String>,
        tags: Vec<String>,
        timestamp_ms: i64,
    ) -> Result<u64, MixSnapshotError> {
        let state = self.current_state.clone();
        self.store_state_to_slot(index, label, tags, state, timestamp_ms)
    }

    pub fn store_state_to_slot(
        &mut self,
        index: usize,
        label: impl Into<String>,
        tags: Vec<String>,
        state: MixState,
        timestamp_ms: i64,
    ) -> Result<u64, MixSnapshotError> {
        validate_slot_index(index)?;
        let snapshot_id = self.next_snapshot_id;
        let snapshot = MixSnapshot::new(snapshot_id, label, tags, timestamp_ms, state)?;
        let desc = format!("保存快照「{}」至槽位 {index}", snapshot.label);
        self.push_history(timestamp_ms, HistoryAction::StoreSlot, Some(index), desc);
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        self.slots[index] = Some(snapshot);
        self.active_slot = Some(index);
        Ok(snapshot_id)
    }

    pub fn recall_slot(
        &mut self,
        index: usize,
        timestamp_ms: i64,
    ) -> Result<SnapshotDiff, MixSnapshotError> {
        validate_slot_index(index)?;
        validate_timestamp(timestamp_ms)?;
        let snapshot = self.slots[index]
            .as_ref()
            .ok_or(MixSnapshotError::EmptySlot { index })?
            .clone();
        let diff = compute_diff(
            &self.current_state,
            &snapshot.state,
            self.active_slot
                .and_then(|i| self.slots[i].as_ref().map(|s| s.id)),
            Some(snapshot.id),
            DEFAULT_DIFF_EPSILON,
        )?;
        let desc = format!("召回槽位 {index} 快照「{}」", snapshot.label);
        self.push_history(timestamp_ms, HistoryAction::RecallSlot, Some(index), desc);
        self.current_state = snapshot.state;
        self.active_slot = Some(index);
        Ok(diff)
    }

    pub fn clear_slot(
        &mut self,
        index: usize,
        timestamp_ms: i64,
    ) -> Result<MixSnapshot, MixSnapshotError> {
        validate_slot_index(index)?;
        validate_timestamp(timestamp_ms)?;
        let removed = self.slots[index]
            .take()
            .ok_or(MixSnapshotError::EmptySlot { index })?;
        let desc = format!("清空槽位 {index} 快照「{}」", removed.label);
        self.push_history(timestamp_ms, HistoryAction::ClearSlot, Some(index), desc);
        if self.active_slot == Some(index) {
            self.active_slot = None;
        }
        Ok(removed)
    }

    pub fn swap_slots(
        &mut self,
        a: usize,
        b: usize,
        timestamp_ms: i64,
    ) -> Result<(), MixSnapshotError> {
        validate_slot_index(a)?;
        validate_slot_index(b)?;
        validate_timestamp(timestamp_ms)?;
        if a == b {
            return Ok(());
        }
        let desc = format!("交换槽位 {a} 与槽位 {b}");
        self.push_history(timestamp_ms, HistoryAction::SwapSlots, Some(a), desc);
        self.slots.swap(a, b);
        self.active_slot = match self.active_slot {
            Some(active) if active == a => Some(b),
            Some(active) if active == b => Some(a),
            other => other,
        };
        Ok(())
    }

    pub fn diff_slots(
        &self,
        from_index: usize,
        to_index: usize,
        epsilon: f64,
    ) -> Result<SnapshotDiff, MixSnapshotError> {
        validate_slot_index(from_index)?;
        validate_slot_index(to_index)?;
        let from_snap = self.slots[from_index]
            .as_ref()
            .ok_or(MixSnapshotError::EmptySlot { index: from_index })?;
        let to_snap = self.slots[to_index]
            .as_ref()
            .ok_or(MixSnapshotError::EmptySlot { index: to_index })?;
        compute_diff(
            &from_snap.state,
            &to_snap.state,
            Some(from_snap.id),
            Some(to_snap.id),
            epsilon,
        )
    }

    pub fn diff_current_with_slot(
        &self,
        slot_index: usize,
        epsilon: f64,
    ) -> Result<SnapshotDiff, MixSnapshotError> {
        validate_slot_index(slot_index)?;
        let target = self.slots[slot_index]
            .as_ref()
            .ok_or(MixSnapshotError::EmptySlot { index: slot_index })?;
        compute_diff(
            &self.current_state,
            &target.state,
            self.active_slot
                .and_then(|i| self.slots[i].as_ref().map(|s| s.id)),
            Some(target.id),
            epsilon,
        )
    }

    pub fn morph_current_toward_slot(
        &mut self,
        slot_index: usize,
        factor: f64,
        timestamp_ms: i64,
    ) -> Result<SnapshotDiff, MixSnapshotError> {
        validate_slot_index(slot_index)?;
        validate_timestamp(timestamp_ms)?;
        let target = self.slots[slot_index]
            .as_ref()
            .ok_or(MixSnapshotError::EmptySlot { index: slot_index })?
            .clone();
        let morphed = morph_states(&self.current_state, &target.state, factor)?;
        let diff = compute_diff(
            &self.current_state,
            &morphed,
            self.active_slot
                .and_then(|i| self.slots[i].as_ref().map(|s| s.id)),
            Some(target.id),
            DEFAULT_DIFF_EPSILON,
        )?;
        let desc = format!(
            "向槽位 {slot_index} 快照「{}」插值过渡（系数 {factor}）",
            target.label
        );
        self.push_history(
            timestamp_ms,
            HistoryAction::MorphSlot,
            Some(slot_index),
            desc,
        );
        self.current_state = morphed;
        self.active_slot = None;
        Ok(diff)
    }

    pub fn apply_diff_to_current(
        &mut self,
        diff: &SnapshotDiff,
        timestamp_ms: i64,
        description: impl Into<String>,
    ) -> Result<(), MixSnapshotError> {
        validate_timestamp(timestamp_ms)?;
        let next = apply_diff(&self.current_state, diff)?;
        self.push_history(
            timestamp_ms,
            HistoryAction::ApplyDiff,
            None,
            description.into(),
        );
        self.current_state = next;
        self.active_slot = None;
        Ok(())
    }

    pub fn rollback_last(&mut self) -> Result<HistoryEntry, MixSnapshotError> {
        let entry = self
            .history
            .pop_back()
            .ok_or(MixSnapshotError::HistoryEmpty)?;
        self.current_state = entry.previous_state.clone();
        self.active_slot = entry.previous_active_slot;
        Ok(entry)
    }

    pub fn rollback_to_sequence(
        &mut self,
        sequence: u64,
    ) -> Result<Vec<HistoryEntry>, MixSnapshotError> {
        if !self.history.iter().any(|e| e.sequence == sequence) {
            return Err(MixSnapshotError::HistorySequenceNotFound { sequence });
        }
        let mut rolled_back = Vec::new();
        while let Some(entry) = self.history.pop_back() {
            let seq = entry.sequence;
            self.current_state = entry.previous_state.clone();
            self.active_slot = entry.previous_active_slot;
            rolled_back.push(entry);
            if seq == sequence {
                break;
            }
        }
        Ok(rolled_back)
    }

    pub fn to_deterministic_json(&self) -> String {
        let mut writer = JsonWriter::new(false);
        write_matrix_json(self, &mut writer);
        writer.finish()
    }

    pub fn to_deterministic_json_pretty(&self) -> String {
        let mut writer = JsonWriter::new(true);
        write_matrix_json(self, &mut writer);
        writer.finish()
    }

    pub fn from_deterministic_json(input: &str) -> Result<Self, MixSnapshotError> {
        let mut parser = JsonParser::new(input);
        let root = parser.parse_value(0)?;
        parser.skip_ws();
        if !parser.is_eof() {
            return Err(MixSnapshotError::JsonParseError {
                message: "JSON 根节点后存在多余字符".to_owned(),
            });
        }
        parse_matrix_from_json(&root)
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        let json = self.to_deterministic_json();
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in json.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        hash
    }
}

struct JsonWriter {
    buf: String,
    pretty: bool,
    indent: usize,
}

impl JsonWriter {
    fn new(pretty: bool) -> Self {
        Self {
            buf: String::new(),
            pretty,
            indent: 0,
        }
    }

    fn finish(self) -> String {
        self.buf
    }

    fn write_indent(&mut self) {
        if self.pretty {
            for _ in 0..self.indent {
                self.buf.push_str("  ");
            }
        }
    }

    fn write_newline(&mut self) {
        if self.pretty {
            self.buf.push('\n');
        }
    }

    fn write_sep(&mut self, first: &mut bool) {
        if *first {
            *first = false;
        } else {
            self.buf.push(',');
            self.write_newline();
        }
    }

    fn write_str(&mut self, s: &str) {
        self.buf.push('"');
        for ch in s.chars() {
            match ch {
                '"' => self.buf.push_str("\\\""),
                '\\' => self.buf.push_str("\\\\"),
                '\u{08}' => self.buf.push_str("\\b"),
                '\u{0C}' => self.buf.push_str("\\f"),
                '\n' => self.buf.push_str("\\n"),
                '\r' => self.buf.push_str("\\r"),
                '\t' => self.buf.push_str("\\t"),
                c if (c as u32) < 0x20 => {
                    self.buf.push_str(&format!("\\u{:04x}", c as u32));
                }
                c => self.buf.push(c),
            }
        }
        self.buf.push('"');
    }

    fn write_key(&mut self, key: &str, first: &mut bool) {
        self.write_sep(first);
        self.write_indent();
        self.write_str(key);
        if self.pretty {
            self.buf.push_str(": ");
        } else {
            self.buf.push(':');
        }
    }

    fn write_f64(&mut self, value: f64) {
        let v = normalize_f64(value);
        if v.is_finite() {
            let formatted = format!("{v:?}");
            self.buf.push_str(&formatted);
        } else {
            self.buf.push_str("0.0");
        }
    }

    fn write_i64(&mut self, value: i64) {
        self.buf.push_str(&value.to_string());
    }

    fn write_u64(&mut self, value: u64) {
        self.buf.push_str(&value.to_string());
    }

    fn write_bool(&mut self, value: bool) {
        self.buf.push_str(if value { "true" } else { "false" });
    }

    fn write_null(&mut self) {
        self.buf.push_str("null");
    }

    fn begin_object(&mut self) {
        self.buf.push('{');
        self.indent += 1;
        self.write_newline();
    }

    fn end_object(&mut self, empty: bool) {
        self.indent = self.indent.saturating_sub(1);
        if !empty {
            self.write_newline();
            self.write_indent();
        }
        self.buf.push('}');
    }

    fn begin_array(&mut self) {
        self.buf.push('[');
        self.indent += 1;
        self.write_newline();
    }

    fn end_array(&mut self, empty: bool) {
        self.indent = self.indent.saturating_sub(1);
        if !empty {
            self.write_newline();
            self.write_indent();
        }
        self.buf.push(']');
    }
}

fn write_param_value(value: &ParamValue, w: &mut JsonWriter) {
    let mut first = true;
    w.begin_object();
    match value {
        ParamValue::Float(v) => {
            w.write_key("type", &mut first);
            w.write_str("float");
            w.write_key("value", &mut first);
            w.write_f64(*v);
        }
        ParamValue::Int(v) => {
            w.write_key("type", &mut first);
            w.write_str("int");
            w.write_key("value", &mut first);
            w.write_i64(*v);
        }
        ParamValue::Bool(v) => {
            w.write_key("type", &mut first);
            w.write_str("bool");
            w.write_key("value", &mut first);
            w.write_bool(*v);
        }
        ParamValue::Text(v) => {
            w.write_key("type", &mut first);
            w.write_str("text");
            w.write_key("value", &mut first);
            w.write_str(v);
        }
    }
    w.end_object(false);
}

fn write_channel_json(ch: &ChannelSnapshot, w: &mut JsonWriter) {
    let mut first = true;
    w.begin_object();
    w.write_key("channel_id", &mut first);
    w.write_str(&ch.channel_id);
    w.write_key("display_name", &mut first);
    w.write_str(&ch.display_name);
    w.write_key("gain_db", &mut first);
    w.write_f64(ch.gain_db);
    w.write_key("mute", &mut first);
    w.write_bool(ch.mute);
    w.write_key("pan", &mut first);
    w.write_f64(ch.pan);
    w.write_key("params", &mut first);
    if ch.params.is_empty() {
        w.buf.push_str("{}");
    } else {
        let mut p_first = true;
        w.begin_object();
        for (k, v) in &ch.params {
            w.write_key(k, &mut p_first);
            write_param_value(v, w);
        }
        w.end_object(false);
    }
    w.write_key("solo", &mut first);
    w.write_bool(ch.solo);
    w.end_object(false);
}

fn write_state_json(state: &MixState, w: &mut JsonWriter) {
    let mut first = true;
    w.begin_object();
    w.write_key("channels", &mut first);
    if state.channels.is_empty() {
        w.buf.push_str("{}");
    } else {
        let mut c_first = true;
        w.begin_object();
        for (id, ch) in &state.channels {
            w.write_key(id, &mut c_first);
            write_channel_json(ch, w);
        }
        w.end_object(false);
    }
    w.end_object(false);
}

fn write_snapshot_json(snap: &MixSnapshot, w: &mut JsonWriter) {
    let mut first = true;
    w.begin_object();
    w.write_key("created_at_ms", &mut first);
    w.write_i64(snap.created_at_ms);
    w.write_key("id", &mut first);
    w.write_u64(snap.id);
    w.write_key("label", &mut first);
    w.write_str(&snap.label);
    w.write_key("state", &mut first);
    write_state_json(&snap.state, w);
    w.write_key("tags", &mut first);
    if snap.tags.is_empty() {
        w.buf.push_str("[]");
    } else {
        let mut t_first = true;
        w.begin_array();
        for tag in &snap.tags {
            w.write_sep(&mut t_first);
            w.write_indent();
            w.write_str(tag);
        }
        w.end_array(false);
    }
    w.end_object(false);
}

fn write_history_entry_json(entry: &HistoryEntry, w: &mut JsonWriter) {
    let mut first = true;
    w.begin_object();
    w.write_key("action", &mut first);
    w.write_str(entry.action.as_code());
    w.write_key("description", &mut first);
    w.write_str(&entry.description);
    w.write_key("previous_active_slot", &mut first);
    match entry.previous_active_slot {
        Some(idx) => w.write_u64(idx as u64),
        None => w.write_null(),
    }
    w.write_key("previous_state", &mut first);
    write_state_json(&entry.previous_state, w);
    w.write_key("sequence", &mut first);
    w.write_u64(entry.sequence);
    w.write_key("slot_index", &mut first);
    match entry.slot_index {
        Some(idx) => w.write_u64(idx as u64),
        None => w.write_null(),
    }
    w.write_key("timestamp_ms", &mut first);
    w.write_i64(entry.timestamp_ms);
    w.end_object(false);
}

fn write_matrix_json(matrix: &MixSnapshotMatrix, w: &mut JsonWriter) {
    let mut first = true;
    w.begin_object();
    w.write_key("active_slot", &mut first);
    match matrix.active_slot {
        Some(idx) => w.write_u64(idx as u64),
        None => w.write_null(),
    }
    w.write_key("current_state", &mut first);
    write_state_json(&matrix.current_state, w);
    w.write_key("history", &mut first);
    if matrix.history.is_empty() {
        w.buf.push_str("[]");
    } else {
        let mut h_first = true;
        w.begin_array();
        for entry in &matrix.history {
            w.write_sep(&mut h_first);
            w.write_indent();
            write_history_entry_json(entry, w);
        }
        w.end_array(false);
    }
    w.write_key("history_limit", &mut first);
    w.write_u64(matrix.history_limit as u64);
    w.write_key("next_history_seq", &mut first);
    w.write_u64(matrix.next_history_seq);
    w.write_key("next_snapshot_id", &mut first);
    w.write_u64(matrix.next_snapshot_id);
    w.write_key("schema_version", &mut first);
    w.write_u64(u64::from(SCHEMA_VERSION));
    w.write_key("slots", &mut first);
    let mut s_first = true;
    w.begin_array();
    for slot in &matrix.slots {
        w.write_sep(&mut s_first);
        w.write_indent();
        match slot {
            Some(snap) => write_snapshot_json(snap, w),
            None => w.write_null(),
        }
    }
    w.end_array(false);
    w.end_object(false);
}

#[derive(Debug, Clone)]
enum JsonValue {
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        Some(b)
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn err(&self, message: impl Into<String>) -> MixSnapshotError {
        MixSnapshotError::JsonParseError {
            message: message.into(),
        }
    }

    fn consume_literal(&mut self, lit: &[u8]) -> Result<(), MixSnapshotError> {
        for expected in lit {
            match self.next_byte() {
                Some(actual) if actual == *expected => {}
                _ => {
                    return Err(self.err(format!("位置 {} 处字面量不匹配", self.pos)));
                }
            }
        }
        Ok(())
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, MixSnapshotError> {
        if depth > MAX_JSON_DEPTH {
            return Err(self.err("JSON 嵌套层级超过上限"));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'n') => {
                self.consume_literal(b"null")?;
                Ok(JsonValue::Null)
            }
            Some(b't') => {
                self.consume_literal(b"true")?;
                Ok(JsonValue::Bool(true))
            }
            Some(b'f') => {
                self.consume_literal(b"false")?;
                Ok(JsonValue::Bool(false))
            }
            Some(b'"') => Ok(JsonValue::Str(self.parse_string()?)),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(_) => Err(self.err(format!("位置 {} 处出现非法字符", self.pos))),
            None => Err(self.err("JSON 意外结束")),
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, MixSnapshotError> {
        let mut value: u16 = 0;
        for _ in 0..4 {
            let b = self
                .next_byte()
                .ok_or_else(|| self.err("Unicode 转义序列不完整"))?;
            let digit = match b {
                b'0'..=b'9' => u16::from(b - b'0'),
                b'a'..=b'f' => u16::from(b - b'a' + 10),
                b'A'..=b'F' => u16::from(b - b'A' + 10),
                _ => return Err(self.err("Unicode 转义序列包含非法十六进制字符")),
            };
            value = (value << 4) | digit;
        }
        Ok(value)
    }

    fn parse_string(&mut self) -> Result<String, MixSnapshotError> {
        if self.next_byte() != Some(b'"') {
            return Err(self.err("期望字符串起始双引号"));
        }
        let mut out = String::new();
        while let Some(b) = self.peek() {
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = self.next_byte().ok_or_else(|| self.err("转义序列不完整"))?;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{08}'),
                    b'f' => out.push('\u{0C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if self.next_byte() != Some(b'\\') || self.next_byte() != Some(b'u') {
                                return Err(self.err("缺少低代理项 Unicode 转义"));
                            }
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(self.err("低代理项 Unicode 范围无效"));
                            }
                            let combined = 0x10000
                                + ((u32::from(code - 0xD800)) << 10)
                                + u32::from(low - 0xDC00);
                            let ch = char::from_u32(combined)
                                .ok_or_else(|| self.err("Unicode 码点无效"))?;
                            out.push(ch);
                        } else {
                            let ch = char::from_u32(u32::from(code))
                                .ok_or_else(|| self.err("Unicode 码点无效"))?;
                            out.push(ch);
                        }
                    }
                    _ => return Err(self.err("不支持的 JSON 转义字符")),
                }
            } else if b < 0x20 {
                return Err(self.err("字符串包含未转义控制字符"));
            } else {
                let slice = std::str::from_utf8(&self.bytes[self.pos..])
                    .map_err(|_| self.err("UTF-8 编码无效"))?;
                let ch = slice
                    .chars()
                    .next()
                    .ok_or_else(|| self.err("字符串解析意外结束"))?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err(self.err("字符串缺少闭合双引号"))
    }

    fn parse_number(&mut self) -> Result<JsonValue, MixSnapshotError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while let Some(b'0'..=b'9') = self.peek() {
                    self.pos += 1;
                }
            }
            _ => return Err(self.err("数字格式无效")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err("小数点后必须包含数字"));
            }
            while let Some(b'0'..=b'9') = self.peek() {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err("指数部分缺少数字"));
            }
            while let Some(b'0'..=b'9') = self.peek() {
                self.pos += 1;
            }
        }
        let raw = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| self.err("数字编码无效"))?;
        Ok(JsonValue::Number(raw.to_owned()))
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, MixSnapshotError> {
        if self.next_byte() != Some(b'[') {
            return Err(self.err("期望数组起始方括号"));
        }
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.next_byte() {
                Some(b',') => continue,
                Some(b']') => return Ok(JsonValue::Array(items)),
                _ => return Err(self.err("数组元素后期望逗号或右方括号")),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, MixSnapshotError> {
        if self.next_byte() != Some(b'{') {
            return Err(self.err("期望对象起始花括号"));
        }
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.next_byte() != Some(b':') {
                return Err(self.err("对象键后期望冒号"));
            }
            let val = self.parse_value(depth)?;
            map.insert(key, val);
            self.skip_ws();
            match self.next_byte() {
                Some(b',') => continue,
                Some(b'}') => return Ok(JsonValue::Object(map)),
                _ => return Err(self.err("对象字段后期望逗号或右花括号")),
            }
        }
    }
}

fn json_obj<'a>(
    v: &'a JsonValue,
    field: &str,
) -> Result<&'a BTreeMap<String, JsonValue>, MixSnapshotError> {
    match v {
        JsonValue::Object(m) => Ok(m),
        _ => Err(MixSnapshotError::JsonParseError {
            message: format!("字段 {field} 必须为 JSON 对象"),
        }),
    }
}

fn json_arr<'a>(v: &'a JsonValue, field: &str) -> Result<&'a [JsonValue], MixSnapshotError> {
    match v {
        JsonValue::Array(a) => Ok(a),
        _ => Err(MixSnapshotError::JsonParseError {
            message: format!("字段 {field} 必须为 JSON 数组"),
        }),
    }
}

fn json_field<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a JsonValue, MixSnapshotError> {
    obj.get(key)
        .ok_or_else(|| MixSnapshotError::JsonParseError {
            message: format!("缺少必需字段：{key}"),
        })
}

fn json_str<'a>(v: &'a JsonValue, field: &str) -> Result<&'a str, MixSnapshotError> {
    match v {
        JsonValue::Str(s) => Ok(s),
        _ => Err(MixSnapshotError::JsonParseError {
            message: format!("字段 {field} 必须为字符串"),
        }),
    }
}

fn json_bool(v: &JsonValue, field: &str) -> Result<bool, MixSnapshotError> {
    match v {
        JsonValue::Bool(b) => Ok(*b),
        _ => Err(MixSnapshotError::JsonParseError {
            message: format!("字段 {field} 必须为布尔值"),
        }),
    }
}

fn json_u64(v: &JsonValue, field: &str) -> Result<u64, MixSnapshotError> {
    match v {
        JsonValue::Number(s) => s
            .parse::<u64>()
            .map_err(|_| MixSnapshotError::JsonParseError {
                message: format!("字段 {field} 不是合法的无符号整数：{s}"),
            }),
        _ => Err(MixSnapshotError::JsonParseError {
            message: format!("字段 {field} 必须为无符号整数"),
        }),
    }
}

fn json_i64(v: &JsonValue, field: &str) -> Result<i64, MixSnapshotError> {
    match v {
        JsonValue::Number(s) => s
            .parse::<i64>()
            .map_err(|_| MixSnapshotError::JsonParseError {
                message: format!("字段 {field} 不是合法的整数：{s}"),
            }),
        _ => Err(MixSnapshotError::JsonParseError {
            message: format!("字段 {field} 必须为整数"),
        }),
    }
}

fn json_f64(v: &JsonValue, field: &str) -> Result<f64, MixSnapshotError> {
    match v {
        JsonValue::Number(s) => {
            let parsed = s
                .parse::<f64>()
                .map_err(|_| MixSnapshotError::JsonParseError {
                    message: format!("字段 {field} 不是合法的浮点数：{s}"),
                })?;
            if !parsed.is_finite() {
                return Err(MixSnapshotError::JsonParseError {
                    message: format!("字段 {field} 必须为有限浮点数"),
                });
            }
            Ok(normalize_f64(parsed))
        }
        _ => Err(MixSnapshotError::JsonParseError {
            message: format!("字段 {field} 必须为浮点数"),
        }),
    }
}

fn json_opt_usize(v: &JsonValue, field: &str) -> Result<Option<usize>, MixSnapshotError> {
    match v {
        JsonValue::Null => Ok(None),
        JsonValue::Number(_) => {
            let n = json_u64(v, field)?;
            Ok(Some(n as usize))
        }
        _ => Err(MixSnapshotError::JsonParseError {
            message: format!("字段 {field} 必须为非负整数或 null"),
        }),
    }
}

fn parse_param_value_from_json(v: &JsonValue, key: &str) -> Result<ParamValue, MixSnapshotError> {
    let obj = json_obj(v, key)?;
    let kind = json_str(json_field(obj, "type")?, "type")?;
    let val = json_field(obj, "value")?;
    match kind {
        "float" => Ok(ParamValue::Float(json_f64(val, "value")?)),
        "int" => Ok(ParamValue::Int(json_i64(val, "value")?)),
        "bool" => Ok(ParamValue::Bool(json_bool(val, "value")?)),
        "text" => Ok(ParamValue::Text(json_str(val, "value")?.to_owned())),
        other => Err(MixSnapshotError::JsonParseError {
            message: format!("未知参数类型：{other}"),
        }),
    }
}

fn parse_channel_from_json(v: &JsonValue) -> Result<ChannelSnapshot, MixSnapshotError> {
    let obj = json_obj(v, "channel")?;
    let channel_id = json_str(json_field(obj, "channel_id")?, "channel_id")?.to_owned();
    let display_name = json_str(json_field(obj, "display_name")?, "display_name")?.to_owned();
    let gain_db = json_f64(json_field(obj, "gain_db")?, "gain_db")?;
    let pan = json_f64(json_field(obj, "pan")?, "pan")?;
    let mute = json_bool(json_field(obj, "mute")?, "mute")?;
    let solo = json_bool(json_field(obj, "solo")?, "solo")?;
    let mut channel = ChannelSnapshot::new(channel_id, display_name, gain_db, pan, mute, solo)?;
    let params_obj = json_obj(json_field(obj, "params")?, "params")?;
    for (k, pv) in params_obj {
        channel.set_param(k.clone(), parse_param_value_from_json(pv, k)?)?;
    }
    Ok(channel)
}

fn parse_state_from_json(v: &JsonValue, field: &str) -> Result<MixState, MixSnapshotError> {
    let obj = json_obj(v, field)?;
    let channels_obj = json_obj(json_field(obj, "channels")?, "channels")?;
    let mut state = MixState::new();
    for (id, cv) in channels_obj {
        let ch = parse_channel_from_json(cv)?;
        if &ch.channel_id != id {
            return Err(MixSnapshotError::InvalidChannelId {
                channel_id: id.clone(),
            });
        }
        state.insert_channel(ch)?;
    }
    Ok(state)
}

fn parse_snapshot_from_json(v: &JsonValue) -> Result<MixSnapshot, MixSnapshotError> {
    let obj = json_obj(v, "snapshot")?;
    let id = json_u64(json_field(obj, "id")?, "id")?;
    let label = json_str(json_field(obj, "label")?, "label")?.to_owned();
    let created_at_ms = json_i64(json_field(obj, "created_at_ms")?, "created_at_ms")?;
    let state = parse_state_from_json(json_field(obj, "state")?, "state")?;
    let tags_arr = json_arr(json_field(obj, "tags")?, "tags")?;
    let mut tags = Vec::with_capacity(tags_arr.len());
    for item in tags_arr {
        tags.push(json_str(item, "tags[]")?.to_owned());
    }
    MixSnapshot::new(id, label, tags, created_at_ms, state)
}

fn parse_history_entry_from_json(v: &JsonValue) -> Result<HistoryEntry, MixSnapshotError> {
    let obj = json_obj(v, "history[]")?;
    let sequence = json_u64(json_field(obj, "sequence")?, "sequence")?;
    let timestamp_ms = json_i64(json_field(obj, "timestamp_ms")?, "timestamp_ms")?;
    validate_timestamp(timestamp_ms)?;
    let action_code = json_str(json_field(obj, "action")?, "action")?;
    let action = HistoryAction::from_code(action_code)?;
    let slot_index = json_opt_usize(json_field(obj, "slot_index")?, "slot_index")?;
    if let Some(idx) = slot_index {
        validate_slot_index(idx)?;
    }
    let description = json_str(json_field(obj, "description")?, "description")?.to_owned();
    let previous_state =
        parse_state_from_json(json_field(obj, "previous_state")?, "previous_state")?;
    let previous_active_slot = json_opt_usize(
        json_field(obj, "previous_active_slot")?,
        "previous_active_slot",
    )?;
    if let Some(idx) = previous_active_slot {
        validate_slot_index(idx)?;
    }
    Ok(HistoryEntry {
        sequence,
        timestamp_ms,
        action,
        slot_index,
        description,
        previous_state,
        previous_active_slot,
    })
}

fn parse_matrix_from_json(root: &JsonValue) -> Result<MixSnapshotMatrix, MixSnapshotError> {
    let obj = json_obj(root, "root")?;
    let version = json_u64(json_field(obj, "schema_version")?, "schema_version")?;
    if version != u64::from(SCHEMA_VERSION) {
        return Err(MixSnapshotError::JsonParseError {
            message: format!("不支持的快照矩阵协议版本：{version}"),
        });
    }
    let history_limit = json_u64(json_field(obj, "history_limit")?, "history_limit")? as usize;
    if history_limit == 0 || history_limit > MAX_HISTORY_LIMIT {
        return Err(MixSnapshotError::HistoryLimitInvalid {
            limit: history_limit,
        });
    }
    let active_slot = json_opt_usize(json_field(obj, "active_slot")?, "active_slot")?;
    if let Some(idx) = active_slot {
        validate_slot_index(idx)?;
    }
    let current_state = parse_state_from_json(json_field(obj, "current_state")?, "current_state")?;
    let next_snapshot_id = json_u64(json_field(obj, "next_snapshot_id")?, "next_snapshot_id")?;
    let next_history_seq = json_u64(json_field(obj, "next_history_seq")?, "next_history_seq")?;

    let slots_arr = json_arr(json_field(obj, "slots")?, "slots")?;
    if slots_arr.len() != MAX_SNAPSHOT_SLOTS {
        return Err(MixSnapshotError::JsonParseError {
            message: format!(
                "快照槽位数组长度必须为 {MAX_SNAPSHOT_SLOTS}，实际为 {}",
                slots_arr.len()
            ),
        });
    }

    let mut slots: [Option<MixSnapshot>; MAX_SNAPSHOT_SLOTS] = std::array::from_fn(|_| None);
    let mut seen_ids = BTreeSet::new();
    for (idx, item) in slots_arr.iter().enumerate() {
        match item {
            JsonValue::Null => {}
            _ => {
                let snap = parse_snapshot_from_json(item)?;
                if !seen_ids.insert(snap.id) {
                    return Err(MixSnapshotError::DuplicateSnapshotId {
                        snapshot_id: snap.id,
                    });
                }
                slots[idx] = Some(snap);
            }
        }
    }

    let history_arr = json_arr(json_field(obj, "history")?, "history")?;
    if history_arr.len() > history_limit {
        return Err(MixSnapshotError::CapacityExceeded {
            kind: "回滚历史",
            max: history_limit,
        });
    }
    let mut history = VecDeque::with_capacity(history_arr.len());
    for item in history_arr {
        history.push_back(parse_history_entry_from_json(item)?);
    }

    Ok(MixSnapshotMatrix {
        slots,
        active_slot,
        current_state,
        next_snapshot_id,
        next_history_seq,
        history_limit,
        history,
    })
}

#[cfg(test)]
mod tests;
