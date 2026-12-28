use std::collections::BTreeMap;
use std::fs;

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
use unbound_daw_core::id::TrackId;
use unbound_daw_core::midi_record::MidiPortDescriptor;
use unbound_daw_core::patch::{FiniteF64, NonEmptyString, StaticNodeRegistry};
use unbound_daw_core::persistence::save_atomic;
use unbound_daw_core::timebase::Tick;

use super::{sample_project_with_assets, unique_temp_dir};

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
