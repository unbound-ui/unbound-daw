use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::id::{BusId, TrackId};

use super::error::SpatialBedError;
use super::topology::{
    ALLOWED_LFE_CUTOFF_HZ, BedLayoutKind, DEFAULT_LFE_CUTOFF_HZ, MAX_GAIN_LINEAR, MAX_LFE_GAIN_DB,
    MAX_SPREAD, MIN_GAIN_LINEAR, MIN_LFE_GAIN_DB, MIN_SPREAD, SpeakerChannelId, SphericalPosition,
    normalize_zero, validate_finite_in_range,
};
use super::trajectory::TrajectoryKeyframe;

pub const SPATIAL_STUDIO_SCHEMA_VERSION_V1: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SpatialNodeKind {
    Bed,
    DynamicObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LfeManagementSpec {
    pub enabled: bool,
    pub cutoff_hz: u32,
    pub lfe_gain_db: f64,
}

impl Default for LfeManagementSpec {
    fn default() -> Self {
        Self {
            enabled: true,
            cutoff_hz: DEFAULT_LFE_CUTOFF_HZ,
            lfe_gain_db: 0.0,
        }
    }
}

impl LfeManagementSpec {
    pub fn canonicalized(&self) -> Self {
        Self {
            enabled: self.enabled,
            cutoff_hz: self.cutoff_hz,
            lfe_gain_db: normalize_zero(self.lfe_gain_db),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdmProgrammeMeta {
    pub programme_id: String,
    pub name: String,
    pub language: String,
    pub reference_layout: BedLayoutKind,
    pub content_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdmContentMeta {
    pub content_id: String,
    pub name: String,
    pub object_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdmPackFormatMeta {
    pub pack_format_id: String,
    pub name: String,
    pub node_kind: SpatialNodeKind,
    pub bed_layout: Option<BedLayoutKind>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdmObjectMeta {
    pub object_id: String,
    pub name: String,
    pub node_kind: SpatialNodeKind,
    pub track_id: Option<TrackId>,
    pub bus_id: Option<BusId>,
    pub pack_format_id: String,
    pub bed_channel: Option<SpeakerChannelId>,
    pub default_position: SphericalPosition,
    pub default_spread: f64,
    pub default_gain: f64,
    pub lfe_send_gain: f64,
    pub mute: bool,
    pub keyframes: Vec<TrajectoryKeyframe>,
}

impl AdmObjectMeta {
    pub fn canonicalized(&self) -> Self {
        Self {
            object_id: self.object_id.clone(),
            name: self.name.clone(),
            node_kind: self.node_kind,
            track_id: self.track_id,
            bus_id: self.bus_id,
            pack_format_id: self.pack_format_id.clone(),
            bed_channel: self.bed_channel,
            default_position: self.default_position.canonicalized(),
            default_spread: normalize_zero(self.default_spread),
            default_gain: normalize_zero(self.default_gain),
            lfe_send_gain: normalize_zero(self.lfe_send_gain),
            mute: self.mute,
            keyframes: self
                .keyframes
                .iter()
                .map(TrajectoryKeyframe::canonicalized)
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpatialStudioProjectState {
    pub schema_version: u32,
    pub master_bed_layout: BedLayoutKind,
    pub lfe_management: LfeManagementSpec,
    pub programme: AdmProgrammeMeta,
    pub contents: BTreeMap<String, AdmContentMeta>,
    pub pack_formats: BTreeMap<String, AdmPackFormatMeta>,
    pub objects: BTreeMap<String, AdmObjectMeta>,
}

impl SpatialStudioProjectState {
    pub fn new(master_bed_layout: BedLayoutKind) -> Self {
        let mut content_ids = BTreeSet::new();
        content_ids.insert("AC_0001".to_string());

        let mut contents = BTreeMap::new();
        contents.insert(
            "AC_0001".to_string(),
            AdmContentMeta {
                content_id: "AC_0001".to_string(),
                name: "主空间声场".to_string(),
                object_ids: BTreeSet::new(),
            },
        );

        let mut pack_formats = BTreeMap::new();
        pack_formats.insert(
            "AP_BED_MAIN".to_string(),
            AdmPackFormatMeta {
                pack_format_id: "AP_BED_MAIN".to_string(),
                name: format!("标准声床 {}", master_bed_layout.label()),
                node_kind: SpatialNodeKind::Bed,
                bed_layout: Some(master_bed_layout),
            },
        );
        pack_formats.insert(
            "AP_OBJ_DYN".to_string(),
            AdmPackFormatMeta {
                pack_format_id: "AP_OBJ_DYN".to_string(),
                name: "动态三维对象".to_string(),
                node_kind: SpatialNodeKind::DynamicObject,
                bed_layout: None,
            },
        );

        Self {
            schema_version: SPATIAL_STUDIO_SCHEMA_VERSION_V1,
            master_bed_layout,
            lfe_management: LfeManagementSpec::default(),
            programme: AdmProgrammeMeta {
                programme_id: "APR_0001".to_string(),
                name: "主全景声节目".to_string(),
                language: "zh-CN".to_string(),
                reference_layout: master_bed_layout,
                content_ids,
            },
            contents,
            pack_formats,
            objects: BTreeMap::new(),
        }
    }

    pub fn canonicalized(&self) -> Self {
        let objects = self
            .objects
            .iter()
            .map(|(k, v)| (k.clone(), v.canonicalized()))
            .collect();
        Self {
            schema_version: self.schema_version,
            master_bed_layout: self.master_bed_layout,
            lfe_management: self.lfe_management.canonicalized(),
            programme: self.programme.clone(),
            contents: self.contents.clone(),
            pack_formats: self.pack_formats.clone(),
            objects,
        }
    }
}

pub fn validate_spatial_studio_state(
    state: &SpatialStudioProjectState,
) -> Result<(), SpatialBedError> {
    if state.schema_version == 0 || state.schema_version > SPATIAL_STUDIO_SCHEMA_VERSION_V1 {
        return Err(SpatialBedError::UnsupportedSchemaVersion {
            version: state.schema_version,
            max_supported: SPATIAL_STUDIO_SCHEMA_VERSION_V1,
        });
    }

    if !ALLOWED_LFE_CUTOFF_HZ.contains(&state.lfe_management.cutoff_hz) {
        return Err(SpatialBedError::InvalidLfeCutoffHz {
            cutoff_hz: state.lfe_management.cutoff_hz,
        });
    }
    validate_finite_in_range(
        "lfe_management.lfe_gain_db",
        state.lfe_management.lfe_gain_db,
        MIN_LFE_GAIN_DB,
        MAX_LFE_GAIN_DB,
    )?;

    if state.programme.programme_id.trim().is_empty() {
        return Err(SpatialBedError::EmptyField {
            field: "programme.programme_id".to_string(),
        });
    }
    if state.programme.name.trim().is_empty() {
        return Err(SpatialBedError::EmptyField {
            field: "programme.name".to_string(),
        });
    }

    for (key, content) in &state.contents {
        if key != &content.content_id {
            return Err(SpatialBedError::MismatchedMapKey {
                key: key.clone(),
                expected_id: content.content_id.clone(),
            });
        }
        if content.content_id.trim().is_empty() {
            return Err(SpatialBedError::EmptyField {
                field: "contents.content_id".to_string(),
            });
        }
        if content.name.trim().is_empty() {
            return Err(SpatialBedError::EmptyField {
                field: format!("contents[{key}].name"),
            });
        }
    }

    for (key, pack) in &state.pack_formats {
        if key != &pack.pack_format_id {
            return Err(SpatialBedError::MismatchedMapKey {
                key: key.clone(),
                expected_id: pack.pack_format_id.clone(),
            });
        }
        if pack.pack_format_id.trim().is_empty() {
            return Err(SpatialBedError::EmptyField {
                field: "pack_formats.pack_format_id".to_string(),
            });
        }
        if pack.name.trim().is_empty() {
            return Err(SpatialBedError::EmptyField {
                field: format!("pack_formats[{key}].name"),
            });
        }
    }

    for (key, obj) in &state.objects {
        if key != &obj.object_id {
            return Err(SpatialBedError::MismatchedMapKey {
                key: key.clone(),
                expected_id: obj.object_id.clone(),
            });
        }
        validate_adm_object(state, obj)?;
    }

    Ok(())
}

fn validate_adm_object(
    state: &SpatialStudioProjectState,
    obj: &AdmObjectMeta,
) -> Result<(), SpatialBedError> {
    if obj.object_id.trim().is_empty() {
        return Err(SpatialBedError::EmptyField {
            field: "object.object_id".to_string(),
        });
    }
    if obj.name.trim().is_empty() {
        return Err(SpatialBedError::EmptyField {
            field: format!("objects[{}].name", obj.object_id),
        });
    }
    if !state.pack_formats.contains_key(&obj.pack_format_id) {
        return Err(SpatialBedError::UnknownPackFormat {
            object_id: obj.object_id.clone(),
            pack_format_id: obj.pack_format_id.clone(),
        });
    }
    if obj.node_kind == SpatialNodeKind::Bed
        && let Some(ch) = obj.bed_channel
        && state.master_bed_layout.find_channel(ch).is_none()
    {
        return Err(SpatialBedError::InvalidBedChannelAssignment {
            object_id: obj.object_id.clone(),
            layout: state.master_bed_layout.label().to_string(),
            channel: ch.code().to_string(),
        });
    }
    obj.default_position
        .validate(&format!("objects[{}].default_position", obj.object_id))?;
    validate_finite_in_range(
        &format!("objects[{}].default_spread", obj.object_id),
        obj.default_spread,
        MIN_SPREAD,
        MAX_SPREAD,
    )?;
    validate_finite_in_range(
        &format!("objects[{}].default_gain", obj.object_id),
        obj.default_gain,
        MIN_GAIN_LINEAR,
        MAX_GAIN_LINEAR,
    )?;
    validate_finite_in_range(
        &format!("objects[{}].lfe_send_gain", obj.object_id),
        obj.lfe_send_gain,
        0.0,
        1.0,
    )?;

    let mut prev_tick: Option<u64> = None;
    for (idx, kf) in obj.keyframes.iter().enumerate() {
        let tick = kf.tick.get();
        if let Some(prev) = prev_tick {
            if tick == prev {
                return Err(SpatialBedError::DuplicateKeyframeTick {
                    object_id: obj.object_id.clone(),
                    tick,
                });
            }
            if tick < prev {
                return Err(SpatialBedError::UnsortedKeyframes {
                    object_id: obj.object_id.clone(),
                    prev_tick: prev,
                    next_tick: tick,
                });
            }
        }
        prev_tick = Some(tick);
        kf.validate(&format!("objects[{}].keyframes[{idx}]", obj.object_id))?;
    }

    Ok(())
}
