use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::{SendId, TrackId};
use crate::model::{BusSend, BusTarget, GainDb, MAX_TRACK_COLOR_INDEX, Pan, Project, Track};
use crate::patch::{NonEmptyString, PatchGraph};

pub const TRACK_BATCH_PALETTE_COUNT: usize = 16;
pub const MAX_TRACK_BATCH_COLOR_INDEX: u8 = 15;
pub const MAX_TRACK_NAME_CHARS: usize = 64;
pub const TRACK_PRESET_SCHEMA_VERSION: u32 = 1;
pub const TRACK_PRO_COLOR_EXTRA_KEY: &str = "track_pro_color_index";
pub const TRACK_ICON_EXTRA_KEY: &str = "track_icon";
pub const TRACK_CATEGORY_EXTRA_KEY: &str = "track_category";
pub const TRACK_HIDDEN_EXTRA_KEY: &str = "track_hidden";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TrackBatchError {
    #[error("未选择任何轨道")]
    EmptyTrackSelection,
    #[error("轨道不存在：{0}")]
    TrackNotFound(u64),
    #[error("批量重命名序号步长必须大于 0")]
    InvalidSequenceStep,
    #[error("批量重命名最大字符数限制必须大于 0")]
    InvalidMaxNameChars,
    #[error("批量重命名校验未通过，存在 {0} 处冲突或非法名称")]
    RenameValidationFailed(usize),
    #[error("无效的通配简化规则：模式不能为空")]
    EmptyWildcardPattern,
    #[error("颜色索引 {0} 超出 0..=15 允许范围")]
    InvalidColorIndex(u8),
    #[error("文件夹不存在：{0}")]
    FolderNotFound(u64),
    #[error("文件夹读取失败：{0}")]
    FolderStateLoadFailed(String),
    #[error("增益微调值必须为有限数值")]
    NonFiniteGainDelta,
    #[error("轨道 {track_id} 调整后的增益 {resulting_db:.2} dB 超出允许范围")]
    GainOutOfRange { track_id: u64, resulting_db: String },
    #[error("声像展开宽度必须在 0.0..=1.0 且中心声像必须在 -1.0..=1.0")]
    InvalidPanSpread,
    #[error("通道条模板编号不能为空")]
    EmptyPresetId,
    #[error("通道条模板版本不受支持：{0}")]
    UnsupportedPresetVersion(u32),
    #[error("通道条模板反序列化失败：{0}")]
    PresetCodec(String),
    #[error("通道条模板文件读写失败：{0}")]
    PresetIo(String),
    #[error("没有可撤销的批量操作记录")]
    NothingToUndo,
    #[error("没有可重做的批量操作记录")]
    NothingToRedo,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum TrackInstrumentCategory {
    #[default]
    Synth,
    Drums,
    Bass,
    Piano,
    Guitar,
    Strings,
    VocalSample,
    EffectBus,
}

impl TrackInstrumentCategory {
    pub const ALL: [Self; 8] = [
        Self::Synth,
        Self::Drums,
        Self::Bass,
        Self::Piano,
        Self::Guitar,
        Self::Strings,
        Self::VocalSample,
        Self::EffectBus,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Synth => "synth",
            Self::Drums => "drums",
            Self::Bass => "bass",
            Self::Piano => "piano",
            Self::Guitar => "guitar",
            Self::Strings => "strings",
            Self::VocalSample => "vocal_sample",
            Self::EffectBus => "effect_bus",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim().to_ascii_lowercase().as_str() {
            "synth" => Some(Self::Synth),
            "drums" => Some(Self::Drums),
            "bass" => Some(Self::Bass),
            "piano" => Some(Self::Piano),
            "guitar" => Some(Self::Guitar),
            "strings" => Some(Self::Strings),
            "vocal_sample" | "vocal" => Some(Self::VocalSample),
            "effect_bus" | "fx" | "bus" => Some(Self::EffectBus),
            _ => None,
        }
    }

    pub const fn chinese_label(self) -> &'static str {
        match self {
            Self::Synth => "合成器",
            Self::Drums => "鼓组",
            Self::Bass => "贝斯",
            Self::Piano => "钢琴",
            Self::Guitar => "吉他",
            Self::Strings => "弦乐",
            Self::VocalSample => "人声采样",
            Self::EffectBus => "效果总线",
        }
    }

    pub const fn default_color_index(self) -> u8 {
        match self {
            Self::Synth => 0,
            Self::Drums => 8,
            Self::Bass => 11,
            Self::Piano => 2,
            Self::Guitar => 7,
            Self::Strings => 6,
            Self::VocalSample => 10,
            Self::EffectBus => 13,
        }
    }

    pub const fn default_icon_key(self) -> &'static str {
        self.key()
    }

    pub fn infer_from_track(track: &Track) -> Self {
        if let Some(raw) = track
            .extra_fields
            .get(TRACK_CATEGORY_EXTRA_KEY)
            .and_then(serde_json::Value::as_str)
            && let Some(cat) = Self::from_key(raw)
        {
            return cat;
        }
        let lower = track.name.as_str().to_ascii_lowercase();
        if lower.contains("drum")
            || lower.contains("kick")
            || lower.contains("snare")
            || lower.contains("hat")
            || lower.contains("perc")
            || track.name.as_str().contains("鼓")
        {
            return Self::Drums;
        }
        if lower.contains("bass") || lower.contains("sub") || track.name.as_str().contains("贝斯")
        {
            return Self::Bass;
        }
        if lower.contains("piano")
            || lower.contains("keys")
            || lower.contains("ep")
            || track.name.as_str().contains("钢琴")
            || track.name.as_str().contains("键盘")
        {
            return Self::Piano;
        }
        if lower.contains("guitar") || lower.contains("gtr") || track.name.as_str().contains("吉他")
        {
            return Self::Guitar;
        }
        if lower.contains("string")
            || lower.contains("violin")
            || lower.contains("cello")
            || lower.contains("orch")
            || track.name.as_str().contains("弦乐")
        {
            return Self::Strings;
        }
        if lower.contains("vocal")
            || lower.contains("vox")
            || lower.contains("voice")
            || lower.contains("sample")
            || track.name.as_str().contains("人声")
            || track.name.as_str().contains("采样")
        {
            return Self::VocalSample;
        }
        if lower.contains("bus")
            || lower.contains("fx")
            || lower.contains("reverb")
            || lower.contains("delay")
            || lower.contains("return")
            || track.name.as_str().contains("总线")
            || track.name.as_str().contains("效果")
        {
            return Self::EffectBus;
        }
        Self::Synth
    }
}

