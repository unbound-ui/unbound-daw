use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MIN_BPM_MILLI: u64 = 20_000;
const MAX_BPM_MILLI: u64 = 999_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_PAN_PERMILLE: i16 = -1_000;
const MAX_PAN_PERMILLE: i16 = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeSpecError {
    EmptyField {
        entity: &'static str,
        field: &'static str,
    },
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidTempo {
        bpm_milli: u64,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidBitDepth {
        bit_depth: u16,
    },
    InvalidPan {
        track_id: String,
        pan_permille: i16,
    },
    InvalidClipLength {
        clip_id: String,
    },
    InvalidFadeBounds {
        clip_id: String,
        fade_in_tick: u64,
        fade_out_tick: u64,
        length_tick: u64,
    },
    MissingTrackReference {
        entity: &'static str,
        entity_id: String,
        track_id: String,
    },
    InvalidPolicy {
        reason: String,
    },
    InvalidCustomValue {
        conflict_id: String,
        value: String,
        reason: String,
    },
    MissingResolution {
        conflict_id: String,
    },
    ConflictLimitExceeded {
        found: usize,
        limit: usize,
    },
}

impl fmt::Display for MergeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { entity, field } => {
                write!(f, "字段不能为空：{entity}.{field}")
            }
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率超出合法范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）：{rate_hz}"
                )
            }
            Self::InvalidTempo { bpm_milli } => {
                write!(
                    f,
                    "速度超出合法范围（{MIN_BPM_MILLI}..={MAX_BPM_MILLI} 毫拍/分）：{bpm_milli}"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号非法：{numerator}/{denominator}")
            }
            Self::InvalidBitDepth { bit_depth } => {
                write!(f, "位深度非法（仅支持 16/24/32）：{bit_depth}")
            }
            Self::InvalidPan {
                track_id,
                pan_permille,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 声像超出范围（{MIN_PAN_PERMILLE}..={MAX_PAN_PERMILLE}）：{pan_permille}"
                )
            }
            Self::InvalidClipLength { clip_id } => {
                write!(f, "片段 {clip_id} 长度必须大于零")
            }
            Self::InvalidFadeBounds {
                clip_id,
                fade_in_tick,
                fade_out_tick,
                length_tick,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 淡入淡出超出长度：fade_in={fade_in_tick}, fade_out={fade_out_tick}, length={length_tick}"
                )
            }
            Self::MissingTrackReference {
                entity,
                entity_id,
                track_id,
            } => {
                write!(f, "{entity} {entity_id} 引用了不存在的轨道：{track_id}")
            }
            Self::InvalidPolicy { reason } => {
                write!(f, "合并策略配置无效：{reason}")
            }
            Self::InvalidCustomValue {
                conflict_id,
                value,
                reason,
            } => {
                write!(f, "冲突 {conflict_id} 的自定义值 {value} 无效：{reason}")
            }
            Self::MissingResolution { conflict_id } => {
                write!(f, "阻塞冲突缺少消解决策：{conflict_id}")
            }
            Self::ConflictLimitExceeded { found, limit } => {
                write!(f, "冲突数量超出策略上限：当前 {found}，上限 {limit}")
            }
        }
    }
}

impl Error for MergeSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveKind {
    Linear,
    Step,
    Exponential,
    Logarithmic,
    SCurve,
}

