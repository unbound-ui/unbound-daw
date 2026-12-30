use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::model::Project;
use crate::spatial_bed_model::{
    AdmObjectMeta, AdmPackFormatMeta, BedLayoutKind, LfeManagementSpec,
    SPATIAL_STUDIO_EXTENSION_KEY, SPATIAL_STUDIO_SCHEMA_VERSION_V1, SpatialBedError,
    SpatialNodeKind, SpatialStudioProjectState, SphericalPosition, TrajectoryInterpolation,
    TrajectoryKeyframe, load_spatial_studio_state, save_spatial_studio_state,
    validate_spatial_studio_state,
};
use crate::timebase::Tick;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpatialStudioHealthReport {
    pub valid: bool,
    pub present_in_project: bool,
    pub extra_key: String,
    pub schema_version: u32,
    pub layout_code: String,
    pub object_count: usize,
    pub lfe_cutoff_hz: u32,
    pub fnv1a_checksum: u64,
    pub error_message: Option<String>,
}

const fn layout_code(layout: BedLayoutKind) -> &'static str {
    match layout {
        BedLayoutKind::Stereo20 => "stereo_20",
        BedLayoutKind::Surround51 => "surround_51",
        BedLayoutKind::Atmos714 => "atmos_714",
    }
}

pub fn compute_spatial_studio_checksum(
    state: &SpatialStudioProjectState,
) -> Result<u64, SpatialBedError> {
    let payload = state.to_canonical_json()?;
    Ok(fnv1a_64(payload.as_bytes()))
}

