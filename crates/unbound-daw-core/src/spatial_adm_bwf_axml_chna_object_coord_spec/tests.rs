use super::*;

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn make_block(
    block_id: &str,
    rtime_ns: u64,
    duration_ns: u64,
    coord: AdmCoordValue,
    jump_position: bool,
    interpolation_length_ns: u64,
) -> AdmBlockFormat {
    AdmBlockFormat {
        block_id: block_id.to_string(),
        rtime_ns,
        duration_ns,
        coord,
        extent: AdmExtent::point_source(),
        gain_linear: 1.0,
        diffuse: 0.0,
        jump_position,
        interpolation_length_ns,
        binaural_mode: BinauralRenderMode::Near,
    }
}

#[test]
fn polar_to_cartesian_and_roundtrip() -> Result<(), AdmCoordSpecError> {
    let front = AdmPolarCoord::new(0.0, 0.0, 1.0)?;
    let front_c = front.to_cartesian()?;
    assert!(approx_eq(front_c.x, 0.0, 1e-9));
    assert!(approx_eq(front_c.y, 1.0, 1e-9));
    assert!(approx_eq(front_c.z, 0.0, 1e-9));

    let left = AdmPolarCoord::new(90.0, 0.0, 1.0)?;
    let left_c = left.to_cartesian()?;
    assert!(approx_eq(left_c.x, -1.0, 1e-9));
    assert!(approx_eq(left_c.y, 0.0, 1e-9));
    assert!(approx_eq(left_c.z, 0.0, 1e-9));

    let right = AdmPolarCoord::new(-90.0, 0.0, 1.0)?;
    let right_c = right.to_cartesian()?;
    assert!(approx_eq(right_c.x, 1.0, 1e-9));
    assert!(approx_eq(right_c.y, 0.0, 1e-9));

    let sample = AdmPolarCoord::new(45.0, 30.0, 0.8)?;
    let back = sample.to_cartesian()?.to_polar()?;
    assert!(approx_eq(back.azimuth_deg, 45.0, 1e-6));
    assert!(approx_eq(back.elevation_deg, 30.0, 1e-6));
    assert!(approx_eq(back.distance, 0.8, 1e-6));
    Ok(())
}

#[test]
fn polar_gimbal_lock_and_bounds_rejection() -> Result<(), AdmCoordSpecError> {
    let top = AdmPolarCoord::new(123.0, 90.0, 1.0)?;
    assert_eq!(top.azimuth_deg, 0.0);
    let top_c = top.to_cartesian()?;
    assert!(approx_eq(top_c.z, 1.0, 1e-9));

    let origin = AdmPolarCoord::new(60.0, 45.0, 0.0)?;
    assert_eq!(origin.azimuth_deg, 0.0);

    assert!(matches!(
        AdmPolarCoord::new(f64::NAN, 0.0, 1.0),
        Err(AdmCoordSpecError::NonFiniteValue { .. })
    ));
    assert!(matches!(
        AdmPolarCoord::new(181.0, 0.0, 1.0),
        Err(AdmCoordSpecError::ValueOutOfRange { .. })
    ));
    assert!(matches!(
        AdmCartesianCoord::new(0.0, 0.0, -0.1),
        Err(AdmCoordSpecError::ValueOutOfRange { .. })
    ));
    Ok(())
}

#[test]
fn timecode_roundtrip_and_invalid_input() -> Result<(), AdmCoordSpecError> {
    let tc = AdmTimecode::parse_adm("01:02:03.250000000")?;
    assert_eq!(tc.format_adm(), "01:02:03.250000000");

    let short = AdmTimecode::parse_adm("00:00:01.5")?;
    assert_eq!(short.format_adm(), "00:00:01.500000000");

    let ms = AdmTimecode::from_millis(1250)?;
    assert_eq!(ms.format_adm(), "00:00:01.250000000");

    assert!(matches!(
        AdmTimecode::parse_adm("00:61:00.0"),
        Err(AdmCoordSpecError::InvalidTimecodeFormat { .. })
    ));
    assert!(matches!(
        AdmTimecode::parse_adm("00:00:00.1234567890"),
        Err(AdmCoordSpecError::InvalidTimecodeFormat { .. })
    ));
    Ok(())
}

#[test]
fn chna_encode_decode_roundtrip_and_constraints() -> Result<(), AdmCoordSpecError> {
    let mut chunk = AdmChnaChunk::new();
    chunk.insert(AdmChnaEntry {
        track_index: 2,
        audio_track_uid: "ATU_00000002".to_string(),
        audio_track_format_id: "AT_00031001_01".to_string(),
        audio_pack_format_id: "AP_00031002".to_string(),
    })?;
    chunk.insert(AdmChnaEntry {
        track_index: 1,
        audio_track_uid: "ATU_00000001".to_string(),
        audio_track_format_id: "AT_00031001_01".to_string(),
        audio_pack_format_id: "AP_00031001".to_string(),
    })?;
    let bytes = chunk.encode_all()?;
    assert_eq!(bytes.len(), chna_entry_byte_len() * 2);
    assert_eq!(u16::from_le_bytes([bytes[0], bytes[1]]), 1);
    assert_eq!(bytes[39], 0);
    assert_eq!(bytes[79], 0);

    let decoded = AdmChnaChunk::decode_all(&bytes)?;
    assert_eq!(decoded, chunk);

    let mut bad_bytes = bytes;
    bad_bytes[39] = 1;
    assert!(matches!(
        AdmChnaChunk::decode_all(&bad_bytes),
        Err(AdmCoordSpecError::NonZeroChnaPadding { .. })
    ));
    assert!(matches!(
        AdmChnaChunk::decode_all(&[0u8; 10]),
        Err(AdmCoordSpecError::InvalidChnaByteLength { .. })
    ));

    let dup_uid = AdmChnaEntry {
        track_index: 3,
        audio_track_uid: "ATU_00000001".to_string(),
        audio_track_format_id: "AT_00031001_01".to_string(),
        audio_pack_format_id: "AP_00031003".to_string(),
    };
    assert!(matches!(
        chunk.insert(dup_uid),
        Err(AdmCoordSpecError::DuplicateChnaTrackUid { .. })
    ));
    Ok(())
}

