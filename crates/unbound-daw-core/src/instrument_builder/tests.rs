use std::collections::BTreeMap;

use crate::id::AudioAssetId;
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::autosampler_plan::{
    AutoSamplerPhase, AutoSamplerProgressState, compile_autosampler_jobs,
};
use super::error::InstrumentBuilderError;
use super::persistence::{
    decode_instrument_builder_json, decode_instrument_builder_json_or_default,
    encode_instrument_builder_json, load_instrument_builder, save_instrument_builder,
};
use super::sfz_codec::{export_sfz_v2, parse_sfz_v2};
use super::types::{
    AutoSamplerScanPlan, INSTRUMENT_BUILDER_EXTENSION_KEY, INSTRUMENT_BUILDER_SCHEMA_VERSION,
    InstrumentBuilderDocument, KeyswitchGroupId, KeyswitchGroupSpec, KeyzoneEntry,
    MAX_AUTOSAMPLE_STEPS, MAX_KEYSWITCH_GROUPS, MAX_KEYZONES, RoundRobinPolicy, ZoneId,
    ZoneLoopMode, ZoneLoopSpec, ZoneTriggerKind,
};

fn sample_zone(id: u64, root: u8, low: u8, high: u8, lv: u8, hv: u8) -> KeyzoneEntry {
    KeyzoneEntry {
        id: ZoneId(id),
        label_zh: format!("音区_{id}"),
        asset_id: AudioAssetId::new(id.max(1)),
        sample_rel_path: format!("samples/piano note {id}.wav"),
        root_key: root,
        low_key: low,
        high_key: high,
        low_vel: lv,
        high_vel: hv,
        round_robin_group: 0,
        round_robin_index: 1,
        round_robin_total: 1,
        trigger_kind: ZoneTriggerKind::Attack,
        keyswitch_group: None,
        tune_cents: 0,
        volume_db: 0.0,
        pan: 0.0,
        loop_spec: ZoneLoopSpec::default(),
    }
}

fn sample_document() -> InstrumentBuilderDocument {
    let mut doc = InstrumentBuilderDocument {
        schema_version: INSTRUMENT_BUILDER_SCHEMA_VERSION,
        instrument_name_zh: String::from("三角钢琴精采样"),
        round_robin_policy: RoundRobinPolicy::Cycle,
        keyswitch_low_key: 12,
        keyswitch_high_key: 15,
        default_keyswitch_group: Some(KeyswitchGroupId(1)),
        keyswitch_groups: BTreeMap::new(),
        zones: BTreeMap::new(),
        scan_plan: AutoSamplerScanPlan::default(),
        macro_params: BTreeMap::new(),
    };
    doc.keyswitch_groups.insert(
        KeyswitchGroupId(1),
        KeyswitchGroupSpec {
            id: KeyswitchGroupId(1),
            name_zh: String::from("持续演奏"),
            trigger_midi_key: 12,
            color_slot: 2,
        },
    );
    doc.keyswitch_groups.insert(
        KeyswitchGroupId(2),
        KeyswitchGroupSpec {
            id: KeyswitchGroupId(2),
            name_zh: String::from("断奏演奏"),
            trigger_midi_key: 13,
            color_slot: 5,
        },
    );
    doc.macro_params.insert(String::from("brightness"), 0.72);
    doc.macro_params.insert(String::from("release_trim"), -0.15);

    let mut z1 = sample_zone(1, 36, 24, 42, 1, 64);
    z1.keyswitch_group = Some(KeyswitchGroupId(1));
    z1.round_robin_group = 1;
    z1.round_robin_index = 1;
    z1.round_robin_total = 2;
    z1.tune_cents = -5;
    z1.volume_db = -1.5;
    z1.pan = -0.25;
    z1.loop_spec = ZoneLoopSpec {
        mode: ZoneLoopMode::LoopSustain,
        sample_start_frame: 128,
        sample_end_frame: 96000,
        loop_start_frame: 12000,
        loop_end_frame: 64000,
        crossfade_frames: 512,
        seam_correlation: 0.994,
    };

    let mut z2 = sample_zone(2, 36, 24, 42, 1, 64);
    z2.keyswitch_group = Some(KeyswitchGroupId(1));
    z2.round_robin_group = 1;
    z2.round_robin_index = 2;
    z2.round_robin_total = 2;

    let mut z3 = sample_zone(3, 60, 43, 84, 65, 127);
    z3.keyswitch_group = Some(KeyswitchGroupId(2));
    z3.trigger_kind = ZoneTriggerKind::Release;
    z3.loop_spec.mode = ZoneLoopMode::OneShot;

    doc.zones.insert(z1.id, z1);
    doc.zones.insert(z2.id, z2);
    doc.zones.insert(z3.id, z3);
    doc
}

