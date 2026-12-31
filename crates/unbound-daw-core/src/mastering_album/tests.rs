use std::collections::BTreeMap;

use crate::bundle::sha256_hex;
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    AlbumMetadata, AlbumTrackEntry, CompliancePlatformKind, ComplianceVerdict, CrossfadeCurveKind,
    DDP_FILE_CDTEXT, DDP_FILE_ID, DDP_FILE_IMAGE, DDP_FILE_MS, DDP_FILE_PQ, DDP_ID_SIZE,
    DcOffsetReport, DeliveryMedium, MASTERING_ALBUM_EXTENSION_KEY, MasteringAlbumCommand,
    MasteringAlbumError, MasteringAlbumProjectState, MsfTimecode, PhaseInversionRecord, PqMarker,
    PqMarkerKind, TrackComplianceAudit, TrackPlatformAudit, TruePeakViolationRecord,
    ViolationChannel, apply_mastering_album_command, build_album_compliance_report,
    build_and_validate_pq_table, build_cd_text_packs, build_ddp_manifest, compute_album_layout,
    crc16_ccitt, crc32_ieee, export_compliance_report_json, format_checksum_sha256_file,
    format_isrc_hyphenated, load_project_mastering_album, redo_mastering_album_record,
    store_project_mastering_album, undo_mastering_album_record, validate_album_isrc_uniqueness,
    validate_isrc, validate_upc_ean, verify_cd_text_packs, verify_compliance_report_fingerprint,
    verify_ddp_manifest,
};

const SR_44K1: u32 = 44_100;
const TWO_SEC_44K1: u64 = 88_200;
const TEN_SEC_44K1: u64 = 441_000;

fn sample_track(
    slot_id: u64,
    track_number: u8,
    title: &str,
    isrc: Option<&str>,
) -> AlbumTrackEntry {
    AlbumTrackEntry {
        slot_id,
        track_number,
        title: title.to_string(),
        performer: "测试乐队".to_string(),
        songwriter: "词作者甲".to_string(),
        composer: "曲作者乙".to_string(),
        arranger: "编曲丙".to_string(),
        message: "母带交付测试".to_string(),
        isrc: isrc.map(str::to_string),
        audio_asset_id: None,
        trim_start_frames: 0,
        trim_end_frames: TEN_SEC_44K1,
        trim_gain_db: 0.0,
        pre_gap_frames: TWO_SEC_44K1,
        crossfade_overlap_frames: 0,
        crossfade_curve: CrossfadeCurveKind::EqualPowerCosine,
    }
}

fn sample_album_state() -> MasteringAlbumProjectState {
    MasteringAlbumProjectState {
        medium: DeliveryMedium::RedBookCd,
        sample_rate_hz: SR_44K1,
        metadata: AlbumMetadata {
            album_title: "晨曦序曲".to_string(),
            album_artist: "测试乐队".to_string(),
            upc_ean: Some("4006381333931".to_string()),
            catalog_number: "UD-2026-001".to_string(),
            genre_code: 12,
            language_code: 0x09,
            copyright_notice: "2026 版权所有".to_string(),
        },
        tracks: vec![
            sample_track(101, 1, "序幕", Some("CN-A01-26-00001")),
            sample_track(102, 2, "行旅", Some("CN-A01-26-00002")),
            sample_track(103, 3, "尾声", Some("CN-A01-26-00003")),
        ],
        custom_pq_markers: Vec::new(),
        last_qc_report: None,
    }
}

#[test]
fn isrc_validation_and_uniqueness_checks() {
    assert_eq!(
        validate_isrc("US-RC1-23-00001"),
        Ok("USRC12300001".to_string())
    );
    assert_eq!(
        validate_isrc("CNA012600001"),
        Ok("CNA012600001".to_string())
    );
    assert_eq!(
        format_isrc_hyphenated("CNA012600001"),
        "CN-A01-26-00001".to_string()
    );

    assert!(validate_isrc("us-RC1-23-00001").is_err());
    assert!(validate_isrc("12-RC1-23-00001").is_err());
    assert!(validate_isrc("US-RC1-23-0001").is_err());
    assert!(validate_isrc("US-R*1-23-00001").is_err());
    assert!(validate_isrc("US--RC1-23-00001").is_err());
    assert!(validate_isrc("US-RC1-AB-00001").is_err());
    assert!(validate_isrc("").is_err());

    let mut state = sample_album_state();
    assert!(validate_album_isrc_uniqueness(&state.tracks).is_ok());

    state.tracks[1].isrc = Some("CNA012600001".to_string());
    assert_eq!(
        validate_album_isrc_uniqueness(&state.tracks),
        Err(MasteringAlbumError::DuplicateIsrc {
            isrc: "CNA012600001".to_string()
        })
    );
}

