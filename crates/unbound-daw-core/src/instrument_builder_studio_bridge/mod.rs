use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::id::AudioAssetId;
use crate::instrument_builder::{
    AutoSamplerScanPlan, INSTRUMENT_BUILDER_EXTENSION_KEY, INSTRUMENT_BUILDER_SCHEMA_VERSION,
    InstrumentBuilderDocument, InstrumentBuilderError, KeyswitchGroupId, KeyswitchGroupSpec,
    KeyzoneEntry, RoundRobinPolicy, ZoneId, ZoneLoopMode, ZoneLoopSpec, ZoneTriggerKind,
    load_instrument_builder, save_instrument_builder,
};
use crate::model::Project;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstrumentBuilderHealthReport {
    pub valid: bool,
    pub present_in_project: bool,
    pub extra_key: String,
    pub schema_version: u32,
    pub instrument_name_zh: String,
    pub zone_count: usize,
    pub keyswitch_group_count: usize,
    pub fnv1a_checksum: u64,
    pub content_sha256: String,
    pub error_message: Option<String>,
}

pub fn compute_instrument_builder_checksum(
    doc: &InstrumentBuilderDocument,
) -> Result<u64, InstrumentBuilderError> {
    doc.validate()?;
    let payload = serde_json::to_string(doc)
        .map_err(|err| InstrumentBuilderError::Serialization(err.to_string()))?;
    Ok(fnv1a_64(payload.as_bytes()))
}

pub fn load_project_instrument_builder(
    project: &Project,
) -> Result<Option<InstrumentBuilderDocument>, InstrumentBuilderError> {
    load_instrument_builder(project)
}

#[must_use]
pub fn load_project_instrument_builder_with_fallback(
    project: &Project,
) -> (InstrumentBuilderDocument, Option<InstrumentBuilderError>) {
    match load_project_instrument_builder(project) {
        Ok(Some(doc)) => (doc, None),
        Ok(None) => (InstrumentBuilderDocument::default(), None),
        Err(err) => (InstrumentBuilderDocument::default(), Some(err)),
    }
}

pub fn save_project_instrument_builder(
    project: &mut Project,
    doc: &InstrumentBuilderDocument,
) -> Result<u64, InstrumentBuilderError> {
    doc.validate()?;
    let checksum = compute_instrument_builder_checksum(doc)?;
    save_instrument_builder(project, doc)?;
    Ok(checksum)
}

pub fn remove_project_instrument_builder(project: &mut Project) -> bool {
    project
        .extra_fields
        .remove(INSTRUMENT_BUILDER_EXTENSION_KEY)
        .is_some()
}

pub fn store_project_instrument_builder_optional(
    project: &mut Project,
    doc: Option<&InstrumentBuilderDocument>,
) -> Result<(), InstrumentBuilderError> {
    match doc {
        Some(document) => {
            document.validate()?;
            save_instrument_builder(project, document)
        }
        None => {
            let _ = remove_project_instrument_builder(project);
            Ok(())
        }
    }
}

pub fn project_instrument_builder_checksum(
    project: &Project,
) -> Result<Option<u64>, InstrumentBuilderError> {
    match load_project_instrument_builder(project)? {
        Some(doc) => Ok(Some(compute_instrument_builder_checksum(&doc)?)),
        None => Ok(None),
    }
}

#[must_use]
pub fn instrument_builder_health_check(project: &Project) -> InstrumentBuilderHealthReport {
    let present_in_project = project
        .extra_fields
        .contains_key(INSTRUMENT_BUILDER_EXTENSION_KEY);
    match load_project_instrument_builder(project) {
        Ok(Some(doc)) => {
            let checksum = compute_instrument_builder_checksum(&doc).unwrap_or(0);
            let sha256 = doc.content_sha256().unwrap_or_default();
            InstrumentBuilderHealthReport {
                valid: checksum != 0 && !sha256.is_empty(),
                present_in_project,
                extra_key: INSTRUMENT_BUILDER_EXTENSION_KEY.to_owned(),
                schema_version: doc.schema_version,
                instrument_name_zh: doc.instrument_name_zh,
                zone_count: doc.zones.len(),
                keyswitch_group_count: doc.keyswitch_groups.len(),
                fnv1a_checksum: checksum,
                content_sha256: sha256,
                error_message: None,
            }
        }
        Ok(None) => InstrumentBuilderHealthReport {
            valid: true,
            present_in_project: false,
            extra_key: INSTRUMENT_BUILDER_EXTENSION_KEY.to_owned(),
            schema_version: INSTRUMENT_BUILDER_SCHEMA_VERSION,
            instrument_name_zh: String::from("默认采样乐器"),
            zone_count: 0,
            keyswitch_group_count: 0,
            fnv1a_checksum: 0,
            content_sha256: String::new(),
            error_message: None,
        },
        Err(err) => InstrumentBuilderHealthReport {
            valid: false,
            present_in_project,
            extra_key: INSTRUMENT_BUILDER_EXTENSION_KEY.to_owned(),
            schema_version: INSTRUMENT_BUILDER_SCHEMA_VERSION,
            instrument_name_zh: String::new(),
            zone_count: 0,
            keyswitch_group_count: 0,
            fnv1a_checksum: 0,
            content_sha256: String::new(),
            error_message: Some(err.to_string()),
        },
    }
}