#[test]
fn validate_accepts_valid_document() {
    let doc = sample_document();
    assert_eq!(doc.validate(), Ok(()));
}

#[test]
fn validate_rejects_schema_mismatch() {
    let mut doc = sample_document();
    doc.schema_version = 99;
    assert_eq!(
        doc.validate(),
        Err(InstrumentBuilderError::SchemaVersionMismatch {
            expected: INSTRUMENT_BUILDER_SCHEMA_VERSION,
            found: 99,
        })
    );
}

#[test]
fn validate_rejects_invalid_ranges_and_non_finite() {
    let mut doc = sample_document();
    if let Some(z) = doc.zones.get_mut(&ZoneId(1)) {
        z.root_key = 128;
    }
    assert!(matches!(
        doc.validate(),
        Err(InstrumentBuilderError::InvalidRootKey(128))
    ));

    let mut doc = sample_document();
    if let Some(z) = doc.zones.get_mut(&ZoneId(1)) {
        z.low_key = 70;
        z.high_key = 60;
    }
    assert!(matches!(
        doc.validate(),
        Err(InstrumentBuilderError::InvalidKeyRange { low: 70, high: 60 })
    ));

    let mut doc = sample_document();
    if let Some(z) = doc.zones.get_mut(&ZoneId(1)) {
        z.low_vel = 90;
        z.high_vel = 40;
    }
    assert!(matches!(
        doc.validate(),
        Err(InstrumentBuilderError::InvalidVelocityRange { low: 90, high: 40 })
    ));

    let mut doc = sample_document();
    if let Some(z) = doc.zones.get_mut(&ZoneId(1)) {
        z.round_robin_index = 3;
        z.round_robin_total = 2;
    }
    assert!(matches!(
        doc.validate(),
        Err(InstrumentBuilderError::InvalidRoundRobin { index: 3, total: 2 })
    ));

    let mut doc = sample_document();
    if let Some(z) = doc.zones.get_mut(&ZoneId(1)) {
        z.volume_db = f32::NAN;
    }
    assert!(matches!(
        doc.validate(),
        Err(InstrumentBuilderError::NonFiniteFloat { .. })
    ));

    let mut doc = sample_document();
    if let Some(z) = doc.zones.get_mut(&ZoneId(1)) {
        z.loop_spec.loop_start_frame = 5000;
        z.loop_spec.loop_end_frame = 4000;
    }
    assert!(matches!(
        doc.validate(),
        Err(InstrumentBuilderError::InvalidLoopSpec { .. })
    ));

    let mut doc = sample_document();
    if let Some(z) = doc.zones.get_mut(&ZoneId(1)) {
        z.keyswitch_group = Some(KeyswitchGroupId(99));
    }
    assert!(matches!(
        doc.validate(),
        Err(InstrumentBuilderError::UnknownKeyswitchGroup(99))
    ));
}

#[test]
fn validate_rejects_excessive_zones_and_keyswitch_groups() {
    let mut doc = InstrumentBuilderDocument::default();
    for i in 0..=MAX_KEYZONES as u64 {
        doc.zones
            .insert(ZoneId(i + 1), sample_zone(i + 1, 60, 0, 127, 0, 127));
    }
    assert!(matches!(
        doc.validate(),
        Err(InstrumentBuilderError::TooManyKeyzones { .. })
    ));

    let mut doc = InstrumentBuilderDocument::default();
    for i in 0..=MAX_KEYSWITCH_GROUPS as u8 {
        doc.keyswitch_groups.insert(
            KeyswitchGroupId(i),
            KeyswitchGroupSpec {
                id: KeyswitchGroupId(i),
                name_zh: format!("组{i}"),
                trigger_midi_key: i,
                color_slot: i % 8,
            },
        );
    }
    assert!(matches!(
        doc.validate(),
        Err(InstrumentBuilderError::TooManyKeyswitchGroups { .. })
    ));
}

