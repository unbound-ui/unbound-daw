use serde_json::{Map, Value, json};

use crate::audio_clip::{
    MAX_AUDIO_ASSET_CHANNELS, MAX_AUDIO_ASSET_SAMPLE_RATE_HZ, MIN_AUDIO_ASSET_CHANNELS,
    MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
};
use crate::automation::{
    MAX_AUTOMATION_TENSION, MAX_MODULATION_DEPTH, MIN_AUTOMATION_TENSION, MIN_MODULATION_DEPTH,
};
use crate::group_bus::MAX_GROUP_BUS_COLOR_INDEX;
use crate::model::{
    MAX_TRACK_COLOR_INDEX, MAX_TRACK_GAIN_DB, MAX_TRACK_PAN, MIN_TRACK_GAIN_DB, MIN_TRACK_PAN,
};
use crate::timebase::{MAX_BPM_MILLI, MIN_BPM_MILLI};

use super::l1_container::{SENTINEL_NAN, SENTINEL_NEG_INF, SENTINEL_POS_INF};
use super::types::{
    DiagnosticFinding, DiagnosticLevel, DiagnosticSeverity, FaultCode, RepairAction,
};

const DEFAULT_BPM_MILLI: u32 = 120_000;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct RawInventory {
    pub tracks_total: usize,
    pub clips_total: usize,
    pub notes_total: usize,
    pub audio_clips_total: usize,
}

pub(crate) fn sanitize_project_json(
    root_envelope: &mut Value,
    findings: &mut Vec<DiagnosticFinding>,
) -> RawInventory {
    let Some(project_obj) = root_envelope
        .as_object_mut()
        .and_then(|obj| obj.get_mut("project"))
        .and_then(Value::as_object_mut)
    else {
        return RawInventory::default();
    };

    let inventory = count_raw_inventory(project_obj);

    ensure_non_empty_string(
        project_obj,
        "name",
        "Recovered Project",
        "$.project.name",
        FaultCode::MalformedProjectField,
        findings,
    );

    if !project_obj.get("revision").is_some_and(Value::is_u64) {
        let orig = project_obj.get("revision").map(ToString::to_string);
        project_obj.insert("revision".to_string(), Value::from(0_u64));
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L1EncodingContainer,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::MalformedProjectField,
            json_path: "$.project.revision".to_string(),
            original_value: orig,
            repaired_value: Some("0".to_string()),
            action: RepairAction::ReplacedWithDefault,
            message: "normalized missing or invalid project revision".to_string(),
        });
    }

    sanitize_timebase(project_obj, findings);
    sanitize_tempo_map(project_obj, findings);
    sanitize_loop_region(project_obj, findings);
    sanitize_id_allocator(project_obj, findings);
    sanitize_audio_assets(project_obj, findings);
    sanitize_buses(project_obj, findings);
    sanitize_group_bus_meta(project_obj, findings);
    sanitize_tracks(project_obj, findings);

    if let Some(master_fx) = project_obj.get_mut("master_fx")
        && !master_fx.is_null()
    {
        if let Some(obj) = master_fx.as_object_mut() {
            sanitize_patch_graph_json(obj, "$.project.master_fx", findings);
        } else {
            let orig = master_fx.to_string();
            *master_fx = Value::Null;
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L1EncodingContainer,
                severity: DiagnosticSeverity::Warning,
                code: FaultCode::MalformedProjectField,
                json_path: "$.project.master_fx".to_string(),
                original_value: Some(orig),
                repaired_value: Some("null".to_string()),
                action: RepairAction::PrunedInvalidEntry,
                message: "cleared malformed non-object master_fx".to_string(),
            });
        }
    }

    sanitize_automation_lanes(project_obj, findings);
    sanitize_modulators(project_obj, findings);
    sanitize_modulation_routes(project_obj, findings);

    inventory
}

fn count_raw_inventory(project_obj: &Map<String, Value>) -> RawInventory {
    let mut inv = RawInventory::default();
    let Some(tracks) = project_obj.get("tracks").and_then(Value::as_object) else {
        return inv;
    };
    inv.tracks_total = tracks.len();
    for track_val in tracks.values() {
        let Some(track_obj) = track_val.as_object() else {
            continue;
        };
        if let Some(clips) = track_obj.get("clips").and_then(Value::as_object) {
            inv.clips_total += clips.len();
            for clip_val in clips.values() {
                if let Some(notes) = clip_val
                    .as_object()
                    .and_then(|c| c.get("notes"))
                    .and_then(Value::as_object)
                {
                    inv.notes_total += notes.len();
                }
            }
        }
        if let Some(audio_clips) = track_obj.get("audio_clips").and_then(Value::as_object) {
            inv.audio_clips_total += audio_clips.len();
        }
    }
    inv
}

fn sanitize_timebase(project_obj: &mut Map<String, Value>, findings: &mut Vec<DiagnosticFinding>) {
    if !project_obj.get("timebase").is_some_and(Value::is_object) {
        let orig = project_obj.get("timebase").map(ToString::to_string);
        project_obj.insert(
            "timebase".to_string(),
            json!({
                "bpm_milli": DEFAULT_BPM_MILLI,
                "time_signature": {
                    "numerator": 4,
                    "beat_unit": "quarter"
                }
            }),
        );
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L3DomainValuesAndNodes,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::InvalidBpmMilli,
            json_path: "$.project.timebase".to_string(),
            original_value: orig,
            repaired_value: Some("120.0 BPM 4/4".to_string()),
            action: RepairAction::ReplacedWithDefault,
            message: "replaced missing or malformed timebase with 120 BPM 4/4".to_string(),
        });
        return;
    }

    let Some(tb) = project_obj
        .get_mut("timebase")
        .and_then(Value::as_object_mut)
    else {
        return;
    };

    sanitize_bpm_milli_field(tb, "bpm_milli", "$.project.timebase.bpm_milli", findings);
    sanitize_time_signature_field(
        tb,
        "time_signature",
        "$.project.timebase.time_signature",
        findings,
    );
}

fn sanitize_bpm_milli_field(
    obj: &mut Map<String, Value>,
    key: &str,
    path: &str,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let raw = obj.get(key);
    let parsed_i64 = raw.and_then(|v| {
        v.as_i64().or_else(|| {
            v.as_f64()
                .filter(|f| f.is_finite())
                .map(|f| f.round() as i64)
        })
    });
    match parsed_i64 {
        Some(v) if (i64::from(MIN_BPM_MILLI)..=i64::from(MAX_BPM_MILLI)).contains(&v) => {
            obj.insert(key.to_string(), Value::from(v as u32));
        }
        Some(v) => {
            let clamped = v.clamp(i64::from(MIN_BPM_MILLI), i64::from(MAX_BPM_MILLI)) as u32;
            obj.insert(key.to_string(), Value::from(clamped));
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L3DomainValuesAndNodes,
                severity: DiagnosticSeverity::Error,
                code: FaultCode::InvalidBpmMilli,
                json_path: path.to_string(),
                original_value: Some(v.to_string()),
                repaired_value: Some(clamped.to_string()),
                action: RepairAction::Clamped,
                message: format!(
                    "clamped bpm_milli to allowed range {MIN_BPM_MILLI}..={MAX_BPM_MILLI}"
                ),
            });
        }
        None => {
            let orig = raw.map(ToString::to_string);
            obj.insert(key.to_string(), Value::from(DEFAULT_BPM_MILLI));
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L3DomainValuesAndNodes,
                severity: DiagnosticSeverity::Error,
                code: FaultCode::InvalidBpmMilli,
                json_path: path.to_string(),
                original_value: orig,
                repaired_value: Some(DEFAULT_BPM_MILLI.to_string()),
                action: RepairAction::ReplacedWithDefault,
                message: "replaced invalid bpm_milli with default 120000".to_string(),
            });
        }
    }
}

