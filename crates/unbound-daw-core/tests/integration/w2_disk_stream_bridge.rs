use serde_json::json;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::disk_stream_bridge::{
    DISK_STREAM_EXTENSION_KEY, DiskStreamAssetCacheRecord, DiskStreamProjectState,
    UdpeakCacheVerifyOutcome, UdpeakRebuildReason, canonical_disk_stream_fnv1a_64,
    disk_stream_health_check, load_project_disk_stream_optional,
    load_project_disk_stream_with_self_heal, store_project_disk_stream_optional,
    verify_udpeak_payload,
};
use unbound_daw_core::disk_stream_cache::{MemoryWatermarkPolicy, PrefetchWindowPolicy};
use unbound_daw_core::model::Project;
use unbound_daw_core::peak_pyramid::{
    DEFAULT_MAX_UDPEAK_BYTES, PEAK_LOD_BUCKET_SIZES, PeakContentFingerprint, PeakLodBucket,
    PeakLodLevel, PeakPyramid, PeakPyramidError, crc32_ieee, encode_udpeak_v1,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("DiskStreamBridgeW2".to_string()).expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

fn make_sample_pyramid(fingerprint: PeakContentFingerprint) -> PeakPyramid {
    let levels = core::array::from_fn(|idx| PeakLodLevel {
        bucket_frames: PEAK_LOD_BUCKET_SIZES[idx],
        buckets: vec![
            PeakLodBucket {
                min_l: -0.5,
                max_l: 0.5,
                rms_l: 0.3,
                min_r: -0.4,
                max_r: 0.4,
                rms_r: 0.25,
            };
            4
        ],
    });
    PeakPyramid::new(fingerprint, 48_000, 2, 65_536, levels).expect("valid pyramid")
}

#[test]
fn project_persistence_roundtrip_and_coexisting_keys() {
    let mut project = make_test_project();
    project
        .extra_fields
        .insert("other_extension_v1".to_string(), json!({ "enabled": true }));

    let mut state = DiskStreamProjectState {
        watermark_policy: MemoryWatermarkPolicy::new(128 * 1024 * 1024, 192 * 1024 * 1024)
            .expect("valid watermark"),
        prefetch_policy: PrefetchWindowPolicy::default(),
        ..DiskStreamProjectState::default()
    };
    let fp = PeakContentFingerprint {
        content_hash_fnv1a: 0x1234_5678_9abc_def0,
        source_file_bytes: 16_777_216,
        source_mtime_secs: 1_760_000_000,
    };
    let pyramid = make_sample_pyramid(fp);
    let encoded = encode_udpeak_v1(&pyramid).expect("encode udpeak");
    state.asset_records.insert(
        42,
        DiskStreamAssetCacheRecord {
            asset_id: 42,
            fingerprint: fp,
            udpeak_checksum_crc32: crc32_ieee(&encoded),
            total_frames: 65_536,
            sample_rate_hz: 48_000,
            channels: 2,
            udpeak_relative_path: ".udaw-cache/asset_42.udpeak".to_string(),
            corrupted_rebuilds: 0,
        },
    );

    let cs = store_project_disk_stream_optional(&mut project, Some(&state)).expect("store state");
    assert_ne!(cs, 0);
    assert_eq!(
        cs,
        canonical_disk_stream_fnv1a_64(&state).expect("canonical checksum")
    );

    let reloaded = load_project_disk_stream_optional(&project)
        .expect("reload state")
        .expect("state present");
    assert_eq!(reloaded, state);

    let health = disk_stream_health_check(&project);
    assert!(health.present);
    assert!(health.checksum_valid);
    assert_eq!(health.tracked_asset_count, 1);
    assert_eq!(health.checksum_fnv1a, cs);
    assert_eq!(
        health.coexisting_other_keys,
        vec!["other_extension_v1".to_string()]
    );
}

#[test]
fn corrupted_extra_field_self_heals_cleanly() {
    let mut project = make_test_project();
    project.extra_fields.insert(
        DISK_STREAM_EXTENSION_KEY.to_string(),
        json!({ "schema_version": 999, "broken": true }),
    );

    let bad_health = disk_stream_health_check(&project);
    assert!(bad_health.present);
    assert!(!bad_health.checksum_valid);
    assert!(bad_health.diagnostic.is_some());

    let report = load_project_disk_stream_with_self_heal(&mut project);
    assert!(report.healed);
    assert!(report.diagnostic.is_some());
    assert_ne!(report.checksum_fnv1a, 0);

    let healed_health = disk_stream_health_check(&project);
    assert!(healed_health.present);
    assert!(healed_health.checksum_valid);
    assert_eq!(healed_health.checksum_fnv1a, report.checksum_fnv1a);
}

#[test]
fn verify_udpeak_payload_detects_corruption_and_stale_fingerprint() {
    let fp = PeakContentFingerprint {
        content_hash_fnv1a: 0xfeed_face_cafe_babe,
        source_file_bytes: 4_096_000,
        source_mtime_secs: 1_760_100_000,
    };
    let pyramid = make_sample_pyramid(fp);
    let encoded = encode_udpeak_v1(&pyramid).expect("encode");

    let ok = verify_udpeak_payload(Some(&encoded), fp, DEFAULT_MAX_UDPEAK_BYTES);
    assert!(matches!(ok, UdpeakCacheVerifyOutcome::Valid(_)));

    let missing = verify_udpeak_payload(None, fp, DEFAULT_MAX_UDPEAK_BYTES);
    assert!(matches!(
        missing,
        UdpeakCacheVerifyOutcome::NeedsRebuild {
            reason: UdpeakRebuildReason::MissingPayload
        }
    ));

    let mut corrupted = encoded.clone();
    corrupted[20] ^= 0xFF;
    let bad_crc = verify_udpeak_payload(Some(&corrupted), fp, DEFAULT_MAX_UDPEAK_BYTES);
    assert!(matches!(
        bad_crc,
        UdpeakCacheVerifyOutcome::NeedsRebuild {
            reason: UdpeakRebuildReason::DecodeError(PeakPyramidError::ChecksumMismatch { .. })
        }
    ));

    let truncated = &encoded[..16];
    let bad_trunc = verify_udpeak_payload(Some(truncated), fp, DEFAULT_MAX_UDPEAK_BYTES);
    assert!(matches!(
        bad_trunc,
        UdpeakCacheVerifyOutcome::NeedsRebuild {
            reason: UdpeakRebuildReason::DecodeError(PeakPyramidError::TruncatedPayload)
        }
    ));

    let stale_fp = PeakContentFingerprint {
        content_hash_fnv1a: fp.content_hash_fnv1a ^ 1,
        ..fp
    };
    let stale = verify_udpeak_payload(Some(&encoded), stale_fp, DEFAULT_MAX_UDPEAK_BYTES);
    assert!(matches!(
        stale,
        UdpeakCacheVerifyOutcome::NeedsRebuild {
            reason: UdpeakRebuildReason::FingerprintMismatch { .. }
        }
    ));
}