#[test]
fn set_zone_bounds_updates_or_rejects() {
    let mut doc = sample_document();
    assert_eq!(doc.set_zone_bounds(ZoneId(1), 30, 50, 10, 80), Ok(()));
    if let Some(z) = doc.zones.get(&ZoneId(1)) {
        assert_eq!(
            (z.low_key, z.high_key, z.low_vel, z.high_vel),
            (30, 50, 10, 80)
        );
    }
    assert_eq!(
        doc.set_zone_bounds(ZoneId(999), 30, 50, 10, 80),
        Err(InstrumentBuilderError::ZoneNotFound(999))
    );
    assert!(matches!(
        doc.set_zone_bounds(ZoneId(1), 80, 30, 10, 80),
        Err(InstrumentBuilderError::InvalidKeyRange { .. })
    ));
}

#[test]
fn auto_fill_key_ranges_creates_seamless_partition() {
    let mut doc = InstrumentBuilderDocument::default();
    doc.zones
        .insert(ZoneId(1), sample_zone(1, 36, 36, 36, 1, 127));
    doc.zones
        .insert(ZoneId(2), sample_zone(2, 48, 48, 48, 1, 127));
    doc.zones
        .insert(ZoneId(3), sample_zone(3, 60, 60, 60, 1, 127));
    let changed = doc.auto_fill_key_ranges(None);
    assert_eq!(changed, 3);
    assert_eq!(
        (
            doc.zones[&ZoneId(1)].low_key,
            doc.zones[&ZoneId(1)].high_key
        ),
        (0, 42)
    );
    assert_eq!(
        (
            doc.zones[&ZoneId(2)].low_key,
            doc.zones[&ZoneId(2)].high_key
        ),
        (43, 54)
    );
    assert_eq!(
        (
            doc.zones[&ZoneId(3)].low_key,
            doc.zones[&ZoneId(3)].high_key
        ),
        (55, 127)
    );
    assert!(doc.detect_overlaps().is_empty());
}

#[test]
fn batch_adjust_tuning_clamps_bounds() {
    let mut doc = sample_document();
    let adjusted = doc.batch_adjust_tuning(&[ZoneId(1), ZoneId(2), ZoneId(999)], 1500);
    assert_eq!(adjusted, 2);
    assert_eq!(doc.zones[&ZoneId(1)].tune_cents, 1200);
    assert_eq!(doc.zones[&ZoneId(2)].tune_cents, 1200);
    let adjusted = doc.batch_adjust_tuning(&[ZoneId(1)], -3000);
    assert_eq!(adjusted, 1);
    assert_eq!(doc.zones[&ZoneId(1)].tune_cents, -1200);
}

#[test]
fn detect_overlaps_distinguishes_layers_and_rr() {
    let mut doc = InstrumentBuilderDocument::default();
    doc.zones
        .insert(ZoneId(1), sample_zone(1, 60, 40, 70, 1, 100));
    doc.zones
        .insert(ZoneId(2), sample_zone(2, 62, 60, 80, 50, 127));
    let mut z3 = sample_zone(3, 60, 40, 70, 1, 100);
    z3.round_robin_index = 2;
    z3.round_robin_total = 2;
    doc.zones.insert(ZoneId(3), z3);
    if let Some(z1) = doc.zones.get_mut(&ZoneId(1)) {
        z1.round_robin_total = 2;
    }

    let overlaps = doc.detect_overlaps();
    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].low_key, 60);
    assert_eq!(overlaps[0].high_key, 70);
    assert_eq!(overlaps[0].low_vel, 50);
    assert_eq!(overlaps[0].high_vel, 100);
}