fn sanitize_time_signature_field(
    obj: &mut Map<String, Value>,
    key: &str,
    path: &str,
    findings: &mut Vec<DiagnosticFinding>,
) {
    if !obj.get(key).is_some_and(Value::is_object) {
        let orig = obj.get(key).map(ToString::to_string);
        obj.insert(
            key.to_string(),
            json!({ "numerator": 4, "beat_unit": "quarter" }),
        );
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L3DomainValuesAndNodes,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::InvalidTimeSignature,
            json_path: path.to_string(),
            original_value: orig,
            repaired_value: Some("4/4".to_string()),
            action: RepairAction::ReplacedWithDefault,
            message: "replaced malformed time_signature with 4/4".to_string(),
        });
        return;
    }

    let Some(ts) = obj.get_mut(key).and_then(Value::as_object_mut) else {
        return;
    };

    let valid_num = ts
        .get("numerator")
        .and_then(Value::as_u64)
        .filter(|&n| (1..=32).contains(&n));
    if valid_num.is_none() {
        let orig = ts.get("numerator").map(ToString::to_string);
        ts.insert("numerator".to_string(), Value::from(4_u8));
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L3DomainValuesAndNodes,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::InvalidTimeSignature,
            json_path: format!("{path}.numerator"),
            original_value: orig,
            repaired_value: Some("4".to_string()),
            action: RepairAction::ReplacedWithDefault,
            message: "replaced invalid time_signature numerator with 4".to_string(),
        });
    }

    let valid_unit = ts
        .get("beat_unit")
        .and_then(Value::as_str)
        .is_some_and(|u| {
            matches!(
                u,
                "whole" | "half" | "quarter" | "eighth" | "sixteenth" | "thirty_second"
            )
        });
    if !valid_unit {
        let orig = ts.get("beat_unit").map(ToString::to_string);
        ts.insert("beat_unit".to_string(), Value::from("quarter"));
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L3DomainValuesAndNodes,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::InvalidTimeSignature,
            json_path: format!("{path}.beat_unit"),
            original_value: orig,
            repaired_value: Some("quarter".to_string()),
            action: RepairAction::ReplacedWithDefault,
            message: "replaced invalid time_signature beat_unit with quarter".to_string(),
        });
    }
}

fn sanitize_tempo_map(project_obj: &mut Map<String, Value>, findings: &mut Vec<DiagnosticFinding>) {
    let Some(val) = project_obj.get_mut("tempo_map") else {
        return;
    };
    if val.is_null() {
        return;
    }
    let Some(tm_obj) = val.as_object_mut() else {
        let orig = val.to_string();
        *val = Value::Null;
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L3DomainValuesAndNodes,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::InvalidTempoMap,
            json_path: "$.project.tempo_map".to_string(),
            original_value: Some(orig),
            repaired_value: Some("null".to_string()),
            action: RepairAction::ReplacedWithDefault,
            message: "reset malformed tempo_map to null".to_string(),
        });
        return;
    };

    if let Some(points) = tm_obj.get_mut("tempo_points").and_then(Value::as_array_mut) {
        for (idx, point) in points.iter_mut().enumerate() {
            if let Some(pt_obj) = point.as_object_mut() {
                let path = format!("$.project.tempo_map.tempo_points[{idx}].bpm_milli");
                sanitize_bpm_milli_field(pt_obj, "bpm_milli", &path, findings);
            }
        }
    }
    if let Some(points) = tm_obj
        .get_mut("time_signature_points")
        .and_then(Value::as_array_mut)
    {
        for (idx, point) in points.iter_mut().enumerate() {
            if let Some(pt_obj) = point.as_object_mut() {
                let path =
                    format!("$.project.tempo_map.time_signature_points[{idx}].time_signature");
                sanitize_time_signature_field(pt_obj, "time_signature", &path, findings);
            }
        }
    }

    let valid = serde_json::from_value::<crate::tempo_map::TempoMap>(val.clone())
        .ok()
        .is_some_and(|tm| tm.validate().is_ok());
    if !valid {
        *val = Value::Null;
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L3DomainValuesAndNodes,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::InvalidTempoMap,
            json_path: "$.project.tempo_map".to_string(),
            original_value: Some("invalid tempo_map".to_string()),
            repaired_value: Some("null".to_string()),
            action: RepairAction::ReplacedWithDefault,
            message: "reset invalid tempo_map to fallback constant timebase".to_string(),
        });
    }
}

fn sanitize_loop_region(
    project_obj: &mut Map<String, Value>,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let invalid = match project_obj.get("loop_region") {
        None | Some(Value::Null) => false,
        Some(Value::Object(obj)) => {
            let start = obj.get("start").and_then(Value::as_u64);
            let end = obj.get("end").and_then(Value::as_u64);
            !matches!((start, end), (Some(s), Some(e)) if s < e)
        }
        Some(_) => true,
    };
    if invalid {
        let orig = project_obj.get("loop_region").map(ToString::to_string);
        project_obj.insert("loop_region".to_string(), Value::Null);
        project_obj.insert("loop_enabled".to_string(), Value::Bool(false));
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L3DomainValuesAndNodes,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::InvalidLoopRegion,
            json_path: "$.project.loop_region".to_string(),
            original_value: orig,
            repaired_value: Some("null".to_string()),
            action: RepairAction::ReplacedWithDefault,
            message: "cleared invalid loop_region and disabled loop_enabled".to_string(),
        });
    }
}

fn sanitize_id_allocator(
    project_obj: &mut Map<String, Value>,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let valid = project_obj
        .get("id_allocator")
        .and_then(Value::as_object)
        .and_then(|obj| obj.get("next_id"))
        .and_then(Value::as_u64)
        .is_some();
    if !valid {
        let orig = project_obj.get("id_allocator").map(ToString::to_string);
        project_obj.insert("id_allocator".to_string(), json!({ "next_id": 1 }));
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::IdAllocatorOutOfSync,
            json_path: "$.project.id_allocator".to_string(),
            original_value: orig,
            repaired_value: Some("{\"next_id\":1}".to_string()),
            action: RepairAction::RecomputedAllocator,
            message: "rebuilt missing or malformed id_allocator".to_string(),
        });
    }
}

