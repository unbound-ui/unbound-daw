use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use unbound_daw_core::audio_clip::AudioAssetRef;
use unbound_daw_core::bundle::{
    BUNDLE_ASSETS_DIR, BUNDLE_FORMAT_VERSION_V1, BUNDLE_MANIFEST_FILE, BUNDLE_PROJECT_FILE,
    BundleError, ProjectBundleManifest, load_project_bundle, load_project_bundle_lenient,
    save_project_bundle, sha256_hex,
};
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::diff::{
    build_diff_overlay_snapshot, compute_detailed_project_diff, compute_project_diff,
};
use unbound_daw_core::id::{
    AudioAssetId, BusId, ClipId, PatchNodeId, PreviewSessionId, TrackId, TransactionId,
};
use unbound_daw_core::model::{BusKind, BusTarget, GainDb, Pan, Project};
use unbound_daw_core::patch::{
    NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, PortDirection, PortKind, PortName,
    PortSpec, StaticNodeRegistry,
};
use unbound_daw_core::persistence::{save_atomic, sync_file_write_handle, write_bytes_atomic};
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};

static BUNDLE_TEST_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let seq = BUNDLE_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("unbound_daw_e6_w1a_{label}_{pid}_{seq}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn project_with_three_assets() -> (Project, AudioAssetId, AudioAssetId, AudioAssetId) {
    let mut project = Project::new(
        NonEmptyString::new("E6 Bundle Test").unwrap(),
        Timebase::new(
            BpmMilli::new(124_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let id1 = project.id_allocator.allocate_audio_asset().unwrap();
    let id2 = project.id_allocator.allocate_audio_asset().unwrap();
    let id3 = project.id_allocator.allocate_audio_asset().unwrap();
    for (id, name, path) in [
        (id1, "kick.wav", "/tmp/host/kick.wav"),
        (id2, "kick_clone.wav", "D:\\secret\\kick_clone.wav"),
        (id3, "snare.wav", "/Users/alice/snare.wav"),
    ] {
        project.audio_assets.insert(
            id,
            AudioAssetRef {
                id,
                name: NonEmptyString::new(name).unwrap(),
                relative_path: path.to_owned(),
                sample_rate_hz: 48_000,
                channels: 2,
                frame_count: 512,
                content_fnv1a_64: 0,
                extra_fields: BTreeMap::new(),
            },
        );
    }
    (project, id1, id2, id3)
}

#[test]
fn udaw_bundle_dedup_resave_self_heal_and_no_temp_artifacts() {
    let registry = StaticNodeRegistry::new();
    let root = temp_dir("dedup_heal");
    let bundle_dir = root.join("session.udaw");
    let (project, id1, id2, id3) = project_with_three_assets();

    let kick_bytes = b"RIFF_KICK_SAMPLE_DATA_0123456789".to_vec();
    let snare_bytes = b"RIFF_SNARE_SAMPLE_DATA_ABCDEFGHIJ".to_vec();
    let mut assets = BTreeMap::new();
    assets.insert(id1, kick_bytes.clone());
    assets.insert(id2, kick_bytes.clone());
    assets.insert(id3, snare_bytes.clone());

    let manifest = save_project_bundle(&bundle_dir, &project, &assets).unwrap();
    assert_eq!(manifest.bundle_version, BUNDLE_FORMAT_VERSION_V1);
    assert_eq!(manifest.project_file, BUNDLE_PROJECT_FILE);
    assert_eq!(manifest.assets.len(), 3);
    assert_eq!(
        manifest.assets[&id1].bundle_rel_path,
        manifest.assets[&id2].bundle_rel_path
    );
    assert_ne!(
        manifest.assets[&id1].bundle_rel_path,
        manifest.assets[&id3].bundle_rel_path
    );

    let disk_assets: Vec<_> = fs::read_dir(bundle_dir.join(BUNDLE_ASSETS_DIR))
        .unwrap()
        .collect();
    assert_eq!(disk_assets.len(), 2);

    let root_entries: Vec<String> = fs::read_dir(&bundle_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(root_entries.iter().all(|name| !name.contains(".tmp.")));

    let loaded = load_project_bundle(&bundle_dir, &registry).unwrap();
    assert_eq!(loaded.assets[&id1], kick_bytes);
    assert_eq!(loaded.assets[&id2], kick_bytes);
    assert_eq!(loaded.assets[&id3], snare_bytes);
    assert_eq!(
        loaded.outcome.project.audio_assets[&id1].content_fnv1a_64,
        manifest.assets[&id1].content_fnv1a_64
    );

    let kick_path = bundle_dir.join(&manifest.assets[&id1].bundle_rel_path);
    let mut tampered = kick_bytes.clone();
    tampered[0] ^= 0xff;
    assert_eq!(tampered.len(), kick_bytes.len());
    fs::write(&kick_path, &tampered).unwrap();

    assert!(matches!(
        load_project_bundle(&bundle_dir, &registry),
        Err(BundleError::AssetChecksumMismatch { .. })
    ));

    save_project_bundle(&bundle_dir, &project, &assets).unwrap();
    let healed = load_project_bundle(&bundle_dir, &registry).unwrap();
    assert_eq!(healed.assets[&id1], kick_bytes);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn udaw_bundle_rejects_bad_version_bad_paths_and_manifest_omission() {
    let registry = StaticNodeRegistry::new();
    let root = temp_dir("validation");
    let bundle_dir = root.join("strict.udaw");
    let (project, id1, id2, id3) = project_with_three_assets();

    let mut assets = BTreeMap::new();
    assets.insert(id1, b"asset_1".to_vec());
    assets.insert(id2, b"asset_2".to_vec());
    assets.insert(id3, b"asset_3".to_vec());
    let manifest = save_project_bundle(&bundle_dir, &project, &assets).unwrap();

    let manifest_path = bundle_dir.join(BUNDLE_MANIFEST_FILE);

    let mut v2_manifest = manifest.clone();
    v2_manifest.bundle_version = 2;
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&v2_manifest).unwrap(),
    )
    .unwrap();
    assert!(matches!(
        load_project_bundle(&bundle_dir, &registry),
        Err(BundleError::UnsupportedBundleVersion {
            found: Some(2),
            supported: 1
        })
    ));

    for bad_rel in [
        "/etc/passwd",
        "assets\\escape.wav",
        "C:assets/evil.wav",
        "other/file.wav",
        "assets/../project.json",
    ] {
        let mut bad = manifest.clone();
        bad.assets.get_mut(&id1).unwrap().bundle_rel_path = bad_rel.to_owned();
        fs::write(&manifest_path, serde_json::to_string_pretty(&bad).unwrap()).unwrap();
        assert!(matches!(
            load_project_bundle(&bundle_dir, &registry),
            Err(BundleError::InvalidRelativePath { .. })
        ));
    }

    let mut bad_fnv = manifest.clone();
    bad_fnv.assets.get_mut(&id1).unwrap().content_fnv1a_64 ^= 1;
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&bad_fnv).unwrap(),
    )
    .unwrap();
    assert!(matches!(
        load_project_bundle(&bundle_dir, &registry),
        Err(BundleError::AssetChecksumMismatch { .. })
    ));

    let mut omitted = ProjectBundleManifest::v1(manifest.assets.clone());
    omitted.assets.remove(&id3);
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&omitted).unwrap(),
    )
    .unwrap();
    assert!(matches!(
        load_project_bundle(&bundle_dir, &registry),
        Err(BundleError::MissingAsset { asset_id, .. }) if asset_id == id3
    ));
    let lenient = load_project_bundle_lenient(&bundle_dir, &registry).unwrap();
    assert_eq!(lenient.missing_assets.len(), 1);
    assert_eq!(lenient.missing_assets[0].asset_id, id3);

    let legacy_file = root.join("legacy_v1.udaw");
    save_atomic(&legacy_file, &project).unwrap();
    let legacy = load_project_bundle(&legacy_file, &registry).unwrap();
    assert!(legacy.manifest.is_none());
    assert!(legacy.assets.is_empty());

    let probe_path = root.join("sync_probe.bin");
    write_bytes_atomic(&probe_path, b"flush-file-buffers-ok").unwrap();
    sync_file_write_handle(&probe_path).unwrap();
    assert_eq!(
        sha256_hex(&fs::read(&probe_path).unwrap()),
        sha256_hex(b"flush-file-buffers-ok")
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn core_split_modules_preserve_bus_diff_preview_and_model_compat() {
    let mut registry = StaticNodeRegistry::new();
    registry.register(NodeSpec {
        kind: NodeKindId::new("synth.basic").unwrap(),
        ports: vec![PortSpec {
            name: PortName::new("out").unwrap(),
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params: BTreeMap::new(),
    });
    let empty_patch = |node_id: PatchNodeId| {
        PatchGraph::new(PatchNode {
            id: node_id,
            kind: NodeKindId::new("synth.basic").unwrap(),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        })
    };

    let project = Project::new(
        NonEmptyString::new("Split Verification").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let mut bus = TransactionBus::new(project, HistoryConfig::new(16).unwrap(), &registry).unwrap();

    let before = (*bus.snapshot()).clone();
    let track_id = TrackId::new(1);
    let bus_id = BusId::new(1);
    let clip_id = ClipId::new(1);

    let tx = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("Add bus, track and clip").unwrap(),
        commands: vec![
            Command::AddBus {
                bus_id,
                name: NonEmptyString::new("Drums Bus").unwrap(),
                kind: BusKind::Group,
                gain_db: GainDb::new(0.0).unwrap(),
                pan: Pan::new(0.0).unwrap(),
                output_target: BusTarget::Master,
                fx_chain: empty_patch(PatchNodeId::new(1)),
            },
            Command::AddTrack {
                track_id,
                name: NonEmptyString::new("Lead").unwrap(),
                patch: empty_patch(PatchNodeId::new(2)),
                gain_db: GainDb::new(-3.0).unwrap(),
                pan: Pan::new(0.1).unwrap(),
            },
            Command::SetTrackOutput {
                track_id,
                output_target: BusTarget::Bus(bus_id),
            },
            Command::AddMidiClip {
                track_id,
                clip_id,
                name: NonEmptyString::new("Intro").unwrap(),
                start: Tick::ZERO,
                duration: TickDuration::new(1_920).unwrap(),
            },
        ],
    };

    let outcome = bus.dispatch(tx, &registry).unwrap();

    let after = bus.snapshot();
    assert_eq!(outcome.revision.get(), 1);
    let diff = compute_project_diff(&before, &after);
    assert!(!diff.is_empty());
    let detailed = compute_detailed_project_diff(&before, &after);
    assert_eq!(detailed.summary.tracks_added, 1);
    assert_eq!(detailed.summary.buses_added, 1);

    let overlay = build_diff_overlay_snapshot(
        &before,
        &after,
        Some(PreviewSessionId::new(1)),
        Some(PreviewSlot::CandidateB),
    );
    assert_eq!(overlay.clip_overlays.len(), 1);

    let preview_tx = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Agent,
        label: NonEmptyString::new("Preview gain change").unwrap(),
        commands: vec![Command::SetTrackParams {
            track_id,
            name: None,
            gain_db: Some(GainDb::new(-6.0).unwrap()),
            pan: None,
            mute: None,
            solo: None,
        }],
    };
    let preview = bus.begin_preview(preview_tx, &registry).unwrap();
    assert_eq!(preview.base_revision(), outcome.revision);
    bus.discard_preview(preview);

    let undo_outcome = bus.undo().unwrap();
    assert_eq!(undo_outcome.revision.get(), 2);
    assert!(bus.snapshot().tracks.is_empty());
}