#[test]
fn match_zones_respects_keyswitch_rr_and_trigger() {
    let doc = sample_document();
    let m0 = doc.match_zones(
        36,
        40,
        ZoneTriggerKind::Attack,
        Some(KeyswitchGroupId(1)),
        0,
    );
    let m1 = doc.match_zones(
        36,
        40,
        ZoneTriggerKind::Attack,
        Some(KeyswitchGroupId(1)),
        1,
    );
    assert_eq!(m0, vec![ZoneId(1)]);
    assert_eq!(m1, vec![ZoneId(2)]);

    let wrong_ks = doc.match_zones(
        36,
        40,
        ZoneTriggerKind::Attack,
        Some(KeyswitchGroupId(2)),
        0,
    );
    assert!(wrong_ks.is_empty());

    let rel = doc.match_zones(
        60,
        100,
        ZoneTriggerKind::Release,
        Some(KeyswitchGroupId(2)),
        0,
    );
    assert_eq!(rel, vec![ZoneId(3)]);
}

#[test]
fn match_zones_supports_ping_pong_and_deterministic_random() {
    let mut doc = sample_document();
    doc.round_robin_policy = RoundRobinPolicy::PingPong;
    let p0 = doc.match_zones(
        36,
        40,
        ZoneTriggerKind::Attack,
        Some(KeyswitchGroupId(1)),
        0,
    );
    let p1 = doc.match_zones(
        36,
        40,
        ZoneTriggerKind::Attack,
        Some(KeyswitchGroupId(1)),
        1,
    );
    let p2 = doc.match_zones(
        36,
        40,
        ZoneTriggerKind::Attack,
        Some(KeyswitchGroupId(1)),
        2,
    );
    assert_eq!(
        (p0, p1, p2),
        (vec![ZoneId(1)], vec![ZoneId(2)], vec![ZoneId(1)])
    );

    doc.round_robin_policy = RoundRobinPolicy::DeterministicRandom;
    let r1 = doc.match_zones(
        36,
        40,
        ZoneTriggerKind::Attack,
        Some(KeyswitchGroupId(1)),
        42,
    );
    let r2 = doc.match_zones(
        36,
        40,
        ZoneTriggerKind::Attack,
        Some(KeyswitchGroupId(1)),
        42,
    );
    assert_eq!(r1, r2);
    assert_eq!(r1.len(), 1);
}

#[test]
fn sorted_zone_ids_is_deterministic() {
    let doc = sample_document();
    let s1 = doc.sorted_zone_ids();
    let s2 = doc.sorted_zone_ids();
    assert_eq!(s1, s2);
    assert_eq!(s1, vec![ZoneId(1), ZoneId(2), ZoneId(3)]);
}

#[test]
fn compile_autosampler_jobs_c2_to_c6_covers_full_range() {
    let plan = AutoSamplerScanPlan {
        instrument_name_zh: String::from("电钢琴"),
        low_midi_key: 36,
        high_midi_key: 84,
        pitch_step_semitones: 3,
        velocity_layers: vec![32, 64, 96, 127],
        round_robin_takes: 2,
        capture_release_triggers: true,
        sustain_duration_ms: 1500,
        release_tail_ms: 800,
        pre_roll_ms: 40,
        auto_trim_silence_db: -60.0,
        auto_detect_loop: true,
        auto_yin_tune: true,
    };
    let jobs = compile_autosampler_jobs(&plan);
    assert!(jobs.is_ok());
    let Ok(jobs) = jobs else { return };
    assert_eq!(jobs.len(), 17 * 4 * 2 * 2);
    assert_eq!(jobs[0].low_key, 36);
    assert_eq!(jobs[jobs.len() - 1].high_key, 84);
    assert!(!jobs[0].is_release_take);
    assert!(jobs[1].is_release_take);
}