fn sanitize_audio_assets(
    project_obj: &mut Map<String, Value>,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let Some(map) = ensure_object_map(project_obj, "audio_assets", findings) else {
        return;
    };
    let mut bad_keys = Vec::new();
    for (key, val) in map.iter_mut() {
        let Ok(key_id) = key.parse::<u64>() else {
            bad_keys.push(key.clone());
            continue;
        };
        let Some(obj) = val.as_object_mut() else {
            bad_keys.push(key.clone());
            continue;
        };
        let base_path = format!("$.project.audio_assets.{key}");
        normalize_entity_id(obj, key_id, &format!("{base_path}.id"), findings);
        ensure_non_empty_string(
            obj,
            "name",
            &format!("Asset {key_id}"),
            &format!("{base_path}.name"),
            FaultCode::InvalidAudioAssetMeta,
            findings,
        );
        if !obj.get("relative_path").is_some_and(Value::is_string) {
            obj.insert("relative_path".to_string(), Value::from(""));
        }
        sanitize_u64_range(
            obj,
            "sample_rate_hz",
            u64::from(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ),
            u64::from(MAX_AUDIO_ASSET_SAMPLE_RATE_HZ),
            u64::from(DEFAULT_SAMPLE_RATE_HZ),
            &format!("{base_path}.sample_rate_hz"),
            FaultCode::InvalidAudioAssetMeta,
            findings,
        );
        sanitize_u64_range(
            obj,
            "channels",
            u64::from(MIN_AUDIO_ASSET_CHANNELS),
            u64::from(MAX_AUDIO_ASSET_CHANNELS),
            2,
            &format!("{base_path}.channels"),
            FaultCode::InvalidAudioAssetMeta,
            findings,
        );
        sanitize_u64_range(
            obj,
            "frame_count",
            1,
            u64::MAX,
            1,
            &format!("{base_path}.frame_count"),
            FaultCode::InvalidAudioAssetMeta,
            findings,
        );
        if !obj.get("content_fnv1a_64").is_some_and(Value::is_u64) {
            obj.insert("content_fnv1a_64".to_string(), Value::from(0_u64));
        }
    }
    for key in bad_keys {
        map.remove(&key);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L1EncodingContainer,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::MalformedProjectField,
            json_path: format!("$.project.audio_assets.{key}"),
            original_value: Some(key),
            repaired_value: None,
            action: RepairAction::PrunedInvalidEntry,
            message: "pruned malformed audio_assets entry".to_string(),
        });
    }
}

fn sanitize_buses(project_obj: &mut Map<String, Value>, findings: &mut Vec<DiagnosticFinding>) {
    let Some(map) = ensure_object_map(project_obj, "buses", findings) else {
        return;
    };
    let mut bad_keys = Vec::new();
    for (key, val) in map.iter_mut() {
        let Ok(key_id) = key.parse::<u64>() else {
            bad_keys.push(key.clone());
            continue;
        };
        let Some(obj) = val.as_object_mut() else {
            bad_keys.push(key.clone());
            continue;
        };
        let base_path = format!("$.project.buses.{key}");
        normalize_entity_id(obj, key_id, &format!("{base_path}.id"), findings);
        ensure_non_empty_string(
            obj,
            "name",
            &format!("Bus {key_id}"),
            &format!("{base_path}.name"),
            FaultCode::MalformedProjectField,
            findings,
        );
        if !obj
            .get("kind")
            .and_then(Value::as_str)
            .is_some_and(|k| matches!(k, "group" | "return"))
        {
            obj.insert("kind".to_string(), Value::from("group"));
        }
        ensure_bool(obj, "mute", false);
        ensure_bool(obj, "solo", false);
        sanitize_clamped_f64(
            obj,
            "gain_db",
            MIN_TRACK_GAIN_DB,
            MAX_TRACK_GAIN_DB,
            0.0,
            &format!("{base_path}.gain_db"),
            FaultCode::OutOfRangeGainDb,
            findings,
        );
        sanitize_clamped_f64(
            obj,
            "pan",
            MIN_TRACK_PAN,
            MAX_TRACK_PAN,
            0.0,
            &format!("{base_path}.pan"),
            FaultCode::OutOfRangePan,
            findings,
        );
        sanitize_bus_target(
            obj,
            "output_target",
            &format!("{base_path}.output_target"),
            findings,
        );
        if !obj.get("fx_chain").is_some_and(Value::is_object) {
            obj.insert(
                "fx_chain".to_string(),
                json!({ "output_node": 1, "nodes": {}, "edges": {} }),
            );
        }
        if let Some(fx_obj) = obj.get_mut("fx_chain").and_then(Value::as_object_mut) {
            sanitize_patch_graph_json(fx_obj, &format!("{base_path}.fx_chain"), findings);
        }
    }
    for key in bad_keys {
        map.remove(&key);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L1EncodingContainer,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::MalformedProjectField,
            json_path: format!("$.project.buses.{key}"),
            original_value: Some(key),
            repaired_value: None,
            action: RepairAction::PrunedInvalidEntry,
            message: "pruned malformed bus entry".to_string(),
        });
    }
}

fn sanitize_group_bus_meta(
    project_obj: &mut Map<String, Value>,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let Some(map) = ensure_object_map(project_obj, "group_bus_meta", findings) else {
        return;
    };
    let mut bad_keys = Vec::new();
    for (key, val) in map.iter_mut() {
        if key.parse::<u64>().is_err() {
            bad_keys.push(key.clone());
            continue;
        }
        let Some(obj) = val.as_object_mut() else {
            bad_keys.push(key.clone());
            continue;
        };
        let base_path = format!("$.project.group_bus_meta.{key}");
        ensure_bool(obj, "collapsed", false);
        sanitize_u64_range(
            obj,
            "color_index",
            0,
            u64::from(MAX_GROUP_BUS_COLOR_INDEX),
            0,
            &format!("{base_path}.color_index"),
            FaultCode::OutOfRangeColorIndex,
            findings,
        );
    }
    for key in bad_keys {
        map.remove(&key);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::InvalidGroupBusMeta,
            json_path: format!("$.project.group_bus_meta.{key}"),
            original_value: Some(key),
            repaired_value: None,
            action: RepairAction::PrunedInvalidEntry,
            message: "pruned malformed group_bus_meta entry".to_string(),
        });
    }
}

