use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::id::TrackId;
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, SampleFrame, TimeSignature, Timebase};

use super::{
    BreathSibilanceMask, DEFAULT_MAJOR_SCALE_MASK_12, HarmonyVoiceRole, HarmonyVoiceSlotConfig,
    MAX_FORMANT_SHIFT_CENTS, MAX_PAN_Q12, MAX_PITCH_DRIFT_CENTS, MAX_Q12, MAX_ROOT_PC,
    MAX_VIBRATO_DEPTH_PCT, MIN_FORMANT_SHIFT_CENTS, MIN_INTERVAL_SEMITONES, MIN_PAN_Q12,
    MIN_PITCH_DRIFT_CENTS, MultitrackAlignConfig, ScaleCorrectionMacro, TimeAlignWarpPoint,
    VOCAL_HARMONY_VOICE_COUNT, VOCAL_PITCH_HARMONY_SCHEMA_KEY, VOCAL_PITCH_HARMONY_SCHEMA_VERSION,
    VocalPitchBlob, VocalPitchBlobModelError, VocalPitchHarmonyDocument, load_from_project,
};

fn test_project() -> Result<Project, Box<dyn std::error::Error>> {
    let name = NonEmptyString::new("VocalPitchBlobTest")?;
    let bpm = BpmMilli::new(120_000)?;
    let sig = TimeSignature::new(4, BeatUnit::Quarter)?;
    Ok(Project::new(name, Timebase::new(bpm, sig)))
}

fn sample_full_document() -> VocalPitchHarmonyDocument {
    let lead = TrackId::new(10);
    let dub = TrackId::new(20);
    let mut blobs_by_track = BTreeMap::new();
    blobs_by_track.insert(
        lead,
        vec![
            VocalPitchBlob {
                blob_id: 101,
                track_id: lead,
                start_frame: SampleFrame::new(4800),
                end_frame: SampleFrame::new(24000),
                detected_midi_cents: 6012,
                target_midi_cents: 6000,
                pitch_drift_cents: -18,
                vibrato_depth_pct: 85,
                vibrato_rate_mhz: 5600,
                formant_shift_cents: 45,
                gain_db_q8: 256,
                breath_sibilance_split: BreathSibilanceMask {
                    leading_unvoiced_frames: 640,
                    trailing_breath_frames: 960,
                    passthrough_weight_u8: 240,
                },
                locked: false,
            },
            VocalPitchBlob {
                blob_id: 102,
                track_id: lead,
                start_frame: SampleFrame::new(26000),
                end_frame: SampleFrame::new(48000),
                detected_midi_cents: 6425,
                target_midi_cents: 6400,
                pitch_drift_cents: 22,
                vibrato_depth_pct: 110,
                vibrato_rate_mhz: 6100,
                formant_shift_cents: -30,
                gain_db_q8: -128,
                breath_sibilance_split: BreathSibilanceMask {
                    leading_unvoiced_frames: 512,
                    trailing_breath_frames: 1024,
                    passthrough_weight_u8: 210,
                },
                locked: true,
            },
        ],
    );
    blobs_by_track.insert(
        dub,
        vec![VocalPitchBlob {
            blob_id: 201,
            track_id: dub,
            start_frame: SampleFrame::new(5000),
            end_frame: SampleFrame::new(24200),
            detected_midi_cents: 6008,
            target_midi_cents: 6000,
            pitch_drift_cents: 10,
            vibrato_depth_pct: 70,
            vibrato_rate_mhz: 5400,
            formant_shift_cents: 0,
            gain_db_q8: -512,
            breath_sibilance_split: BreathSibilanceMask {
                leading_unvoiced_frames: 300,
                trailing_breath_frames: 400,
                passthrough_weight_u8: 200,
            },
            locked: false,
        }],
    );

    let mut follow_track_ids = BTreeSet::new();
    follow_track_ids.insert(dub);

    let mut warp_anchors_by_track = BTreeMap::new();
    warp_anchors_by_track.insert(
        dub,
        vec![
            TimeAlignWarpPoint {
                source_frame: SampleFrame::new(5000),
                target_frame: SampleFrame::new(4800),
                pitch_offset_cents: -8,
            },
            TimeAlignWarpPoint {
                source_frame: SampleFrame::new(24200),
                target_frame: SampleFrame::new(24000),
                pitch_offset_cents: 4,
            },
        ],
    );

    let mut doc = VocalPitchHarmonyDocument {
        schema_version: VOCAL_PITCH_HARMONY_SCHEMA_VERSION,
        macro_ctrl: ScaleCorrectionMacro {
            root_pc: 2,
            scale_mask_12: DEFAULT_MAJOR_SCALE_MASK_12,
            correction_strength_q12: 3400,
            retune_speed_ms: 18,
            vibrato_preserve_q12: 3000,
            natural_drift_q12: 1800,
            sibilance_sensitivity_q12: 2800,
        },
        voices: [
            HarmonyVoiceSlotConfig {
                enabled: true,
                role: HarmonyVoiceRole::High,
                interval_semitones: 4,
                scale_degree_offset: 2,
                formant_shift_cents: 120,
                gain_db_q8: -1024,
                pan_q12: -1800,
                micro_delay_ms_q4: 80,
                mute: false,
                solo: false,
            },
            HarmonyVoiceSlotConfig {
                enabled: true,
                role: HarmonyVoiceRole::Mid,
                interval_semitones: 7,
                scale_degree_offset: 4,
                formant_shift_cents: 40,
                gain_db_q8: -1280,
                pan_q12: 1800,
                micro_delay_ms_q4: 112,
                mute: false,
                solo: false,
            },
            HarmonyVoiceSlotConfig {
                enabled: false,
                role: HarmonyVoiceRole::Tenor,
                interval_semitones: -5,
                scale_degree_offset: -3,
                formant_shift_cents: -80,
                gain_db_q8: -1536,
                pan_q12: -2400,
                micro_delay_ms_q4: 144,
                mute: false,
                solo: false,
            },
            HarmonyVoiceSlotConfig {
                enabled: true,
                role: HarmonyVoiceRole::Low,
                interval_semitones: -12,
                scale_degree_offset: -7,
                formant_shift_cents: -160,
                gain_db_q8: -1792,
                pan_q12: 2400,
                micro_delay_ms_q4: 176,
                mute: true,
                solo: false,
            },
        ],
        blobs_by_track,
        align_cfg: MultitrackAlignConfig {
            guide_track_id: Some(lead),
            follow_track_ids,
            time_tightness_q12: 3600,
            pitch_tightness_q12: 2400,
            max_warp_ms: 250,
            warp_anchors_by_track,
        },
    };
    doc.clamp_valid();
    doc
}

