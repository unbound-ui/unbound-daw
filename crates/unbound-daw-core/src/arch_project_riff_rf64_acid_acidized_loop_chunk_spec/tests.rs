use super::*;

fn build_riff_container(
    form_id: [u8; 4],
    form_type: [u8; 4],
    chunks: &[([u8; 4], Vec<u8>)],
) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&form_type);
    for (id, payload) in chunks {
        body.extend_from_slice(id);
        let size = u32::try_from(payload.len()).unwrap_or(0);
        body.extend_from_slice(&size.to_le_bytes());
        body.extend_from_slice(payload);
        if payload.len() % 2 == 1 {
            body.push(0);
        }
    }
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(&form_id);
    let body_size = u32::try_from(body.len()).unwrap_or(0);
    out.extend_from_slice(&body_size.to_le_bytes());
    out.extend_from_slice(&body);
    out
}

fn sample_acid_metadata() -> AcidMetadata {
    AcidMetadata {
        flags: AcidChunkFlags::from_raw(0x06),
        raw_root_note: 60,
        root_note: Some(AcidRootNote { midi_note: 60 }),
        reserved1: 0x8000,
        reserved2: 0.0,
        num_beats: 8,
        time_signature: Some(AcidTimeSignature {
            numerator: 4,
            denominator: 4,
        }),
        raw_meter_denominator: 4,
        raw_meter_numerator: 4,
        tempo_bpm: 120.0,
    }
}

fn sample_slice_table() -> AcidSliceTable {
    AcidSliceTable {
        header_flags: 1,
        version_or_pad: 0,
        sample_position_mode: 0,
        header_bytes: 28,
        data_offset: 0,
        reserved_d: 0,
        entries: vec![
            AcidSliceEntry {
                slice_flags: 0x01,
                slice_id: 10,
                sample_position: 0,
                data_position: 0,
                stretch_ratio: 1.0,
                entry_flags: 0,
            },
            AcidSliceEntry {
                slice_flags: 0x02,
                slice_id: 11,
                sample_position: 22_050,
                data_position: 44_100,
                stretch_ratio: 1.25,
                entry_flags: 4,
            },
        ],
    }
}

#[test]
fn acid_chunk_round_trip() {
    let meta = sample_acid_metadata();
    let encoded = encode_acid_chunk(&meta);
    let decoded = parse_acid_chunk(&encoded);
    assert_eq!(decoded, Ok(meta));
}

#[test]
fn acid_root_note_and_meter_helpers() {
    let note = AcidRootNote::from_midi(69);
    assert!(note.is_ok());
    if let Ok(n) = note {
        assert_eq!(n.label(), "A4");
    }

    let sig = AcidTimeSignature::new(6, 8);
    assert!(sig.is_ok());
    if let Ok(s) = sig {
        assert_eq!(s.beats_per_bar(), 6);
        assert!(s.is_compound());
    }

    let bad_sig = AcidTimeSignature::new(4, 3);
    assert!(matches!(
        bad_sig,
        Err(AcidParseError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3
        })
    ));
}