fn sanitize_tracks(project_obj: &mut Map<String, Value>, findings: &mut Vec<DiagnosticFinding>) {
    if !project_obj.get("tracks").is_some_and(Value::is_object) {
        let orig = project_obj.get("tracks").map(ToString::to_string);
        project_obj.insert("tracks".to_string(), Value::Object(Map::new()));
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L1EncodingContainer,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::MalformedProjectField,
            json_path: "$.project.tracks".to_string(),
            original_value: orig,
            repaired_value: Some("{}".to_string()),
            action: RepairAction::ReplacedWithDefault,
            message: "replaced missing or non-object tracks map with empty map".to_string(),
        });
        return;
    }

    let Some(tracks) = project_obj.get_mut("tracks").and_then(Value::as_object_mut) else {
        return;
    };

    let mut bad_keys = Vec::new();
    for (key, val) in tracks.iter_mut() {
        let Ok(key_id) = key.parse::<u64>() else {
            bad_keys.push((key.clone(), val.to_string()));
            continue;
        };
        let Some(obj) = val.as_object_mut() else {
            bad_keys.push((key.clone(), val.to_string()));
            continue;
        };
        let base_path = format!("$.project.tracks.{key}");
        normalize_entity_id(obj, key_id, &format!("{base_path}.id"), findings);
        ensure_non_empty_string(
            obj,
            "name",
            &format!("Track {key_id}"),
            &format!("{base_path}.name"),
            FaultCode::MalformedProjectField,
            findings,
        );
        ensure_bool(obj, "mute", false);
        ensure_bool(obj, "solo", false);
        sanitize_clamped_f64(
            obj,
            "gain_db",
            MIN_TRACK_GAIN_DB,
            MAX_TRACK_GAIN_DB,
            0.0,
            &format!("{base_path}.gain_db"),
            FaultCode::OutOfRangeGainDb,
            findings,
        );
        sanitize_clamped_f64(
            obj,
            "pan",
            MIN_TRACK_PAN,
            MAX_TRACK_PAN,
            0.0,
            &format!("{base_path}.pan"),
            FaultCode::OutOfRangePan,
            findings,
        );
        if obj.contains_key("color_index") {
            sanitize_u64_range(
                obj,
                "color_index",
                0,
                u64::from(MAX_TRACK_COLOR_INDEX),
                0,
                &format!("{base_path}.color_index"),
                FaultCode::OutOfRangeColorIndex,
                findings,
            );
        }
        if obj.contains_key("output_target") {
            sanitize_bus_target(
                obj,
                "output_target",
                &format!("{base_path}.output_target"),
                findings,
            );
        }
        sanitize_track_sends(obj, &base_path, findings);
        sanitize_track_record_arm(obj, &base_path, findings);

        if !obj.get("patch").is_some_and(Value::is_object) {
            let orig = obj.get("patch").map(ToString::to_string);
            obj.insert(
                "patch".to_string(),
                json!({ "output_node": 1, "nodes": {}, "edges": {} }),
            );
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L2ReferentialIntegrity,
                severity: DiagnosticSeverity::Error,
                code: FaultCode::PatchMissingOutputNode,
                json_path: format!("{base_path}.patch"),
                original_value: orig,
                repaired_value: Some("empty patch pending fallback".to_string()),
                action: RepairAction::ReplacedWithDefault,
                message: "replaced missing or malformed track patch".to_string(),
            });
        }
        if let Some(patch_obj) = obj.get_mut("patch").and_then(Value::as_object_mut) {
            sanitize_patch_graph_json(patch_obj, &format!("{base_path}.patch"), findings);
        }

        sanitize_track_clips(obj, &base_path, findings);
        sanitize_track_audio_clips(obj, &base_path, findings);

        if obj.contains_key("freeze_state")
            && serde_json::from_value::<crate::freeze::TrackFreezeState>(
                obj.get("freeze_state").cloned().unwrap_or(Value::Null),
            )
            .is_err()
        {
            obj.remove("freeze_state");
        }
    }

    for (key, orig) in bad_keys {
        tracks.remove(&key);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::CorruptedTrackEntry,
            json_path: format!("$.project.tracks.{key}"),
            original_value: Some(orig),
            repaired_value: None,
            action: RepairAction::PrunedInvalidEntry,
            message: "pruned unrecoverable corrupted track entry while salvaging sibling tracks"
                .to_string(),
        });
    }
}

fn sanitize_track_sends(
    track_obj: &mut Map<String, Value>,
    base_path: &str,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let Some(sends) = track_obj.get_mut("sends").and_then(Value::as_object_mut) else {
        if track_obj.contains_key("sends") {
            track_obj.insert("sends".to_string(), Value::Object(Map::new()));
        }
        return;
    };
    let mut bad_keys = Vec::new();
    for (key, val) in sends.iter_mut() {
        let Ok(key_id) = key.parse::<u64>() else {
            bad_keys.push(key.clone());
            continue;
        };
        let Some(obj) = val.as_object_mut() else {
            bad_keys.push(key.clone());
            continue;
        };
        let send_path = format!("{base_path}.sends.{key}");
        normalize_entity_id(obj, key_id, &format!("{send_path}.id"), findings);
        if !obj.get("target_bus").is_some_and(is_u64_like) {
            bad_keys.push(key.clone());
            continue;
        }
        sanitize_clamped_f64(
            obj,
            "gain_db",
            MIN_TRACK_GAIN_DB,
            MAX_TRACK_GAIN_DB,
            0.0,
            &format!("{send_path}.gain_db"),
            FaultCode::OutOfRangeGainDb,
            findings,
        );
        ensure_bool(obj, "enabled", true);
    }
    for key in bad_keys {
        sends.remove(&key);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::DanglingBusTarget,
            json_path: format!("{base_path}.sends.{key}"),
            original_value: Some(key),
            repaired_value: None,
            action: RepairAction::PrunedInvalidEntry,
            message: "pruned malformed send entry".to_string(),
        });
    }
}

fn sanitize_track_record_arm(
    track_obj: &mut Map<String, Value>,
    base_path: &str,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let Some(arm) = track_obj.get_mut("record_arm") else {
        return;
    };
    if let Some(obj) = arm.as_object_mut()
        && let Some(ch_val) = obj.get("input_channel")
        && !ch_val.is_null()
    {
        let valid = ch_val.as_u64().is_some_and(|ch| ch <= 15);
        if !valid {
            let orig = ch_val.to_string();
            obj.insert("input_channel".to_string(), Value::Null);
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L3DomainValuesAndNodes,
                severity: DiagnosticSeverity::Warning,
                code: FaultCode::InvalidRecordArmChannel,
                json_path: format!("{base_path}.record_arm.input_channel"),
                original_value: Some(orig),
                repaired_value: Some("null".to_string()),
                action: RepairAction::ReplacedWithDefault,
                message: "cleared out-of-range MIDI input_channel".to_string(),
            });
        }
    } else if serde_json::from_value::<crate::midi_record::TrackRecordArm>(arm.clone()).is_err() {
        track_obj.remove("record_arm");
    }
}