#[test]
fn upc_a_and_ean13_modulo_10_validation() {
    assert_eq!(
        validate_upc_ean("036000291452"),
        Ok("036000291452".to_string())
    );
    assert_eq!(
        validate_upc_ean("036000-29145-2"),
        Ok("036000291452".to_string())
    );
    assert_eq!(
        validate_upc_ean("4006381333931"),
        Ok("4006381333931".to_string())
    );

    assert!(validate_upc_ean("036000291453").is_err());
    assert!(validate_upc_ean("4006381333932").is_err());
    assert!(validate_upc_ean("12345").is_err());
    assert!(validate_upc_ean("400638133393X").is_err());
}

#[test]
fn album_timeline_layout_crossfade_and_conflict_rules() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = sample_album_state();
    let layout = compute_album_layout(&state)?;
    assert_eq!(layout.tracks.len(), 3);
    assert_eq!(layout.tracks[0].pre_gap_start_frames, 0);
    assert_eq!(layout.tracks[0].track_start_frames, TWO_SEC_44K1);
    assert_eq!(
        layout.tracks[0].track_end_frames,
        TWO_SEC_44K1 + TEN_SEC_44K1
    );
    assert_eq!(
        layout.tracks[0].track_start_msf,
        MsfTimecode {
            minutes: 0,
            seconds: 2,
            frames: 0
        }
    );

    state.tracks[1].pre_gap_frames = TWO_SEC_44K1;
    state.tracks[1].crossfade_overlap_frames = 44_100;
    assert_eq!(
        compute_album_layout(&state),
        Err(MasteringAlbumError::PreGapCrossfadeConflict { track_number: 2 })
    );

    state.tracks[1].pre_gap_frames = 0;
    state.tracks[1].crossfade_overlap_frames = 44_100;
    let cf_layout = compute_album_layout(&state)?;
    assert_eq!(
        cf_layout.tracks[1].track_start_frames,
        cf_layout.tracks[0].track_end_frames - 44_100
    );

    state.tracks[0].pre_gap_frames = 0;
    state.tracks[0].crossfade_overlap_frames = 588;
    assert_eq!(
        compute_album_layout(&state),
        Err(MasteringAlbumError::FirstTrackCannotCrossfade)
    );
    Ok(())
}

#[test]
fn pq_table_red_book_validation_rules() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = sample_album_state();
    let markers = build_and_validate_pq_table(&state)?;
    assert_eq!(
        markers.first().map(|m| m.kind),
        Some(PqMarkerKind::AlbumStart)
    );
    assert_eq!(markers.last().map(|m| m.kind), Some(PqMarkerKind::AlbumEnd));

    state.tracks[0].pre_gap_frames = 149 * 588;
    assert!(matches!(
        build_and_validate_pq_table(&state),
        Err(MasteringAlbumError::FirstTrackPreGapTooShort {
            actual_cd_frames: 149,
            required_cd_frames: 150
        })
    ));

    state.tracks[0].pre_gap_frames = TWO_SEC_44K1;
    state.tracks[1].trim_end_frames = 299 * 588;
    assert!(matches!(
        build_and_validate_pq_table(&state),
        Err(MasteringAlbumError::TrackDurationTooShort {
            track_number: 2,
            actual_cd_frames: 299,
            required_cd_frames: 300
        })
    ));

    state.tracks[1].trim_end_frames = TEN_SEC_44K1;
    state.tracks[2].trim_end_frames = 80 * 60 * u64::from(SR_44K1);
    assert!(matches!(
        build_and_validate_pq_table(&state),
        Err(MasteringAlbumError::RedBookDurationExceeded { .. })
    ));

    state.medium = DeliveryMedium::DigitalAlbum;
    assert!(build_and_validate_pq_table(&state).is_ok());

    state.medium = DeliveryMedium::RedBookCd;
    state.tracks[2].trim_end_frames = TEN_SEC_44K1;
    state.custom_pq_markers = vec![
        PqMarker {
            sample_frame: TWO_SEC_44K1 + 200_000,
            timecode: MsfTimecode::default(),
            track_number: 1,
            index_number: 2,
            kind: PqMarkerKind::SubIndex(2),
            label: "副歌段".to_string(),
        },
        PqMarker {
            sample_frame: TWO_SEC_44K1 + 100_000,
            timecode: MsfTimecode::default(),
            track_number: 1,
            index_number: 3,
            kind: PqMarkerKind::SubIndex(3),
            label: "桥段".to_string(),
        },
    ];
    assert!(matches!(
        build_and_validate_pq_table(&state),
        Err(MasteringAlbumError::PqMarkersNotMonotonic { .. })
    ));
    Ok(())
}

