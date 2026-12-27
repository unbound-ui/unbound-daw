use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use unbound_daw_core::acoustic::{
    AcousticGatePolicy, AcousticGateProfile, AcousticGateVerdict, AcousticReport, BandEnergies,
    DetailedAcousticReport, ExportAcousticSummary, GateVerdictStatus, SILENCE_DBFS,
    SpectralBandProfile,
};
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::audio_record::{
    AudioCaptureTake, AudioInputDeviceInfo, AudioRecordError, AudioRecordState,
    DEFAULT_AUDIO_CAPTURE_CHANNELS, DEFAULT_AUDIO_CAPTURE_SAMPLE_RATE_HZ,
    MAX_AUDIO_CAPTURE_CHANNELS, MidiHotplugEvent,
};
use unbound_daw_core::bundle::{
    BUNDLE_ASSETS_DIR, BUNDLE_FORMAT_VERSION_V1, BUNDLE_MANIFEST_FILE, BUNDLE_PROJECT_FILE,
    BundleError, ProjectBundleManifest, load_project_bundle, load_project_bundle_lenient,
    save_project_bundle, sha256_hex,
};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, TrackId};
use unbound_daw_core::midi_record::MidiPortDescriptor;
use unbound_daw_core::model::{GainDb, ModelError, Project};
use unbound_daw_core::patch::{FiniteF64, NonEmptyString, StaticNodeRegistry};
use unbound_daw_core::persistence::{decode_json, encode_json, save_atomic};
use unbound_daw_core::tempo_map::{
    AudioStretchMode, DEFAULT_AUDIO_STRETCH_RATIO_MILLI, MAX_AUDIO_STRETCH_RATIO,
    MAX_AUDIO_STRETCH_RATIO_MILLI, MIN_AUDIO_STRETCH_RATIO, MIN_AUDIO_STRETCH_RATIO_MILLI,
    StretchRatioMilli, TempoCurve, TempoMap, TempoMapError, TempoPoint, TimeSignaturePoint,
};
use unbound_daw_core::timebase::{
    BarBeatTick, BeatUnit, BpmMilli, PPQ, RoundingMode, SampleFrame, SampleRate, Tick,
    TickDuration, TimeSignature, Timebase,
};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