fn sanitize_track_clips(
    track_obj: &mut Map<String, Value>,
    base_path: &str,
    findings: &mut Vec<DiagnosticFinding>,
) {
    if !track_obj.get("clips").is_some_and(Value::is_object) {
        track_obj.insert("clips".to_string(), Value::Object(Map::new()));
        return;
    }
    let Some(clips) = track_obj.get_mut("clips").and_then(Value::as_object_mut) else {
        return;
    };
    let mut bad_keys = Vec::new();
    for (key, val) in clips.iter_mut() {
        let Ok(key_id) = key.parse::<u64>() else {
            bad_keys.push(key.clone());
            continue;
        };
        let Some(obj) = val.as_object_mut() else {
            bad_keys.push(key.clone());
            continue;
        };
        let clip_path = format!("{base_path}.clips.{key}");
        normalize_entity_id(obj, key_id, &format!("{clip_path}.id"), findings);
        ensure_non_empty_string(
            obj,
            "name",
            &format!("Clip {key_id}"),
            &format!("{clip_path}.name"),
            FaultCode::MalformedProjectField,
            findings,
        );
        if !obj.get("start").is_some_and(Value::is_u64) {
            obj.insert("start".to_string(), Value::from(0_u64));
        }
        sanitize_u64_range(
            obj,
            "duration",
            1,
            u64::MAX / 2,
            960,
            &format!("{clip_path}.duration"),
            FaultCode::MalformedProjectField,
            findings,
        );
        if !obj.get("notes").is_some_and(Value::is_object) {
            obj.insert("notes".to_string(), Value::Object(Map::new()));
        }
        if let Some(notes) = obj.get_mut("notes").and_then(Value::as_object_mut) {
            let mut bad_notes = Vec::new();
            for (nkey, nval) in notes.iter_mut() {
                let Ok(note_id) = nkey.parse::<u64>() else {
                    bad_notes.push(nkey.clone());
                    continue;
                };
                let Some(nobj) = nval.as_object_mut() else {
                    bad_notes.push(nkey.clone());
                    continue;
                };
                let note_path = format!("{clip_path}.notes.{nkey}");
                normalize_entity_id(nobj, note_id, &format!("{note_path}.id"), findings);
                if !nobj.get("start_offset").is_some_and(Value::is_u64) {
                    nobj.insert("start_offset".to_string(), Value::from(0_u64));
                }
                sanitize_u64_range(
                    nobj,
                    "duration",
                    1,
                    u64::MAX / 2,
                    240,
                    &format!("{note_path}.duration"),
                    FaultCode::MalformedProjectField,
                    findings,
                );
                sanitize_u64_range(
                    nobj,
                    "pitch",
                    0,
                    127,
                    60,
                    &format!("{note_path}.pitch"),
                    FaultCode::InvalidMidiPitch,
                    findings,
                );
                sanitize_u64_range(
                    nobj,
                    "velocity",
                    1,
                    127,
                    100,
                    &format!("{note_path}.velocity"),
                    FaultCode::InvalidMidiVelocity,
                    findings,
                );
            }
            for nkey in bad_notes {
                notes.remove(&nkey);
                findings.push(DiagnosticFinding {
                    level: DiagnosticLevel::L1EncodingContainer,
                    severity: DiagnosticSeverity::Warning,
                    code: FaultCode::MalformedProjectField,
                    json_path: format!("{clip_path}.notes.{nkey}"),
                    original_value: Some(nkey),
                    repaired_value: None,
                    action: RepairAction::PrunedInvalidEntry,
                    message: "pruned malformed MIDI note entry".to_string(),
                });
            }
        }
    }
    for key in bad_keys {
        clips.remove(&key);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L1EncodingContainer,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::MalformedProjectField,
            json_path: format!("{base_path}.clips.{key}"),
            original_value: Some(key),
            repaired_value: None,
            action: RepairAction::PrunedInvalidEntry,
            message: "pruned malformed MIDI clip entry".to_string(),
        });
    }
}

fn sanitize_track_audio_clips(
    track_obj: &mut Map<String, Value>,
    base_path: &str,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let Some(clips) = track_obj
        .get_mut("audio_clips")
        .and_then(Value::as_object_mut)
    else {
        if track_obj.contains_key("audio_clips") {
            track_obj.insert("audio_clips".to_string(), Value::Object(Map::new()));
        }
        return;
    };
    let mut bad_keys = Vec::new();
    for (key, val) in clips.iter_mut() {
        let Ok(key_id) = key.parse::<u64>() else {
            bad_keys.push(key.clone());
            continue;
        };
        let Some(obj) = val.as_object_mut() else {
            bad_keys.push(key.clone());
            continue;
        };
        let clip_path = format!("{base_path}.audio_clips.{key}");
        normalize_entity_id(obj, key_id, &format!("{clip_path}.id"), findings);
        if !obj.get("asset_id").is_some_and(is_u64_like) {
            bad_keys.push(key.clone());
            continue;
        }
        ensure_non_empty_string(
            obj,
            "name",
            &format!("Audio Clip {key_id}"),
            &format!("{clip_path}.name"),
            FaultCode::MalformedProjectField,
            findings,
        );
        if !obj.get("start").is_some_and(Value::is_u64) {
            obj.insert("start".to_string(), Value::from(0_u64));
        }
        sanitize_u64_range(
            obj,
            "duration",
            1,
            u64::MAX / 2,
            960,
            &format!("{clip_path}.duration"),
            FaultCode::InvalidAudioClipBounds,
            findings,
        );
        sanitize_clamped_f64(
            obj,
            "gain_db",
            MIN_TRACK_GAIN_DB,
            MAX_TRACK_GAIN_DB,
            0.0,
            &format!("{clip_path}.gain_db"),
            FaultCode::OutOfRangeGainDb,
            findings,
        );
        if obj.contains_key("source_bpm_milli") && !obj["source_bpm_milli"].is_null() {
            sanitize_bpm_milli_field(
                obj,
                "source_bpm_milli",
                &format!("{clip_path}.source_bpm_milli"),
                findings,
            );
        }
    }
    for key in bad_keys {
        clips.remove(&key);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::DanglingAudioAssetRef,
            json_path: format!("{base_path}.audio_clips.{key}"),
            original_value: Some(key),
            repaired_value: None,
            action: RepairAction::PrunedInvalidEntry,
            message: "pruned malformed audio_clip entry".to_string(),
        });
    }
}