#[test]
fn cd_text_and_ddp_manifest_deterministic_roundtrip_and_tamper_detection()
-> Result<(), Box<dyn std::error::Error>> {
    let state = sample_album_state();
    let cd_text = build_cd_text_packs(&state)?;
    assert_eq!(cd_text.len() % 18, 0);
    let pack_count = verify_cd_text_packs(&cd_text)?;
    assert!(pack_count >= 5);

    let mut tampered_cd_text = cd_text.clone();
    tampered_cd_text[5] ^= 0xFF;
    assert!(verify_cd_text_packs(&tampered_cd_text).is_err());
    assert_ne!(
        crc16_ccitt(&cd_text[..16]),
        crc16_ccitt(&tampered_cd_text[..16])
    );

    let fake_audio_image = vec![0x5A_u8; 2_352 * 10];
    let image_sha = sha256_hex(&fake_audio_image);
    let image_crc = crc32_ieee(&fake_audio_image);

    let manifest_a =
        build_ddp_manifest(&state, &image_sha, image_crc, fake_audio_image.len() as u64)?;
    let manifest_b =
        build_ddp_manifest(&state, &image_sha, image_crc, fake_audio_image.len() as u64)?;
    assert_eq!(manifest_a, manifest_b);
    assert_eq!(manifest_a.ddp_id_bytes.len(), DDP_ID_SIZE);
    assert!(verify_ddp_manifest(&manifest_a).is_ok());

    let checksum_file = format_checksum_sha256_file(&manifest_a);
    assert!(checksum_file.contains(DDP_FILE_ID));
    assert!(checksum_file.contains(DDP_FILE_MS));
    assert!(checksum_file.contains(DDP_FILE_PQ));
    assert!(checksum_file.contains(DDP_FILE_CDTEXT));
    assert!(checksum_file.contains(DDP_FILE_IMAGE));

    let json = serde_json::to_string(&manifest_a)?;
    let decoded: super::DdpImageManifest = serde_json::from_str(&json)?;
    assert_eq!(manifest_a, decoded);
    assert!(verify_ddp_manifest(&decoded).is_ok());

    let mut tampered_manifest = manifest_a;
    tampered_manifest.ddp_id_bytes[40] ^= 0x01;
    assert!(verify_ddp_manifest(&tampered_manifest).is_err());
    Ok(())
}