#[test]
fn timeline_boundaries_overlap_gap_and_interpolation() -> Result<(), AdmCoordSpecError> {
    let mut tl = AdmObjectTimeline::new("AO_1001".to_string(), "AC_00031001".to_string())?;
    tl.insert_block(make_block(
        "AB_00031001_01",
        0,
        1_000_000_000,
        AdmCoordValue::Cartesian(AdmCartesianCoord::new(-1.0, 0.0, 0.0)?),
        true,
        0,
    ))?;
    tl.insert_block(make_block(
        "AB_00031001_02",
        1_000_000_000,
        1_000_000_000,
        AdmCoordValue::Cartesian(AdmCartesianCoord::new(1.0, 0.0, 0.0)?),
        false,
        1_000_000_000,
    ))?;

    let report = tl.validate_boundaries(2_000_000_000, true)?;
    assert_eq!(report.block_count, 2);
    assert!(report.contiguous);

    let mid = tl.sample_cartesian_at(1_500_000_000)?;
    let mid_coord = match mid {
        Some(c) => c,
        None => {
            return Err(AdmCoordSpecError::EmptyObjectTimeline {
                object_id: "AO_1001".to_string(),
            });
        }
    };
    assert!(approx_eq(mid_coord.x, 0.0, 1e-9));

    let err_exceed = tl.validate_boundaries(1_500_000_000, true);
    assert!(matches!(
        err_exceed,
        Err(AdmCoordSpecError::BlockExceedsProgramme { .. })
    ));

    let mut overlap_tl = AdmObjectTimeline::new("AO_1002".to_string(), "AC_00031002".to_string())?;
    overlap_tl.insert_block(make_block(
        "AB_00031002_01",
        0,
        1_500_000_000,
        AdmCoordValue::Polar(AdmPolarCoord::new(0.0, 0.0, 1.0)?),
        false,
        0,
    ))?;
    overlap_tl.insert_block(make_block(
        "AB_00031002_02",
        1_000_000_000,
        1_000_000_000,
        AdmCoordValue::Polar(AdmPolarCoord::new(90.0, 0.0, 1.0)?),
        false,
        0,
    ))?;
    assert!(matches!(
        overlap_tl.validate_boundaries(2_000_000_000, false),
        Err(AdmCoordSpecError::BlockOverlap { .. })
    ));

    let mut gap_tl = AdmObjectTimeline::new("AO_1003".to_string(), "AC_00031003".to_string())?;
    gap_tl.insert_block(make_block(
        "AB_00031003_01",
        0,
        500_000_000,
        AdmCoordValue::Polar(AdmPolarCoord::new(0.0, 0.0, 1.0)?),
        false,
        0,
    ))?;
    gap_tl.insert_block(make_block(
        "AB_00031003_02",
        1_000_000_000,
        500_000_000,
        AdmCoordValue::Polar(AdmPolarCoord::new(0.0, 0.0, 1.0)?),
        false,
        0,
    ))?;
    assert!(matches!(
        gap_tl.validate_boundaries(2_000_000_000, true),
        Err(AdmCoordSpecError::BlockGap { .. })
    ));
    let non_contig = gap_tl.validate_boundaries(2_000_000_000, false)?;
    assert!(!non_contig.contiguous);
    Ok(())
}

#[test]
fn jump_with_interpolation_and_spec_fingerprint() -> Result<(), AdmCoordSpecError> {
    let invalid_jump = make_block(
        "AB_00031001_00000003",
        0,
        1_000_000_000,
        AdmCoordValue::Polar(AdmPolarCoord::new(0.0, 0.0, 1.0)?),
        true,
        100_000_000,
    );
    assert!(matches!(
        invalid_jump.validate(),
        Err(AdmCoordSpecError::JumpWithInterpolation { .. })
    ));

    let mut chna = AdmChnaChunk::new();
    chna.insert(AdmChnaEntry {
        track_index: 1,
        audio_track_uid: "ATU_00000001".to_string(),
        audio_track_format_id: "AT_00031001_01".to_string(),
        audio_pack_format_id: "AP_00031001".to_string(),
    })?;
    let mut tl = AdmObjectTimeline::new("AO_1001".to_string(), "AC_00031001".to_string())?;
    tl.insert_block(make_block(
        "AB_00031001_00000001",
        0,
        1_000_000_000,
        AdmCoordValue::Polar(AdmPolarCoord::new(0.0, 0.0, 1.0)?),
        false,
        0,
    ))?;
    let mut objects = BTreeMap::new();
    objects.insert(tl.object_id.clone(), tl);

    let spec = AdmObjectCoordSpec {
        programme_duration_ns: 1_000_000_000,
        chna,
        objects,
    };
    let reports = spec.validate_all(true)?;
    assert_eq!(reports.len(), 1);
    let fp1 = spec.fingerprint_fnv1a64()?;
    let fp2 = spec.fingerprint_fnv1a64()?;
    assert_eq!(fp1, fp2);
    assert_ne!(fp1, 0);
    assert_eq!(max_atmos_channels(), 128);
    Ok(())
}