fn sanitize_patch_graph_json(
    patch_obj: &mut Map<String, Value>,
    base_path: &str,
    findings: &mut Vec<DiagnosticFinding>,
) {
    if !patch_obj.get("nodes").is_some_and(Value::is_object) {
        patch_obj.insert("nodes".to_string(), Value::Object(Map::new()));
    }
    if !patch_obj.get("edges").is_some_and(Value::is_object) {
        patch_obj.insert("edges".to_string(), Value::Object(Map::new()));
    }

    let mut first_node_id: Option<u64> = None;
    if let Some(nodes) = patch_obj.get_mut("nodes").and_then(Value::as_object_mut) {
        let mut bad_nodes = Vec::new();
        for (key, val) in nodes.iter_mut() {
            let Ok(node_id) = key.parse::<u64>() else {
                bad_nodes.push(key.clone());
                continue;
            };
            let Some(obj) = val.as_object_mut() else {
                bad_nodes.push(key.clone());
                continue;
            };
            if first_node_id.is_none() {
                first_node_id = Some(node_id);
            }
            let node_path = format!("{base_path}.nodes.{key}");
            normalize_entity_id(obj, node_id, &format!("{node_path}.id"), findings);
            ensure_non_empty_string(
                obj,
                "kind",
                "unknown.node",
                &format!("{node_path}.kind"),
                FaultCode::UnknownNodeKind,
                findings,
            );
            ensure_bool(obj, "bypass", false);
            if !obj.get("params").is_some_and(Value::is_object) {
                obj.insert("params".to_string(), Value::Object(Map::new()));
            }
            if let Some(params) = obj.get_mut("params").and_then(Value::as_object_mut) {
                let mut bad_params = Vec::new();
                for (pkey, pval) in params.iter_mut() {
                    if pkey.trim().is_empty() {
                        bad_params.push(pkey.clone());
                        continue;
                    }
                    let Some(pobj) = pval.as_object_mut() else {
                        bad_params.push(pkey.clone());
                        continue;
                    };
                    let param_path = format!("{node_path}.params.{pkey}");
                    if pobj.get("type").and_then(Value::as_str) == Some("float") {
                        sanitize_finite_f64_only(
                            pobj,
                            "value",
                            0.0,
                            &format!("{param_path}.value"),
                            findings,
                        );
                    } else if serde_json::from_value::<crate::patch::ParamValue>(Value::Object(
                        pobj.clone(),
                    ))
                    .is_err()
                    {
                        bad_params.push(pkey.clone());
                    }
                }
                for pkey in bad_params {
                    params.remove(&pkey);
                    findings.push(DiagnosticFinding {
                        level: DiagnosticLevel::L3DomainValuesAndNodes,
                        severity: DiagnosticSeverity::Warning,
                        code: FaultCode::InvalidNodeParam,
                        json_path: format!("{node_path}.params.{pkey}"),
                        original_value: Some(pkey),
                        repaired_value: None,
                        action: RepairAction::PrunedInvalidEntry,
                        message: "pruned malformed node parameter".to_string(),
                    });
                }
            }
        }
        for key in bad_nodes {
            nodes.remove(&key);
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L2ReferentialIntegrity,
                severity: DiagnosticSeverity::Warning,
                code: FaultCode::MalformedProjectField,
                json_path: format!("{base_path}.nodes.{key}"),
                original_value: Some(key),
                repaired_value: None,
                action: RepairAction::PrunedInvalidEntry,
                message: "pruned malformed patch node entry".to_string(),
            });
        }
    }

    if let Some(edges) = patch_obj.get_mut("edges").and_then(Value::as_object_mut) {
        let mut bad_edges = Vec::new();
        for (key, val) in edges.iter_mut() {
            let Ok(edge_id) = key.parse::<u64>() else {
                bad_edges.push(key.clone());
                continue;
            };
            let Some(obj) = val.as_object_mut() else {
                bad_edges.push(key.clone());
                continue;
            };
            let edge_path = format!("{base_path}.edges.{key}");
            normalize_entity_id(obj, edge_id, &format!("{edge_path}.id"), findings);
            if serde_json::from_value::<crate::patch::PatchEdge>(Value::Object(obj.clone()))
                .is_err()
            {
                bad_edges.push(key.clone());
            }
        }
        for key in bad_edges {
            edges.remove(&key);
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L2ReferentialIntegrity,
                severity: DiagnosticSeverity::Warning,
                code: FaultCode::PatchDanglingEdge,
                json_path: format!("{base_path}.edges.{key}"),
                original_value: Some(key),
                repaired_value: None,
                action: RepairAction::PrunedInvalidEntry,
                message: "pruned malformed patch edge entry".to_string(),
            });
        }
    }

    if !patch_obj.get("output_node").is_some_and(is_u64_like) {
        let fallback_id = first_node_id.unwrap_or(1);
        patch_obj.insert("output_node".to_string(), Value::from(fallback_id));
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::PatchMissingOutputNode,
            json_path: format!("{base_path}.output_node"),
            original_value: None,
            repaired_value: Some(fallback_id.to_string()),
            action: RepairAction::ReplacedWithDefault,
            message: "repaired missing output_node reference".to_string(),
        });
    }
}

fn sanitize_automation_lanes(
    project_obj: &mut Map<String, Value>,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let Some(map) = ensure_object_map(project_obj, "automation_lanes", findings) else {
        return;
    };
    let mut bad_keys = Vec::new();
    for (key, val) in map.iter_mut() {
        let Ok(key_id) = key.parse::<u64>() else {
            bad_keys.push(key.clone());
            continue;
        };
        let Some(obj) = val.as_object_mut() else {
            bad_keys.push(key.clone());
            continue;
        };
        let lane_path = format!("$.project.automation_lanes.{key}");
        normalize_entity_id(obj, key_id, &format!("{lane_path}.id"), findings);
        if obj
            .get("target")
            .cloned()
            .and_then(|t| serde_json::from_value::<crate::automation::AutomationTarget>(t).ok())
            .is_none()
        {
            bad_keys.push(key.clone());
            continue;
        }
        ensure_bool(obj, "enabled", true);
        if let Some(points) = obj.get_mut("points").and_then(Value::as_object_mut) {
            let mut bad_points = Vec::new();
            for (pkey, pval) in points.iter_mut() {
                let Ok(point_id) = pkey.parse::<u64>() else {
                    bad_points.push(pkey.clone());
                    continue;
                };
                let Some(pobj) = pval.as_object_mut() else {
                    bad_points.push(pkey.clone());
                    continue;
                };
                let pt_path = format!("{lane_path}.points.{pkey}");
                normalize_entity_id(pobj, point_id, &format!("{pt_path}.id"), findings);
                if !pobj.get("tick").is_some_and(Value::is_u64) {
                    pobj.insert("tick".to_string(), Value::from(0_u64));
                }
                sanitize_finite_f64_only(pobj, "value", 0.0, &format!("{pt_path}.value"), findings);
                if let Some(curve_obj) = pobj.get_mut("curve").and_then(Value::as_object_mut)
                    && curve_obj.get("type").and_then(Value::as_str) == Some("exponential")
                {
                    sanitize_clamped_f64(
                        curve_obj,
                        "tension",
                        MIN_AUTOMATION_TENSION,
                        MAX_AUTOMATION_TENSION,
                        0.0,
                        &format!("{pt_path}.curve.tension"),
                        FaultCode::OutOfRangeAutomationTension,
                        findings,
                    );
                }
            }
            for pkey in bad_points {
                points.remove(&pkey);
            }
        }
    }
    for key in bad_keys {
        map.remove(&key);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::DanglingAutomationTarget,
            json_path: format!("$.project.automation_lanes.{key}"),
            original_value: Some(key),
            repaired_value: None,
            action: RepairAction::PrunedDanglingRef,
            message: "pruned malformed automation lane".to_string(),
        });
    }
}