#[test]
fn compliance_report_pass_rates_and_fingerprint_determinism() {
    let mut track1_platforms = BTreeMap::new();
    let mut track2_platforms = BTreeMap::new();
    for platform in CompliancePlatformKind::ALL {
        track1_platforms.insert(
            platform,
            TrackPlatformAudit {
                platform,
                verdict: ComplianceVerdict::Pass,
                integrated_lufs: -14.0,
                true_peak_dbtp: -1.2,
                predicted_codec_tp_dbtp: -1.05,
                recommended_extra_headroom_db: 0.0,
            },
        );
        let verdict = if platform == CompliancePlatformKind::EbuR128Broadcast {
            ComplianceVerdict::Fail
        } else {
            ComplianceVerdict::Pass
        };
        track2_platforms.insert(
            platform,
            TrackPlatformAudit {
                platform,
                verdict,
                integrated_lufs: -13.8,
                true_peak_dbtp: -1.1,
                predicted_codec_tp_dbtp: -0.95,
                recommended_extra_headroom_db: 0.2,
            },
        );
    }

    let audits = vec![
        TrackComplianceAudit {
            slot_id: 102,
            track_number: 2,
            title: "行旅".to_string(),
            integrated_lufs: -13.8,
            true_peak_dbtp: -1.1,
            lra_lu: 6.5,
            plr_db: 12.7,
            platform_audits: track2_platforms,
            true_peak_violations: vec![TruePeakViolationRecord {
                sample_frame: 66_150,
                timecode: MsfTimecode {
                    minutes: 0,
                    seconds: 1,
                    frames: 38,
                },
                channel: ViolationChannel::Left,
                peak_dbtp: -0.8,
                duration_frames: 4,
            }],
            dc_offset: DcOffsetReport {
                left_linear: 0.0002,
                right_linear: -0.0001,
                left_dbfs: -73.9,
                right_dbfs: -80.0,
                verdict: ComplianceVerdict::Pass,
            },
            phase_inversions: vec![PhaseInversionRecord {
                start_frame: 88_200,
                end_frame: 110_250,
                min_correlation: -0.45,
                mono_cancellation_db: -4.2,
            }],
            edge_click_count: 0,
        },
        TrackComplianceAudit {
            slot_id: 101,
            track_number: 1,
            title: "序幕".to_string(),
            integrated_lufs: -14.0,
            true_peak_dbtp: -1.2,
            lra_lu: 7.2,
            plr_db: 12.8,
            platform_audits: track1_platforms,
            true_peak_violations: Vec::new(),
            dc_offset: DcOffsetReport {
                left_linear: 0.0001,
                right_linear: 0.0001,
                left_dbfs: -80.0,
                right_dbfs: -80.0,
                verdict: ComplianceVerdict::Pass,
            },
            phase_inversions: Vec::new(),
            edge_click_count: 0,
        },
    ];

    let report_a = build_album_compliance_report("晨曦序曲", audits.clone());
    let report_b = build_album_compliance_report("晨曦序曲", audits);
    assert_eq!(report_a.report_sha256, report_b.report_sha256);
    assert_eq!(report_a.report_sha256.len(), 64);
    assert!(verify_compliance_report_fingerprint(&report_a));
    assert_eq!(report_a.overall_verdict, ComplianceVerdict::Fail);
    assert_eq!(report_a.track_audits[0].track_number, 1);
    assert_eq!(report_a.track_audits[1].track_number, 2);

    let spotify_summary = report_a
        .platform_summaries
        .get(&CompliancePlatformKind::Spotify);
    assert_eq!(spotify_summary.map(|s| s.passed_tracks), Some(2));
    assert_eq!(spotify_summary.map(|s| s.pass_rate_percent), Some(100.0));

    let ebu_summary = report_a
        .platform_summaries
        .get(&CompliancePlatformKind::EbuR128Broadcast);
    assert_eq!(ebu_summary.map(|s| s.passed_tracks), Some(1));
    assert_eq!(ebu_summary.map(|s| s.failed_tracks), Some(1));
    assert_eq!(ebu_summary.map(|s| s.pass_rate_percent), Some(50.0));

    assert!(export_compliance_report_json(&report_a).is_ok());

    let mut tampered = report_a;
    tampered.album_title = "被篡改标题".to_string();
    assert!(!verify_compliance_report_fingerprint(&tampered));
}

#[test]
fn project_persistence_and_command_undo_redo_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = sample_album_state();
    let initial = state.clone();

    let rec_move = apply_mastering_album_command(
        &mut state,
        MasteringAlbumCommand::MoveTrack {
            from_index: 2,
            to_index: 0,
        },
    )?;
    assert_eq!(state.tracks[0].slot_id, 103);
    assert_eq!(state.tracks[0].track_number, 1);
    assert_eq!(state.tracks[1].track_number, 2);
    assert_eq!(state.tracks[2].track_number, 3);

    undo_mastering_album_record(&mut state, &rec_move);
    assert_eq!(state, initial);

    redo_mastering_album_record(&mut state, &rec_move);
    assert_eq!(state.tracks[0].slot_id, 103);

    let project_name = NonEmptyString::new("母带专辑测试")?;
    let bpm = BpmMilli::new(120_000)?;
    let time_sig = TimeSignature::new(4, BeatUnit::Quarter)?;
    let mut project = Project::new(project_name, Timebase::new(bpm, time_sig));
    assert!(store_project_mastering_album(&mut project, &state).is_ok());
    assert!(
        project
            .extra_fields
            .contains_key(MASTERING_ALBUM_EXTENSION_KEY)
    );

    let loaded = load_project_mastering_album(&project)?;
    assert_eq!(loaded, state);

    project.extra_fields.insert(
        MASTERING_ALBUM_EXTENSION_KEY.to_string(),
        serde_json::json!({ "schema_version": 99 }),
    );
    assert!(matches!(
        load_project_mastering_album(&project),
        Err(MasteringAlbumError::UnsupportedSchemaVersion {
            found: 99,
            supported: 1
        })
    ));
    Ok(())
}
