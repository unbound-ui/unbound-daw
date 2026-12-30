use serde::{Deserialize, Serialize};

use crate::model::Project;
use crate::spatial_bed_model::{
    AdmContentMeta, AdmObjectMeta, BedLayoutKind, LfeManagementSpec, SPATIAL_STUDIO_EXTENSION_KEY,
    SPATIAL_STUDIO_SCHEMA_VERSION_V1, SpatialBedError, SpatialNodeKind, SpatialStudioProjectState,
    SphericalPosition, TrajectoryInterpolation, TrajectoryKeyframe, load_spatial_studio_state,
    save_spatial_studio_state, validate_spatial_studio_state,
};
use crate::timebase::Tick;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpatialStudioExtensionHealth {
    pub extension_key: String,
    pub schema_version: u32,
    pub present: bool,
    pub checksum_valid: bool,
    pub master_bed_layout: BedLayoutKind,
    pub object_count: usize,
    pub bed_count: usize,
    pub dynamic_object_count: usize,
    pub lfe_enabled: bool,
    pub lfe_cutoff_hz: u32,
    pub checksum_fnv1a: u64,
    pub coexisting_other_keys: Vec<String>,
    pub diagnostic: Option<String>,
}

#[must_use]
pub fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn canonical_spatial_studio_fnv1a_64(
    state: &SpatialStudioProjectState,
) -> Result<u64, SpatialBedError> {
    let canonical_json = state.to_canonical_json()?;
    Ok(fnv1a_64_bytes(canonical_json.as_bytes()))
}

pub fn load_project_spatial_studio_optional(
    project: &Project,
) -> Result<Option<SpatialStudioProjectState>, SpatialBedError> {
    if !project
        .extra_fields
        .contains_key(SPATIAL_STUDIO_EXTENSION_KEY)
    {
        return Ok(None);
    }
    load_spatial_studio_state(project).map(Some)
}

pub fn store_project_spatial_studio_optional(
    project: &mut Project,
    state: Option<&SpatialStudioProjectState>,
) -> Result<u64, SpatialBedError> {
    match state {
        Some(value) => {
            validate_spatial_studio_state(value)?;
            let checksum = canonical_spatial_studio_fnv1a_64(value)?;
            save_spatial_studio_state(project, value)?;
            Ok(checksum)
        }
        None => {
            project.extra_fields.remove(SPATIAL_STUDIO_EXTENSION_KEY);
            Ok(0)
        }
    }
}