pub fn load_project_spatial_studio_state(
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

#[must_use]
pub fn load_project_spatial_studio_state_with_fallback(
    project: &Project,
) -> (SpatialStudioProjectState, Option<SpatialBedError>) {
    match load_project_spatial_studio_state(project) {
        Ok(Some(state)) => (state, None),
        Ok(None) => (
            SpatialStudioProjectState::new(BedLayoutKind::Atmos714),
            None,
        ),
        Err(err) => (
            SpatialStudioProjectState::new(BedLayoutKind::Atmos714),
            Some(err),
        ),
    }
}

pub fn save_project_spatial_studio_state(
    project: &mut Project,
    state: &SpatialStudioProjectState,
) -> Result<u64, SpatialBedError> {
    let canonical = state.canonicalized();
    validate_spatial_studio_state(&canonical)?;
    let checksum = compute_spatial_studio_checksum(&canonical)?;
    save_spatial_studio_state(project, &canonical)?;
    Ok(checksum)
}

pub fn store_project_spatial_studio_optional(
    project: &mut Project,
    state: Option<&SpatialStudioProjectState>,
) -> Result<(), SpatialBedError> {
    match state {
        Some(cfg) => {
            let canonical = cfg.canonicalized();
            validate_spatial_studio_state(&canonical)?;
            save_spatial_studio_state(project, &canonical)
        }
        None => {
            project.extra_fields.remove(SPATIAL_STUDIO_EXTENSION_KEY);
            Ok(())
        }
    }
}

pub fn project_spatial_studio_checksum(project: &Project) -> Result<Option<u64>, SpatialBedError> {
    match load_project_spatial_studio_state(project)? {
        Some(state) => Ok(Some(compute_spatial_studio_checksum(&state)?)),
        None => Ok(None),
    }
}

#[must_use]
pub fn spatial_studio_health_check(project: &Project) -> SpatialStudioHealthReport {
    let present_in_project = project
        .extra_fields
        .contains_key(SPATIAL_STUDIO_EXTENSION_KEY);
    match load_project_spatial_studio_state(project) {
        Ok(Some(state)) => {
            let checksum = compute_spatial_studio_checksum(&state).unwrap_or(0);
            SpatialStudioHealthReport {
                valid: checksum != 0,
                present_in_project,
                extra_key: SPATIAL_STUDIO_EXTENSION_KEY.to_owned(),
                schema_version: state.schema_version,
                layout_code: layout_code(state.master_bed_layout).to_owned(),
                object_count: state.objects.len(),
                lfe_cutoff_hz: state.lfe_management.cutoff_hz,
                fnv1a_checksum: checksum,
                error_message: None,
            }
        }
        Ok(None) => SpatialStudioHealthReport {
            valid: true,
            present_in_project: false,
            extra_key: SPATIAL_STUDIO_EXTENSION_KEY.to_owned(),
            schema_version: SPATIAL_STUDIO_SCHEMA_VERSION_V1,
            layout_code: layout_code(BedLayoutKind::Atmos714).to_owned(),
            object_count: 0,
            lfe_cutoff_hz: LfeManagementSpec::default().cutoff_hz,
            fnv1a_checksum: 0,
            error_message: None,
        },
        Err(err) => SpatialStudioHealthReport {
            valid: false,
            present_in_project,
            extra_key: SPATIAL_STUDIO_EXTENSION_KEY.to_owned(),
            schema_version: SPATIAL_STUDIO_SCHEMA_VERSION_V1,
            layout_code: layout_code(BedLayoutKind::Atmos714).to_owned(),
            object_count: 0,
            lfe_cutoff_hz: LfeManagementSpec::default().cutoff_hz,
            fnv1a_checksum: 0,
            error_message: Some(err.to_string()),
        },
    }
}

const fn pos(azimuth_deg: f64, elevation_deg: f64, distance_m: f64) -> SphericalPosition {
    SphericalPosition {
        azimuth_deg,
        elevation_deg,
        distance_m,
    }
}

#[must_use]
pub fn showcase_spatial_studio_state() -> SpatialStudioProjectState {
    let mut state = SpatialStudioProjectState::new(BedLayoutKind::Atmos714);
    state.lfe_management = LfeManagementSpec {
        enabled: true,
        cutoff_hz: 80,
        lfe_gain_db: 0.0,
    };
    state.pack_formats.insert(
        "AP_0002".to_owned(),
        AdmPackFormatMeta {
            pack_format_id: "AP_0002".to_owned(),
            name: "动态空间对象封装".to_owned(),
            node_kind: SpatialNodeKind::DynamicObject,
            bed_layout: None,
        },
    );

    let lead_obj = AdmObjectMeta {
        object_id: "AO_0001".to_owned(),
        name: "主唱对象".to_owned(),
        node_kind: SpatialNodeKind::DynamicObject,
        track_id: None,
        bus_id: None,
        pack_format_id: "AP_0002".to_owned(),
        bed_channel: None,
        default_position: pos(0.0, 12.0, 6.5),
        default_spread: 0.24,
        default_gain: 1.0,
        lfe_send_gain: 0.0,
        mute: false,
        keyframes: vec![
            TrajectoryKeyframe {
                tick: Tick::new(0),
                position: pos(18.0, 8.0, 6.0),
                spread: 0.20,
                gain: 1.0,
                interpolation: TrajectoryInterpolation::CatmullRom,
            },
            TrajectoryKeyframe {
                tick: Tick::new(2400),
                position: pos(0.0, 18.0, 6.8),
                spread: 0.28,
                gain: 1.0,
                interpolation: TrajectoryInterpolation::CatmullRom,
            },
            TrajectoryKeyframe {
                tick: Tick::new(4800),
                position: pos(-22.0, 12.0, 6.2),
                spread: 0.24,
                gain: 1.0,
                interpolation: TrajectoryInterpolation::CatmullRom,
            },
        ],
    };

    let flyover_obj = AdmObjectMeta {
        object_id: "AO_0002".to_owned(),
        name: "穹顶飞越音效".to_owned(),
        node_kind: SpatialNodeKind::DynamicObject,
        track_id: None,
        bus_id: None,
        pack_format_id: "AP_0002".to_owned(),
        bed_channel: None,
        default_position: pos(-155.0, 42.0, 10.4),
        default_spread: 0.32,
        default_gain: 0.9,
        lfe_send_gain: 0.15,
        mute: false,
        keyframes: vec![
            TrajectoryKeyframe {
                tick: Tick::new(0),
                position: pos(-155.0, 38.0, 10.5),
                spread: 0.25,
                gain: 0.9,
                interpolation: TrajectoryInterpolation::CatmullRom,
            },
            TrajectoryKeyframe {
                tick: Tick::new(3840),
                position: pos(165.0, 52.0, 9.8),
                spread: 0.34,
                gain: 0.9,
                interpolation: TrajectoryInterpolation::CatmullRom,
            },
        ],
    };

    state.objects.insert("AO_0001".to_owned(), lead_obj);
    state.objects.insert("AO_0002".to_owned(), flyover_obj);
    if let Some(content) = state.contents.get_mut("AC_0001") {
        content.object_ids.insert("AO_0001".to_owned());
        content.object_ids.insert("AO_0002".to_owned());
    }
    state.canonicalized()
}