#[test]
fn roundtrip_json_and_fingerprint_determinism() -> Result<(), Box<dyn std::error::Error>> {
    let doc = sample_full_document();
    doc.validate()?;

    let mut project = test_project()?;
    let sibling_key = "vocal_harmony_studio_v1".to_string();
    let sibling_value = serde_json::json!({
        "schema_version": 1,
        "preserved": true
    });
    project
        .extra_fields
        .insert(sibling_key.clone(), sibling_value.clone());

    assert!(load_from_project(&project)?.is_none());

    doc.save_to_project(&mut project)?;
    assert_eq!(project.extra_fields.get(&sibling_key), Some(&sibling_value));
    assert!(
        project
            .extra_fields
            .contains_key(VOCAL_PITCH_HARMONY_SCHEMA_KEY)
    );

    let loaded = load_from_project(&project)?
        .ok_or_else(|| std::io::Error::other("missing saved vocal pitch harmony document"))?;
    assert_eq!(doc, loaded);

    let json_text = doc.encode_json()?;
    let decoded = VocalPitchHarmonyDocument::decode_json(&json_text)?;
    assert_eq!(doc, decoded);

    let expected_fp = doc.canonical_fingerprint();
    for _ in 0..100 {
        assert_eq!(doc.canonical_fingerprint(), expected_fp);
        assert_eq!(loaded.canonical_fingerprint(), expected_fp);
    }

    Ok(())
}

