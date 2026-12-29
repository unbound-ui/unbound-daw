use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use unbound_daw_core::audio_clip::AudioAssetRef;
use unbound_daw_core::bundle::{BUNDLE_ASSETS_DIR, save_project_bundle, sha256_hex};
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NonEmptyString, StaticNodeRegistry};
use unbound_daw_core::persistence::save_atomic;
use unbound_daw_core::project_archive::{
    ARCHIVE_FORMAT_VERSION_V2, ARCHIVE_MANIFEST_FILE, ArchiveOptions, ArchiveSourceFormat,
    MAX_CUSTOM_TAGS, MissingAssetReason, ProjectArchiveError, ProjectArchiveMetadata,
    RelocationMatchKind, RelocationOutcomeKind, RelocationResolution, apply_relocations,
    collect_all_and_save_archive, generate_silent_pcm16_wav_bytes, load_archive_or_legacy,
    load_project_archive_metadata, parse_wav_header, scan_relocation_candidates,
    store_project_archive_metadata,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

static M8_TEST_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let seq = M8_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("unbound_daw_m8_core_{label}_{pid}_{seq}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_tone_pcm16_wav(sample_rate_hz: u32, channels: u16, frames: usize, seed: i16) -> Vec<u8> {
    let block_align = channels * 2;
    let byte_rate = sample_rate_hz * u32::from(block_align);
    let data_bytes = (frames * usize::from(block_align)) as u32;
    let riff_size = 36_u32 + data_bytes;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate_hz.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for i in 0..frames {
        let sample = seed.wrapping_add(((i * 37) % 10_000) as i16);
        for _ in 0..channels {
            out.extend_from_slice(&sample.to_le_bytes());
        }
    }
    out
}

fn build_test_project_with_assets(
    names_and_frames: &[(&str, &str, u32, u16, u64)],
) -> (Project, Vec<AudioAssetId>) {
    let mut project = Project::new(
        NonEmptyString::new("夜航电台母带工程").unwrap(),
        Timebase::new(
            BpmMilli::new(128_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let mut ids = Vec::with_capacity(names_and_frames.len());
    for &(name, rel_path, sr, ch, frames) in names_and_frames {
        let id = project.id_allocator.allocate_audio_asset().unwrap();
        project.audio_assets.insert(
            id,
            AudioAssetRef {
                id,
                name: NonEmptyString::new(name).unwrap(),
                relative_path: rel_path.to_owned(),
                sample_rate_hz: sr,
                channels: ch,
                frame_count: frames,
                content_fnv1a_64: 0,
                extra_fields: BTreeMap::new(),
            },
        );
        ids.push(id);
    }
    (project, ids)
}

#[test]
fn collect_all_and_save_dedup_ref_count_and_cross_dir_roundtrip() {
    let registry = StaticNodeRegistry::new();
    let root = temp_dir("dedup_roundtrip");
    let src_bundle = root.join("source_dir").join("night_radio.udaw");
    let moved_bundle = root.join("migrated_machine").join("night_radio_copy.udaw");

    let (project, ids) = build_test_project_with_assets(&[
        (
            "kick_main.wav",
            "/ext/drums/kick_main.wav",
            48_000,
            2,
            2_400,
        ),
        (
            "kick_double.wav",
            "D:\\samples\\kick_double.wav",
            48_000,
            2,
            2_400,
        ),
        (
            "snare_top.wav",
            "/ext/drums/snare_top.wav",
            48_000,
            2,
            4_800,
        ),
    ]);

    let kick_wav = make_tone_pcm16_wav(48_000, 2, 2_400, 120);
    let snare_wav = make_tone_pcm16_wav(48_000, 2, 4_800, 900);
    let mut assets = BTreeMap::new();
    assets.insert(ids[0], kick_wav.clone());
    assets.insert(ids[1], kick_wav.clone());
    assets.insert(ids[2], snare_wav.clone());

    let meta = ProjectArchiveMetadata {
        title: "夜航电台".to_owned(),
        author: "林木".to_owned(),
        producer: "晨光工作室".to_owned(),
        key_signature: "A Minor".to_owned(),
        bpm_summary: "128 BPM".to_owned(),
        copyright: "2026 版权所有".to_owned(),
        isrc: "CN-A01-26-00012".to_owned(),
        custom_tags: vec!["电子".to_owned(), "母带".to_owned(), "电子".to_owned()],
        production_notes: "副歌低频需要保留 2 dB 动态余量。".to_owned(),
        archived_at_unix_secs: None,
        extra_fields: BTreeMap::new(),
    };
    let options = ArchiveOptions {
        metadata: Some(meta),
        write_legacy_v1_manifest: true,
        archived_at_unix_secs: Some(1_770_000_000),
    };

    let (manifest, summary) =
        collect_all_and_save_archive(&src_bundle, &project, &assets, &options).unwrap();
    assert_eq!(manifest.archive_version, ARCHIVE_FORMAT_VERSION_V2);
    assert_eq!(summary.total_asset_refs, 3);
    assert_eq!(summary.unique_content_blocks, 2);
    assert_eq!(summary.deduplicated_refs, 1);
    assert_eq!(summary.saved_bytes, kick_wav.len() as u64);
    assert_eq!(
        summary.total_stored_bytes,
        (kick_wav.len() + snare_wav.len()) as u64
    );

    let kick_hash = sha256_hex(&kick_wav);
    let snare_hash = sha256_hex(&snare_wav);
    assert_eq!(manifest.content_blocks[&kick_hash].ref_count, 2);
    assert_eq!(manifest.content_blocks[&snare_hash].ref_count, 1);
    assert_eq!(manifest.metadata.custom_tags, vec!["电子", "母带"]);
    assert!(src_bundle.join(ARCHIVE_MANIFEST_FILE).is_file());

    let disk_files: Vec<_> = fs::read_dir(src_bundle.join(BUNDLE_ASSETS_DIR))
        .unwrap()
        .collect();
    assert_eq!(disk_files.len(), 2);

    fs::create_dir_all(moved_bundle.parent().unwrap()).unwrap();
    fs::rename(&src_bundle, &moved_bundle).unwrap();

    let loaded = load_archive_or_legacy(&moved_bundle, &registry, false).unwrap();
    assert_eq!(loaded.source_format, ArchiveSourceFormat::ArchiveV2);
    assert!(loaded.missing_assets.is_empty());
    assert_eq!(loaded.assets[&ids[0]], kick_wav);
    assert_eq!(loaded.assets[&ids[1]], kick_wav);
    assert_eq!(loaded.assets[&ids[2]], snare_wav);
    assert_eq!(loaded.metadata.title, "夜航电台");
    assert_eq!(loaded.metadata.producer, "晨光工作室");
    assert_eq!(
        loaded.metadata.production_notes,
        "副歌低频需要保留 2 dB 动态余量。"
    );
    assert_eq!(loaded.metadata.archived_at_unix_secs, Some(1_770_000_000));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn metadata_validation_and_legacy_v1_single_file_compat() {
    let registry = StaticNodeRegistry::new();
    let root = temp_dir("legacy_compat");
    let (mut project, ids) =
        build_test_project_with_assets(&[("pad.wav", "/missing/pad.wav", 48_000, 2, 1_200)]);

    let wav_bytes = make_tone_pcm16_wav(48_000, 2, 1_200, 333);
    let mut assets = BTreeMap::new();
    assets.insert(ids[0], wav_bytes.clone());

    let v1_dir = root.join("legacy_v1.udaw");
    save_project_bundle(&v1_dir, &project, &assets).unwrap();
    let loaded_v1 = load_archive_or_legacy(&v1_dir, &registry, false).unwrap();
    assert_eq!(loaded_v1.source_format, ArchiveSourceFormat::LegacyBundleV1);
    assert!(loaded_v1.missing_assets.is_empty());
    assert_eq!(loaded_v1.assets[&ids[0]], wav_bytes);
    assert_eq!(loaded_v1.metadata.title, "夜航电台母带工程");
    assert_eq!(loaded_v1.metadata.bpm_summary, "128 BPM");

    let single_path = root.join("legacy_single.json");
    save_atomic(&single_path, &project).unwrap();
    let loaded_single = load_archive_or_legacy(&single_path, &registry, true).unwrap();
    assert_eq!(
        loaded_single.source_format,
        ArchiveSourceFormat::SingleProjectJson
    );
    assert_eq!(loaded_single.missing_assets.len(), 1);
    assert_eq!(
        loaded_single.missing_assets[0].reason,
        MissingAssetReason::NotFound
    );

    let mut invalid_meta = ProjectArchiveMetadata::from_project_defaults(&project);
    invalid_meta.custom_tags = (0..=MAX_CUSTOM_TAGS).map(|i| format!("tag_{i}")).collect();
    assert!(matches!(
        store_project_archive_metadata(&mut project, &invalid_meta),
        Err(ProjectArchiveError::InvalidMetadata { .. })
    ));

    let valid_meta = ProjectArchiveMetadata {
        title: "兼容测试曲目".to_owned(),
        production_notes: "保留旧工程兼容性".to_owned(),
        ..ProjectArchiveMetadata::default()
    };
    store_project_archive_metadata(&mut project, &valid_meta).unwrap();
    let read_back = load_project_archive_metadata(&project).unwrap();
    assert_eq!(read_back.title, "兼容测试曲目");
    assert_eq!(read_back.production_notes, "保留旧工程兼容性");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn smart_relocator_exact_heuristic_conflict_batch_manual_and_silent() {
    let registry = StaticNodeRegistry::new();
    let root = temp_dir("relocator");
    let bundle_dir = root.join("broken_session.udaw");
    let search_root = root.join("external_library");

    let (project, ids) = build_test_project_with_assets(&[
        ("kick_tight.wav", "/orig/kick_tight.wav", 48_000, 2, 4_800),
        ("snare_room.wav", "/orig/snare_room.wav", 48_000, 2, 9_600),
        ("vocal_hook.wav", "/orig/vocal_hook.wav", 48_000, 2, 12_000),
    ]);

    let kick_orig = make_tone_pcm16_wav(48_000, 2, 4_800, 100);
    let snare_orig = make_tone_pcm16_wav(48_000, 2, 9_600, 200);
    let vocal_orig = make_tone_pcm16_wav(48_000, 2, 12_000, 300);

    let mut orig_assets = BTreeMap::new();
    orig_assets.insert(ids[0], kick_orig.clone());
    orig_assets.insert(ids[1], snare_orig.clone());
    orig_assets.insert(ids[2], vocal_orig.clone());

    let (manifest, _) = collect_all_and_save_archive(
        &bundle_dir,
        &project,
        &orig_assets,
        &ArchiveOptions::default(),
    )
    .unwrap();

    for record in manifest.assets.values() {
        let _ = fs::remove_file(bundle_dir.join(&record.bundle_rel_path));
    }

    let mut loaded = load_archive_or_legacy(&bundle_dir, &registry, true).unwrap();
    assert_eq!(loaded.missing_assets.len(), 3);
    assert!(loaded.assets.is_empty());

    let exact_dir = search_root.join("renamed_archive");
    let heuristic_dir = search_root.join("reorganized");
    let conflict_a = search_root.join("takes_a");
    let conflict_b = search_root.join("takes_b");
    fs::create_dir_all(&exact_dir).unwrap();
    fs::create_dir_all(&heuristic_dir).unwrap();
    fs::create_dir_all(&conflict_a).unwrap();
    fs::create_dir_all(&conflict_b).unwrap();

    fs::write(exact_dir.join("moved_perc_01.wav"), &kick_orig).unwrap();

    let snare_reencoded = make_tone_pcm16_wav(48_000, 2, 9_600, 205);
    fs::write(heuristic_dir.join("snare_room.wav"), &snare_reencoded).unwrap();

    let vocal_take_a = make_tone_pcm16_wav(48_000, 2, 12_000, 410);
    let vocal_take_b = make_tone_pcm16_wav(48_000, 2, 12_000, 420);
    let manual_vocal_path = conflict_b.join("vocal_hook.wav");
    fs::write(conflict_a.join("vocal_hook.wav"), &vocal_take_a).unwrap();
    fs::write(&manual_vocal_path, &vocal_take_b).unwrap();

    let scan =
        scan_relocation_candidates(&loaded.missing_assets, std::slice::from_ref(&search_root))
            .unwrap();
    assert_eq!(scan.scanned_file_count, 4);

    let kick_entry = scan
        .entries
        .iter()
        .find(|e| e.descriptor.asset_id == ids[0])
        .unwrap();
    assert_eq!(
        kick_entry.candidates[0].match_kind,
        RelocationMatchKind::ExactSha256
    );
    assert_eq!(kick_entry.recommended_index, Some(0));

    let snare_entry = scan
        .entries
        .iter()
        .find(|e| e.descriptor.asset_id == ids[1])
        .unwrap();
    assert_eq!(
        snare_entry.candidates[0].match_kind,
        RelocationMatchKind::HeuristicFilenameAndAudio
    );
    assert_eq!(snare_entry.recommended_index, Some(0));

    let vocal_entry = scan
        .entries
        .iter()
        .find(|e| e.descriptor.asset_id == ids[2])
        .unwrap();
    assert_eq!(vocal_entry.candidates.len(), 2);
    assert!(vocal_entry.has_conflict);
    assert_eq!(vocal_entry.recommended_index, None);

    let mut resolutions = BTreeMap::new();
    resolutions.insert(ids[0], RelocationResolution::AutoBest);
    resolutions.insert(ids[1], RelocationResolution::AutoBest);
    resolutions.insert(
        ids[2],
        RelocationResolution::ManualReplace(manual_vocal_path.clone()),
    );

    let apply_report = apply_relocations(
        &mut loaded.outcome.project,
        &mut loaded.assets,
        &loaded.missing_assets,
        Some(&scan),
        &resolutions,
    )
    .unwrap();
    assert_eq!(apply_report.relocated_count, 3);
    assert_eq!(apply_report.placeholder_count, 0);
    assert_eq!(apply_report.unresolved_count, 0);
    assert_eq!(loaded.assets[&ids[0]], kick_orig);
    assert_eq!(loaded.assets[&ids[1]], snare_reencoded);
    assert_eq!(loaded.assets[&ids[2]], vocal_take_b);

    let mut fallback_project = project.clone();
    let mut fallback_assets = BTreeMap::new();
    let mut silent_map = BTreeMap::new();
    for miss in &loaded.missing_assets {
        silent_map.insert(miss.asset_id, RelocationResolution::SilentPlaceholder);
    }
    let fallback_report = apply_relocations(
        &mut fallback_project,
        &mut fallback_assets,
        &loaded.missing_assets,
        None,
        &silent_map,
    )
    .unwrap();
    assert_eq!(fallback_report.placeholder_count, 3);
    assert!(
        fallback_report
            .outcomes
            .iter()
            .all(|o| o.outcome == RelocationOutcomeKind::SilentPlaceholder)
    );
    for id in &ids {
        let wav = parse_wav_header(&fallback_assets[id]).unwrap();
        assert_eq!(wav.sample_rate_hz, 48_000);
        assert_eq!(wav.channels, 2);
    }

    let silent_probe = generate_silent_pcm16_wav_bytes(44_100, 2, 1_024);
    let parsed_probe = parse_wav_header(&silent_probe).unwrap();
    assert_eq!(parsed_probe.sample_rate_hz, 44_100);
    assert_eq!(parsed_probe.frame_count, 1_024);

    let _ = fs::remove_dir_all(&root);
}