fn sanitize_modulators(
    project_obj: &mut Map<String, Value>,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let Some(map) = ensure_object_map(project_obj, "modulators", findings) else {
        return;
    };
    let mut bad_keys = Vec::new();
    for (key, val) in map.iter_mut() {
        let Ok(key_id) = key.parse::<u64>() else {
            bad_keys.push(key.clone());
            continue;
        };
        let Some(obj) = val.as_object_mut() else {
            bad_keys.push(key.clone());
            continue;
        };
        let mod_path = format!("$.project.modulators.{key}");
        normalize_entity_id(obj, key_id, &format!("{mod_path}.id"), findings);
        ensure_non_empty_string(
            obj,
            "name",
            &format!("Modulator {key_id}"),
            &format!("{mod_path}.name"),
            FaultCode::InvalidModulatorParam,
            findings,
        );
        ensure_bool(obj, "enabled", true);
        if let Some(src) = obj.get_mut("source").and_then(Value::as_object_mut) {
            let src_type = src.get("type").and_then(Value::as_str).unwrap_or_default();
            match src_type {
                "lfo" => {
                    sanitize_clamped_f64(
                        src,
                        "rate_hz",
                        0.001,
                        1000.0,
                        1.0,
                        &format!("{mod_path}.source.rate_hz"),
                        FaultCode::InvalidModulatorParam,
                        findings,
                    );
                    if src.contains_key("phase_offset") {
                        sanitize_clamped_f64(
                            src,
                            "phase_offset",
                            0.0,
                            1.0,
                            0.0,
                            &format!("{mod_path}.source.phase_offset"),
                            FaultCode::InvalidModulatorParam,
                            findings,
                        );
                    }
                    let sync_bpm = src
                        .get("sync_bpm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    if sync_bpm || (src.contains_key("sync_beats") && !src["sync_beats"].is_null())
                    {
                        sanitize_clamped_f64(
                            src,
                            "sync_beats",
                            0.0625,
                            64.0,
                            1.0,
                            &format!("{mod_path}.source.sync_beats"),
                            FaultCode::InvalidModulatorParam,
                            findings,
                        );
                    }
                }
                "envelope_follower" => {
                    sanitize_clamped_f64(
                        src,
                        "attack_ms",
                        0.0,
                        10_000.0,
                        10.0,
                        &format!("{mod_path}.source.attack_ms"),
                        FaultCode::InvalidModulatorParam,
                        findings,
                    );
                    sanitize_clamped_f64(
                        src,
                        "release_ms",
                        0.0,
                        10_000.0,
                        100.0,
                        &format!("{mod_path}.source.release_ms"),
                        FaultCode::InvalidModulatorParam,
                        findings,
                    );
                    sanitize_clamped_f64(
                        src,
                        "gain",
                        0.0,
                        100.0,
                        1.0,
                        &format!("{mod_path}.source.gain"),
                        FaultCode::InvalidModulatorParam,
                        findings,
                    );
                }
                "adsr_mod" => {
                    sanitize_clamped_f64(
                        src,
                        "attack_ms",
                        0.0,
                        10_000.0,
                        10.0,
                        &format!("{mod_path}.source.attack_ms"),
                        FaultCode::InvalidModulatorParam,
                        findings,
                    );
                    sanitize_clamped_f64(
                        src,
                        "decay_ms",
                        0.0,
                        10_000.0,
                        100.0,
                        &format!("{mod_path}.source.decay_ms"),
                        FaultCode::InvalidModulatorParam,
                        findings,
                    );
                    sanitize_clamped_f64(
                        src,
                        "sustain",
                        0.0,
                        1.0,
                        0.7,
                        &format!("{mod_path}.source.sustain"),
                        FaultCode::InvalidModulatorParam,
                        findings,
                    );
                    sanitize_clamped_f64(
                        src,
                        "release_ms",
                        0.0,
                        10_000.0,
                        200.0,
                        &format!("{mod_path}.source.release_ms"),
                        FaultCode::InvalidModulatorParam,
                        findings,
                    );
                }
                _ => {
                    bad_keys.push(key.clone());
                }
            }
        } else {
            bad_keys.push(key.clone());
        }
    }
    for key in bad_keys {
        map.remove(&key);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L3DomainValuesAndNodes,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::InvalidModulatorParam,
            json_path: format!("$.project.modulators.{key}"),
            original_value: Some(key),
            repaired_value: None,
            action: RepairAction::PrunedInvalidEntry,
            message: "pruned malformed modulator entry".to_string(),
        });
    }
}

fn sanitize_modulation_routes(
    project_obj: &mut Map<String, Value>,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let Some(map) = ensure_object_map(project_obj, "modulation_routes", findings) else {
        return;
    };
    let mut bad_keys = Vec::new();
    for (key, val) in map.iter_mut() {
        let Ok(key_id) = key.parse::<u64>() else {
            bad_keys.push(key.clone());
            continue;
        };
        let Some(obj) = val.as_object_mut() else {
            bad_keys.push(key.clone());
            continue;
        };
        let route_path = format!("$.project.modulation_routes.{key}");
        normalize_entity_id(obj, key_id, &format!("{route_path}.id"), findings);
        if !obj.get("source_id").is_some_and(is_u64_like)
            || obj
                .get("target")
                .cloned()
                .and_then(|t| serde_json::from_value::<crate::automation::AutomationTarget>(t).ok())
                .is_none()
        {
            bad_keys.push(key.clone());
            continue;
        }
        sanitize_clamped_f64(
            obj,
            "depth",
            MIN_MODULATION_DEPTH,
            MAX_MODULATION_DEPTH,
            0.0,
            &format!("{route_path}.depth"),
            FaultCode::OutOfRangeModulationDepth,
            findings,
        );
        ensure_bool(obj, "enabled", true);
    }
    for key in bad_keys {
        map.remove(&key);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::DanglingModulationRoute,
            json_path: format!("$.project.modulation_routes.{key}"),
            original_value: Some(key),
            repaired_value: None,
            action: RepairAction::PrunedDanglingRef,
            message: "pruned malformed modulation_route entry".to_string(),
        });
    }
}

fn ensure_object_map<'a>(
    parent: &'a mut Map<String, Value>,
    key: &str,
    findings: &mut Vec<DiagnosticFinding>,
) -> Option<&'a mut Map<String, Value>> {
    if !parent.contains_key(key) {
        return None;
    }
    if !parent.get(key).is_some_and(Value::is_object) {
        let orig = parent.get(key).map(ToString::to_string);
        parent.insert(key.to_string(), Value::Object(Map::new()));
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L1EncodingContainer,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::MalformedProjectField,
            json_path: format!("$.project.{key}"),
            original_value: orig,
            repaired_value: Some("{}".to_string()),
            action: RepairAction::ReplacedWithDefault,
            message: format!("replaced non-object field '{key}' with empty map"),
        });
    }
    parent.get_mut(key).and_then(Value::as_object_mut)
}

fn ensure_non_empty_string(
    obj: &mut Map<String, Value>,
    key: &str,
    default_val: &str,
    path: &str,
    code: FaultCode,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let valid = obj
        .get(key)
        .and_then(Value::as_str)
        .is_some_and(|s| !s.trim().is_empty());
    if !valid {
        let orig = obj.get(key).map(ToString::to_string);
        obj.insert(key.to_string(), Value::from(default_val));
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L3DomainValuesAndNodes,
            severity: DiagnosticSeverity::Warning,
            code,
            json_path: path.to_string(),
            original_value: orig,
            repaired_value: Some(default_val.to_string()),
            action: RepairAction::ReplacedWithDefault,
            message: format!("replaced empty or invalid '{key}' with default"),
        });
    }
}