#[test]
fn compile_autosampler_jobs_rejects_invalid_configs() {
    let zero_step = AutoSamplerScanPlan {
        pitch_step_semitones: 0,
        ..AutoSamplerScanPlan::default()
    };
    assert!(matches!(
        compile_autosampler_jobs(&zero_step),
        Err(InstrumentBuilderError::InvalidScanPlan(_))
    ));

    let bad_range = AutoSamplerScanPlan {
        low_midi_key: 80,
        high_midi_key: 40,
        ..AutoSamplerScanPlan::default()
    };
    assert!(matches!(
        compile_autosampler_jobs(&bad_range),
        Err(InstrumentBuilderError::InvalidKeyRange { .. })
    ));

    let empty_vels = AutoSamplerScanPlan {
        velocity_layers: Vec::new(),
        ..AutoSamplerScanPlan::default()
    };
    assert!(matches!(
        compile_autosampler_jobs(&empty_vels),
        Err(InstrumentBuilderError::InvalidScanPlan(_))
    ));

    let too_many = AutoSamplerScanPlan {
        low_midi_key: 0,
        high_midi_key: 127,
        pitch_step_semitones: 1,
        velocity_layers: vec![32, 64, 96, 127],
        round_robin_takes: 2,
        capture_release_triggers: false,
        auto_trim_silence_db: -55.0,
        ..AutoSamplerScanPlan::default()
    };
    let err = compile_autosampler_jobs(&too_many);
    assert!(matches!(
        err,
        Err(InstrumentBuilderError::TooManyAutosampleSteps {
            max: MAX_AUTOSAMPLE_STEPS,
            ..
        })
    ));
}

#[test]
fn autosampler_progress_state_machine_transitions() {
    let mut state = AutoSamplerProgressState::default();
    assert_eq!(state.phase, AutoSamplerPhase::Idle);
    assert_eq!(state.fraction(), 0.0);

    assert!(state.advance().is_err());
    assert_eq!(state.start(2), Ok(()));
    assert_eq!(state.phase, AutoSamplerPhase::Capturing);
    assert_eq!(state.current_job_index, Some(0));

    assert_eq!(state.advance(), Ok(()));
    assert_eq!(state.completed_jobs, 1);
    assert_eq!(state.current_job_index, Some(1));
    assert!((state.fraction() - 0.5).abs() < 1e-6);

    assert_eq!(state.advance(), Ok(()));
    assert_eq!(state.phase, AutoSamplerPhase::Trimming);
    assert_eq!(state.current_job_index, None);

    assert_eq!(state.complete(), Ok(()));
    assert_eq!(state.phase, AutoSamplerPhase::Completed);
    assert_eq!(state.fraction(), 1.0);

    state.cancel(Some(String::from("user aborted")));
    assert_eq!(state.phase, AutoSamplerPhase::Cancelled);
    state.reset();
    assert_eq!(state.phase, AutoSamplerPhase::Idle);
}

#[test]
fn sfz_v2_roundtrip_preserves_all_fields() {
    let doc = sample_document();
    let exported = export_sfz_v2(&doc);
    assert!(exported.is_ok());
    let Ok(sfz) = exported else { return };
    let parsed = parse_sfz_v2(&sfz);
    assert!(parsed.is_ok());
    let Ok(parsed) = parsed else { return };

    assert_eq!(parsed.instrument_name_zh, doc.instrument_name_zh);
    assert_eq!(parsed.round_robin_policy, doc.round_robin_policy);
    assert_eq!(parsed.keyswitch_low_key, doc.keyswitch_low_key);
    assert_eq!(parsed.keyswitch_high_key, doc.keyswitch_high_key);
    assert_eq!(parsed.default_keyswitch_group, doc.default_keyswitch_group);
    assert_eq!(parsed.keyswitch_groups, doc.keyswitch_groups);
    assert_eq!(parsed.zones, doc.zones);
    assert_eq!(parsed.macro_params, doc.macro_params);
}

#[test]
fn sfz_v2_export_is_byte_deterministic() {
    let doc = sample_document();
    let a = export_sfz_v2(&doc);
    let b = export_sfz_v2(&doc);
    assert!(a.is_ok() && b.is_ok());
    assert_eq!(a, b);
}