impl CurveKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Step => "step",
            Self::Exponential => "exponential",
            Self::Logarithmic => "logarithmic",
            Self::SCurve => "s_curve",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMeta {
    pub project_id: String,
    pub title: String,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub bpm_milli: u64,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub author: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackState {
    pub track_id: String,
    pub name: String,
    pub order_index: u32,
    pub gain_mb: i32,
    pub pan_permille: i16,
    pub muted: bool,
    pub solo: bool,
    pub frozen: bool,
    pub armed: bool,
    pub bus_target: Option<String>,
    pub color_rgb: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipState {
    pub clip_id: String,
    pub track_id: String,
    pub name: String,
    pub start_tick: u64,
    pub length_tick: u64,
    pub source_offset_tick: u64,
    pub gain_mb: i32,
    pub muted: bool,
    pub media_ref: String,
    pub fade_in_tick: u64,
    pub fade_out_tick: u64,
    pub pitch_semitones_milli: i32,
}

impl ClipState {
    pub fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.length_tick)
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        if self.track_id != other.track_id {
            return false;
        }
        self.start_tick < other.end_tick() && other.start_tick < self.end_tick()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationPoint {
    pub point_id: String,
    pub track_id: String,
    pub param_key: String,
    pub tick: u64,
    pub value_micro: i64,
    pub curve_kind: CurveKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerState {
    pub marker_id: String,
    pub label: String,
    pub tick: u64,
    pub color_rgb: u32,
    pub is_loop_bound: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSlotState {
    pub slot_id: String,
    pub track_id: String,
    pub slot_index: u16,
    pub plugin_uri: String,
    pub bypassed: bool,
    pub preset_hash: u64,
    pub param_blob_hash: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSnapshot {
    pub meta: ProjectMeta,
    pub tracks: BTreeMap<String, TrackState>,
    pub clips: BTreeMap<String, ClipState>,
    pub automation_points: BTreeMap<String, AutomationPoint>,
    pub markers: BTreeMap<String, MarkerState>,
    pub plugin_slots: BTreeMap<String, PluginSlotState>,
}

impl ProjectSnapshot {
    pub fn validate(&self) -> Result<(), MergeSpecError> {
        ensure_non_empty("meta", "project_id", &self.meta.project_id)?;
        ensure_non_empty("meta", "title", &self.meta.title)?;
        if self.meta.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.meta.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(MergeSpecError::InvalidSampleRate {
                rate_hz: self.meta.sample_rate_hz,
            });
        }
        if self.meta.bpm_milli < MIN_BPM_MILLI || self.meta.bpm_milli > MAX_BPM_MILLI {
            return Err(MergeSpecError::InvalidTempo {
                bpm_milli: self.meta.bpm_milli,
            });
        }
        let den_ok = matches!(self.meta.time_sig_den, 1 | 2 | 4 | 8 | 16 | 32);
        if self.meta.time_sig_num == 0 || self.meta.time_sig_num > 32 || !den_ok {
            return Err(MergeSpecError::InvalidTimeSignature {
                numerator: self.meta.time_sig_num,
                denominator: self.meta.time_sig_den,
            });
        }
        if !matches!(self.meta.bit_depth, 16 | 24 | 32) {
            return Err(MergeSpecError::InvalidBitDepth {
                bit_depth: self.meta.bit_depth,
            });
        }

        for (key, track) in &self.tracks {
            ensure_non_empty("track", "key", key)?;
            ensure_non_empty("track", "track_id", &track.track_id)?;
            ensure_non_empty("track", "name", &track.name)?;
            if track.pan_permille < MIN_PAN_PERMILLE || track.pan_permille > MAX_PAN_PERMILLE {
                return Err(MergeSpecError::InvalidPan {
                    track_id: track.track_id.clone(),
                    pan_permille: track.pan_permille,
                });
            }
        }

        for (key, clip) in &self.clips {
            ensure_non_empty("clip", "key", key)?;
            ensure_non_empty("clip", "clip_id", &clip.clip_id)?;
            if clip.length_tick == 0 {
                return Err(MergeSpecError::InvalidClipLength {
                    clip_id: clip.clip_id.clone(),
                });
            }
            if clip.fade_in_tick.saturating_add(clip.fade_out_tick) > clip.length_tick {
                return Err(MergeSpecError::InvalidFadeBounds {
                    clip_id: clip.clip_id.clone(),
                    fade_in_tick: clip.fade_in_tick,
                    fade_out_tick: clip.fade_out_tick,
                    length_tick: clip.length_tick,
                });
            }
            if !self.tracks.contains_key(&clip.track_id) {
                return Err(MergeSpecError::MissingTrackReference {
                    entity: "clip",
                    entity_id: clip.clip_id.clone(),
                    track_id: clip.track_id.clone(),
                });
            }
        }

        for (key, point) in &self.automation_points {
            ensure_non_empty("automation_point", "key", key)?;
            ensure_non_empty("automation_point", "point_id", &point.point_id)?;
            ensure_non_empty("automation_point", "param_key", &point.param_key)?;
            if !self.tracks.contains_key(&point.track_id) {
                return Err(MergeSpecError::MissingTrackReference {
                    entity: "automation_point",
                    entity_id: point.point_id.clone(),
                    track_id: point.track_id.clone(),
                });
            }
        }

        for (key, marker) in &self.markers {
            ensure_non_empty("marker", "key", key)?;
            ensure_non_empty("marker", "marker_id", &marker.marker_id)?;
            ensure_non_empty("marker", "label", &marker.label)?;
        }

        for (key, slot) in &self.plugin_slots {
            ensure_non_empty("plugin_slot", "key", key)?;
            ensure_non_empty("plugin_slot", "slot_id", &slot.slot_id)?;
            ensure_non_empty("plugin_slot", "plugin_uri", &slot.plugin_uri)?;
            if !self.tracks.contains_key(&slot.track_id) {
                return Err(MergeSpecError::MissingTrackReference {
                    entity: "plugin_slot",
                    entity_id: slot.slot_id.clone(),
                    track_id: slot.track_id.clone(),
                });
            }
        }

        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hasher = FnvHasher::new();
        hasher.write_str("meta");
        hasher.write_str(&self.meta.project_id);
        hasher.write_str(&self.meta.title);
        hasher.write_u32(self.meta.sample_rate_hz);
        hasher.write_u16(self.meta.bit_depth);
        hasher.write_u64(self.meta.bpm_milli);
        hasher.write_u8(self.meta.time_sig_num);
        hasher.write_u8(self.meta.time_sig_den);
        hasher.write_str(&self.meta.author);

        hasher.write_str("tracks");
        for (k, v) in &self.tracks {
            hasher.write_str(k);
            hasher.write_str(&v.track_id);
            hasher.write_str(&v.name);
            hasher.write_u32(v.order_index);
            hasher.write_i32(v.gain_mb);
            hasher.write_i16(v.pan_permille);
            hasher.write_bool(v.muted);
            hasher.write_bool(v.solo);
            hasher.write_bool(v.frozen);
            hasher.write_bool(v.armed);
            hasher.write_opt_str(v.bus_target.as_deref());
            hasher.write_u32(v.color_rgb);
        }

        hasher.write_str("clips");
        for (k, v) in &self.clips {
            hasher.write_str(k);
            hasher.write_str(&v.clip_id);
            hasher.write_str(&v.track_id);
            hasher.write_str(&v.name);
            hasher.write_u64(v.start_tick);
            hasher.write_u64(v.length_tick);
            hasher.write_u64(v.source_offset_tick);
            hasher.write_i32(v.gain_mb);
            hasher.write_bool(v.muted);
            hasher.write_str(&v.media_ref);
            hasher.write_u64(v.fade_in_tick);
            hasher.write_u64(v.fade_out_tick);
            hasher.write_i32(v.pitch_semitones_milli);
        }

        hasher.write_str("automation_points");
        for (k, v) in &self.automation_points {
            hasher.write_str(k);
            hasher.write_str(&v.point_id);
            hasher.write_str(&v.track_id);
            hasher.write_str(&v.param_key);
            hasher.write_u64(v.tick);
            hasher.write_i64(v.value_micro);
            hasher.write_str(v.curve_kind.as_str());
        }

        hasher.write_str("markers");
        for (k, v) in &self.markers {
            hasher.write_str(k);
            hasher.write_str(&v.marker_id);
            hasher.write_str(&v.label);
            hasher.write_u64(v.tick);
            hasher.write_u32(v.color_rgb);
            hasher.write_bool(v.is_loop_bound);
        }

        hasher.write_str("plugin_slots");
        for (k, v) in &self.plugin_slots {
            hasher.write_str(k);
            hasher.write_str(&v.slot_id);
            hasher.write_str(&v.track_id);
            hasher.write_u16(v.slot_index);
            hasher.write_str(&v.plugin_uri);
            hasher.write_bool(v.bypassed);
            hasher.write_u64(v.preset_hash);
            hasher.write_u64(v.param_blob_hash);
        }

        hasher.finish()
    }
}

struct FnvHasher {
    state: u64,
}

impl FnvHasher {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.state ^= u64::from(b);
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
        self.state ^= 0xff;
        self.state = self.state.wrapping_mul(FNV_PRIME);
    }

    fn write_str(&mut self, s: &str) {
        self.write_u64(s.len() as u64);
        self.write_bytes(s.as_bytes());
    }

    fn write_opt_str(&mut self, s: Option<&str>) {
        match s {
            Some(v) => {
                self.write_bool(true);
                self.write_str(v);
            }
            None => self.write_bool(false),
        }
    }

    fn write_bool(&mut self, v: bool) {
        self.write_bytes(&[u8::from(v)]);
    }

    fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    fn write_u16(&mut self, v: u16) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_i16(&mut self, v: i16) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_i32(&mut self, v: i32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_i64(&mut self, v: i64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn finish(&self) -> u64 {
        self.state
    }
}

fn ensure_non_empty(
    entity: &'static str,
    field: &'static str,
    value: &str,
) -> Result<(), MergeSpecError> {
    if value.trim().is_empty() {
        return Err(MergeSpecError::EmptyField { entity, field });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntityKind {
    Meta,
    Track,
    Clip,
    AutomationPoint,
    Marker,
    PluginSlot,
}

impl EntityKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Meta => "工程元数据",
            Self::Track => "轨道",
            Self::Clip => "片段",
            Self::AutomationPoint => "自动化点",
            Self::Marker => "标记点",
            Self::PluginSlot => "插件槽位",
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Meta => "meta",
            Self::Track => "track",
            Self::Clip => "clip",
            Self::AutomationPoint => "automation",
            Self::Marker => "marker",
            Self::PluginSlot => "plugin_slot",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiffKind {
    Added,
    Removed,
    Modified,
}

impl DiffKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Added => "新增",
            Self::Removed => "删除",
            Self::Modified => "修改",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDelta {
    pub field_name: String,
    pub left_value: String,
    pub right_value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityDiff {
    pub entity_kind: EntityKind,
    pub entity_id: String,
    pub diff_kind: DiffKind,
    pub deltas: Vec<FieldDelta>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DiffStats {
    pub added_count: usize,
    pub removed_count: usize,
    pub modified_count: usize,
    pub by_entity: BTreeMap<EntityKind, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectDiff {
    pub base_fingerprint: u64,
    pub target_fingerprint: u64,
    pub entries: Vec<EntityDiff>,
    pub stats: DiffStats,
}

impl ProjectDiff {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn format_summary_zh(&self) -> String {
        if self.entries.is_empty() {
            return String::from("两个分支快照完全一致，无差异项。");
        }
        format!(
            "共检测到 {} 项差异（新增 {}，删除 {}，修改 {}）。",
            self.entries.len(),
            self.stats.added_count,
            self.stats.removed_count,
            self.stats.modified_count
        )
    }
}

pub fn compute_project_diff(left: &ProjectSnapshot, right: &ProjectSnapshot) -> ProjectDiff {
    let mut entries = Vec::new();

    let meta_deltas = diff_meta(&left.meta, &right.meta);
    if !meta_deltas.is_empty() {
        entries.push(EntityDiff {
            entity_kind: EntityKind::Meta,
            entity_id: String::from("project_meta"),
            diff_kind: DiffKind::Modified,
            deltas: meta_deltas,
        });
    }

    diff_map(
        EntityKind::Track,
        &left.tracks,
        &right.tracks,
        diff_track,
        &mut entries,
    );
    diff_map(
        EntityKind::Clip,
        &left.clips,
        &right.clips,
        diff_clip,
        &mut entries,
    );
    diff_map(
        EntityKind::AutomationPoint,
        &left.automation_points,
        &right.automation_points,
        diff_automation,
        &mut entries,
    );
    diff_map(
        EntityKind::Marker,
        &left.markers,
        &right.markers,
        diff_marker,
        &mut entries,
    );
    diff_map(
        EntityKind::PluginSlot,
        &left.plugin_slots,
        &right.plugin_slots,
        diff_plugin_slot,
        &mut entries,
    );

    let mut stats = DiffStats::default();
    for entry in &entries {
        match entry.diff_kind {
            DiffKind::Added => stats.added_count += 1,
            DiffKind::Removed => stats.removed_count += 1,
            DiffKind::Modified => stats.modified_count += 1,
        }
        *stats.by_entity.entry(entry.entity_kind).or_insert(0) += 1;
    }

    ProjectDiff {
        base_fingerprint: left.fingerprint(),
        target_fingerprint: right.fingerprint(),
        entries,
        stats,
    }
}

fn diff_map<T, F>(
    kind: EntityKind,
    left: &BTreeMap<String, T>,
    right: &BTreeMap<String, T>,
    field_differ: F,
    out: &mut Vec<EntityDiff>,
) where
    T: PartialEq,
    F: Fn(&T, &T) -> Vec<FieldDelta>,
{
    let mut all_keys = BTreeSet::new();
    for k in left.keys() {
        all_keys.insert(k.clone());
    }
    for k in right.keys() {
        all_keys.insert(k.clone());
    }
    for key in all_keys {
        match (left.get(&key), right.get(&key)) {
            (None, Some(_)) => out.push(EntityDiff {
                entity_kind: kind,
                entity_id: key,
                diff_kind: DiffKind::Added,
                deltas: Vec::new(),
            }),
            (Some(_), None) => out.push(EntityDiff {
                entity_kind: kind,
                entity_id: key,
                diff_kind: DiffKind::Removed,
                deltas: Vec::new(),
            }),
            (Some(l), Some(r)) if l != r => {
                let deltas = field_differ(l, r);
                out.push(EntityDiff {
                    entity_kind: kind,
                    entity_id: key,
                    diff_kind: DiffKind::Modified,
                    deltas,
                });
            }
            _ => {}
        }
    }
}

fn push_delta(deltas: &mut Vec<FieldDelta>, field: &str, left: String, right: String) {
    if left != right {
        deltas.push(FieldDelta {
            field_name: String::from(field),
            left_value: left,
            right_value: right,
        });
    }
}

fn diff_meta(l: &ProjectMeta, r: &ProjectMeta) -> Vec<FieldDelta> {
    let mut d = Vec::new();
    push_delta(
        &mut d,
        "project_id",
        l.project_id.clone(),
        r.project_id.clone(),
    );
    push_delta(&mut d, "title", l.title.clone(), r.title.clone());
    push_delta(
        &mut d,
        "sample_rate_hz",
        l.sample_rate_hz.to_string(),
        r.sample_rate_hz.to_string(),
    );
    push_delta(
        &mut d,
        "bit_depth",
        l.bit_depth.to_string(),
        r.bit_depth.to_string(),
    );
    push_delta(
        &mut d,
        "bpm_milli",
        l.bpm_milli.to_string(),
        r.bpm_milli.to_string(),
    );
    push_delta(
        &mut d,
        "time_sig_num",
        l.time_sig_num.to_string(),
        r.time_sig_num.to_string(),
    );
    push_delta(
        &mut d,
        "time_sig_den",
        l.time_sig_den.to_string(),
        r.time_sig_den.to_string(),
    );
    push_delta(&mut d, "author", l.author.clone(), r.author.clone());
    d
}

fn diff_track(l: &TrackState, r: &TrackState) -> Vec<FieldDelta> {
    let mut d = Vec::new();
    push_delta(&mut d, "name", l.name.clone(), r.name.clone());
    push_delta(
        &mut d,
        "order_index",
        l.order_index.to_string(),
        r.order_index.to_string(),
    );
    push_delta(
        &mut d,
        "gain_mb",
        l.gain_mb.to_string(),
        r.gain_mb.to_string(),
    );
    push_delta(
        &mut d,
        "pan_permille",
        l.pan_permille.to_string(),
        r.pan_permille.to_string(),
    );
    push_delta(&mut d, "muted", l.muted.to_string(), r.muted.to_string());
    push_delta(&mut d, "solo", l.solo.to_string(), r.solo.to_string());
    push_delta(&mut d, "frozen", l.frozen.to_string(), r.frozen.to_string());
    push_delta(&mut d, "armed", l.armed.to_string(), r.armed.to_string());
    push_delta(
        &mut d,
        "bus_target",
        match l.bus_target.as_deref() {
            Some(v) => String::from(v),
            None => String::from("<none>"),
        },
        match r.bus_target.as_deref() {
            Some(v) => String::from(v),
            None => String::from("<none>"),
        },
    );
    push_delta(
        &mut d,
        "color_rgb",
        l.color_rgb.to_string(),
        r.color_rgb.to_string(),
    );
    d
}

fn diff_clip(l: &ClipState, r: &ClipState) -> Vec<FieldDelta> {
    let mut d = Vec::new();
    push_delta(&mut d, "track_id", l.track_id.clone(), r.track_id.clone());
    push_delta(&mut d, "name", l.name.clone(), r.name.clone());
    push_delta(
        &mut d,
        "start_tick",
        l.start_tick.to_string(),
        r.start_tick.to_string(),
    );
    push_delta(
        &mut d,
        "length_tick",
        l.length_tick.to_string(),
        r.length_tick.to_string(),
    );
    push_delta(
        &mut d,
        "source_offset_tick",
        l.source_offset_tick.to_string(),
        r.source_offset_tick.to_string(),
    );
    push_delta(
        &mut d,
        "gain_mb",
        l.gain_mb.to_string(),
        r.gain_mb.to_string(),
    );
    push_delta(&mut d, "muted", l.muted.to_string(), r.muted.to_string());
    push_delta(
        &mut d,
        "media_ref",
        l.media_ref.clone(),
        r.media_ref.clone(),
    );
    push_delta(
        &mut d,
        "fade_in_tick",
        l.fade_in_tick.to_string(),
        r.fade_in_tick.to_string(),
    );
    push_delta(
        &mut d,
        "fade_out_tick",
        l.fade_out_tick.to_string(),
        r.fade_out_tick.to_string(),
    );
    push_delta(
        &mut d,
        "pitch_semitones_milli",
        l.pitch_semitones_milli.to_string(),
        r.pitch_semitones_milli.to_string(),
    );
    d
}

fn diff_automation(l: &AutomationPoint, r: &AutomationPoint) -> Vec<FieldDelta> {
    let mut d = Vec::new();
    push_delta(&mut d, "track_id", l.track_id.clone(), r.track_id.clone());
    push_delta(
        &mut d,
        "param_key",
        l.param_key.clone(),
        r.param_key.clone(),
    );
    push_delta(&mut d, "tick", l.tick.to_string(), r.tick.to_string());
    push_delta(
        &mut d,
        "value_micro",
        l.value_micro.to_string(),
        r.value_micro.to_string(),
    );
    push_delta(
        &mut d,
        "curve_kind",
        String::from(l.curve_kind.as_str()),
        String::from(r.curve_kind.as_str()),
    );
    d
}

fn diff_marker(l: &MarkerState, r: &MarkerState) -> Vec<FieldDelta> {
    let mut d = Vec::new();
    push_delta(&mut d, "label", l.label.clone(), r.label.clone());
    push_delta(&mut d, "tick", l.tick.to_string(), r.tick.to_string());
    push_delta(
        &mut d,
        "color_rgb",
        l.color_rgb.to_string(),
        r.color_rgb.to_string(),
    );
    push_delta(
        &mut d,
        "is_loop_bound",
        l.is_loop_bound.to_string(),
        r.is_loop_bound.to_string(),
    );
    d
}

fn diff_plugin_slot(l: &PluginSlotState, r: &PluginSlotState) -> Vec<FieldDelta> {
    let mut d = Vec::new();
    push_delta(&mut d, "track_id", l.track_id.clone(), r.track_id.clone());
    push_delta(
        &mut d,
        "slot_index",
        l.slot_index.to_string(),
        r.slot_index.to_string(),
    );
    push_delta(
        &mut d,
        "plugin_uri",
        l.plugin_uri.clone(),
        r.plugin_uri.clone(),
    );
    push_delta(
        &mut d,
        "bypassed",
        l.bypassed.to_string(),
        r.bypassed.to_string(),
    );
    push_delta(
        &mut d,
        "preset_hash",
        l.preset_hash.to_string(),
        r.preset_hash.to_string(),
    );
    push_delta(
        &mut d,
        "param_blob_hash",
        l.param_blob_hash.to_string(),
        r.param_blob_hash.to_string(),
    );
    d
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResolutionStrategy {
    ManualAbort,
    PreferOurs,
    PreferTheirs,
    NumericBlend,
    KeepBothWithRename,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergePolicy {
    pub default_strategy: ResolutionStrategy,
    pub auto_merge_non_overlapping_fields: bool,
    pub detect_clip_time_overlap: bool,
    pub detect_track_delete_vs_child_edit: bool,
    pub detect_plugin_slot_collision: bool,
    pub max_conflicts_before_halt: usize,
    pub rename_suffix_theirs: String,
}

impl Default for MergePolicy {
    fn default() -> Self {
        Self {
            default_strategy: ResolutionStrategy::ManualAbort,
            auto_merge_non_overlapping_fields: true,
            detect_clip_time_overlap: true,
            detect_track_delete_vs_child_edit: true,
            detect_plugin_slot_collision: true,
            max_conflicts_before_halt: 128,
            rename_suffix_theirs: String::from("_theirs"),
        }
    }
}

impl MergePolicy {
    pub fn validate(&self) -> Result<(), MergeSpecError> {
        if self.max_conflicts_before_halt == 0 {
            return Err(MergeSpecError::InvalidPolicy {
                reason: String::from("最大冲突上限必须大于零"),
            });
        }
        if self.rename_suffix_theirs.trim().is_empty() {
            return Err(MergeSpecError::InvalidPolicy {
                reason: String::from("重命名后缀不能为空"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictKind {
    BothModifiedSameField,
    ModifyVsDelete,
    DeleteVsModify,
    BothAddedDifferent,
    TrackDeleteChildEdit,
    ClipTimeOverlap,
    PluginSlotCollision,
}

impl ConflictKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::BothModifiedSameField => "双端修改同一字段",
            Self::ModifyVsDelete => "我方修改而对方删除",
            Self::DeleteVsModify => "我方删除而对方修改",
            Self::BothAddedDifferent => "双端新增同标识不同内容",
            Self::TrackDeleteChildEdit => "删除轨道与编辑子对象冲突",
            Self::ClipTimeOverlap => "同轨片段时间区间重叠",
            Self::PluginSlotCollision => "同轨插件槽位索引冲突",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictSeverity {
    Info,
    Warning,
    Blocking,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeConflict {
    pub conflict_id: String,
    pub entity_kind: EntityKind,
    pub entity_id: String,
    pub field_name: Option<String>,
    pub kind: ConflictKind,
    pub severity: ConflictSeverity,
    pub base_summary: String,
    pub ours_summary: String,
    pub theirs_summary: String,
    pub message_zh: String,
    pub resolved_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolutionChoice {
    TakeOurs,
    TakeTheirs,
    TakeBase,
    NumericAverage,
    KeepBothRenamed,
    CustomValue(String),
}

impl ResolutionChoice {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::TakeOurs => "采用我方",
            Self::TakeTheirs => "采用对方",
            Self::TakeBase => "回退基线",
            Self::NumericAverage => "数值均值融合",
            Self::KeepBothRenamed => "双方保留并重命名",
            Self::CustomValue(_) => "使用自定义值",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConflictResolutionLedger {
    pub decisions: BTreeMap<String, ResolutionChoice>,
}

impl ConflictResolutionLedger {
    pub fn new() -> Self {
        Self {
            decisions: BTreeMap::new(),
        }
    }

    pub fn record(&mut self, conflict_id: String, choice: ResolutionChoice) {
        self.decisions.insert(conflict_id, choice);
    }

    pub fn get(&self, conflict_id: &str) -> Option<&ResolutionChoice> {
        self.decisions.get(conflict_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeOutcome {
    Clean,
    AutoMerged,
    MergedWithResolutions,
    HaltedWithConflicts,
}

impl MergeOutcome {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Clean => "无冲突完全合并",
            Self::AutoMerged => "字段级自动合并成功",
            Self::MergedWithResolutions => "经冲突消解后合并成功",
            Self::HaltedWithConflicts => "存在未消解冲突已中止",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeReport {
    pub outcome: MergeOutcome,
    pub merged: Option<ProjectSnapshot>,
    pub conflicts: Vec<MergeConflict>,
    pub unresolved_count: usize,
    pub auto_resolved_count: usize,
    pub manual_resolved_count: usize,
    pub base_fingerprint: u64,
    pub ours_fingerprint: u64,
    pub theirs_fingerprint: u64,
    pub merged_fingerprint: Option<u64>,
    pub audit_log: Vec<String>,
}

impl MergeReport {
    pub fn format_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("合并结论：{}", self.outcome.label_zh()));
        lines.push(format!(
            "统计：自动消解 {}，手工消解 {}，未消解 {}",
            self.auto_resolved_count, self.manual_resolved_count, self.unresolved_count
        ));
        for c in &self.conflicts {
            let status = match c.resolved_by.as_deref() {
                Some(v) => v,
                None => "未消解",
            };
            lines.push(format!(
                "- [{}] {} ({})：{} => {}",
                c.conflict_id,
                c.entity_kind.label_zh(),
                c.kind.label_zh(),
                c.message_zh,
                status
            ));
        }
        lines.join("\n")
    }
}

struct MergeCtx<'a> {
    policy: &'a MergePolicy,
    ledger: &'a ConflictResolutionLedger,
    conflicts: Vec<MergeConflict>,
    auto_resolved: usize,
    manual_resolved: usize,
    unresolved: usize,
    audit_log: Vec<String>,
}

impl<'a> MergeCtx<'a> {
    fn new(policy: &'a MergePolicy, ledger: &'a ConflictResolutionLedger) -> Self {
        Self {
            policy,
            ledger,
            conflicts: Vec::new(),
            auto_resolved: 0,
            manual_resolved: 0,
            unresolved: 0,
            audit_log: Vec::new(),
        }
    }

    fn choose_for_conflict(
        &mut self,
        conflict_id: &str,
        allow_numeric: bool,
        allow_keep_both: bool,
    ) -> Option<(ResolutionChoice, &'static str)> {
        if let Some(choice) = self.ledger.get(conflict_id) {
            self.manual_resolved += 1;
            return Some((choice.clone(), "手工决策账本"));
        }
        match self.policy.default_strategy {
            ResolutionStrategy::ManualAbort => {
                self.unresolved += 1;
                None
            }
            ResolutionStrategy::PreferOurs => {
                self.auto_resolved += 1;
                Some((ResolutionChoice::TakeOurs, "策略默认保留我方"))
            }
            ResolutionStrategy::PreferTheirs => {
                self.auto_resolved += 1;
                Some((ResolutionChoice::TakeTheirs, "策略默认采用对方"))
            }
            ResolutionStrategy::NumericBlend => {
                if allow_numeric {
                    self.auto_resolved += 1;
                    Some((ResolutionChoice::NumericAverage, "策略数值均值融合"))
                } else {
                    self.unresolved += 1;
                    None
                }
            }
            ResolutionStrategy::KeepBothWithRename => {
                if allow_keep_both {
                    self.auto_resolved += 1;
                    Some((ResolutionChoice::KeepBothRenamed, "策略双方保留并重命名"))
                } else {
                    self.unresolved += 1;
                    None
                }
            }
        }
    }

    fn push_conflict(
        &mut self,
        conflict_id: String,
        entity_kind: EntityKind,
        entity_id: String,
        field_name: Option<String>,
        kind: ConflictKind,
        severity: ConflictSeverity,
        base_summary: String,
        ours_summary: String,
        theirs_summary: String,
        message_zh: String,
        resolved_by: Option<String>,
    ) {
        self.conflicts.push(MergeConflict {
            conflict_id,
            entity_kind,
            entity_id,
            field_name,
            kind,
            severity,
            base_summary,
            ours_summary,
            theirs_summary,
            message_zh,
            resolved_by,
        });
    }
}

fn make_conflict_id(kind: EntityKind, entity_id: &str, field: Option<&str>) -> String {
    match field {
        Some(f) => format!("{}:{}:{}", kind.code(), entity_id, f),
        None => format!("{}:{}", kind.code(), entity_id),
    }
}

fn avg_i32(a: i32, b: i32) -> i32 {
    let sum = i64::from(a) + i64::from(b);
    (sum / 2) as i32
}

fn avg_i16(a: i16, b: i16) -> i16 {
    let sum = i32::from(a) + i32::from(b);
    (sum / 2) as i16
}

fn avg_u64(a: u64, b: u64) -> u64 {
    let low = a.min(b);
    let high = a.max(b);
    low + (high - low) / 2
}

fn avg_i64(a: i64, b: i64) -> i64 {
    let sum = i128::from(a) + i128::from(b);
    (sum / 2) as i64
}

fn merge_field<T: Clone + PartialEq + fmt::Display>(
    ctx: &mut MergeCtx<'_>,
    entity_kind: EntityKind,
    entity_id: &str,
    field_name: &str,
    base: &T,
    ours: &T,
    theirs: &T,
    blend_fn: Option<fn(&T, &T) -> T>,
    parse_fn: Option<fn(&str, &str) -> Result<T, MergeSpecError>>,
) -> Result<T, MergeSpecError> {
    if ours == theirs {
        return Ok(ours.clone());
    }
    if ours == base {
        return Ok(theirs.clone());
    }
    if theirs == base {
        return Ok(ours.clone());
    }
    let cid = make_conflict_id(entity_kind, entity_id, Some(field_name));
    let resolved = ctx.choose_for_conflict(&cid, blend_fn.is_some(), false);
    let (value, resolved_label) = match resolved {
        Some((ResolutionChoice::TakeOurs, src)) => (ours.clone(), Some(format!("{src}：采用我方"))),
        Some((ResolutionChoice::TakeTheirs, src)) => {
            (theirs.clone(), Some(format!("{src}：采用对方")))
        }
        Some((ResolutionChoice::TakeBase, src)) => (base.clone(), Some(format!("{src}：回退基线"))),
        Some((ResolutionChoice::NumericAverage, src)) => match blend_fn {
            Some(f) => (f(ours, theirs), Some(format!("{src}：均值融合"))),
            None => (ours.clone(), Some(format!("{src}：不支持均值，回退我方"))),
        },
        Some((ResolutionChoice::CustomValue(raw), src)) => match parse_fn {
            Some(pf) => {
                let parsed = pf(&cid, &raw)?;
                (parsed, Some(format!("{src}：自定义值 {raw}")))
            }
            None => {
                return Err(MergeSpecError::InvalidCustomValue {
                    conflict_id: cid,
                    value: raw,
                    reason: String::from("该字段不支持自定义解析"),
                });
            }
        },
        Some((ResolutionChoice::KeepBothRenamed, src)) => {
            (ours.clone(), Some(format!("{src}：标量字段回退我方")))
        }
        None => (ours.clone(), None),
    };

    ctx.push_conflict(
        cid,
        entity_kind,
        String::from(entity_id),
        Some(String::from(field_name)),
        ConflictKind::BothModifiedSameField,
        ConflictSeverity::Blocking,
        base.to_string(),
        ours.to_string(),
        theirs.to_string(),
        format!(
            "{} {} 的字段 {} 在两个分支均被修改（base={}, ours={}, theirs={}）",
            entity_kind.label_zh(),
            entity_id,
            field_name,
            base,
            ours,
            theirs
        ),
        resolved_label,
    );
    Ok(value)
}

fn merge_opt_string_field(
    ctx: &mut MergeCtx<'_>,
    entity_kind: EntityKind,
    entity_id: &str,
    field_name: &str,
    base: &Option<String>,
    ours: &Option<String>,
    theirs: &Option<String>,
) -> Option<String> {
    if ours == theirs {
        return ours.clone();
    }
    if ours == base {
        return theirs.clone();
    }
    if theirs == base {
        return ours.clone();
    }
    let cid = make_conflict_id(entity_kind, entity_id, Some(field_name));
    let resolved = ctx.choose_for_conflict(&cid, false, false);
    let (value, label) = match resolved {
        Some((ResolutionChoice::TakeOurs, src)) => (ours.clone(), Some(format!("{src}：采用我方"))),
        Some((ResolutionChoice::TakeTheirs, src)) => {
            (theirs.clone(), Some(format!("{src}：采用对方")))
        }
        Some((ResolutionChoice::TakeBase, src)) => (base.clone(), Some(format!("{src}：回退基线"))),
        Some((ResolutionChoice::CustomValue(raw), src)) => {
            let opt = if raw == "<none>" || raw.trim().is_empty() {
                None
            } else {
                Some(raw.clone())
            };
            (opt, Some(format!("{src}：自定义值 {raw}")))
        }
        Some((_, src)) => (ours.clone(), Some(format!("{src}：回退我方"))),
        None => (ours.clone(), None),
    };
    ctx.push_conflict(
        cid,
        entity_kind,
        String::from(entity_id),
        Some(String::from(field_name)),
        ConflictKind::BothModifiedSameField,
        ConflictSeverity::Blocking,
        match base.as_deref() {
            Some(v) => String::from(v),
            None => String::from("<none>"),
        },
        match ours.as_deref() {
            Some(v) => String::from(v),
            None => String::from("<none>"),
        },
        match theirs.as_deref() {
            Some(v) => String::from(v),
            None => String::from("<none>"),
        },
        format!(
            "{} {} 的字段 {} 在两个分支均被修改",
            entity_kind.label_zh(),
            entity_id,
            field_name
        ),
        label,
    );
    value
}

fn parse_u64(cid: &str, raw: &str) -> Result<u64, MergeSpecError> {
    raw.trim()
        .parse::<u64>()
        .map_err(|_| MergeSpecError::InvalidCustomValue {
            conflict_id: String::from(cid),
            value: String::from(raw),
            reason: String::from("无法解析为无符号 64 位整数"),
        })
}

fn parse_i64(cid: &str, raw: &str) -> Result<i64, MergeSpecError> {
    raw.trim()
        .parse::<i64>()
        .map_err(|_| MergeSpecError::InvalidCustomValue {
            conflict_id: String::from(cid),
            value: String::from(raw),
            reason: String::from("无法解析为有符号 64 位整数"),
        })
}

fn parse_i32(cid: &str, raw: &str) -> Result<i32, MergeSpecError> {
    raw.trim()
        .parse::<i32>()
        .map_err(|_| MergeSpecError::InvalidCustomValue {
            conflict_id: String::from(cid),
            value: String::from(raw),
            reason: String::from("无法解析为有符号 32 位整数"),
        })
}

fn parse_i16(cid: &str, raw: &str) -> Result<i16, MergeSpecError> {
    raw.trim()
        .parse::<i16>()
        .map_err(|_| MergeSpecError::InvalidCustomValue {
            conflict_id: String::from(cid),
            value: String::from(raw),
            reason: String::from("无法解析为有符号 16 位整数"),
        })
}

fn parse_u32(cid: &str, raw: &str) -> Result<u32, MergeSpecError> {
    raw.trim()
        .parse::<u32>()
        .map_err(|_| MergeSpecError::InvalidCustomValue {
            conflict_id: String::from(cid),
            value: String::from(raw),
            reason: String::from("无法解析为无符号 32 位整数"),
        })
}

fn parse_u16(cid: &str, raw: &str) -> Result<u16, MergeSpecError> {
    raw.trim()
        .parse::<u16>()
        .map_err(|_| MergeSpecError::InvalidCustomValue {
            conflict_id: String::from(cid),
            value: String::from(raw),
            reason: String::from("无法解析为无符号 16 位整数"),
        })
}

fn parse_u8(cid: &str, raw: &str) -> Result<u8, MergeSpecError> {
    raw.trim()
        .parse::<u8>()
        .map_err(|_| MergeSpecError::InvalidCustomValue {
            conflict_id: String::from(cid),
            value: String::from(raw),
            reason: String::from("无法解析为无符号 8 位整数"),
        })
}

fn parse_bool(cid: &str, raw: &str) -> Result<bool, MergeSpecError> {
    match raw.trim() {
        "true" | "1" | "是" => Ok(true),
        "false" | "0" | "否" => Ok(false),
        _ => Err(MergeSpecError::InvalidCustomValue {
            conflict_id: String::from(cid),
            value: String::from(raw),
            reason: String::from("无法解析为布尔值"),
        }),
    }
}

fn parse_string(_cid: &str, raw: &str) -> Result<String, MergeSpecError> {
    Ok(String::from(raw))
}

fn blend_u64(a: &u64, b: &u64) -> u64 {
    avg_u64(*a, *b)
}

fn blend_i64(a: &i64, b: &i64) -> i64 {
    avg_i64(*a, *b)
}

fn blend_i32(a: &i32, b: &i32) -> i32 {
    avg_i32(*a, *b)
}

fn blend_i16(a: &i16, b: &i16) -> i16 {
    avg_i16(*a, *b)
}

fn merge_meta(
    ctx: &mut MergeCtx<'_>,
    base: &ProjectMeta,
    ours: &ProjectMeta,
    theirs: &ProjectMeta,
) -> Result<ProjectMeta, MergeSpecError> {
    Ok(ProjectMeta {
        project_id: merge_field(
            ctx,
            EntityKind::Meta,
            "project_meta",
            "project_id",
            &base.project_id,
            &ours.project_id,
            &theirs.project_id,
            None,
            Some(parse_string),
        )?,
        title: merge_field(
            ctx,
            EntityKind::Meta,
            "project_meta",
            "title",
            &base.title,
            &ours.title,
            &theirs.title,
            None,
            Some(parse_string),
        )?,
        sample_rate_hz: merge_field(
            ctx,
            EntityKind::Meta,
            "project_meta",
            "sample_rate_hz",
            &base.sample_rate_hz,
            &ours.sample_rate_hz,
            &theirs.sample_rate_hz,
            None,
            Some(parse_u32),
        )?,
        bit_depth: merge_field(
            ctx,
            EntityKind::Meta,
            "project_meta",
            "bit_depth",
            &base.bit_depth,
            &ours.bit_depth,
            &theirs.bit_depth,
            None,
            Some(parse_u16),
        )?,
        bpm_milli: merge_field(
            ctx,
            EntityKind::Meta,
            "project_meta",
            "bpm_milli",
            &base.bpm_milli,
            &ours.bpm_milli,
            &theirs.bpm_milli,
            Some(blend_u64),
            Some(parse_u64),
        )?,
        time_sig_num: merge_field(
            ctx,
            EntityKind::Meta,
            "project_meta",
            "time_sig_num",
            &base.time_sig_num,
            &ours.time_sig_num,
            &theirs.time_sig_num,
            None,
            Some(parse_u8),
        )?,
        time_sig_den: merge_field(
            ctx,
            EntityKind::Meta,
            "project_meta",
            "time_sig_den",
            &base.time_sig_den,
            &ours.time_sig_den,
            &theirs.time_sig_den,
            None,
            Some(parse_u8),
        )?,
        author: merge_field(
            ctx,
            EntityKind::Meta,
            "project_meta",
            "author",
            &base.author,
            &ours.author,
            &theirs.author,
            None,
            Some(parse_string),
        )?,
    })
}

fn merge_track(
    ctx: &mut MergeCtx<'_>,
    id: &str,
    base: &TrackState,
    ours: &TrackState,
    theirs: &TrackState,
) -> Result<TrackState, MergeSpecError> {
    Ok(TrackState {
        track_id: base.track_id.clone(),
        name: merge_field(
            ctx,
            EntityKind::Track,
            id,
            "name",
            &base.name,
            &ours.name,
            &theirs.name,
            None,
            Some(parse_string),
        )?,
        order_index: merge_field(
            ctx,
            EntityKind::Track,
            id,
            "order_index",
            &base.order_index,
            &ours.order_index,
            &theirs.order_index,
            None,
            Some(parse_u32),
        )?,
        gain_mb: merge_field(
            ctx,
            EntityKind::Track,
            id,
            "gain_mb",
            &base.gain_mb,
            &ours.gain_mb,
            &theirs.gain_mb,
            Some(blend_i32),
            Some(parse_i32),
        )?,
        pan_permille: merge_field(
            ctx,
            EntityKind::Track,
            id,
            "pan_permille",
            &base.pan_permille,
            &ours.pan_permille,
            &theirs.pan_permille,
            Some(blend_i16),
            Some(parse_i16),
        )?,
        muted: merge_field(
            ctx,
            EntityKind::Track,
            id,
            "muted",
            &base.muted,
            &ours.muted,
            &theirs.muted,
            None,
            Some(parse_bool),
        )?,
        solo: merge_field(
            ctx,
            EntityKind::Track,
            id,
            "solo",
            &base.solo,
            &ours.solo,
            &theirs.solo,
            None,
            Some(parse_bool),
        )?,
        frozen: merge_field(
            ctx,
            EntityKind::Track,
            id,
            "frozen",
            &base.frozen,
            &ours.frozen,
            &theirs.frozen,
            None,
            Some(parse_bool),
        )?,
        armed: merge_field(
            ctx,
            EntityKind::Track,
            id,
            "armed",
            &base.armed,
            &ours.armed,
            &theirs.armed,
            None,
            Some(parse_bool),
        )?,
        bus_target: merge_opt_string_field(
            ctx,
            EntityKind::Track,
            id,
            "bus_target",
            &base.bus_target,
            &ours.bus_target,
            &theirs.bus_target,
        ),
        color_rgb: merge_field(
            ctx,
            EntityKind::Track,
            id,
            "color_rgb",
            &base.color_rgb,
            &ours.color_rgb,
            &theirs.color_rgb,
            None,
            Some(parse_u32),
        )?,
    })
}

fn merge_clip(
    ctx: &mut MergeCtx<'_>,
    id: &str,
    base: &ClipState,
    ours: &ClipState,
    theirs: &ClipState,
) -> Result<ClipState, MergeSpecError> {
    Ok(ClipState {
        clip_id: base.clip_id.clone(),
        track_id: merge_field(
            ctx,
            EntityKind::Clip,
            id,
            "track_id",
            &base.track_id,
            &ours.track_id,
            &theirs.track_id,
            None,
            Some(parse_string),
        )?,
        name: merge_field(
            ctx,
            EntityKind::Clip,
            id,
            "name",
            &base.name,
            &ours.name,
            &theirs.name,
            None,
            Some(parse_string),
        )?,
        start_tick: merge_field(
            ctx,
            EntityKind::Clip,
            id,
            "start_tick",
            &base.start_tick,
            &ours.start_tick,
            &theirs.start_tick,
            Some(blend_u64),
            Some(parse_u64),
        )?,
        length_tick: merge_field(
            ctx,
            EntityKind::Clip,
            id,
            "length_tick",
            &base.length_tick,
            &ours.length_tick,
            &theirs.length_tick,
            Some(blend_u64),
            Some(parse_u64),
        )?,
        source_offset_tick: merge_field(
            ctx,
            EntityKind::Clip,
            id,
            "source_offset_tick",
            &base.source_offset_tick,
            &ours.source_offset_tick,
            &theirs.source_offset_tick,
            Some(blend_u64),
            Some(parse_u64),
        )?,
        gain_mb: merge_field(
            ctx,
            EntityKind::Clip,
            id,
            "gain_mb",
            &base.gain_mb,
            &ours.gain_mb,
            &theirs.gain_mb,
            Some(blend_i32),
            Some(parse_i32),
        )?,
        muted: merge_field(
            ctx,
            EntityKind::Clip,
            id,
            "muted",
            &base.muted,
            &ours.muted,
            &theirs.muted,
            None,
            Some(parse_bool),
        )?,
        media_ref: merge_field(
            ctx,
            EntityKind::Clip,
            id,
            "media_ref",
            &base.media_ref,
            &ours.media_ref,
            &theirs.media_ref,
            None,
            Some(parse_string),
        )?,
        fade_in_tick: merge_field(
            ctx,
            EntityKind::Clip,
            id,
            "fade_in_tick",
            &base.fade_in_tick,
            &ours.fade_in_tick,
            &theirs.fade_in_tick,
            Some(blend_u64),
            Some(parse_u64),
        )?,
        fade_out_tick: merge_field(
            ctx,
            EntityKind::Clip,
            id,
            "fade_out_tick",
            &base.fade_out_tick,
            &ours.fade_out_tick,
            &theirs.fade_out_tick,
            Some(blend_u64),
            Some(parse_u64),
        )?,
        pitch_semitones_milli: merge_field(
            ctx,
            EntityKind::Clip,
            id,
            "pitch_semitones_milli",
            &base.pitch_semitones_milli,
            &ours.pitch_semitones_milli,
            &theirs.pitch_semitones_milli,
            Some(blend_i32),
            Some(parse_i32),
        )?,
    })
}

fn merge_automation(
    ctx: &mut MergeCtx<'_>,
    id: &str,
    base: &AutomationPoint,
    ours: &AutomationPoint,
    theirs: &AutomationPoint,
) -> Result<AutomationPoint, MergeSpecError> {
    let curve_kind = if ours.curve_kind == theirs.curve_kind {
        ours.curve_kind
    } else if ours.curve_kind == base.curve_kind {
        theirs.curve_kind
    } else if theirs.curve_kind == base.curve_kind {
        ours.curve_kind
    } else {
        let cid = make_conflict_id(EntityKind::AutomationPoint, id, Some("curve_kind"));
        let resolved = ctx.choose_for_conflict(&cid, false, false);
        let (ck, label) = match resolved {
            Some((ResolutionChoice::TakeOurs, src)) => {
                (ours.curve_kind, Some(format!("{src}：采用我方")))
            }
            Some((ResolutionChoice::TakeTheirs, src)) => {
                (theirs.curve_kind, Some(format!("{src}：采用对方")))
            }
            Some((ResolutionChoice::TakeBase, src)) => {
                (base.curve_kind, Some(format!("{src}：回退基线")))
            }
            Some((_, src)) => (ours.curve_kind, Some(format!("{src}：回退我方"))),
            None => (ours.curve_kind, None),
        };
        ctx.push_conflict(
            cid,
            EntityKind::AutomationPoint,
            String::from(id),
            Some(String::from("curve_kind")),
            ConflictKind::BothModifiedSameField,
            ConflictSeverity::Blocking,
            String::from(base.curve_kind.as_str()),
            String::from(ours.curve_kind.as_str()),
            String::from(theirs.curve_kind.as_str()),
            format!("自动化点 {id} 的曲线类型在双端均被修改"),
            label,
        );
        ck
    };

    Ok(AutomationPoint {
        point_id: base.point_id.clone(),
        track_id: merge_field(
            ctx,
            EntityKind::AutomationPoint,
            id,
            "track_id",
            &base.track_id,
            &ours.track_id,
            &theirs.track_id,
            None,
            Some(parse_string),
        )?,
        param_key: merge_field(
            ctx,
            EntityKind::AutomationPoint,
            id,
            "param_key",
            &base.param_key,
            &ours.param_key,
            &theirs.param_key,
            None,
            Some(parse_string),
        )?,
        tick: merge_field(
            ctx,
            EntityKind::AutomationPoint,
            id,
            "tick",
            &base.tick,
            &ours.tick,
            &theirs.tick,
            Some(blend_u64),
            Some(parse_u64),
        )?,
        value_micro: merge_field(
            ctx,
            EntityKind::AutomationPoint,
            id,
            "value_micro",
            &base.value_micro,
            &ours.value_micro,
            &theirs.value_micro,
            Some(blend_i64),
            Some(parse_i64),
        )?,
        curve_kind,
    })
}

fn merge_marker(
    ctx: &mut MergeCtx<'_>,
    id: &str,
    base: &MarkerState,
    ours: &MarkerState,
    theirs: &MarkerState,
) -> Result<MarkerState, MergeSpecError> {
    Ok(MarkerState {
        marker_id: base.marker_id.clone(),
        label: merge_field(
            ctx,
            EntityKind::Marker,
            id,
            "label",
            &base.label,
            &ours.label,
            &theirs.label,
            None,
            Some(parse_string),
        )?,
        tick: merge_field(
            ctx,
            EntityKind::Marker,
            id,
            "tick",
            &base.tick,
            &ours.tick,
            &theirs.tick,
            Some(blend_u64),
            Some(parse_u64),
        )?,
        color_rgb: merge_field(
            ctx,
            EntityKind::Marker,
            id,
            "color_rgb",
            &base.color_rgb,
            &ours.color_rgb,
            &theirs.color_rgb,
            None,
            Some(parse_u32),
        )?,
        is_loop_bound: merge_field(
            ctx,
            EntityKind::Marker,
            id,
            "is_loop_bound",
            &base.is_loop_bound,
            &ours.is_loop_bound,
            &theirs.is_loop_bound,
            None,
            Some(parse_bool),
        )?,
    })
}

fn merge_plugin_slot(
    ctx: &mut MergeCtx<'_>,
    id: &str,
    base: &PluginSlotState,
    ours: &PluginSlotState,
    theirs: &PluginSlotState,
) -> Result<PluginSlotState, MergeSpecError> {
    Ok(PluginSlotState {
        slot_id: base.slot_id.clone(),
        track_id: merge_field(
            ctx,
            EntityKind::PluginSlot,
            id,
            "track_id",
            &base.track_id,
            &ours.track_id,
            &theirs.track_id,
            None,
            Some(parse_string),
        )?,
        slot_index: merge_field(
            ctx,
            EntityKind::PluginSlot,
            id,
            "slot_index",
            &base.slot_index,
            &ours.slot_index,
            &theirs.slot_index,
            None,
            Some(parse_u16),
        )?,
        plugin_uri: merge_field(
            ctx,
            EntityKind::PluginSlot,
            id,
            "plugin_uri",
            &base.plugin_uri,
            &ours.plugin_uri,
            &theirs.plugin_uri,
            None,
            Some(parse_string),
        )?,
        bypassed: merge_field(
            ctx,
            EntityKind::PluginSlot,
            id,
            "bypassed",
            &base.bypassed,
            &ours.bypassed,
            &theirs.bypassed,
            None,
            Some(parse_bool),
        )?,
        preset_hash: merge_field(
            ctx,
            EntityKind::PluginSlot,
            id,
            "preset_hash",
            &base.preset_hash,
            &ours.preset_hash,
            &theirs.preset_hash,
            None,
            Some(parse_u64),
        )?,
        param_blob_hash: merge_field(
            ctx,
            EntityKind::PluginSlot,
            id,
            "param_blob_hash",
            &base.param_blob_hash,
            &ours.param_blob_hash,
            &theirs.param_blob_hash,
            None,
            Some(parse_u64),
        )?,
    })
}

fn merge_map<T, FM, FR>(
    ctx: &mut MergeCtx<'_>,
    kind: EntityKind,
    base: &BTreeMap<String, T>,
    ours: &BTreeMap<String, T>,
    theirs: &BTreeMap<String, T>,
    merge_item: FM,
    rename_item: FR,
) -> Result<BTreeMap<String, T>, MergeSpecError>
where
    T: Clone + PartialEq,
    FM: Fn(&mut MergeCtx<'_>, &str, &T, &T, &T) -> Result<T, MergeSpecError>,
    FR: Fn(&T, &str) -> T,
{
    let mut keys = BTreeSet::new();
    for k in base.keys() {
        keys.insert(k.clone());
    }
    for k in ours.keys() {
        keys.insert(k.clone());
    }
    for k in theirs.keys() {
        keys.insert(k.clone());
    }

    let mut out = BTreeMap::new();
    for key in keys {
        match (base.get(&key), ours.get(&key), theirs.get(&key)) {
            (None, None, None) => {}
            (None, Some(o), None) => {
                out.insert(key, o.clone());
            }
            (None, None, Some(t)) => {
                out.insert(key, t.clone());
            }
            (None, Some(o), Some(t)) => {
                if o == t {
                    out.insert(key, o.clone());
                } else {
                    let cid = make_conflict_id(kind, &key, None);
                    let resolved = ctx.choose_for_conflict(&cid, false, true);
                    let label = match resolved {
                        Some((ResolutionChoice::TakeOurs, src)) => {
                            out.insert(key.clone(), o.clone());
                            Some(format!("{src}：采用我方"))
                        }
                        Some((ResolutionChoice::TakeTheirs, src)) => {
                            out.insert(key.clone(), t.clone());
                            Some(format!("{src}：采用对方"))
                        }
                        Some((ResolutionChoice::KeepBothRenamed, src)) => {
                            let new_key = format!("{key}{}", ctx.policy.rename_suffix_theirs);
                            out.insert(key.clone(), o.clone());
                            out.insert(new_key.clone(), rename_item(t, &new_key));
                            Some(format!("{src}：保留双方并重命名为 {new_key}"))
                        }
                        Some((ResolutionChoice::TakeBase, src)) => {
                            Some(format!("{src}：回退基线（移除双方新增）"))
                        }
                        Some((_, src)) => {
                            out.insert(key.clone(), o.clone());
                            Some(format!("{src}：回退保留我方"))
                        }
                        None => {
                            out.insert(key.clone(), o.clone());
                            None
                        }
                    };
                    ctx.push_conflict(
                        cid,
                        kind,
                        key.clone(),
                        None,
                        ConflictKind::BothAddedDifferent,
                        ConflictSeverity::Blocking,
                        String::from("<absent>"),
                        String::from("<added_ours>"),
                        String::from("<added_theirs>"),
                        format!("{} {key} 在双端同时新增但内容不同", kind.label_zh()),
                        label,
                    );
                }
            }
            (Some(_), None, None) => {}
            (Some(b), Some(o), None) => {
                if o == b {
                } else {
                    let cid = make_conflict_id(kind, &key, None);
                    let resolved = ctx.choose_for_conflict(&cid, false, false);
                    let label = match resolved {
                        Some((ResolutionChoice::TakeOurs, src)) => {
                            out.insert(key.clone(), o.clone());
                            Some(format!("{src}：保留我方修改"))
                        }
                        Some((ResolutionChoice::TakeTheirs, src)) => {
                            Some(format!("{src}：接受对方删除"))
                        }
                        Some((ResolutionChoice::TakeBase, src)) => {
                            out.insert(key.clone(), b.clone());
                            Some(format!("{src}：回退基线"))
                        }
                        Some((_, src)) => {
                            out.insert(key.clone(), o.clone());
                            Some(format!("{src}：回退保留我方"))
                        }
                        None => {
                            out.insert(key.clone(), o.clone());
                            None
                        }
                    };
                    ctx.push_conflict(
                        cid,
                        kind,
                        key.clone(),
                        None,
                        ConflictKind::ModifyVsDelete,
                        ConflictSeverity::Blocking,
                        String::from("<present>"),
                        String::from("<modified_ours>"),
                        String::from("<deleted_theirs>"),
                        format!("{} {key} 被我方修改但被对方删除", kind.label_zh()),
                        label,
                    );
                }
            }
            (Some(b), None, Some(t)) => {
                if t == b {
                } else {
                    let cid = make_conflict_id(kind, &key, None);
                    let resolved = ctx.choose_for_conflict(&cid, false, false);
                    let label = match resolved {
                        Some((ResolutionChoice::TakeOurs, src)) => {
                            Some(format!("{src}：保留我方删除"))
                        }
                        Some((ResolutionChoice::TakeTheirs, src)) => {
                            out.insert(key.clone(), t.clone());
                            Some(format!("{src}：采用对方修改"))
                        }
                        Some((ResolutionChoice::TakeBase, src)) => {
                            out.insert(key.clone(), b.clone());
                            Some(format!("{src}：回退基线"))
                        }
                        Some((_, src)) => {
                            out.insert(key.clone(), t.clone());
                            Some(format!("{src}：回退采用对方"))
                        }
                        None => {
                            out.insert(key.clone(), t.clone());
                            None
                        }
                    };
                    ctx.push_conflict(
                        cid,
                        kind,
                        key.clone(),
                        None,
                        ConflictKind::DeleteVsModify,
                        ConflictSeverity::Blocking,
                        String::from("<present>"),
                        String::from("<deleted_ours>"),
                        String::from("<modified_theirs>"),
                        format!("{} {key} 被我方删除但被对方修改", kind.label_zh()),
                        label,
                    );
                }
            }
            (Some(b), Some(o), Some(t)) => {
                if o == t {
                    out.insert(key, o.clone());
                } else if o == b {
                    out.insert(key, t.clone());
                } else if t == b {
                    out.insert(key, o.clone());
                } else if ctx.policy.auto_merge_non_overlapping_fields {
                    let merged_item = merge_item(ctx, &key, b, o, t)?;
                    out.insert(key, merged_item);
                } else {
                    let cid = make_conflict_id(kind, &key, None);
                    let resolved = ctx.choose_for_conflict(&cid, false, false);
                    let label = match resolved {
                        Some((ResolutionChoice::TakeOurs, src)) => {
                            out.insert(key.clone(), o.clone());
                            Some(format!("{src}：整项采用我方"))
                        }
                        Some((ResolutionChoice::TakeTheirs, src)) => {
                            out.insert(key.clone(), t.clone());
                            Some(format!("{src}：整项采用对方"))
                        }
                        Some((ResolutionChoice::TakeBase, src)) => {
                            out.insert(key.clone(), b.clone());
                            Some(format!("{src}：整项回退基线"))
                        }
                        Some((_, src)) => {
                            out.insert(key.clone(), o.clone());
                            Some(format!("{src}：回退我方"))
                        }
                        None => {
                            out.insert(key.clone(), o.clone());
                            None
                        }
                    };
                    ctx.push_conflict(
                        cid,
                        kind,
                        key.clone(),
                        None,
                        ConflictKind::BothModifiedSameField,
                        ConflictSeverity::Blocking,
                        String::from("<base>"),
                        String::from("<modified_ours>"),
                        String::from("<modified_theirs>"),
                        format!("{} {key} 在双端均被修改（整项合并模式）", kind.label_zh()),
                        label,
                    );
                }
            }
        }
    }

    Ok(out)
}

fn check_track_delete_vs_child_edit(
    ctx: &mut MergeCtx<'_>,
    base: &ProjectSnapshot,
    ours: &ProjectSnapshot,
    theirs: &ProjectSnapshot,
    merged: &mut ProjectSnapshot,
) {
    let mut orphaned_tracks = BTreeSet::new();
    for clip in merged.clips.values() {
        if !merged.tracks.contains_key(&clip.track_id) {
            orphaned_tracks.insert(clip.track_id.clone());
        }
    }
    for point in merged.automation_points.values() {
        if !merged.tracks.contains_key(&point.track_id) {
            orphaned_tracks.insert(point.track_id.clone());
        }
    }
    for slot in merged.plugin_slots.values() {
        if !merged.tracks.contains_key(&slot.track_id) {
            orphaned_tracks.insert(slot.track_id.clone());
        }
    }

    for tid in orphaned_tracks {
        let cid = format!("track_child:{tid}");
        let resolved = ctx.choose_for_conflict(&cid, false, false);
        let label = match resolved {
            Some((ResolutionChoice::TakeOurs, src)) => {
                if let Some(t) = ours.tracks.get(&tid).or_else(|| base.tracks.get(&tid)) {
                    merged.tracks.insert(tid.clone(), t.clone());
                    Some(format!("{src}：恢复轨道并保留子对象"))
                } else {
                    merged.clips.retain(|_, c| c.track_id != tid);
                    merged.automation_points.retain(|_, p| p.track_id != tid);
                    merged.plugin_slots.retain(|_, s| s.track_id != tid);
                    Some(format!("{src}：移除悬空子对象"))
                }
            }
            Some((ResolutionChoice::TakeTheirs, src)) => {
                if let Some(t) = theirs.tracks.get(&tid).or_else(|| base.tracks.get(&tid)) {
                    merged.tracks.insert(tid.clone(), t.clone());
                    Some(format!("{src}：恢复轨道并保留子对象"))
                } else {
                    merged.clips.retain(|_, c| c.track_id != tid);
                    merged.automation_points.retain(|_, p| p.track_id != tid);
                    merged.plugin_slots.retain(|_, s| s.track_id != tid);
                    Some(format!("{src}：移除悬空子对象"))
                }
            }
            Some((ResolutionChoice::TakeBase, src)) => {
                if let Some(t) = base.tracks.get(&tid) {
                    merged.tracks.insert(tid.clone(), t.clone());
                }
                Some(format!("{src}：从基线恢复轨道"))
            }
            Some((_, src)) => {
                merged.clips.retain(|_, c| c.track_id != tid);
                merged.automation_points.retain(|_, p| p.track_id != tid);
                merged.plugin_slots.retain(|_, s| s.track_id != tid);
                Some(format!("{src}：清理悬空子对象"))
            }
            None => None,
        };
        ctx.push_conflict(
            cid,
            EntityKind::Track,
            tid.clone(),
            None,
            ConflictKind::TrackDeleteChildEdit,
            ConflictSeverity::Blocking,
            String::from("<track_present>"),
            String::from("<check_ours>"),
            String::from("<check_theirs>"),
            format!("轨道 {tid} 已被删除，但合并结果中仍存在引用该轨道的子对象"),
            label,
        );
    }
}

fn check_clip_time_overlaps(ctx: &mut MergeCtx<'_>, merged: &ProjectSnapshot) {
    let mut by_track: BTreeMap<&str, Vec<&ClipState>> = BTreeMap::new();
    for clip in merged.clips.values() {
        by_track.entry(&clip.track_id).or_default().push(clip);
    }
    for (track_id, mut clips) in by_track {
        clips.sort_by_key(|c| (c.start_tick, c.clip_id.as_str()));
        for pair in clips.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if a.overlaps(b) {
                let cid = format!("clip_overlap:{track_id}:{}:{}", a.clip_id, b.clip_id);
                let resolved = ctx.choose_for_conflict(&cid, false, false);
                let label = resolved.map(|(choice, src)| format!("{src}：{}", choice.label_zh()));
                ctx.push_conflict(
                    cid,
                    EntityKind::Clip,
                    format!("{}+{}", a.clip_id, b.clip_id),
                    Some(String::from("start_tick")),
                    ConflictKind::ClipTimeOverlap,
                    ConflictSeverity::Warning,
                    String::from("<non_overlapping>"),
                    format!("{}[{}..{}]", a.clip_id, a.start_tick, a.end_tick()),
                    format!("{}[{}..{}]", b.clip_id, b.start_tick, b.end_tick()),
                    format!(
                        "轨道 {track_id} 上的片段 {} 与 {} 存在时间区间重叠",
                        a.clip_id, b.clip_id
                    ),
                    label,
                );
            }
        }
    }
}

fn check_plugin_slot_collisions(ctx: &mut MergeCtx<'_>, merged: &ProjectSnapshot) {
    let mut seen: BTreeMap<(&str, u16), Vec<&PluginSlotState>> = BTreeMap::new();
    for slot in merged.plugin_slots.values() {
        seen.entry((&slot.track_id, slot.slot_index))
            .or_default()
            .push(slot);
    }
    for ((track_id, slot_index), slots) in seen {
        if slots.len() > 1 {
            let ids: Vec<&str> = slots.iter().map(|s| s.slot_id.as_str()).collect();
            let cid = format!("plugin_collision:{track_id}:{slot_index}");
            let resolved = ctx.choose_for_conflict(&cid, false, false);
            let label = resolved.map(|(choice, src)| format!("{src}：{}", choice.label_zh()));
            ctx.push_conflict(
                cid,
                EntityKind::PluginSlot,
                ids.join("+"),
                Some(String::from("slot_index")),
                ConflictKind::PluginSlotCollision,
                ConflictSeverity::Blocking,
                String::from("<unique_slot>"),
                ids.join(","),
                ids.join(","),
                format!(
                    "轨道 {track_id} 的插件槽位 {slot_index} 存在多个冲突实例：{}",
                    ids.join(", ")
                ),
                label,
            );
        }
    }
}

pub fn three_way_merge(
    base: &ProjectSnapshot,
    ours: &ProjectSnapshot,
    theirs: &ProjectSnapshot,
    policy: &MergePolicy,
) -> Result<MergeReport, MergeSpecError> {
    let empty_ledger = ConflictResolutionLedger::new();
    apply_resolutions_and_merge(base, ours, theirs, policy, &empty_ledger)
}

pub fn apply_resolutions_and_merge(
    base: &ProjectSnapshot,
    ours: &ProjectSnapshot,
    theirs: &ProjectSnapshot,
    policy: &MergePolicy,
    ledger: &ConflictResolutionLedger,
) -> Result<MergeReport, MergeSpecError> {
    policy.validate()?;
    base.validate()?;
    ours.validate()?;
    theirs.validate()?;

    let base_fp = base.fingerprint();
    let ours_fp = ours.fingerprint();
    let theirs_fp = theirs.fingerprint();

    let mut ctx = MergeCtx::new(policy, ledger);
    ctx.audit_log.push(format!(
        "开始三路合并：base={base_fp:016x}, ours={ours_fp:016x}, theirs={theirs_fp:016x}"
    ));

    let meta = merge_meta(&mut ctx, &base.meta, &ours.meta, &theirs.meta)?;
    let tracks = merge_map(
        &mut ctx,
        EntityKind::Track,
        &base.tracks,
        &ours.tracks,
        &theirs.tracks,
        merge_track,
        |t, new_id| {
            let mut cloned = t.clone();
            cloned.track_id = String::from(new_id);
            cloned
        },
    )?;
    let clips = merge_map(
        &mut ctx,
        EntityKind::Clip,
        &base.clips,
        &ours.clips,
        &theirs.clips,
        merge_clip,
        |c, new_id| {
            let mut cloned = c.clone();
            cloned.clip_id = String::from(new_id);
            cloned
        },
    )?;
    let automation_points = merge_map(
        &mut ctx,
        EntityKind::AutomationPoint,
        &base.automation_points,
        &ours.automation_points,
        &theirs.automation_points,
        merge_automation,
        |p, new_id| {
            let mut cloned = p.clone();
            cloned.point_id = String::from(new_id);
            cloned
        },
    )?;
    let markers = merge_map(
        &mut ctx,
        EntityKind::Marker,
        &base.markers,
        &ours.markers,
        &theirs.markers,
        merge_marker,
        |m, new_id| {
            let mut cloned = m.clone();
            cloned.marker_id = String::from(new_id);
            cloned
        },
    )?;
    let plugin_slots = merge_map(
        &mut ctx,
        EntityKind::PluginSlot,
        &base.plugin_slots,
        &ours.plugin_slots,
        &theirs.plugin_slots,
        merge_plugin_slot,
        |s, new_id| {
            let mut cloned = s.clone();
            cloned.slot_id = String::from(new_id);
            cloned
        },
    )?;

    let mut merged = ProjectSnapshot {
        meta,
        tracks,
        clips,
        automation_points,
        markers,
        plugin_slots,
    };

    if policy.detect_track_delete_vs_child_edit {
        check_track_delete_vs_child_edit(&mut ctx, base, ours, theirs, &mut merged);
    }
    if policy.detect_clip_time_overlap {
        check_clip_time_overlaps(&mut ctx, &merged);
    }
    if policy.detect_plugin_slot_collision {
        check_plugin_slot_collisions(&mut ctx, &merged);
    }

    if ctx.conflicts.len() > policy.max_conflicts_before_halt {
        return Err(MergeSpecError::ConflictLimitExceeded {
            found: ctx.conflicts.len(),
            limit: policy.max_conflicts_before_halt,
        });
    }

    let outcome = if ctx.unresolved > 0 {
        MergeOutcome::HaltedWithConflicts
    } else if ctx.manual_resolved > 0 {
        MergeOutcome::MergedWithResolutions
    } else if ctx.auto_resolved > 0 {
        MergeOutcome::AutoMerged
    } else {
        MergeOutcome::Clean
    };

    let (final_merged, merged_fp) = if ctx.unresolved == 0 {
        merged.validate()?;
        let fp = merged.fingerprint();
        ctx.audit_log.push(format!("合并完成：merged={fp:016x}"));
        (Some(merged), Some(fp))
    } else {
        ctx.audit_log
            .push(format!("合并中止：存在 {} 个未消解冲突", ctx.unresolved));
        (None, None)
    };

    Ok(MergeReport {
        outcome,
        merged: final_merged,
        conflicts: ctx.conflicts,
        unresolved_count: ctx.unresolved,
        auto_resolved_count: ctx.auto_resolved,
        manual_resolved_count: ctx.manual_resolved,
        base_fingerprint: base_fp,
        ours_fingerprint: ours_fp,
        theirs_fingerprint: theirs_fp,
        merged_fingerprint: merged_fp,
        audit_log: ctx.audit_log,
    })
}

#[cfg(test)]
mod tests;