pub fn effective_track_color_index(track: &Track) -> u8 {
    if let Some(raw) = track
        .extra_fields
        .get(TRACK_PRO_COLOR_EXTRA_KEY)
        .and_then(serde_json::Value::as_u64)
        && raw <= u64::from(MAX_TRACK_BATCH_COLOR_INDEX)
    {
        return raw as u8;
    }
    track.color_index % (TRACK_BATCH_PALETTE_COUNT as u8)
}

pub fn write_track_color_index(
    track: &mut Track,
    palette_index: u8,
) -> Result<(), TrackBatchError> {
    if palette_index > MAX_TRACK_BATCH_COLOR_INDEX {
        return Err(TrackBatchError::InvalidColorIndex(palette_index));
    }
    track.color_index = palette_index % (MAX_TRACK_COLOR_INDEX + 1);
    track.extra_fields.insert(
        TRACK_PRO_COLOR_EXTRA_KEY.to_string(),
        serde_json::Value::from(palette_index),
    );
    Ok(())
}

pub fn effective_track_icon_key(track: &Track) -> String {
    track
        .extra_fields
        .get(TRACK_ICON_EXTRA_KEY)
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| {
            TrackInstrumentCategory::infer_from_track(track)
                .default_icon_key()
                .to_string()
        })
}