fn ensure_bool(obj: &mut Map<String, Value>, key: &str, default_val: bool) {
    if !obj.get(key).is_some_and(Value::is_boolean) {
        obj.insert(key.to_string(), Value::Bool(default_val));
    }
}

fn normalize_entity_id(
    obj: &mut Map<String, Value>,
    expected: u64,
    path: &str,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let current = obj.get("id").and_then(parse_u64_like);
    if current != Some(expected) {
        let orig = obj.get("id").map(ToString::to_string);
        obj.insert("id".to_string(), Value::from(expected));
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::EntityIdMismatch,
            json_path: path.to_string(),
            original_value: orig,
            repaired_value: Some(expected.to_string()),
            action: RepairAction::NormalizedEntityId,
            message: format!("normalized entity id to match map key {expected}"),
        });
    }
}

fn sanitize_bus_target(
    obj: &mut Map<String, Value>,
    key: &str,
    path: &str,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let Some(val) = obj.get(key) else {
        return;
    };
    if serde_json::from_value::<crate::model::BusTarget>(val.clone()).is_err() {
        let orig = val.to_string();
        obj.insert(key.to_string(), json!({ "type": "master" }));
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::DanglingBusTarget,
            json_path: path.to_string(),
            original_value: Some(orig),
            repaired_value: Some("master".to_string()),
            action: RepairAction::ResetToMaster,
            message: "reset malformed output_target to master".to_string(),
        });
    }
}

#[expect(clippy::too_many_arguments)]
fn sanitize_u64_range(
    obj: &mut Map<String, Value>,
    key: &str,
    min: u64,
    max: u64,
    default_val: u64,
    path: &str,
    code: FaultCode,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let raw = obj.get(key);
    let parsed = raw.and_then(|v| {
        v.as_i64().or_else(|| {
            v.as_f64()
                .filter(|f| f.is_finite())
                .map(|f| f.round() as i64)
        })
    });
    match parsed {
        Some(v) if v >= 0 && (min..=max).contains(&(v as u64)) => {
            obj.insert(key.to_string(), Value::from(v as u64));
        }
        Some(v) => {
            let clamped = if v < 0 {
                min
            } else {
                (v as u64).clamp(min, max)
            };
            obj.insert(key.to_string(), Value::from(clamped));
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L3DomainValuesAndNodes,
                severity: DiagnosticSeverity::Error,
                code,
                json_path: path.to_string(),
                original_value: Some(v.to_string()),
                repaired_value: Some(clamped.to_string()),
                action: RepairAction::Clamped,
                message: format!("clamped '{key}' to {min}..={max}"),
            });
        }
        None => {
            let orig = raw.map(ToString::to_string);
            obj.insert(key.to_string(), Value::from(default_val));
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L3DomainValuesAndNodes,
                severity: DiagnosticSeverity::Error,
                code,
                json_path: path.to_string(),
                original_value: orig,
                repaired_value: Some(default_val.to_string()),
                action: RepairAction::ReplacedWithDefault,
                message: format!("replaced invalid '{key}' with default {default_val}"),
            });
        }
    }
}

fn sanitize_finite_f64_only(
    obj: &mut Map<String, Value>,
    key: &str,
    default_val: f64,
    path: &str,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let raw = obj.get(key);
    if let Some(non_finite_label) = detect_non_finite_label(raw) {
        obj.insert(key.to_string(), Value::from(default_val));
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L3DomainValuesAndNodes,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::NonFiniteFloat,
            json_path: path.to_string(),
            original_value: Some(non_finite_label.to_string()),
            repaired_value: Some(default_val.to_string()),
            action: RepairAction::Clamped,
            message: format!("replaced non-finite float '{non_finite_label}' with {default_val}"),
        });
        return;
    }
    let valid = raw.and_then(Value::as_f64).is_some_and(f64::is_finite);
    if !valid {
        let orig = raw.map(ToString::to_string);
        obj.insert(key.to_string(), Value::from(default_val));
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L3DomainValuesAndNodes,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::NonFiniteFloat,
            json_path: path.to_string(),
            original_value: orig,
            repaired_value: Some(default_val.to_string()),
            action: RepairAction::ReplacedWithDefault,
            message: format!("replaced invalid float '{key}' with {default_val}"),
        });
    }
}

#[expect(clippy::too_many_arguments)]
fn sanitize_clamped_f64(
    obj: &mut Map<String, Value>,
    key: &str,
    min: f64,
    max: f64,
    default_val: f64,
    path: &str,
    out_of_range_code: FaultCode,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let raw = obj.get(key);
    if let Some(non_finite_label) = detect_non_finite_label(raw) {
        let replacement = match non_finite_label {
            "Infinity" | "+Infinity" => max,
            "-Infinity" => min,
            _ => default_val,
        };
        obj.insert(key.to_string(), Value::from(replacement));
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L3DomainValuesAndNodes,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::NonFiniteFloat,
            json_path: path.to_string(),
            original_value: Some(non_finite_label.to_string()),
            repaired_value: Some(replacement.to_string()),
            action: RepairAction::Clamped,
            message: format!("clamped non-finite '{non_finite_label}' to {replacement}"),
        });
        return;
    }

    match raw.and_then(Value::as_f64) {
        Some(v) if v.is_finite() && (min..=max).contains(&v) => {}
        Some(v) if v.is_finite() => {
            let clamped = v.clamp(min, max);
            obj.insert(key.to_string(), Value::from(clamped));
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L3DomainValuesAndNodes,
                severity: DiagnosticSeverity::Error,
                code: out_of_range_code,
                json_path: path.to_string(),
                original_value: Some(v.to_string()),
                repaired_value: Some(clamped.to_string()),
                action: RepairAction::Clamped,
                message: format!("clamped '{key}' to {min}..={max}"),
            });
        }
        _ => {
            let orig = raw.map(ToString::to_string);
            obj.insert(key.to_string(), Value::from(default_val));
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L3DomainValuesAndNodes,
                severity: DiagnosticSeverity::Error,
                code: out_of_range_code,
                json_path: path.to_string(),
                original_value: orig,
                repaired_value: Some(default_val.to_string()),
                action: RepairAction::ReplacedWithDefault,
                message: format!("replaced invalid '{key}' with default {default_val}"),
            });
        }
    }
}

fn detect_non_finite_label(val: Option<&Value>) -> Option<&'static str> {
    let s = val.and_then(Value::as_str)?;
    match s {
        SENTINEL_NAN | "NaN" | "nan" => Some("NaN"),
        SENTINEL_POS_INF | "Infinity" | "+Infinity" | "inf" | "+inf" => Some("Infinity"),
        SENTINEL_NEG_INF | "-Infinity" | "-inf" => Some("-Infinity"),
        _ => None,
    }
}

fn is_u64_like(val: &Value) -> bool {
    parse_u64_like(val).is_some()
}

fn parse_u64_like(val: &Value) -> Option<u64> {
    val.as_u64()
        .or_else(|| val.as_str().and_then(|s| s.parse::<u64>().ok()))
}