#[must_use]
pub fn showcase_instrument_builder_document() -> InstrumentBuilderDocument {
    let mut keyswitch_groups = BTreeMap::new();
    keyswitch_groups.insert(
        KeyswitchGroupId(0),
        KeyswitchGroupSpec {
            id: KeyswitchGroupId(0),
            name_zh: String::from("延音主奏"),
            trigger_midi_key: 24,
            color_slot: 0,
        },
    );
    keyswitch_groups.insert(
        KeyswitchGroupId(1),
        KeyswitchGroupSpec {
            id: KeyswitchGroupId(1),
            name_zh: String::from("顿音拨奏"),
            trigger_midi_key: 25,
            color_slot: 1,
        },
    );
    keyswitch_groups.insert(
        KeyswitchGroupId(2),
        KeyswitchGroupSpec {
            id: KeyswitchGroupId(2),
            name_zh: String::from("连奏滑音"),
            trigger_midi_key: 26,
            color_slot: 2,
        },
    );

    let mut zones = BTreeMap::new();
    struct ZoneSeed {
        id: u64,
        label: &'static str,
        root: u8,
        low_k: u8,
        high_k: u8,
        low_v: u8,
        high_v: u8,
        rr_idx: u8,
        rr_tot: u8,
        tune: i16,
    }
    let specs = [
        ZoneSeed {
            id: 1,
            label: "三角钢琴 C3 轻奏",
            root: 48,
            low_k: 36,
            high_k: 53,
            low_v: 1,
            high_v: 63,
            rr_idx: 1,
            rr_tot: 1,
            tune: -2,
        },
        ZoneSeed {
            id: 2,
            label: "三角钢琴 C3 强奏",
            root: 48,
            low_k: 36,
            high_k: 53,
            low_v: 64,
            high_v: 127,
            rr_idx: 1,
            rr_tot: 2,
            tune: 1,
        },
        ZoneSeed {
            id: 3,
            label: "三角钢琴 G3 轻奏",
            root: 55,
            low_k: 54,
            high_k: 59,
            low_v: 1,
            high_v: 63,
            rr_idx: 1,
            rr_tot: 1,
            tune: 0,
        },
        ZoneSeed {
            id: 4,
            label: "三角钢琴 C4 强奏",
            root: 60,
            low_k: 60,
            high_k: 67,
            low_v: 64,
            high_v: 127,
            rr_idx: 1,
            rr_tot: 2,
            tune: 3,
        },
        ZoneSeed {
            id: 5,
            label: "三角钢琴 C5 轻奏",
            root: 72,
            low_k: 68,
            high_k: 79,
            low_v: 1,
            high_v: 63,
            rr_idx: 2,
            rr_tot: 2,
            tune: -1,
        },
        ZoneSeed {
            id: 6,
            label: "三角钢琴 C6 强奏",
            root: 84,
            low_k: 80,
            high_k: 96,
            low_v: 64,
            high_v: 127,
            rr_idx: 2,
            rr_tot: 2,
            tune: 2,
        },
    ];

    for ZoneSeed {
        id,
        label,
        root,
        low_k,
        high_k,
        low_v,
        high_v,
        rr_idx,
        rr_tot,
        tune,
    } in specs
    {
        let asset_id = AudioAssetId::new(1000 + id);
        zones.insert(
            ZoneId(id),
            KeyzoneEntry {
                id: ZoneId(id),
                label_zh: String::from(label),
                asset_id,
                sample_rel_path: format!("samples/grand_piano_{root}_v{high_v}_rr{rr_idx}.wav"),
                root_key: root,
                low_key: low_k,
                high_key: high_k,
                low_vel: low_v,
                high_vel: high_v,
                round_robin_group: 0,
                round_robin_index: rr_idx,
                round_robin_total: rr_tot,
                trigger_kind: ZoneTriggerKind::Attack,
                keyswitch_group: Some(KeyswitchGroupId(0)),
                tune_cents: tune,
                volume_db: 0.0,
                pan: 0.0,
                loop_spec: ZoneLoopSpec {
                    mode: ZoneLoopMode::LoopSustain,
                    sample_start_frame: 0,
                    sample_end_frame: 96_000,
                    loop_start_frame: 24_000,
                    loop_end_frame: 72_000,
                    crossfade_frames: 2048,
                    seam_correlation: 0.994,
                },
            },
        );
    }

    let mut macro_params = BTreeMap::new();
    macro_params.insert(String::from("attack_norm"), 0.08);
    macro_params.insert(String::from("hold_norm"), 0.12);
    macro_params.insert(String::from("decay_norm"), 0.35);
    macro_params.insert(String::from("sustain_norm"), 0.78);
    macro_params.insert(String::from("release_norm"), 0.28);
    macro_params.insert(String::from("cutoff_norm"), 0.76);
    macro_params.insert(String::from("resonance_norm"), 0.24);
    macro_params.insert(String::from("glide_norm"), 0.18);

    InstrumentBuilderDocument {
        schema_version: INSTRUMENT_BUILDER_SCHEMA_VERSION,
        instrument_name_zh: String::from("音乐厅九尺三角钢琴"),
        round_robin_policy: RoundRobinPolicy::Cycle,
        keyswitch_low_key: 24,
        keyswitch_high_key: 26,
        default_keyswitch_group: Some(KeyswitchGroupId(0)),
        keyswitch_groups,
        zones,
        scan_plan: AutoSamplerScanPlan {
            instrument_name_zh: String::from("音乐厅九尺三角钢琴"),
            low_midi_key: 36,
            high_midi_key: 84,
            pitch_step_semitones: 6,
            velocity_layers: vec![42, 84, 127],
            round_robin_takes: 2,
            capture_release_triggers: true,
            sustain_duration_ms: 2400,
            release_tail_ms: 1200,
            pre_roll_ms: 40,
            auto_trim_silence_db: -60.0,
            auto_detect_loop: true,
            auto_yin_tune: true,
        },
        macro_params,
    }
}