fn unique_temp_dir(label: &str) -> PathBuf {
    let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("unbound_daw_e6_w0_{label}_{pid}_{seq}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_project_with_assets() -> (Project, AudioAssetId, AudioAssetId) {
    let mut project = Project::new(
        NonEmptyString::new("Epoch 6 Bundle Project").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let id_a = project.id_allocator.allocate_audio_asset().unwrap();
    let id_b = project.id_allocator.allocate_audio_asset().unwrap();
    project.audio_assets.insert(
        id_a,
        AudioAssetRef {
            id: id_a,
            name: NonEmptyString::new("kick_a.wav").unwrap(),
            relative_path: "/abs/host/path/kick_a.wav".to_owned(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 1_024,
            content_fnv1a_64: 1,
            extra_fields: BTreeMap::new(),
        },
    );
    project.audio_assets.insert(
        id_b,
        AudioAssetRef {
            id: id_b,
            name: NonEmptyString::new("kick_dup.wav").unwrap(),
            relative_path: "C:\\host\\kick_dup.wav".to_owned(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 1_024,
            content_fnv1a_64: 1,
            extra_fields: BTreeMap::new(),
        },
    );
    (project, id_a, id_b)
}

fn sample_detailed_report(
    lufs: f64,
    lufs_gated: bool,
    true_peak_dbtp: f64,
) -> DetailedAcousticReport {
    DetailedAcousticReport {
        core: AcousticReport {
            frame_count: 48_000,
            peak_abs: 0.5,
            peak_dbfs: -6.02,
            rms_abs: 0.14,
            rms_dbfs: -17.08,
            dc_offset_l: 0.0,
            dc_offset_r: 0.0,
            clip_sample_count: 0,
            nan_inf_count: 0,
            band_energies: BandEnergies {
                low_dbfs: -18.0,
                mid_dbfs: -16.0,
                high_dbfs: -20.0,
            },
            approx_lufs: -15.5,
            max_step_delta: 0.1,
        },
        sample_rate_hz: 48_000,
        integrated_lufs: lufs,
        lufs_gated,
        true_peak_abs: 0.52,
        true_peak_dbtp,
        clip_ratio: 0.0,
        spectral_bands: SpectralBandProfile::silence(),
        acoustic_features: None,
    }
}

#[test]
fn bundle_sha256_vectors_save_dedup_and_load_modes() {
    assert_eq!(BUNDLE_FORMAT_VERSION_V1, 1);
    assert_eq!(BUNDLE_MANIFEST_FILE, "manifest.json");
    assert_eq!(BUNDLE_PROJECT_FILE, "project.json");
    assert_eq!(BUNDLE_ASSETS_DIR, "assets");

    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );

    let registry = StaticNodeRegistry::new();
    let root = unique_temp_dir("bundle");
    let bundle_dir = root.join("demo.udaw");
    let (project, id_a, id_b) = sample_project_with_assets();

    let missing_err = save_project_bundle(&bundle_dir, &project, &BTreeMap::new()).unwrap_err();
    assert!(matches!(missing_err, BundleError::MissingInputAsset(id) if id == id_a));

    let payload = b"RIFF_FAKE_WAV_BYTES_FOR_DEDUP_TEST".to_vec();
    let mut assets = BTreeMap::new();
    assets.insert(id_a, payload.clone());
    assets.insert(id_b, payload.clone());

    let manifest = save_project_bundle(&bundle_dir, &project, &assets).unwrap();
    assert_eq!(manifest.bundle_version, BUNDLE_FORMAT_VERSION_V1);
    assert_eq!(manifest.project_file, BUNDLE_PROJECT_FILE);
    assert_eq!(manifest.assets.len(), 2);
    let expected_hash = sha256_hex(&payload);
    let expected_rel = format!("assets/{expected_hash}.wav");
    assert_eq!(manifest.assets[&id_a].bundle_rel_path, expected_rel);
    assert_eq!(manifest.assets[&id_b].bundle_rel_path, expected_rel);

    let asset_files: Vec<_> = fs::read_dir(bundle_dir.join(BUNDLE_ASSETS_DIR))
        .unwrap()
        .collect();
    assert_eq!(asset_files.len(), 1);

    let loaded = load_project_bundle(&bundle_dir, &registry).unwrap();
    assert!(loaded.missing_assets.is_empty());
    assert_eq!(loaded.assets[&id_a], payload);
    assert_eq!(loaded.assets[&id_b], payload);
    assert_eq!(
        loaded.outcome.project.audio_assets[&id_a].relative_path,
        expected_rel
    );
    assert_eq!(
        loaded.outcome.project.audio_assets[&id_b].relative_path,
        expected_rel
    );

    let legacy_path = root.join("legacy.udaw");
    save_atomic(&legacy_path, &project).unwrap();
    let legacy_loaded = load_project_bundle(&legacy_path, &registry).unwrap();
    assert!(legacy_loaded.manifest.is_none());
    assert!(legacy_loaded.assets.is_empty());
    assert!(legacy_loaded.missing_assets.is_empty());

    let asset_file_path = bundle_dir.join(&expected_rel);
    fs::write(&asset_file_path, b"corrupted").unwrap();
    assert!(matches!(
        load_project_bundle(&bundle_dir, &registry),
        Err(BundleError::AssetChecksumMismatch { .. })
    ));
    assert!(matches!(
        load_project_bundle_lenient(&bundle_dir, &registry),
        Err(BundleError::AssetChecksumMismatch { .. })
    ));

    fs::remove_file(&asset_file_path).unwrap();
    assert!(matches!(
        load_project_bundle(&bundle_dir, &registry),
        Err(BundleError::MissingAsset { .. })
    ));
    let lenient = load_project_bundle_lenient(&bundle_dir, &registry).unwrap();
    assert_eq!(lenient.missing_assets.len(), 2);
    assert!(lenient.assets.is_empty());

    let mut bad_manifest = ProjectBundleManifest::v1(manifest.assets.clone());
    bad_manifest.assets.get_mut(&id_a).unwrap().bundle_rel_path = "assets/../escape.wav".to_owned();
    fs::write(
        bundle_dir.join(BUNDLE_MANIFEST_FILE),
        serde_json::to_string_pretty(&bad_manifest).unwrap(),
    )
    .unwrap();
    assert!(matches!(
        load_project_bundle(&bundle_dir, &registry),
        Err(BundleError::InvalidRelativePath { .. })
    ));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn audio_record_state_machine_validation_and_hotplug_roundtrip() {
    assert_eq!(DEFAULT_AUDIO_CAPTURE_SAMPLE_RATE_HZ, 48_000);
    assert_eq!(DEFAULT_AUDIO_CAPTURE_CHANNELS, 2);
    assert_eq!(MAX_AUDIO_CAPTURE_CHANNELS, 8);

    let device = AudioInputDeviceInfo {
        device_id: NonEmptyString::new("virtual:audio-in-0").unwrap(),
        name: NonEmptyString::new("Virtual Audio Loopback 1").unwrap(),
        channels: 2,
        default_sample_rate_hz: 48_000,
        is_default: true,
        is_virtual: true,
    };
    assert!(device.validate().is_ok());

    let mut bad_rate = device.clone();
    bad_rate.default_sample_rate_hz = 1_000;
    assert_eq!(
        bad_rate.validate().unwrap_err(),
        AudioRecordError::InvalidSampleRate(1_000)
    );

    let mut bad_ch = device.clone();
    bad_ch.channels = 9;
    assert_eq!(
        bad_ch.validate().unwrap_err(),
        AudioRecordError::InvalidChannelCount(9)
    );

    let track_id = TrackId::new(1);
    let other_track = TrackId::new(2);
    let idle = AudioRecordState::Idle;
    let armed = AudioRecordState::Armed {
        track_id,
        device_id: device.device_id.clone(),
        monitor_input: true,
    };
    let recording = AudioRecordState::Recording {
        track_id,
        device_id: device.device_id.clone(),
        start_tick: Tick::new(960),
        captured_frames: 4_096,
        dropped_frames: 0,
        peak_l: FiniteF64::new(0.4).unwrap(),
        peak_r: FiniteF64::new(0.35).unwrap(),
    };
    let recording_other = AudioRecordState::Recording {
        track_id: other_track,
        device_id: device.device_id.clone(),
        start_tick: Tick::new(960),
        captured_frames: 128,
        dropped_frames: 0,
        peak_l: FiniteF64::new(0.1).unwrap(),
        peak_r: FiniteF64::new(0.1).unwrap(),
    };
    let finalizing = AudioRecordState::Finalizing {
        track_id,
        captured_frames: 4_096,
    };
    let failed = AudioRecordState::Failed {
        reason: "device disconnected".to_owned(),
    };

    assert_eq!(idle.state_name(), "idle");
    assert!(armed.is_armed());
    assert!(!armed.is_recording());
    assert_eq!(armed.active_track_id(), Some(track_id));
    assert!(recording.is_recording());
    assert_eq!(idle.active_track_id(), None);
    assert_eq!(failed.active_track_id(), None);

    assert!(idle.validate_transition(&armed).is_ok());
    assert!(idle.validate_transition(&recording).is_err());
    assert!(armed.validate_transition(&recording).is_ok());
    assert!(armed.validate_transition(&recording_other).is_err());
    assert!(recording.validate_transition(&finalizing).is_ok());
    assert!(finalizing.validate_transition(&idle).is_ok());
    assert!(failed.validate_transition(&idle).is_ok());
    assert!(failed.validate_transition(&recording).is_err());

    let encoded_state = serde_json::to_string(&recording).unwrap();
    let decoded_state: AudioRecordState = serde_json::from_str(&encoded_state).unwrap();
    assert_eq!(decoded_state, recording);

    let take = AudioCaptureTake {
        track_id,
        start_tick: Tick::new(0),
        sample_rate_hz: 48_000,
        channels: 2,
        frame_count: 48_000,
        dropped_frames: 0,
        peak_linear: FiniteF64::new(0.5).unwrap(),
        asset_name: NonEmptyString::new("take_1.wav").unwrap(),
        suggested_clip_name: NonEmptyString::new("Audio Take 1").unwrap(),
    };
    assert!(take.validate().is_ok());
    let mut empty_take = take.clone();
    empty_take.frame_count = 0;
    assert_eq!(
        empty_take.validate().unwrap_err(),
        AudioRecordError::EmptyCapture
    );

    let hotplug = MidiHotplugEvent::Disconnected {
        port: MidiPortDescriptor {
            port_id: NonEmptyString::new("hw:midi:0").unwrap(),
            name: NonEmptyString::new("USB MIDI 1").unwrap(),
            is_virtual: false,
            connected: false,
        },
        was_active: true,
    };
    let hp_json = serde_json::to_string(&hotplug).unwrap();
    let hp_decoded: MidiHotplugEvent = serde_json::from_str(&hp_json).unwrap();
    assert_eq!(hp_decoded, hotplug);
}

#[test]
fn tempo_map_validation_bar_beat_and_tick_seconds_sample_conversions() {
    assert_eq!(MIN_AUDIO_STRETCH_RATIO, 0.5);
    assert_eq!(MAX_AUDIO_STRETCH_RATIO, 2.0);
    assert_eq!(DEFAULT_AUDIO_STRETCH_RATIO_MILLI, 1_000);
    assert_eq!(MIN_AUDIO_STRETCH_RATIO_MILLI, 500);
    assert_eq!(MAX_AUDIO_STRETCH_RATIO_MILLI, 2_000);

    assert_eq!(StretchRatioMilli::default(), StretchRatioMilli::UNITY);
    assert_eq!(StretchRatioMilli::UNITY.get(), 1_000);
    assert!((StretchRatioMilli::new(1_250).unwrap().as_ratio_f64() - 1.25).abs() < 1e-12);
    assert_eq!(
        StretchRatioMilli::new(499).unwrap_err(),
        TempoMapError::InvalidStretchRatioMilli(499)
    );
    assert_eq!(
        StretchRatioMilli::new(2_001).unwrap_err(),
        TempoMapError::InvalidStretchRatioMilli(2_001)
    );
    assert!(serde_json::from_str::<StretchRatioMilli>("499").is_err());

    let tb = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let constant_map = TempoMap::constant(tb);
    assert!(constant_map.is_constant());
    let sr = SampleRate::new(48_000).unwrap();
    for tick_val in [0_u64, 480, 960, 3_840, 15_360] {
        let tick = Tick::new(tick_val);
        assert_eq!(
            constant_map
                .tick_to_sample(tick, sr, RoundingMode::Nearest)
                .unwrap(),
            tb.tick_to_sample(tick, sr, RoundingMode::Nearest).unwrap()
        );
    }

    let ts_4_4 = TimeSignature::new(4, BeatUnit::Quarter).unwrap();
    let ts_3_4 = TimeSignature::new(3, BeatUnit::Quarter).unwrap();
    let ts_6_8 = TimeSignature::new(6, BeatUnit::Eighth).unwrap();
    let ts_5_4 = TimeSignature::new(5, BeatUnit::Quarter).unwrap();

    let unaligned = TempoMap::new(
        vec![TempoPoint {
            tick: Tick::ZERO,
            bpm_milli: BpmMilli::new(120_000).unwrap(),
            curve: TempoCurve::Step,
        }],
        vec![
            TimeSignaturePoint {
                tick: Tick::ZERO,
                time_signature: ts_4_4,
            },
            TimeSignaturePoint {
                tick: Tick::new(PPQ),
                time_signature: ts_3_4,
            },
        ],
    );
    assert_eq!(
        unaligned.unwrap_err(),
        TempoMapError::UnalignedTimeSignatureChange(Tick::new(PPQ))
    );

    let bar2_tick = ts_4_4.ticks_per_bar();
    let bar3_tick = bar2_tick + ts_3_4.ticks_per_bar();
    let bar4_tick = bar3_tick + ts_6_8.ticks_per_bar();
    let multi_map = TempoMap::new(
        vec![
            TempoPoint {
                tick: Tick::ZERO,
                bpm_milli: BpmMilli::new(120_000).unwrap(),
                curve: TempoCurve::Linear,
            },
            TempoPoint {
                tick: Tick::new(bar2_tick),
                bpm_milli: BpmMilli::new(180_000).unwrap(),
                curve: TempoCurve::Step,
            },
            TempoPoint {
                tick: Tick::new(bar3_tick),
                bpm_milli: BpmMilli::new(90_000).unwrap(),
                curve: TempoCurve::Step,
            },
        ],
        vec![
            TimeSignaturePoint {
                tick: Tick::ZERO,
                time_signature: ts_4_4,
            },
            TimeSignaturePoint {
                tick: Tick::new(bar2_tick),
                time_signature: ts_3_4,
            },
            TimeSignaturePoint {
                tick: Tick::new(bar3_tick),
                time_signature: ts_6_8,
            },
            TimeSignaturePoint {
                tick: Tick::new(bar4_tick),
                time_signature: ts_5_4,
            },
        ],
    )
    .unwrap();
    assert!(!multi_map.is_constant());
    assert!((multi_map.bpm_at(Tick::new(bar2_tick / 2)) - 150.0).abs() < 1e-9);
    assert!((multi_map.bpm_at(Tick::new(bar2_tick)) - 180.0).abs() < 1e-9);
    assert_eq!(multi_map.time_signature_at(Tick::new(bar3_tick)), ts_6_8);

    for tick_val in [
        0,
        PPQ,
        bar2_tick,
        bar2_tick + PPQ * 2,
        bar3_tick,
        bar3_tick + 480 * 5,
        bar4_tick,
        bar4_tick + PPQ * 4 + 123,
    ] {
        let tick = Tick::new(tick_val);
        let bbt = multi_map.tick_to_bar_beat_tick(tick);
        let roundtrip = multi_map.bar_beat_tick_to_tick(bbt).unwrap();
        assert_eq!(roundtrip, tick);
    }
    assert_eq!(
        multi_map.tick_to_bar_beat_tick(Tick::new(bar4_tick)),
        BarBeatTick {
            bar: 4,
            beat: 1,
            tick: 0
        }
    );

    let mut prev_secs = -1.0_f64;
    let mut prev_frame = SampleFrame::ZERO;
    for step in 0..=20 {
        let tick = Tick::new(step * 720);
        let secs = multi_map.tick_to_seconds(tick);
        assert!(secs > prev_secs);
        prev_secs = secs;

        let back_tick = multi_map
            .seconds_to_tick(secs, RoundingMode::Nearest)
            .unwrap();
        assert!(back_tick.get().abs_diff(tick.get()) <= 1);

        let frame = multi_map
            .tick_to_sample(tick, sr, RoundingMode::Nearest)
            .unwrap();
        if step > 0 {
            assert!(frame > prev_frame);
        }
        prev_frame = frame;

        let frame_back_tick = multi_map
            .sample_to_tick(frame, sr, RoundingMode::Nearest)
            .unwrap();
        assert!(frame_back_tick.get().abs_diff(tick.get()) <= 1);
    }
}

#[test]
fn export_acoustic_summary_and_schema_v1_compat() {
    let report = sample_detailed_report(-14.23, true, -1.04);
    let policy = AcousticGatePolicy::clean_mix();
    let verdict = policy.evaluate(&report);
    let summary = ExportAcousticSummary::from_detailed_report(&report, &verdict);
    let summary_from_policy =
        ExportAcousticSummary::from_detailed_report_with_policy(&report, &policy);
    assert_eq!(summary, summary_from_policy);
    assert_eq!(summary.sample_rate_hz, 48_000);
    assert_eq!(summary.frame_count, 48_000);
    assert_eq!(summary.gate_status, GateVerdictStatus::Pass);
    assert_eq!(summary.format_compact_loudness(), "-14.2 LUFS · -1.0 dBTP");

    let silent_report = sample_detailed_report(SILENCE_DBFS, false, -144.0);
    let silent_verdict = AcousticGateVerdict {
        status: GateVerdictStatus::Fail,
        profile: AcousticGateProfile::CleanMix,
        findings: Vec::new(),
    };
    let silent_summary =
        ExportAcousticSummary::from_detailed_report(&silent_report, &silent_verdict);
    assert_eq!(
        silent_summary.format_compact_loudness(),
        "-∞ LUFS · -144.0 dBTP"
    );

    let json = serde_json::to_string(&summary).unwrap();
    let decoded: ExportAcousticSummary = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, summary);

    let registry = StaticNodeRegistry::new();
    let mut project = Project::new(
        NonEmptyString::new("Compat Check").unwrap(),
        Timebase::new(
            BpmMilli::new(125_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    assert!(project.tempo_map.is_none());
    assert_eq!(
        project.effective_tempo_map(),
        TempoMap::constant(project.timebase)
    );

    let encoded = encode_json(&project).unwrap();
    let mut val: serde_json::Value = serde_json::from_str(&encoded).unwrap();
    val["project"].as_object_mut().unwrap().remove("tempo_map");
    let decoded_proj = decode_json(&serde_json::to_string(&val).unwrap(), &registry).unwrap();
    assert!(decoded_proj.project.tempo_map.is_none());

    project.tempo_map = Some(TempoMap {
        tempo_points: Vec::new(),
        time_signature_points: Vec::new(),
    });
    assert!(matches!(
        project.validate(&registry),
        Err(ModelError::TempoMap(
            TempoMapError::MissingInitialTempoPoint
        ))
    ));

    let legacy_clip_json = serde_json::json!({
        "id": 11,
        "asset_id": 10,
        "name": "Legacy Clip",
        "start": 0,
        "duration": 1920,
        "source_offset_frames": 0,
        "gain_db": 0.0,
        "fade_in_ticks": 0,
        "fade_out_ticks": 0,
        "fade_curve": "linear",
        "muted": false
    });
    let clip: AudioClip = serde_json::from_value(legacy_clip_json).unwrap();
    assert_eq!(clip.stretch_mode, AudioStretchMode::Off);
    assert_eq!(clip.stretch_ratio_milli, StretchRatioMilli::UNITY);
    assert_eq!(clip.source_bpm_milli, None);

    let explicit_clip = AudioClip {
        id: AudioClipId::new(12),
        asset_id: AudioAssetId::new(10),
        name: NonEmptyString::new("Stretched").unwrap(),
        start: Tick::ZERO,
        duration: TickDuration::new(960).unwrap(),
        source_offset_frames: 0,
        gain_db: GainDb::new(0.0).unwrap(),
        fade_in_ticks: 0,
        fade_out_ticks: 0,
        fade_curve: AudioFadeCurve::EqualPower,
        muted: false,
        stretch_mode: AudioStretchMode::Wsola,
        stretch_ratio_milli: StretchRatioMilli::new(1_200).unwrap(),
        source_bpm_milli: Some(BpmMilli::new(120_000).unwrap()),
        extra_fields: BTreeMap::new(),
    };
    let clip_json = serde_json::to_string(&explicit_clip).unwrap();
    let clip_rt: AudioClip = serde_json::from_str(&clip_json).unwrap();
    assert_eq!(clip_rt, explicit_clip);
}