#[test]
fn sfz_v2_parses_standard_inherited_opcodes() {
    let raw = "\
<global>
lovel=1 hivel=127
<group>
lokey=48 hikey=60 pitch_keycenter=54 seq_length=2 seq_position=1 loop_mode=loop_continuous loop_start=100 loop_end=2000
<region>
tune=12
volume=-3.0
pan=-50
sample=piano/c3 mf.wav
";
    let parsed = parse_sfz_v2(raw);
    assert!(parsed.is_ok());
    let Ok(doc) = parsed else { return };
    assert_eq!(doc.zones.len(), 1);
    let z = &doc.zones[&ZoneId(1)];
    assert_eq!((z.low_key, z.high_key, z.root_key), (48, 60, 54));
    assert_eq!((z.low_vel, z.high_vel), (1, 127));
    assert_eq!((z.round_robin_total, z.round_robin_index), (2, 1));
    assert_eq!(z.tune_cents, 12);
    assert_eq!(z.loop_spec.mode, ZoneLoopMode::LoopContinuous);
    assert_eq!(
        (z.loop_spec.loop_start_frame, z.loop_spec.loop_end_frame),
        (100, 2000)
    );
    assert_eq!(z.sample_rel_path, "piano/c3 mf.wav");
}

#[test]
fn sfz_v2_rejects_corrupted_input() {
    assert!(parse_sfz_v2("<unknown_header>\nfoo=1\n").is_err());
    assert!(parse_sfz_v2("<region>\nlokey=abc\n").is_err());
    assert!(parse_sfz_v2("<control>\nub_instrument_name_hex=zz\n").is_err());
}

#[test]
fn json_persistence_and_safe_fallback() {
    let doc = sample_document();
    let json = encode_instrument_builder_json(&doc);
    assert!(json.is_ok());
    let Ok(json) = json else { return };
    let decoded = decode_instrument_builder_json(&json);
    assert_eq!(decoded, Ok(doc.clone()));

    let fallback = decode_instrument_builder_json_or_default("{corrupted");
    assert_eq!(fallback, InstrumentBuilderDocument::default());
}

#[test]
fn project_extra_fields_roundtrip_and_corrupted_payload() {
    let Ok(name) = NonEmptyString::new("test-project") else {
        return;
    };
    let Ok(bpm) = BpmMilli::new(120_000) else {
        return;
    };
    let Ok(sig) = TimeSignature::new(4, BeatUnit::Quarter) else {
        return;
    };
    let mut project = Project::new(name, Timebase::new(bpm, sig));
    assert_eq!(load_instrument_builder(&project), Ok(None));

    let doc = sample_document();
    assert_eq!(save_instrument_builder(&mut project, &doc), Ok(()));
    assert_eq!(load_instrument_builder(&project), Ok(Some(doc)));

    project.extra_fields.insert(
        String::from(INSTRUMENT_BUILDER_EXTENSION_KEY),
        serde_json::json!({ "broken": true }),
    );
    assert!(matches!(
        load_instrument_builder(&project),
        Err(InstrumentBuilderError::CorruptedPayload(_))
    ));
}

#[test]
fn content_sha256_is_stable_and_sensitive() {
    let doc = sample_document();
    let h1 = doc.content_sha256();
    let h2 = doc.content_sha256();
    assert!(h1.is_ok());
    assert_eq!(h1, h2);

    let mut modified = doc;
    modified.instrument_name_zh = String::from("已修改名称");
    let h3 = modified.content_sha256();
    assert!(h3.is_ok());
    assert_ne!(h1, h3);
}

#[test]
fn large_scale_keyzone_mapping_stays_valid() {
    let mut doc = InstrumentBuilderDocument::default();
    for i in 0..MAX_KEYZONES as u64 {
        let root = (i % 128) as u8;
        let vel_band = (i / 128) as u8;
        let low_vel = vel_band * 32;
        let high_vel = (low_vel + 31).min(127);
        doc.zones.insert(
            ZoneId(i + 1),
            sample_zone(i + 1, root, root, root, low_vel, high_vel),
        );
    }
    assert_eq!(doc.validate(), Ok(()));
    let _ = doc.auto_fill_key_ranges(None);
    assert_eq!(doc.validate(), Ok(()));
    let ordered = doc.sorted_zone_ids();
    assert_eq!(ordered.len(), MAX_KEYZONES);
    let hits = doc.match_zones(60, 50, ZoneTriggerKind::Attack, None, 0);
    assert!(!hits.is_empty());
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("instrument_builder");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
        }
    }
}
