use std::collections::BTreeMap;

use unbound_daw_core::bundle::sha256_hex;
use unbound_daw_core::mastering_album::{
    AlbumMetadata, AlbumTrackEntry, CD_TEXT_MAX_PACKS, CD_TEXT_PACK_SIZE, CompliancePlatformKind,
    ComplianceVerdict, CrossfadeCurveKind, DDP_FILE_CDTEXT, DDP_FILE_ID, DDP_FILE_IMAGE,
    DDP_FILE_MS, DDP_FILE_PQ, DDP_ID_SIZE, DcOffsetReport, DdpImageManifest, DeliveryMedium,
    MASTERING_ALBUM_EXTENSION_KEY, MASTERING_ALBUM_SCHEMA_VERSION, MAX_ALBUM_SAMPLE_RATE_HZ,
    MAX_ALBUM_TRACKS, MAX_PRE_GAP_MS, MAX_TRACK_TRIM_GAIN_DB, MIN_ALBUM_SAMPLE_RATE_HZ,
    MIN_TRACK_TRIM_GAIN_DB, MasteringAlbumCommand, MasteringAlbumEnvelopeV1, MasteringAlbumError,
    MasteringAlbumProjectState, MsfTimecode, PhaseInversionRecord, PqMarker, PqMarkerKind,
    RED_BOOK_FIRST_TRACK_MIN_PRE_GAP_CD_FRAMES, RED_BOOK_MAX_ALBUM_DURATION_CD_FRAMES,
    RED_BOOK_MIN_TRACK_DURATION_CD_FRAMES, TrackComplianceAudit, TrackPlatformAudit,
    TruePeakViolationRecord, ViolationChannel, apply_mastering_album_command,
    build_album_compliance_report, build_and_validate_pq_table, build_cd_text_packs,
    build_ddp_manifest, cd_frames_to_sample_frames, compute_album_layout,
    compute_ean13_check_digit, crc16_ccitt, crc32_ieee, export_compliance_report_json,
    format_checksum_sha256_file, format_isrc_hyphenated, load_project_mastering_album,
    ms_to_sample_frames, redo_mastering_album_record, sample_frames_to_cd_frames,
    store_project_mastering_album, undo_mastering_album_record, validate_album_isrc_uniqueness,
    validate_isrc, validate_pq_marker_monotonicity, validate_sample_rate, validate_upc_ean,
    verify_cd_text_packs, verify_compliance_report_fingerprint, verify_ddp_manifest,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

const SR_44K1: u32 = 44_100;
const SAMPLES_PER_CD_FRAME: u64 = 588;
const TWO_SEC_44K1: u64 = 88_200;
const TEN_SEC_44K1: u64 = 441_000;

fn check(cond: bool, msg: &str) -> Result<(), String> {
    if cond { Ok(()) } else { Err(msg.to_string()) }
}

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
        performer: "Integrity Ensemble".to_string(),
        songwriter: "Writer A".to_string(),
        composer: "Composer B".to_string(),
        arranger: "Arranger C".to_string(),
        message: "Integrity Test".to_string(),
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

fn sample_album() -> MasteringAlbumProjectState {
    MasteringAlbumProjectState {
        medium: DeliveryMedium::RedBookCd,
        sample_rate_hz: SR_44K1,
        metadata: AlbumMetadata {
            album_title: "Integrity Album".to_string(),
            album_artist: "Integrity Ensemble".to_string(),
            upc_ean: Some("4006381333931".to_string()),
            catalog_number: "UD-INT-001".to_string(),
            genre_code: 10,
            language_code: 0x09,
            copyright_notice: "2026 Unbound".to_string(),
        },
        tracks: vec![
            sample_track(1, 1, "Intro", Some("US-RC1-26-00001")),
            sample_track(2, 2, "Middle", Some("US-RC1-26-00002")),
            sample_track(3, 3, "Outro", Some("US-RC1-26-00003")),
        ],
        custom_pq_markers: Vec::new(),
        last_qc_report: None,
    }
}

fn sample_project() -> Result<Project, String> {
    let name = NonEmptyString::new("Integrity Project").map_err(|e| e.to_string())?;
    let bpm = BpmMilli::new(120_000).map_err(|e| e.to_string())?;
    let sig = TimeSignature::new(4, BeatUnit::Quarter).map_err(|e| e.to_string())?;
    Ok(Project::new(name, Timebase::new(bpm, sig)))
}

fn valid_platform_map(
    verdict: ComplianceVerdict,
) -> BTreeMap<CompliancePlatformKind, TrackPlatformAudit> {
    let mut map = BTreeMap::new();
    for platform in CompliancePlatformKind::ALL {
        map.insert(
            platform,
            TrackPlatformAudit {
                platform,
                verdict,
                integrated_lufs: -14.0,
                true_peak_dbtp: -1.5,
                predicted_codec_tp_dbtp: -1.2,
                recommended_extra_headroom_db: 0.0,
            },
        );
    }
    map
}

fn sample_track_audit(slot_id: u64, track_number: u8, title: &str) -> TrackComplianceAudit {
    TrackComplianceAudit {
        slot_id,
        track_number,
        title: title.to_string(),
        integrated_lufs: -14.0,
        true_peak_dbtp: -1.5,
        lra_lu: 7.0,
        plr_db: 12.5,
        platform_audits: valid_platform_map(ComplianceVerdict::Pass),
        true_peak_violations: Vec::new(),
        dc_offset: DcOffsetReport {
            left_linear: 0.0001,
            right_linear: -0.0001,
            left_dbfs: -80.0,
            right_dbfs: -80.0,
            verdict: ComplianceVerdict::Pass,
        },
        phase_inversions: Vec::new(),
        edge_click_count: 0,
    }
}

fn recompute_crc16(pack: &mut [u8]) {
    let crc = crc16_ccitt(&pack[..16]).to_be_bytes();
    pack[16] = crc[0];
    pack[17] = crc[1];
}

#[test]
fn cd_text_tamper_sequence_and_overflow_boundaries() -> Result<(), String> {
    check(
        matches!(
            verify_cd_text_packs(&[]),
            Err(MasteringAlbumError::CdTextVerificationFailed { .. })
        ),
        "empty cd text must fail",
    )?;

    for bad_len in [1_usize, 17, 19, 35] {
        let bytes = vec![0_u8; bad_len];
        check(
            matches!(
                verify_cd_text_packs(&bytes),
                Err(MasteringAlbumError::CdTextVerificationFailed { .. })
            ),
            "non-multiple of 18 must fail",
        )?;
    }

    let oversized = vec![0_u8; (CD_TEXT_MAX_PACKS + 1) * CD_TEXT_PACK_SIZE];
    check(
        matches!(
            verify_cd_text_packs(&oversized),
            Err(MasteringAlbumError::CdTextOverflow {
                pack_count: 257,
                max_packs: CD_TEXT_MAX_PACKS,
            })
        ),
        "overflow pack count must fail",
    )?;

    let state = sample_album();
    let packs = build_cd_text_packs(&state).map_err(|e| e.to_string())?;
    let pack_count = verify_cd_text_packs(&packs).map_err(|e| e.to_string())?;
    check(pack_count >= 5, "pack count should be at least 5")?;

    for offset in [0_usize, 1, 2, 3, 10, 16, 17] {
        let mut mutated = packs.clone();
        mutated[offset] ^= 0x01;
        check(
            matches!(
                verify_cd_text_packs(&mutated),
                Err(MasteringAlbumError::CdTextVerificationFailed { .. })
            ),
            "single bit flip must fail verification",
        )?;
    }

    let mut bad_seq = packs.clone();
    bad_seq[2] = bad_seq[2].wrapping_add(1);
    recompute_crc16(&mut bad_seq[..CD_TEXT_PACK_SIZE]);
    check(
        matches!(
            verify_cd_text_packs(&bad_seq),
            Err(MasteringAlbumError::CdTextVerificationFailed { .. })
        ),
        "non-contiguous sequence with recomputed crc must fail",
    )?;

    let mut empty_album = sample_album();
    empty_album.tracks.clear();
    check(
        matches!(
            build_cd_text_packs(&empty_album),
            Err(MasteringAlbumError::EmptyAlbum)
        ),
        "empty album cd text must fail",
    )?;

    let mut huge_album = sample_album();
    huge_album.metadata.album_title = "A".repeat(CD_TEXT_MAX_PACKS * 16);
    check(
        matches!(
            build_cd_text_packs(&huge_album),
            Err(MasteringAlbumError::CdTextOverflow { .. })
        ),
        "excessive metadata must trigger cd text overflow",
    )?;

    Ok(())
}

#[test]
fn ddp_manifest_tamper_detection_and_digest_boundaries() -> Result<(), String> {
    let state = sample_album();
    let image = vec![0xA5_u8; 2_352 * 4];
    let image_crc = crc32_ieee(&image);
    let image_sha_upper = sha256_hex(&image).to_ascii_uppercase();

    check(
        matches!(
            build_ddp_manifest(&state, "", image_crc, image.len() as u64),
            Err(MasteringAlbumError::InvalidAudioImageDigest { .. })
        ),
        "empty digest must fail",
    )?;
    check(
        matches!(
            build_ddp_manifest(&state, &"0".repeat(63), image_crc, image.len() as u64),
            Err(MasteringAlbumError::InvalidAudioImageDigest { .. })
        ),
        "short digest must fail",
    )?;
    check(
        matches!(
            build_ddp_manifest(&state, &"0".repeat(65), image_crc, image.len() as u64),
            Err(MasteringAlbumError::InvalidAudioImageDigest { .. })
        ),
        "long digest must fail",
    )?;
    check(
        matches!(
            build_ddp_manifest(&state, &"g".repeat(64), image_crc, image.len() as u64),
            Err(MasteringAlbumError::InvalidAudioImageDigest { .. })
        ),
        "non-hex digest must fail",
    )?;
    check(
        matches!(
            build_ddp_manifest(&state, &image_sha_upper, image_crc, 0),
            Err(MasteringAlbumError::InvalidAudioImageDigest { .. })
        ),
        "zero byte image must fail",
    )?;

    let manifest = build_ddp_manifest(&state, &image_sha_upper, image_crc, image.len() as u64)
        .map_err(|e| e.to_string())?;
    let manifest_repeat = build_ddp_manifest(
        &state,
        &image_sha_upper.to_ascii_lowercase(),
        image_crc,
        image.len() as u64,
    )
    .map_err(|e| e.to_string())?;
    check(
        manifest == manifest_repeat,
        "manifest must be deterministic",
    )?;
    check(
        manifest.sha256_map.get(DDP_FILE_IMAGE) == Some(&image_sha_upper.to_ascii_lowercase()),
        "image sha256 must be normalized to lowercase",
    )?;
    verify_ddp_manifest(&manifest).map_err(|e| e.to_string())?;

    let checksums = format_checksum_sha256_file(&manifest);
    for name in [
        DDP_FILE_CDTEXT,
        DDP_FILE_ID,
        DDP_FILE_IMAGE,
        DDP_FILE_MS,
        DDP_FILE_PQ,
    ] {
        check(
            checksums.contains(name),
            "checksum file must list every ddp entry",
        )?;
    }

    let mut bad_sig = manifest.clone();
    bad_sig.ddp_id_bytes[4] = b'1';
    check(
        verify_ddp_manifest(&bad_sig).is_err(),
        "modified ddp signature must fail",
    )?;

    let mut bad_id = manifest.clone();
    bad_id.ddp_id_bytes[20] ^= 0x01;
    check(
        verify_ddp_manifest(&bad_id).is_err(),
        "tampered ddp id body must fail",
    )?;

    let mut bad_ms = manifest.clone();
    if let Some(first) = bad_ms.ddp_ms_records.first_mut() {
        first.replace_range(0..1, "X");
    }
    check(
        verify_ddp_manifest(&bad_ms).is_err(),
        "tampered ddp ms record must fail",
    )?;

    let mut bad_pq = manifest.clone();
    if let Some(first) = bad_pq.pq_descr_records.first_mut() {
        first.replace_range(0..1, "X");
    }
    check(
        verify_ddp_manifest(&bad_pq).is_err(),
        "tampered pq descr record must fail",
    )?;

    let mut bad_cd = manifest.clone();
    bad_cd.cd_text_bytes[4] ^= 0x80;
    check(
        verify_ddp_manifest(&bad_cd).is_err(),
        "tampered cd text bytes must fail",
    )?;

    for key in [
        DDP_FILE_ID,
        DDP_FILE_MS,
        DDP_FILE_PQ,
        DDP_FILE_CDTEXT,
        DDP_FILE_IMAGE,
    ] {
        let mut missing_crc = manifest.clone();
        missing_crc.crc32_map.remove(key);
        check(
            verify_ddp_manifest(&missing_crc).is_err(),
            "missing crc32 entry must fail",
        )?;

        let mut missing_sha = manifest.clone();
        missing_sha.sha256_map.remove(key);
        check(
            verify_ddp_manifest(&missing_sha).is_err(),
            "missing sha256 entry must fail",
        )?;
    }

    let mut mismatch_crc = manifest.clone();
    if let Some(val) = mismatch_crc.crc32_map.get_mut(DDP_FILE_PQ) {
        *val ^= 1;
    }
    check(
        verify_ddp_manifest(&mismatch_crc).is_err(),
        "mismatched crc32 must fail",
    )?;

    let mut mismatch_sha = manifest.clone();
    mismatch_sha
        .sha256_map
        .insert(DDP_FILE_PQ.to_string(), "f".repeat(64));
    check(
        verify_ddp_manifest(&mismatch_sha).is_err(),
        "mismatched sha256 must fail",
    )?;

    let mut bad_img_sha = manifest;
    bad_img_sha
        .sha256_map
        .insert(DDP_FILE_IMAGE.to_string(), "not-hex".to_string());
    check(
        verify_ddp_manifest(&bad_img_sha).is_err(),
        "invalid image sha256 format must fail",
    )?;

    let short_id = serde_json::json!({
        "ddp_id_bytes": vec![0_u8; DDP_ID_SIZE - 1],
        "ddp_ms_records": [],
        "pq_descr_records": [],
        "cd_text_bytes": [],
        "crc32_map": {},
        "sha256_map": {},
    });
    check(
        serde_json::from_value::<DdpImageManifest>(short_id).is_err(),
        "short ddp_id_bytes must fail deserialization",
    )?;

    let long_id = serde_json::json!({
        "ddp_id_bytes": vec![0_u8; DDP_ID_SIZE + 1],
        "ddp_ms_records": [],
        "pq_descr_records": [],
        "cd_text_bytes": [],
        "crc32_map": {},
        "sha256_map": {},
    });
    check(
        serde_json::from_value::<DdpImageManifest>(long_id).is_err(),
        "long ddp_id_bytes must fail deserialization",
    )?;

    Ok(())
}

#[test]
fn compliance_report_edge_cases_and_tamper_detection() -> Result<(), String> {
    let empty = build_album_compliance_report("   ", Vec::new());
    check(
        empty.total_tracks == 0,
        "empty report total_tracks must be 0",
    )?;
    check(
        empty.overall_verdict == ComplianceVerdict::Pass,
        "empty report verdict must be pass",
    )?;
    check(
        empty.summary_zh.contains("未命名专辑"),
        "blank title should fallback in summary",
    )?;
    check(
        verify_compliance_report_fingerprint(&empty),
        "empty report fingerprint must verify",
    )?;
    for summary in empty.platform_summaries.values() {
        check(
            (summary.pass_rate_percent - 100.0).abs() < f64::EPSILON,
            "empty report pass rate must be 100.0",
        )?;
    }

    let a1 = sample_track_audit(1, 1, "One");
    let a2 = sample_track_audit(2, 2, "Two");
    let a3 = sample_track_audit(3, 3, "Three");
    let r_forward =
        build_album_compliance_report("Order", vec![a1.clone(), a2.clone(), a3.clone()]);
    let r_reverse = build_album_compliance_report("Order", vec![a3, a1, a2]);
    check(
        r_forward.report_sha256 == r_reverse.report_sha256,
        "track ordering must not change report fingerprint",
    )?;
    check(
        export_compliance_report_json(&r_forward).is_ok(),
        "report json export must succeed",
    )?;

    let mut missing_platform = sample_track_audit(10, 1, "Missing");
    missing_platform
        .platform_audits
        .remove(&CompliancePlatformKind::YouTube);
    let r_missing = build_album_compliance_report("Missing", vec![missing_platform]);
    check(
        r_missing.overall_verdict == ComplianceVerdict::Fail,
        "missing platform audit must fail overall verdict",
    )?;

    let mut peak_violation = sample_track_audit(11, 1, "Peak");
    peak_violation
        .true_peak_violations
        .push(TruePeakViolationRecord {
            sample_frame: 1200,
            timecode: MsfTimecode::default(),
            channel: ViolationChannel::Both,
            peak_dbtp: 0.2,
            duration_frames: 2,
        });
    let r_peak = build_album_compliance_report("Peak", vec![peak_violation]);
    check(
        r_peak.overall_verdict == ComplianceVerdict::Fail,
        "true peak violation must fail overall verdict",
    )?;

    let mut phase_warn = sample_track_audit(12, 1, "Phase");
    phase_warn.phase_inversions.push(PhaseInversionRecord {
        start_frame: 100,
        end_frame: 200,
        min_correlation: -0.9,
        mono_cancellation_db: -6.0,
    });
    let r_phase = build_album_compliance_report("Phase", vec![phase_warn]);
    check(
        r_phase.overall_verdict == ComplianceVerdict::Warn,
        "phase inversion must warn overall verdict",
    )?;

    let mut click_warn = sample_track_audit(13, 1, "Click");
    click_warn.edge_click_count = 1;
    let r_click = build_album_compliance_report("Click", vec![click_warn]);
    check(
        r_click.overall_verdict == ComplianceVerdict::Warn,
        "edge click must warn overall verdict",
    )?;

    let mut t1 = r_forward.clone();
    t1.summary_zh.push('!');
    check(
        !verify_compliance_report_fingerprint(&t1),
        "tampered summary_zh must fail fingerprint",
    )?;

    let mut t2 = r_forward.clone();
    t2.overall_verdict = ComplianceVerdict::Fail;
    check(
        !verify_compliance_report_fingerprint(&t2),
        "tampered verdict must fail fingerprint",
    )?;

    let mut t3 = r_forward.clone();
    t3.total_tracks = 99;
    check(
        !verify_compliance_report_fingerprint(&t3),
        "tampered total_tracks must fail fingerprint",
    )?;

    let mut t4 = r_forward;
    t4.track_audits[0].edge_click_count = 7;
    check(
        !verify_compliance_report_fingerprint(&t4),
        "tampered track audit must fail fingerprint",
    )?;

    Ok(())
}

#[test]
fn isrc_and_upc_ean_strict_boundaries() -> Result<(), String> {
    check(
        validate_isrc("US-A1B-26-00001") == Ok("USA1B2600001".to_string()),
        "alphanumeric registrant code should pass",
    )?;
    check(
        format_isrc_hyphenated("SHORT") == "SHORT",
        "invalid length string must be returned unchanged",
    )?;

    for bad in [
        "",
        "   ",
        "USA-RC1-23-00001",
        "US-RC-23-00001",
        "US-RC1-2023-00001",
        "US-RC1-23-0001",
        "US-RC1-23-00001-1",
        "us-RC1-23-00001",
        "1A-RC1-23-00001",
        "US-R_1-23-00001",
        "US-RC1-2X-00001",
        "US-RC1-23-0000X",
        "USRC1230000",
        "USRC123000012",
    ] {
        check(
            matches!(
                validate_isrc(bad),
                Err(MasteringAlbumError::InvalidIsrc { .. })
            ),
            "invalid isrc must be rejected",
        )?;
    }

    let mut state = sample_album();
    state.tracks[1].isrc = Some("USRC12600001".to_string());
    check(
        validate_album_isrc_uniqueness(&state.tracks)
            == Err(MasteringAlbumError::DuplicateIsrc {
                isrc: "USRC12600001".to_string(),
            }),
        "normalized duplicate isrc must be rejected",
    )?;

    check(
        compute_ean13_check_digit(b"000000000000") == 0,
        "all zero ean check digit must be 0",
    )?;
    check(
        validate_upc_ean("000000000000") == Ok("000000000000".to_string()),
        "all zero upc-a should pass",
    )?;
    check(
        validate_upc_ean("0000000000000") == Ok("0000000000000".to_string()),
        "all zero ean-13 should pass",
    )?;
    check(
        validate_upc_ean("4006 3813-3393 1") == Ok("4006381333931".to_string()),
        "separators should be stripped",
    )?;

    for bad_upc in [
        "",
        "   ",
        "03600029145",
        "40063813339310",
        "4006381333930",
        "036000291459",
        "400638133393a",
    ] {
        check(
            matches!(
                validate_upc_ean(bad_upc),
                Err(MasteringAlbumError::InvalidUpcEan { .. })
            ),
            "invalid upc/ean must be rejected",
        )?;
    }

    Ok(())
}

#[test]
fn timecode_timeline_and_red_book_extreme_boundaries() -> Result<(), String> {
    check(validate_sample_rate(0).is_err(), "0 Hz must fail")?;
    check(
        validate_sample_rate(MIN_ALBUM_SAMPLE_RATE_HZ - 1).is_err(),
        "below min sample rate must fail",
    )?;
    validate_sample_rate(MIN_ALBUM_SAMPLE_RATE_HZ).map_err(|e| e.to_string())?;
    validate_sample_rate(MAX_ALBUM_SAMPLE_RATE_HZ).map_err(|e| e.to_string())?;
    check(
        validate_sample_rate(MAX_ALBUM_SAMPLE_RATE_HZ + 1).is_err(),
        "above max sample rate must fail",
    )?;
    check(
        validate_sample_rate(u32::MAX).is_err(),
        "u32::MAX Hz must fail",
    )?;

    check(MsfTimecode::new(0, 60, 0).is_err(), "seconds=60 must fail")?;
    check(MsfTimecode::new(0, 0, 75).is_err(), "frames=75 must fail")?;
    let tc = MsfTimecode::new(59, 59, 74).map_err(|e| e.to_string())?;
    check(
        tc.format_mm_ss_ff() == "59:59:74",
        "timecode format mismatch",
    )?;
    check(
        MsfTimecode::from_cd_frames(u64::MAX).is_err(),
        "overflow cd frames must fail",
    )?;
    let sample_rt = cd_frames_to_sample_frames(150, SR_44K1).map_err(|e| e.to_string())?;
    check(
        sample_rt == TWO_SEC_44K1,
        "150 cd frames must equal 88200 samples",
    )?;
    let cd_rt = sample_frames_to_cd_frames(sample_rt, SR_44K1).map_err(|e| e.to_string())?;
    check(cd_rt == 150, "88200 samples must equal 150 cd frames")?;

    let mut tracks_99 = Vec::with_capacity(MAX_ALBUM_TRACKS);
    for i in 1..=MAX_ALBUM_TRACKS {
        let slot = u64::try_from(i).map_err(|e| e.to_string())?;
        let num = u8::try_from(i).map_err(|e| e.to_string())?;
        tracks_99.push(sample_track(slot, num, "T", None));
    }
    let mut max_tracks = MasteringAlbumProjectState {
        medium: DeliveryMedium::DigitalAlbum,
        sample_rate_hz: SR_44K1,
        metadata: AlbumMetadata::default(),
        tracks: tracks_99,
        custom_pq_markers: Vec::new(),
        last_qc_report: None,
    };
    check(
        compute_album_layout(&max_tracks).is_ok(),
        "99 tracks must succeed",
    )?;
    max_tracks
        .tracks
        .push(sample_track(100, 100, "Overflow", None));
    check(
        matches!(
            compute_album_layout(&max_tracks),
            Err(MasteringAlbumError::TooManyTracks {
                count: 100,
                max: 99
            })
        ),
        "100 tracks must fail",
    )?;

    let mut dup_slot = sample_album();
    dup_slot.tracks[1].slot_id = dup_slot.tracks[0].slot_id;
    check(
        matches!(
            compute_album_layout(&dup_slot),
            Err(MasteringAlbumError::DuplicateSlotId { slot_id: 1 })
        ),
        "duplicate slot id must fail",
    )?;

    let mut bad_trim = sample_album();
    bad_trim.tracks[0].trim_start_frames = 100;
    bad_trim.tracks[0].trim_end_frames = 100;
    check(
        matches!(
            compute_album_layout(&bad_trim),
            Err(MasteringAlbumError::InvalidTrimRange { .. })
        ),
        "zero-length trim must fail",
    )?;

    for bad_gain in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        MIN_TRACK_TRIM_GAIN_DB - 0.01,
        MAX_TRACK_TRIM_GAIN_DB + 0.01,
    ] {
        let mut g = sample_album();
        g.tracks[0].trim_gain_db = bad_gain;
        check(
            matches!(
                compute_album_layout(&g),
                Err(MasteringAlbumError::InvalidTrimGainDb { .. })
            ),
            "out-of-range gain must fail",
        )?;
    }

    let max_pre_gap = ms_to_sample_frames(MAX_PRE_GAP_MS, SR_44K1).map_err(|e| e.to_string())?;
    let mut bad_gap = sample_album();
    bad_gap.tracks[1].pre_gap_frames = max_pre_gap + 1;
    check(
        matches!(
            compute_album_layout(&bad_gap),
            Err(MasteringAlbumError::PreGapExceedsLimit { .. })
        ),
        "pre-gap above limit must fail",
    )?;

    let mut exact_cf = sample_album();
    exact_cf.tracks[1].pre_gap_frames = 0;
    exact_cf.tracks[1].crossfade_overlap_frames = TEN_SEC_44K1 - 1;
    check(
        compute_album_layout(&exact_cf).is_ok(),
        "overlap equal to duration - 1 must pass",
    )?;
    exact_cf.tracks[1].crossfade_overlap_frames = TEN_SEC_44K1;
    check(
        matches!(
            compute_album_layout(&exact_cf),
            Err(MasteringAlbumError::CrossfadeExceedsTrackDuration { .. })
        ),
        "overlap equal to duration must fail",
    )?;

    let mut exact_red_book = MasteringAlbumProjectState {
        medium: DeliveryMedium::RedBookCd,
        sample_rate_hz: SR_44K1,
        metadata: AlbumMetadata::default(),
        tracks: vec![AlbumTrackEntry {
            slot_id: 1,
            track_number: 1,
            title: "Exact Max".to_string(),
            performer: String::new(),
            songwriter: String::new(),
            composer: String::new(),
            arranger: String::new(),
            message: String::new(),
            isrc: None,
            audio_asset_id: None,
            trim_start_frames: 0,
            trim_end_frames: (RED_BOOK_MAX_ALBUM_DURATION_CD_FRAMES
                - RED_BOOK_FIRST_TRACK_MIN_PRE_GAP_CD_FRAMES)
                * SAMPLES_PER_CD_FRAME,
            trim_gain_db: MIN_TRACK_TRIM_GAIN_DB,
            pre_gap_frames: RED_BOOK_FIRST_TRACK_MIN_PRE_GAP_CD_FRAMES * SAMPLES_PER_CD_FRAME,
            crossfade_overlap_frames: 0,
            crossfade_curve: CrossfadeCurveKind::Linear,
        }],
        custom_pq_markers: Vec::new(),
        last_qc_report: None,
    };
    check(
        build_and_validate_pq_table(&exact_red_book).is_ok(),
        "exact 79:59:74 red book cd must pass",
    )?;

    exact_red_book.tracks[0].trim_end_frames += SAMPLES_PER_CD_FRAME;
    check(
        matches!(
            build_and_validate_pq_table(&exact_red_book),
            Err(MasteringAlbumError::RedBookDurationExceeded { .. })
        ),
        "79:59:74 plus 1 cd frame must fail on red book cd",
    )?;
    exact_red_book.medium = DeliveryMedium::DigitalAlbum;
    check(
        build_and_validate_pq_table(&exact_red_book).is_ok(),
        "digital album must allow duration above red book limit",
    )?;

    let mut min_track = sample_album();
    min_track.tracks[1].trim_end_frames =
        RED_BOOK_MIN_TRACK_DURATION_CD_FRAMES * SAMPLES_PER_CD_FRAME;
    check(
        build_and_validate_pq_table(&min_track).is_ok(),
        "exact 300 cd frame track must pass",
    )?;

    let mut bad_marker = sample_album();
    bad_marker.custom_pq_markers.push(PqMarker {
        sample_frame: TWO_SEC_44K1 + 1000,
        timecode: MsfTimecode::default(),
        track_number: 0,
        index_number: 2,
        kind: PqMarkerKind::SubIndex(2),
        label: "Bad Track 0".to_string(),
    });
    check(
        matches!(
            build_and_validate_pq_table(&bad_marker),
            Err(MasteringAlbumError::InvalidTrackNumber { track_number: 0 })
        ),
        "custom marker track 0 must fail",
    )?;

    bad_marker.custom_pq_markers[0].track_number = 1;
    bad_marker.custom_pq_markers[0].kind = PqMarkerKind::SubIndex(1);
    check(
        matches!(
            build_and_validate_pq_table(&bad_marker),
            Err(MasteringAlbumError::InvalidSubIndex {
                track_number: 1,
                index_number: 1,
            })
        ),
        "sub index 1 must fail",
    )?;

    bad_marker.custom_pq_markers[0].kind = PqMarkerKind::SubIndex(99);
    bad_marker.custom_pq_markers[0].sample_frame = TWO_SEC_44K1 - 1;
    check(
        matches!(
            build_and_validate_pq_table(&bad_marker),
            Err(MasteringAlbumError::PqMarkersNotMonotonic { .. })
        ),
        "marker before track start must fail",
    )?;

    check(
        validate_pq_marker_monotonicity(&[
            PqMarker {
                sample_frame: 10,
                timecode: MsfTimecode::default(),
                track_number: 1,
                index_number: 1,
                kind: PqMarkerKind::TrackStart,
                label: String::new(),
            },
            PqMarker {
                sample_frame: 9,
                timecode: MsfTimecode::default(),
                track_number: 1,
                index_number: 2,
                kind: PqMarkerKind::SubIndex(2),
                label: String::new(),
            },
        ])
        .is_err(),
        "decreasing markers must fail monotonicity check",
    )?;

    Ok(())
}