#[must_use]
pub fn spatial_studio_health_check(project: &Project) -> SpatialStudioExtensionHealth {
    let coexisting_other_keys: Vec<String> = project
        .extra_fields
        .keys()
        .filter(|key| key.as_str() != SPATIAL_STUDIO_EXTENSION_KEY)
        .cloned()
        .collect();

    if !project
        .extra_fields
        .contains_key(SPATIAL_STUDIO_EXTENSION_KEY)
    {
        return SpatialStudioExtensionHealth {
            extension_key: SPATIAL_STUDIO_EXTENSION_KEY.to_string(),
            schema_version: SPATIAL_STUDIO_SCHEMA_VERSION_V1,
            present: false,
            checksum_valid: true,
            master_bed_layout: BedLayoutKind::Stereo20,
            object_count: 0,
            bed_count: 0,
            dynamic_object_count: 0,
            lfe_enabled: true,
            lfe_cutoff_hz: LfeManagementSpec::default().cutoff_hz,
            checksum_fnv1a: 0,
            coexisting_other_keys,
            diagnostic: None,
        };
    }

    match load_spatial_studio_state(project) {
        Ok(state) => {
            let bed_count = state
                .objects
                .values()
                .filter(|obj| obj.node_kind == SpatialNodeKind::Bed)
                .count();
            let dynamic_object_count = state
                .objects
                .values()
                .filter(|obj| obj.node_kind == SpatialNodeKind::DynamicObject)
                .count();
            match canonical_spatial_studio_fnv1a_64(&state) {
                Ok(checksum) => SpatialStudioExtensionHealth {
                    extension_key: SPATIAL_STUDIO_EXTENSION_KEY.to_string(),
                    schema_version: state.schema_version,
                    present: true,
                    checksum_valid: true,
                    master_bed_layout: state.master_bed_layout,
                    object_count: state.objects.len(),
                    bed_count,
                    dynamic_object_count,
                    lfe_enabled: state.lfe_management.enabled,
                    lfe_cutoff_hz: state.lfe_management.cutoff_hz,
                    checksum_fnv1a: checksum,
                    coexisting_other_keys,
                    diagnostic: None,
                },
                Err(err) => SpatialStudioExtensionHealth {
                    extension_key: SPATIAL_STUDIO_EXTENSION_KEY.to_string(),
                    schema_version: state.schema_version,
                    present: true,
                    checksum_valid: false,
                    master_bed_layout: state.master_bed_layout,
                    object_count: state.objects.len(),
                    bed_count,
                    dynamic_object_count,
                    lfe_enabled: state.lfe_management.enabled,
                    lfe_cutoff_hz: state.lfe_management.cutoff_hz,
                    checksum_fnv1a: 0,
                    coexisting_other_keys,
                    diagnostic: Some(err.to_string()),
                },
            }
        }
        Err(err) => SpatialStudioExtensionHealth {
            extension_key: SPATIAL_STUDIO_EXTENSION_KEY.to_string(),
            schema_version: SPATIAL_STUDIO_SCHEMA_VERSION_V1,
            present: true,
            checksum_valid: false,
            master_bed_layout: BedLayoutKind::Stereo20,
            object_count: 0,
            bed_count: 0,
            dynamic_object_count: 0,
            lfe_enabled: false,
            lfe_cutoff_hz: LfeManagementSpec::default().cutoff_hz,
            checksum_fnv1a: 0,
            coexisting_other_keys,
            diagnostic: Some(err.to_string()),
        },
    }
}

#[must_use]
pub fn build_showcase_spatial_studio_state(layout: BedLayoutKind) -> SpatialStudioProjectState {
    let mut state = SpatialStudioProjectState::new(layout);
    let pack_id = state
        .pack_formats
        .iter()
        .find(|(_, pack)| pack.node_kind == SpatialNodeKind::DynamicObject)
        .map(|(id, _)| id.clone())
        .unwrap_or_else(|| "AP_00030001".to_string());

    let obj_id = "AO_1001".to_string();
    let object = AdmObjectMeta {
        object_id: obj_id.clone(),
        name: "环绕主奏声像".to_string(),
        node_kind: SpatialNodeKind::DynamicObject,
        track_id: None,
        bus_id: None,
        pack_format_id: pack_id,
        bed_channel: None,
        default_position: SphericalPosition::new_unchecked(35.0, 20.0, 2.4),
        default_spread: 0.18,
        default_gain: 1.0,
        lfe_send_gain: 0.15,
        mute: false,
        keyframes: vec![
            TrajectoryKeyframe {
                tick: Tick::new(0),
                position: SphericalPosition::new_unchecked(35.0, 20.0, 2.4),
                spread: 0.18,
                gain: 1.0,
                interpolation: TrajectoryInterpolation::Linear,
            },
            TrajectoryKeyframe {
                tick: Tick::new(1920),
                position: SphericalPosition::new_unchecked(-45.0, 35.0, 3.0),
                spread: 0.25,
                gain: 1.0,
                interpolation: TrajectoryInterpolation::CatmullRom,
            },
            TrajectoryKeyframe {
                tick: Tick::new(3840),
                position: SphericalPosition::new_unchecked(120.0, 15.0, 2.2),
                spread: 0.12,
                gain: 0.95,
                interpolation: TrajectoryInterpolation::Linear,
            },
        ],
    };

    state.objects.insert(obj_id.clone(), object);
    if let Some(content) = state.contents.values_mut().next() {
        content.object_ids.insert(obj_id);
    } else {
        let mut object_ids = std::collections::BTreeSet::new();
        object_ids.insert(obj_id);
        let content_id = "ACO_1001".to_string();
        state.contents.insert(
            content_id.clone(),
            AdmContentMeta {
                content_id: content_id.clone(),
                name: "空间动态对象层".to_string(),
                object_ids,
            },
        );
        state.programme.content_ids.insert(content_id);
    }

    state.canonicalized()
}
