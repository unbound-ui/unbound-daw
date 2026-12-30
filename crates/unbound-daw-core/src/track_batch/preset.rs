use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::id::{BusId, SendId, TrackId};
use crate::model::{BusSend, BusTarget, GainDb, Pan, Project, SendTap, Track};
use crate::patch::{NonEmptyString, PatchGraph};

use super::types::{
    MAX_TRACK_BATCH_COLOR_INDEX, TRACK_PRESET_SCHEMA_VERSION, TrackBatchError, TrackBatchSnapshot,
    TrackBatchUndoRecord, TrackInstrumentCategory, effective_track_color_index,
    effective_track_icon_key, write_track_category, write_track_color_index, write_track_icon_key,
};

static ATOMIC_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackPresetSendEntry {
    pub send_id: SendId,
    pub target_bus: BusId,
    pub gain_db: GainDb,
    pub tap: SendTap,
    pub enabled: bool,
    #[serde(default)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl From<&BusSend> for TrackPresetSendEntry {
    fn from(send: &BusSend) -> Self {
        Self {
            send_id: send.id,
            target_bus: send.target_bus,
            gain_db: send.gain_db,
            tap: send.tap,
            enabled: send.enabled,
            extra_fields: send.extra_fields.clone(),
        }
    }
}

impl TrackPresetSendEntry {
    pub fn to_bus_send(&self) -> BusSend {
        BusSend {
            id: self.send_id,
            target_bus: self.target_bus,
            gain_db: self.gain_db,
            tap: self.tap,
            enabled: self.enabled,
            extra_fields: self.extra_fields.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackChannelPreset {
    pub schema_version: u32,
    pub id: String,
    pub name: NonEmptyString,
    pub category: TrackInstrumentCategory,
    #[serde(default)]
    pub tags: Vec<String>,
    pub color_index: u8,
    pub icon_key: String,
    pub gain_db: GainDb,
    pub pan: Pan,
    #[serde(default)]
    pub output_target: BusTarget,
    pub patch: PatchGraph,
    #[serde(default)]
    pub sends: Vec<TrackPresetSendEntry>,
}

impl TrackChannelPreset {
    pub fn validate(&self) -> Result<(), TrackBatchError> {
        if self.schema_version != TRACK_PRESET_SCHEMA_VERSION {
            return Err(TrackBatchError::UnsupportedPresetVersion(
                self.schema_version,
            ));
        }
        if self.id.trim().is_empty() {
            return Err(TrackBatchError::EmptyPresetId);
        }
        if self.color_index > MAX_TRACK_BATCH_COLOR_INDEX {
            return Err(TrackBatchError::InvalidColorIndex(self.color_index));
        }
        Ok(())
    }

    pub fn matches_search(
        &self,
        query: &str,
        category_filter: Option<TrackInstrumentCategory>,
    ) -> bool {
        if let Some(cat) = category_filter
            && self.category != cat
        {
            return false;
        }
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return true;
        }
        if self.name.as_str().to_ascii_lowercase().contains(&needle) {
            return true;
        }
        if self.id.to_ascii_lowercase().contains(&needle) {
            return true;
        }
        if self
            .category
            .chinese_label()
            .to_ascii_lowercase()
            .contains(&needle)
        {
            return true;
        }
        self.tags
            .iter()
            .any(|tag| tag.to_ascii_lowercase().contains(&needle))
    }
}

pub fn capture_track_preset(
    track: &Track,
    id: impl Into<String>,
    preset_name: NonEmptyString,
    category: TrackInstrumentCategory,
    tags: Vec<String>,
) -> Result<TrackChannelPreset, TrackBatchError> {
    let id_str = id.into().trim().to_string();
    if id_str.is_empty() {
        return Err(TrackBatchError::EmptyPresetId);
    }
    let color_index = effective_track_color_index(track);
    let icon_key = effective_track_icon_key(track);
    let sends = track
        .sends
        .values()
        .map(TrackPresetSendEntry::from)
        .collect();
    let preset = TrackChannelPreset {
        schema_version: TRACK_PRESET_SCHEMA_VERSION,
        id: id_str,
        name: preset_name,
        category,
        tags,
        color_index,
        icon_key,
        gain_db: track.gain_db,
        pan: track.pan,
        output_target: track.output_target,
        patch: track.patch.clone(),
        sends,
    };
    preset.validate()?;
    Ok(preset)
}

pub fn apply_track_preset(
    project: &mut Project,
    track_id: TrackId,
    preset: &TrackChannelPreset,
) -> Result<TrackBatchUndoRecord, TrackBatchError> {
    preset.validate()?;
    let track = project
        .tracks
        .get_mut(&track_id)
        .ok_or(TrackBatchError::TrackNotFound(track_id.get()))?;
    let before = vec![TrackBatchSnapshot::capture(track)];

    track.gain_db = preset.gain_db;
    track.pan = preset.pan;
    track.output_target = preset.output_target;
    track.patch = preset.patch.clone();
    track.sends.clear();
    for send in &preset.sends {
        track.sends.insert(send.send_id, send.to_bus_send());
    }
    write_track_color_index(track, preset.color_index)?;
    write_track_icon_key(track, &preset.icon_key);
    write_track_category(track, preset.category);

    let after = vec![TrackBatchSnapshot::capture(track)];
    Ok(TrackBatchUndoRecord {
        label: format!("加载通道条模板「{}」", preset.name.as_str()),
        before,
        after,
    })
}

pub fn serialize_track_preset_json(preset: &TrackChannelPreset) -> Result<String, TrackBatchError> {
    preset.validate()?;
    serde_json::to_string_pretty(preset)
        .map_err(|err| TrackBatchError::PresetCodec(err.to_string()))
}

pub fn deserialize_track_preset_json(raw: &str) -> Result<TrackChannelPreset, TrackBatchError> {
    let preset: TrackChannelPreset =
        serde_json::from_str(raw).map_err(|err| TrackBatchError::PresetCodec(err.to_string()))?;
    preset.validate()?;
    Ok(preset)
}

pub fn save_track_preset_atomic(
    path: &Path,
    preset: &TrackChannelPreset,
) -> Result<(), TrackBatchError> {
    let payload = serialize_track_preset_json(preset)?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|err| TrackBatchError::PresetIo(err.to_string()))?;
    }
    let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("track_preset.json");
    let tmp_name = format!(".{file_name}.tmp.{}.{seq}", std::process::id());
    let tmp_path = path.with_file_name(tmp_name);