#[test]
fn corrupt_json_and_unsupported_version_return_typed_err() -> Result<(), Box<dyn std::error::Error>>
{
    let corrupt_err = VocalPitchHarmonyDocument::decode_json("{not valid json");
    assert!(matches!(
        corrupt_err,
        Err(VocalPitchBlobModelError::InvalidJson { .. })
    ));

    let missing_fields_err = VocalPitchHarmonyDocument::decode_json(r#"{"schema_version":1}"#);
    assert!(matches!(
        missing_fields_err,
        Err(VocalPitchBlobModelError::InvalidJson { .. })
    ));

    let unsupported_raw = r#"{"schema_version":99}"#;
    let version_err = VocalPitchHarmonyDocument::decode_json(unsupported_raw);
    assert_eq!(
        version_err,
        Err(VocalPitchBlobModelError::UnsupportedVersion {
            found: 99,
            expected: VOCAL_PITCH_HARMONY_SCHEMA_VERSION,
        })
    );

    let mut project = test_project()?;
    let mut bad_doc = sample_full_document();
    bad_doc.schema_version = 99;
    let raw_val = serde_json::to_value(&bad_doc)?;
    project
        .extra_fields
        .insert(VOCAL_PITCH_HARMONY_SCHEMA_KEY.to_string(), raw_val);

    let project_err = load_from_project(&project);
    assert_eq!(
        project_err,
        Err(VocalPitchBlobModelError::UnsupportedVersion {
            found: 99,
            expected: VOCAL_PITCH_HARMONY_SCHEMA_VERSION,
        })
    );

    project.extra_fields.insert(
        VOCAL_PITCH_HARMONY_SCHEMA_KEY.to_string(),
        serde_json::json!("corrupt_string_payload"),
    );
    let project_corrupt_err = load_from_project(&project);
    assert!(matches!(
        project_corrupt_err,
        Err(VocalPitchBlobModelError::InvalidJson { .. })
    ));

    Ok(())
}

#[test]
fn clamp_valid_enforces_all_bounds() -> Result<(), Box<dyn std::error::Error>> {
    let track = TrackId::new(7);
    let mut blobs_by_track = BTreeMap::new();
    blobs_by_track.insert(
        track,
        vec![
            VocalPitchBlob {
                blob_id: 1,
                track_id: track,
                start_frame: SampleFrame::new(5000),
                end_frame: SampleFrame::new(2000),
                detected_midi_cents: -500,
                target_midi_cents: 99_999,
                pitch_drift_cents: 999,
                vibrato_depth_pct: 999,
                vibrato_rate_mhz: 60_000,
                formant_shift_cents: 5000,
                gain_db_q8: 30_000,
                breath_sibilance_split: BreathSibilanceMask {
                    leading_unvoiced_frames: 9000,
                    trailing_breath_frames: 9000,
                    passthrough_weight_u8: 255,
                },
                locked: false,
            },
            VocalPitchBlob {
                blob_id: 2,
                track_id: track,
                start_frame: SampleFrame::new(10_000),
                end_frame: SampleFrame::new(11_000),
                detected_midi_cents: 6000,
                target_midi_cents: 6000,
                pitch_drift_cents: -999,
                vibrato_depth_pct: 150,
                vibrato_rate_mhz: 5000,
                formant_shift_cents: -5000,
                gain_db_q8: -30_000,
                breath_sibilance_split: BreathSibilanceMask {
                    leading_unvoiced_frames: 800,
                    trailing_breath_frames: 700,
                    passthrough_weight_u8: 128,
                },
                locked: true,
            },
        ],
    );

    let mut warp_anchors_by_track = BTreeMap::new();
    warp_anchors_by_track.insert(
        track,
        vec![
            TimeAlignWarpPoint {
                source_frame: SampleFrame::new(3000),
                target_frame: SampleFrame::new(3100),
                pitch_offset_cents: 9999,
            },
            TimeAlignWarpPoint {
                source_frame: SampleFrame::new(1000),
                target_frame: SampleFrame::new(1200),
                pitch_offset_cents: -9999,
            },
            TimeAlignWarpPoint {
                source_frame: SampleFrame::new(1000),
                target_frame: SampleFrame::new(1200),
                pitch_offset_cents: 50,
            },
        ],
    );

    let mut doc = VocalPitchHarmonyDocument {
        schema_version: VOCAL_PITCH_HARMONY_SCHEMA_VERSION,
        macro_ctrl: ScaleCorrectionMacro {
            root_pc: 42,
            scale_mask_12: 0,
            correction_strength_q12: 9999,
            retune_speed_ms: 9999,
            vibrato_preserve_q12: 9999,
            natural_drift_q12: 9999,
            sibilance_sensitivity_q12: 9999,
        },
        voices: [
            HarmonyVoiceSlotConfig {
                enabled: true,
                role: HarmonyVoiceRole::High,
                interval_semitones: -99,
                scale_degree_offset: 99,
                formant_shift_cents: 5000,
                gain_db_q8: 30_000,
                pan_q12: 9999,
                micro_delay_ms_q4: 9999,
                mute: false,
                solo: false,
            },
            HarmonyVoiceSlotConfig {
                enabled: true,
                role: HarmonyVoiceRole::Low,
                interval_semitones: 99,
                scale_degree_offset: -99,
                formant_shift_cents: -5000,
                gain_db_q8: -30_000,
                pan_q12: -9999,
                micro_delay_ms_q4: 0,
                mute: false,
                solo: false,
            },
            HarmonyVoiceSlotConfig::default(),
            HarmonyVoiceSlotConfig::default(),
        ],
        blobs_by_track,
        align_cfg: MultitrackAlignConfig {
            guide_track_id: None,
            follow_track_ids: BTreeSet::new(),
            time_tightness_q12: 9999,
            pitch_tightness_q12: 9999,
            max_warp_ms: 9999,
            warp_anchors_by_track,
        },
    };

    doc.clamp_valid();
    doc.validate()?;

    assert_eq!(doc.macro_ctrl.root_pc, MAX_ROOT_PC);
    assert_eq!(doc.macro_ctrl.scale_mask_12, DEFAULT_MAJOR_SCALE_MASK_12);
    assert_eq!(doc.macro_ctrl.correction_strength_q12, MAX_Q12);
    assert_eq!(doc.macro_ctrl.vibrato_preserve_q12, MAX_Q12);
    assert_eq!(doc.macro_ctrl.natural_drift_q12, MAX_Q12);
    assert_eq!(doc.macro_ctrl.sibilance_sensitivity_q12, MAX_Q12);

    assert_eq!(doc.voices[0].interval_semitones, MIN_INTERVAL_SEMITONES);
    assert_eq!(doc.voices[0].formant_shift_cents, MAX_FORMANT_SHIFT_CENTS);
    assert_eq!(doc.voices[0].pan_q12, MAX_PAN_Q12);
    assert_eq!(doc.voices[1].formant_shift_cents, MIN_FORMANT_SHIFT_CENTS);
    assert_eq!(doc.voices[1].pan_q12, MIN_PAN_Q12);

    let blobs = doc
        .blobs_by_track
        .get(&track)
        .ok_or_else(|| std::io::Error::other("missing track blobs"))?;
    assert_eq!(blobs[0].start_frame, SampleFrame::new(5000));
    assert_eq!(blobs[0].end_frame, SampleFrame::new(5000));
    assert_eq!(blobs[0].pitch_drift_cents, MAX_PITCH_DRIFT_CENTS);
    assert_eq!(blobs[0].vibrato_depth_pct, MAX_VIBRATO_DEPTH_PCT);
    assert_eq!(blobs[0].formant_shift_cents, MAX_FORMANT_SHIFT_CENTS);
    assert_eq!(blobs[0].breath_sibilance_split.leading_unvoiced_frames, 0);
    assert_eq!(blobs[0].breath_sibilance_split.trailing_breath_frames, 0);

    assert_eq!(blobs[1].pitch_drift_cents, MIN_PITCH_DRIFT_CENTS);
    assert_eq!(blobs[1].formant_shift_cents, MIN_FORMANT_SHIFT_CENTS);
    assert_eq!(blobs[1].breath_sibilance_split.leading_unvoiced_frames, 800);
    assert_eq!(blobs[1].breath_sibilance_split.trailing_breath_frames, 200);

    assert_eq!(doc.align_cfg.time_tightness_q12, MAX_Q12);
    assert_eq!(doc.align_cfg.pitch_tightness_q12, MAX_Q12);
    let anchors = doc
        .align_cfg
        .warp_anchors_by_track
        .get(&track)
        .ok_or_else(|| std::io::Error::other("missing anchors"))?;
    assert_eq!(anchors.len(), 2);
    assert_eq!(anchors[0].source_frame, SampleFrame::new(1000));
    assert_eq!(anchors[1].source_frame, SampleFrame::new(3000));

    Ok(())
}

#[test]
fn harmony_voice_solo_mute_matrix() {
    let mut doc = VocalPitchHarmonyDocument::default();
    for voice in &mut doc.voices {
        voice.enabled = true;
        voice.mute = false;
        voice.solo = false;
    }

    assert!(!doc.effective_voice_audible(VOCAL_HARMONY_VOICE_COUNT));
    for idx in 0..VOCAL_HARMONY_VOICE_COUNT {
        assert!(doc.effective_voice_audible(idx));
    }

    doc.voices[1].mute = true;
    assert!(doc.effective_voice_audible(0));
    assert!(!doc.effective_voice_audible(1));
    assert!(doc.effective_voice_audible(2));
    assert!(doc.effective_voice_audible(3));

    doc.voices[1].mute = false;
    doc.voices[0].solo = true;
    assert!(doc.effective_voice_audible(0));
    assert!(!doc.effective_voice_audible(1));
    assert!(!doc.effective_voice_audible(2));
    assert!(!doc.effective_voice_audible(3));

    doc.voices[2].solo = true;
    assert!(doc.effective_voice_audible(0));
    assert!(!doc.effective_voice_audible(1));
    assert!(doc.effective_voice_audible(2));
    assert!(!doc.effective_voice_audible(3));

    doc.voices[0].mute = true;
    assert!(!doc.effective_voice_audible(0));
    assert!(!doc.effective_voice_audible(1));
    assert!(doc.effective_voice_audible(2));
    assert!(!doc.effective_voice_audible(3));

    doc.voices[2].solo = false;
    assert!(!doc.effective_voice_audible(0));
    assert!(!doc.effective_voice_audible(1));
    assert!(!doc.effective_voice_audible(2));
    assert!(!doc.effective_voice_audible(3));

    doc.voices[0].enabled = false;
    doc.voices[0].mute = false;
    doc.voices[0].solo = true;
    assert!(!doc.effective_voice_audible(0));
    assert!(doc.effective_voice_audible(1));
    assert!(doc.effective_voice_audible(2));
    assert!(doc.effective_voice_audible(3));
}

#[test]
fn multitrack_warp_anchor_monotonicity_validation() -> Result<(), Box<dyn std::error::Error>> {
    let track = TrackId::new(33);
    let mut doc = VocalPitchHarmonyDocument::default();
    doc.align_cfg.warp_anchors_by_track.insert(
        track,
        vec![
            TimeAlignWarpPoint {
                source_frame: SampleFrame::new(100),
                target_frame: SampleFrame::new(120),
                pitch_offset_cents: 0,
            },
            TimeAlignWarpPoint {
                source_frame: SampleFrame::new(500),
                target_frame: SampleFrame::new(520),
                pitch_offset_cents: 5,
            },
            TimeAlignWarpPoint {
                source_frame: SampleFrame::new(1000),
                target_frame: SampleFrame::new(980),
                pitch_offset_cents: -5,
            },
        ],
    );
    doc.validate()?;

    doc.align_cfg.warp_anchors_by_track.insert(
        track,
        vec![
            TimeAlignWarpPoint {
                source_frame: SampleFrame::new(500),
                target_frame: SampleFrame::new(500),
                pitch_offset_cents: 0,
            },
            TimeAlignWarpPoint {
                source_frame: SampleFrame::new(500),
                target_frame: SampleFrame::new(700),
                pitch_offset_cents: 0,
            },
        ],
    );
    assert_eq!(
        doc.validate(),
        Err(VocalPitchBlobModelError::NonMonotonicWarpAnchors {
            track_id: track,
            anchor_index: 1,
        })
    );

    doc.align_cfg.warp_anchors_by_track.insert(
        track,
        vec![
            TimeAlignWarpPoint {
                source_frame: SampleFrame::new(100),
                target_frame: SampleFrame::new(500),
                pitch_offset_cents: 0,
            },
            TimeAlignWarpPoint {
                source_frame: SampleFrame::new(300),
                target_frame: SampleFrame::new(400),
                pitch_offset_cents: 0,
            },
        ],
    );
    assert_eq!(
        doc.validate(),
        Err(VocalPitchBlobModelError::NonMonotonicWarpAnchors {
            track_id: track,
            anchor_index: 1,
        })
    );

    doc.align_cfg.warp_anchors_by_track.insert(
        track,
        vec![
            TimeAlignWarpPoint {
                source_frame: SampleFrame::new(300),
                target_frame: SampleFrame::new(300),
                pitch_offset_cents: 0,
            },
            TimeAlignWarpPoint {
                source_frame: SampleFrame::new(100),
                target_frame: SampleFrame::new(400),
                pitch_offset_cents: 0,
            },
        ],
    );
    assert_eq!(
        doc.validate(),
        Err(VocalPitchBlobModelError::NonMonotonicWarpAnchors {
            track_id: track,
            anchor_index: 1,
        })
    );

    Ok(())
}

#[test]
fn duplicate_blob_id_and_invalid_scale_mask_rejected() {
    let mut doc = sample_full_document();
    doc.macro_ctrl.scale_mask_12 = 0;
    assert_eq!(
        doc.validate(),
        Err(VocalPitchBlobModelError::InvalidScaleMask { mask: 0 })
    );

    doc.macro_ctrl.scale_mask_12 = 0x1FFF;
    assert_eq!(
        doc.validate(),
        Err(VocalPitchBlobModelError::InvalidScaleMask { mask: 0x1FFF })
    );

    doc.macro_ctrl.scale_mask_12 = DEFAULT_MAJOR_SCALE_MASK_12;
    let track = TrackId::new(10);
    if let Some(blobs) = doc.blobs_by_track.get_mut(&track)
        && blobs.len() >= 2
    {
        blobs[1].blob_id = blobs[0].blob_id;
    }
    assert_eq!(
        doc.validate(),
        Err(VocalPitchBlobModelError::DuplicateBlobId { blob_id: 101 })
    );
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/vocal_pitch_blob_model");
    let slash_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let pat_u = concat!("un", "safe");
    let pat_e = concat!("ex", "tern");
    let pat_hm = concat!("Hash", "Map");
    let pat_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let call_pn = concat!("pa", "nic!(");
    let call_td = concat!("to", "do!(");
    let call_ui = concat!("unimple", "mented!(");

    let mut checked_files = 0usize;
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_string();
        let content = fs::read_to_string(&path)?;
        assert!(
            !content.contains(slash_comment),
            "{file_name} contains line comment"
        );
        assert!(
            !content.contains(block_comment),
            "{file_name} contains block comment"
        );
        assert!(
            !content.contains(pat_u),
            "{file_name} violates memory-safety policy"
        );
        assert!(
            !content.contains(pat_e),
            "{file_name} violates pure-rust policy"
        );
        assert!(
            !content.contains(pat_hm),
            "{file_name} violates determinism map policy"
        );
        assert!(
            !content.contains(pat_hs),
            "{file_name} violates determinism set policy"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(call_uw),
                "{file_name} violates production error handling policy (u)"
            );
            assert!(
                !content.contains(call_ex),
                "{file_name} violates production error handling policy (e)"
            );
            assert!(
                !content.contains(call_pn),
                "{file_name} violates production error handling policy (p)"
            );
            assert!(
                !content.contains(call_td),
                "{file_name} violates production error handling policy (t)"
            );
            assert!(
                !content.contains(call_ui),
                "{file_name} violates production error handling policy (ui)"
            );
        }
    }
    assert!(checked_files >= 7);
    Ok(())
}