pub fn write_track_icon_key(track: &mut Track, icon_key: &str) {
    let trimmed = icon_key.trim();
    if !trimmed.is_empty() {
        track.extra_fields.insert(
            TRACK_ICON_EXTRA_KEY.to_string(),
            serde_json::Value::from(trimmed.to_string()),
        );
    }
}

pub fn write_track_category(track: &mut Track, category: TrackInstrumentCategory) {
    track.extra_fields.insert(
        TRACK_CATEGORY_EXTRA_KEY.to_string(),
        serde_json::Value::from(category.key().to_string()),
    );
}

pub fn is_track_hidden(track: &Track) -> bool {
    track
        .extra_fields
        .get(TRACK_HIDDEN_EXTRA_KEY)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackBatchSnapshot {
    pub track_id: TrackId,
    pub name: NonEmptyString,
    pub gain_db: GainDb,
    pub pan: Pan,
    pub color_index: u8,
    pub output_target: BusTarget,
    pub sends: BTreeMap<SendId, BusSend>,
    pub patch: PatchGraph,
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl TrackBatchSnapshot {
    pub fn capture(track: &Track) -> Self {
        Self {
            track_id: track.id,
            name: track.name.clone(),
            gain_db: track.gain_db,
            pan: track.pan,
            color_index: track.color_index,
            output_target: track.output_target,
            sends: track.sends.clone(),
            patch: track.patch.clone(),
            extra_fields: track.extra_fields.clone(),
        }
    }

    pub fn restore_into(&self, track: &mut Track) {
        track.name = self.name.clone();
        track.gain_db = self.gain_db;
        track.pan = self.pan;
        track.color_index = self.color_index;
        track.output_target = self.output_target;
        track.sends = self.sends.clone();
        track.patch = self.patch.clone();
        track.extra_fields = self.extra_fields.clone();
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackBatchUndoRecord {
    pub label: String,
    pub before: Vec<TrackBatchSnapshot>,
    pub after: Vec<TrackBatchSnapshot>,
}

impl TrackBatchUndoRecord {
    pub fn apply_undo(&self, project: &mut Project) -> Result<(), TrackBatchError> {
        for snap in &self.before {
            let track = project
                .tracks
                .get_mut(&snap.track_id)
                .ok_or(TrackBatchError::TrackNotFound(snap.track_id.get()))?;
            snap.restore_into(track);
        }
        Ok(())
    }

    pub fn apply_redo(&self, project: &mut Project) -> Result<(), TrackBatchError> {
        for snap in &self.after {
            let track = project
                .tracks
                .get_mut(&snap.track_id)
                .ok_or(TrackBatchError::TrackNotFound(snap.track_id.get()))?;
            snap.restore_into(track);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackBatchHistory {
    undo_stack: Vec<TrackBatchUndoRecord>,
    redo_stack: Vec<TrackBatchUndoRecord>,
}

impl TrackBatchHistory {
    pub fn push(&mut self, record: TrackBatchUndoRecord) {
        self.undo_stack.push(record);
        self.redo_stack.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn undo(&mut self, project: &mut Project) -> Result<String, TrackBatchError> {
        let record = self
            .undo_stack
            .pop()
            .ok_or(TrackBatchError::NothingToUndo)?;
        record.apply_undo(project)?;
        let label = record.label.clone();
        self.redo_stack.push(record);
        Ok(label)
    }

    pub fn redo(&mut self, project: &mut Project) -> Result<String, TrackBatchError> {
        let record = self
            .redo_stack
            .pop()
            .ok_or(TrackBatchError::NothingToRedo)?;
        record.apply_redo(project)?;
        let label = record.label.clone();
        self.undo_stack.push(record);
        Ok(label)
    }
}