    let write_res = (|| -> Result<(), std::io::Error> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(payload.as_bytes())?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(TrackBatchError::PresetIo(err.to_string()));
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(TrackBatchError::PresetIo(err.to_string()));
    }
    Ok(())
}

pub fn load_track_preset(path: &Path) -> Result<TrackChannelPreset, TrackBatchError> {
    let raw = fs::read_to_string(path).map_err(|err| TrackBatchError::PresetIo(err.to_string()))?;
    deserialize_track_preset_json(&raw)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackPresetLibrary {
    presets: BTreeMap<String, TrackChannelPreset>,
    skipped_corrupt_files: usize,
}

impl TrackPresetLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, preset: TrackChannelPreset) -> Result<(), TrackBatchError> {
        preset.validate()?;
        self.presets.insert(preset.id.clone(), preset);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&TrackChannelPreset> {
        self.presets.get(id)
    }

    pub fn remove(&mut self, id: &str) -> Option<TrackChannelPreset> {
        self.presets.remove(id)
    }

    pub fn len(&self) -> usize {
        self.presets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }

    pub fn skipped_corrupt_files(&self) -> usize {
        self.skipped_corrupt_files
    }

    pub fn all(&self) -> Vec<&TrackChannelPreset> {
        self.presets.values().collect()
    }

    pub fn search(
        &self,
        query: &str,
        category_filter: Option<TrackInstrumentCategory>,
    ) -> Vec<&TrackChannelPreset> {
        self.presets
            .values()
            .filter(|preset| preset.matches_search(query, category_filter))
            .collect()
    }

    pub fn save_to_dir(&self, dir: &Path, preset_id: &str) -> Result<PathBuf, TrackBatchError> {
        let preset = self
            .presets
            .get(preset_id)
            .ok_or(TrackBatchError::EmptyPresetId)?;
        let safe_name: String = preset
            .id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let target = dir.join(format!("{safe_name}.trackpreset.json"));
        save_track_preset_atomic(&target, preset)?;
        Ok(target)
    }

    pub fn load_from_dir(dir: &Path) -> Result<Self, TrackBatchError> {
        let mut lib = Self::new();
        if !dir.exists() {
            return Ok(lib);
        }
        let entries =
            fs::read_dir(dir).map_err(|err| TrackBatchError::PresetIo(err.to_string()))?;
        for entry in entries {
            let entry = entry.map_err(|err| TrackBatchError::PresetIo(err.to_string()))?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let is_json = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
            if !is_json {
                continue;
            }
            match load_track_preset(&path) {
                Ok(preset) => {
                    lib.presets.insert(preset.id.clone(), preset);
                }
                Err(_) => {
                    lib.skipped_corrupt_files += 1;
                }
            }
        }
        Ok(lib)
    }
}