#[test]
fn acid_chunk_rejects_bad_length_and_note() {
    let short = [0u8; 20];
    assert!(matches!(
        parse_acid_chunk(&short),
        Err(AcidParseError::InvalidChunkLength {
            actual: 20,
            expected: 24,
            ..
        })
    ));

    let mut bad_note = encode_acid_chunk(&sample_acid_metadata());
    bad_note[4..6].copy_from_slice(&128u16.to_le_bytes());
    let err = parse_acid_chunk(&bad_note);
    assert!(matches!(
        err,
        Err(AcidParseError::InvalidRootNote { raw_value: 128 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("根音"));
    }
}

#[test]
fn acid_chunk_rejects_invalid_tempo() {
    let mut raw = encode_acid_chunk(&sample_acid_metadata());
    raw[20..24].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(matches!(
        parse_acid_chunk(&raw),
        Err(AcidParseError::InvalidTempoBpm { .. })
    ));

    raw[20..24].copy_from_slice(&(-90.0f32).to_le_bytes());
    assert!(matches!(
        parse_acid_chunk(&raw),
        Err(AcidParseError::InvalidTempoBpm { .. })
    ));
}

#[test]
fn strc_chunk_round_trip_and_ordering() {
    let table = sample_slice_table();
    let encoded = encode_strc_chunk(&table);
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        let decoded = parse_strc_chunk(&bytes);
        assert_eq!(decoded, Ok(table.clone()));
        assert!(validate_slice_monotonic_order(&table).is_ok());
        let positions = collect_slice_positions(&table);
        assert_eq!(positions.len(), 2);
        assert!(positions.contains(&0));
        assert!(positions.contains(&22_050));
    }
}

#[test]
fn strc_chunk_detects_order_violation_and_truncation() {
    let mut table = sample_slice_table();
    table.entries[1].sample_position = 100;
    table.entries[0].sample_position = 200;
    assert!(matches!(
        validate_slice_monotonic_order(&table),
        Err(AcidParseError::SliceOrderViolation {
            index: 1,
            prev_pos: 200,
            curr_pos: 100
        })
    ));

    let short = [0u8; 16];
    assert!(matches!(
        parse_strc_chunk(&short),
        Err(AcidParseError::SliceTableTruncated {
            actual: 16,
            required: 28
        })
    ));
}

#[test]
fn strc_chunk_rejects_excessive_count() {
    let mut payload = vec![0u8; 28];
    payload[4..8].copy_from_slice(&70_000u32.to_le_bytes());
    assert!(matches!(
        parse_strc_chunk(&payload),
        Err(AcidParseError::SliceCountTooLarge { count: 70_000, .. })
    ));
}

#[test]
fn riff_and_rf64_container_scan() {
    let acid_bytes = encode_acid_chunk(&sample_acid_metadata()).to_vec();
    let strc_bytes = encode_strc_chunk(&sample_slice_table()).unwrap_or_default();
    let odd_junk = vec![0xAA, 0xBB, 0xCC];
    let riff = build_riff_container(
        *b"RIFF",
        *b"WAVE",
        &[
            (*b"JUNK", odd_junk),
            (*b"acid", acid_bytes.clone()),
            (*b"strc", strc_bytes.clone()),
        ],
    );

    let spec = parse_riff_acidized_metadata(&riff);
    assert!(spec.is_ok());
    if let Ok(s) = spec {
        assert_eq!(s.container_kind, "RIFF");
        assert_eq!(s.stretch_mode, Some(AcidStretchMode::Beatmapped));
        assert_eq!(s.chunk_order, vec!["JUNK", "acid", "strc"]);
        assert_eq!(
            s.diagnostics.get("root_note").map(String::as_str),
            Some("C4")
        );
        assert_eq!(
            s.diagnostics.get("time_signature").map(String::as_str),
            Some("4/4")
        );
    }

    let mut ds64 = vec![0u8; 28];
    ds64[8..16].copy_from_slice(&4u64.to_le_bytes());
    let mut rf64_body = Vec::new();
    rf64_body.extend_from_slice(b"WAVE");
    rf64_body.extend_from_slice(b"ds64");
    rf64_body.extend_from_slice(&28u32.to_le_bytes());
    rf64_body.extend_from_slice(&ds64);
    rf64_body.extend_from_slice(b"data");
    rf64_body.extend_from_slice(&u32::MAX.to_le_bytes());
    rf64_body.extend_from_slice(&[1, 2, 3, 4]);
    rf64_body.extend_from_slice(b"acid");
    rf64_body.extend_from_slice(&24u32.to_le_bytes());
    rf64_body.extend_from_slice(&acid_bytes);

    let mut rf64 = Vec::with_capacity(8 + rf64_body.len());
    rf64.extend_from_slice(b"RF64");
    rf64.extend_from_slice(&(rf64_body.len() as u32).to_le_bytes());
    rf64.extend_from_slice(&rf64_body);

    let rf64_spec = parse_riff_acidized_metadata(&rf64);
    assert!(rf64_spec.is_ok());
    if let Ok(s) = rf64_spec {
        assert_eq!(s.container_kind, "RF64");
        assert_eq!(s.stretch_mode, Some(AcidStretchMode::LoopStretch));
        assert_eq!(s.chunk_order, vec!["ds64", "data", "acid"]);
    }
}

#[test]
fn stretch_and_timing_estimates() {
    let mut meta = sample_acid_metadata();
    assert_eq!(
        derive_stretch_mode(&meta, false),
        AcidStretchMode::LoopStretch
    );
    assert_eq!(
        derive_stretch_mode(&meta, true),
        AcidStretchMode::Beatmapped
    );

    let dur = estimate_duration_seconds(&meta);
    assert!(dur.is_some());
    if let Some(d) = dur {
        assert!((d - 4.0).abs() < 1e-6);
    }

    let spb = estimate_samples_per_beat(&meta, 48_000);
    assert!(spb.is_some());
    if let Some(v) = spb {
        assert!((v - 24_000.0).abs() < 1e-6);
    }

    meta.flags = AcidChunkFlags::from_raw(0x01);
    assert_eq!(
        derive_stretch_mode(&meta, true),
        AcidStretchMode::OneShotBypass
    );
}