#[test]
fn commands_atomicity_and_persistence_tamper_proofing() -> Result<(), String> {
    let mut state = sample_album();
    let snapshot = state.clone();

    check(
        apply_mastering_album_command(
            &mut state,
            MasteringAlbumCommand::SetSampleRate {
                sample_rate_hz: 100,
            },
        )
        .is_err(),
        "invalid sample rate command must fail",
    )?;
    check(
        apply_mastering_album_command(
            &mut state,
            MasteringAlbumCommand::SetTrackIsrc {
                slot_id: 2,
                isrc: Some("US-RC1-26-00001".to_string()),
            },
        )
        .is_err(),
        "duplicate isrc command must fail",
    )?;
    check(
        apply_mastering_album_command(
            &mut state,
            MasteringAlbumCommand::AddTrack {
                track: sample_track(99, 4, "OOB", None),
                insert_index: Some(10),
            },
        )
        .is_err(),
        "out of bounds insert must fail",
    )?;
    check(
        apply_mastering_album_command(
            &mut state,
            MasteringAlbumCommand::UpsertCustomPqMarker {
                marker: PqMarker {
                    sample_frame: TWO_SEC_44K1,
                    timecode: MsfTimecode::default(),
                    track_number: 1,
                    index_number: 100,
                    kind: PqMarkerKind::SubIndex(100),
                    label: "Bad".to_string(),
                },
            },
        )
        .is_err(),
        "sub index 100 command must fail",
    )?;
    check(
        state == snapshot,
        "failed commands must leave state unchanged",
    )?;

    let rec = apply_mastering_album_command(
        &mut state,
        MasteringAlbumCommand::MoveTrack {
            from_index: 2,
            to_index: 0,
        },
    )
    .map_err(|e| e.to_string())?;
    check(state.tracks[0].slot_id == 3, "moved track should be first")?;
    undo_mastering_album_record(&mut state, &rec);
    check(state == snapshot, "undo must restore exact snapshot")?;
    redo_mastering_album_record(&mut state, &rec);
    check(state.tracks[0].slot_id == 3, "redo must reapply move")?;

    let mut project = sample_project()?;
    let default_state = load_project_mastering_album(&project).map_err(|e| e.to_string())?;
    check(
        default_state == MasteringAlbumProjectState::default(),
        "missing extension key must load default state",
    )?;

    store_project_mastering_album(&mut project, &state).map_err(|e| e.to_string())?;
    let loaded = load_project_mastering_album(&project).map_err(|e| e.to_string())?;
    check(loaded == state, "store/load roundtrip must match")?;

    for bad_ver in [0_u32, MASTERING_ALBUM_SCHEMA_VERSION + 1] {
        project.extra_fields.insert(
            MASTERING_ALBUM_EXTENSION_KEY.to_string(),
            serde_json::json!({ "schema_version": bad_ver }),
        );
        check(
            matches!(
                load_project_mastering_album(&project),
                Err(MasteringAlbumError::UnsupportedSchemaVersion {
                    found,
                    supported: MASTERING_ALBUM_SCHEMA_VERSION,
                }) if found == bad_ver
            ),
            "unsupported schema version must fail",
        )?;
    }

    project.extra_fields.insert(
        MASTERING_ALBUM_EXTENSION_KEY.to_string(),
        serde_json::json!("corrupted-payload"),
    );
    check(
        matches!(
            load_project_mastering_album(&project),
            Err(MasteringAlbumError::DeserializationError { .. })
        ),
        "malformed json payload must fail",
    )?;

    project.extra_fields.insert(
        MASTERING_ALBUM_EXTENSION_KEY.to_string(),
        serde_json::json!({
            "schema_version": 1,
            "state": { "sample_rate_hz": 123 }
        }),
    );
    check(
        matches!(
            load_project_mastering_album(&project),
            Err(MasteringAlbumError::InvalidSampleRate {
                sample_rate_hz: 123
            })
        ),
        "invalid persisted sample rate must fail",
    )?;

    let env_json = serde_json::json!({
        "schema_version": 1,
        "state": state,
        "future_unknown_field": { "enabled": true }
    });
    let env: MasteringAlbumEnvelopeV1 =
        serde_json::from_value(env_json).map_err(|e| e.to_string())?;
    check(
        env.unknown_fields.contains_key("future_unknown_field"),
        "unknown envelope fields must be preserved",
    )?;

    Ok(())
}
